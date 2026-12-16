# AGENTS.md — Engineering Rules & Guardrails for Jinx

All human contributors and AI coding agents working in this repository must follow these rules strictly.

## 1. Measure-First Engineering Policy (Non-Negotiable)
- **Never optimize on guesses or assumptions.** Before changing hot-path code, add or inspect precise, broken-down counters and timings to verify the exact bottleneck.
- **Keep only data-proven wins.** Every performance change must be validated with before/after measurements on the same scenario/route. Revert speculative or neutral changes immediately.
- **No "Wave N" naming.** Do not use "Wave 1 / Wave 24 / Wave 31" or similar milestone jargon in commits, PR titles, docs, code comments, or binary names. Name changes clearly by subsystem, bug, or semantic version (e.g., `v0.5.1`, `heapfeed: lock-free ReBAR submit`, `descriptor: single-pass staging`).

## 2. Hard Build Invariants
- **Always build with Thin LTO (`--release`):**
  ```powershell
  $env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
  cargo build --release -p larp
  ```
  (Or run `.\scripts\build-deploy.ps1`.)
- **Never use `--profile dist`:** Fat LTO regresses frametimes by `+3 ms` on this codebase due to code-layout / I-cache pressure on hot recording loops.
- **Output binary:** `apps/larp/Cargo.toml` defines `[[bin]] name = "jinx"` under `[package] name = "larp"`, producing `target\release\jinx.exe`. Internal `larp-*` crate names remain unchanged.

## 3. Hard Runtime, Correctness & Streaming Guardrails
- **PSO blob scoping (`crates/larp-gpu/src/pipeline/blobs.rs`):** Never weaken native Windows per-adapter, per-driver, or per-PIX scoping. The unit test `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` must always pass.
- **Windows NVIDIA stability:** Never break Windows NVIDIA `main`. Gate AMD-only or Linux/Wine-only workarounds behind `is_amd()` / `on_wine()`.
- **Shader math correctness:** Never contract unfused RDNA2 `v_mac_f32` / `v_mad*_f32` instructions into fused DXIL `FMad`.
- **Descriptor table memoization (`crates/larp-gpu/src/draw.rs`):** Preserve the `memo.find(...) && shadow.fed()` guard in `table_constants`.
- **Streaming pool & compaction floor (Hard Rule):**
  - Do **not** cut the 6 GB auto stream pool (`pager.rs`) below `2,576 MB` (`50%`).
  - Do **not** tighten `texheap` / `mips` compaction below `SPARSE_MILLI = 500`, `COMPACT_EVERY = 24`, `20% / 12.5%`.
- **CPU core budget:** Do not oversubscribe 4 P-core hybrid CPUs (e.g., `i5-13420H` reference target).
- **User configuration files:** Never modify `options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, or `launch.ps1` without explicit user permission.

## 4. Shader Cache & Hygiene Rules
- **Shader cache impact:** Explicitly note `Cache: NONE`, `Cache: PARTIAL`, or `Cache: FULL` when touching `crates/larp-shader/`, `shaders/`, or `crates/larp-gpu/src/shader_cache.rs`. Any new `crates/larp-shader/src/` module outside `emit/by_hash/*.rs` and `emit/sites/table.rs` must be registered in `larp_shader::sources()` (`crates/larp-shader/src/lib.rs`).
- **Valid `locales/*.json`:** All locale files must remain valid UTF-8 JSON.
- **Zero binaries or copyrighted assets:** Never commit `.exe`, `.dll`, `.pdb`, `.zip`, `/builds`, game dumps, keys, or proprietary SDKs.

## 5. Git & Credential Security Policy (Strict)
- **Never store tokens or secrets** in `.git/config`, environment variables, tracked files, commit messages, logs, or chat output.
- Always authenticate Git pushes via short-lived or ephemeral credentials (never embed PATs in remote URLs).

## 6. Verification Checklist Before Committing
- `cargo test --workspace` (or targeted crate tests + `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`)
- `cargo build --release -p larp` with `DXC` set
- Confirm `git status` contains zero binaries, build artifacts, or credential files
