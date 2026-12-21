# Contributing to Jinx

Thank you for contributing to **Jinx**! All contributions are licensed under **GPL-3.0-or-later**.

## Core Guidelines

1. **Keep changes focused and verifiable.** One PR = one bug fix, optimization, or documentation update. Avoid mixing unrelated refactors with performance changes.
2. **Measure before optimizing.** For any performance PR, include concrete before/after telemetry (frametime median/p95/p99, `submit_span`, submit-thread breakdown, or VRAM delta) collected on the same route/save. Do not submit speculative micro-optimizations.
3. **Use professional naming.** Describe commits and PRs by subsystem and behavior (e.g., `gpu/host: split async-compute prelude fence`). Avoid arbitrary milestone labels.
4. **Respect hard invariants** (see [`AGENTS.md`](AGENTS.md)):
   - Build with `--release` (Thin LTO), never `--profile dist`.
   - Preserve `pipeline/blobs.rs` scoping (`legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` must pass).
   - Never break Windows NVIDIA `main`; vendor-gate AMD/Linux workarounds (`is_amd()`, `on_wine()`).
   - Do not cut the 6 GB auto stream pool below `2,720 MiB` (`AUTO_FLOOR_TINY_6G`) or tighten `texheap`/`mips` compaction beyond documented floors.
5. **State shader cache impact honestly.** Mark PRs as `Cache: NONE`, `Cache: PARTIAL`, or `Cache: FULL`.
6. **Zero binaries, secrets, or copyrighted assets.** Never commit `.exe`, `.dll`, `.pdb`, `/builds`, game dumps, keys, tokens, or piracy links.

## Local Verification

Before opening a pull request, run:

```powershell
cargo test --workspace
cargo check --workspace --features diagnostics
.\scripts\build-deploy.ps1
```

State clearly in your PR description which checks were run and whether the change was tested in-game (including GPU, driver version, and OS).
