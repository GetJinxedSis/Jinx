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

- **Title Render-Layer Remake & Direct GPU State Bridge (`remake.rs`, `draw.rs`, `port.rs`)**: Direct draw/flush remake (`LARP_REMAKE`, `LARP_REMAKE_DIRECT`, `LARP_REMAKE_WORDS`), precomputed per-PSO bind plans (`LARP_BIND_PLAN`), render-target deduplication (`LARP_HOST_DEDUPE`), plain/ported views (`LARP_PLAIN_VIEWS`, `LARP_PORT_FILL`, `LARP_ONCE_WIDE`), and native descriptor tables (`LARP_TABLE_NATIVE`, `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_BUFFER_SEQ_ISOLATE`).
- **Async SIMD Audio DSP & Subrender Scheduler (`dsp_hooks.rs`, `subrender.rs`, `tupdate.rs`)**: AVX/SIMD convolver (`LARP_CONV_SIMD`), off-thread DSP (`LARP_DSP_AHEAD`), subrender unlock-wake (`LARP_SUBRENDER_UNLOCK_WAKE`), and optional LPT scheduling (`LARP_SUBRENDER_LPT`) / parallel deferred recording (`LARP_DEFER`, `LARP_XLATE_PLACE`).
- **Lock-Free ReBAR Fed-Heap Submit & Async-Compute Overlap (`heapfeed.rs`, `host.rs`, `queues.rs`)**: Eliminates synchronous BAR1 drain waits (`0.00 ms` fed-heap submit) and signals copy preludes before heavy graphics lists.

### Jinx Launcher (`launcher/`)
A native Windows desktop UI built with **Tauri v2**, **React 19**, **TypeScript**, and **Tailwind CSS v4**:

- **Five-Tab Workspace**: `Play`, `Configure`, `Telemetry`, `Library`, and `Settings` in a custom frameless dark UI.
- **Console & Graphics Presets + Two-Way `F10` Sync**: Built-in Series S, Series X, and PS5 Pro presets with JSON import/export and live bidirectional sync with `settings.ini`.
- **Smart Save Finder**: Automatically detects extracted save folders across runtime/emulator directories, ranks saves by progression and recency, shows the active save pill on the `Play` tab, and lets you switch or back up saves safely.
- **DLL & Runtime Manager**: Guided setup and status checks for DLSS, FSR, Streamline, Agility SDK, shader replacements, and NVIDIA shader heap sizing.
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
