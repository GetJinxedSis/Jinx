# Native Frame-Time Optimization — Pass 3 (Audio DSP Tier-2, Prefetched Guest Copy, Spinning-First Futex Wake)

**Baseline:** Commit `7ee1c7a` (Pass 2) + `rea-prof-pass2.txt` (41,610 ticks, 48,262 frames, 15.12 fps / 68.9 ms avg, `ntdll` 7.65%).
**Shader Cache Impact:** `NONE` (zero shader/PSO/blob changes).

## Evidence Driving Pass 3 (REA `idalib` + 41,610-Tick Profile)

1. **`AUDIO_VbapFindTriplet` (`+0x4da09d0`, `0.67%` self) + `AUDIO_VbapAccumulateGains` (`+0x4da0750`, `0.38%` self) = `1.05%` self CPU on `T19560` (`prio=24`):**
   - Retail `sub_144DA09D0` transposes each 3x3 speaker-triplet matrix on the fly and runs a 25-instruction `vhaddps` + `vrsqrtps` + NR + `vrcpps` + NR normalization on **every** triangle in Mode 1, even though ~95% of triangles have at least one raw gain `<= 0` and cannot pass `norm_g > 1e-6f`.
   - Retail `sub_144DA0750` calls `sub_144DA09D0` across a non-inlined boundary per direction vector, spills 7 callee-saved XMMs, and runs two `vhaddps` instructions per hit.
2. **`AUDIO_EnvelopeFollower256` (`+0x55d6820`, `0.39%` self CPU on `T19560`, `prio=24`):**
   - Retail implements a scalar 1-pole attack/release envelope follower using broadcast SSE `Vec4` operations (~32 SIMD instructions / 4 samples, ~12 cycles/sample serial chain + 8 XMM spills).
   - Speculative 8-wide AVX2+FMA parallel-prefix evaluation validates pure-release (`x <= e_prev` across all 8 lanes) and pure-attack (`x > e_prev` across all 8 lanes) blocks with exact mathematical equivalence, falling back per 8-sample chunk to a tight scalar FMA loop on mixed transitions.
3. **`larp_read_in_place_fast_at` (`2.03%` self CPU — #1 `LARP` self hotspot in Pass 2):**
   - Pass 2 disassembly at `LARP+0x753794` (`1.04%`) and `LARP+0x75379e` (`0.67%`) shows DDR4-3200 cache-line load stalls on `heapfeed::written` (ReBAR `GPU_UPLOAD` WC writes) and `pieces::go_up`, plus unaligned destination writes for `128..255` B copies.
   - Aligning destination for `len >= 128` and adding a 256-byte unrolled loop (`vmovdqa` aligned stores + non-faulting `prefetcht0 [rdx + 0x200..0x2c0]`, volatile `ymm0..ymm3` only) hides DDR4 latency while remaining 100% VEH/guard-page safe.
4. **`SysDependency` Futex Wake Ordering (`ntdll!RtlWaitOnAddress` `2.71%` + `ZwAlertThreadByThreadIdEx` `1.60%` = `4.31%`):**
   - `sysdep_wake_workers` previously scanned worker slots `0..n` in index order, waking parked workers (costing a kernel `WakeByAddressSingle` syscall + context switch) even when a higher-indexed worker was still spinning in user space (`awake == 0`, not in `SYSDEP_PARKED`).
   - Partitioning idle workers via `SYSDEP_PARKED[pool_idx]` to wake spinning workers **first** maximizes zero-syscall ~20 ns hot-cache wakeups under the exact `SeqCst` Dekker protocol.

## Slices

| Slice | Files | Toggle (Default) |
|---|---|---|
| **1 & 2** | `crates/larp-recomp/src/{audio_dsp.rs, lib.rs}` | `LARP_RECOMP_AUDIO=1` (`=0` disables; 5 of 5 audio DSP kernels) |
| **3** | `crates/larp-gpu/src/safecopy.rs` | `LARP_W4_GUEST_READ_FAST=1` (`=0` disables) |
| **4** | `apps/larp/src/hooks.rs` | `LARP_JOB_FUTEX_FAST=1` (`=0` disables) |
