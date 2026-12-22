# Upstream Audit & Porting Plan: Jinx (`f97eb5c`) vs. `larp-more-better v0.8.1` (`82a3657`)

**Audit Date:** 2026-12-21  
**Jinx Baseline:** `main` @ `f97eb5c` (branched from `v0.5.1` `09feacdc`, with `v0.6.3` shader/pipeline/cache/hybrid ports in `89bc14b`, `5e4a8a7`, `1d52338`, `f7a918a` and external CPU/remake/DSP ports in `3a41a09`–`c3f7cf5`)  
**Upstream Reference:** `larp-more-better v0.8.1` (`82a3657`, engine `ec5b73a`, launcher `258ed19`)  
**Same Game Target:** Yes (Xbox Series retail build `1.0.2.1`)

---

## 1. Strict Porting Rules & Merge Gates

1. **Zero frame-time regression (STRICT):** No ported change may ever regress median, 1% low, or p95 frametimes on the reference rig (`i5-13420H` 4P+4E, 16 GB RAM, `RTX 4050 Laptop 6 GB`).
2. **Preserve 4–6 GB VRAM invariants:** Steady-state `dxgi_local <= 4,700–4,850 MB` on 6 GB Series X (DLSS, FG off), `0` multi-second stalls, and `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` always passing.
3. **Backend vs. Frontend posture:**
   - **Backend:** Open to replacement if upstream's implementation is measurably cleaner and at least frame-time neutral.
   - **Frontend / Cosmetic (Overlay, Launcher, Crash Reporter):** Keep Jinx's Warm Noir F10/F9 overlay, Tauri v2 launcher, Smart Save Finder, and `crash_bundle.rs`; port upstream **concepts** selectively rather than replacing UI stacks.
4. **Verify before assuming:** Always diff actual files before porting—Jinx already carries substantial `v0.6.3` and external-repo code.
5. **Merge gate:** A change stays only if it measurably improves visuals, stability, UX, or performance with zero visual or frame-time regression.

---

## 2. Verified Ground Truth: What Jinx Already Has (Do Not Re-Port Blindly)

Code-level comparison against `larp-more-better v0.8.1` confirmed Jinx **already ships** the following systems (so only specific `v0.6.3 -> v0.8.1` deltas remain):

| Capability | Verified Jinx Location / Commit | Remaining Delta to Upstream `v0.8.1` |
|---|---|---|
| **100% Native Shaders** (no `bin\shader-replace\`) | `89bc14b` (removed 689k lines of `.dxil` replacements); **153/196** `larp-shader` `.rs` files are byte-for-byte identical to `v0.8.1`. | Only post-`v0.6.3` shader fixes & opt passes (see Bucket 1 & Bucket 3). |
| **`CS_SortRayTiles` (`a1bf269d`) & `b1317a69` sky fix** | `crates/larp-shader/tests/sort_ray_tiles.rs` (164L) | Up adds `LARP_F1_FAST_SCAN` (host wave ops behind meeting; cuts LDS from 937/896 → 681/640 dwords). |
| **4 Shadow Tile Classifiers (`eae3498e` etc.)** | `crates/larp-shader/tests/shadow_tile_count.rs` (200L) | Already present. Upstream removed leftover `idle_lds_reads.rs`. |
| **Checkerboard Intra-Wave LDS Sync (`559d9f01`)** | `crates/larp-shader/tests/one_wave_lds_race.rs` (151L) | Up tightened `one_wave_lds_race` to also check `atomicrmw`/`cmpxchg` and raised barrier counts (`1->5`, `2->4`, `1->5`)—check exact `lower.rs` delta! |
| **Submerged Volume Columns (`#90`)** | `crates/larp-shader/tests/submerged_volume_columns.rs` (61L) | Up added `WATER_TRANSMISSION` (`6871d6e4`, `a10179ab`, `926c46ba`) LDS-bounds checks (+128L). |
| **`hdr_join.rs` Shader Vignette/RenoDX Hook** | `crates/larp-shader/src/emit/hdr_join.rs` (**682L = 682L, byte-for-byte identical!**) | Shader side is already done; only `crates/larp-gpu/src/hdr.rs` (319L vs 586L) is missing `LARP_VIGNETTE_RUNTIME` / `LARP_NO_VIGNETTE`. |
| **4-Packfile Cache (`cache-v06`) & Parallel Precompile** | `89bc14b`, `5e4a8a7`: `larp-pipeline/src/{packfile.rs, cert.rs}`, `blobs_pack.rs` (639L), `precompile.rs` | Up upgraded `VICCERT1 -> VICCERT2` (trailing BLAKE3 checksum + `shader_cert.rs`) and added `blobs_pack::sink_read`/`sink_contains` (+54L, avoids recompiling blobs already in main store). |
| **NVIDIA `USER_ZERO` (`#2811`) on `USER_DATA_SPACE`** | `crates/larp-gpu/src/host.rs:2694` | Up extended `USER_ZERO` to also guard `ROOT_CBV_SPACE`, `PROMO_CBV_SPACE`, `FLAT_TABLE_SPACE`, and `quad_mask_ps` (`user_zero_rows_tests.rs`, `shader.rs`) — **this is the NVIDIA foliage flicker fix (`alfredhermesthethird`)**. |
| **Hybrid CPU Topology & `LARP_CORES=free`** | `5e4a8a7`: `thread_policy.rs` (3,093L), `placement.rs` (1,611L) | Up added `Mode::Tiers` (`LARP_CORES=tiers`) and refined 2-tier Intel hybrid auto-default to `free` (`choose_placement_plan_for_vendor`). |
| **2 MiB Large Pages Infrastructure** | `crates/larp-core/src/large_pages.rs` (892L, `SeLockMemoryPrivilege`, UAC split-token) | Up added `LARP_GUEST_LARGE_PAGES` (+154L) and launcher admin setup helper (auto-enabled only on `> 16 GB` RAM). |
| **Adaptive Incomplete-Texture Watch** | `crates/larp-gpu/src/texevents.rs` (`WATCH_BUDGET_US`, `adaptive_batch_size`) | Up adds `LARP_TEXEVENTS_OURS_ASYNC`, `LARP_TEXEVENT_THREADS`, and `#4044`/`#4312` release guards. |
| **Fast Replaced Alias-Pool Rescan (`100 ms -> 2 s`)** | `crates/larp-gpu/src/poolheap.rs` (`replaced_due`) | Up adds RR guide alias exemption (`rr_raw`) and `LARP_POOL_CLEARABLE_UAV_RTV`. |
| **MVFG, MFG Ada Unlock, RenoDX `tonemap.rs`, `opus-pure`, `zlib-rs`, `mimalloc`** | Already in `mvfg.rs` (689L), `mfg.rs` (1,159L), `tonemap.rs` (403L), `Cargo.toml` | Up adds FG Camera Mode (`dlssfg.rs` +170 matches), `LARP_HDR_BRIGHTNESS`, MFG 20/30 proxy gating (`auto` only on `>= 2x` SLFG), and `mfg_unlocker.rs` launcher installer. |

---

## 3. Four-Bucket Triage of True `v0.6.3 -> v0.8.1` Deltas

### Bucket 1 — Port Directly (High-Confidence Visual, Correctness, Stability & Zero-Cost Wins)

#### 1A. Visual & Rendering Correctness Fixes
1. **NVIDIA Foliage / Root-Constant Flicker Extension (`crates/larp-shader/src/emit/{shader.rs, bitcode/cbuffer_rows.rs, user_zero_rows_tests.rs}`)**
   - Extend Jinx's existing `#2811` `USER_ZERO` guard from `USER_DATA_SPACE` to all 4 root-bound spaces (`USER_DATA_SPACE`, `ROOT_CBV_SPACE`, `PROMO_CBV_SPACE`, `FLAT_TABLE_SPACE`) plus `quad_mask_ps`.
   - **Cache impact:** `PARTIAL` / `FULL` (verify `build.rs` registration).
2. **Far-Lamp `TextureCubeArray` (`#248` / `#129`) (`crates/larp-shader/src/emit/by_hash/cube_arrays.rs`, `by_hash.rs`, `lower.rs`)**
   - Fixes 6 point/capsule light shaders (surface, atmospheric mist, underwater) past ~80 m turning black/flickering (`LARP_CUBE_ARRAYS`, default ON).
3. **5K / Ultrawide Lighting Tiles (`#284`) & Decal Reciprocal Guard (`crates/larp-shader/src/emit/by_hash/{wide_tiles_tests.rs, by_hash.rs}`, `tests/decal_resolve_reciprocals.rs`)**
   - Prevents lighting tile wrap above `4096 px` render width (`5120x2160` / `5120x1440`) and guards `rsq`/`sqrt` on `0xc418_3d3c_bee2_8e8e`.
4. **Checkerboard / `one_wave_lds_race` Atomic Sync Check (`crates/larp-shader/src/emit/lower.rs`, `tests/one_wave_lds_race.rs`)**
   - Audit why upstream raised expected barriers in `0e64f14f`, `559d9f01`, `96ccb14e` (`1->5`, `2->4`, `1->5`) and included `atomicrmw`/`cmpxchg` in LDS race detection; port if it fixes real intra-wave shadow races with neutral frame time.
5. **Headlight Concentric Shadow Ripples — Beer `D16_S8` Depth Bias (`crates/larp-gpu/src/pipeline/host.rs:166`)**
   - `d16_bias(bias) = bias.saturating_mul(256)` when 16-bit depth (`D16_S8`) is hosted as 24-bit, gated by `LARP_D16_BIAS` (default ON). Zero frame-time cost.
6. **Vodka `#4020` Streamed Texture Complete-Guard (`crates/larp-gpu/src/mips.rs:2344`)**
   - Surgical 5-line guard in `complete()`: if `(three_d || r.shown_whole) && (!whole || c.first >= layout.desc.mips)` return early so incomplete higher-mip arrivals never overwrite a complete on-screen texture. Plus `CARD_BYTES` under `#[cfg(feature = "diagnostics")]` and unit tests (`incomplete_growth_keeps_the_complete_texture_and_its_store_entry`, `a_full_in_place_read_repairs_an_incomplete_or_coarser_texture`).
7. **Water Transmission Seams & Water Disturber Order (`crates/larp-gpu/src/draw/water.rs`, `crates/larp-hle/src/water_order.rs`)**
   - Fixes waterline seam lines (`9a33a94e28209a2f`) and per-frame water disturber foam/ripple ordering (`#217`, `LARP_WATER_DISTURBER_ORDER`, default ON).
8. **Runtime Vignette-OFF Toggle (`crates/larp-gpu/src/hdr.rs`, `apps/larp/src/hooks.rs`)**
   - Wires Jinx's already-present `hdr_join.rs` hook to live runtime toggling (`LARP_VIGNETTE_RUNTIME`, `LARP_NO_VIGNETTE`, `LARP_AIM_VIGNETTE`) eliminating sky bilateral-grid artifacts without shader recompilation.
9. **AMD FidelityFX CAS Sharpening (`crates/larp-gpu/src/cas/CAS_Main.hlsl`, `crates/larp-gpu/src/sharpen.rs`)**
   - Adds `SharpenMode::Cas` alongside NIS (`LARP_SHARPEN_MODE`, `LARP_CAS_SHARPEN`) for cleaner sharpening out of the box.
10. **DLSS / RR Correctness & Stability (`crates/larp-gpu/src/{dlss.rs, dlss/mask_combine.rs, poolheap.rs, sampler.rs}`)**
    - Live DLSS mode switching (`#305`), driver-aware RR Preset F (`rr_render_preset_for_driver`), `taa = "0"` jitter guard, `LARP_RR_SANITIZE_COLOR` (`mask_combine.rs`), RR guide exemption from alias-pool sharing, `LARP_TEXTURE_BIAS=nyquist` opt-in, and `LARP_DLSS_SR_IDLE_RELEASE` (**strictly keeping immediate release ON for `< 14 GiB` GPUs** so 6 GB VRAM is never inflated).
11. **Frame Pacing & FG Enhancements (`crates/larp-gpu/src/{pacing.rs, outputrate.rs, host/vblanks.rs, dlssfg.rs, slfg.rs}`)**
    - Single-owner shown-frame cap (`LARP_FRAME_CAP` coordinating base × FG multiplier), FG Camera Mode (`Projection` default / `Synced GPU` / `Real CPU` with non-16:9 fix), `LARP_FG_UI_ALPHA`, `16:10` (`1920x1200`, `2560x1600`) & `match_monitor` fixes.
    - **Preserve Jinx invariants:** Keep `LARP_SL_TAG_DROP_GRACE=0`, direct Skodar `hudless::presented()`, and XeFG 3.0+ `1.3.0` handshake + idle-alloc guard.

#### 1B. Stability, Crash Safety & Low-Risk CPU/Audio/Input/QoL Wins
12. **Emergency `E_OUTOFMEMORY` Single-Retry Reclaim (`crates/larp-gpu/src/cardmem/commit.rs`)**
    - Re-entrancy-safe synchronous reclaim + single retry on `E_OUTOFMEMORY` / `ERROR_COMMITMENT_LIMIT` (`LARP_COMMIT_GIVE_BACK`, default ON). Zero steady-state frame-time cost; huge safety net for 4–6 GB GPUs and 16 GB RAM.
13. **Blob Precompile Read-Through (`crates/larp-gpu/src/pipeline/blobs_pack.rs` `+54/-2` lines)**
    - Adds `sink_read` / `sink_contains` so parallel precompile workers reuse blobs already present in the main packfile instead of recompiling them.
14. **Intel `insertq` SSE2 Thunk (`crates/larp-loader/src/console_insn/insertq_thunk.rs`)**
    - Replaces faulting console SSE4a `insertq` instructions on first fault with an SSE2 thunk (`LARP_PATCH_INSERTQ`). Eliminates exception overhead on **Intel CPUs (including `i5-13420H`)** while being a no-op on AMD CPUs with native SSE4a.
15. **Hybrid CPU Placement Refinement (`crates/larp-hle/src/modules/placement.rs`)**
    - Port upstream's `Mode::Tiers` (`LARP_CORES=tiers`) and 2-tier Intel hybrid auto-default to `free` (`choose_placement_plan_for_vendor`) on top of Jinx's existing `v0.6.3` `placement.rs`.
16. **DirectStorage Inflate Working-Set Cache (`crates/larp-hle/src/modules/dstorage/inflate_cache.rs`) & Empty-Probe/Wake Skips (`dstorage.rs`)**
    - Avoids re-inflating recently decompressed zlib blocks during camera pans; keep `LARP_INFLATE_CACHE_MB` bounded conservatively for 16 GB RAM hosts.
17. **Audio & DSP Polish (`crates/larp-hle/src/modules/{dsp.rs, audio/scheduling.rs, audio/spatial.rs}`)**
    - `LARP_DSP_SILENCE_SKIP`, `LARP_AUDIO_MIXER_DEMOTE` (keep mixer below render priority), 5.1 Side→Back channel remap (`#275`, `dwChannelMask == 0x3F`). Preserve Jinx's `dsp_hooks.rs` SIMD convolver.
18. **Controller & Mixed-Input Fixes (`crates/larp-hle/src/modules/gameinput/{feel.rs, band.rs, feedback.rs, touchpad.rs, pad_camera.rs}`, `apps/larp/src/prompt_switch.rs`, `larp-game/src/prompts/steam.rs`)**
    - Sony VID `0x054C` gate for DualSense PS5 haptics (`LARP_DS_PS5_FEEL=auto`) restoring Xbox controller rumble, 3 kHz anti-buzz filter (`band.rs`), zero-rumble gate (`#17`, `feedback.rs`), DualSense touchpad map (`touchpad.rs`), additive mixed KBM + gamepad input + dynamic prompts (`#66`).
19. **Standalone Gameplay & QoL Modules (Zero Frame-Time Cost)**
    - `crates/larp-weather/` (Beer 0.13.0 varied weather, opt-in `LARP_WEATHER=varied`) + `apps/larp/src/rain.rs` (`LARP_RAIN_FIX`, `#257`).
    - `apps/larp/src/letterbox.rs` (`LARP_NO_LETTERBOX`, `#65`), `apps/larp/src/first_person_fov.rs` (60–120° FP FOV, build `1.0.2.1`), `crates/larp-hle/src/native_pause/` (Exit Game row), `crates/larp-loader/src/fixup_miss.rs` (human-readable corrupted-archive report before trap).

---

### Bucket 2 — Clean-Room Adapt (Collides with Jinx Architecture)

1. **`VICCERT2` Certification (`crates/larp-pipeline/src/cert.rs`, `crates/larp-gpu/src/shader_cache.rs`, `apps/larp/src/shader_cert.rs`)**
   - Upgrade Jinx's `VICCERT1` to `VICCERT2` (trailing BLAKE3 integrity checksum) while keeping Jinx's `pipeline/blobs.rs` per-adapter/driver/PIX scoping and `< 10 GiB` compute PSO skip intact.
2. **Completion Reaper & Proactive VRAM Trimming (`host/completion_reaper.rs`, `cardmem/trim.rs`, `rt.rs::drops_unbuilt`, `ownedslab.rs`)**
   - **Risk:** Jinx already has `larp-heap-reaper` and `mips.rs` dynamic kept limits (`192/128/48 MiB`). Running `cardmem/trim.rs` blindly could fight Jinx's `texheap.rs` compaction or contend on 4 P-core CPUs.
   - **Action:** Port `LARP_RT_DROP_UNBUILT` (`rt.rs`, AMD/Intel unbuilt TLAS safety), evaluate `completion_reaper.rs` backpressure against `larp-heap-reaper`, and extract only non-overlapping cold shadow/resource eviction from `trim.rs` behind `try_lock` + Jinx's `cardmem` tiers.
3. **Beer Raw Reflections (`crates/larp-gpu/src/rrraw/`, `rr_sun.rs`, `crates/larp-hle/src/rrtitle.rs`, `crates/larp-shader/src/emit/{sun_rr.rs, sun_alpha.rs, by_hash/rr_raw.rs, lower/rr_raw.rs}`)**
   - Major RT/RR visual win (post-cull ray capture, water/glass guides, no black chrome/mirrors, `LARP_SUN_RR`).
   - **VRAM guardrail:** Gate `rr_raw` ON only for `>= 12 GiB` presets; keep opt-in Experimental on `< 10 GiB` GPUs.
4. **Launcher & Overlay UX Concepts (Port into Jinx's Tauri v2 Launcher + Warm Noir F10 Drawer)**
   - Strict NVIDIA `2048 MiB` shader heap DRS probe + one-click admin helper (`launcher/src-tauri/src/diagnostics.rs`).
   - Preflight health checks: VBS/HVCI (only warn when hypervisor is actually running), Power Saver plan, HAGS, Windows Developer Mode, commit limit + **one-click pagefile fix**, RAM speed, and self-contained **2 MB Large Pages admin helper**.
   - Preserve manual `card_budget` across preset switches, enforce `vram_limit` in-engine, full-res Low Spec UI (`ui_half = default`), expose RenoDX HDR sliders in F10 Advanced view, optional verified **MFG-Unlocker 1.7.3** setup for RTX 20/30 users, optional `achievements.rs` toast, and `spawn_spot.rs` capture inside Jinx's crash/repro bundler.

---

### Bucket 3 — Verify & Benchmark First (Mandatory A/B Proof on `i5-13420H` + `RTX 4050 6 GB`)

Strictly opt-in / behind flags until proven frame-time neutral-or-better and VRAM-safe:

1. **NVAPI Native RT & Position-Copy Elision (`LARP_RT_NVAPI_NATIVE`, `LARP_RT_NVAPI_ELIDE_COPIES` in `crates/larp-gpu/src/{rt.rs, nvapi.rs}`)**
   - Source of upstream's **`-42%` RT pool VRAM reduction** (reads triangles natively via NVAPI instead of duplicating into the positions pool). High priority to A/B test on RTX 4050 6 GB!
2. **Barrier & Heap Flag Defaults (`crates/larp-gpu/src/perf_flags.rs`)**
   - Upstream flipped **5 flags from ON → OFF** (`LARP_HEAP_PASS_CLAIM`, `LARP_DEEP_BARRIERS`, `LARP_COPY_BATCH_BARRIERS`, `LARP_SMART_SPLIT`, `LARP_BARRIERS_SORTED_RT`) for flicker safety and flipped **`LARP_PLANE_MAIN_HEAP` OFF → ON**.
   - **Action:** Do **not** blindly flip Jinx's defaults—A/B benchmark each flag on RTX 4050 6 GB to measure exact frametime cost vs. flicker benefit (especially after porting the `USER_ZERO` foliage fix).
3. **AVX2+FMA / AVX-512 Software Occlusion Culling (`crates/larp-recomp/src/occlusion.rs`, `LARP_RECOMP_OCCLUSION`)**
   - Recompiles `CPreScanGraph` (`#12`) with AVX2+FMA fallback (applicable to `i5-13420H`). Verify 100% bit-exact parity via `LARP_RECOMP_CHECK=check` (`recomp/check.rs`), then benchmark CPU frametime.
4. **Lock-Free 64 KiB Shadow Radix Table (`crates/larp-gpu/src/shadow/radix.rs`) & `perf_flags` Hot-Path Speedups (`LARP_MIPS_READ_POOL`, `LARP_TEXHEAP_FAST_SEARCH`, `LARP_DESC_BATCH_32`, `LARP_CONST_RAW_SRV_CACHE`, `LARP_PLACED_WORDS_FAST`)**
   - Check interaction with Jinx's `port.rs` / `remake.rs` and 16 GB RAM footprint before enabling.
5. **Shader Compiler Perf Passes (`crates/larp-shader/src/emit/bitcode/opt/`)**
   - **Wave C / Vodka Bucket D (`LARP_WAVEC_OPT`, `LARP_WAVEC_BARRIERS` 6,148L, `guarded.rs`, `certain_loads.rs`, `phi_forwarders.rs`, `loop_guard_break.rs`, `use_recompute.rs`, `lds_init.rs`, `resolve_reads.rs`, `retry.rs`, `d2/vote_lut.rs`, `LARP_F1_FAST_SCAN`)**: High GPU frametime upside, must pass `dxv` + opening-scene walk visual check (strictly preserving unfused `v_mac`/`v_mad` per `AGENTS.md` §5 and upstream `docs/merge-instructions.md` §2) + GPU frametime A/B.
   - **Blackwell (`sm_120`) passes (`blackwell_reg.rs`, `sm120_picks.rs`, `hot4k.rs`)**: Keep strictly gated to Blackwell (`sm_120`) so Ada (`sm_89`) register allocation is untouched.
6. **Native SGA Recording Step 2–4B (`crates/larp-recomp/src/{sga_record, sga_step3, sga_step4, sga_step4b}.rs`, `larp-gpu/src/sga_bridge.rs`) vs. Jinx `remake.rs`**
   - Head-to-head CPU-bound benchmark on `i5-13420H` before considering replacing `remake.rs`.
7. **Default-OFF Experimental Backends**
   - `rt/ptlas.rs` (`LARP_PTLAS`), `rt/async_blas.rs` (`LARP_ASYNC_BLAS`), `LARP_GUT_DYN_COMPACTION`, `placedrt.rs`, `untile_sw4kb.rs`, `nr.rs` (DLSS 5), `gut_uma.rs`, `reverse_va.rs`, `LARP_GUEST_LARGE_PAGES` (upstream gates auto-enable strictly to `> 16 GB` RAM).

---

### Bucket 4 — Skip / Surpassed by Jinx / Known Regressive Traps

1. **Upstream `heaps.rs` (`32 MiB` Card / `16 MiB` CardTiles) & `pager.rs` (`2,880 MiB` floor)** — Surpassed by Jinx's 4–6 GB architecture (`512 KiB` fine sparse packing, `2 MiB` Card / `16 MiB` Upload, 4-tier `UPLOAD_POOL`, lazy depth twins, `AUTO_FLOOR_TINY_6G = 2,720 MiB` + console-invariant categories). **Never overwrite.**
2. **Raw Fat LTO (`--profile dist` / `--profile release-znver5`) without PGO** — Proven `+3 ms` frametime regression on hot recording loops (`AGENTS.md` §4 & upstream `docs/merge-instructions.md` §3). Keep Thin LTO unless a verified PGO pipeline proves a net win on `i5-13420H`.
3. **Proven Regressions Documented in Upstream's Own `docs/merge-instructions.md` §3 (Do NOT Port or Enable):**
   - `list/thin.rs` (`LARP_DEFER_LISTS`), `LARP_FED_DIRECT`, `LARP_LIGHTING_SPLIT`, `LARP_ZERO_GS_RECT` (`-1.9` to `-2.2 FPS`), `sendprep` / `WaitOnAddress` / `TableCache` / `EverySlotCache` / seqlocks / 64-shard `views/flat`, `LARP_SHED_DXIL` (water flicker), blanket `FAST_MATH` / `precise` stripping, or unfused `v_mac`/`v_mad` FMA contraction.
4. **Upstream `larp-ui` / `larp-ui-d3d12` / `larp-ingame-ui` / `larp-settings-core` / `lmb.toml` / Rust Desktop Launcher** — Superseded by Jinx's Warm Noir F10/F9 overlay + Tauri v2 React 19 launcher + Smart Save Finder + `crash_bundle.rs`. (Re-evaluate `larp-ingame-ui` only if native pause-menu Graphics tab is explicitly desired later.)

---

## 4. Phased Implementation Checklist

- [x] **Phase 0 — Forensic Audit & Architecture Docs:** Clone upstream `v0.8.1` outside repo (`..\upstream-lmb`), verify exact file/symbol deltas against Jinx's `v0.6.3` & external ports, write `docs/architecture.md` and `docs/upstream-audit-v0.8.1.md`, link in `AGENTS.md` and `README.md`.
- [x] **Phase 1 — Surgical Visual & Correctness Fixes (Zero/Low Risk) + `insertq_thunk.rs` & `fixup_miss.rs`:**
  - `USER_ZERO` extension (`shader.rs`, `cbuffer_rows.rs`, `user_zero_rows_tests.rs`) — NVIDIA foliage flicker
  - `cube_arrays.rs` — far lamps `#248`/`#129`
  - `wide_tiles` `#284` + decal reciprocal guard + `one_wave_lds_race` atomic check
  - `pipeline/host.rs` — Beer `D16_S8` depth-bias scaling (`LARP_D16_BIAS`)
  - `mips.rs` — Vodka `#4020` complete-texture guard (`5` lines + unit tests)
  - `draw/water.rs` + `larp-hle/src/water_order.rs` — water seams & disturber order `#217`
  - `hdr.rs` — runtime vignette-OFF toggle wiring Jinx's existing `hdr_join.rs`
  - `sharpen.rs` + `cas/CAS_Main.hlsl` — CAS sharpening
  - `blobs_pack.rs` (`sink_read`/`sink_contains` precompile reuse) + `cardmem/commit.rs` (`E_OUTOFMEMORY` single-retry reclaim)
- [x] **Phase 2 — DLSS/RR (`mask_combine`, `LARP_RR_SANITIZE_COLOR`, driver-gated RR Preset F, VRAM-safe RR guide exemption), `sampler.rs` (16x AF default + NVIDIA/Nyquist curves), & NVAPI RT VRAM Win (`LARP_RT_NVAPI_NATIVE` / `LARP_RT_NVAPI_ELIDE_COPIES`):**
  - `dlss.rs` + `dlss/mask_combine.rs` + `poolheap.rs` + `sampler.rs` (`#305` live switch, Preset F, `taa=0` jitter guard, RR guide alias exemption, `LARP_RR_SANITIZE_COLOR`, `LARP_TEXTURE_BIAS=nyquist`, `>14 GiB`-only SR idle release)
  - `pacing.rs` + `outputrate.rs` + `host/vblanks.rs` + `dlssfg.rs` (FG Camera Mode, `LARP_FRAME_CAP`, `16:10` / `match_monitor`)
  - A/B test `LARP_RT_NVAPI_NATIVE` + `LARP_RT_NVAPI_ELIDE_COPIES` (target `-42%` RT pool VRAM on RTX 4050 6 GB) & `LARP_RT_DROP_UNBUILT`
  - A/B test upstream's `perf_flags.rs` default changes (`LARP_PLANE_MAIN_HEAP` ON; `HEAP_PASS_CLAIM`/`DEEP_BARRIERS`/`COPY_BATCH_BARRIERS` flicker vs. frametime)
- [x] **Phase 3 — Intel Hybrid CPU (`thread_policy.rs`, `placement.rs`, `insertq_thunk.rs`), Audio Scheduling/Spatial/Hi-Res Pacer & AVX-512/AVX2+FMA Software Occlusion (`larp-recomp/src/occlusion.rs`):**
  - `insertq_thunk.rs` (Intel SSE4a), `placement.rs` (`tiers` + 2-tier Intel `free`), `dstorage/inflate_cache.rs`, `dsp.rs` silence skip + `audio/{scheduling,spatial}.rs`
  - A/B test `larp-recomp/src/occlusion.rs` (AVX2+FMA `CPreScanGraph` with `=check` parity) and `shadow/radix.rs`
- [x] **Phase 4 — Input, Weather, QoL & `VICCERT2`:**
  - Sony-gated DualSense PS5 haptics (`feel.rs`, `band.rs`, `feedback.rs`, `touchpad.rs`), Xbox rumble fix, live mixed-input prompts + Steam glyphs (`larp_formats::abc`, `prompts/steam.rs`, `prompt_switch.rs`, `gameinput::LastInput`)
  - `crates/larp-weather` (`LARP_WEATHER=varied`), `rain.rs`, `letterbox.rs`, `first_person_fov.rs`, `native_pause/`, `fixup_miss.rs`, `dstorage/inflate_cache.rs`, `VSH4` + `VICCERT2` (`shader_cert.rs`)
- [x] **Phase 5 — Shader Optimizer Passes, Beer RR, Bounded Reaper & Launcher UX:**
  - Bucket D shader IR optimizer passes (`LARP_WAVEC_OPT`, `LARP_FAST_FP`, `LARP_FLM3_FAST`, `LARP_WAVE_FAST_SKIP`, `LARP_F1_FAST_SCAN`, `wavec_barriers.rs`, `guarded.rs`, `certain_loads.rs`) + Blackwell-gated `sm_120` passes
  - Full Beer RR (`rrraw/`, `rr_sun.rs`, `rrdecode.rs`, `rrhit.rs`, `rrtitle.rs`, `rtultra.rs`; opt-in `LARP_RR_RAW=arm|1`, default-on `LARP_SUN_RR`) & Bounded COM Completion Reaper (`host/completion_reaper.rs`, `LARP_HOST_BOUNDED_REAP`)
  - Tauri Launcher preflight checks (GPU-tiered `1024/2048 MiB` NVIDIA DRS heap probe, VBS/HVCI, Power Saver, 2 MiB Large Pages detection + additive Win32 LSA grant helper, one-click 16–32 GB Pagefile admin helper, and full UI/F10 exposure for all ported controls)
