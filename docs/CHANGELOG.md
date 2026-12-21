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

### Unreleased — Low-VRAM Fine Sparse Packing, Direct Skodar HUDLess, XeFG 3.0+ Handshake, Pager Diagnostics, Crash Minidump Packing Fix & Release `tex_diag`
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
