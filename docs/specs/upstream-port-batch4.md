# Spec: Upstream Port Batch 4 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port three verified, zero-shader-rebuild (`Cache: NONE`) allocator and DirectStorage streaming improvements from `recompdev/tequila` (v0.7.2) and `larp-more-better` (v0.9.1) into Jinx (`HEAD` `6fe15ff`):
1. Unzeroed PC heaps + whole-heap cover mapping (`LARP_PC_HEAPS_QUICK`).
2. DirectStorage priority tie-break bug fix (`Reverse(l.class)`) + actively polled realtime barrier priority (`LARP_DSTORAGE_BARRIER_PRIO`).
3. Zero-copy direct file reads into transient mip buffers (`Destination::Buffer(_)`).

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Preserve all 4–6 GB VRAM residency limits, `heaps.rs` 16 MiB ReBAR upload heap sizing, and `dstorage.rs` 4-worker 16 GB RAM cap.

---

## 2. Slice Architecture & Ownership

### Slice 1 — Unzeroed PC Heaps & Whole-Heap Cover Map (`LARP_PC_HEAPS_QUICK`)
- **Owners:** `crates/larp-gpu/src/heaps.rs`, `crates/larp-gpu/src/host.rs`
- **Design:**
  - `heaps.rs`: Add `pub(crate) fn quick_pc_heaps() -> bool` (`LARP_PC_HEAPS_QUICK`, default ON).
  - Add `D3D12_HEAP_FLAG_CREATE_NOT_ZEROED` to non-card (`Upload`, `ReadBack`, `Shared`) heap creations with automatic `E_INVALIDARG` fallback to plain flags.
  - Map a whole-heap cover buffer (`map_whole`) once when creating a PC heap (`Upload` in `GENERIC_READ`, `ReadBack` in `COPY_DEST`, `Shared` in `COMMON`) and retain it in `Heap::whole`, releasing it ahead of `ID3D12Heap` on `larp-heap-reaper` (`SendHeap(Option<ID3D12Resource>, ID3D12Heap)`).
  - `host.rs`: Apply `D3D12_HEAP_FLAG_CREATE_NOT_ZEROED` (with `E_INVALIDARG` fallback) to committed fallback `read_back_buffer` and `committed_upload_buffer`.
- **Invariant:** Card-local heaps (`Kind::Card*`) keep `D3D12_HEAP_FLAG_NONE`; `whole` cover resource always drops before its backing `ID3D12Heap`.

### Slice 2 — DirectStorage Priority Tie-Break Fix & `LARP_DSTORAGE_BARRIER_PRIO`
- **Owner:** `crates/larp-hle/src/modules/dstorage.rs`
- **Design:**
  - Fix inverted tie-break in `Lanes::start()`: change `(clock[l.class], l.class, l.clock, seq)` to `(clock[l.class], std::cmp::Reverse(l.class), lane_order, seq)` so Realtime (`class=3`) beats Low (`class=0`) when virtual clocks tie.
  - Add `LARP_DSTORAGE_BARRIER_PRIO` (default ON): allocate lock-free `StatusArray::first_poll` generation tokens (odd = unpolled, even = first-poll tick), stamp on first `E_PENDING` poll in `status_result`/`is_complete`, and allow actively polled realtime lanes whose front read precedes their front status barrier to override an unpolled realtime winner up to `MAX_BARRIER_OVERRIDES = 3` times without bypassing staging or lower-clock fairness.

### Slice 3 — Zero-Copy Plain File Reads into Transient Mip Buffers
- **Owner:** `crates/larp-hle/src/modules/dstorage.rs`
- **Design:**
  - Extract `validate_file_range(request: &Request) -> Result<(), HRESULT>`.
  - In `execute()`, for uncompressed file reads targeting `Destination::Buffer(_)` (private, unguarded mip buffers pinned until `landed()`), validate the file range and read directly into the destination slice via `read_into(request, out)` instead of allocating a temporary `Scratch` buffer and copying.
- **Invariant:** Title-address reads (`Destination::Title`) continue using the scratch-then-copy path so GPU write-watch guards fault cleanly in user space.

---

## 3. Verification Criteria
1. Unit tests pass for `larp-gpu` (`heaps::`, `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`) and `larp-hle` (`dstorage::tests`).
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
