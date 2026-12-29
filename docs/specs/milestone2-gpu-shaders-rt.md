# Milestone 2: GPU Layer Overhead, Hardware VRS & `Cache: PARTIAL` Ada Hot-Shader Optimization

**Project:** Jinx (`C:\Games\GTA6-Workspace\Jinx`)
**Target Title Build:** `game_scarlett_master.exe` (`b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`, preferred base `0x140000000`)
**Baseline Commit:** `7eff609` (`fix(recomp,audio,dstorage,pager,submitahead): stabilize Milestone 1B lighting, audio, & streaming defaults`)
**Shader Cache Impact:**
- **Phase 1 (Slices 1 & 2):** `Cache: NONE` (zero shader/PSO/blob translation changes)
- **Phase 2 (Slice 3):** `Cache: PARTIAL` (per-hash `DATA_SOURCES` / `shader_overrides/*.json` only; zero global cache invalidation)

---

## 1. Goal & Baseline Evidence (`7eff609`, Xbox Series X, 1080p, DLSS-RR Quality, FG OFF)

### Baseline GPU Pass Map (`play-1.log` @ `7eff609`, RTX 4050 Laptop 6 GB Ada `sm_89`)
- **All 24 steady windows (`draws >= 2,000`):** `raw_gfx = 42.12 ms`, `tsrb = 0.90 ms` -> **`real_gfx = 41.22 ms` mean (`40.16 ms` med, `53.92 ms` max)**.
- **GPU-bound busy windows (`#24–#31`, `85–95%` busy, `5,000–9,000` draws):** `raw_gfx = 46.88 ms`, `tsrb = 0.91 ms` -> **`real_gfx = 45.98 ms` mean (`45.20 ms` med, `53.92 ms` max)**.

| Rank | GPU Pass / Subsystem | GPU-Bound Mean | Peak | Notes |
|---:|---|---:|---:|---|
| 1 | `layer: DLSS upscaling` + `upscaler` | `5.97 ms` | `6.15 ms` | `dlss-rr` Quality (`720p`) Transformer Preset `F`. |
| 2 | `mesh df4b2c77 + pixel d9fcb8a4` | `4.10 ms` | `6.97 ms` | Top geometry+pixel pair; zero Ada tuning. |
| 3 | `mesh a6a6702e + pixel 43fc2af1` | `3.00 ms` | `4.19 ms` | #2 geometry+pixel pair; zero Ada tuning. |
| 4 | `list start, before a draw or dispatch` | `1.48 ms` | `1.64 ms` | `104,649` alias-pool discard-zeroes (`21,871` RTV clears + `82,778` `CopyTextureRegion` chunk loops = `71.95 GB`). Disabling discard-zeroing dropped this pass `-1.233 ms` (`1.480 -> 0.247 ms`) but broke lighting. |
| 5 | Next 8 mesh+pixel pairs (`fb93cb23`, `19acd330`, `59b1ba49`, `64ea0f34`, `6539386a`, `43e24028`, `8866d7d1`, `3084ebdc`) | `7.79 ms` | `13.1 ms` | Fragment/shading-rate bound; 6 have `sm_120` register/UR relief profiles disabled on `sm_89`. |
| 6 | Compute RT / GI / Shadows (`2fe07814`, `a53a7977`, `940c2635`, `34fb51b8`, `191ecaed`, `2dc364df`, `ab5455fc`, `8cb27ccf`) | `3.70 ms` | `6.3 ms` | Compute RT material eval + GI `FinalGather` + tiled shadows. |
| 7 | `layer: ray-tracing structure builds` | `0.78 ms` | `1.61 ms` | `LARP_RT_TL_REFIT=1` trimmed `-0.091 ms` steady. |

### RTX 4050 Microbenchmark (`gb202_w5b_barrier_discard_wbi_probes`, 20 iters)
- `107` UAV textures (`96.84 MiB`, `155` subresources) + `30` RTV textures (`71.64 MiB`) amid `300 µs` compute waves:
  - `2A_CURRENT` (`CopyTextureRegion` from `ZERO_TEXELS`): **`+537.6 µs`** net GPU (`+559.1 µs` straddled), **`309.5 µs`** CPU record.
  - `2C_CLEAR_UAV_UINT` (`ClearUnorderedAccessViewUint`): **`+247.3 µs`** net GPU (**`-54%`**) / **`+254.0 µs`** straddled (**`-55%`**), **`152.4 µs`** CPU record (**`-51%`**), `0xDEADBEEF -> 0x00000000` verified.

---

## 2. Phase 1 Architecture (`Cache: NONE`)

### Slice 1 — In-Place Alias-Pool UAV Zeroing (`LARP_DISCARD_ZERO_UAV`, default ON)
**Owned files:** `crates/larp-gpu/src/{resource.rs, barriers.rs, host.rs, draw.rs}`

1. **`DISCARD_UAV_ARENA` & `HostTexture::ensure_clear_uavs()` (`resource.rs`):**
   - Paired persistent CPU (non-shader-visible `CBV_SRV_UAV`) and GPU (shader-visible `CBV_SRV_UAV`) descriptor slabs (`16,384` slots per slab; recycled on `CachedUavViews::drop`, which cannot run until `HostList` retires after GPU fence completion because `HostList::stated_all` holds `Arc<HostTexture>`).
   - `barriers::uav_clear_format(format: u32) -> Option<(u32, bool)>` maps every UAV-clearable format to `(concrete_dxgi_format, use_uint)`:
     - Typeless (`1, 9, 15, 23, 27, 33, 39, 48, 53, 60`) -> compatible `*_UINT` (`use_uint = true`, `ClearUnorderedAccessViewUint(&[0; 4])`).
     - `90` (`B8G8R8A8_TYPELESS`) -> `87` (`B8G8R8A8_UNORM`, `use_uint = false`, `ClearUnorderedAccessViewFloat(&[0.0; 4])`).
     - Concrete `UINT`/`SINT` (`3, 4, 12, 14, 17, 18, 25, 30, 32, 36, 38, 42, 43, 50, 52, 57, 59, 62, 64`) -> `(format, true)`.
     - Concrete `FLOAT`/`UNORM`/`SNORM` (`2, 10, 11, 13, 16, 24, 26, 28, 31, 34, 35, 37, 41, 49, 51, 54, 56, 58, 61, 63, 87`) -> `(format, false)`.
     - All other formats (BC compressed, 96-bit RGB, BGRX, depth-stencil, MSAA) -> `None` (automatic fallback to `copy_zeros_cached`).
   - Supports `Texture1D`, `Texture1DArray`, `Texture2D`, `Texture2DArray`, and `Texture3D` (`WSize = (depth >> mip).max(1)`).
2. **Unified Barrier Batch Folding (`barriers.rs`):**
   - `LARP_DISCARD_ZERO_UAV` (default ON; `0`/`off`/`false`/`no` restores legacy `CopyTextureRegion`).
   - Partition `read.copied` into `uav_candidates` (`ensure_clear_uavs().is_some()`) and `fallback_copied`.
   - Fold `uav_candidates` directly into `zeroed_and_uav_batch`'s `first` (`LAYOUT_UNDEFINED -> LAYOUT_UNORDERED_ACCESS`, `SYNC_NONE -> SYNC_CLEAR_UAV`, `ACCESS_NO_ACCESS -> ACCESS_UNORDERED_ACCESS`) and `then` (`SYNC_CLEAR_UAV -> fin.sync[1]`, `ACCESS_UNORDERED_ACCESS -> fin.access[1]`, `LAYOUT_UNORDERED_ACCESS -> fin.layout[1]`, `flags: 0`), eliminating the extra `SYNC_ALL -> SYNC_COPY` barrier pair and `CopyTextureRegion` chunk loop.
   - Retain `ensure_memory_drain` (`FULL` barrier when any picked RTV/UAV/copy entry enters from `SYNC_NONE`, preserving `DZ-1` alias-pool safety).
   - Bind each distinct `CachedUavViews::gpu_heap()` at most once per `zero_textures` call and mark `list.heaps_only_left()`.
3. **Minimal Heap-Only State Invalidation (`host.rs`, `draw.rs`):**
   - Add `PASS_HEAPS_ONLY = 3` / `PassLeft::HeapsOnly` to `HostList::pass_state`.
   - `HostList::heaps_only_left()` calls `self.views_unbound()` and transitions `PASS_NONE -> PASS_HEAPS_ONLY`, `PASS_HEAPS_KEPT -> PASS_OWN_HEAP`, leaving `PASS_OWN_HEAP` unchanged.
   - `draw::State::heaps_only_lost()` clears only `host_heaps`, `host_roots`, `views_unbound`, and `bind_cache[0..2]` — preserving PSO, RTVs, viewports, scissors, blend, stencil, depth bounds, topology, IA buffers, and VRS state.

### Slice 2 — Native Hardware VRS Forwarding (`LARP_VRS`, default ON)
**Owned files:** `crates/larp-gpu/src/{host.rs, draw.rs, list.rs, defer.rs}`, `apps/larp/src/remake.rs`

1. **Verified Xbox Series X VRS ABI (`game_scarlett_master.exe`):**
   - `0x140032638` (`flush_state` -> `list+0x3F0`, slot `newer_slot(124) = 126`): `RSSetShadingRate(this, base_rate: u32, combiners: *const [u32; 2])` with standard D3D12 `D3D12_SHADING_RATE` (`0, 1, 4, 5, 6, 9, 10`) and `D3D12_SHADING_RATE_COMBINER` (`0..=4`) values.
   - `0x14248c194` & `0x140057629` (`list+0x3F8`, slot `newer_slot(125) = 127`): `RSSetShadingRateImage(this, resource: This)` (nullable to unbind; `R8_UINT` 8×8 or 16×16 shading-rate image).
   - `0x14248c215` (`list+0x400`, slot `newer_slot(126) = 128`): Xbox-specific VRS image config (`&{1, packed_flags}`) -> mapped to `ignored_state` (no-op).
2. **Host Capability Query & Sanitization (`host.rs`, `draw.rs`):**
   - `Host::vrs_caps()` queries `D3D12_FEATURE_D3D12_OPTIONS6` once (`tier`, `tile_size`, `additional_rates`), gated by `LARP_VRS` (default ON; `0`/`off`/`false`/`no` disables).
   - Sanitizes `base_rate` (clamping `2x4`/`4x2`/`4x4` to `2x2` if `!additional_rates`, rejecting invalid values to `1x1`) and combiners (only passed on Tier 2+, clamped to `0..=4`).
   - Validates shading-rate image format (`DXGI_FORMAT_R8_UINT`) and Tier 2 support before calling `ID3D12GraphicsCommandList7::RSSetShadingRateImage`, keeping the host texture alive on `HostList`.
   - Resets VRS to `1x1` + `None` inside `plane_pass` (depth twin -> depth plane copy) so VRS never coarsens depth copies, and restores cached VRS state in `draw::State::set_again_with`.
3. **Remake & Deferred List Support (`apps/larp/src/remake.rs`, `crates/larp-gpu/src/{list.rs, defer.rs}`):**
   - Forward `SHADING_RATE` changes in `remake::flush_state` to `list+0x3F0` (flushing held `cap` draws first if `rate_changed`).
   - Record/replay `Note::ShadingRate` and `Note::ShadingRateImage` in `defer.rs` / `list.rs`.

---

## 3. Phase 2 Preview (Deferred Until Phase 1 A/B Sign-Off)
- **Slice 3 (`Cache: PARTIAL`):** Per-hash Ada `sm_89` shader tuning via `DATA_SOURCES` / `shader_overrides/*.json` for `#1 d9fcb8a4425fc59b`, `#2 43fc2af1f70920f1`, and top mesh/compute passes (`Cache: PARTIAL`, zero global cache rebuild).
- **Slice 4 (`Cache: NONE`):** Perceptually lossless PC engine/upscaler scaling levers (Charter `2A`) to close the remaining gap to `<= 33.3 ms` (`30+` raw base FPS, FG OFF).

---

## 4. Verification Criteria
1. Unit tests:
   - `cargo test -p larp-gpu --lib -- --test-threads=1 barriers:: resource:: host:: draw:: legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
   - Live RTX 4050 hardware verification test in `barriers.rs` clearing 2D, 2DArray, and 3D UAV textures across typeless/UINT/FLOAT/UNORM formats from `0xDEADBEEF -> 0x00000000`.
2. Diagnostics & Release build:
   - `cargo check --workspace --features diagnostics` (zero errors, zero new warnings)
   - `cargo build --release -p larp` with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`
3. Hardware A/B validation on clean Xbox Series X route (no mods, FG OFF, `LARP_CARD_TIMES=1`):
   - Verify **zero** lighting or visual regressions (unlike `LARP_DISCARD_ZERO=off`).
   - Verify `list start, before a draw or dispatch` drops cleanly from `1.48 ms` toward `~0.6–0.8 ms`.
   - Verify `play.log` reports VRS caps (`tier=2, tile_size=16`) and logs whether title VRS calls fire cleanly with zero D3D12 errors.
