# Milestone 1B: Eliminating `ZwReadFile` Overhead, `SysDependency` Lock Contention & Submit-Ahead Fence Fragmentation

**Project:** Jinx (`C:\Games\GTA6-Workspace\Jinx`)
**Target Title Build:** `game_scarlett_master.exe` (`b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`, preferred base `0x140000000`)
**Baseline Commit:** `fa5f926` (Milestone 1 verified: `-90%` pager refusals, `+30%` prewait hits, `-12.5 ms/f` in `8.5k–15k` draw scenes, `0` `OVER_BUDGET`)
**Shader Cache Impact:** `NONE` (zero shader/PSO/blob translation changes)

---

## 1. Goal & Non-Goals

### Goal
Clear the four remaining CPU starvation walls revealed by `rea-prof-mile1-after.txt` (`fa5f926`) where the 12-LP i5-13420H still burns **`9.90 / 12.00` logical cores** and leaves **`27–39 ms/frame`** of `submission not yet sent` GPU idle time (`58–76%` GPU busy):
1. **`dstorage` `ntdll!ZwReadFile` (`7.26%` of total process CPU)** — eliminate kernel read syscalls and `Scratch` copies by reading directly from the read-only `MapViewOfFile(FILE_MAP_READ)` views already maintained in `dstorage/prefetch.rs`.
2. **Audio mixer `T21688` (`7.12%` CPU, `86.6%` active) competing on P-cores at `prio=11`** — demote default mixer priority to `THREAD_PRIORITY_NORMAL` (`0` → `prio=10`, strictly below `SysDependency` `prio=11`) and soft-pin it to Ring-E cores (`LARP_AUDIO_MIXER_RING_E=1`).
3. **`SysDependency` DAG lock contention + spin regression (`40.1%` CPU, `to_phases = 31–40 ms`)** —
   - Revert `update_spin=48` (which increased `ZwAlertThreadByThreadIdEx` `+57%` from `1.34% → 2.11%`) to `192` while keeping `render = 0`.
   - Recompile `SYSDEP_BitPlaneDispatch` (`+0x4e53ef0`, `0.27%` self across all 12 workers inside the global `v7+776` DAG spinlock!) with **AVX2 zero-skipping** over the 544-byte 7-plane ripple-carry adder (touching ~2 cache lines instead of 77 cache lines per task completion) + recompile `ENTITY_BucketPartition` (`+0x0d31110`, `0.21%` self) from 8 whole-array passes to a single-pass bucket scatter.
4. **Streaming `BTreeMap` linear scan + `submit-ahead` fence fragmentation (`coalesced = 0`)** —
   - Replace `pieces.rs::take_units`'s O(N) `BTreeMap` linear scan (`0.20%` self on `T14200`) with an O(log N) `(len, first)` `BTreeSet` index.
   - Speed up `descriptor/stage.rs::named` (`0.11%` self on `T14200`).
   - Extend `submitahead.rs` coalescing across pure same-queue `FenceCall::Signal` items (strictly never across `FenceCall::Wait` or cross-queue signals) and compact redundant whole-texture barriers in `HostList::entries` at list close time (removing `HostList::layouts_submitted` from `T6740`).

**Milestone 1B Exit Target (Frame Gen OFF, Series X, 1080p, DLSS-RR Quality):**
- Cut `ntdll!ZwReadFile` on `dstorage 0..3` from **`7.26%` → `< 1.0%`** CPU.
- Cut `ntdll!ZwAlertThreadByThreadIdEx` back down from **`2.11%` → `< 1.1%`** CPU.
- Move `T21688` to Ring-E at `prio=10`, freeing a full P-core for `SysDependency` + Render.
- Activate `submit-ahead` coalescing (`coalesced > 0`) and reduce `HostList::layouts_submitted` on `larp-submit-ahead`.
- Reduce `to_phases` from **`31–40 ms` → `< 18 ms`** and lift busy-scene GPU utilization from **`58–69%` → `82–92%+`**, raising `8.5k–10k`-draw base FPS cleanly before Milestone 2 tackles GPU pass time (`42.8–51.1 ms → <= 30 ms`).

### Non-Goals (Deferred to Milestone 2 & 3)
- No shader translation or `shaders/replace/` edits (`Cache: NONE`).
- No GPU-side draw/RT/shadow optimization (Milestone 2).
- No subrender `T22252` phase splitting yet (needs exact phase-ID timing first; kept clean to avoid destabilizing Milestone 1B A/B).
- No launcher UI or user `.ini` edits (`options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, `launch.ps1`).

---

## 2. Disjoint Architecture & File Ownership

| Slice | Owned Files | Opt-Out Env Switches (All Default ON) |
|---|---|---|
| **01 — `dstorage` Mmap Read & Audio Ring-E** | `crates/larp-hle/src/modules/dstorage/prefetch.rs`<br>`crates/larp-hle/src/modules/dstorage.rs`<br>`crates/larp-hle/src/modules/audio/scheduling.rs` | `LARP_DSTORAGE_MMAP_READ=1` (`0` = always `seek_read`)<br>`LARP_AUDIO_MIXER_RING_E=1` (`0` = keep mixer unpinned)<br>`LARP_AUDIO_MIXER_DEMOTE=1` (now `THREAD_PRIORITY_NORMAL = 0`, `0` = `TIME_CRITICAL`) |
| **02 — `SysDependency` Spin & `pieces` / `stage` O(log N)** | `apps/larp/src/thread_policy.rs`<br>`crates/larp-gpu/src/pieces.rs`<br>`crates/larp-gpu/src/descriptor/stage.rs` | `LARP_SYSDEP_SPIN` (default `192` in update, `0` in render)<br>O(log N) `FreeRuns` size index in `pieces.rs`<br>`FastMap` / compact `by_place` in `descriptor/stage.rs` |
| **03 — `submit-ahead` Signal Coalescing & Barrier Compaction** | `crates/larp-gpu/src/submitahead.rs`<br>`crates/larp-gpu/src/queue.rs`<br>`crates/larp-gpu/src/host.rs` | `LARP_SUBMIT_COALESCE=1` (now coalesces across same-queue `FenceCall::Signal`)<br>`LARP_BARRIER_COMPACT=1` (`0` = keep uncompacted `HostList::entries`) |
| **04 — Native `larp-recomp` `SysDependency` Bit-Planes & Entity Partition** | `crates/larp-recomp/src/jobs.rs`<br>`crates/larp-recomp/src/lib.rs` | `LARP_RECOMP_JOBS=1` (`0` = disable all 4 job kernels)<br>`LARP_RECOMP_SYSDEP_BITPLANES=1` (`0` = skip `+0x4e53ef0`)<br>`LARP_RECOMP_ENTITY_PARTITION=1` (`0` = skip `+0x0d31110`) |

---

## 3. Hard Invariants & Guardrails

1. **Zero Shader Cache Invalidation:** `Cache: NONE` — touch zero shader/PSO/blob files.
2. **Zero `Present` / Loading Freeze Risk:**
   - Never touch `graphics_queue_lock` around `swap_chain.Present()`.
   - In `submitahead.rs`, NEVER coalesce across `FenceCall::Wait`, across a `FenceCall::Signal` on a different queue, across `b.heapahead.is_some()`, or across non-empty `parts`.
   - Maintain exact `DONE == PUSHED` (`sum(merged_count) == original group.len()`), including every deferred trailing `FenceCall::Signal`!
3. **`dstorage` Lifetime & 64 KiB `.rpf` Retry Safety:**
   - `Source::Mapped` borrows directly from `File::mapping` only while `request` holds the live `File` ref inside `execute()`, and `retry_archive` continues using `state.file` (`seek_read`) for the 4-byte tail recovery path unchanged.
   - `LARP_DSTORAGE_MMAP_READ=0` cleanly reverts to `seek_read`.
4. **Prologue & Assembly Verification:**
   - Worker 04 MUST verify every global RVA, struct offset, and calling convention of `+0x4e53ef0` and `+0x0d31110` against `llvm-objdump` of `C:\Games\the_title\the_title\game_scarlett_master.exe` before coding, and add live-PE prologue tests in `larp-recomp/src/lib.rs`.
5. **No Protected Config Edits:** Never touch user `.ini` files, `launch.ps1`, or `C:\Games\Jinx\` during worker execution. Never use "Wave N" jargon.

---

## 4. Verification Criteria

```powershell
$env:DXC = "C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
$env:VICTORY_TEST_GAME_EXE = "C:\Games\the_title\the_title\game_scarlett_master.exe"
cargo test -p larp-hle --lib -- dstorage:: audio::scheduling::
cargo test -p larp-gpu --lib -- --test-threads=1 pieces:: descriptor::stage:: submitahead:: legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory
cargo test -p larp-recomp --lib
cargo test -p larp --bin jinx -- thread_policy:: sysdep_futex
cargo check --workspace --features diagnostics
cargo build --release -p larp
```
