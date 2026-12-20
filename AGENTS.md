# AGENTS.md — Engineering Playbook & Invariants for Jinx

This document defines the architecture rules, measurement discipline, build invariants, and hard-won lessons for all human contributors and AI coding agents working on **Jinx** (both the `jinx.exe` runtime and the `launcher/` Tauri desktop app).

---

## 1. Core Engineering Philosophy

1. **Measure first, verify on hardware, revert misses immediately.**
   - Never optimize on intuition alone. Every performance, VRAM, or stability change must be backed by telemetry (`vram_census`, `driving telemetry`, `flight breakdown`, `submit stages per frame`, `times between presents`) or direct binary disassembly.
   - Keep only data-proven wins. If an experiment regresses frametime, causes pop-in, or introduces instability, revert it cleanly instead of layering hacks on top.
2. **Lossless visuals & zero frametime regression.**
   - Do not trade away texture fidelity, render resolution, or frame pacing to hit a memory target. Prefer architectural savings (lazy allocation, tighter heap granularity, pooling, aliasing, dead-work elimination) over destructive cuts.
3. **Inspect game internals before touching title hooks or allocators.**
   - When modifying streaming, pager, script, or memory hooks (`pager.rs`, `remake.rs`, `subrender.rs`, `crashguard.rs`), verify call chains, invariants, and struct layouts in IDA Pro against the target binary (`game_scarlett_master.exe`) first.
   - Always close IDA database sessions cleanly when finished so no stale leases remain locked.
4. **Professional subsystem naming only.**
   - Never use milestone jargon such as `Wave N` or `Round N` in commits, PR titles, docs, code comments, or binary names. Name work clearly by subsystem, bug, or semantic version (e.g. `heaps: off-thread WDDM heap reaper`, `pager: non-blocking refusal breather`, `launcher: Smart Save Finder`).

---

## 2. Reference Hardware & Performance Budgets

Jinx supports high-VRAM desktops as well as constrained laptops, with primary validation anchored on a tight 6 GB discrete-GPU reference profile:

- **Reference GPU**: NVIDIA RTX 4050 Laptop 6 GB (`5,152 MB` DXGI local budget, `4,830 MB` target, Resizable BAR enabled).
- **Reference CPU**: 4 P-core hybrid CPU (`i5-13420H` class, 16 GB system RAM).
- **Steady-state VRAM target (`< 7 GiB` GPUs)**: Keep `dxgi_local <= 4,700–4,850 MB` on Series X (DLSS, FG off) with minimal or zero `OVER_BUDGET` WDDM spills.
- **CPU core budget**: Never oversubscribe 4 P-core hybrid CPUs with unbounded worker pools or spinning threads.
- **Diagnostic overhead awareness**: `LARP_VRAM_AUDIT=1` walks lock-protected resource/piece tables every 30 s (producing `~350–400 ms` audit blips). Always verify final frametime stability with `LARP_VRAM_AUDIT` **unset**.

---

## 3. Build, Test & Deploy Invariants

### Runtime (`jinx.exe`)
- **Always build with Thin LTO (`--release`) and Windows SDK `dxc.exe`:**
  ```powershell
  $env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
  .\scripts\build-deploy.ps1 -RunTests -Deploy -DeployPath "C:\Games\Jinx\runtime\bin\jinx.exe"
  ```
  (Or directly: `cargo build --release -p larp`.)
- **Never use `--profile dist` (Fat LTO):** Fat LTO regresses frametimes by `+3 ms` on this codebase due to code-layout / I-cache pressure on hot recording loops.
- **Binary identity:** `apps/larp/Cargo.toml` defines `[[bin]] name = "jinx"` under `[package] name = "larp"` (`target\release\jinx.exe`). Keep internal `larp-*` crate names unchanged for upstream mergeability.

### Jinx Launcher (`launcher/`)
- Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 desktop application (`launcher/package.json`, `launcher/src-tauri/`).
- Build frontend & backend:
  ```powershell
  cd launcher
  npm run build
  npm run tauri build
  ```
- Keep launcher config writes non-destructive: preserve user `settings.ini` comments/keys, support two-way `F10` sync, and never overwrite user saves without explicit action.

---

## 4. Architecture Map & Hard Runtime Invariants

| Area | Key Files | Hard Invariants & Proven Lessons |
|---|---|---|
| **Pipeline Blobs & Residency** | `crates/larp-gpu/src/pipeline/blobs.rs`, `make.rs` | Never weaken Windows per-adapter, per-driver, or per-PIX blob scoping. `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` **must always pass**. On `< 10 GiB` GPUs, skip hydrating undispatched cached compute PSOs (`LARP_KEEP_ALL_COMPUTE=1` overrides). |
| **Shader Translation** | `crates/larp-shader/`, `shaders/replace/` | Never contract unfused RDNA2 `v_mac_f32` / `v_mad*_f32` into fused DXIL `FMad`. State `Cache: NONE`, `Cache: PARTIAL`, or `Cache: FULL` on any shader-compiler change. Register new `crates/larp-shader/src/` modules in `larp_shader::sources()`. |
| **Draw & Descriptor Binding** | `crates/larp-gpu/src/draw.rs`, `descriptor/`, `port.rs`, `apps/larp/src/remake.rs` | Preserve `memo.find(...) && shadow.fed()` in `table_constants`. Keep `port::VERSIONS = 5` and `INDIRECT_ARGS_SPARE` pooling so `Pool::Bind` stays flat (`~49 MB`, zero creep). |
| **Heaps, Staging & ReBAR** | `crates/larp-gpu/src/heaps.rs`, `host.rs` | On `< 7 GiB` NVIDIA ReBAR GPUs, `D3D12_HEAP_TYPE_UPLOAD` backs in local VRAM. **Do not** move upload staging to `CUSTOM + WRITE_BACK + L0` (causes CPU L3 thrash / PCIe snoop stalls of `+4.4 ms` med / `+11.5 ms` p95). Instead keep native write-combined `D3D12_HEAP_TYPE_UPLOAD` with `16 MiB` `Kind::Upload` heaps and a `48 MiB` (`24 MiB` soft) `UPLOAD_POOL`. Drop retired card `ID3D12Heap`s asynchronously on `larp-heap-reaper` with 16 dwell spares for `256 KiB` tile heaps. |
| **Depth Twins & Aliasing** | `crates/larp-gpu/src/resource.rs`, `barriers.rs`, `poolheap.rs` | Keep lazy-on-UAV depth twin creation (`TwinHeap` disjoint aliasing). Keep read-only barrier deferral (`LARP_DEFER_RO_BARRIER`) opt-in/off by default until proven stall-free. |
| **Streamed Textures & Mips** | `crates/larp-gpu/src/mips.rs`, `texheap.rs`, `keptagain.rs` | Keep `TINY_CARD_BLOCK = 16 MiB` (8 MiB caused `879 MB` relocation churn) and `TINY_CARD_KEPT_LIMIT = 192 MiB` with dynamic `effective_kept_limit` (`192 / 128 / 48 MiB`) + fragmentation-aware critical trim + urgent compaction boost only when `over_budget && frag >= 160 MiB`. Preserve the `48 MiB` `LARP_KEPT_AGAIN` hot working-set floor to prevent drop-and-reload storms. |
| **Streaming Pager** | `crates/larp-gpu/src/pager.rs` | **Never** lower the 6 GB auto stream pool below `2,576 MB` (`50%`). Preserve console-invariant categories (`cat[3]=80`, `cat[4]=100`, `cat[6]=8`, `cat[8]=1 MiB`). **Never** put a per-refusal blocking sleep on `alloc_map()`: RAGE's streaming tick (`sub_142590E60`) runs `free_map` and `alloc_map` sequentially on the same thread, so sleeping on every refusal self-deadlocks streaming. Use non-blocking yield + `REFUSAL_BREATHER_STRIDE = 256` breather (`reset_refusal_spin()` on `free_map`). Keep `t.used() <= t.budget()` strictly balanced (`sub_14221C130` traps on underflow). |
| **Frame Generation (Streamline)** | `crates/larp-gpu/src/slfg.rs` | Keep `LARP_SL_TAG_DROP_GRACE` default at `0`: untagged cutscene/video frames must switch `DLSSG_OFF` immediately (`~0.1 ms` with `DLSSG_RETAIN_RESOURCES_WHEN_OFF`) rather than submitting nulled depth/mvec tags to `dlfgPresent`. |
| **Platform Isolation** | Workspace-wide | Never break Windows NVIDIA `main`. Gate AMD-only or Linux/Wine-only workarounds behind `is_amd()` / `on_wine()`. Never modify user `options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, or `launch.ps1` without explicit user permission. |

---

## 5. Repository Hygiene & Git Security

- **Zero binaries or copyrighted assets:** Never commit `.exe`, `.dll`, `.pdb`, `.zip`, `/builds`, game dumps, keys, or proprietary SDKs.
- **Valid `locales/*.json`:** All localization files must remain valid UTF-8 JSON.
- **Strict credential security:** Never store tokens, PATs, or secrets in `.git/config`, tracked files, commit messages, logs, or chat output. Always use ephemeral credentials for pushes.

---

## 6. Pre-Commit Verification Checklist

1. Run targeted unit tests for every touched subsystem **plus** the mandatory blob-scoping invariant:
   ```powershell
   $env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
   cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory
   ```
2. Verify a clean Thin LTO release build (`cargo build --release -p larp` or `.\scripts\build-deploy.ps1 -RunTests`) with zero new warnings.
3. For launcher edits, run `npm run build` and `cargo check` inside `launcher/src-tauri/`.
4. Confirm `git status` contains zero binaries, build outputs, user config files, or secrets.
