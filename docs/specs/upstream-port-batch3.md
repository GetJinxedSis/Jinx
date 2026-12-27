# Spec: Upstream Port Batch 3 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Attack the remaining CPU-bound frame time measured in Batch 2's 61-minute RTX 4050 + i5-13420H playtest (`GPU busy = 65%`, `idle_ms = 21.1 ms`, `behind_us = 4.50 ms` / p90 `8.00 ms`, `to_phases = 29.3 ms`, `submit_span = 38.7 ms`) with three zero-shader-rebuild (`Cache: NONE`) CPU-path improvements:
1. Phase-aware SysDependency spin & linked-pool recheck (`apps/larp/src/{thread_policy.rs, hooks.rs}`).
2. Async submission offload thread `LARP_SUBMIT_AHEAD` (`crates/larp-gpu/src/{submitahead.rs, queue.rs, fence.rs, host.rs, lib.rs}`).
3. Wait-free `WAITING_LEN` mirror & `VecDeque<Held>` in `crates/larp-gpu/src/queue.rs`.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Preserve Jinx's `SYSDEP_PARKED` spinning-first Dekker wake mask in `apps/larp/src/hooks.rs`.
- Preserve all 4–6 GB VRAM residency, pager, `texheap`, `heaps`, and `dstorage` 4-worker limits.

---

## 2. Slice Architecture & Ownership

### Slice 1 — Phase-Aware SysDependency Spin & Linked-Pool Recheck
- **Owners:** `apps/larp/src/thread_policy.rs`, `apps/larp/src/hooks.rs`
- **Design:**
  - `LARP_PHASE_AWARE_SPIN` (default ON): spins `128` iterations (or explicit `LARP_SYSDEP_SPIN`) in the update half (`!in_run_phases()`) for zero-syscall ~20 ns pickup via Jinx's `SYSDEP_PARKED` mask, and `0` iterations in the render half (`in_run_phases()`) so idle SysDependency workers park immediately and yield P-cores to recording threads. Enables `larp_core::phase::enable_run_phases_tracking()` at startup.
  - `LARP_SYSDEP_LINKED_RECHECK` (default ON): in `sysdep_worker_wait`, right before entering `WaitOnAddress` (after setting the `SYSDEP_PARKED` bit with `SeqCst`), inspects the linked pool (`pool + 0x30`) for any published job (`seq == dequeue + 1`) across `0..=top_priority`. If found, clears the parked bit and returns immediately instead of sleeping up to 50 ms.

### Slice 2 — Async Submission Offload Thread (`LARP_SUBMIT_AHEAD`)
- **Owners:** `crates/larp-gpu/src/submitahead.rs` *(new)*, `crates/larp-gpu/src/lib.rs`, `crates/larp-gpu/src/queue.rs`, `crates/larp-gpu/src/fence.rs`, `crates/larp-gpu/src/host.rs`
- **Design:**
  - Default ON when `crate::host::late()` is true (`LARP_SUBMIT_AHEAD=0|off|false|no` disables; automatically off under `LARP_GPU_TIMING`).
  - Spawns dedicated `larp-submit-ahead` worker calling `crate::host::frame_thread()` (inheriting EcoQoS opt-out + Tier A placement) and `THREAD_PRIORITY_HIGHEST`.
  - Strict FIFO `VecDeque<Work>` (`Work::Lists(queue::Ahead)` and `Work::Fence(queue::FenceCall)`), bounded at `MOST_QUEUED = 64`, with adaptive idle spin (`500 us`, backs off after 4 dry spins, rearms on rapid wake), `parked` wakeup elision, and spin-before-wait `drain()` (`50 us`).
  - Title thread at `queue::execute`: settles/detaches `heapahead`, `lists[..first]` (`list::detach`), `dlssfg::submitted(lists)`, and `lists[first..]` (`list::detach_parts`), then pushes `Ahead` and returns immediately so recording overlaps submission prep (`execute_late`).
  - Drain boundaries (`submitahead::drain`): `queue::present` (before `release_held_at_present`), `queue::release` (at final refcount drop, before `RELEASING` lock and box free), null-queue `queue::execute`, and blocking null-event `fence::set_event_on_completion` (before `host::settle_for_fence`).

### Slice 3 — Wait-Free `WAITING_LEN` Mirror & `VecDeque<Held>`
- **Owner:** `crates/larp-gpu/src/queue.rs`
- **Design:**
  - Replace `Queue::held: Mutex<Vec<Held>>` with `Mutex<VecDeque<Held>>` (`pop_front()` O(1) instead of `remove(0)` O(N)).
  - Add `WAITING_LEN: AtomicUsize` updated under `WAITING` lock so idle `release_held()` / `release_held_at_present()` skip locking `WAITING` via one `Acquire` load.

---

## 3. Verification Criteria
1. Unit tests pass for `submitahead::tests`, `thread_policy::tests`, `hooks::tests::sysdep_futex_fast_parked_mask_never_misses_wake`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
