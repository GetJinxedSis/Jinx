# Spec: Upstream Port Batch 2 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port four high-impact, zero-shader-rebuild (`Cache: NONE`) CPU scheduling, GPU clock-stability, parallel mip burst creation, and DirectStorage lock-hygiene improvements from `recompdev/tequila` (v0.7.2) and `larp-more-better` (v0.9.1) into Jinx (`HEAD` `365617c`).

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- No changes to Jinx's 16 GB RAM-safe 4-worker DirectStorage cap (`dstorage_workers_for(...).min(4)`).
- No changes to Jinx's 4–6 GB VRAM residency, `pager.rs`, `texheap.rs`, or `heaps.rs` (already serialized via `CREATE` + 16 MiB ReBAR-safe upload heaps).
- No edits to `ramtrim.rs` (Jinx already has bounded `4 MiB`/`2 ms` `VirtualUnlock` gated on `pipeline::make::busy()`) or `audio/scheduling.rs` (already identical to LMB v0.9.1).

---

## 2. Slice Architecture & Ownership

### Slice 1 — Windows 11 EcoQoS Per-Thread Opt-Out (`LARP_DISABLE_ECOQOS`)
- **Owner:** `crates/larp-hle/src/modules/placement.rs`
- **Design:** Add `full_speed(thread)` setting `THREAD_POWER_THROTTLING_STATE { ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 }` via `SetThreadInformation(ThreadPowerThrottling)` when `LARP_DISABLE_ECOQOS` is not disabled (default ON; `0`/`off`/`false`/`no`/`allow` disables). Call on `title_thread()`, `frame_thread()`, and newly created title threads in `CreateThread()` (both `PlacementPlan::None` and planned paths).
- **Invariant:** Does not alter thread affinity masks, hybrid CPU sets, or priorities.

### Slice 2 — Adaptive GPU Keep-Awake Behind Menus & Dark Screens (`LARP_CARD_AWAKE`)
- **Owners:** `crates/larp-gpu/src/cardawake.rs` *(new)*, `crates/larp-gpu/src/lib.rs`, `crates/larp-gpu/src/reflex.rs`, `crates/larp-gpu/src/host.rs`
- **Design:**
  - `reflex.rs`: Add `pub(crate) fn lift(on: bool)` temporarily elevating NVIDIA Reflex boost during light/menu stretches without altering user `WANTED` mode or interfering with Intel XeFG/XeLL.
  - `cardawake.rs`: Port Tequila's `Watch` + adaptive `~1.3 ms` single-group timestamped compute counter (`COUNTS`, 768 B VRAM total on a dedicated `COMPUTE` queue, `larp-card-awake` thread) with `MOST = 180 s` menu cap and `MOST_DARK = 60 s` dark-screen cap (`LARP_CARD_AWAKE=1|0|boost|load`, default both ON).
  - `host.rs`: Call `crate::cardawake::frame(frame_draws)` once per present in `Meter::frame`.
- **Invariant:** Zero overhead during active gameplay (`draws >= 500`), zero title shader cache impact, automatic power release when idle in menus (`> 180 s`).

### Slice 3 — Parallel Mip Burst Texture Creation (`prepare_burst`)
- **Owners:** `crates/larp-gpu/src/mips.rs`, `crates/larp-gpu/src/host.rs`
- **Design:** Port LMB's `pub(crate) fn prepare_burst(ops: &[Op])` into `mips.rs` and call it in `Host::mips_send` right after `let ops = crate::mips::take();`. When `ops.len() >= 64` and at least `64` unique unmade `Hosted` textures exist, dispatch reverse-order chunks to bounded `larp-mips-burst` helper threads (`(cpus / 2).saturating_sub(1).min(3)` = up to 3 helpers, calling `crate::host::frame_thread()`) that resolve `Hosted::texture(Maker::Drain)` (`OnceLock`) from the back while the submit thread walks front-to-back.
- **Invariant:** Command ordering, `OnceLock` single-creation guarantee, and VRAM/pager limits remain completely unchanged.

### Slice 4 — Lock-Free DirectStorage Empty Probe & Submit Wake Hygiene
- **Owners:** `crates/larp-hle/src/modules/dstorage/destinations.rs`, `crates/larp-hle/src/modules/dstorage.rs`
- **Design:**
  - `destinations.rs`: Track exact active entry `total: usize` (`pub(super) fn count(&self) -> usize`).
  - `dstorage.rs`:
    - Add `active_addr_dests: AtomicUsize` to `Scheduler`, synced with `Ordering::Release` under `scheduler.lock()` on every `destinations.add` / `remove`.
    - Gate `destination_in_flight()` with `LARP_DSTORAGE_FAST_EMPTY_PROBE` (default ON): when `active_addr_dests.load(Acquire) == 0`, return `false` without locking `scheduler`.
    - Return pushed read count `usize` from `Lanes::submit()`, drop the scheduler lock before waking workers in `extern "system" fn submit`, and apply `LARP_DSTORAGE_SKIP_EMPTY_WAKE` (default ON: skip wake when `pushed == 0`, `notify_one` when `pushed == 1`, `notify_all` when `pushed > 1`).
- **Invariant:** Exact release/acquire ordering preserves memory visibility of completed writes; 4-worker cap and staging fairness are untouched.

---

## 3. Verification Criteria
1. Unit tests pass for `cardawake::tests`, `mips::burst_tests`, `placement::tests` (including `full_speed_opt_out_succeeds_on_this_thread`), `dstorage::tests`, plus mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds with zero errors and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
