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

### Unreleased — Series X CPU Frame-Time Optimization, Sharded `O(1)` Descriptor Reverse Index & Native Flat-Table Defaults
*Shader cache impact: **NONE** (pure host CPU/runtime changes; existing `VSH4` shader cache and Windows pipeline blobs remain 100% warm).*
See [`docs/frametime-and-cpu-optimization-findings.md`](frametime-and-cpu-optimization-findings.md) for the full sterile Series X A/B matrix, LLVM profile hotspots, and reverted experiments.

- **Default-ON Native Flat Descriptor Tables (`crates/larp-gpu/src/port.rs`)**:
  - Promoted `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, and `LARP_FED_PLACED_ONCE` to default-ON whenever `LARP_TABLE_NATIVE` is active (resolving a `0 / 18.87M` stage refusal where native word buffers were allocated without flat-table binding) and gated `stage_bound` / `HOT_SHARED` stats behind `LARP_NATIVE_COUNTS=1` or `=check` modes. Lifted native stage adoption to **`99.52%` (`20.95M / 21.05M`)**, cutting `rec.stand` (`9.59 -> 0.88 ms`) and `rec.tbl` (`12.07 -> 7.03 ms`).
- **Promoted Verified Lock-Free Shadow, Heap & Submit Flags (`crates/larp-gpu/src/{perf_flags.rs, queue.rs}`)**:
  - Promoted 9 hardware-verified, visually lossless flags to default-ON (`LARP_WHOLE_ATOMIC`, `LARP_SHADOW_FAST_LOOKUP`, `LARP_PLANE_MAIN_HEAP`, `LARP_ECL_COALESCE`, `LARP_SUBMIT_POST_OFFLOAD`, `LARP_ASYNC_METER`, `LARP_PRECISE_COPY_WAIT`, `LARP_FAST_VALUE_WATCH`, `LARP_FIX_BOUND_SPLIT_RENDER_RES`).
- **Gated Always-On Release Hot-Path Telemetry & Dead Branches (`crates/larp-gpu/src/{draw.rs, host.rs, host/slow_submit.rs, rt.rs, perf_flags.rs}`, `apps/larp/src/remake.rs`)**:
  - Added `LARP_SUBMIT_PHASE_CLOCKS` (default OFF) to gate release QPC calls in `draw::SampledRoot`/`SampledSub`, `slow_submit::Stages` summary, 12 `Host` `SUBMIT_SUB_US` spans, and `rt::record_jobs::RecordTimer`.
  - Defaulted dead 0-hit `LARP_FAST_BIND` to OFF and gated `apps/larp/src/remake.rs::Count::fetch_add` (`~330M` TLS updates/90 s) behind `LARP_REMAKE_COUNTS` (default OFF; auto-ON in any `=check` mode).
- **64-Sharded `O(1)` Descriptor Reverse Index & Zero-TLS Staging Fast Path (`crates/larp-gpu/src/descriptor/{host.rs, stage.rs}`, `crates/larp-gpu/src/port.rs`)**:
  - Replaced `HostHeap::by_table_entry`'s single global `Mutex<HashMap<u32, Vec<(u32, u64)>>>` (identified via `89.73B`-block LLVM IR profiling as burning **`1.049 billion`** linear `Vec::contains` + `Vec::retain` iterations in 90 s) with a 64-sharded, cache-line-aligned `ReverseIndex` using `FastMap<u32, ReverseBucket>` (`Small(Vec)` `<= 8` entries with `swap_remove` -> auto-promotes to `O(1)` `Large(FastSet)`), excluding `REMADE_AWAY`, with unit test `reverse_index_promotes_to_o1_set_and_removes_ended_entries`.
  - Eliminated `~346M` TLS `QUICK_DYNAMIC` `Cell<bool>` swaps by returning `(Option<Fast>, bool)` directly in registers via `stage::fast_with_dynamic` / `quick_plain_with_dynamic`.
- **Hybrid 4P+4E Topology Fix (`crates/larp-hle/src/modules/placement.rs`)**:
  - Fixed `hybrid_plan()` to recognize `tier_c != allowed` on 4P+4E CPUs (e.g., i5-13420H) so explicit `LARP_CORES=tiers` partitions cleanly instead of returning `PlacementPlan::None`.
- **Verified Series X Hardware Gains (6 GB RTX 4050 + i5-13420H, Frozen Save, FG Off)**:
  - **Overall:** `20.82` -> **`22.82?22.88 fps`** (`48.03 -> 43.71?43.82 ms`), median `p50` `46.2 -> 42.4 ms`, `p95` `59.1 -> 54.2 ms`, `flight to_ph` `9.0 -> 5.4 ms`, median GPU busy `92% -> 96%`, peak VRAM **`4,659 / 5,152 MB`** (`0 OVER_BUDGET`).
  - **Heavy draw spikes:** `4.5?6k` draws improved `50.1 -> 45.9 ms` (`p95 65.2 -> 55.2 ms`, GPU busy `82% -> 96%`); `~8k`-draw peaks improved **`59.5 -> 41.3 ms`** (`-18.2 ms`, `p95 -24.0 ms`).
  - **Evaluated & Rejected:** Decoupled `present_lock` + `CardClock` OFF + `RemakeBatch` SRV cache (regressed to `19.91 fps`, reverted), Thin-LTO LLVM PGO (`22.00` vs `22.88 fps`, skipped), and global default-OFF Ada shader switches (`-0.45 ms` GPU vs full cache invalidation, skipped).

### Earlier — Upstream `v0.8.1` Engine Parity, Beer RR, `VSH4`/`VICCERT2`, Varied Weather, Live Prompts & Launcher Pre-Flight Suite
*Shader cache impact: **FULL** (`VSH4` record format + `VICCERT2` incremental certificates allow migrating unchanged shaders cleanly without full cold recompilation).*

- **Beer RR Raw Reflections & Sun Shadow Latch (`crates/larp-gpu/src/{rrraw.rs, rrraw/, rr_sun.rs, rrdecode.rs, rrhit.rs, pipeline.rs, pipeline/host.rs, draw.rs, dlss.rs, barriers.rs, host.rs}`, `crates/larp-hle/src/{rrtitle.rs, rtultra.rs, settings.rs}`, `crates/larp-loader/src/tls.rs`, `apps/larp/src/hooks.rs`)**:
  - Ported the full Beer RR raw-reflection chain (`LARP_RR_RAW=off|arm|1`, `LARP_RR_RAW_TITLE=beer|hooks|full`), retail 1.0.2.1 title hooks with TLS rewrite-log verification, `RawSibling`/`RrStripSibling` PSO switching, water/glass surface guide passes, and default-on `LARP_SUN_RR` sun-shadow latch.
  - Fixed `host.rs` `list.take_after_signal` to drain fence callbacks unconditionally even when `LARP_RT_OWN_COMPACTION=0`, fixed `barriers::holds` to cover `ACCESS_UNORDERED_ACCESS`, gated `card_copy_before`/`after` `ACCESS_UNORDERED_ACCESS` on `D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS` (validated under `LARP_D3D12_DEBUG=1`), and fixed `rtultra::at()` to use `wrapping_add` under ASLR.
- **Shader Translator, Bucket D Optimizers & `VSH4` / `VICCERT2` (`crates/larp-shader/`, `crates/larp-pipeline/src/{cert.rs, cache.rs, packfile.rs}`, `crates/larp-gpu/src/shader_cache.rs`, `apps/larp/src/shader_cert.rs`)**:
  - Synced upstream `v0.8.1` shader compiler fixes (`USER_ZERO` root-constant foliage flicker fix across all 4 spaces + `quad_mask_ps`, `TextureCubeArray` far-lamp fix `#248`, 5K/ultrawide lighting tiles `#284`, decal reciprocal guard, `one_wave_lds_race` atomic sync, `WATER_TRANSMISSION` bounds checks) and opt-out optimizer passes (`LARP_WAVEC_OPT`, `LARP_FAST_FP`, `LARP_FLM3_FAST`, `LARP_WAVE_FAST_SKIP`, `LARP_F1_FAST_SCAN`, plus Blackwell-gated `sm_120` passes) while preserving unfused RDNA2 `v_mac`/`v_mad` semantics.
  - Upgraded shader cache serialization to `VSH4` and added `VICCERT2` BLAKE3 incremental shader translation certificates (`jinx.exe shader-cert`), `Cache::flush_timeout`, and packfile tombstone fixes.
- **GPU Hot Paths, Bounded COM Reaper & Safety Fixes (`crates/larp-gpu/src/{host/completion_reaper.rs, cardmem/commit.rs, rt.rs, nvapi.rs, mips.rs, shadow/radix.rs, draw/water.rs, hdr.rs, sharpen.rs, cas/}`, `crates/larp-recomp/src/occlusion.rs`, `crates/larp-loader/src/{console_insn/, fixup_miss.rs}`, `crates/larp-hle/src/{water_order.rs, modules/dstorage/inflate_cache.rs, modules/audio/}`)**:
  - Ported `host/completion_reaper.rs` (`LARP_HOST_BOUNDED_REAP`, default ON) to offload completed release-only COM drops with bounded backpressure and 50 ms emergency OOM flush.
  - Ported NVAPI op98 native RT vertex fetch + positions-pool elision (`LARP_RT_NVAPI_NATIVE`, `LARP_RT_NVAPI_ELIDE_COPIES`), unbuilt-TLAS safety (`LARP_RT_DROP_UNBUILT`), emergency `E_OUTOFMEMORY` single-retry reclaim (`LARP_COMMIT_GIVE_BACK`), `D16_S8` depth-bias scaling (`LARP_D16_BIAS`), Vodka `#4020` complete-texture guard, water seams & disturber ordering (`LARP_WATER_DISTURBER_ORDER`), FidelityFX CAS sharpening, runtime vignette toggle, AVX2+FMA software occlusion (`LARP_RECOMP_OCCLUSION`), Intel SSE4a `insertq` SSE2 thunk (`LARP_PATCH_INSERTQ`), `Mode::Tiers` hybrid placement, DirectStorage inflate cache, and audio silence-skip / mixer demote / 5.1 channel remap.
- **Varied Weather, Live Mixed-Input Prompts & DualSense Touchpad (`crates/larp-weather/`, `crates/larp-formats/src/{abc.rs, gfx.rs}`, `crates/larp-game/src/prompts/`, `crates/larp-hle/src/{mapmouse.rs, native_pause/, modules/gameinput/}`, `apps/larp/src/{weather.rs, rain.rs, prompt_switch.rs, letterbox.rs, first_person_fov.rs}`)**:
  - Added the `larp-weather` crate (`LARP_WEATHER=off|fix|varied`, `LARP_WEATHER_VARIANCE=low|medium|high|extreme`), `LARP_RAIN_FIX`, native pause Exit Game, `LARP_NO_LETTERBOX`, and 60–120° first-person FOV.
  - Added live Scaleform button prompt rewriting (`Looks::Live`, ActionScript bytecode helper `larp_formats::abc`), Steam Deck/Controller glyphs (`LARP_PROMPTS=steam`), 400 ms debounced mixed-input switching (`LARP_MIXED_INPUT`, `gameinput::LastInput`), Sony VID `0x054C` DualSense feel gating (`LARP_DS_PS5_FEEL`), and DualSense/DS4 touchpad map pan & two-finger pinch zoom (`LARP_DS_TOUCHPAD_MAP`).
- **Warm Noir F10 Overlay & Jinx Launcher Pre-Flight Suite (`crates/larp-hle/src/settings/{extra.rs, look.rs}`, `launcher/`)**:
  - Exposed Beer RR (`LARP_RR_RAW`, `LARP_SUN_RR`), Weather Mode & Variance, Steam prompts, Mixed-Input Switching, DualSense Touchpad Map, Bounded COM Reaper, and shader optimizer flags across the F10 overlay, `settings.ini` `[jinx]` sync, and Jinx Launcher UI.
  - Upgraded **Pre-Flight System Health** (`features.rs`, `SystemHealthCard.tsx`) with live detection for **VBS / HVCI (Memory Integrity)**, **Windows Power Plan / Power Saver**, **2 MiB Large Pages (`SeLockMemoryPrivilege`)**, and GPU-tiered **NVIDIA DRS shader heap** targets (`1024 MiB` on `< 9.5 GB`, `2048 MiB` on `>= 10 GB`), plus one-click elevated **Fix Pagefile** (16–32 GB commit top-up with 8 GiB free-space guard) and **Grant Large Pages** (additive Win32 `LsaAddAccountRights`) helpers.

### Earlier — Low-VRAM Fine Sparse Packing, Direct Skodar HUDLess, XeFG 3.0+ Handshake, Pager Diagnostics, Crash Minidump Packing Fix & Release `tex_diag`
See [`docs/vram-and-streaming-findings.md`](vram-and-streaming-findings.md) for full IDA Pro disassembly tables, cross-rig 4 GB / 6 GB benchmarks, and reverted experiments.

- **Streaming Pager Tuning & Opt-In `LARP_PAGER_CPU_OFF_BUDGET` (`crates/larp-gpu/src/pager.rs`)**:
  - Set the 6 GB unified auto stream floor (`AUTO_FLOOR_TINY_6G`) to **`2,720 MiB`** with proportional `cat[0]` (`809.1 MiB` on Series X, `703.8 MiB` on Series S) and preserved console-invariant categories (`cat[3, 4, 6, 8]`), avoiding both the `2,624 MiB` refusal knee and `+12.5%` `cat[0]` over-allocation against `sub_143E439F0`.
  - Added opt-in `LARP_PAGER_CPU_OFF_BUDGET=1` (default OFF after 6 GB Series X testing showed `1,932 MiB` GPU-only pooling regressed `dxgi_local` by `+178 MB` med and refusals to `3.19M/min`) to decouple `Kind::Cpu` virtual chunks into a `1,536..2,048 MiB` PC RAM cap for targeted 4 GB A/B testing.
  - Extended `pager` refusal telemetry with `[cpu=...MB gpu=...MB other=...MB cpu_off=0|1 map_ref=... small_ref=...]`.
- **Fine Sparse Heap Packing & Low-VRAM Pool Tightening (`heaps.rs`, `pieces.rs`, `rt.rs`, `sparse.rs`, `staging.rs`, `allocators.rs`, `host.rs`, `mips.rs`, `texheap.rs`)**:
  - Packed `128 KiB` geometry & RT sparse chunks into `512 KiB` `CardTiles`/`CardRtTiles`/`CardRtStructTiles` heaps (4 chunks/heap) on `< 7 GiB` GPUs, isolated `<= 16 KiB` small pieces (`SMALL_PIECE`), capped `< 10 GiB` regular RT spare slabs at `2`, and tightened over-budget sparse idle unmap dwell (`2.0 s -> 0.5 s`).
  - Sized `< 7 GiB` upload arenas (`staging.rs` `4 MiB`, `pieces.rs` `8 MiB`) to fit inside `16 MiB` `Kind::Upload` heaps instead of bypassing to committed VRAM, and added a `< 5 GiB` `UPLOAD_POOL` tier (`24 MiB` cap / `12 MiB` soft / `60` idle frames).
  - Added `HOMES` tracking to `allocators.rs` so `trim_idle()` trims peak-grown affine command allocators down to `1` per kind over budget, returned `HostList` budget buffers to `CARD_BUDGET_SPARE` on close/clear, and gated pipelined ended-view sweeps with `EndedSweepGate` (3 frames + fence).
  - Replaced BTreeMap rotation in `mips::Store::drop_oldest_with_policy_from` with a monotonic `scan_from` `O(N)` cursor and added `PROTECTED_MIN_SLOTS` floor so `LARP_KEPT_AGAIN` protection cannot latch to `0` under transient `kept` drains.
- **Frame Generation & HUDLess Memory Reductions (`dlssfg.rs`, `hudless.rs`, `xefg.rs`, `cardmem.rs`, `skodar.rs`, `slfg.rs`)**:
  - Tagged `hudless::presented()` directly in `COPY_DEST` for Skodar (`SKODAR_KEEP = 6` + 8 `HUD_TEXTURES` slots) when no overlay is active, saving the 9-texture `SKODAR_HUDLESS` RT pool (`~72 MB`).
  - Gated `xefg::on()` on an active multiplier (`>= 2x`) so idle `frame_generator = xess` does not allocate `~120–180 MiB` of swap-chain/XeLL resources, and added `xefgAILSetAppXeFGVersion` (1.3.0) handshake so XeSS SDK 3.0+ enables 3x/4x interpolation.
  - Prevented `LARP_FG_BACKEND=streamline` from hijacking explicit non-DLSS generators (`wants_dlss_or_auto()`) and updated `cardmem::fg_active()` to detect configured FG/RR before Frame 1.
- **Release-Safe `tex_diag (30s)` & `vram_audit` Contention Fix (`texevents.rs`, `mips.rs`, `hostmem.rs`, `resource.rs`)**:
  - Wired always-on atomic counters for `texevents` and `mips` emitted every 30 s as `tex_diag (30s): ...`, confirming `0` host texture/descriptor/detile/upload faults on 4 GB and 6 GB runs.
  - Fixed `vram_audit` to report `geom[pieces=busy live=?MB ...]` when `pieces::STATE.try_lock()` is contended instead of printing bogus `0` pieces / `771 MB` waste.
- **Crash Minidump Packing Fix (`crates/larp-loader/src/crash_bundle.rs`)**:
  - Fixed `MINIDUMP_EXCEPTION_INFORMATION` alignment to `#[repr(C, packed(4))]` (matching Windows SDK `<pshpack4.h>` byte offset 4 for `ExceptionPointers` on x64, eliminating `0xC0000005` inside `dbgcore.dll::MiniDumpWriteDump`) and wrote text/JSON/manifest reports before calling `MiniDumpWriteDump`.
- **Jinx Launcher Sync & Display UX (`launcher/`)**:
  - Unified `collect_f10_ini_updates()` across both Apply (`save_config`) and Play (`launch_game`), preserved user Streamline preferences when non-DLSS generators or Frame Warp force `fg_backend = native`, and added explicit default value indicators and DLSS delivery mode clarity in `DisplayPanel.tsx`.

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
