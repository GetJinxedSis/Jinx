# Milestone 1: CPU, Submit-Ahead & Streaming-Churn Starvation Elimination

**Project:** Jinx (`C:\Games\GTA6-Workspace\Jinx`)
**Target Title Build:** `game_scarlett_master.exe` (`b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`, preferred base `0x140000000`)
**Baseline Commit:** `a958e4b` (`fix(larp-gpu,docs): expand Streamline capture pools, restore Present queue lock & default SL buffers to 2`)
**Shader Cache Impact:** `NONE` (zero shader/PSO/blob translation changes)

---

## 1. Goal & Non-Goals

### Goal
Eliminate the CPU starvation, `to_phases` pre-render stalls (`17–41 ms`), streaming pager refusal storms (`1.125M/min`), `dstorage` P-core contention (`13.23%` CPU), realtime audio preemption (`T8240` at `prio=24`, `8.12%` CPU), and `larp-submit-ahead` serialization (`14–21 ms/frame`, `5–7.5 ms` GPU queue bubbles) measured in the two-run Series X busy-scene baseline.

**Milestone 1 Exit Target (Frame Gen OFF, Xbox Series X, 1080p, DLSS-RR Quality, no external `version.dll` or `vi-emotes-pose.asi`):**
- Raise busy-scene GPU utilization from **`51–64%` → `92–97%+`**.
- Cut worst-case `to_phases` from **`36–41 ms` → `< 10 ms`** (steady `< 6 ms`).
- Cut `pager.rs` budget refusals on `> 5,152 MB` DXGI budgets from **`1,125,121/min` → `< 25,000/min`** (zero `OVER_BUDGET` spills).
- Cut `larp-submit-ahead` worker time from **`14–21 ms` → `< 8 ms`** and lift `prewait` hit rate from **`50%` → `>= 85%`**.
- Lift busy-scene base FPS from **`10.2–16.4 fps` → `21–26+ fps`** (saturating the RTX 4050 GPU ceiling cleanly so Milestone 2 can cut GPU pass cost from `~37–51 ms` to `<= 30 ms`).

### Non-Goals (Deferred to Milestone 2 & 3)
- No shader translation or `shaders/replace/` changes (`Cache: NONE`).
- No GPU-side draw culling, RT BVH update-rate amortization, or DLSS scale changes (Milestone 2).
- No launcher UI or overlay toggle additions until Milestone 1 A/B sign-off.
- No modifications to user `.ini` files (`options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, `launch.ps1`).
- No changes to stock `<= 5,152 MiB` 6 GB VRAM ceiling (`<= 4,850 MB`) or 4 GB Series S behavior.

---

## 2. Locked Architectural Charter Decisions

All decisions from the project interview are locked for Milestones 1–3:

| Axis | Decision | Notes / Rejected Alternatives |
|---|---|---|
| **1. Target (`1A`)** | **30+ raw base FPS (`<= 33.3 ms` med, `p95 <= 38 ms`)** in busiest Series X scenes, **FG OFF** | Rejected Series S-only target (`1B`) and average-only dips (`1C`). |
| **2. Fidelity (`2A`)** | Native Series X texture sharpness preserved; perceptually lossless PC engine scaling allowed in M2 | Rejected strict zero-visual-delta ceiling (`2B`) and aggressive visual downgrade presets (`2C`). |
| **3. Shaders (`3A`)** | `Cache: PARTIAL` surgical hot-shader optimization in M2 (`Cache: NONE` in M1) | Rejected global `Cache: FULL` rebuild (`3C`) and zero-shader ban (`3B`). |
| **4. Recomp & Systems (`4C`)** | Full native Rust subsystem replacement + experimental architectures (command-list coalescing, persistent caches, pipelining), every feature gated behind an opt-out toggle | Rejected conservative leaf-only detours (`4B`). |
| **5. Measurement (`5A`)** | Sterile two-run baseline (`play-1.log`, `play.log`, `rea-prof-mile1.txt`) + IDA/REA static verification before every code change; re-test with `vi-emotes-pose.asi` and `version.dll` removed | Prevents optimizing blind or attributing external proxy overhead to Jinx. |
| **6. VRAM/RAM (`6A`)** | Stock 6 GB (`<= 4,850 MB`) & 16 GB RAM safe by default; auto-unlock expanded pool/caches only when DXGI budget `> 5,152 MiB` | Rejected hard-tuning exclusively for reclaimed `5,860 MiB` (`6B`). |
| **7. Cadence (`7A`)** | 3-Milestone closed loop (M1 CPU/Submit → M2 GPU/Shaders/RT → M3 Pacing/1% lows), each with standalone `SPEC.md` and hardware A/B validation | Rejected single big-bang unverified batch (`7B`). |

---

## 3. Baseline Evidence (`play-1.log`, `play.log`, `rea-prof-mile1.txt` @ `a958e4b`)

Hardware: Intel Core i5-13420H (`4P/8T + 4E = 12 LP`), RTX 4050 Laptop 6 GB (`5,920 MiB` VRAM, `5,860 MiB` reclaimed DXGI budget, ReBAR ON), 16 GB DDR4-3200, Windows 11 Pro. Settings: Series X, `1920x1080`, `dlss-rr` Quality (`1280x720`), RR preset `f`, CAS, FG OFF.

1. **Two-Run Steady Gameplay Summary:**
   - **Run 1 (`play-1.log`, 29 gameplay windows):** Worst steady window `10.2 fps` (`97.9 ms`, `p50 94.1`, `p95 110.8`, `8,892 draws`, **`51%` GPU busy**, `to_phases=40.4 ms`, `submit_span=51.8 ms`, `submit-ahead worker=14.52–19.44 ms`, `dxgi_local=4,950/5,860 MB`).
   - **Run 2 (`play.log`, 23 gameplay windows):** Worst steady window `10.8 fps` (`92.5 ms`, `p50 93.9`, `p95 110.0`, `7,942 draws`, **`54%` GPU busy**, `to_phases=37.5 ms`, `submit_span=54.5 ms`, `submit-ahead worker=10.30–20.93 ms`, `dxgi_local=4,998/5,860 MB`).
   - **`by_ms` timeline:** Zero draws recorded in milliseconds `0..21` (`play-1.log`) and `0..20` (`play.log`); GPU sits idle `36–43 ms/frame` (`between lists: a submission not yet sent`).
2. **Symbolized `rea-prof-mile1.txt` (`1,976` ticks, `1,767` frames, `5,949` avg draws, symbolized via `llvm-symbolizer` against `target/release/jinx.pdb` SHA `93221c1ec0c7252d` + PE `ntdll.dll` exports) & IDA Pro (`game_scarlett_master.exe.i64`):**
   - **Pager Refusal Storm:** `1,125,121 refusals` (`177,484.2 MB`/60s) at `2,964 / 3,072 MB` while `862–910 MB` of DXGI local VRAM sits unused. Drives `T17280` (`sub_142592C50`, `67.9%` active, `6.35%` CPU), `ntdll!ZwFreeVirtualMemory` (`0.37%` self via `pager.rs:1406`), and cascading `dstorage` churn.
   - **`dstorage 0..3` P-Core Contention:** `13.23%` total CPU (`ntdll!ZwReadFile` `6.03%` via `vi-emotes-pose.asi+0x1aae5` + `libdeflate` `4.64%`), pinned to `THREAD_PRIORITY_NORMAL` (`prio=11..12`) because `LARP_SMT_POLICY=prio` skips `apply_ring_e_thread()`.
   - **Realtime Audio Preemption (`T8240`):** Runs at `prio=24` (`TIME_CRITICAL` + MMCSS `Pro Audio`), `77.4%` active, `8.12%` CPU (`21.06%` incl). Top functions: `biquad_4wide_avx2_inner` (`0.91%` self at `audio_dsp.rs:142`), `sub_14147E780` (`0.81%` self / `4.10%` incl), `sub_144DCC8F0` (`0.66%` self / `3.69%` incl), `sub_140040EC0` (`0.48%` self / `2.36%` incl), `sub_144E64B10` (`0.39%` self).
   - **`SysDependency` Futex/Spin Thrash:** `4.06%` total CPU (`RtlWaitOnAddress` `2.05%` + `ZwAlertThreadByThreadIdEx` `1.34%` + `sysdep_worker_wait` spin `0.67%`) while `title-main` (`T14612`) waits `97.5%` inside `sub_145098940` (`TaskGraph_WaitAndReset`).
   - **`larp-submit-ahead` (`T2876`) Bottleneck:** `14–21 ms/frame` worker CPU across `8.0` submits (`208–232` lists, `7.0` fences), `prewait` hits only `50%` (`253/504`), `larp-submit-translate` sits at `0.2%` active, `HostTexture::stated` (`resource.rs:3105`) is #1 Jinx self hotspot on `T2876`, causing `5.0–7.5 ms` `submission sent and not begun` GPU bubbles.
   - **Render Master (`T11432`) Barrier Loop:** `sub_144E3B090` (`0.29%` self) + `sub_144DBF3C0` (`0.29%` self) inside `run_phases` (`0x43c38a0`).

---

## 4. Architecture, File Ownership & Opt-Out Switches

Milestone 1 splits cleanly into **4 disjoint slices** with zero overlapping file ownership:

| Slice | Owned Files | Opt-Out Env Switches (All Default ON) |
|---|---|---|
| **01 — Pager & `dstorage`** | `crates/larp-gpu/src/pager.rs`<br>`crates/larp-hle/src/modules/dstorage.rs` | `LARP_PAGER_SURPLUS_SCALE=1` (`0` = legacy `surplus/2` @ 3072 cap)<br>`LARP_PAGER_KEEP` (auto `128` MiB on `>= 15 GiB` RAM, `64` MiB below)<br>`LARP_DSTORAGE_PRIO=below_normal` (`normal` / `lowest` override) |
| **02 — Hybrid Scheduling, Audio Priority & `SysDependency`** | `crates/larp-core/src/thread_policy.rs`<br>`crates/larp-hle/src/modules/audio/scheduling.rs`<br>`apps/larp/src/hooks.rs`<br>`apps/larp/src/thread_policy.rs` | `LARP_HYBRID_BG_RING_E=1` (`0` = keep `prio` CPU sets untouched)<br>`LARP_AUDIO_MIXER_DEMOTE=1` (`0` = keep `TIME_CRITICAL` + MMCSS)<br>`LARP_SYSDEP_SPIN` (default `48` on hybrid/<=12 LP, `128` on >12 LP) |
| **03 — Submit-Ahead, Prewait & `HostTexture::stated`** | `crates/larp-gpu/src/submitahead.rs`<br>`crates/larp-gpu/src/host.rs`<br>`crates/larp-gpu/src/resource.rs`<br>`crates/larp-gpu/src/queue.rs` | `LARP_SUBMIT_COALESCE=1` (`0` = disable adjacent same-queue merge)<br>`LARP_TEX_LAYOUT_FAST=1` (`0` = always lock `HostTexture::layouts`)<br>`LARP_SUBMIT_AHEAD_PREWAIT=1` (upgraded `AheadPrep` + worker prio) |
| **04 — Native `larp-recomp` Audio & Render Barriers** | `crates/larp-recomp/src/audio_dsp.rs`<br>`crates/larp-recomp/src/render_barriers.rs` (new)<br>`crates/larp-recomp/src/lib.rs` | `LARP_RECOMP_AUDIO=1` (`0` = disable; now 7 audio kernels + 128-bit FMA biquad)<br>`LARP_RECOMP_RENDER_BARRIERS=1` (`0` = disable `sub_144E3B090`) |

### Detailed Subsystem Designs & Invariants

#### Slice 1: Pager Surplus Scaling & `dstorage` Priority
1. **`pager.rs::tiny_6g_auto_floor`:**
   - At `process_budget <= 5,152 MiB`, return `AUTO_FLOOR_TINY_6G` (`2,720 MiB`) **unmodified** (hard invariant).
   - Above `5,152 MiB` with `LARP_PAGER_SURPLUS_SCALE=1` (default): `AUTO_FLOOR_TINY_6G.saturating_add(surplus).min(AUTO_FLOOR_TINY_6G_MAX_EXPANDED)` where `AUTO_FLOOR_TINY_6G_MAX_EXPANDED = 3,584 MiB`. Existing `floor = cap_floor.min(process_budget * 3 / 5)` remains enforced (`5,860 MiB → 3,428 MiB`, leaving `~900+ MB` headroom without `version.dll` and `~550+ MB` even with `version.dll`).
   - Preserve console-invariant categories (`cat[3]=80`, `cat[4]=100`, `cat[6]=8`, `cat[8]=1 MiB`) and symmetric `t.used()`. Never lower 6 GB stream pool below `2,576 MiB`.
2. **`pager.rs::keep_budget_pages`:**
   - Keep `LARP_PAGER_KEEP=<N>` explicit override (`0` disables, capped at `512 MiB`).
   - When unset, default to `128 MiB` on `>= 15 GiB` system RAM (`GlobalMemoryStatusEx` total phys `>= 15 * 1024 MiB`), else `64 MiB`.
3. **`dstorage.rs::work`:**
   - Parse `LARP_DSTORAGE_PRIO` (`below_normal` / `-1` default; `normal` / `0`; `lowest` / `-2`). Set calling worker thread priority via `SetThreadPriority`. Retain `apply_ring_e_thread("DirectStorage decompression")` so Slice 2 soft-pins `dstorage 0..3` onto Ring-E cores automatically.

#### Slice 2: Hybrid Background Ring-E Placement, Audio Demotion & `SysDependency`
1. **`larp-core/src/thread_policy.rs::apply_hybrid_tier_thread`:**
   - Add `hybrid_bg_ring_e_enabled()` (`LARP_HYBRID_BG_RING_E`, default ON, `0`/`off`/`false`/`no` disables).
   - Allow `apply_hybrid_tier_thread(name, HybridTier::TierC)` (and thus `apply_ring_e_thread`) to apply on `SmtPolicyMode::Prio` **only when** `hybrid_bg_ring_e_enabled()` is true, `LARP_CORES != "free"`, and `hybrid_topology()` confirms `is_hybrid && ring_e_lps.len() >= 4`.
   - **Hard Invariant:** Never restrict `PHASES`, `RENDER`, `title-main`, or `SysDependency` CPU sets in `Prio` mode (avoids the `-1 fps` 4P-only regression of `LARP_CORES=tiers`). Only `TierC` background threads (`dstorage`, `drivercache`, etc.) are soft-pinned to `ring_e_lps` via `SetThreadSelectedCpuSets` (LP-E cores strictly excluded).
2. **`larp-hle/src/modules/audio/scheduling.rs::mixer_policy`:**
   - Change unset `LARP_AUDIO_MIXER_DEMOTE` default from `false` → `true` (opt-out via `LARP_AUDIO_MIXER_DEMOTE=0`/`off`/`false`/`no`), setting `T8240` (`TITLE_MIX_WORKER = 0x221_c1f0`) to `THREAD_PRIORITY_ABOVE_NORMAL` (`1`) with `mmcss: false`.
   - Explicit `LARP_AUDIO_PRIO=<i32>` still takes precedence. Keep `telemetry::MIXER_GAP` active so any audio underrun is visible in logs.
3. **`apps/larp/src/hooks.rs` & `apps/larp/src/thread_policy.rs`:**
   - In `sysdep_wake_workers`: break out of the active-worker counting loop immediately once `count <= 0` to eliminate unnecessary cross-core cache-line reads across all 13 worker slots.
   - In `sysdep_worker_wait`: check `linked_job_waiting(slot)` **before** executing `SYSDEP_PARKED[pool_idx].fetch_or(bit, SeqCst)` so linked-pool wakeups skip two `SeqCst` RMWs on the shared `SYSDEP_PARKED` cache line; re-check after `fetch_or` only if needed under Dekker ordering (preserving exact zero-lost-wakeup safety!).
   - In `apps/larp/src/thread_policy.rs`: default `UPDATE_SPIN_ITERS_DEFAULT` to `48` when `available_parallelism <= 12` (4P+4E hybrid), `128` otherwise, while honoring explicit `LARP_SYSDEP_SPIN`.

#### Slice 3: Submit-Ahead Coalescing, Expanded Prewait & Lock-Free `HostTexture::stated`
1. **`crates/larp-gpu/src/resource.rs::HostTexture`:**
   - Add `uniform_layout: AtomicU32` (initialized to initial `layouts.all`; `u32::MAX` sentinel when `layouts.each` is non-empty).
   - Gate fast path behind `LARP_TEX_LAYOUT_FAST` (default ON, `=0` disables).
   - In `stated(&self, sub, layout)`:
     - Compute `is_whole = (sub[1] == 0 && sub[0] == u32::MAX) || (mips * slices * planes <= 1)`.
     - If fast path ON and `is_whole` and `self.uniform_layout.load(Ordering::Acquire) == layout`, return immediately (zero mutex acquisition!).
     - Under lock: if `is_whole`, update `layouts.all = layout; layouts.each.clear(); self.uniform_layout.store(layout, Ordering::Release); return;`.
     - If partial subresource update: when expanding `layouts.each`, use `layouts.each.resize(total, layouts.all)` instead of fresh `vec![...]`, store `u32::MAX` to `uniform_layout`; if `.iter().all(|&l| l == layout)` collapses back to uniform, update `layouts.all`, `layouts.each.clear()`, and `self.uniform_layout.store(layout, Ordering::Release)`.
     - Also keep `uniform_layout` synced anywhere else `self.layouts` is mutated (check all `.layouts.lock()` call sites in `resource.rs`!).
2. **`crates/larp-gpu/src/submitahead.rs` & `crates/larp-gpu/src/queue.rs`:**
   - Raise `larp-submit-translate` thread priority to `THREAD_PRIORITY_ABOVE_NORMAL` so `larp-submit-ahead` (`HIGHEST`) does not starve pre-preparation on 4P+4E CPUs.
   - Add `LARP_SUBMIT_COALESCE` (default ON, `=0` disables): inside `submitahead::worker()`, when `group` has consecutive list submissions (`Work::Lists` or `Work::Prepare` whose `Ahead` has not been claimed yet) targeting the **same `queue`**, where the first has `parts.is_empty()` and the second has `heapahead.is_none() && parts.is_empty()`, merge `second.head` onto `first.head` (offsetting `order` indices by `first.head.0.len()`!) before executing a single `execute_late_with_prep` call!
   - **Hard Invariant:** Never coalesce across `Work::Fence`, across different queues, across `heapahead.is_some()`, or across `parts` (value-wait cuts). Track `COALESCED` counter and print `coalesced {coalesced}` in `submitahead::line`.
3. **`crates/larp-gpu/src/host.rs::AheadPrep` / `prepare_ahead` / `submit_held`:**
   - Expand `AheadPrep` to pre-gather:
     - `refresh_spans: Vec<(usize, (usize, usize))>` (existing)
     - `gpu_writes: Vec<Declared>` + `gpu_writes_by_shadow: FastMap<usize, usize>` (now including each list's `card_declared` entries so `declared_writes()` skips per-list `card_declared.lock()` on `T2876`!)
     - `has_setup_sync: bool`
     - `any_uber_evaluated: bool` (only when `uber_guard::enabled()`)
   - Lower `PREP_MIN_LISTS` from `8` to `4` so medium-sized submissions also pre-prepare on `larp-submit-translate`.
   - **Hard Invariant:** `prepare_ahead` MUST remain strictly read-only on `HostList` (never mutate `self.submitted`, `LINE`, `HostTexture::layouts`, or D3D12 queues) and must never drop or reorder any `card_declared` write.

#### Slice 4: Native `larp-recomp` AVX2 Audio DSP & Render Barrier Recompilation
1. **`crates/larp-recomp/src/audio_dsp.rs`:**
   - **Optimize `biquad_4wide_avx2_inner` (`+0x4dcd7d0`):** Replace the 256-bit `vpermq`/`vextractf128` cross-lane shuffle inner loop with a pure 128-bit AVX-128 FMA 8-column implementation (`col0..col7` in `xmm` registers, 1-cycle `_mm_shuffle_ps` broadcasts, zero lane crossings, zero `vzeroupper` transitions), unrolled 2× (8 samples/iter) while maintaining exact `<= 1e-6` / bit-identical FMA order (`0 ULP` vs reference where FMA grouping matches; verify against existing tests + add benchmark/equivalence test).
   - **Add `AUDIO_MixSubmixBusLoop` (`+0x4dcc8f0`):**
     - Prologue (24 B): `[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x81, 0xec, 0xc8, 0x00, 0x00, 0x00, 0x8b, 0x81, 0x34, 0x02, 0x00]`
     - Inlines `sub_144DCCB20` (`base + 0x9AC_81C0 + 32 * idx`, bounds `idx <= 0xFFF`) and `sub_144DCCAF0` (`*(usize*)(base + 0xA92_4088)` count at `+20`, array at `+24`, stride `2080`), performs sign-flip of the 128-byte gain block in 4 AVX2 `_mm256_xor_ps` register ops with `prefetcht0` on the next 144-byte entry, and calls exact guest `sub_144DCCB50` (`+0x4dccb50`) & `sub_144DCCC10` (`+0x4dccc10`) with `unk_149AEAD80` (`base + 0x9AE_AD80`).
   - **Add `AUDIO_FloatToPcm16Submit` (`+0x4e64b10`):**
     - Prologue (24 B): `[0x55, 0x56, 0x57, 0x48, 0x89, 0xe5, 0x48, 0x89, 0xce, 0x8b, 0x89, 0x58, 0x5b, 0x00, 0x00, 0x48, 0x8d, 0x15, 0x3a, 0x3e, 0xc8, 0x04, 0x48, 0x63]`
     - Verify exact operand encoding of `xmmword_149AE98A8` (`base + 0x9AE_98A8`) via disassembly/bytes before coding! Converts `v7 = v4 >> 2` floats using 16-wide AVX2 (`_mm256_mul_ps(32767.0)` → `_mm256_cvtps_epi32` → `_mm256_packs_epi32` → `_mm256_permute4x64_epi64(0xD8)`), matching retail's exact rounding/saturation and tail semantics, then invokes guest `sub_144E64F00` (`+0x4e64f00`), `sub_144EAA940` (`+0x4eaa940`), and `sub_144E64EB0` (`+0x4e64eb0`).
2. **`crates/larp-recomp/src/render_barriers.rs` (new) + `crates/larp-recomp/src/lib.rs`:**
   - **Add `RENDER_SubmitSubresourceBarriers` (`+0x4e3b090`, toggle `LARP_RECOMP_RENDER_BARRIERS`, default ON with `LARP_RECOMP`, `0` disables):**
     - Prologue (24 B): `[0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xec, 0x78, 0x48, 0x8b, 0x79, 0x08, 0x48, 0x89, 0xcb, 0x48]`
     - Exact IDA-verified semantics of `sub_144E3B090` + inlined `sub_144DBE210` + inlined `sub_144E3B3F0` + division-free inlined `sub_144DA9B70` (using exact `(v7, v9)` coordinates when `v7 < v3 && v9 < v6`, with exact modulo fallback otherwise). Calls guest `sub_144DBD6C0` (`+0x4dbd6c0`) and `sub_140036BC0` (`+0x0036bc0`).
     - Eliminates out-of-line calls, 4 integer `div/mod` instructions per subresource, and the duplicated dead loop in retail.

---

## 5. Edge Cases, Fallbacks & Hard Invariants

1. **Stock 6 GB & 4 GB Safety:** At `process_budget <= 5,152 MiB`, `pager.rs` produces the **exact** previous byte count (`2,720 MiB` on 6 GB, `60%` on 4 GB). Never drop 6 GB stream pool below `2,576 MiB`.
2. **Loading-Screen Safety:** Never touch `Present` queue locking (`graphics_queue_lock`), `LARP_SL_TAG_DROP_GRACE`, `frame_rate`, or Streamline buffer count (`2`). Never coalesce across `Work::Fence` or value-wait `parts`.
3. **No Audio Underruns:** If `LARP_AUDIO_MIXER_DEMOTE=1` causes audible crackles or elevated `MIXER_GAP` spikes on a user's system, setting `LARP_AUDIO_MIXER_DEMOTE=0` restores `TIME_CRITICAL` + MMCSS immediately.
4. **Prologue Verification:** Every `larp-recomp` detour verifies its exact 24-byte prologue before patching; mismatch cleanly logs `Differs` and leaves guest code untouched.
5. **No Protected Config Edits:** Never modify user `options.ini`, `settings.ini`, `bindings.ini`, `env.ini`, or `launch.ps1`. Never force-kill `jinx-launcher.exe`. Never delete `created-pipelines.bin`, `dstorage\`, `images\`, or NVIDIA caches.
6. **Build Profile:** Always build `--release` (Thin LTO) with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`. Never use `--profile dist`.

---

## 6. Verification Criteria

1. **Targeted unit tests (all slices):**
   - `cargo test -p larp-gpu --lib -- --test-threads=1 pager:: submitahead:: resource::`
   - `cargo test -p larp-gpu --lib -- --test-threads=1 legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory` (mandatory invariant)
   - `cargo test -p larp-core --lib thread_policy::`
   - `cargo test -p larp-hle --lib -- audio::scheduling:: dstorage::`
   - `cargo test -p larp-recomp --lib`
   - `cargo test -p larp --lib`
2. **Diagnostics & Release Build:**
   - `cargo check --workspace --features diagnostics` (zero errors, zero new warnings)
   - `cargo build --release -p larp` with `DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe` (zero new warnings)
3. **Hardware A/B Verification (after deleting `vi-emotes-pose.asi` and `version.dll`):**
   - Run the same busy Series X route (FG OFF, `LARP_CARD_TIMES=1`, `LARP_REA_PROFILE`), compare against Run 1 (`play-1.log`) & Run 2 (`play.log`):
     - Verify `pager` refusals drop dramatically (`1.125M/min → < 25k/min`) with `0` `OVER_BUDGET` spills.
     - Verify `to_phases` drops from `36–41 ms → < 10 ms` and GPU busy climbs from `51–64% → 90%+`.
     - Verify `submit ahead:` shows higher `prewait` hit rate (`>= 85%`), lower worker ms, and active `coalesced` count.
     - Verify zero audio crackles/underruns, zero loading freezes, and zero visual regressions.
   - Follow with a clean no-profiler run (`LARP_REA_PROFILE` & `LARP_CARD_TIMES` unset) to record true Milestone 1 base FPS before entering Milestone 2.
