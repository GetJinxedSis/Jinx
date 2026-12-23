<div align="center">

<img src="docs/assets/jinx-hero.svg" alt="JINX v0.6.0 — Windows Direct3D 12 Runtime & Desktop Launcher" width="100%" />

*Low-overhead CPU submission · Lossless 4–6 GB VRAM residency · Zero multi-second freezes · Warm Noir overlay & desktop launcher*

[Quick Start](docs/setup-and-quickstart.md) · [Performance Findings](docs/frametime-and-cpu-optimization-findings.md) · [VRAM Architecture](docs/vram-and-streaming-findings.md) · [PS5 Pro 6 GB VRAM](docs/ps5-pro-6gb-vram-optimization.md) · [Changelog](docs/CHANGELOG.md) · [Troubleshooting](docs/troubleshooting-and-crashes.md)

</div>

---

## Verified Hardware Results at a Glance

Measured on a **6 GB NVIDIA RTX 4050 Laptop** (`5,152 MB` DXGI local ceiling) + **Intel Core i5-13420H** (4P + 4E, 16 GB RAM) running **Xbox Series X** at 1080p DLSS-RR Balanced, Frame Generation OFF, with **zero visual downgrades**:

| Metric | Unoptimized Baseline | **Jinx `v0.5.0`** | Improvement |
| --- | ---: | ---: | --- |
| **Peak Draw-Spike Frame Time (`6k–12k` draws/f)** | `59.5 ms` (`p95 71.3 ms`) | **`41.3 ms` (`p95 47.3 ms`)** | **`-18.2 ms` avg · `-24.0 ms` p95** |
| **Dense Urban Frame Time (`4.5k–6k` draws/f)** | `50.1 ms` (`p95 65.2 ms`) | **`45.9 ms` (`p95 55.2 ms`)** | **`-4.2 ms` avg · `-10.0 ms` p95** |
| **Overall Series X Throughput & GPU Utilization** | `20.82 FPS` (`92%` busy) | **`22.82–22.88 FPS` (`96%` busy)** | **`+10%` FPS · `-40%` CPU prep (`9.0 → 5.4 ms`)** |
| **Steady-State Series X VRAM (6 GB GPU)** | `5,267 MB` (`100%` over budget) | **`4,580 med / 4,659 peak MB`** | **`-608 MB` · `0%` over budget (`493 MB` headroom)** |
| **Multi-Second Mission Freezes (`> 1,000 ms`)** | `13.6% – 15.8%` (`2.4–5.8 s` worst) | **`0.0%` (`0` freezes across 24 min)** | **Eliminated · `0` softlocks** |
| **Native Flat Descriptor Table Adoption** | `0.0%` (`0 / 18.87M` stages) | **`99.52%` (`20.95M / 21.05M`)** | **`rec.stand` `-91%` (`9.59 → 0.88 ms`)** |

### PS5 Pro Preset on 6 GB VRAM (`1080p`, DLSS-RR Balanced + Skodar 2x FG, Zero Downgrades)

Measured on the same **RTX 4050 Laptop 6 GB** (`5,152 MB` DXGI local ceiling, `LARP_UI_HALF=1`, `Cache: NONE`):

| Metric | Baseline (Run 1) | **Optimized (`main`)** | Improvement |
| --- | ---: | ---: | --- |
| **Median `dxgi_local` VRAM** | `5,161 MB` | **`4,749 MB`** (`4,806` census med) | **`-412 MB`** (under `4,830 MB` target) |
| **`OVER_BUDGET` Census (`> 5,152 MB`)** | `51.9%` (`14/27`) | **`5.9%` (`2/34`, `0/28` above `4.5k` draws)** | **`~9×` reduction** |
| **GPU Utilization** | `88%` | **`98%`** (`96–98%` across all buckets) | **`+10 pp`** (pinned at 75 W ceiling) |
| **Gameplay Frame Time (`draws >= 2,500`)** | `17.2 FPS` (`p50 55.1 / p95 68.8 ms`)* | **`21.3 FPS` (`p50 45.5 / p95 53.3 ms`)** | **`+4.1 FPS` · `-9.6 ms` p50 · `-15.5 ms` p95** |
| **`geometry pieces` Peak / `texheap` Peak Frag** | `757 MB` / `281 MB` | **`493 MB` / `178 MB`** (`62 MB` at peak) | **`-264 MB` peak geom · `~2.6×` less churn** |
| **Streaming Pager Storms & Blurry Mips** | `677k–1.17M` refusals/min | **`0` refusal storms · crisp textures** | **Eliminated** |

*Matched `draws >= 2,500` baseline from first optimized capture (`play-2.log`); see [`docs/ps5-pro-6gb-vram-optimization.md`](docs/ps5-pro-6gb-vram-optimization.md) for all five hardware runs and audit breakdowns.*

---

## Performance & VRAM Charts

### 1. Frame Time Across Scene Draw-Call Density
<p align="center">
  <img src="docs/assets/series-x-frametime-by-density.svg" alt="Series X Frame Time by Scene Draw Density" width="100%" />
</p>

### 2. Profile-Driven CPU Hot-Path Engineering
<p align="center">
  <img src="docs/assets/cpu-hotspots-impact.svg" alt="v0.5.0 CPU Hot-Path Engineering Summary" width="100%" />
</p>

### 3. Lossless 6 GB VRAM Residency vs. DXGI Ceiling
<p align="center">
  <img src="docs/assets/series-x-vram-budget.svg" alt="6 GB GPU VRAM Residency vs DXGI Local Budget" width="100%" />
</p>

---

## Key Capabilities

### 1. CPU Frame-Time & Command-Stream Architecture
- **Native Flat Descriptor Tables (`99.52%` Adoption):** Stages bind flat per-frame word tables natively with per-list memoization and unpacked-slot fast paths, slashing stage recording overhead (`rec.stand` `9.59 → 0.88 ms`, `rec.tbl` `12.07 → 7.03 ms`).
- **64-Sharded `O(1)` Descriptor Reverse Index:** Replaces global-mutex linear scans (`1.05 billion` iterations per 90 s in profiling) with 64 cache-line-aligned shards that auto-promote hot buckets from compact `Small(Vec)` to `O(1)` `FastSet`.
- **Zero-TLS Fast Paths & Lock-Free Shadow Claims:** Eliminates `~676M` hot-path TLS swaps and counter increments per 90 s, replaces global shadow locks with lock-free per-shadow CAS claims, coalesces independent `ExecuteCommandLists` preludes, and moves 5-second telemetry off `Present`.
- **Native Render-Layer Remake & Async SIMD Audio:** Direct draw/flush state bridging, precomputed per-PSO bind plans, render-target deduplication, AVX2+FMA software occlusion culling, Intel `insertq` SSE2 acceleration, and an off-thread 8-wide SIMD FFT audio convolver.

### 2. Lossless 4–6 GB VRAM Management & Zero-Freeze Stability
- **Lazy-on-UAV Depth Twins & Disjoint Aliasing:** Defers depth UAV twin creation until a real UAV write occurs and aliases disjoint twins in `TwinHeap`, saving **`~194 MB`** at `100%` activation precision.
- **Fine Sparse Packing & Off-Thread WDDM Heap Reaper:** Packs `128 KiB` geometry/RT sparse chunks into `512 KiB` heaps on `< 7 GiB` GPUs with `<= 16 KiB` small-piece isolation, VRAM-tiered ReBAR-safe upload pools (`< 5 GiB` and `< 7 GiB` tiers), and asynchronous `larp-heap-reaper` + bounded COM completion reaping to eliminate submit-thread release stalls.
- **Tuned Streaming Pager & Dynamic Kept-Mip Policy:** Preserves console-invariant streaming categories (`80 / 100 / 8 / 1 MiB`) on a `2,720 MiB` 6 GB unified floor with non-blocking yields, dynamic `192 / 128 / 48 MiB` kept-mip pressure stepping, and `O(N)` eviction that protects the hot working set.
- **Smart Frame Generation & RT Memory Savings:** NVAPI op98 native RT vertex fetch with positions-pool elision (**`-42%` RT pool VRAM**), immediate cutscene `DLSSG_OFF` switching (`~0.1 ms`), direct HUDLess buffer reuse (`-72 MB`), idle XeFG allocation gating (`-120–180 MiB`), and undispatched compute PSO skip on `< 10 GiB` cards.
- **PS5 Pro 6 GB Alias-Pool, Proactive Compaction & 1080p UI Sizing:** Narrows and disables Beer RR (`rrraw`) guide exemptions while `cardmem::share_pool()` is active (`rt_ds` `637 → 512 MB`, `639` members / `2,032 MB` packed into `603 MB`), caps `dlss/mask_combine` rings to 1 barrier-ordered slot on `<= 12 GiB` (`-6 MB`), fixes `LARP_UI_HALF=1` 4K UI DSV halving + viewport/clear-rect scaling (`-46 MB` gameplay), triggers proactive `< 7 GiB` `texheap` compaction (`used > target && frag >= 64 MiB` or `frag >= 160 MiB`, `30 s` cooldown), and accelerates sparse geometry/RT chunk idle unmap (`2.0 s → 0.5 s`) once `used >= target()`.

### 3. Visual Fidelity, Weather & Input
- **Raw Ray-Traced Reflections & Sun-Shadow Coordination:** Opt-in raw reflection ray + surface/glass/water guide pipeline feeding DLSS Ray Reconstruction directly, paired with sun-shadow denoising coordination, continuous firefly/NaN HDR sanitization, and AMD FidelityFX CAS sharpening.
- **`VSH4` Shader Cache & `VICCERT2` Incremental Migration:** Content-addressed BLAKE3 migration (`jinx.exe shader-cert`) keeps unchanged translated shaders warm across updates, backed by native GFX10 → DXIL optimizations (foliage flicker fix, distant `TextureCubeArray` lamps, 5K/ultrawide tiles, `D16_S8` depth-bias fix, water disturber ordering).
- **Dynamic Varied Weather & QoL:** Built-in varied weather system (`off | fix | varied` + configurable variance), free-roam rain fix, native pause **Exit Game**, borderless cutscene mode (`LARP_NO_LETTERBOX`), runtime aim-vignette toggle, and 60–120° first-person FOV.
- **Live Mixed-Input Prompts & DualSense Support:** 400 ms debounced live button-prompt switching across Xbox, PlayStation, Steam, and KB+M, Sony VID-gated PS5 DualSense haptics/triggers, touchpad map pan + two-finger pinch zoom, **native per-action `bindings.ini` mapping** (`LARP_NATIVE_KEYS`, RDR2-adapted preset), mouse auto-capture (`F6` toggle), and persistent virtual-stick minigame controls (`INPUT_LOCKPICK_*` auto, hold `Alt`, `F4` cycle, `MMB` recenter).

### 4. Jinx Launcher & Warm Noir In-Game Overlay
- **Native Desktop Launcher (`launcher/`):** Built in Tauri v2, React 19, TypeScript, and Tailwind CSS v4 with dedicated `LibraryStage`, `SettingsStage`, and `TelemetryStage` views, `CommandPalette`, `ConflictBanner`, `BenchmarkCompare`, live DXGI GPU detection, incremental `play.log` streaming, Focus/Stop session lifecycle, F10 preset export, 1-click GPU auto-tuner, Series S / Series X / PS5 Pro presets, **Smart Save Finder**, and SHA-256 verified runtime DLL installs.
- **Pre-Flight System Health Suite:** Live checks for VRAM headroom, Windows Pagefile/Commit limit, HAGS, VBS/HVCI Memory Integrity, Power Plan, 2 MiB Large Pages, and GPU-tiered NVIDIA DRS shader heap sizing, with one-click elevated setup helpers.
- **Warm Noir `F10` Drawer & `F9` Telemetry Deck:** Docked in-game `F10` settings drawer with live bidirectional `settings.ini` sync, live DLSS preset switching, native **XeSS FG 2x/3x/4x** & **DLSS/FSR FG**, `F9` compact FPS pill + 120-frame rolling sparkline & stacked VRAM gauge, `F12` timed benchmark capture (JSON + CSV with Champagne Gold summary toast), `F10` **Emergency VRAM Trim**, and a zero-allocation `flight.mmap` crash bundler.

---

## Quick Start

> You must supply your own legally obtained copy of `game_scarlett_master.exe`. No copyrighted game assets, keys, or proprietary SDK binaries are included in this repository.

1. Download **`jinx-win64.zip`** and **`SHA256SUMS.txt`** from [GitHub Releases](https://github.com/GetJinxedSis/Jinx/releases/latest) or [GTAHub Releases](https://git.gtahub.st/GetJinxedSis/Jinx/releases).
2. Verify the archive hash in PowerShell:
   ```powershell
   Get-FileHash .\jinx-win64.zip -Algorithm SHA256
   ```
3. Extract and launch **`jinx-launcher.exe`**, point it to `game_scarlett_master.exe`, run the **Pre-Flight System Health** check, pick a preset (**Series S** for 4 GB GPUs, **Series X** for 6 GB+ GPUs), and click **Play**.

Full first-run instructions and recommended 4–6 GB settings are in [`docs/setup-and-quickstart.md`](docs/setup-and-quickstart.md).

---

## Building From Source

### Requirements
- **OS:** Windows 10/11 x64
- **Runtime:** Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml), Visual Studio C++ Build Tools (MSVC), and Windows 10/11 SDK with `dxc.exe`
- **Launcher (optional):** Node.js 20+ and npm

### Build & Test Commands

Always build the runtime with `--release` (Thin LTO). Avoid `--profile dist` (Fat LTO regresses frametimes by `+3 ms` on hot recording loops).

```powershell
# Compile target\release\jinx.exe (Thin LTO), run blob invariant test, and print SHA-256
.\scripts\build-deploy.ps1 -RunTests

# Build and deploy directly to your runtime bin folder
.\scripts\build-deploy.ps1 -RunTests -Deploy -DeployPath "C:\Games\Jinx\runtime\bin\jinx.exe"

# Build the native Tauri v2 desktop launcher
cd launcher
npm install
npm run tauri build

# Package release zip + SHA256SUMS.txt
.\scripts\package-release.ps1 -Version "v0.6.0"
```

---

## Documentation

| Guide | Contents |
| --- | --- |
| [`docs/CHANGELOG.md`](docs/CHANGELOG.md) | Full release history (`v0.6.0` down to `v0.1.0`) and verified telemetry |
| [`docs/frametime-and-cpu-optimization-findings.md`](docs/frametime-and-cpu-optimization-findings.md) | Series X CPU frame-time analysis, LLVM profile hotspots, draw-density benchmarks, and rejected experiments |
| [`docs/vram-and-streaming-findings.md`](docs/vram-and-streaming-findings.md) | 4 GB & 6 GB VRAM architecture, binary streaming pager analysis, and cross-rig telemetry |
| [`docs/ps5-pro-6gb-vram-optimization.md`](docs/ps5-pro-6gb-vram-optimization.md) | PS5 Pro 6 GB VRAM residency audit, alias-pool/compaction/UI-half fixes, 5-run telemetry, and saved next steps |
| [`docs/setup-and-quickstart.md`](docs/setup-and-quickstart.md) | First-run setup, Jinx Launcher guide, 6 GB VRAM tuning, and save migration |
| [`docs/environment-variables.md`](docs/environment-variables.md) | Complete CLI subcommands and `LARP_*` runtime switches |
| [`docs/controls-and-input.md`](docs/controls-and-input.md) | Keyboard, mouse, Xbox, and PlayStation controller setup |
| [`docs/troubleshooting-and-crashes.md`](docs/troubleshooting-and-crashes.md) | Common exit codes, DRED diagnostics, laptop EC stutter fixes, and bug reporting |
| [`docs/architecture.md`](docs/architecture.md) | Workspace crate topology and frame dataflow |
| [`AGENTS.md`](AGENTS.md) | Engineering playbook, hardware budgets, and hard invariants for contributors |

---

## License & Credits

Jinx is free software distributed under the **GNU General Public License v3.0 or later** — see [`LICENSE`](LICENSE) for full terms. Jinx builds on the open-source [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) Direct3D 12 translation foundation (`GPL-3.0-or-later`).
