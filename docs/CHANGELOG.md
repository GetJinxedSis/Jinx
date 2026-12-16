# Jinx Engineering Changelog & Findings

This document is the canonical technical changelog for the **Jinx (`v0.5.1`-based)** runtime line.

## Reference Environment & Guardrails

- **Baseline**: Fork of [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) v0.5.1 (upstream engine commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`).
- **Build Profile**: Always `--release` (Thin LTO) with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`. Fat LTO (`--profile dist`) regressed frametime by `+3 ms` and is prohibited.
- **Key Invariants**:
  - Preserve `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` (`crates/larp-gpu/src/pipeline/blobs.rs`).
  - Preserve unfused RDNA2 `v_mac_f32` / `v_mad*_f32` semantics and `memo.find(...) && shadow.fed()` in `table_constants` (`draw.rs`).
  - Preserve the 6 GB auto stream pool (`>= 2,576 MB` / `50%`) and `texheap`/`mips` compaction floors (`SPARSE_MILLI = 500`, `COMPACT_EVERY = 24`, `20% / 12.5%`).

---

## Release & Optimization History

### Standalone Jinx Repository & `jinx.exe` Branding (`v0.5.1`)
- Established the standalone Jinx repository from the verified `v0.5.1` CPU/submit-optimized baseline (`aa21c90`, built cleanly on top of the `b159343` foundation with zero streaming-pool or compaction cuts).
- Renamed the output executable and CLI identity to **`jinx`** (`jinx.exe`) via `[[bin]] name = "jinx"` in `apps/larp/Cargo.toml`, keeping internal `larp-*` workspace crates unchanged.
- Added `scripts/build-deploy.ps1`, consolidated documentation, and codified engineering guardrails in `AGENTS.md` and `CONTRIBUTING.md`.

### Clean CPU & Submit-Thread Speedup Pass (Zero Streaming/Compaction Cuts)
- Kept all data-proven CPU recording and submit-thread optimizations on top of the clean `b159343` baseline while excluding any 6 GB stream-pool or sparse-heap compaction cuts.
- Touched strictly 8 GPU runtime files: `descriptor.rs`, `descriptor/host.rs`, `draw.rs`, `host.rs`, `keptagain.rs`, `mips.rs`, `queues.rs`, and `texevents.rs`.
- **Key wins retained**:
  - Batched `mips::sent` / `mirror_now` / `tried`, zero-clone `mips_send`, `card_before` fast-path, and $O(\log N)$ `keptagain` lookups.
  - Async-compute prelude fence split, zero-duplicate `heap_pass`, and zero-clone event views.
  - Eliminated false-positive streaming `g:un` stalls and release-mode `meet()` dead scans.

### Zero-Allocation Range Promotion & Release Telemetry Baseline (`b159343`)
- Converted `PromoReaches` to zero-allocation storage and bounded the `input_buffers` vertex loop in `draw.rs`.
- Added low-overhead release-mode cross-queue wait (`qwait`) telemetry to isolate GPU queue serialization vs. CPU recording overhead.

### Submit-Thread Coalescing, Lock-Shrunk `card_before` & Spike Profiler
- Reclaimed `execute` batch coalescing, shrank critical sections in `card_before`, and added a `>15 ms` spike profiler to capture worst-case stalls in live gameplay.

### Async-Compute Overlap Unlock & Non-Blocking Mip Trim
- **Root cause**: When `gfx_batch_sends` inlined tiny buffer copies into the heavy graphics pass, `sends_at` tracked the end of the entire graphics pass, forcing independent async-compute passes to stall for up to `25.7 ms/frame`.
- **Fix**: Submitted and signaled `gfx_batch` immediately before graphics lists so async compute overlaps right after the `~0.05 ms` copy prelude while preserving `WHY_SHARED` ordering.
- **Non-blocking mip trim**: Eliminated the `21.88 ms` / `353.3 ms` single-frame hitch caused by `MIPS.lock()` contention during periodic VRAM trim checks (`sub_tex(sub)` dropped to a steady `0.09–0.15 ms`).

### Single-Pass Descriptor Staging & Per-List PSO Caching
- Replaced two-pass descriptor lookup with single-pass `stage::take_or_quick` and added per-list `kept_psos` caching.
- **Measured impact**:
  - `rec(bind)` dropped from `23–34 ms` to `17.5–21.9 ms`.
  - `rec2(stand)` dropped below `10 ms` (`9.6–11.9 ms`).
  - `rec2(pso)` dropped from `4.1–6.0 ms` to `3.25–4.26 ms`.
  - Submit-thread total dropped to `6.70–8.11 ms/frame` (`max_submit = 1.2–1.6 ms`).

### Lock-Free ReBAR Fed-Heap Submit Path (`heapfeed.rs`) & `pieces.rs` Lock Split
- **Root cause**: On ReBAR `GPU_UPLOAD` systems (`MAPPED_BASE != 0`), synchronous BAR1 writes were still acquiring `DRAIN_LOCK` and blocking in `wait_in_flight(slot)` on unrelated title writes, stalling the submit thread for `1.03–3.36 ms/frame`.
- **Fix**: Bypassed staging/drain waits on direct BAR1 writes with `_mm_sfence()`, and split `copies`/`bytes` out of `STATE` in `pieces.rs` with `try_lock()`.
- **Measured impact**:
  - `sub_small(heap)` dropped from `1.03–3.36 ms` to **`0.00 ms`** across every window.
  - `sub_small(pcs)` dropped by >95% (`0.35–1.84 ms` → `0.00–0.10 ms`, `heap_pieces_lost = 0`).
  - `max_submit` tail stalls cut by ~65% (`5.0–11.1 ms` → `1.7–3.7 ms`).
  - Steady city `submit_span` dropped by ~7–10 ms wall-clock; worst-case driving spikes dropped by ~20 ms; `1s+` gameplay streaming pauses reduced to `0`.

### Foundation, Descriptor Mirroring & Sub-Stage Telemetry
- Implemented `descriptor::remake_batch` with single `SHADER_HEAPS_READ` load and cached heap metadata.
- Added granular recording-thread (`rec`, `rec2`, `rec3`) and submit-thread (`sub_small`, `sub_tex`, `execute`, `preludes`) telemetry buckets to guide all subsequent optimizations strictly by measurement.
