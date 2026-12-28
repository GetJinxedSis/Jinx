# Spec: Upstream Port Batch 6 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port three high-value, zero-shader-rebuild (`Cache: NONE`) allocator, 16 GB RAM commit-accounting, and 6 GB VRAM residency-recovery improvements from `TrustNo1/Darner` (`base-next`) and `recompdev/tequila` (v0.7.2) into Jinx (`HEAD` `e98cdaf`):
1. `ownedslab.rs` (`LARP_OWNED_SLAB`, default ON; opt-in `LARP_TIGHT_COPIES=1`) — sub-allocates non-pooled, non-`directslab` owned GPU buffer copies (`<= 1 MiB`) from shared zeroed `DEFAULT` heaps instead of per-buffer `CreateCommittedResource3` kernel calls (`1–3 ms` each on render/recording threads).
2. `commit_growth.rs` (`LARP_COMMIT_GROWTH`, default ON) — adds Windows system-managed and custom pagefile growth headroom (`PagingFiles` registry + `GetDiskFreeSpaceExW`) to `pipeline::make::SystemCommit::headroom()`, eliminating false commit-guard stalls on 16 GB RAM machines with system-managed pagefiles.
3. `LARP_RESIDENCY_RECLAIM` (default ON) — adds Tequila's RAII `ReclaimHandle` registry and hysteresis/backoff spilled-VRAM recovery state machine to `residency.rs`, hooked into `cardmem.rs`, `heaps.rs`, `poolheap.rs`, and `ownedslab.rs` to pull WDDM-spilled card heaps (`dxgi_shared`) back into local VRAM once headroom returns.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Preserve all 6 GB VRAM ceilings (`AUTO_FLOOR_TINY_6G`, `directslab` `<= 48 KiB` `GPU_UPLOAD` slabs, `poolheap` alias packing).
- Never call `ID3D12Device::Evict` without a completed GPU idle fence; live-frame `cardmem` reclaim cycles strictly re-assert `SetResidencyPriority` in bounded batches (`<= 4` heaps / `<= 256 MiB`).

---

## 2. Slice Architecture & Ownership

### Slice 1 — Shared Zeroed Heaps for Owned GPU Buffer Copies (`LARP_OWNED_SLAB`)
- **Owners:** `crates/larp-gpu/src/ownedslab.rs` *(new)*, `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/shadow.rs`, `crates/larp-gpu/src/lib.rs`
- **Design:**
  - Bump-allocates never-reused slices from zeroed `D3D12_HEAP_TYPE_DEFAULT` (`ALLOW_ONLY_BUFFERS`) heaps so every placed buffer preserves D3D12's zero-initialized invariant.
  - Adaptive sizing for 6 GB GPUs: `< 7 GiB` cards (`heaps::tiny_card`) use `8 MiB` heaps and `16 MiB` slack (`kept + heap <= 2 * live + slack`); `>= 7 GiB` cards use `16 MiB` heaps and `64 MiB` slack. Copies `> 1 MiB` or above the `may_grow` bound fall back to committed `owned_title_buffer`.
  - Opt-in `LARP_TIGHT_COPIES=1` probes `D3D12_FEATURE_D3D12_TIGHT_ALIGNMENT` (`54`) and places copies on `4 KiB` alignment with `4 KiB` zeroed tail padding (`D3D12_RESOURCE_FLAG_USE_TIGHT_ALIGNMENT`).
  - Placed buffers hold their heap via `poolheap::hold(&buffer, &heap)` and track live/kept accounting via `Shadow::owned_slab: Option<ownedslab::Placed>`.

### Slice 2 — Pagefile Growth-Aware System Commit (`LARP_COMMIT_GROWTH`)
- **Owners:** `crates/larp-gpu/src/commit_growth.rs` *(new)*, `crates/larp-gpu/src/pipeline/make.rs`, `crates/larp-gpu/Cargo.toml`, `crates/larp-gpu/src/lib.rs`
- **Design:**
  - Reads `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management\PagingFiles` once and caches volume free space via `GetDiskFreeSpaceExW` (refreshed every 5 s).
  - Computes growable commit headroom: for system-managed pagefiles, `min(max(3 * RAM, 4 GiB), volume_total / 8)`; for custom pagefiles, `max_mb * MiB`; clamped by `free_disk - 8 GiB` and minus current `commit_limit - RAM`.
  - Wired into `SystemCommit::sample()` / `SystemCommit::headroom()` so both `DRAWN_COMMIT_LOW` (`4 GiB`), `QUAD_COMMIT_LOW` (`2 GiB`), and `Headroom::sample()` (`COMPILE_LOW_COMMIT_HEADROOM_BYTES`) reflect true committable headroom.

### Slice 3 — WDDM Spilled-VRAM Recovery (`LARP_RESIDENCY_RECLAIM`)
- **Owners:** `crates/larp-gpu/src/residency.rs`, `crates/larp-gpu/src/cardmem.rs`, `crates/larp-gpu/src/heaps.rs`, `crates/larp-gpu/src/poolheap.rs`, `crates/larp-gpu/src/ownedslab.rs`
- **Design:**
  - Extends `residency.rs` with `ReclaimState`, `ReclaimHandle` (clears COM reference immediately on drop so VRAM is never leaked), `register_reclaimable_heap`, `set_pageables`, and `reclaim_spilled`.
  - Registers active `Critical` card-local heaps in `heaps.rs` (`Kind::Card*`), `poolheap.rs` (alias pool + twin heaps), and `ownedslab.rs`.
  - Called from `cardmem.rs::trim_empty_heaps` on refreshed DXGI samples via `host.video_memory_groups()`.

---

## 3. Verification Criteria
1. Unit tests pass for `ownedslab::tests`, `commit_growth::tests`, `residency::tests`, `pipeline::make::tests::commit_headroom_saturates_at_zero`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
