# Spec: Upstream Port Batch 8 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port three high-value, zero-shader-rebuild (`Cache: NONE`) CPU-upload, submission-latency, and DirectStorage I/O improvements from `TrustNo1/Darner` (`base-next`) and `recompdev/tequila` (v0.7.2) into Jinx (`HEAD` `76115c5`):
1. **Direct Mapped Buffer-Object Writes (`LARP_OBJECT_DIRECT`, default ON; Darner `shadow/objdirect.rs`):** Writes buffer-object write-lock closes (`Shadow::object_written`) directly into persistently mapped `GPU_UPLOAD` VRAM (`directslab` `<= 48 KiB` slices and `card_mapped_buffer_as` `> 48 KiB` buffers) whenever no copy-queue upload is pending and no submission in flight can see the previous direct write, bypassing `OWNED_SENDS`, staging allocation, copy-queue DMA, and graphics-queue fence waits — plus extending `fillclose::readable` to reuse Batch 7's lock-free `safecopy::private_graphics_heap_readable` cache for batched constant fills.
2. **Submit-Ahead Early-Drain Wake & Burst Queue (`crates/larp-gpu/src/submitahead.rs`, Tequila `submitahead.rs`):** Raises queue/group burst bounds (`MOST_QUEUED` and `CALL_GROUP_MOST` from `64`/`16` to `128`/`128`), tracks registered drain targets in a sorted `drains` list with a lock-free `DRAIN_AT` watermark, and wakes satisfied drains mid-group (`finish_early`) instead of waiting for the entire queue to empty.
3. **DirectStorage Opt-In Background I/O Priority (`LARP_DSTORAGE_LOW_IO_PRIO=1` / `LARP_DSTORAGE_MIP_NORMAL_PRIO`, Tequila `dstorage.rs`):** Adds separate `IoPriorityHintLow` reopened handles (`low_readers`) for bulk background reads when opted in while keeping texture-mip (`Destination::Buffer(_)`) and High/Realtime (`class >= 2`) lanes on normal-priority handles.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Zero additional VRAM footprint on 6 GB GPUs (`directslab` already maps `4 MiB` `GPU_UPLOAD` slabs; `> 48 KiB` uploaded buffer objects replace identical-size `DEFAULT` buffers with `GPU_UPLOAD` buffers and fall back to `uav_buffer` if unavailable).
- Preserve all existing `dstorage` reopened-handle tests and default I/O priority behavior unless `LARP_DSTORAGE_LOW_IO_PRIO=1` is set.

---

## 2. Slice Architecture & Ownership

### Slice 1 — Direct Mapped Buffer-Object Writes + Private-Heap `fillclose` Fast Path
- **Owners:** `crates/larp-gpu/src/shadow/objdirect.rs` *(new)*, `crates/larp-gpu/src/directslab.rs`, `crates/larp-gpu/src/shadow.rs`, `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/perf_flags.rs`, `crates/larp-gpu/src/safecopy.rs`, `crates/larp-gpu/src/fillclose.rs`
- **Design:**
  - `directslab::DirectAlloc` exposes `pub(crate) mapped: *mut u8` pointing at `slab_data.add(offset)`.
  - `shadow::objdirect::Direct` tracks `(copy_sub, direct_sub)` marks against `host::finished()` and a global `CUT` updated by `host::execute_late` (`shadow::object_direct_note_cut(this_submission)`) right after `owned_sends` is drained.
  - Supports both full-buffer (`written`) and dirty-4 KiB-span (`written_spans`) direct BAR1 writes under per-object `d.lock` outside `OWNED_SENDS`, followed by a `SeqCst` write-combining flush fence.
  - `fillclose::readable` accepts `safecopy::private_graphics_heap_readable(start, len)` under `title_memory_reading_now`, allowing coalesced constant fills from private graphics-heap pages without falling back to scalar `copy_mapped`.

### Slice 2 — Submit-Ahead Early-Drain Wake & Burst Queue
- **Owners:** `crates/larp-gpu/src/submitahead.rs`
- **Design:**
  - `MOST_QUEUED = 128`, `CALL_GROUP_MOST = 128`.
  - `Line::drains: Vec<u64>` (sorted ascending) + `static DRAIN_AT: AtomicU64`.
  - `worker()` checks `finish_early(DRAIN_AT.load(Acquire), base, ran, left)` after each item in a group and advances `line.done` + `DONE` + `RAN.notify_all()` as soon as any drain target is met; guards `drain()` against self-deadlock if called on `WORKER`.

### Slice 3 — DirectStorage Opt-In Background I/O Priority
- **Owners:** `crates/larp-hle/src/modules/dstorage.rs`
- **Design:**
  - `File::low_readers: Mutex<Vec<std::fs::File>>` holds `ReOpenFile` handles tagged once with `SetFileInformationByHandle(..., FileIoPriorityHintInfo, IoPriorityHintLow)`.
  - `read_is_foreground(mip_normal, class, into)` keeps texture mips (`Destination::Buffer(_)`) and High/Realtime lanes (`class >= 2`) on normal-priority `readers`.

---

## 3. Verification Criteria
1. Unit tests pass for `shadow::objdirect::tests`, `submitahead::tests`, `fillclose::tests`, `safecopy::tests`, `modules::dstorage::tests`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
