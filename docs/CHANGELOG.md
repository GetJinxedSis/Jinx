# Jinx Engineering Changelog & Findings

This document is the canonical technical changelog for the **Jinx (`v0.5.1`-based)** runtime and desktop launcher.

## Reference Environment & Guardrails

- **Baseline**: Fork of [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) v0.5.1 (upstream commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`).
- **Build Profile**: Always `--release` (Thin LTO) with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`. Fat LTO (`--profile dist`) regressed frametimes by `+3 ms` and is prohibited.
- **Reference 6 GB Test Rig**: Windows 11 x64, Intel Core i5-13420H (4 P-cores + 4 E-cores, 16 GB RAM), NVIDIA RTX 4050 Laptop 6 GB (`5,152 MB` DXGI local budget, `4,830 MB` target, Resizable BAR).
- **Hard Invariants**:
  - Preserve `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` (`crates/larp-gpu/src/pipeline/blobs.rs`).
  - Preserve unfused RDNA2 `v_mac_f32` / `v_mad*_f32` semantics and `memo.find(...) && shadow.fed()` in `table_constants` (`draw.rs`).
  - Preserve the 6 GB unified auto stream pool floor (`AUTO_FLOOR_TINY_6G = 2,720 MiB`) in `pager.rs`.

---

## Release & Optimization History

### v0.6.0 — PS5 Pro 6 GB VRAM Residency, Native Per-Action `bindings.ini`, `F12` Benchmarks & Launcher Overhaul
*Shader cache impact: **NONE**.* See [`docs/ps5-pro-6gb-vram-optimization.md`](ps5-pro-6gb-vram-optimization.md) for the complete 5-run telemetry progression, audit breakdowns, disproven dead ends, and deferred next steps.

- **Shared-Pool RR Guide Exemption Fix (`crates/larp-gpu/src/dlss.rs`, `poolheap.rs`):** Narrowed `is_rr_guide_target_for()` to live `dlss::raw_render()` (`+16 px` cushion, snapshotted on `Layout`) and disabled `rr_guide_exempt()` when `cardmem::share_pool()` is `true` (matching `rrtitle.rs:103`, where `rrraw` is unconditionally off with `reason=alias_pool_shared`). Returned 36 previously exempted RGBA8 RTs into the shared alias pool (`603 → 639` members, `2,032 MB` packed into `603 MB`, `rt_ds` `637 → 512 MB`, `rr_exempt_n=0`).
- **Single-Slot `mask_combine` Ring on `<= 12 GiB` (`crates/larp-gpu/src/dlss/mask_combine.rs`):** Added `LOW_VRAM_MIB = 13_312` to `ring_depth_for()` matching `rrdecode.rs` on the same single `DIRECT` queue (`Pool::Sharpen` `47 → 41 MB`).
- **`LARP_UI_HALF=1` 4K UI DSV Halving & Viewport/Clear-Rect Fix (`crates/larp-gpu/src/ui_half.rs`, `draw.rs`, `list.rs`):** Fixed the 2× zoom/clipping bug caused by `rescales([plain=1, halved=1]) -> false` when a halved `1920x1080` UI RTV paired with a plain DSV; now halves committed `3840x2160 f19/20 fl0x2` UI DSVs, switches to `rescales_targets(rtv, DepthAttachment)`, wires `half_ui()` into graphics `ExecuteIndirect`, and halves clear `RECT`s (`-46 MB` gameplay / `-93 MB` boot).
- **Proactive `< 7 GiB` `texheap` Compaction & Target-Gated Sparse Unmap (`crates/larp-gpu/src/mips.rs`, `sparse.rs`):** Added `compact_urgent_for_card()` (`over_target && frag >= 64 MiB` or `frag >= 160 MiB` at any usage, `COMPACT_HEAP_COOLDOWN` `120 s → 30 s`) and `idle_us_for()` (`2.0 s → 0.5 s` sparse idle unmap dwell once `used >= target()` on `< 7 GiB`), preventing high-action `kept_mips → 3 MB` collapses and blurry textures.
- **Audit & Log Cleanup (`crates/larp-gpu/src/poolheap.rs`, `resource.rs`, `host.rs`):** Added audit-only `wholes_overlap_top_mb` / `tile_holes_mb` (ruling out a `poolheap` DS packer rewrite: max `11 MB` yield, `0` holes) and `uav(drawn/nodraw)` in `twin_audit()` (proving `42/42` = `82 MB` twins are UAV-bound), and changed `PRECISE_COPY_STATS` `.load()` to `.swap(0)` at `debug!` to stop 1 Hz log spam.
- **Verified PS5 Pro Hardware Results (6 GB RTX 4050, 1080p DLSS-RR Balanced + Skodar 2x FG):** `dxgi_local` med `5,161 → 4,749 MB` (`-412 MB`), `OVER_BUDGET` census `51.9% → 5.9%` (`0/28` above `4.5k` draws), GPU busy `88% → 98%`, `draws >= 2,500` `21.3 fps` (`p50 45.5 ms`, `p95 53.3 ms`), `geom` peak `724 → 493 MB` (`-231 MB`), compaction churn `~2.6×` lower, `0` pager refusal storms, and zero blurry textures.
- **Native Per-Action `bindings.ini` Mapper & Persistent Stick Controls (`crates/larp-hle/src/native_keys.rs`, `mouse.rs`, `mousehook.rs`, `gameinput.rs`, `vehicle.rs`, `docs/bindings.rdr2.ini`):** Added direct RAGE 9 `INPUT_*` action binding (858 JOAAT hashes, build `1.0.2.1`, `LARP_NATIVE_KEYS`, `LARP_BINDINGS_INI`) with an RDR2-adapted preset (`packaging/frontier-launcher/bin/presets/rdr2.ini`), mouse auto-capture with `F6` toggle, and persistent radial-stick minigame modes (`INPUT_LOCKPICK_*` auto, hold `Alt`, `F4` cycle, `MMB` recenter).
- **`F12` Benchmark Capture, `F10` Emergency VRAM Trim & Expanded Settings Wiring (`crates/larp-gpu/src/overlay/bench.rs`, `overlay/*`, `cardmem.rs`, `nvapi.rs`, `apps/larp/src/run.rs`, `crates/larp-hle/src/settings/*`):** Added zero-idle-cost `F12` timed benchmark capture exporting JSON + CSV into `<logs>/benchmarks/`, one-click `F10` Emergency VRAM Trim (`cardmem::emergency_vram_trim()`), and `settings.ini` wiring for `rt_ultra` modes (`off`/`auto`/`crisp`/`max`/`raw`), `rt_gi_ultra`, `sun_shadows_above_medium`, `water_disturber_order`, and `ui_half`.
- **Jinx Launcher Overhaul (`launcher/`):** Added `LibraryStage`, `SettingsStage`, `TelemetryStage`, `BenchmarkCompare`, `CommandPalette`, `ConflictBanner`, and `launcher/src-tauri/src/live.rs` (native DXGI GPU detection, Focus/Stop session lifecycle, incremental `play.log` streaming, F10 user-preset export, F12 benchmark run loader, and 1-click GPU auto-tuner).
- **Launcher Layout Overhaul & Window State Persistence (`launcher/`):** Persisted window geometry (`windowWidth`, `windowHeight`, `windowX`, `windowY`, `windowMaximized`) in `jinx-cache.json` with restore-before-show monitor clamping (`1200×740` default, `960×620` min) and a custom titlebar Maximize/Restore toggle; replaced Telemetry, Library, and Settings sidebars with a horizontal `SubNavBar` (`max-w-[1280px]`); added CSS `@container` 2-column grids (`@3xl:grid-cols-2`) and conditional decluttering across Configure panels, a `Native`/`Legacy` switcher in `ControlsPanel`, an adaptive Play Hub with a Rig & Session snapshot card and responsive grid Preset Dock, and a merged 2-column `Settings → Health & Rig` dashboard.

### v0.5.0 ? Series X CPU Frame-Time Overhaul, 4?6 GB Low-VRAM Packing, Raw RT Reflections, `VSH4`/`VICCERT2` Cache, Dynamic Weather & Pre-Flight Suite
*Shader cache impact: **FULL** when upgrading from `v0.4.0` (`VSH4` record format + `VICCERT2` incremental certificates allow migrating unchanged shaders cleanly); **NONE** for incremental runtime builds already on `VSH4`.*
See [`docs/frametime-and-cpu-optimization-findings.md`](frametime-and-cpu-optimization-findings.md) and [`docs/vram-and-streaming-findings.md`](vram-and-streaming-findings.md) for complete benchmarks, profile hotspots, and disproven experiments.

#### 1. Series X CPU Frame-Time Optimization & Profile-Driven Hot Paths
- **Default-ON Native Flat Descriptor Tables (`crates/larp-gpu/src/port.rs`):** Promoted `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, and `LARP_FED_PLACED_ONCE` to default-ON with `LARP_TABLE_NATIVE`, jumping native stage adoption from **`0.0%` (`0 / 18.87M`) to `99.52%` (`20.95M / 21.05M`)** and cutting `rec.stand` (`9.59 ? 0.88 ms`) and `rec.tbl` (`12.07 ? 7.03 ms`). Gated `stage_bound` / `HOT_SHARED` telemetry behind `LARP_NATIVE_COUNTS=1` or `=check`.
- **64-Sharded `O(1)` Descriptor Reverse Index (`crates/larp-gpu/src/descriptor/host.rs`):** Replaced `HostHeap::by_table_entry`'s single global `Mutex<HashMap<u32, Vec<(u32, u64)>>>` (burning **`1.049 billion`** linear `contains`/`retain` iterations per 90 s in LLVM IR profiling) with 64 cache-line-aligned shards using `FastMap<u32, ReverseBucket>` (`Small(Vec)` `<= 8` ? `O(1)` `Large(FastSet)`), excluding `REMADE_AWAY`.
- **Zero-TLS Staging Fast Path & Gated Release Telemetry (`descriptor/stage.rs`, `port.rs`, `draw.rs`, `host.rs`, `host/slow_submit.rs`, `rt.rs`, `perf_flags.rs`, `apps/larp/src/remake.rs`):** Eliminated `~346M` `QUICK_DYNAMIC` TLS swaps via register-returned `stage::fast_with_dynamic`, gated `~330M` `remake::Count` TLS bumps behind `LARP_REMAKE_COUNTS` (default OFF, auto-ON in `=check`), gated hot-path release QPC clocks behind `LARP_SUBMIT_PHASE_CLOCKS` (default OFF), defaulted dead 0-hit `LARP_FAST_BIND` to OFF, and promoted 9 verified lock-free/shadow/heap/submit flags (`LARP_WHOLE_ATOMIC`, `LARP_SHADOW_FAST_LOOKUP`, `LARP_PLANE_MAIN_HEAP`, `LARP_ECL_COALESCE`, `LARP_SUBMIT_POST_OFFLOAD`, `LARP_ASYNC_METER`, `LARP_PRECISE_COPY_WAIT`, `LARP_FAST_VALUE_WATCH`, `LARP_FIX_BOUND_SPLIT_RENDER_RES`).
- **4P+4E Hybrid Topology Partition Fix (`crates/larp-hle/src/modules/placement.rs`):** Fixed `hybrid_plan()` to include `tier_c != allowed` on 4P+4E CPUs (e.g., i5-13420H).
- **Verified Series X Hardware Gains (6 GB RTX 4050 + i5-13420H, Frozen Save, FG Off):**
  - **Overall:** `20.82 ? 22.82?22.88 fps` (`48.03 ? 43.71?43.82 ms`), median `p50` `46.2 ? 42.4 ms`, `p95` `59.1 ? 54.2 ms`, `flight to_ph` `9.0 ? 5.4 ms` (`-40%`), median GPU busy `92% ? 96%`, peak VRAM **`4,659 / 5,152 MB`** (`0 OVER_BUDGET`).
  - **Heavy draw spikes:** `4.5?6k` draws improved `50.1 ? 45.9 ms` (`p95 65.2 ? 55.2 ms`, GPU busy `82% ? 96%`); `~8k`-draw peaks improved **`59.5 ? 41.3 ms`** (`-18.2 ms` avg, `p95 -24.0 ms`).

#### 2. 4 GB & 6 GB Low-VRAM Sparse Packing, Pager Tuning & Frame-Gen Memory Savings
- **Fine Sparse Packing & Pool Tightening (`heaps.rs`, `pieces.rs`, `rt.rs`, `sparse.rs`, `staging.rs`, `allocators.rs`, `host.rs`, `mips.rs`, `texheap.rs`):** Packed `128 KiB` geometry/RT sparse chunks into `512 KiB` heaps on `< 7 GiB` GPUs with `<= 16 KiB` small-piece isolation, ReBAR-safe `4/8 MiB` upload arenas (`< 5 GiB` `24/12 MiB` `UPLOAD_POOL` tier), over-budget affine command-allocator trimming (`HOMES`), pipelined `EndedSweepGate`, `O(N)` `scan_from` mip eviction with `PROTECTED_MIN_SLOTS` floor, and release-safe `tex_diag (30s)` telemetry.
- **Streaming Pager Floor & Telemetry (`pager.rs`):** Locked `AUTO_FLOOR_TINY_6G = 2,720 MiB` with proportional `cat[0]` scaling and console-invariant categories (`cat[3, 4, 6, 8]`), added opt-in `LARP_PAGER_CPU_OFF_BUDGET=1` for 4 GB A/B testing, and extended refusal telemetry with `[cpu=... gpu=... other=... cpu_off=... map_ref=... small_ref=...]`.
- **Direct Skodar HUDLess Reuse & XeFG 3.0+ Handshake (`dlssfg.rs`, `hudless.rs`, `xefg.rs`, `cardmem.rs`, `skodar.rs`, `slfg.rs`):** Tagged `hudless::presented()` directly in `COPY_DEST` (`-72 MB`), gated `xefg::on()` on active multiplier `>= 2x` (`-120?180 MiB` when off), added `xefgAILSetAppXeFGVersion` (`1.3.0`) unlocking XeSS FG 3x/4x, and prevented Streamline from overriding explicit non-DLSS generators.

#### 3. Native Shader Engine, `VSH4`/`VICCERT2` Cache, NVAPI RT & Bounded COM Reaper
- **Shader Translator, Visual Fixes & `VSH4`/`VICCERT2` (`crates/larp-shader/`, `crates/larp-pipeline/`, `shader_cache.rs`, `shader_cert.rs`):** Added `USER_ZERO` foliage flicker fix across all 4 spaces + `quad_mask_ps`, distant `TextureCubeArray` lamp lighting (`#248`), 5K/ultrawide lighting tiles (`#284`), decal reciprocal & `one_wave_lds_race` atomic sync guards, `WATER_TRANSMISSION` bounds checks, Bucket D IR optimizer passes (`LARP_WAVEC_OPT`, `LARP_FAST_FP`, `LARP_FLM3_FAST`, `LARP_WAVE_FAST_SKIP`, `LARP_F1_FAST_SCAN`) preserving unfused `v_mac`/`v_mad`, `VSH4` cache records, and `VICCERT2` BLAKE3 migration (`jinx.exe shader-cert`).
- **NVAPI Op98 RT, Bounded COM Reaper & Safety (`rt.rs`, `nvapi.rs`, `host/completion_reaper.rs`, `cardmem/commit.rs`, `occlusion.rs`, `insertq_thunk.rs`, `sharpen.rs`, `dstorage/inflate_cache.rs`):** Added NVAPI op98 native RT triangle-vertex fetch + positions-pool elision (`-42%` RT pool VRAM), bounded off-thread COM completion reaper (`LARP_HOST_BOUNDED_REAP`), emergency `E_OUTOFMEMORY` single-retry reclaim (`LARP_COMMIT_GIVE_BACK`), `D16_S8` depth-bias scaling (`LARP_D16_BIAS`), complete-texture guard, water seams & disturber ordering (`LARP_WATER_DISTURBER_ORDER`), FidelityFX CAS sharpening, runtime aim-vignette toggle, AVX2+FMA software occlusion (`LARP_RECOMP_OCCLUSION`), Intel SSE4a `insertq` SSE2 thunk (`LARP_PATCH_INSERTQ`), DirectStorage inflate cache, and audio silence-skip / 5.1 channel remap.

#### 4. Raw Ray-Traced Reflections & Sun-Shadow Coordination
- **Raw Reflection Guide Chain (`rrraw/`, `rr_sun.rs`, `rrdecode.rs`, `rrhit.rs`, `rrtitle.rs`, `rtultra.rs`):** Added opt-in raw reflection ray + surface/glass/water guide pipeline (`LARP_RR_RAW=off|arm|1`, `LARP_RR_RAW_TITLE`) feeding DLSS Ray Reconstruction directly, paired with default-on `LARP_SUN_RR` sun-shadow denoising coordination, continuous `LARP_DLSS_RR_MASK`, `LARP_RR_SANITIZE_COLOR` HDR firefly/NaN protection, unconditional `list.take_after_signal` drain, `barriers::holds` UAV coverage, and UAV-flag-gated `card_copy` barriers.

#### 5. Dynamic Varied Weather, Live Mixed-Input Prompts & QoL
- **Built-In Varied Weather & Rain Fix (`crates/larp-weather/`, `weather.rs`, `rain.rs`):** Added dynamic varied weather (`LARP_WEATHER=off|fix|varied`, `LARP_WEATHER_VARIANCE=low|medium|high|extreme`) and free-roam rain fix (`LARP_RAIN_FIX`).
- **Live Mixed-Input Prompts & DualSense Touchpad (`larp-formats/src/{abc,gfx}.rs`, `prompts/steam.rs`, `prompt_switch.rs`, `gameinput/touchpad.rs`, `mapmouse.rs`, `native_pause/`, `letterbox.rs`, `first_person_fov.rs`):** Added live Scaleform button prompt rewriting (`Looks::Live`), Steam Deck/Controller glyphs (`LARP_PROMPTS=steam`), 400 ms debounced mixed-input switching (`LARP_MIXED_INPUT`), Sony VID `0x054C` DualSense feel gating (`LARP_DS_PS5_FEEL`), touchpad map pan & two-finger pinch zoom (`LARP_DS_TOUCHPAD_MAP`), native pause Exit Game, `LARP_NO_LETTERBOX`, and 60?120? first-person FOV.

#### 6. Jinx Launcher Pre-Flight Health Suite, Two-Way `F10` Sync & Minidump Fix
- **Pre-Flight System Health & Unified Sync (`launcher/`, `settings/{extra,look}.rs`):** Added live checks for VBS/HVCI Memory Integrity, Windows Power Plan, 2 MiB Large Pages (`SeLockMemoryPrivilege`), and GPU-tiered NVIDIA DRS shader heap targets (`1024 MiB` on `< 9.5 GB`, `2048 MiB` on `>= 10 GB`), plus one-click elevated **Fix Pagefile** and **Grant Large Pages** helpers. Unified `collect_f10_ini_updates()` across Apply and Play, exposed all new rendering/weather/input/reaper controls across both Warm Noir `F10` and Jinx Launcher, and fixed `MINIDUMP_EXCEPTION_INFORMATION` `#[repr(C, packed(4))]` packing in `crash_bundle.rs` to eliminate x64 `MiniDumpWriteDump` access violations.

### v0.4.0 — Warm Noir F10/F9 Overlay, First-Class XeSS FG, Live DLSS Preset Sync & Crash Bundler (`56faa38`)
- **Warm Noir & Champagne Gold In-Game Overlay (`crates/larp-gpu/src/overlay/`, `crates/larp-hle/src/settings/look.rs`, `modules/gameinput/mouse.rs`)**:
  - Retired the legacy Darner plum screen and ASCII monospace medium panel in favor of a docked right/left **F10 Side-Drawer** with **Basic / Advanced** toggle (DLSS quality, live `dlss_preset`, RR mode/preset, sharpening, and frame generation in Basic), active pipeline header badge, non-Intel XeFG 2x cap note, one-click **Apply & Relaunch** banner, and full mouse + keyboard + gamepad input capture.
  - Upgraded **F9** to an obsidian-glass **Compact Pill** (FPS, FG screen FPS, frametime, 1% low, active badge, embedded VRAM bar) and **Telemetry Deck** (120-frame rolling frametime sparkline with 16.6 ms guide line, 1%/0.1%/Max lows, GPU busy + copy bandwidth, Commit RAM, stacked VRAM gauge vs. target/budget with pool breakdown, shared sysmem row, and pipeline compile counts).
  - Added non-blocking **Top-Right Status Toasts** (auto-repositioning top-left when the right F10 drawer is open) and a slim Warm Noir shader compilation progress strip (`toasts::show_pipeline_progress`).
- **Unified `settings.ini`, First-Class XeSS FG & Live DLSS Preset (`crates/larp-game/src/settings.rs`, `crates/larp-gpu/src/{xefg.rs, dlssfg.rs, dlss.rs, host.rs}`, `crates/larp-hle/src/settings/`, `apps/larp/src/run.rs`)**:
  - Added `frame_generator = xess` (`6.0`) and live `dlss_preset = auto | a..o` (`When::Now`). Replaced the disconnected `LARP_XESS_FG` boot lock with live `Off / 2x / 3x / 4x` toggling (`xefgSwapChainSetEnabled` + `xefgSwapChainSetNumInterpolatedFrames`), history reset, and 2x cap tracking.
  - Unified runtime/overlay start options inside `settings.ini` `[jinx]` with `EXIT_RELAUNCH = 42` for launcher-managed relaunches, and updated `dred_on()` so `LARP_D3D12_DRED=0` cleanly disables DRED.
- **Remote-Ready Crash Logger & Launcher Crash Reporter (`crates/larp-loader/src/{crash_bundle.rs, crash.rs, stacks.rs}`, `launcher/src-tauri/src/crash_bundle.rs`, `launcher/src/components/CrashReporterModal.tsx`, `launcher/src/App.tsx`)**:
  - Added a fixed 256 KB zero-allocation `flight.mmap` ring buffer (`JNXFLGT1`) recording PID, heartbeat, VRAM used/budget, active upscaler/FG badges, phase, last 64 title lines, and 512 event records.
  - Unhandled exceptions, panics, and fatal GPU/OOM failures write `data/<title_id>/crashes/crash-<unix>-<hash>/` with PII-redacted `crash-report.md` & `crash.json`, registers, 32 instruction bytes at `RIP`, all-thread stack traces, loaded DLL table, `play-tail.log`, optional Aftermath dumps, and `crash.dmp` (`MiniDumpWriteDump`, toggleable via `LARP_CRASH_MINIDUMP=0`).
  - Added a launcher child-process watcher that auto-syncs `settings.ini` and relaunches on exit code `42`, synthesizes crash bundles from `flight.mmap` + `play.log` on hard exits bypassing VEH (e.g., `0xC0000409`), and opens a Warm Noir **Crash Reporter Modal** with toggleable `crash.dmp` inclusion in shareable ZIP exports plus a pluggable `CrashUploadTransport` interface.

### 6 GB VRAM Budgeting, Lazy Depth Twins, Off-Thread Heap Reaper & Pager/FG Stability (`d936d7c`)
Comprehensive VRAM reduction and stability overhaul targeting steady-state `<= 4,700–4,850 MB` on 6 GB discrete GPUs with lossless visuals and zero frametime regression:

- **Lazy-on-UAV Depth Twins & Disjoint Aliasing (`resource.rs`, `barriers.rs`, `descriptor.rs`, `poolheap.rs`)**:
  - Deferred non-MSAA depth UAV twin creation until a real UAV write activation occurs, and aliased disjoint twins inside `TwinHeap`.
  - **Measured impact**: `100%` precision (`51/51` activated twins touched, `0` wasted), reclaiming **`-194 MB`** in `tex_sub[twin]`.
- **Low-VRAM Heap & Pool Sizing (`heaps.rs`, `host.rs`, `pieces.rs`, `rt.rs`, `port.rs`, `allocators.rs`, `card_pool.rs`)**:
  - Sized `< 7 GiB` heaps to `2 MiB` (`Kind::Card`), `16 MiB` (`Kind::Upload`, with `5 s / 0 s` VRAM-pressure trim), `512 KiB` (`CardCompactSlabs`), and `256 KiB` (`CardTiles`, `CardRtTiles`, `CardRtStructTiles`).
  - Added VRAM-tiered `UPLOAD_POOL` caps (`48 MiB` cap / `24 MiB` soft / `120` idle frames on `< 7 GiB`) while retaining native write-combined `D3D12_HEAP_TYPE_UPLOAD` (A/B testing proved `CUSTOM + WRITE_BACK + L0` caused `+4.4 ms` median / `+11.5 ms` p95 PCIe snoop stalls on ReBAR GPUs and was removed).
  - Implemented 3-bucket + `4 MiB` arena-locality packing in `pieces.rs`, top-down TLAS array segregation in `rt.rs`, `port::VERSIONS = 5` + `INDIRECT_ARGS_SPARE` pooling (locking `Pool::Bind` at **`49 MB`** with zero creep), and low-end command-allocator caps.
- **Off-Thread WDDM Heap Reaper (`heaps.rs`)**:
  - Moved `ID3D12Heap::Release()` in `put_back()` onto a dedicated `larp-heap-reaper` thread and retained 16 transient dwell spares (`4 MiB` max per kind) for `256 KiB` tile heaps, cutting submit-thread `small_send` / `most` spikes by `49–95%`.
- **Dynamic Kept-Mip Policy & Adaptive Compaction (`mips.rs`, `keptagain.rs`, `texheap.rs`)**:
  - Added `effective_kept_limit` (`192 MiB` normal → `128 MiB` over target → `48 MiB` at critical budget) preserving the `48 MiB` `LARP_KEPT_AGAIN` hot working set, fragmentation-aware critical trim (`trim_free_bytes`), immediate over-target empty-block drain in `texheap.rs`, and calm `64`-submit compaction that boosts to `24`-submit only when over budget with `>= 160 MiB` fragmentation.
- **Undispatched Compute PSO Skip (`pipeline/blobs.rs`, `pipeline/make.rs`)**:
  - Skipped hydrating undispatched cached compute PSO blobs during startup warmup on `< 10 GiB` GPUs (`1,362` unused compute PSOs skipped; opt out via `LARP_KEEP_ALL_COMPUTE=1`).
- **Streaming Pager Self-Stall Fix & Console-Invariant Categories (`pager.rs`)**:
  - IDA inspection of `xmem_set_stream_budgets` (`sub_142479690`) showed categories `[3, 4, 6, 8]` (`80 / 100 / 8 / 1 MiB`) are identical on Series S and Series X; `pager.rs` now preserves them intact instead of slashing them to `46%` on Series X.
  - IDA inspection of `sub_142590E60` proved RAGE runs `free_map` and `alloc_map` sequentially on the same streaming thread; replaced the `1 ms` per-refusal sleep with non-blocking yields plus a `256`-refusal breather (reset on `free_map`) and added `[cpu=...MB gpu=...MB]` telemetry.
- **Cutscene DLSS Frame Generation Stability (`slfg.rs`)**:
  - Changed `LARP_SL_TAG_DROP_GRACE` default from `2 → 0` so untagged cutscene/menu frames toggle `DLSSG_OFF` cleanly in `~0.1 ms` instead of passing nulled depth/motion-vector tags into `dlfgPresent`.
- **Verified End-to-End Hardware Results (Series X on 6 GB RTX 4050)**:
  - **Steady-state `dxgi_local` (FG off)**: `5,267 MB` baseline (`100%` OB) → **`4,828 MB`** (`-439 MB` median, `1/31` brief OB tick).
  - **Full-mission `layer_card`**: `4,463 MB` baseline → **`4,117–4,124 MB`** (`3,998 MB` at mission completion).
  - **Multi-second stalls (`> 1,000 ms`)**: `13.6–15.8%` (`2.4–5.8 s` worst) → **`0.0%` (`0` stalls `> 1 s`)** across full 19.5-minute (FG off) and 23.8-minute (DLSS-RR + FG 2x) mission runs, with `0` crashes, `0` GPU/Streamline errors, and `0` softlocked cutscenes/sequences (`to_phases` max dropped from `936 ms` to `18.5–37.1 ms`).

### Jinx Launcher Desktop App & Smart Save Finder (`a495518` – `7d7a270`)
- Built the native Tauri v2 + React 19 + Tailwind v4 **Jinx Launcher** (`launcher/`) with `Play`, `Configure`, `Telemetry`, `Library`, and `Settings` tabs.
- Added curated Series S, Series X, and PS5 Pro presets with JSON import/export and bidirectional `settings.ini` / `F10` menu sync.
- Added guided DLL & runtime component installers/status checks and system health diagnostics.
- Added an **Advanced CPU & Runtime Flags** section with non-destructive env toggles, bulk `KEY=VALUE` paste/edit, and Reset to Defaults controls.
- Added **Smart Save Finder** (`launcher/src-tauri/src/saves.rs`, `SavesPanel.tsx`): auto-discovers extracted save folders, ranks candidates by progression and timestamp, displays the active save pill on the `Play` tab, and supports one-click save switching.

### CPU Render-Layer Remake, Native Tables, Async SIMD DSP & Default Enablement (`37be305` – `7623778`)
- Added `tupdate` prefetching, render-record pool expansion, and `poolfull` guard (`larp-recomp`).
- Ported title render-layer remake and direct GPU state bridge (`apps/larp/src/remake.rs`), per-PSO bind plans (`LARP_BIND_PLAN`), render-target deduplication (`LARP_HOST_DEDUPE`), plain/ported views (`LARP_PLAIN_VIEWS`, `LARP_PORT_FILL`, `LARP_ONCE_WIDE`, `LARP_REMAKE_WORDS`), and native descriptor tables (`LARP_BUFFER_SEQ_ISOLATE`, `LARP_TABLE_NATIVE`, `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`).
- Ported parallel deferred command-list recording (`LARP_DEFER`) and hybrid slow-first worker placement (`LARP_XLATE_PLACE`).
- Ported async SIMD audio convolver (`LARP_CONV_SIMD`, `LARP_DSP_AHEAD`) and subrender LPT / head-first / early-wake / unlock-wake scheduling (`apps/larp/src/subrender.rs`).
- Enabled the verified CPU-layer, native-table, SIMD DSP, and unlock-wake optimizations by default (`7623778`).

### Tiled Alias-Pool Buffers & Low-End Heap Foundations (`47fef9e` – `5a9441d`)
- Implemented tiled alias-pool buffers in a shared tile heap (`poolheap.rs`) synchronized behind `tiles_fence`, enabled by default (`LARP_ALIAS_TILED_BUFFERS=1`).
- Tightened initial `< 7 GiB` `Kind::Card` and `CardRtTiles` heap sizing to prepare for the full 6 GB VRAM budgeting pass.

### Standalone Jinx Repository & `jinx.exe` Branding (`v0.5.1`)
- Established the standalone Jinx repository from the verified `v0.5.1` CPU/submit-optimized baseline (`aa21c90`, built cleanly on `b159343`).
- Renamed the output executable and CLI identity to **`jinx`** (`jinx.exe`) via `[[bin]] name = "jinx"` in `apps/larp/Cargo.toml`, keeping internal `larp-*` workspace crates unchanged.
- Added `scripts/build-deploy.ps1`, consolidated documentation, and codified engineering guardrails in `AGENTS.md` and `CONTRIBUTING.md`.

### Early Submit-Thread, Descriptor Staging & ReBAR Optimizations (`b159343` – `aa21c90`)
- **Lock-Free ReBAR Fed-Heap Submit Path (`heapfeed.rs`) & `pieces.rs` Lock Split**: Dropped `sub_small(heap)` from `1.03–3.36 ms` to `0.00 ms` and `sub_small(pcs)` by `>95%`.
- **Single-Pass Descriptor Staging & Per-List PSO Caching**: Replaced two-pass lookup with `stage::take_or_quick` and per-list `kept_psos` caching, cutting `rec(bind)` from `23–34 ms` to `17.5–21.9 ms`.
- **Async-Compute Prelude Fence Split & Non-Blocking Mip Trim**: Submitted copy preludes immediately before heavy graphics lists to eliminate `25.7 ms` async-compute waits, and removed `MIPS.lock()` contention spikes (`>350 ms` → `0.09–0.15 ms`).
- **Zero-Allocation Range Promotion & Release Telemetry**: Zero-allocation `PromoReaches`, bounded vertex buffer loops, and release-mode spike / cross-queue wait telemetry.
