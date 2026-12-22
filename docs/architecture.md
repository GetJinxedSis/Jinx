# Jinx Repository Architecture & Subsystem Ownership Map

This document maps the runtime (`jinx.exe`), workspace crates (`crates/larp-*`), and desktop frontend (`launcher/`) so contributors and AI agents can immediately distinguish **Jinx-owned subsystems** from **upstream-synced subsystems** before modifying or porting code.

> **Lineage note:** Jinx originally branched from `larp-more-better` `v0.5.1` (`09feacdc`), then selectively ported upstream **`v0.6.3`** subsystems (`89bc14b`, `5e4a8a7`, `1d52338`) plus external-repo CPU/DSP/render-remake layers (`3a41a09`–`c3f7cf5`) and Jinx's own 4–6 GB VRAM architecture, Warm Noir overlay, Tauri v2 launcher, and crash bundler. **Never assume a post-`v0.5.1` feature is missing without inspecting the actual file.**

---

## 1. Workspace Dependency & Runtime Topology

```text
launcher/ (Tauri v2 + React 19 + TypeScript + Tailwind v4)
  ├── Manages settings.ini ([jinx] + game keys), presets, Smart Save Finder,
  │   runtime DLL catalog, autoupdater, and Crash Reporter Modal
  └── Spawns & supervises target\release\jinx.exe (EXIT_RELAUNCH = 42, flight.mmap)

apps/larp/ (CLI front end -> [[bin]] name = "jinx")
  ├── Title loader & patcher (larp-loader, larp-pe, larp-game)
  ├── Title render-layer remake & subrender scheduler (remake.rs, subrender.rs, rage_opt/)
  ├── Xbox GDK HLE & Audio/Input (larp-hle, larp-deflate, opus-pure, zlib-rs)
  ├── Hot title function recompilation (larp-recomp)
  └── D3D12.X -> Host D3D12 translation (larp-gpu, larp-shader, larp-pipeline, larp-formats)
```

- **Global allocator:** `mimalloc` (`Cargo.toml`), built without malloc override.
- **Audio & compression:** `opus-pure` (pure Rust), `zlib-rs` (SIMD pure Rust), vendored `libdeflate` (`crates/larp-deflate`).
- **Build profile:** Always Thin LTO (`cargo build --release -p larp` via `scripts/build-deploy.ps1`). Raw Fat LTO (`--profile dist`) regresses hot recording loops by `+3 ms`.

---

## 2. Subsystem Ownership Matrix

Use the **Ownership** column when porting upstream changes:
- **Jinx-Owned:** Do not overwrite with upstream files; extract concepts cleanly and preserve Jinx invariants.
- **Hybrid (Jinx-Extended):** Built on upstream `v0.5.1` / `v0.6.3` with heavy Jinx customizations; port upstream fixes surgically.
- **Upstream-Synced (`v0.6.3` base):** Close to upstream `v0.6.3`; direct or low-friction ports from `v0.8.1` are usually clean after verifying invariants.

| Subsystem | Key Paths | Ownership | What Lives Here |
|---|---|---|---|
| **Native Shader Translator** | `crates/larp-shader/src/`, `shaders/hdr/` | **Upstream-Synced (`v0.6.3`)** | 100% native GFX10 → DXIL translation (`89bc14b` removed `shaders/replace/`). Already includes `CS_SortRayTiles` / `b1317a69` fixes, 4 shadow tile classifiers, `one_wave_lds_race` checkerboard sync, `submerged_volume_columns`, `first_thread_init`, and `hdr_join.rs` (RenoDX + vignette hook). **153/196** `.rs` files match upstream `v0.8.1` byte-for-byte. |
| **Packfile Shader & PSO Cache** | `crates/larp-pipeline/src/{cache,cert,packfile}.rs`, `crates/larp-gpu/src/{shader_cache.rs, pipeline/blobs_pack.rs, pipeline/precompile.rs}`, `apps/larp/src/precompile.rs` | **Hybrid (`v0.6.3` + Jinx)** | 4-packfile `cache-v06`, parallel precompile, `VICCERT1` certs (`89bc14b`, `5e4a8a7`), **plus** Jinx's strict per-adapter/driver/PIX blob scoping (`pipeline/blobs.rs`) and `< 10 GiB` undispatched compute PSO skip (`pipeline/make.rs`, `LARP_KEEP_ALL_COMPUTE`). |
| **4–6 GB VRAM Heaps & Sparse Packing** | `crates/larp-gpu/src/{heaps.rs, pieces.rs, rt.rs, sparse.rs, staging.rs, allocators.rs, card_pool.rs, cardmem.rs}` | **Jinx-Owned** | `< 7 GiB` `2 MiB` Card heaps, `16 MiB` Upload heaps, 4-tier `UPLOAD_POOL` caps (`24/12`, `48/24`, `96/48`, `256/128 MiB`), `512 KiB` fine sparse tile heaps (`128 KiB` geometry/RT chunks, `<= 16 KiB` `SMALL_PIECE` isolation, `4` transient dwell spares), off-thread `larp-heap-reaper`, peak-grown allocator trim (`HOMES`). |
| **Depth Twins & Alias Pool** | `crates/larp-gpu/src/{resource.rs, barriers.rs, poolheap.rs}` | **Jinx-Owned** | Lazy-on-UAV depth twins + `TwinHeap` disjoint aliasing (`-194 MB`), `LARP_ALIAS_TILED_BUFFERS=1` behind `tiles_fence`, pairwise cross-format HDR isolation (`LARP_ALIAS_HDR_PAIRWISE`, `-77 MB`), fast replaced-pool rescan (`100 ms -> 2 s`). |
| **Streamed Textures & Mips** | `crates/larp-gpu/src/{mips.rs, texheap.rs, keptagain.rs, texevents.rs, hostmem.rs}` | **Hybrid (Jinx-Extended)** | `texheap::TINY_CARD_BLOCK = 16 MiB`, dynamic `effective_kept_limit_for` (`192/128/48 MiB`, `96 MiB` heavy with RR/FG on `< 7 GiB`), `48 MiB` `LARP_KEPT_AGAIN` protection floor (`PROTECTED_MIN_SLOTS`), monotonic `scan_from` `O(N)` eviction, urgent compaction (`over_budget && frag >= 96/80 MiB`), adaptive `texevents` watch (`WATCH_BUDGET_US`), release-safe `tex_diag (30s)` & contended `vram_audit`. |
| **Streaming Pager** | `crates/larp-gpu/src/pager.rs` | **Jinx-Owned** | `AUTO_FLOOR_TINY_6G = 2,720 MiB` unified stream floor with proportional `cat[0]` scaling, preserved console-invariant categories (`cat[3]=80`, `cat[4]=100`, `cat[6]=8`, `cat[8]=1 MiB`), non-blocking yields + 256-stride breather (no per-refusal blocking sleep), opt-in `LARP_PAGER_CPU_OFF_BUDGET`, extended `[cpu=... gpu=... other=...]` refusal telemetry. |
| **CPU Render Remake & Direct State Bridge** | `apps/larp/src/{remake.rs, subrender.rs}`, `crates/larp-gpu/src/{port.rs, defer.rs, xlate_place.rs, draw.rs, descriptor/, heapfeed.rs, tablefill.rs, listhold.rs, flushcount.rs}` | **Jinx-Owned / External Port** | Direct draw/flush remake (`LARP_REMAKE*`), `LARP_BIND_PLAN`, `LARP_HOST_DEDUPE`, `LARP_PLAIN_VIEWS`/`PORT_FILL`/`ONCE_WIDE`, `LARP_TABLE_NATIVE`/`FLAT_NATIVE`/`FLAT_MEMO`/`BUFFER_SEQ_ISOLATE`, `port::VERSIONS = 5` + `INDIRECT_ARGS_SPARE` (`Pool::Bind` flat `~49 MB`), lock-free ReBAR `heapfeed`, parallel deferred recording (`LARP_DEFER`, `LARP_XLATE_PLACE`), subrender LPT/early-wake/unlock-wake. |
| **Upscaling, Frame Gen & Reflex 2** | `crates/larp-gpu/src/{dlss.rs, dlssfg.rs, slfg.rs, skodar.rs, hudless.rs, xefg.rs, xess.rs, fsr.rs, fsrfg.rs, mvfg.rs, mfg.rs, framewarp.rs, reflex.rs, sampler.rs}` | **Hybrid (Jinx-Extended)** | Live `dlss_preset` (`When::Now`), `LARP_SL_TAG_DROP_GRACE=0` clean cutscene SLFG, direct `hudless::presented()` Skodar tag (`-72 MB`), first-class XeFG (`frame_generator = xess`) with idle-alloc guard (`>= 2x`) & XeSS 3.0+ `1.3.0` handshake, Reflex 2 Frame Warp, MVFG + MFG Ada unlock (`mfg.rs`). |
| **In-Game Overlay & Settings** | `crates/larp-gpu/src/overlay/`, `crates/larp-hle/src/settings/` (`look.rs`, `menu.rs`, `share.rs`, `extra.rs`, `file.rs`) | **Jinx-Owned** | Warm Noir & Champagne Gold docked F10 Side-Drawer (Basic/Advanced, Apply & Relaunch exit code `42`), F9 Compact Pill + Telemetry Deck (120-frame sparkline, VRAM pool breakdown), non-blocking status toasts (`toasts.rs`), unified `settings.ini` `[jinx]`. |
| **HLE, Threading, Audio & Input** | `crates/larp-hle/src/modules/`, `crates/larp-core/src/{thread_policy.rs, large_pages.rs}` | **Hybrid (`v0.6.3` + Jinx)** | Hybrid CPU topology & `placement.rs` (`5e4a8a7`), `large_pages.rs` (`LARP_LARGE_PAGES`), `dsp_hooks.rs` async SIMD convolver (`LARP_CONV_SIMD`, `LARP_DSP_AHEAD`), `dstorage`, `gameinput` (`playstation.rs`, `ps5_trigger.rs`, `haptics.rs`, `mouse.rs`). |
| **Recompiled Title Hot Paths** | `crates/larp-recomp/src/` | **Hybrid** | `alloc`, `core_rt`, `jobs`, `lod`, `lookup`, `mem`, `render`, `ring`, `spatial`, `stream_gc`, `sync`, `tables`, `tupdate` (with Jinx prefetch + `poolfull` guard). |
| **Crash Logger & Bundler** | `crates/larp-loader/src/crash_bundle.rs`, `launcher/src-tauri/src/crash_bundle.rs`, `launcher/src/components/CrashReporterModal.tsx` | **Jinx-Owned** | Zero-alloc 256 KiB `flight.mmap` ring buffer (`JNXFLGT1`), PII-redacted `crash-report.md` & `crash.json`, `#[repr(C, packed(4))]` `MINIDUMP_EXCEPTION_INFORMATION` (`crash.dmp`), launcher watcher synthesis for VEH-bypassing exits (`0xC0000409`), shareable ZIP export. |
| **Jinx Launcher** | `launcher/src/` (React 19 + Tailwind v4), `launcher/src-tauri/src/` (Tauri v2 Rust) | **Jinx-Owned** | 5-tab dark UI (`Play`, `Configure`, `Telemetry`, `Library`, `Settings`), unified `collect_f10_ini_updates()` two-way `settings.ini` sync, Smart Save Finder (`saves.rs`), dual-source autoupdater (`updater.rs`), SHA-256 runtime catalog (`runtimes.rs`), `vram_budget.rs`, `diagnostics.rs`, `presets_io.rs`. |

---

## 3. Core Frame Dataflow

1. **Boot & Config:** `launcher` resolves active save + presets + `settings.ini` via `collect_f10_ini_updates()`, spawns `jinx.exe`, and monitors exit code (`42` = auto-relaunch, non-zero = crash bundle synthesis from `flight.mmap`).
2. **Title Threading & Streaming:** `larp-hle::modules::{placement, dstorage, xmem}` manages guest memory and decompression; `larp-gpu::pager` enforces the `2,720 MiB` 6 GB unified stream pool with console-invariant categories; `larp-gpu::{mips, texevents, texheap}` detiles and promotes streamed mips under dynamic kept limits.
3. **Command Recording (CPU Hot Path):** Title render threads run through `apps/larp/src/{remake, subrender}` + `larp-recomp` + `larp-gpu::{list, draw, port, descriptor, defer}`. `LARP_REMAKE_DIRECT` + `LARP_BIND_PLAN` + `LARP_TABLE_NATIVE`/`FLAT_MEMO` stage views and constants directly onto `Pool::Bind` (`VERSIONS = 5`).
4. **Submission & Memory Lifecycle:** `larp-gpu::{host, queues, heapfeed, barriers, heaps, poolheap}` batches preludes onto Direct/Compute/Copy queues, feeds ReBAR buffers lock-free, aliases lazy depth twins in `TwinHeap`, and retires card heaps asynchronously via `larp-heap-reaper`.
5. **Upscaling, FG & Present:** `larp-gpu::{dlss, dlssfg, slfg, skodar, xefg, fsrfg, framewarp, hudless, overlay}` evaluates DLSS/FSR/XeSS, tags `hudless::presented()` directly for Skodar, runs FG (immediately toggling `DLSSG_OFF` on untagged cutscene frames), composites the Warm Noir F10/F9 overlay, and updates `flight.mmap`.

---

## 4. Related Documentation

- [`AGENTS.md`](../AGENTS.md) — Hard invariants, reference hardware budgets, build profiles, and pre-commit verification.
- [`docs/upstream-audit-v0.8.1.md`](upstream-audit-v0.8.1.md) — Verified code-level delta against `larp-more-better v0.8.1` (`82a3657`) and phased porting plan.
- [`docs/vram-and-streaming-findings.md`](vram-and-streaming-findings.md) — IDA Pro disassembly findings, 4 GB / 6 GB benchmarks, and reverted VRAM experiments.
- [`docs/CHANGELOG.md`](CHANGELOG.md) — Full chronological release and engineering history.
