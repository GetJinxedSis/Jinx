# Spec: Upstream Port Batch 9 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port three zero-shader-rebuild (`Cache: NONE`) storage read-ahead, CPU submission pre-preparation, and Windows 11 Modern Standby power-request improvements from `recompdev/tequila` (v0.7.2) and `TrustNo1/Darner` (`base-next`) into Jinx (`HEAD` `8844cc5`):
1. **DirectStorage Sequential Read-Ahead Prefetch (`LARP_DSTORAGE_PREFETCH`, default ON; Tequila `dstorage/prefetch.rs` + `dstorage.rs`):** Lazily opens one read-only `CreateFileMappingW` / `MapViewOfFile` view per archive `File` (0 commit charge, 0 private RAM, unmapped on `File::drop`) and issues non-blocking `PrefetchVirtualMemory` hints for the next queued request on the same pinned file handle while the current request decompresses and writes out.
2. **Submit-Ahead Pre-Preparation Worker (`LARP_SUBMIT_AHEAD_PREWAIT`, default ON; Tequila `submitahead.rs` + `queue.rs` + `host.rs`):** Spawns `larp-submit-translate` via a lock-free `Prewait<Ahead, (Ahead, AheadPrep)>` handoff for submissions with `>= 8` detached lists, pre-computing `AskOnce` `Step::Refresh` spans and `CardBefore` `Step::GpuWrite` declared ranges purely over detached `HostList` steps while `larp-submit-ahead` finishes the prior submission.
3. **Process-Wide Power Request Keep-Awake (`LARP_KEEP_AWAKE`, default ON; Darner `awake.rs` + `apps/larp/src/run.rs`):** Replaces thread-local `SetThreadExecutionState` with Windows `PowerCreateRequest` / `PowerSetRequest` (`PowerRequestDisplayRequired | PowerRequestSystemRequired`), falling back to `SetThreadExecutionState` if refused and honoring `LARP_KEEP_AWAKE=0`.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- `larp-submit-translate` never reads title memory, never acquires `self.submitted`, `watch`, or `LINE` locks, and sets `WORKER = true` so it can never self-deadlock on `drain()`.
- `PrefetchVirtualMemory` strictly validates that `next.file_source() == self.file_source()` (pinned handle) and never dereferences any unpinned file pointer.

---

## 2. Slice Architecture & Ownership

### Slice 1 — DirectStorage Sequential Read-Ahead Prefetch
- **Owners:** `crates/larp-hle/src/modules/dstorage/prefetch.rs` *(new)*, `crates/larp-hle/src/modules/dstorage.rs`
- **Design:**
  - `Mapping` wraps a `OnceLock<Option<MappedView>>` (lazy one-time `CreateFileMappingW(PAGE_READONLY)` + `MapViewOfFile(FILE_MAP_READ)` for files `1 B ..= 16 GiB`, closed/unmapped on `Drop`).
  - `Mapping::hint(&file, file_len, offset, len)` clamps/validates bounds (`len > 0 && len <= 64 MiB && offset + len <= file_len`) and calls `PrefetchVirtualMemory(GetCurrentProcess(), 1, &entry, 0)`.
  - `dstorage::work()` peeks `lanes.lanes[&job.lane].reads.front()` under the existing scheduler lock and passes `Option<(&QueuedRequest, &Request)>` into `execute()`, calling `running.prefetch_next(next)` right after `unpacked_source()` (and after reading plain sources) while decompression/destination writes overlap with OS async NVMe read-ahead.

### Slice 2 — Submit-Ahead Pre-Preparation Worker
- **Owners:** `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/queue.rs`, `crates/larp-gpu/src/submitahead.rs`
- **Design:**
  - `host::AheadPrep` stores pre-merged `refresh_spans: Vec<(usize, (usize, usize))>` and `(gpu_writes: Vec<Declared>, gpu_writes_by_shadow: FastMap<usize, usize>)`, built by pure `host::prepare_ahead(lists, order)`.
  - `submitahead::Prewait<T, U>` implements Tequila's `Closed -> Ahead -> Made` vs `Closed -> Worker -> Gone` state machine with a `20 us` spin before condvar wait and immediate `slot.waited()` release when the worker arrives before the helper.
  - `LARP_SUBMIT_AHEAD_PREWAIT` (default ON; `0`/`off`/`false`/`no` disables) logs once on first use and reports `prewait` counts on the periodic `submit ahead:` line.

### Slice 3 — Process-Wide Power Request Keep-Awake
- **Owners:** `crates/larp-hle/src/awake.rs` *(new)*, `crates/larp-hle/src/lib.rs`, `apps/larp/src/run.rs`
- **Design:**
  - `awake::asked()` checks `LARP_KEEP_AWAKE` (default ON unless `0`/`off`/`false`/`no`).
  - `awake::hold()` acquires a Windows `PowerCreateRequest` + `PowerSetRequest` for display & system keep-awake (`"Jinx: the title is running"`) with RAII cleanup on `Drop`.

---

## 3. Verification Criteria
1. Unit tests pass for `submitahead::tests`, `modules::dstorage::prefetch::tests`, `modules::dstorage::tests`, `awake::tests`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
