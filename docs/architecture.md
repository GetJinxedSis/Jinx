# Jinx Repository Architecture & Subsystem Map

This document maps the Jinx runtime (`jinx.exe`), workspace crates (`crates/larp-*`), and native desktop launcher (`launcher/`) so contributors can navigate the codebase quickly and preserve critical performance and VRAM invariants.

---

## 1. Workspace Dependency & Runtime Topology

```text
launcher/ (Tauri v2 + React 19 + TypeScript + Tailwind v4)
  ├── Manages settings.ini ([jinx] + game keys), presets, Smart Save Finder,
  │   Pre-Flight System Health, runtime DLL catalog, autoupdater, and Crash Reporter Modal
  └── Spawns & supervises jinx.exe (EXIT_RELAUNCH = 42, flight.mmap)

apps/larp/ (CLI front end -> [[bin]] name = "jinx")
  ├── Title loader, patcher & crash bundler (larp-loader, larp-pe, larp-game)
  ├── Title render-layer remake, subrender scheduler & weather (remake.rs, subrender.rs, weather.rs)
  ├── Xbox GDK HLE, Audio/DSP & Input (larp-hle, larp-weather, larp-deflate, opus-pure, zlib-rs)
  ├── Recompiled hot title functions (larp-recomp)
  └── D3D12.X -> Host D3D12 translation (larp-gpu, larp-shader, larp-pipeline, larp-formats)
```

- **Global allocator:** `mimalloc` (`Cargo.toml`), built without malloc override.
- **Audio & compression:** `opus-pure` (pure Rust), `zlib-rs` (SIMD pure Rust), vendored `libdeflate` (`crates/larp-deflate`).
- **Build profile:** Always Thin LTO (`cargo build --release -p larp` via `scripts/build-deploy.ps1`). Fat LTO (`--profile dist`) regresses hot recording loops by `+3 ms`.

---

## 2. Subsystem Map

| Subsystem | Key Paths | What Lives Here |
| --- | --- | --- |
| **Native Shader Translator & Optimizer** | `crates/larp-shader/src/`, `shaders/hdr/` | 100% native GFX10 → DXIL translation, foliage `USER_ZERO` fix, distant `TextureCubeArray` lamps, 5K/ultrawide tiles, `one_wave_lds_race` atomic sync, `submerged_volume_columns`, decal reciprocal guards, Bucket D IR optimizers (`LARP_WAVEC_OPT`, `LARP_FAST_FP`, `LARP_FLM3_FAST`, `LARP_WAVE_FAST_SKIP`, `LARP_F1_FAST_SCAN`), and `hdr_join.rs` (RenoDX + runtime vignette hook). |
| **Packfile Shader & PSO Cache** | `crates/larp-pipeline/src/{cache,cert,packfile}.rs`, `crates/larp-gpu/src/{shader_cache.rs, pipeline/blobs.rs, pipeline/blobs_pack.rs, pipeline/make.rs}`, `apps/larp/src/{precompile.rs, shader_cert.rs}` | `VSH4` packfile cache, `VICCERT2` BLAKE3 incremental migration certificates (`jinx.exe shader-cert`), parallel precompile, strict Windows per-adapter/driver/PIX blob scoping (`pipeline/blobs.rs`), and `< 10 GiB` undispatched compute PSO skip (`LARP_KEEP_ALL_COMPUTE`). |
| **CPU Render Remake & Descriptor Pipeline** | `apps/larp/src/{remake.rs, subrender.rs}`, `crates/larp-gpu/src/{port.rs, draw.rs, descriptor/{host.rs, stage.rs}, perf_flags.rs, host.rs, heapfeed.rs, tablefill.rs, defer.rs}` | Default-on native flat descriptor tables (`LARP_TABLE_NATIVE`, `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, `LARP_FED_PLACED_ONCE` — `99.52%` adoption), 64-sharded `O(1)` `HostHeap::by_table_entry` reverse index, zero-TLS `stage::fast_with_dynamic`, lock-free `LARP_WHOLE_ATOMIC` shadow claims, `LARP_BIND_PLAN`, `LARP_HOST_DEDUPE`, gated release QPC/remake counters (`LARP_SUBMIT_PHASE_CLOCKS`, `LARP_REMAKE_COUNTS`), `port::VERSIONS = 5` (`Pool::Bind` flat `~49 MB`), and lock-free ReBAR `heapfeed`. |
| **4–6 GB VRAM Heaps & Sparse Packing** | `crates/larp-gpu/src/{heaps.rs, pieces.rs, rt.rs, sparse.rs, staging.rs, allocators.rs, card_pool.rs, cardmem.rs, cardmem/commit.rs, host/completion_reaper.rs}` | `< 7 GiB` `2 MiB` Card heaps, `16 MiB` Upload heaps, 4-tier ReBAR-safe `UPLOAD_POOL` caps (`24/12`, `48/24`, `96/48`, `256/128 MiB`), `512 KiB` fine sparse tile heaps (`128 KiB` geometry/RT chunks, `<= 16 KiB` `SMALL_PIECE` isolation, `4` transient dwell spares), off-thread `larp-heap-reaper`, bounded COM completion reaper (`LARP_HOST_BOUNDED_REAP`), emergency `E_OUTOFMEMORY` reclaim (`LARP_COMMIT_GIVE_BACK`), and peak-grown allocator trim (`HOMES`). |
| **Depth Twins & Alias Pool** | `crates/larp-gpu/src/{resource.rs, barriers.rs, poolheap.rs}` | Lazy-on-UAV depth twins + `TwinHeap` disjoint aliasing (`-194 MB`), `LARP_ALIAS_TILED_BUFFERS=1` behind `tiles_fence`, pairwise cross-format HDR isolation (`-77 MB`), and fast replaced-pool rescan. |
| **Streamed Textures & Mips** | `crates/larp-gpu/src/{mips.rs, texheap.rs, keptagain.rs, texevents.rs, hostmem.rs}` | `texheap::TINY_CARD_BLOCK = 16 MiB`, dynamic `effective_kept_limit_for` (`192/128/48 MiB`, `96 MiB` heavy with RR/FG on `< 7 GiB`), `48 MiB` `LARP_KEPT_AGAIN` protection floor, monotonic `scan_from` `O(N)` eviction, urgent compaction gating (`over_budget && frag >= 96/80 MiB`), and release-safe `tex_diag (30s)` telemetry. |
| **Streaming Pager** | `crates/larp-gpu/src/pager.rs` | `AUTO_FLOOR_TINY_6G = 2,720 MiB` unified stream floor with proportional `cat[0]` scaling, preserved console-invariant categories (`cat[3]=80`, `cat[4]=100`, `cat[6]=8`, `cat[8]=1 MiB`), non-blocking yields + 256-stride breather, opt-in `LARP_PAGER_CPU_OFF_BUDGET`, and extended refusal telemetry. |
| **Upscaling, Raw RT Reflections, FG & Reflex 2** | `crates/larp-gpu/src/{dlss.rs, dlssfg.rs, slfg.rs, skodar.rs, hudless.rs, xefg.rs, xess.rs, fsr.rs, fsrfg.rs, mvfg.rs, mfg.rs, framewarp.rs, reflex.rs, nvapi.rs, rrraw/, rr_sun.rs, rrdecode.rs, rrhit.rs, sharpen.rs, cas/}` | Live `dlss_preset`, `LARP_SL_TAG_DROP_GRACE=0` clean cutscene SLFG, direct `hudless::presented()` Skodar tag (`-72 MB`), first-class XeFG (`frame_generator = xess`) with idle-alloc guard & XeSS 3.0+ handshake, NVAPI op98 native RT vertex fetch (`-42%` RT pool VRAM), opt-in raw reflection guide chain (`LARP_RR_RAW`) + `LARP_SUN_RR`, FidelityFX CAS sharpening, and Reflex 2 Frame Warp. |
| **Weather, Prompts, Audio & Input** | `crates/larp-weather/`, `crates/larp-hle/src/{modules/, mapmouse.rs, native_pause/, rrtitle.rs, water_order.rs}`, `crates/larp-game/src/prompts/`, `apps/larp/src/{weather.rs, rain.rs, prompt_switch.rs, letterbox.rs, first_person_fov.rs}` | Built-in varied weather (`LARP_WEATHER`, `LARP_WEATHER_VARIANCE`), free-roam rain fix, live Scaleform mixed-input prompt switching + Steam glyphs, Sony VID-gated PS5 DualSense feel + touchpad map pan/pinch, hybrid CPU topology placement (`placement.rs`, including 4P+4E), async SIMD audio convolver, DirectStorage inflate cache, native pause Exit Game, no-letterbox, and 60–120° FP FOV. |
| **Recompiled Hot Paths** | `crates/larp-recomp/src/`, `crates/larp-loader/src/console_insn/` | Surgical Rust recompilation of hot title functions (`alloc`, `core_rt`, `jobs`, `lod`, `lookup`, `mem`, `occlusion` AVX2+FMA, `render`, `ring`, `spatial`, `stream_gc`, `sync`, `tables`, `tupdate`) plus Intel SSE4a `insertq` SSE2 thunk. |
| **In-Game Overlay & Crash Bundler** | `crates/larp-gpu/src/overlay/`, `crates/larp-hle/src/settings/`, `crates/larp-loader/src/crash_bundle.rs`, `launcher/src-tauri/src/crash_bundle.rs` | Warm Noir & Champagne Gold F10 Side-Drawer + F9 Compact Pill / Telemetry Deck, non-blocking toasts, unified `settings.ini` `[jinx]`, zero-alloc 256 KiB `flight.mmap` ring buffer, and `#[repr(C, packed(4))]` minidump + shareable ZIP crash bundler. |
| **Jinx Launcher** | `launcher/src/` (React 19 + Tailwind v4), `launcher/src-tauri/src/` (Tauri v2 Rust) | 5-tab dark UI (`Play`, `Configure`, `Telemetry`, `Library`, `Settings`), unified `collect_f10_ini_updates()` two-way `settings.ini` sync, Pre-Flight System Health suite + elevated helpers, Smart Save Finder, dual-source autoupdater, and SHA-256 runtime DLL catalog. |

---

## 3. Core Frame Dataflow

1. **Boot & Config:** `launcher` resolves active save + presets + `settings.ini` via `collect_f10_ini_updates()`, spawns `jinx.exe`, and monitors exit code (`42` = auto-relaunch, non-zero = crash bundle synthesis from `flight.mmap`).
2. **Title Threading & Streaming:** `larp-hle::modules::{placement, dstorage, xmem}` manages guest memory and decompression; `larp-gpu::pager` enforces the `2,720 MiB` 6 GB unified stream pool with console-invariant categories; `larp-gpu::{mips, texevents, texheap}` detiles and promotes streamed mips under dynamic kept limits.
3. **Command Recording (CPU Hot Path):** Title render threads run through `apps/larp/src/{remake, subrender}` + `larp-recomp` + `larp-gpu::{list, draw, port, descriptor}`. Native flat descriptor tables (`99.52%` adoption), 64-sharded `O(1)` reverse indexing, zero-TLS `fast_with_dynamic`, and `LARP_BIND_PLAN` stage views and constants directly onto `Pool::Bind` (`VERSIONS = 5`).
4. **Submission & Memory Lifecycle:** `larp-gpu::{host, queues, heapfeed, barriers, heaps, poolheap}` coalesces DIRECT preludes onto Direct/Compute/Copy queues, feeds ReBAR buffers lock-free, aliases lazy depth twins in `TwinHeap`, and retires card heaps & COM objects asynchronously via `larp-heap-reaper` and `completion_reaper`.
5. **Upscaling, FG & Present:** `larp-gpu::{dlss, dlssfg, slfg, skodar, xefg, fsrfg, framewarp, hudless, overlay}` evaluates DLSS/FSR/XeSS (with optional raw RT reflection guides + CAS sharpening), tags `hudless::presented()` directly for Skodar, runs FG (toggling `DLSSG_OFF` immediately on untagged cutscene frames), composites the Warm Noir F10/F9 overlay, and updates `flight.mmap`.

---

## 4. Related Documentation

- [`AGENTS.md`](../AGENTS.md) — Hard invariants, reference hardware budgets, build profiles, and pre-commit verification.
- [`docs/frametime-and-cpu-optimization-findings.md`](frametime-and-cpu-optimization-findings.md) — Series X CPU frame-time optimization, LLVM IR profile hotspots, draw-bucket benchmarks, and reverted experiments.
- [`docs/vram-and-streaming-findings.md`](vram-and-streaming-findings.md) — Binary streaming pager findings, 4 GB / 6 GB benchmarks, and reverted VRAM experiments.
- [`docs/CHANGELOG.md`](CHANGELOG.md) — Full chronological release and engineering history.
