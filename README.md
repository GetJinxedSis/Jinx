<div align="center">

<img src="docs/assets/jinx-hero.svg?v=0.8.0" alt="JINX v0.8.0 — Windows Direct3D 12 Runtime & Desktop Launcher" width="100%" />

*Jinx Carbon frosted-glass D3D12 overlay & desktop launcher · Hardware VRS · In-place UAV alias clears · Async GPU submission & DirectStorage prefetch · Lossless 4–6 GB VRAM residency*

[Quick Start](docs/setup-and-quickstart.md) · [Performance Findings](docs/frametime-and-cpu-optimization-findings.md) · [VRAM Architecture](docs/vram-and-streaming-findings.md) · [PS5 Pro 6 GB VRAM](docs/ps5-pro-6gb-vram-optimization.md) · [Changelog](docs/CHANGELOG.md) · [Troubleshooting](docs/troubleshooting-and-crashes.md)

</div>

---

## Verified Hardware Results at a Glance (`v0.7.0`)

Measured on a **6 GB NVIDIA RTX 4050 Laptop** (`5,152 MB` stock / `5,860 MB` WDDM DXGI local ceiling) + **Intel Core i5-13420H** (4P + 4E, 16 GB RAM) running **Xbox Series X** at 1080p DLSS-RR Quality, Frame Generation OFF, with **zero texture downgrades** and **`Cache: PARTIAL`** (only 12 tuned shader hashes retranslate on upgrade — zero full cache rebuild):

| Metric | Pre-`v0.7.0` Baseline | **Jinx `v0.7.0`** | Improvement |
| --- | ---: | ---: | --- |
| **Overall Steady GPU Time (`real_gfx`)** | `41.22 ms` (`40.16` med) | **`34.33 ms` (`33.59` med)** | **`-6.89 ms` (`-16.7%`)** |
| **City Street Driving GPU Time (`real_gfx`)** | `38.41 ms` | **`29.25 ms` (`29.02` med)** | **`-9.16 ms` (`34+` FPS GPU headroom)** |
| **Draw-Matched `6k–8k` Draws (`real_gfx` / FPS)** | `42.46 ms` / `13.51 FPS` | **`33.46 ms` / `17.99 FPS`** | **`-9.00 ms` · `+33.2%` FPS** |
| **Overall Steady Throughput (FG OFF)** | `14.31 FPS` | **`17.77 FPS` (`20.2` street / `25.4` peak)** | **`+24.2%` raw base FPS** |
| **Alias-Pool Discard Zeroing (`list start`)** | `1.48 ms` (`72 GB` copy loop) | **`0.87 ms` (in-place UAV clear)** | **`-41%` GPU (`-54%` microbench) · 100% intact lighting** |
| **CPU Frame-Start Gap (`flight to_phases`)** | `29.3 ms` (pre-async submit) | **`13.4 ms` avg (`8.9 ms` street)** | **`-54%` to `-70%` CPU wait** |
| **Submit-Thread Prep (`preparing`)** | `8.0 – 9.0 ms` | **`3.6 – 4.7 ms`** | **`-48%` submit CPU** |
| **DirectStorage Streaming & Load Time** | Slow-read spikes under load | **`0` slow reads · `~26 s` Continue → play** | **Prefetch + priority & zero-copy mip reads** |
| **Steady 6 GB VRAM Residency (Series X + FG)** | `5,267 MB` (`100%` over budget) | **`4,621 med / 4,837 peak MB`** | **`0%` over budget · `-230 MB` driver slab** |

### PS5 Pro Preset on 6 GB VRAM (`1080p`, DLSS-RR Balanced + 2x FG, Zero Downgrades)

| Metric | Baseline (Run 1) | **Jinx `v0.7.0`** | Improvement |
| --- | ---: | ---: | --- |
| **Median `dxgi_local` VRAM** | `5,161 MB` | **`4,749 MB`** (`4,806` census med) | **`-412 MB`** (under `4,830 MB` target) |
| **`OVER_BUDGET` Census (`> 5,152 MB`)** | `51.9%` (`14/27`) | **`5.9%` (`0/28` above `4.5k` draws)** | **`~9×` reduction** |
| **GPU Utilization** | `88%` | **`98%`** (`96–98%` across all buckets) | **`+10 pp`** |
| **Gameplay Frame Time (`draws >= 2,500`)** | `17.2 FPS` (`p50 55.1 / p95 68.8 ms`) | **`21.3 FPS` (`p50 45.5 / p95 53.3 ms`)** | **`+4.1 FPS` · `-9.6 ms` p50 · `-15.5 ms` p95** |
| **`geometry pieces` Peak / Pager Storms** | `757 MB` / `1.17M` refusals/min | **`493 MB` / `0` refusal storms** | **`-264 MB` peak geom · crisp mips** |

---

## Performance & VRAM Charts

### 1. Xbox Series X GPU & CPU Frame Pipeline (`v0.7.0`)
<p align="center">
  <img src="docs/assets/series-x-frametime-by-density.svg?v=0.7.1" alt="v0.7.0 Series X GPU and Frame Pipeline Improvements" width="100%" />
</p>

### 2. Core Engine Upgrades Across GPU, CPU & Streaming
<p align="center">
  <img src="docs/assets/cpu-hotspots-impact.svg?v=0.7.1" alt="v0.7.0 Core Engine Upgrades Summary" width="100%" />
</p>

### 3. Lossless 6 GB VRAM Residency vs. DXGI Ceiling
<p align="center">
  <img src="docs/assets/series-x-vram-budget.svg?v=0.7.1" alt="6 GB GPU VRAM Residency vs DXGI Local Budget" width="100%" />
</p>

---

## Key Capabilities

### 1. GPU Shader Pipeline, Hardware VRS & In-Place Alias Clears
- **In-Place Alias-Pool UAV Zero Clears (`LARP_DISCARD_ZERO_UAV`, default ON):** Replaces `80k+` `CopyTextureRegion` chunk loops (`~72 GB` VRAM copy traffic per 30 s) with persistent paired CPU+GPU `ClearUnorderedAccessView{Uint,Float}` clears folded directly into the title's barrier batch, cutting `list start` overhead by **`-41%`** with 100% lossless lighting and minimal heap-only state invalidation.
- **G-Buffer-Safe Hardware Variable-Rate Shading (`LARP_VRS=safe`, default ON):** Queries D3D12 `OPTIONS6` (Tier 1 & Tier 2), auto-arms hardware VRS cleanly at boot, and clamps G-buffer & deferred-decal passes to `1×1` in default **`Safe`** mode (eliminating sunlit asphalt/foliage grain under 1080p DLSS-RR) while keeping hardware VRS on non-G-buffer passes. Configurable directly via **Jinx Launcher → Configure → World & Fixes (PC Rig)** or the **`F10` Overlay → VISUALS** (`Safe`, `Steady 2×1`, `Full`, `Off`) — no `settings.ini` editing needed.
- **104-Entry Per-Hash Shader Tune Table (`Cache: PARTIAL`):** Extends the verified shader tune table (`92 → 104` entries) with Ada (`sm_89`) hot-shader tuning (`byte_loop` + `early_counts` on untuned hot mesh stages, `demand_sink: ExitLoadsOnly` on top pixel shaders, and `pressure_hoist: false` on high-register RT/GI compute passes) plus drop-in `shader_overrides/*.json` support — zero global cache invalidation.
- **Per-List Stencil-Twin Copy Elision & Dispatch Safety:** Tracks per-list depth-twin equality (`LARP_TWIN_SAME`) to skip redundant copies, keeps large write-combined shader outputs on GPU (`LARP_WC_NO_BACK`, preventing skinned cloth/mesh stretching), and clamps runaway direct compute dispatches past D3D12's `65,535`-group axis limit.

### 2. Async CPU Submission, DirectStorage & Native x86-64 Recompilation
- **Async Submission & Background Pre-Preparation (`LARP_SUBMIT_AHEAD` + `LARP_SUBMIT_AHEAD_PREWAIT`):** Dedicated `larp-submit-ahead` and `larp-submit-translate` threads offload `~10–13 ms/frame` of `ExecuteCommandLists` prep, queue `Signal`/`Wait` calls, and `>= 8`-list refresh spans off the title render thread, with early-drain wakeups, `O(log N)` BTree retirement queues, and 128-entry burst depth.
- **Direct BAR1 Buffer Writes & Zero-Syscall Heap Reads:** `LARP_OBJECT_DIRECT` writes mapped buffer-object closes straight into BAR1 VRAM without staging DMAs, `LARP_SAFECOPY_PRIVATE` caches committed private graphics-heap pages via lock-free seqlocks, and `LARP_PC_HEAPS_QUICK` skips OS zeroing with whole-heap cover maps.
- **DirectStorage Streaming Overhaul:** Sequential `PrefetchVirtualMemory` read-ahead (`LARP_DSTORAGE_PREFETCH`), mmap archive reads, inverted priority tie-break fix, polled realtime barrier promotion, zero-copy plain mip reads, lock-free empty probes, and opt-in background I/O priority (`LARP_DSTORAGE_LOW_IO_PRIO=1`) deliver **`0` slow reads** and `~26 s` world loads.
- **Native Flat Descriptor Tables (`99.52%` Adoption) & AVX2+FMA Recompilation:** 64-sharded `O(1)` descriptor reverse index, zero-TLS fast paths, phase-aware SysDependency spin with linked-pool recheck (`32,768+` stranded-job saves), Windows 11 EcoQoS opt-out (`LARP_DISABLE_ECOQOS`), D3D12 background compile guard (`LARP_D3D_BG_IDLE`), adaptive GPU keep-awake (`LARP_CARD_AWAKE`), and native AVX2+FMA audio DSP (Ring-E mixer, VBAP, envelope follower, 8-wide SIMD FFT convolver).

### 3. Lossless 4–6 GB VRAM Management & Streamline Stability
- **Shared Zeroed Owned-Buffer Slabs (`LARP_OWNED_SLAB`):** Places `<= 1 MiB` owned GPU buffers into shared `DEFAULT` heaps (`-230 MB` driver `unnamed_card` overhead, eliminating `1–3 ms` kernel `CreateCommittedResource3` stalls).
- **WDDM Residency Reclaim & Pagefile-Aware Commit (`LARP_RESIDENCY_RECLAIM` + `LARP_COMMIT_GROWTH`):** Safely re-asserts `SetResidencyPriority` when local headroom returns after spills, and accounts for growable Windows pagefiles so 16 GB RAM rigs never falsely throttle under `DRAWN_COMMIT_LOW`.
- **Lazy Depth Twins, Fine Sparse Packing & PS5 Pro 6 GB Residency:** Disjoint `TwinHeap` aliasing (`-194 MB`), `512 KiB` sparse tile heaps, off-thread `larp-heap-reaper`, NVAPI op98 native RT vertex fetch (`-42%` RT pool VRAM), `LARP_UI_HALF=1` 4K UI DSV halving (`-46 MB`), proactive `< 7 GiB` `texheap` compaction, and per-frame mip upload pacing (`48 MB/frame` optional-upgrade budget).
- **Rock-Solid Streamline DLSS FG & Multi-FG Support:** Expanded input/HUD-less/UI capture pools (`MAX_SKODAR_COPIES = 10`, `HUD`/`UI_TEXTURES = 8`), scaled premultiplied UI planes for non-4K FG, foreground `FocusGate`, 4-frame warmup, and synchronized queue `Present()` (`0` loading hangs, `0` Event 153 TDR crashes), plus opt-in `LARP_MOVIE_GATE` and pause-menu idle power saver (`LARP_PAUSE_IDLE_SECS`).

### 4. Visual Fidelity, Weather, Audio & Input
- **Upscaling & Sharpening:** Native DLSS Super Resolution, DLSS Ray Reconstruction (raw guide pipeline, continuous firefly/NaN HDR guard, sun-shadow coordination), FSR 3.1/4, XeSS 2/3, FidelityFX CAS sharpening, opt-in `LARP_ANISO` (`2x–16x`), and `LARP_MIP_BIAS`.
- **Dynamic Weather, Audio & QoL:** Built-in varied weather engine (`off | fix | varied`), free-roam rain fix, native pause **Exit Game**, borderless cutscenes (`LARP_NO_LETTERBOX`), 60–120° first-person FOV, process-wide `LARP_KEEP_AWAKE` for gamepad sessions, and opt-in stereo fallback (`LARP_STEREO_AUDIO=1`) for Realtek/Nahimic/Equalizer APO setups.
- **Live Mixed-Input Prompts & Native Per-Action `bindings.ini`:** Instant prompt switching across Xbox, PlayStation, Steam, and KB+M, PS5 DualSense haptics/triggers & touchpad map gestures, direct RAGE 9 `INPUT_*` key mapping (`LARP_NATIVE_KEYS`, RDR2-adapted preset), `F6` mouse capture, and virtual-stick minigame controls.

### 5. Jinx Carbon Desktop Launcher `v0.8.0` & GPU Frosted-Glass Overlay
- **Jinx Carbon Desktop Launcher (`launcher/`):** Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 app with bundled variable Inter & JetBrains Mono typography, 3 live-synced Carbon themes (*Obsidian Ice*, *Vice Crimson*, *Tactical Amber*), modular `PlayStage`, `ConfigureStage`, `LibraryStage`, `SettingsStage`, and `TelemetryStage` views; animated toggle switches, custom range sliders, compact dropdowns, and searchable `advancedFlags` registry covering every `LARP_*` switch; **Unified Launch Preview** (Normal / Safe Mode + Copy PowerShell/Markdown); **VISE mod & update manager**; **Smart Save Finder**; and **non-destructive Save Restore** (preserves `settings.ini`, `menu_style.ini`, and `jinx-user-presets.ini`).
- **Native Telemetry Analyzer & A/B Session Diff:** Built-in `frame-report`-grade `play*.log` parser (`p50`/`p95`/`p99`/jitter, `flight breakdown`, `submit ahead`, DirectStorage waits, VRAM residency, 4 draw-density buckets) with gridded charts, side-by-side A/B comparison, and 1-click Markdown export.
- **Pre-Flight System Health & Cache Inspector:** Checks DXGI VRAM headroom, growable pagefile commit, HAGS, VBS/HVCI, Power Plan, Large Pages, NVIDIA DRS shader heap, and `621.xx` driver advisories, plus a read-only `VICCERT2` shader-cache inspector.
- **GPU Frosted-Glass `F10` Command Drawer & `F9` / `F12` Tools:** Real 2-pass Dual-Kawase D3D12 backdrop blur (0 B idle VRAM), smooth GPU slide/fade transitions, 2× supersampled text + procedural SDF vector icons, slim `56 px` left icon rail, toggle switches, expandable dropdowns, inertial scrolling, live bidirectional `settings.ini` + theme sync, live DLSS preset & FG switching (DLSS / FSR / XeSS 2x–4x / MVFG / Skodar), `F9` Telemetry Deck & Pill, `F12` timed benchmark capture (JSON + CSV), `F10` Emergency VRAM Trim, and zero-allocation `flight.mmap` + Windows Event Log crash bundler.

---

## Quick Start

> You must supply your own legally obtained copy of `game_scarlett_master.exe`. No copyrighted game assets, keys, or proprietary SDK binaries are included in this repository.

1. Download **`jinx-win64.zip`** and **`SHA256SUMS.txt`** from [GitHub Releases](https://github.com/GetJinxedSis/Jinx/releases/latest) or [GTAHub Releases](https://git.gtahub.st/GetJinxedSis/Jinx/releases).
2. Verify the archive hash in PowerShell:
   ```powershell
   Get-FileHash .\jinx-win64.zip -Algorithm SHA256
   ```
3. Extract and launch **`jinx-launcher.exe`**, point it to `game_scarlett_master.exe`, run **Pre-Flight System Health**, pick a preset (**Series S** for 4 GB GPUs, **Series X** for 6 GB+ GPUs), adjust **Hardware VRS** (`Safe` by default) in **Configure → World & Fixes (PC Rig)** or the **`F10` overlay**, and click **Play**.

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
.\scripts\package-release.ps1 -Version "v0.8.0"
```

---

## Documentation

| Guide | Contents |
| --- | --- |
| [`docs/CHANGELOG.md`](docs/CHANGELOG.md) | Full release history (`v0.8.0` down to `v0.1.0`) and verified telemetry |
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
