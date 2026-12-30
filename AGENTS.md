# AGENTS.md — Engineering Playbook & Invariants for Jinx

This document defines the architecture map, build/CI reality, measurement discipline, and hard invariants for human contributors and AI coding agents working on **Jinx** (`jinx.exe` runtime and `launcher/` Tauri desktop app).

---

## 1. Core Engineering Philosophy

1. **Measure first, verify on hardware, revert misses immediately.**
   - Never optimize on intuition alone. Back performance, VRAM, or stability changes with telemetry (`vram_census`, `tex_diag (30s)`, `driving telemetry`, `flight breakdown`, `submit stages per frame`, `times between presents`) or direct binary disassembly.
   - Keep only data-proven wins. Revert regressions cleanly instead of layering workarounds on top.
2. **Lossless visuals & zero frametime regression.**
   - Do not trade away texture fidelity, render resolution, or frame pacing to hit a memory target. Prefer lazy allocation, tighter heap granularity, pooling, aliasing, and dead-work elimination.
3. **Inspect game internals before touching title hooks or allocators.**
   - When modifying streaming, pager, script, or memory hooks (`crates/larp-gpu/src/pager.rs`, `apps/larp/src/remake.rs`, `apps/larp/src/subrender.rs`, `crates/larp-hle/src/crashguard.rs`), verify call chains, invariants, and struct layouts in IDA Pro against `game_scarlett_master.exe` first.
   - Always close IDA database sessions cleanly when finished so no stale leases remain locked.
4. **Professional subsystem naming only.**
   - Never use milestone jargon such as `Wave N` or `Round N` in commits, PR titles, docs, code comments, or binary names. Name work by subsystem, bug, or semantic version (e.g. `heaps: off-thread WDDM heap reaper`, `pager: GPU-only stream pool`, `launcher: Smart Save Finder`).

---

## 2. Repository Map

| Path | Role |
|---|---|
| `apps/larp/` | CLI front end (`[package] name = "larp"`, `[[bin]] name = "jinx"` -> `target\release\jinx.exe`). Keep internal `larp-*` crate names unchanged for upstream mergeability. |
| `crates/larp-gpu/` | D3D12.X command stream translation onto host D3D12 (`heaps`, `host`, `mips`, `texheap`, `pager`, `resource`, `poolheap`, `slfg`/`skodar`/`dlssfg`/`xefg`/`fsrfg`, `overlay`, `pipeline/blobs.rs`). |
| `crates/larp-shader/` | Xbox DXBC/DXIL + precompiled GFX10 -> host shader translator, disk cache digest (`build.rs`), and switch registry (`lib.rs::SWITCHES`). |
| `crates/larp-hle/` | Xbox system API emulation (`settings`, `crashguard`, `gameinput`, `audio`, `dstorage`). |
| `crates/larp-loader/` | Native x86-64 title loader, detours, thread/TLS glue, and crash bundler (`crash_bundle.rs`). |
| `crates/larp-recomp/` | Surgical Rust recompilation of hot Xbox title functions (descriptors, constant ring, memory, sync, render, culling, streaming). |
| `crates/larp-weather/` | Built-in varied weather engine (`LARP_WEATHER=varied`, `LARP_WEATHER_VARIANCE`), ported from Beer 0.13.0. |
| `crates/larp-game/`, `larp-pipeline/`, `larp-formats/`, `larp-deflate/`, `larp-pe/`, `larp-core/`, `larp-tracy/` | Title identities/patches, offline content-addressed data conversion, texture/audio codecs, vendored libdeflate, PE32+ reader, shared plumbing/logging, and optional Tracy client. |
| `launcher/` | Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 desktop app (`launcher/src/`, `launcher/src-tauri/src/`). |
| `native/` | Isolated Hustler / Darner (`87efae0`) Native PC Engine Cargo workspace (`jinx_native.dll`, `jinx-native.exe`, `jinx-pack.exe`, `jinx-native-*`, `jinx-archive`, `truekeys/`, `shaders/replace/`, `locales/`). Combined native binaries are `GPL-3.0-only` (TrueKeys); see `native/NOTICE.md`. |
| `scripts/` | `build-deploy.ps1` (Classic Thin LTO build/test/deploy), `build-deploy-native.ps1` (Native Thin LTO build/deploy/pack builder), and `package-release.ps1` (release zip bundler). |
| `tools/` | `frame-report/` (Python log window comparison; see `tools/frame-report/README.md`) and `audio-tests/` (standalone cross-platform audio + TSan crate). |
| `docs/` | Deep-dive references: `vram-and-streaming-findings.md` (IDA findings & telemetry), `ps5-pro-6gb-vram-optimization.md` (PS5 Pro 6 GB VRAM audit & deferred next steps), `frametime-and-cpu-optimization-findings.md` (CPU profiling, A/B matrix & reverted experiments), `environment-variables.md`, `troubleshooting-and-crashes.md`, `setup-and-quickstart.md`, `controls-and-input.md`, `CHANGELOG.md`. |

---

## 3. Reference Hardware & Performance Discipline

- **Primary 6 GB tier (`tiny_card`, `< 7 GiB`):** RTX 4050 Laptop 6 GB (`5,152 MB` DXGI local budget, `4,830 MB` target, ReBAR enabled), 4 P-core hybrid CPU (`i5-13420H` class, 16 GB RAM). Target `dxgi_local <= 4,700–4,850 MB` on Series X (DLSS, FG off) with minimal/zero `OVER_BUDGET` spills.
- **Tight 4 GB tier (`ultra_tight_card`, `< 5 GiB`):** RTX 3050 Laptop 4 GB (`3,367 MB` DXGI local budget, 16 GB RAM), validated in Series S mode. See `docs/vram-and-streaming-findings.md` for measured baselines and host pitfalls (NVIDIA shader heap `DRS 0x001ABC0F = 2048 MiB`, Windows pagefile/commit limit for `DRAWN_COMMIT_LOW`).
- **CPU core budget:** Never oversubscribe 4 P-core hybrid CPUs with unbounded worker pools or spinning threads.
- **Diagnostic overhead:** `LARP_VRAM_AUDIT=1` runs every 30 s (`pieces::audit_live()` uses `try_lock()` and logs `pieces=busy` when contended, while `AUDIT_COPIES` and related tables lock during the sweep). Always verify final frametime stability with `LARP_VRAM_AUDIT` **unset**.

---

## 4. Build, Toolchain, Profiles & CI

- **Toolchain & lints:** Pinned to Rust `1.98.1` (`rust-toolchain.toml`, `edition = "2024"`, `rust-version = "1.88"`, `rustfmt.toml`). Workspace lints enforce `unsafe_op_in_unsafe_fn = "deny"`, `unused_must_use = "deny"`, and `clippy::all = "warn"`.
- **Runtime build (always Thin LTO `--release`):**
  ```powershell
  .\scripts\build-deploy.ps1 -RunTests
  # Optional deploy: .\scripts\build-deploy.ps1 -RunTests -Deploy -DeployPath "<deploy-dir>\jinx.exe"
  # Or directly: cargo build --release -p larp
  ```
  `scripts/build-deploy.ps1` auto-discovers the newest Windows SDK `dxc.exe` (preferring `10.0.26100.0`) unless `$env:DXC` is already set.
- **Never use Fat LTO (`--profile dist` or `--profile release-znver5`) for standard builds:** Fat LTO regresses frametimes by `+3 ms` on this codebase due to code-layout / I-cache pressure on hot recording loops. Thin-LTO LLVM PGO was also A/B tested on Series X (`89.7B`-block profile) and scored neutral/mixed (`22.00` vs `22.88 fps`) ? stick to standard `--release` Thin LTO and use profiles strictly to guide source-level fixes.
- **Other Cargo profiles/features:** `diag` (`--profile diag -p larp --features diagnostics`), `tracy` (`--profile tracy -p larp --features tracy`; `.cargo/config.toml` sets `-DTRACY_NO_CALLSTACK`), and `--features aftermath`.
- **Native PC Engine (`native/`):** Isolated Cargo workspace (`native/Cargo.toml`, Thin LTO default `[profile.release]`, `online`/`trainer`/`achievements` stripped). Build and deploy side-by-side to `C:\Games\Jinx\runtime\native\` via `.\scripts\build-deploy-native.ps1 -Deploy -BuildPacks` (or build sequentially: `cargo build --release --manifest-path native/Cargo.toml -p jinx-native --lib`, then `--bin jinx-native`, then `-p jinx-pack` to avoid Thin LTO object collisions on `jinx_native`). Classic (`apps/larp`, `crates/larp-*`, `shaders/`, `bin\jinx.exe`) remains completely untouched and isolated (`Cache: NONE`).
- **Launcher (`launcher/`):** Run `npm run build` and `cargo check` (inside `launcher/src-tauri/`), or `npm run tauri build` for packaging. Keep launcher version synchronized across `launcher/package.json`, `launcher/src-tauri/Cargo.toml`, `launcher/src-tauri/Cargo.lock`, `launcher/src-tauri/tauri.conf.json`, and `scripts/package-release.ps1` (currently `0.8.1`; root workspace `Cargo.toml` is versioned independently).
- **CI reality:** `.github/workflows/hygiene.yml` **only** validates `locales/*.json` and checks for forbidden tracked binaries/secrets. It does **not** run `cargo test`, `cargo clippy`, `cargo check`, or launcher builds — run local checks before pushing.

---

## 5. Hard Invariants by Subsystem

| Area | Key Files | Hard Invariants & Proven Lessons |
|---|---|---|
| **Pipeline Blobs & Residency** | `crates/larp-gpu/src/pipeline/blobs.rs`, `make.rs` | Never weaken Windows per-adapter, per-driver, or per-PIX blob scoping. `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` **must always pass**. On `< 10 GiB` GPUs, skip hydrating undispatched cached compute PSOs (`LARP_KEEP_ALL_COMPUTE=1` overrides). |
| **Shader Translation** | `crates/larp-shader/build.rs`, `src/lib.rs`, `shaders/replace/` | Do not globally/unconditionally contract unfused RDNA2 `v_mac_f32` / `v_mad*_f32` into fused DXIL `FMad` (keep contraction gated behind proved/scoped switches such as `LARP_E3_FMAD_CONTRACT` / `LARP_FLM_FMAD`). Register new `crates/larp-shader/src/` files in `crates/larp-shader/build.rs` (`SOURCES`, `SCOPED_SOURCES`, `DATA_SOURCES`, or `AUX_SOURCES` — `larp_shader::sources()` only returns the generated list). Add any new translation-time `LARP_*` env var to `larp_shader::SWITCHES`. State `Cache: NONE`, `PARTIAL`, or `FULL` on any shader change. |
| **Draw & Descriptor Binding** | `crates/larp-gpu/src/draw.rs`, `descriptor/`, `port.rs`, `host.rs`, `apps/larp/src/remake.rs` | Preserve `memo.find(...) && shadow.fed()` in `table_constants`. Keep `port::VERSIONS = 5` and `INDIRECT_ARGS_SPARE` pooling so `Pool::Bind` stays flat (`~49 MB`). Keep `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, and `LARP_FED_PLACED_ONCE` default-ON with `LARP_TABLE_NATIVE` (disabling `LARP_FLAT_NATIVE` drops native stage adoption to `0%`). Keep `HostHeap::by_table_entry` 64-sharded with `Small(Vec) -> Large(FastSet)` `O(1)` promotion (excluding `REMADE_AWAY`) and keep `stage::fast_with_dynamic` TLS-free. Keep hot-path release QPC clocks (`LARP_SUBMIT_PHASE_CLOCKS`), remake stat counters (`LARP_REMAKE_COUNTS`), and dead 0-hit `LARP_FAST_BIND` default-OFF. **Do not** decouple `swap_chain.Present()` from `graphics_queue_lock` (`present_lock` regressed `+5.7 ms` on NVIDIA D3D12) or re-enable `RemakeBatch` SRV caching on unique-texture batches. See `docs/frametime-and-cpu-optimization-findings.md`. |
| **Heaps, Staging & ReBAR** | `crates/larp-gpu/src/heaps.rs`, `host.rs` | On `< 7 GiB` NVIDIA ReBAR GPUs, `D3D12_HEAP_TYPE_UPLOAD` backs in local VRAM. **Do not** move upload staging to `CUSTOM + WRITE_BACK + L0` (`+4.4 ms` med / `+11.5 ms` p95 PCIe snoop stalls). Keep native write-combined `D3D12_HEAP_TYPE_UPLOAD` with `16 MiB` `Kind::Upload` heaps and VRAM-tiered `UPLOAD_POOL` caps (`upload_pool_limits`: `24/12 MiB` `< 5 GiB`, `48/24 MiB` `5–7 GiB`, `96/48 MiB` `< 10 GiB`, `256/128 MiB` default). Drop retired card `ID3D12Heap`s asynchronously on `larp-heap-reaper`. On `< 7 GiB`, fine tile heaps (`CardTiles`, `CardRtTiles`, `CardRtStructTiles`) are **`512 KiB`** with **`4` transient spares** (`CARD_TILE_512K_TRANSIENT_SPARES`, drained over budget by `trim_idle`). |
| **Depth Twins, Aliasing & UI Half** | `crates/larp-gpu/src/resource.rs`, `barriers.rs`, `poolheap.rs`, `dlss.rs`, `ui_half.rs` | Keep lazy-on-UAV depth twin creation (`TwinHeap` disjoint aliasing; Run 4 proved `42/42` = `82 MB` twins are UAV-bound). Keep `dlss::rr_guide_exempt()` disabled when `cardmem::share_pool()` is true (`rrtitle.rs:103` disables `rrraw`), and keep `LARP_UI_HALF=1` halving committed 4K UI DSV + using `rescales_targets` so mixed plain-DSV UI draws never 2× zoom. Keep `LARP_DEFER_RO_BARRIER` opt-in/off by default until proven stall-free. |
| **Streamed Textures & Mips** | `crates/larp-gpu/src/mips.rs`, `texheap.rs`, `keptagain.rs` | Keep `texheap::TINY_CARD_BLOCK = 16 MiB` (`8 MiB` caused `879 MB` relocation churn). Preserve `TINY_CARD_KEPT_LIMIT = 192 MiB`, `TINY_CARD_KEPT_LIMIT_HEAVY = 96 MiB` (DLSS-RR/FG active on `< 7 GiB`), dynamic `effective_kept_limit_for`, `48 MiB` `LARP_KEPT_AGAIN` critical protection floor, urgent compaction gating (`over_budget && frag >= 96 MiB`, `80 MiB` on `< 5 GiB`, plus proactive `< 7 GiB` triggers at `over_target && frag >= 64 MiB` or `frag >= 160 MiB` with `COMPACT_HEAP_COOLDOWN = 30 s`), and target-gated sparse chunk idle unmap (`2.0 s → 0.5 s` once `used >= target()` on `< 7 GiB`). |
| **Streaming Pager** | `crates/larp-gpu/src/pager.rs` | Keep the 6 GB unified auto stream floor at `AUTO_FLOOR_TINY_6G = 2,720 MiB` for stock `<= 5,152 MiB` budgets (`2,624 MiB` tripped `1M/min` refusal storms), scaling smoothly (`+40%` of extra DXGI budget above `5,152 MiB`, capped at `AUTO_FLOOR = 2,880 MiB` via `tiny_6g_auto_floor`) when the host exposes more local budget, with proportional `cat[0]` scaling (boosting `cat[0]` prevents `sub_143E439F0` fit-loop thinning). Keep `LARP_PAGER_CPU_OFF_BUDGET` opt-in (`default: false`; default-on `1,932 MiB` GPU-only regressed 6 GB Series X by `+178 MB` VRAM / `3.19M/min` refusals / `+28 ms` frametime). Preserve console-invariant categories (`cat[3]=80`, `cat[4]=100`, `cat[6]=8`, `cat[8]=1 MiB`). **Never** put a per-refusal blocking sleep in `alloc_map()` (`sub_142590E60` runs `free_map` -> `alloc_map` on one thread). Keep `t.used()` strictly symmetric (`sub_14221C130` traps on underflow). Details & IDA VAs: `docs/vram-and-streaming-findings.md`. |
| **Frame Gen & Overlay** | `crates/larp-gpu/src/slfg.rs`, `skodar.rs`, `dlssfg.rs`, `hudless.rs`, `xefg.rs`, `fsrfg.rs`, `framewarp.rs`, `overlay/` | Keep `LARP_SL_TAG_DROP_GRACE` default at `0`: untagged cutscene/video frames must switch `DLSSG_OFF` immediately (`DLSSG_RETAIN_RESOURCES_WHEN_OFF`). Keep `xefg::on()` gated on an active multiplier (`>= 2x`) and retain `xefgAILSetAppXeFGVersion` (`1.3.0`) so XeSS SDK 3.0+ exposes 3x/4x. |
| **Crash Bundler** | `crates/larp-loader/src/crash_bundle.rs`, `launcher/src-tauri/src/crash_bundle.rs` | Keep `MINIDUMP_EXCEPTION_INFORMATION` `#[repr(C, packed(4))]` on x64 (matches Windows SDK `<pshpack4.h>`; natural 8-byte alignment causes `0xC0000005` inside `MiniDumpWriteDump`). Write text/JSON/manifest reports before calling `MiniDumpWriteDump`. |
| **Launcher Config Sync** | `launcher/src-tauri/src/{main.rs, presets_io.rs}` | Keep config writes non-destructive (preserve user `settings.ini` comments/keys), route both Apply and Play through `collect_f10_ini_updates()` for two-way `F10` sync, and never overwrite user saves without explicit action. |
| **Platform Isolation** | Workspace-wide | Never break Windows NVIDIA `main`. Gate AMD-only or Linux/Wine-only workarounds behind `is_amd()` / `on_wine()`. Never modify user `options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, or `launch.ps1` without explicit user permission. |

---

## 6. Repository Hygiene & Security

- **Zero binaries or copyrighted assets:** Never commit `.exe`, `.dll`, `.pdb`, `.zip`, `/builds`, game dumps, keys, or proprietary SDKs.
- **Valid `locales/*.json`:** All localization files must remain valid UTF-8 JSON.
- **Strict credential security:** Never store tokens, PATs, or secrets in `.git/config`, tracked files, commit messages, logs, or chat output. Always use ephemeral credentials for pushes.
- **Dual-remote commit emails:** Local `main` uses `GetJinxedSis <getjinxedsis@noreply.git.gtahub.st>` for `gtahub`, while GitHub (`origin`) uses `GetJinxedSis <369599958+GetJinxedSis@users.noreply.github.com>`. Always push with `.\scripts\push-both.ps1` (which pushes `main` to `gtahub` and deterministically maps commits to `refs/github/main` for fast-forward pushes to `origin`).

---

## 7. Pre-Commit Verification Checklist

1. Run targeted unit tests for every touched subsystem **plus** the mandatory blob-scoping invariant (also run by `.\scripts\build-deploy.ps1 -RunTests`):
   ```powershell
   cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory
   ```
2. For broader Rust changes, match `CONTRIBUTING.md`: `cargo test --workspace` and `cargo check --workspace --features diagnostics` (and verify clean `cargo build --release -p larp` with zero new warnings).
3. For launcher edits, run `npm run build` inside `launcher/` and `cargo check` inside `launcher/src-tauri/`.
4. State shader cache impact (`Cache: NONE` / `PARTIAL` / `FULL`) if touching `crates/larp-shader/`, `shaders/`, or `shader_cache.rs`.
5. Confirm `git status` contains zero binaries, build outputs, user config files, or secrets.
