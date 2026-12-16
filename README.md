# Jinx

**Jinx** is a performance-engineered Windows Direct3D 12 translation runtime for Xbox Series titles, forked from [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) (`v0.5.1`, upstream commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`) and licensed under **GPL-3.0-or-later**.

Jinx builds as **`jinx.exe`** while retaining the internal `larp-*` workspace crate names for clean compatibility with upstream fixes.

> You need your own legally obtained copy of `game_scarlett_master.exe` to run the title. No copyrighted game assets, keys, or binaries are included in this repository.

## Key Engineering Improvements

Built on the stable `v0.5.1` foundation with zero streaming-pool or compaction cuts, Jinx focuses on eliminating CPU recording overhead, submit-thread stalls, and cross-queue GPU bubbles:

- **Lock-Free ReBAR Fed-Heap Submit Path (`heapfeed.rs`)**: Eliminates synchronous `DRAIN_LOCK` / `wait_in_flight` stalls on `GPU_UPLOAD` ReBAR systems, dropping fed-heap submit overhead from `1.0–3.4 ms` to `0.00 ms`.
- **Single-Pass Descriptor Staging & Per-List PSO Caching (`descriptor/`, `draw.rs`)**: Consolidates descriptor lookup/staging into a single pass (`take_or_quick`) and caches active PSOs per command list, cutting CPU recording (`submit_span`) by ~7–10 ms/frame in city scenes.
- **Submit-Thread Lock Decoupling & Batching (`pieces.rs`, `mips.rs`, `texevents.rs`, `keptagain.rs`)**: Splits lock domains, batches mip/texture event updates, and removes `MIPS.lock()` contention that previously caused `>350 ms` single-frame streaming hitches.
- **Async-Compute Prelude Fence Split (`host.rs`, `queues.rs`)**: Signals copy-prelude batches before heavy graphics lists so async compute passes overlap immediately instead of waiting behind the full graphics pass.
- **Zero-Allocation Hot Paths & Release Telemetry (`draw.rs`, `host.rs`)**: Zero-allocation range promotion (`PromoReaches`), bounded vertex buffer loops, and low-overhead release-mode spike and cross-queue wait diagnostics.

See [`docs/CHANGELOG.md`](docs/CHANGELOG.md) for the full technical history and measured telemetry.

## Requirements

- **OS**: Windows 10/11 x64
- **Toolchain**: Rust toolchain pinned in [`rust-toolchain.toml`](rust-toolchain.toml)
- **Build Tools**: Visual Studio C++ Build Tools (MSVC) and Windows 10/11 SDK with `dxc.exe`

## Building & Deploying

### Option 1: Build helper script (recommended)

```powershell
# Compile target\release\jinx.exe (Thin LTO) and print SHA-256
.\scripts\build-deploy.ps1

# Build and deploy directly to the runtime bin folder
.\scripts\build-deploy.ps1 -Deploy

# Build, deploy, and archive a labeled copy into builds\ (gitignored)
.\scripts\build-deploy.ps1 -Deploy -ArchiveTag "v0.5.1-clean"
```

### Option 2: Direct Cargo build

Always build with `--release` (Thin LTO). Avoid `--profile dist` (Fat LTO regresses frametimes by ~3 ms due to I-cache/code-layout pressure on hot recording loops).

```powershell
$env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
cargo build --release -p larp
```

Output binary: `target\release\jinx.exe`.

### Running Tests

```powershell
cargo test --workspace
pwsh -NoProfile -File packaging/frontier-launcher/tests/launch-options.Tests.ps1
```

## Repository Layout

| Path | Description |
|---|---|
| `apps/larp/` | CLI front end (`jinx.exe`) and runtime host |
| `crates/` | Core Rust runtime crates (`larp-core`, `larp-gpu`, `larp-hle`, `larp-shader`, `larp-loader`, `larp-pipeline`, `larp-game`, `larp-recomp`, etc.) |
| `shaders/replace/` | Open-source HLSL shader replacements compiled via `dxc` |
| `packaging/` | Shader tuning table and Frontier Launcher scripts/tests |
| `scripts/` | Local build and deployment helpers (`build-deploy.ps1`) |
| `docs/` | Changelog, quickstart, environment variables, controls, and troubleshooting |

## Documentation

- [`docs/CHANGELOG.md`](docs/CHANGELOG.md) — Engineering changelog and verified performance telemetry
- [`docs/releases.md`](docs/releases.md) — Release format, checksum verification, and update notes
- [`docs/setup-and-quickstart.md`](docs/setup-and-quickstart.md) — Initial setup and launch guide
- [`docs/environment-variables.md`](docs/environment-variables.md) — Runtime switches and environment variables
- [`docs/controls-and-input.md`](docs/controls-and-input.md) — Keyboard, mouse, Xbox, and PlayStation controller setup
- [`docs/troubleshooting-and-crashes.md`](docs/troubleshooting-and-crashes.md) — Common issues, DRED diagnostics, and log collection
- [`AGENTS.md`](AGENTS.md) — Engineering guardrails, profiling rules, and invariants for contributors and AI agents
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — Pull request standards and verification checklist

## Upstream & Credits

Jinx is built on top of the open-source [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) project (`v0.5.1`, commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`). All credit for the underlying translation layer, shader compiler, HLE modules, and shader replacements goes to the `larp-more-better` authors and contributors.

## License

Jinx is free software distributed under the **GNU General Public License v3.0 or later**. See [`LICENSE`](LICENSE) for full terms.
