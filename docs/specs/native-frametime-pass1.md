# Pass 1: Native PC-Port CPU Frame-Time Re-Implementation Spec

## 1. Goal & Non-Goals

**Goal:** Reduce CPU frame-time and free P-core headroom on 4P+4E hybrid CPUs (`i5-13420H` / RTX 4050 6 GB reference rig) by natively re-implementing four binary-verified, profile-proven hot subsystems from `game_scarlett_master.exe` (build `b99f876b74d4a77f`), moving Jinx closer to a native PC port without regressing texture clarity, loading stability, or the 6 GB WDDM VRAM ceiling (`<= 4,700–4,850 MB`).

**Non-Goals:**
- No shader changes (`Shader cache impact: NONE`).
- No VRAM pager, heap granularity, or compaction changes.
- No modifications to user `.ini` files or launcher configs.
- No speculative rewrites of cold guest paths (e.g., `sub_143261FD0` RT scene collector measured `0.01%` CPU in live open-world capture and is deferred).

---

## 2. Live Profile Evidence (`HEAD = ba6f05e`, `rea-prof-ba6f05e.txt`)

Captured with `LARP_REA_PROFILE`, `LARP_REMAKE_COUNTS=1`, and `LARP_CARD_TIMES=1` across `3,582` open-world frames (`avg_draws = 4,777`, `3,458` sampler ticks), symbolized against `target/release/jinx.pdb` (`SHA 0A3E8D140E04BB9A`) and `game_scarlett_master.exe.i64`:

1. **Audio DSP mixer (`T7988`, `prio=24`, `8.23%` of all CPU cycles, `76.6%` active):**
   - `#1` self in entire game binary: `sub_144DCD7D0` (`+0x4dcd7d0`, `1.22%` self). Calls out-of-line lane extractor `sub_144DCDFC0` 32 times per 256-sample block with 32 `vzeroupper`s and 32 stack round-trips just to transpose a 4×8 float matrix.
   - `#2` self in entire game binary: `sub_144DCCDD0` (`+0x4dccdd0`, `1.12%` self). Runs two identical cascaded TDF-II biquads strictly scalar across 256 samples.
2. **`SysDependency` job worker futex storm (`3.96%` of all CPU cycles):**
   - `sysdep_worker_wait` (`apps/larp/src/hooks.rs:1453`, `2.34%` incl → `ntdll!RtlWaitOnAddress` `2.05%` self) and `sysdep_wake_workers` (`hooks.rs:1407`, `1.62%` incl → `ntdll!ZwAlertThreadByThreadIdEx` `1.52%` self).
   - `sysdep_wake_workers` issued `WakeByAddressSingle` kernel syscalls even when workers were spinning in user space (`SYSDEP_SPIN_ITERS = 16`, ~1–2 µs).
3. **`remake::flush_state` (`+0x32520`) guest fallbacks:**
   - `1,122,304` of `11,792,384` (`9.5%`) state flushes bailed out to guest `sub_140032520` for `mask & 0x5850_0000` (viewports, scissors, depth bounds, RT/DSV).
4. **Core `larp-recomp` gaps:**
   - `sub_144EEA9A0` (`T_Update` bucket loop) claims 1 single 32-byte item per `LOCK XADD`.
   - `larp-recomp::ring` ran unconditional atomic counter bumps (`count_ring`) when opted in.
   - `D3D12_WaitGfxFlushSyncSignal` (`+0x37a50`) logged `WARN: prologue differs, skipped` every boot because `subrender.rs` owns `tag_index` at `+0x37a5d` and relocates `SEMAPHORE_TABLE` (`0x75DEFC0`); the stale target in `sync.rs` hardcoded the unmoved table and would have OOB-read on 8 recording threads.

---

## 3. Architecture & Slice Design

### Slice 1: `crates/larp-recomp/src/audio_dsp.rs` (`LARP_RECOMP_AUDIO`, default ON, `=0` disables)
- **`AUDIO_Biquad4WideAvx2` (`+0x4dcd7d0`):**
  - Win64 ABI: `extern "win64" fn(buf: *mut f32, b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, state: *mut f32)`.
  - Preserves the exact 4×8 block-biquad matrix build from `0x144dcd826..0x144dcd913`, replaces all 32 `sub_144DCDFC0` calls + 32 `vzeroupper`s with an 8-instruction in-register AVX2 4×8 transpose (`_mm256_unpacklo_ps` / `_mm256_unpackhi_ps` / `_mm256_shuffle_ps`), executes the identical 64-iteration FMA inner loop (`0x144dcdf00..0x144dcdf52`), and writes `[y[255], y[254], x[255], x[254]]` to `state`.
  - Invariant: **0 ULP bit-for-bit identical** to guest `sub_144DCD7D0`.
- **`AUDIO_BiquadCascade2Tdf2` (`+0x4dccdd0`):**
  - Win64 ABI: `extern "win64" fn(buf: *mut f32, b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, state: *mut f32) -> *mut f32`.
  - Converts the 2-stage identical-coefficient TDF-II recurrence (`s0, s1` and `s2, s3`) into a **pipelined 4-wide AVX2+FMA lookahead block-biquad** (stage 1 produces `y1[k..k+4]` while stage 2 consumes `y1[k-4..k]` in parallel across 64 vector iterations), computing the 4×8 transition matrix in `f64` and casting to `f32` for stability.
  - Fallback rule: If any coefficient or initial state is non-finite or `|a1| > 4.0 || |a2| > 2.0`, runs exact scalar TDF-II.
  - Returns `state` identically to `sub_144DCCDD0`.

### Slice 2: `apps/larp/src/hooks.rs` & `apps/larp/src/thread_policy.rs` (`LARP_JOB_FUTEX_FAST`, default ON; `LARP_SYSDEP_SPIN`, default `64`)
- Adds a 4-pool cache-line-aligned `PARKED_MASK: [ParkedMask; 4]` (`AtomicU64`) paired with `SeqCst` Dekker ordering against `[slot + 0x10]`:
  - `sysdep_worker_wait(slot)`: spins `sysdep_spin_iters()` (`64` default; `0` during render phases when `LARP_SYSDEP_RENDER_PARK=1`) checking `awake.load(Acquire) != 0`. Only when entering `WaitOnAddress`, sets `PARKED_MASK[pool_idx] |= (1 << worker_idx)` with `SeqCst`, re-checks `awake.load(SeqCst) != 0`, sleeps in `WaitOnAddress` (50 ms timeout), and clears its bit on return.
  - `sysdep_wake_workers(pool, count)`: after `CAS(0 -> 1, SeqCst)` on `awake`, checks `PARKED_MASK[pool_idx].load(SeqCst) & (1 << i) != 0` and only calls `WakeByAddressSingle` if that worker is actually parked (unconditional fallback if `pool_idx >= 4 || i >= 64`).
- Invariant: `[slot + 0x10]` remains strictly `0`/`1`, preserving 100% compatibility with `larp-hle::joinwake` and guest `sub_14221C1F0`.

### Slice 3: `apps/larp/src/remake.rs` (`LARP_REMAKE_FLUSH_EXT`, default ON, `=0` disables)
- Natively implements four `sub_140032520` state paths inside `remake::flush_state`:
  - **Shading rate (`ctx + 0x12380`):** updates `ctx + 0x12400` mirror directly (`list.rs` maps `0x3F0` to `ignored_state`).
  - **Depth bounds (`mask & 0x4000_0000`):** resolves `DS_TBL[ds_slot] + 0x44` (`base + 0x075A_58D0`, bounds-checked `< 270`), picks `ctx + 0x12370` `[f32; 2]` or `(0.0, 1.0)`, deduplicates against `ctx + 0x123F0` mirror, and invokes `list->vtable[0x230](list, min, max)`.
  - **Scissors (`mask & 0x1800_0000`):** computes exact viewport-clamped `[left, top, right, bottom]` matching `0x14003339e..0x1400333fb` (`if lo > r { lo } else { r.min(hi) }`), invokes `list->vtable[0xB0](list, 1, &clamped)`, and mirrors raw scissor to `ctx + 0x123D0`.
  - **Viewports (`mask & 0x0800_0000`):** invokes `list->vtable[0xA8](list, 1, ctx + 0x12338)` and mirrors 24 bytes to `ctx + 0x123B8`.
- Remaining guest fallback mask shrinks from `0x5850_0000` to `0x0050_0000` (RT/DSV tile-barrier tracking) plus `vertex_count > 32`.
- When `LARP_REMAKE_QUEUE=1` (`cap == true`), flushes held draws immediately before emitting depth bounds / scissors / viewports.

### Slice 4: `crates/larp-recomp/src/{tupdate.rs, ring.rs, sync.rs, lib.rs}`
- **`tupdate.rs` (`LARP_TUPDATE_CHUNK`, default `8`; `1` = legacy in-place prefetch; `0` = off):**
  - Verifies exact 205-byte `BODY_HASH` of `sub_144EEA9A0` (`+0x4eea9a0`) and installs a clean Rust detour (`recomp_tupdate_bucket`) claiming `chunk` indices per `fetch_add(chunk, Relaxed)` (clamped to `[start, count)`), issuing 2-record lookahead `prefetcht0`, exact unsigned `u64 >> 8` (`shr r9, 8`), and 3-target devirtualized dispatch (`+0x792D0`, `+0x8EEE0`, `+0x4EEAA70`).
- **`ring.rs`:** Gates `count_ring` behind `LARP_RECOMP_COUNTS=1` (relaxed `AtomicU8`, default OFF); `LARP_RECOMP_RING` remains opt-in (`=0` default) until solo-benchmarked.
- **`sync.rs`:** Removes stale `D3D12_WaitGfxFlushSyncSignal` (`+0x37a50`) detour target (owned by `subrender.rs`'s `tag_index` patch at `+0x37a5d` and relocated `SEMAPHORE_TABLE`) and updates reported target count (`15 of 15`).

---

## 4. Verification Criteria

1. `cargo test -p larp-recomp --lib` (all new DSP, tupdate, ring, sync, and config tests green).
2. `cargo test -p larp --lib` (new `sysdep_futex` Dekker/concurrency test, `thread_policy` tests, and `remake` scissor-clamping tests green).
3. Mandatory blob-scoping test:
   `cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
4. `cargo check --workspace --features diagnostics` (zero errors, zero new warnings).
5. `cargo build --release -p larp` (Thin LTO with Windows SDK `dxc.exe`, zero new warnings).
6. Live hardware verification: Series X benchmark run confirming zero audio artifacts, zero visual corruption, zero crashes, lower `T7988` / `sysdep` CPU cycles, and `remake` guest fallbacks reduced from `~1.12M` to RT/DSV-only.
