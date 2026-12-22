# Jinx

**Jinx** is a performance-engineered Windows Direct3D 12 translation runtime (`jinx.exe`) and desktop launcher (**Jinx Launcher**) for Xbox Series titles, forked from [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) (`v0.5.1`, upstream commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`) and licensed under **GPL-3.0-or-later**.

Jinx builds as **`jinx.exe`** alongside a native Tauri v2 desktop frontend in `launcher/`, while preserving internal `larp-*` workspace crate names for clean compatibility with upstream fixes.

> You need your own legally obtained copy of `game_scarlett_master.exe` to run the title. No copyrighted game assets, keys, or proprietary SDK binaries are included in this repository.

---

## Key Engineering Highlights

### 6 GB VRAM Budgeting, Lazy Depth Twins & Zero-Freeze Stability
Validated across full 20–24 minute Series X mission captures on a 6 GB RTX 4050 (`5,152 MB` DXGI local budget), bringing steady-state VRAM from `5,267 MB` (`100%` over budget) down to **`~4,828 MB`** and eliminating **`>1 s` gameplay/cutscene freezes (`13.6%+` → `0.0%`)** with lossless visuals:

- **Lazy-on-UAV Depth Twins & Disjoint Aliasing (`resource.rs`, `barriers.rs`, `poolheap.rs`)**: Defers depth UAV twin creation until a real UAV write occurs and aliases disjoint twins in `TwinHeap`, saving **`~194 MB`** with `100%` activation precision.
- **Low-VRAM Heap & Pool Granularity (`heaps.rs`, `host.rs`, `pieces.rs`, `rt.rs`, `port.rs`, `allocators.rs`)**: Scales `< 7 GiB` heaps (`2 MiB` `Card`, `16 MiB` `Upload` with VRAM-tiered `UPLOAD_POOL` caps: `24 / 12 MiB` `< 5 GiB`, `48 / 24 MiB` `5–7 GiB`, `96 / 48 MiB` `< 10 GiB`, `256 / 128 MiB` default; `512 KiB` `CardCompactSlabs`; `128 KiB` geometry/RT tile chunks packed into `512 KiB` heaps with `<= 16 KiB` small-piece isolation), locks `Pool::Bind` at **`49 MB`** (`VERSIONS = 5` + `INDIRECT_ARGS_SPARE`), and caps low-end allocators.
- **Off-Thread WDDM Heap Reaper (`heaps.rs`)**: Drops retired card `ID3D12Heap` handles on a dedicated `larp-heap-reaper` thread with `4` transient dwell spares for `< 7 GiB` `512 KiB` tile heaps (drained over budget by `trim_idle`), eliminating submit-thread `ID3D12Heap::Release()` stall storms.
- **Dynamic Kept-Mip Policy & Adaptive Compaction (`mips.rs`, `keptagain.rs`, `texheap.rs`)**: Caps loading-time kept mips at `192 MiB` (`96 MiB` when DLSS-RR/FG is active on `< 7 GiB`), steps `effective_kept_limit_for` dynamically (`192 / 128 / 48 MiB`) under VRAM pressure while preserving the hot `LARP_KEPT_AGAIN` working set, ignores fragmented holes during critical over-budget trim, drains empty texture blocks immediately over target, and runs calm 64-submit compaction that boosts to 24-submit only when over budget with `>= 96 MiB` fragmentation (`80 MiB` on `< 5 GiB`).
- **Streaming Pager Self-Stall Fix & Console-Invariant Categories (`pager.rs`)**: Preserves console-invariant streaming categories (`80 / 100 / 8 / 1 MiB`) when scaling Series X to a 6 GB pool and replaces per-refusal `1 ms` sleeps with non-blocking yields plus a 256-stride breather, fixing single-thread `free_map` → `alloc_map` self-stalls and slow/broken mission sequences.
- **Clean Cutscene DLSS Frame Generation (`slfg.rs`)**: Defaults `LARP_SL_TAG_DROP_GRACE=0` so untagged cutscene/menu frames switch `DLSSG_OFF` cleanly in `~0.1 ms` with zero missing-tag errors or skipped presents.
- **Undispatched Compute PSO Skip (`pipeline/blobs.rs`, `pipeline/make.rs`)**: Skips hydrating undispatched cached compute PSO blobs on `< 10 GiB` GPUs (`LARP_KEEP_ALL_COMPUTE=1` to opt out).

### CPU Render-Layer Remake, Native Tables & Async SIMD DSP
Enabled by default with opt-out environment switches:

- **Title Render-Layer Remake, Native Flat Tables & Profile-Driven CPU Hot Paths (`remake.rs`, `draw.rs`, `port.rs`, `descriptor/{host.rs, stage.rs}`, `perf_flags.rs`, `host.rs`, `placement.rs`)**: Direct draw/flush remake (`LARP_REMAKE`, `LARP_REMAKE_DIRECT`, `LARP_REMAKE_WORDS`), precomputed per-PSO bind plans (`LARP_BIND_PLAN`), render-target deduplication (`LARP_HOST_DEDUPE`), plain/ported views (`LARP_PLAIN_VIEWS`, `LARP_PORT_FILL`, `LARP_ONCE_WIDE`), and full default-on native flat descriptor tables (`LARP_TABLE_NATIVE`, `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, `LARP_FED_PLACED_ONCE`, `LARP_BUFFER_SEQ_ISOLATE` ? `99.5%` native stage adoption). Paired with a 64-sharded `O(1)` `HostHeap` descriptor reverse index, zero-TLS `stage::fast_with_dynamic`, lock-free `LARP_WHOLE_ATOMIC` shadow claims, default-on submit/heap/copy optimizations (`LARP_SHADOW_FAST_LOOKUP`, `LARP_PLANE_MAIN_HEAP`, `LARP_ECL_COALESCE`, `LARP_SUBMIT_POST_OFFLOAD`, `LARP_ASYNC_METER`, `LARP_PRECISE_COPY_WAIT`, `LARP_FAST_VALUE_WATCH`), and gated release QPC/remake counters (`LARP_SUBMIT_PHASE_CLOCKS`, `LARP_REMAKE_COUNTS`) ? lifting Series X on a 6 GB RTX 4050 + i5-13420H from `20.8` to `22.8?22.9 FPS` (`-4.2 ms` avg, `-10 to -24 ms` p95 on `4.5k?8k`-draw peaks, `96%` GPU busy, `0` shader cache invalidation).
- **Async SIMD Audio DSP & Subrender Scheduler (`dsp_hooks.rs`, `subrender.rs`, `tupdate.rs`)**: AVX/SIMD convolver (`LARP_CONV_SIMD`), off-thread DSP (`LARP_DSP_AHEAD`), subrender unlock-wake (`LARP_SUBRENDER_UNLOCK_WAKE`), and optional LPT scheduling (`LARP_SUBRENDER_LPT`) / parallel deferred recording (`LARP_DEFER`, `LARP_XLATE_PLACE`).
- **Lock-Free ReBAR Fed-Heap Submit & Async-Compute Overlap (`heapfeed.rs`, `host.rs`, `queues.rs`)**: Eliminates synchronous BAR1 drain waits (`0.00 ms` fed-heap submit) and signals copy preludes before heavy graphics lists.

### Upstream `v0.8.1` Engine Parity, Beer RR, Shader Optimization & QoL
Selectively ported from `larp-more-better v0.8.1` while strictly preserving Jinx's 4–6 GB VRAM architecture and zero frametime regression:

- **Shader Translator, Optimizer & `VSH4` / `VICCERT2` Cache (`larp-shader`, `larp-pipeline`, `shader_cache.rs`, `shader_cert.rs`)**: Full `USER_ZERO` root-constant foliage flicker fix, `TextureCubeArray` far-lamp fix (`#248`), 5K/ultrawide lighting tiles (`#284`), decal reciprocal & `one_wave_lds_race` guards, `VSH4` binary cache format with `VICCERT2` BLAKE3 incremental migration certificates (`jinx.exe shader-cert`), Bucket D shader IR optimizer passes (`LARP_WAVEC_OPT`, `LARP_FAST_FP`, `LARP_FLM3_FAST`, `LARP_WAVE_FAST_SKIP`, `LARP_F1_FAST_SCAN`), and Blackwell-gated `sm_120` register passes.
- **Beer RR Raw Reflections & `LARP_SUN_RR` (`rrraw/`, `rr_sun.rs`, `rrdecode.rs`, `rrhit.rs`, `rrtitle.rs`, `rtultra.rs`)**: Opt-in raw reflection ray + surface/glass/water guide chain (`LARP_RR_RAW=arm|1`) feeding DLSS Ray Reconstruction directly, paired with default-on `LARP_SUN_RR` sun-shadow denoising coordination, `LARP_DLSS_RR_MASK`, and `LARP_RR_SANITIZE_COLOR`.
- **NVAPI Native RT, Bounded COM Reaper & CPU/Audio Speedups (`rt.rs`, `host/completion_reaper.rs`, `cardmem/commit.rs`, `occlusion.rs`, `insertq_thunk.rs`, `placement.rs`, `dstorage/inflate_cache.rs`)**: NVAPI op98 native RT vertex fetch & positions-pool elision (`-42%` RT pool VRAM on NVIDIA), bounded off-thread COM completion reaper (`LARP_HOST_BOUNDED_REAP`), emergency `E_OUTOFMEMORY` single-retry reclaim (`LARP_COMMIT_GIVE_BACK`), AVX2+FMA software occlusion culling (`LARP_RECOMP_OCCLUSION`), Intel SSE4a `insertq` SSE2 thunk (`LARP_PATCH_INSERTQ`), `D16_S8` depth-bias scaling (`LARP_D16_BIAS`), AMD FidelityFX CAS sharpening, and DirectStorage inflate caching.
- **Varied Weather, Live Mixed-Input Prompts & DualSense Touchpad (`larp-weather`, `weather.rs`, `rain.rs`, `prompt_switch.rs`, `prompts/steam.rs`, `gameinput/touchpad.rs`, `mapmouse.rs`)**: Built-in Beer 0.13.0 varied weather (`LARP_WEATHER=off|fix|varied`, `LARP_WEATHER_VARIANCE`), free-roam rain fix (`LARP_RAIN_FIX`), 400 ms debounced live button prompt switching across Xbox / PlayStation / Steam / KB+M (`LARP_MIXED_INPUT`, `LARP_PROMPTS=steam`), Sony VID-gated PS5 DualSense feel (`LARP_DS_PS5_FEEL`), DualSense touchpad map pan & two-finger pinch zoom (`LARP_DS_TOUCHPAD_MAP`), native pause Exit Game, `LARP_NO_LETTERBOX`, and 60–120° first-person FOV.

### Jinx Launcher (`launcher/`)
A native Windows desktop UI built with **Tauri v2**, **React 19**, **TypeScript**, and **Tailwind CSS v4**:

- **Five-Tab Workspace**: `Play`, `Configure`, `Telemetry`, `Library`, and `Settings` in a custom frameless dark UI.
- **Console & Graphics Presets + Two-Way `F10` Sync**: Built-in Series S, Series X, and PS5 Pro presets with JSON import/export and live bidirectional sync with `settings.ini`.
- **Smart Save Finder**: Automatically detects extracted save folders across runtime/emulator directories, ranks saves by progression and recency, shows the active save pill on the `Play` tab, and lets you switch or back up saves safely.
- **Pre-Flight System Health & DLL Manager**: Live checks for VRAM, commit limit, HAGS, VBS/HVCI Memory Integrity, Windows Power Plan, 2 MiB Large Pages (`SeLockMemoryPrivilege`), and GPU-tiered NVIDIA DRS shader heap (`1024 MiB` on 6–8 GB, `2048 MiB` on 10 GB+), with one-click elevated helpers for Pagefile sizing, Large Pages LSA grant, Defender cache exclusion, and SHA-256 verified runtime DLL installs.
- **Advanced CPU & Runtime Flags UI**: Non-destructive toggles for runtime `LARP_*` flags, bulk `KEY=VALUE` paste/edit, and one-click Reset to Defaults.

See [`docs/CHANGELOG.md`](docs/CHANGELOG.md) for the complete technical history and measured telemetry.

---

## Requirements

- **OS**: Windows 10/11 x64
- **Runtime Build**: Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), Visual Studio C++ Build Tools (MSVC), and Windows 10/11 SDK with `dxc.exe`
- **Launcher Build (optional)**: Node.js 20+ and npm (for `launcher/`)

---

## Building & Deploying

### Runtime (`jinx.exe`)

Always build with `--release` (Thin LTO). Avoid `--profile dist` (Fat LTO regresses frametimes by `~3 ms` on hot recording loops).

```powershell
# Recommended: compile target\release\jinx.exe (Thin LTO), run blob invariant test, and print SHA-256
.\scripts\build-deploy.ps1 -RunTests

# Build and deploy directly to your runtime bin folder
.\scripts\build-deploy.ps1 -RunTests -Deploy -DeployPath "C:\Games\Jinx\runtime\bin\jinx.exe"
```

Or build directly with Cargo:

```powershell
$env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
cargo build --release -p larp
```

Output binary: `target\release\jinx.exe`.

### Jinx Launcher (`launcher/`)

```powershell
cd launcher
npm install
npm run build        # TypeScript + Vite production frontend bundle
npm run tauri build  # Native Windows Tauri binary (launcher\src-tauri\target\release\jinx-launcher.exe)
```

For live development: `npm run tauri dev`.

### Running Tests

```powershell
$env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
cargo test --workspace --lib -- --test-threads=1
pwsh -NoProfile -File packaging/frontier-launcher/tests/launch-options.Tests.ps1
```

---

## Repository Layout

| Path | Description |
|---|---|
| `apps/larp/` | CLI runtime front end (`jinx.exe`), title render-layer remake, subrender scheduler, and hooks |
| `crates/` | Core Rust crates (`larp-core`, `larp-gpu`, `larp-hle`, `larp-shader`, `larp-loader`, `larp-pipeline`, `larp-game`, `larp-recomp`, etc.) |
| `launcher/` | **Jinx Launcher** desktop GUI (Tauri v2 Rust backend + React 19 / Tailwind v4 frontend) |
| `shaders/replace/` | Open-source HLSL shader replacements compiled via `dxc` |
| `packaging/` | Shader tuning table and legacy Frontier Launcher scripts/tests |
| `scripts/` | Build and deployment helpers (`build-deploy.ps1`) |
| `docs/` | Changelog, quickstart, environment variables, controls, launcher templates, and troubleshooting |

---

## Documentation

- [`docs/CHANGELOG.md`](docs/CHANGELOG.md) — Engineering changelog and verified performance/VRAM telemetry
- [`docs/vram-and-streaming-findings.md`](docs/vram-and-streaming-findings.md) — Low-VRAM (4 GB & 6 GB) architecture, IDA Pro streaming pager findings, and measured cross-rig telemetry
- [`docs/frametime-and-cpu-optimization-findings.md`](docs/frametime-and-cpu-optimization-findings.md) — Series X CPU frame-time optimization, LLVM profile hotspots, draw-bucket benchmarks, and disproven experiments
- [`docs/setup-and-quickstart.md`](docs/setup-and-quickstart.md) — First-run setup, Jinx Launcher guide, 6 GB VRAM settings, and save migration
- [`docs/environment-variables.md`](docs/environment-variables.md) — Complete CLI subcommands and `LARP_*` runtime switches
- [`docs/controls-and-input.md`](docs/controls-and-input.md) — Keyboard, mouse, Xbox, and PlayStation controller setup
- [`docs/troubleshooting-and-crashes.md`](docs/troubleshooting-and-crashes.md) — Common issues, DRED diagnostics, and log collection
- [`docs/releases.md`](docs/releases.md) — Release format, checksum verification, and build instructions
- [`AGENTS.md`](AGENTS.md) — Engineering playbook, hardware budgets, and invariants for contributors and AI agents
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — Pull request standards and verification checklist

---

## Upstream & Credits

Jinx is built on top of the open-source [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) project (`v0.5.1`, commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`). All credit for the underlying translation layer, shader compiler, HLE modules, and shader replacements goes to the `larp-more-better` authors and contributors.

## License

Jinx is free software distributed under the **GNU General Public License v3.0 or later**. See [`LICENSE`](LICENSE) for full terms.
