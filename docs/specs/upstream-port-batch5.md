# Spec: Upstream Port Batch 5 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port five verified, zero-shader-rebuild (`Cache: NONE`) CPU, GPU copy-elision, lock-contention, diagnostics, and visual quality improvements from `TrustNo1/Darner` (`base-next`) into Jinx (`HEAD` `f46a0aa`):
1. `bgidle.rs` (`LARP_D3D_BG_IDLE`, default ON) — belt-and-suspenders `THREAD_PRIORITY_IDLE` enforcement for any D3D12 runtime `"D3D*Background*"` thread.
2. `wcnoback.rs` (`LARP_WC_NO_BACK`, default ON, 1 MiB cutoff) — skip GPU-to-CPU compare/copy-back for big write-combined card copies (`Shadow::gpu_writes`), cutting copy-back work and fixing skinned cloth/skin stretching (`Darner #214`).
3. `twins.rs` (`LARP_TWIN_SAME`, default ON) — per-command-list stencil-plane / UAV twin equality tracking to elide redundant `twin_in`/`twin_out` `CopyTextureRegion` commands and barriers.
4. `host/retirement.rs` (`RetirementQueue<T>` + lock-free `RETIRED_QUEUED`) & `host/copy_stream.rs` — O(log N + K) BTree retirement buckets eliminating full-queue O(N) partition under lock, plus zero-alloc linear `copy_stream` fast path in `Host::copy_send_refs`.
5. `dstorage/waits.rs` (always-on slow-read telemetry) & `aniso.rs` (`LARP_ANISO`, opt-in `2|4|8|16` sampler anisotropic filtering floor).

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Skips Darner `rawthread.rs` (Jinx already has dedicated `larp-rawinput`), `draw/watches.rs` (Jinx already has `WatchIndex`), `dlss/sr_idle.rs` (Jinx holds a single `Option<Arc<Feature>>`), and `mip_bias.rs` (Jinx `sampler.rs` already implements `MIP_BIAS`).
- Defers `ownedslab.rs`, `memguard.rs`/`compilemem.rs`, and `LARP_RESIDENCY_RECLAIM` to Batch 6.

---

## 2. Slice Architecture & Ownership

### Slice 1 — D3D12 Runtime Background Thread Priority Guard (`LARP_D3D_BG_IDLE`)
- **Owners:** `crates/larp-gpu/src/bgidle.rs` *(new)*, `crates/larp-gpu/Cargo.toml`, `crates/larp-gpu/src/lib.rs`, `crates/larp-gpu/src/host.rs`
- **Design:** Add `Win32_System_Diagnostics_ToolHelp` to `larp-gpu` `windows-sys` features. Start `bgidle::start()` after `create_host_device()` in `Host::new()`. Runs 15 bounded passes over 10 minutes lowering `"D3D*Background*"` runtime threads (never `larp*`/`jinx*`) to `THREAD_PRIORITY_IDLE`.

### Slice 2 — Skip Big Write-Combined Copy-Backs (`LARP_WC_NO_BACK`)
- **Owners:** `crates/larp-gpu/src/wcnoback.rs` *(new)*, `crates/larp-gpu/src/lib.rs`, `crates/larp-gpu/src/shadow.rs`
- **Design:** Default ON with `1 MiB` cutoff (`LARP_WC_NO_BACK=0` disables; `LARP_WC_NO_BACK_MIN_KB` / `_MIN_BYTES` override). In `Shadow::gpu_writes`, when `wcnoback::leaves(self.card.is_some() && !self.window, self.start, self.len)` is true (verifying `regions::in_wc_heap`), hold the copy on the list and return without declaring a GPU write-back.

### Slice 3 — Stencil-Twin Copy Elision (`LARP_TWIN_SAME`)
- **Owners:** `crates/larp-gpu/src/twins.rs` *(new)*, `crates/larp-gpu/src/perf_flags.rs`, `crates/larp-gpu/src/descriptor/host.rs`, `crates/larp-gpu/src/pipeline/host.rs`, `crates/larp-gpu/src/barriers.rs`, `crates/larp-gpu/src/draw.rs`, `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/lib.rs`
- **Design:** Per-`HostList` `twins::Planes` state (`has_planes` atomic fast-skip when empty). Marks stencil planes invalid on: UAV stencil view bind (`descriptor::host::stencil_view` -> `list.plane_stored`), unseen-bind image-storing shaders (`Plan::stores_unseen` -> `list.planes_stored_unseen`), depth writes (`HostList::uses` -> `list.plane_used`), partial/discard/undefined barriers (`barriers::loses_plane` -> `list.plane_lost`), and list close/reset (`planes_over`). Elides redundant `twin_copy` transfers when `plane_copy_due` returns `false`.

### Slice 4 — BTree `RetirementQueue<T>` & Linear `copy_stream` Fast Path
- **Owners:** `crates/larp-gpu/src/host/retirement.rs` *(new)*, `crates/larp-gpu/src/host/copy_stream.rs` *(new)*, `crates/larp-gpu/src/host.rs`
- **Design:**
  - Replace `RETIRED` and `RETIRED_RELEASE` `Vec`s with `RetirementQueue` (`BTreeMap<u64, Vec<T>>`) + atomic `RETIRED_QUEUED` so `bury()` pops ready buckets in O(log N + K) and skips locking when empty.
  - Wire `copy_stream::prepare` + `record_run` in `Host::copy_send_refs` so ordered disjoint copy batches emit directly without allocating `Vec<Vec<usize>>` or sorting.

### Slice 5 — DirectStorage Wait Telemetry & Opt-In Anisotropic Filtering (`LARP_ANISO`)
- **Owners:** `crates/larp-hle/src/modules/dstorage/waits.rs` *(new)*, `crates/larp-hle/src/modules/dstorage.rs`, `crates/larp-gpu/src/aniso.rs` *(new)*, `crates/larp-gpu/src/sampler.rs`, `crates/larp-gpu/src/descriptor/host.rs`, `crates/larp-gpu/src/lib.rs`
- **Design:**
  - `dstorage/waits.rs`: Tracks reads waiting `>= 25 ms` (`>= 8 ms` for High/Realtime queues) in every build using `std::time::Instant` on `Job`, reporting via `larp_gpu::on_every_report(waits::report)` only when slow reads occurred.
  - `aniso.rs`: Opt-in `LARP_ANISO=2|4|8|16` (default `0` / off) raising linear/anisotropic mip-ranged samplers (`sampler::console` and `descriptor::host` `View::Sampler`) while preserving point, flat-LOD, and min/max reduction samplers.

---

## 3. Verification Criteria
1. Unit tests pass for `bgidle::tests`, `wcnoback::tests`, `twins::tests`, `host::retirement::tests`, `host::copy_stream::tests`, `aniso::tests`, `dstorage::waits::tests`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
