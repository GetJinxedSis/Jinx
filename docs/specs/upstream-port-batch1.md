# Spec: Upstream Port Batch 1 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port verified, zero-shader-rebuild (`Cache: NONE`) stability, CPU frametime, Frame Generation UI, audio, and launcher diagnostic improvements from `recompdev/tequila` (v0.7.2), `larp-more-better/larp-more-better` (v0.9.1), and `ClemEsBot1/vodka-continued` (v1.1.2) into Jinx (`HEAD` `673fe62`) without regressing Jinx's 4–6 GB VRAM residency, thin-LTO frametimes, or shader caches.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- No Fat LTO / PGO changes (proven `+3 ms` regression on Jinx).
- No edits to Jinx's 6 GB / 4 GB `pager.rs` stream floors, `texheap::TINY_CARD_BLOCK = 16 MiB`, `192/96 MiB` kept-mip caps, `48 MiB` `LARP_KEPT_AGAIN`, or `LARP_SL_TAG_DROP_GRACE = 0`.
- No replacement of the classic runtime with experimental `native/` conversion pipelines.
- No edits to protected user config files (`options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, `launch.ps1`).

---

## 2. Locked Decisions

1. **Batching:** Batch 1 = Tier 1 runtime (`Cache: NONE`) + lightweight Tier 3 audio & launcher diagnostics/VISE package support.
2. **Shader cache boundary:** Strictly `Cache: NONE`.
3. **Already present in Jinx (verified & skipped):** 4-tier WDDM `SetResidencyPriority` (`residency.rs`), `object.rs` `PRIVATE_LEN` lock-skip, `heaps.rs` serialized growth (`CREATE`) + `tight_gap`, `pager.rs` deadlock lending (`lend`/`unlend`), async disk blob writer (`pipeline/blobs.rs`), per-frame `WAIT_BUDGET` (`pipeline/make.rs`), unbound `dstorage` workers.
4. **N/A for classic Jinx (skipped):** LMB `dstorage/volume.rs` (for native `pc_dstorage` `.txp` packs), LMB `native/audio_cmd_ring.rs` (native PC conversion only), `LARP_D3D12_BG_MODE=commit` (reverted upstream), `LARP_GI_STEADY=1` (reverted upstream), `LARP_HOLD_FREED=1` (AMD-only).

---

## 3. Slice Architecture & Ownership

### Slice 1 — Direct Compute Dispatch 65,535-Group Clamping
- **Owner:** `crates/larp-gpu/src/draw.rs`
- **Design:** Add `clamp_direct_dispatch(groups: [u32; 3], has_group_base: bool) -> ([u32; 3], bool)` capping `y` and `z` to `crate::indirect::PART` (`65_535`) always and `x` to `PART` when `!has_group_base`, plus bounded one-time warning `warn_clamped_dispatch` (max 64 unique `(pipeline, requested)` signatures). Apply in `State::dispatch` right after `groups_of`.
- **Invariant:** `group_base` X-splitting path remains active for `x > PART`, while `y`/`z` are clamped before D3D12 `Dispatch()` to prevent particle/explosion TDRs.

### Slice 2 — 4 KiB Page-Coalesced `copy_fills`
- **Owner:** `crates/larp-gpu/src/fillclose.rs`
- **Design:** Port 4 KiB page-boundary coalescing (`separated`, `copy_fills`, `readable`) for non-diagnostics builds (`#[cfg(not(feature = "diagnostics"))]`). Adjacent fills sharing a 4 KiB page share one mapping proof (`regions::touches_taken`, `regions::in_committed_heap`, `watch::title_memory_reading_now`, `titleviews::shown`), and contiguous `(src, dst)` runs coalesce into one `safecopy::copy_known` copy.
- **Invariant:** Non-reentrant `watch::Reading` guard is always dropped before falling back to `host::copy_mapped` on any partial or unproved fill. `#[cfg(feature = "diagnostics")]` verification path stays unchanged.

### Slice 3 — Per-Frame Mip Upload Pacing & Fast Empty Drain
- **Owners:** `crates/larp-gpu/src/texevents.rs`, `crates/larp-gpu/src/mips.rs`
- **Design:**
  - `texevents.rs`: Add `exposed: AtomicBool` (default `false`) to `Hosted`, marked `true` only when a texture actually enters `r.entries` (first-visibility or promoted from `r.waiting`), exposed via `pub(crate) fn exposed(&self) -> bool`.
  - `mips.rs`: Replace `static OPS: Mutex<Vec<Op>>` with `OpQueue` (`Mutex<PendingOps>` + `pending: AtomicBool`).
    - `LARP_MIPS_FAST_EMPTY_DRAIN` (default ON via `perf_flags::env_bool`): skip locking `OPS` when `pending == false`.
    - `LARP_MIPS_FRAME_BUDGET_MB` (default `48` MiB; `0`/`off`/`false` disables): union-find grouping by shared `Arc<Hosted>` pointer and handle. Groups with any `exposed()`, `ready()`, or loaded (`rest() != texevents::shader_read()`) texture are `must = true` and drain immediately. Optional upgrades beyond budget defer up to `PACE_MOST_FRAMES = 3` frames (or `PACE_FRAME_MOST = 250 ms` during loads) before one oldest group forces progress.
- **Invariant:** First-visibility textures and loaded handles never stall; `handle_shows` remains inside `OPS.publish(...)` lock; Jinx `texheap` / `kept` / compaction invariants remain untouched.

### Slice 4 — Non-4K Frame Generation Premultiplied UI Plane Scaling
- **Owners:** `crates/larp-gpu/src/hudless.rs`, `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/slfg.rs`
- **Design:**
  - `hudless.rs`: Add `PremultipliedUi`, `UI_TEXTURES` (3-slot `D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET` pool sized to `picture`), `is_premultiplied_ui(hdr, planes, viewed)`, `record_ui(host, list, shown, over, picture)` (direct `CopyResource` when `plane == picture`, else `ClearRenderTargetView` + `crate::planes::record(..., true)` scaled blit), and `presented_ui(shown, picture) -> Option<Arc<ID3D12Resource>>`.
  - `host.rs`: In `present`, when `streamline && !over.is_empty() && crate::hudless::wanted()`, call `crate::hudless::record_ui(self, copy, &shown.texture, &over, [width, height])` after `unread` barriers and before `copy.close()`.
  - `slfg.rs`: Tag `abi::BUFFER_UI_COLOR_AND_ALPHA` in `before_present` when present (or null tag when absent/untagged), retain in `State::ui_kept` (3-frame ring), clear on `resizing()`.
- **Invariant:** `LARP_SL_TAG_DROP_GRACE = 0` and Skodar direct HUDLess path remain completely unchanged.

### Slice 5 — Lightweight Audio & Launcher Diagnostics / VISE Packages
- **Owners:** `crates/larp-hle/src/modules/audio/spatial.rs`, `launcher/src-tauri/src/{crash_bundle.rs, diagnostics.rs, features.rs}`, `launcher/src/components/ModsPanel.tsx`
- **Design:**
  - `audio/spatial.rs`: Add opt-in `LARP_STEREO_AUDIO=1` (default OFF). When enabled, `IMMDevice::Activate` returns `E_NOINTERFACE` (`0x8000_4002`) for `ISpatialAudioClient::IID` (logging once) so the title falls back to standard Windows WASAPI stereo (enabling Realtek/Nahimic/Equalizer APO).
  - `launcher/src-tauri/src/crash_bundle.rs`: In `synthesize_hard_crash_bundle`, query Windows Application Event Log (Event ID 1000 for `jinx.exe` within the last 120 s) to extract faulting module & offset on hard exits (`0xC0000409` etc.), redacting PII and populating `faultSite`, `crash-report.md`, and `crash.json`.
  - `launcher/src-tauri/src/diagnostics.rs`: Add `nvgpucomp64.dll` rule and NVIDIA `621.xx` driver + DLSS FG warning advice when `features::cached_gpu_details().driver_version` starts with `"621."`.
  - `launcher/src-tauri/src/features.rs` + `launcher/src/components/ModsPanel.tsx`: Detect VISE package directories (`bin\vise\plugins\<pkg>\vise.mod.json` and `bin\vise\mods\<pkg>\vise.mod.json`, plus `.disabled` variants) as `kind: "package"` in `list_vise_items` and toggle via `toggle_vise_item`.

---

## 4. Verification Criteria
1. Targeted unit tests pass for `draw`, `fillclose`, `mips`, `hudless`, `audio::spatial`, plus mandatory blob-scoping invariant:
   `cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
2. `cargo check --workspace --features diagnostics` succeeds with zero new warnings.
3. Thin-LTO runtime build succeeds cleanly: `cargo build --release -p larp` with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`.
4. Launcher checks succeed cleanly: `cargo check` in `launcher/src-tauri` and `npm run build` in `launcher`.
5. `git status` confirms zero shader files modified (`Cache: NONE`), zero protected configs modified, and zero binaries/secrets tracked.
