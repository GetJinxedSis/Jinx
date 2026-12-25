# Native Frame-Time Optimization — Pass 2 (`larp-gpu` Streaming & Guest-Read Fast Paths)

**Baseline:** Commit `69b42a8` (Pass 1) + `rea-prof-pass1.txt` (6,236 ticks, 5,118 frames, 926.6% aggregate logical-thread utilization on i5-13420H 4P+4E / RTX 4050 6 GB / 16 GB RAM).
**Shader Cache Impact:** `NONE` (zero shader/PSO/blob changes).

## Evidence Driving Pass 2

Symbolizing `rea-prof-pass1.txt` against `jinx.pdb` and `ntdll.dll` exports isolated the three largest pure-runtime CPU/kernel bottlenecks directly on critical-path threads (`T20548` streaming placement at 76.7% active / 9.36% incl CPU, `T22196` render master at 36.8% active):

1. **`larp_read_in_place_avx2_at` (`0.95%` self CPU, 616 samples — #1 `LARP` self hotspot):**
   - Existing `larp_read_in_place_fast` (`LARP_W4_GUEST_READ_FAST`) was gated OFF by default.
   - Real hardware microbenchmark (`safecopy::tests::guest_read_cost`) confirms `1112.52 ns` vs `1822.64 ns` (`-39%` overall, `2.0x–3.0x` faster on 8–512 B reads), with all 6 VEH/guard-page/fence tests green.
   - `LARP_W4_PLACED_SRV_CACHE` (`larp_gpu::descriptor::create_placed_srv`, `1.05%` incl CPU on `T20548`) also passes both D3D12 `kept_view_tests` on RTX 4050.
   - `LARP_W4_STAGE_ELIDE` and `LARP_W4_MEMO_V2` failed their D3D12 tests and remain **default OFF**.
2. **`ntdll!ZwReadVirtualMemory` (`0.86%` self CPU, 396 samples on `T20548`) + `BTreeMap<u64, Piece>::search_tree` (`0.24%`+):**
   - `pieces::go_up` reads `116–192` streamed buffer pieces/frame via `host::read_title`, falling back to `ReadProcessMemory` syscalls because the streaming arena is not in `in_committed_heap`/`titleviews`/`watch`.
   - `pieces::State::meeting` walks `BTreeMap<u64, Piece>::get()` for every piece in a 64 KiB bucket just to test `p.meets(a, b)`, and `go_up` acquires `STATE` twice after copying bytes.
3. **`ntdll!ZwFreeVirtualMemory` (`0.51%` self CPU, 244 samples on `T20548`) + 21.4M page faults:**
   - `pager::State` immediately calls `VirtualFree(..., MEM_DECOMMIT)` on every freed streaming block/small page while running at `3071 / 3072 MB`, causing 12-core TLB shootdowns and immediate `VirtualAlloc(MEM_COMMIT)` + demand-zero fault churn.

## Slices

| Slice | File | Env Toggle (Default) | Change |
|---|---|---|---|
| **1** | `crates/larp-gpu/src/pieces.rs` | `LARP_PIECES_FAST_READ=1` (`=0` disables) | VEH-guarded `safecopy::copy_known` read in `go_up` with `host::read_title` fallback; inline `(address, system, end)` in `by_system` buckets to eliminate `BTreeMap` lookups in `meeting()`; single post-copy `STATE` lock + atomic `p.uploaded = true` with `COPIES` push. |
| **2** | `crates/larp-gpu/src/pager.rs` | `LARP_PAGER_KEEP=64` (MiB; `=0` disables, max `512`) | Per-`State` 64 KiB page committed bitmap + bounded LRU `KeptPages` cache mirroring `wcdemand.rs::LARP_WC_KEEP`. Reuses already-committed arena pages with zero `VirtualAlloc`/`VirtualFree` syscalls while capping idle committed RAM at 64 MiB. |
| **3** | `crates/larp-gpu/src/w4.rs` | `LARP_W4_GUEST_READ_FAST=1`, `LARP_W4_PLACED_SRV_CACHE=1` (`=0` disables) | Flip only the two D3D12/VEH-verified Wave-4 levers to default ON; keep `LARP_W4_MEMO_V2` and `LARP_W4_STAGE_ELIDE` default OFF. |

## Verification Criteria

- Unit tests: `cargo test -p larp-gpu --lib -- --test-threads=1 pieces:: pager:: safecopy:: w4::`
- Mandatory blob-scoping test: `cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
- D3D12 hardware tests: `kept_view_tests` (solo runs)
- Workspace diagnostics check + Thin-LTO release build (`cargo build --release -p larp`)
