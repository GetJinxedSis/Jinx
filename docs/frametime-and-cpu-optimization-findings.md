# Series X CPU Frame-Time Optimization, Profiling & Hardware Findings

This document records the benchmark methodology, root-cause CPU bottlenecks, LLVM profile hotspots, verified hardware gains, and disproven experiments behind Jinx's Series X CPU frame-time optimization pass (`Shader cache impact: NONE`).

---

## 1. Validation Hardware & Sterile Benchmark Protocol

All A/B measurements were collected on the 6 GB reference rig under a locked, repeatable protocol:

| Component / Setting | Configuration |
| --- | --- |
| **CPU** | Intel Core i5-13420H (4 P-cores / 8 threads + 4 E-cores = 12 logical processors, 12 MiB L3) |
| **GPU** | NVIDIA GeForce RTX 4050 Laptop 6 GB (`5,920 MiB` VRAM, `5,152 MB` DXGI local budget, 75 W, ReBAR enabled) |
| **RAM / OS** | 16 GB DDR4-3200, Windows 11 Pro x64, NVIDIA shader heap `DRS 0x001ABC0F = 2048 MiB` |
| **Profile & Render Settings** | Xbox Series X (`--console series-x`), `1920x1080`, `DLSS-RR Balanced` (preset K, RR preset F, CAS sharpen), `LARP_FRAME_RATE=unlimited`, `LARP_FRAME_GENERATION=off`, `LARP_WEATHER=off`, `LARP_NO_MODS=1` |
| **Save Isolation** | Frozen save snapshot (`bench-data-master`) cloned fresh to `bench-data-live` (`LARP_DATA_DIR`) before every run |
| **Scoring** | Steady gameplay windows (`draws >= 1000`, `dropped == 0`, `p50 >= 15 ms`), bucketed by draw-call density (`2.5–3.5k`, `3.5–4.5k`, `4.5–6k`, `6–12k` draws/frame) and paired with `flight breakdown`, `vram_census`, and `LARP_CARD_TIMES=1` GPU/CPU gap logs |

### External Host Confounders Identified During Baseline Isolation
1. **External `version.dll` Proxy Overhead (`~350 MB` `unnamed_card` VRAM):** Third-party DXGI proxy DLLs (such as `MFGUnlocker` `version.dll`) placed alongside `jinx.exe` consumed `~350 MB` of local VRAM outside Jinx's pools, pushing Series X from `~4,630 MB` over the `5,152 MB` budget (`5,163–5,176 MB`) and triggering mip-churn submit overhead. Moving `version.dll` aside dropped Series X cleanly to `4,568–4,722 / 5,152 MB` (`0% OVER_BUDGET`).
2. **External 45-Second `~360 ms` BIOS EC SMI Freezes:** Periodic `~345–385 ms` single-frame spikes occurring at exact `45.0 s` intervals were traced to a laptop fan-curve daemon (`Ohman.exe`, `HeartbeatSec=45`) triggering BIOS Embedded Controller SMI interrupts — not Jinx or D3D12.
3. **Thermal & Driver Cache Parity:** Renaming the executable (e.g., `jinx-pgo.exe` vs `jinx.exe`) bypasses NVIDIA's executable-keyed DRS shader heap profile (`DRS 0x001ABC0F`) and driver cache, causing cold multi-minute pipeline hydration. Every A/B leg must run as `jinx.exe` with matched CPU/GPU temperatures.

---

## 2. Root CPU Bottlenecks Identified & Fixed

### 2.1 Dead Native Flat-Table Path (`0 / 18.87M` -> `99.52%` Adoption)
- **Root Cause (`crates/larp-gpu/src/port.rs`):** `LARP_TABLE_NATIVE=1` was enabled by default (allocating `33 MB` of per-frame view-word buffers), while `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, and `LARP_FED_PLACED_ONCE` remained default-OFF. As a result, **100% of stages (`0 / 18.87M`)** refused native binding and fell back to the full CPU descriptor walk.
- **Fix:** Promoted `LARP_FLAT_NATIVE`, `LARP_FLAT_MEMO`, `LARP_UNPACKED_NATIVE`, and `LARP_FED_PLACED_ONCE` to default-ON (each opt-out via `=0`/`off`/`false`), and gated `port::stage_bound` and `HOT_SHARED` counter traffic behind `LARP_NATIVE_COUNTS=1` or `=check` modes.
- **Measured Impact:** Native table adoption jumped from `0.0%` to **`99.52%` (`20.95M / 21.05M` stages)**, cutting `rec.stand` from **`9.59 ms` -> `0.88 ms`** and `rec.tbl` from **`12.07 ms` -> `7.03 ms`**.

### 2.2 Promoted Verified Lock-Free, Shadow, Heap & Submit Flags
- **Fix (`crates/larp-gpu/src/perf_flags.rs`, `crates/larp-gpu/src/queue.rs`):** Promoted 9 hardware-verified, visually lossless flags from default-OFF to default-ON (all opt-out via `=0`):
  - `LARP_WHOLE_ATOMIC`: replaces the global `WHOLE` mutex across `~6,540` shadow spans with per-`Shadow` lock-free `AtomicU64` CAS frame claims.
  - `LARP_SHADOW_FAST_LOOKUP`: 1-descent `shadow::holding_entry`, lazy `until`, and zero-fill-free title read buffers.
  - `LARP_PLANE_MAIN_HEAP`: allocates depth-plane views from a submission-guarded 256-slot ring in the bound view heap instead of swapping descriptor heaps.
  - `LARP_ECL_COALESCE`: appends independent DIRECT preludes in place.
  - `LARP_SUBMIT_POST_OFFLOAD`: returns completed submit allocator leases off the submit thread.
  - `LARP_ASYNC_METER`: moves the 5-second frame-meter report (DXGI memory queries, shadow locks, log flush) off `Present` onto a dedicated background thread.
  - `LARP_PRECISE_COPY_WAIT`: waits on the copy queue only up to the copies a submission names, carrying copy waits transitively across inter-queue fences.
  - `LARP_FAST_VALUE_WATCH`: spin-polls memory value waits for up to `250 µs` before falling back to `100 µs` sleeps.
  - `LARP_FIX_BOUND_SPLIT_RENDER_RES`: passes live DLSS/upscaler internal render dimensions to `LARP_SMART_SPLIT` instead of swapchain output dimensions.

### 2.3 Gating Always-On Release QPC Telemetry & Dead Branches
- **Root Cause (`draw.rs`, `host.rs`, `host/slow_submit.rs`, `rt.rs`):** Release builds unconditionally executed high-frequency `Instant::now()` / QPC calls in `SampledRoot`/`SampledSub`, `slow_submit::Stages` summary, 12 `SUBMIT_SUB_US` spans inside `Host::small_and_heap_send`/`texture_send`/`texture_drain`/`mips_send`, and `rt::record_jobs::RecordTimer`. Separately, `LARP_FAST_BIND` defaulted ON while recording **0 hits** on Series X.
- **Fix:** Added `LARP_SUBMIT_PHASE_CLOCKS` (default OFF) guarding all release hot-path QPC timers above, and flipped dead 0-hit `LARP_FAST_BIND` to default-OFF.

### 2.4 4P+4E Hybrid Topology Partition Fix (`placement.rs`)
- **Root Cause (`crates/larp-hle/src/modules/placement.rs`):** `hybrid_plan()` checked `tier_b != allowed || tier_a != tier_b`, ignoring `tier_c != allowed`. On 4P+4E CPUs (such as i5-13420H where `tier_a == tier_b == allowed` and `tier_c` holds the 4 E-cores), `LARP_CORES=tiers` collapsed to `PlacementPlan::None`.
- **Fix:** Updated `has_partition` to include `(tier_c != 0 && tier_c != allowed)` and added an i5-13420H (`4P/8T + 4E`) test case in `dpc_shield_tests`.

### 2.5 Profile-Driven Hot-Path Surgery (`89.73B`-Block LLVM IR Profile)
Collecting an instrumented Thin-LTO LLVM IR profile (`17.7 MB` `.profraw`, `56,869` functions, **`89,731,419,586` block executions** over 90 s of interior + dense outdoor Series X gameplay) exposed three top CPU wastes inside `larp-gpu` and `jinx`:

| Profile Rank (`larp-gpu`/`jinx`) | Hotspot | 90 s Execution Count | Root Cause & Fix |
| --- | --- | ---: | --- |
| **#2 & #3** | `HostHeap::update_reverse_index` (`slice_contains` `614.8M` + `Vec::retain` `433.9M`) | **1,048,700,000** | `by_table_entry` (`crates/larp-gpu/src/descriptor/host.rs`) used a single global `Mutex<HashMap<u32, Vec<(u32, u64)>>>`. Shared textures/buffers live in thousands of descriptor slots, causing every slot rewrite across 8 recording threads to serialize on one mutex and run two `O(N)` linear scans. Replaced with a **64-sharded, cache-line-aligned `ReverseIndex`** using `FastMap<u32, ReverseBucket>` (`Small(Vec)` `<= 8` entries with `swap_remove`, auto-promoting to **`O(1)` `Large(FastSet)`** past 8 entries) and excluded `REMADE_AWAY` from tracking. |
| **#4** | `jinx::remake::Count::fetch_add` (`apps/larp/src/remake.rs`) | **329,814,275** | Unconditional TLS stat increments on every remade draw, flush, and slot bind for periodic info logs. Gated behind a single relaxed `AtomicU8` (`LARP_REMAKE_COUNTS=1` or any `=check` validation mode enables; default OFF). |
| **#7** | `descriptor::stage::quick_dynamic` (`stage.rs` + `port.rs`) | **346,485,620** | `Gather::resolve` and `words_of` cleared and read a thread-local `QUICK_DYNAMIC: Cell<bool>` twice per descriptor entry. Replaced with register-returned `stage::fast_with_dynamic` / `quick_plain_with_dynamic` (zero TLS access). |

---

## 3. Verified Series X Hardware Benchmark Results

All runs below used the identical frozen Series X save, sterile settings, and 6 GB RTX 4050 (`5,152 MB` DXGI local budget), with zero errors and zero shader cache invalidation:

### 3.1 Overall Run Progression

| Benchmark Leg | Frames (Windows) | Avg FPS (`Avg ms`) | Med `p50` / `p95` | Med GPU Busy | Med Draws/f | `flight` (`to_ph` + `sub_span`) | DXGI VRAM med / max (`OB`) | Status |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **`1A-base`** (`013fa16` baseline) | 1,621 (15) | `20.82` (`48.03 ms`) | `46.2` / `59.1` | `92%` | `4,171` | `9.0 + 38.3 ms` | `4,639 / 4,722 MB` (`0`) | Baseline |
| **`4A-patch1-clean`** (defaults + QPC gate) | 1,866 (16) | `22.45` (`44.55 ms`) | `42.6` / `54.3` | `91%` | `4,151` | `6.4 + 36.6 ms` | `4,620 / 4,649 MB` (`0`) | Kept |
| **`6A-nopgo`** (defaults + QPC gate, repeat) | 1,951 (17) | `22.88` (`43.71 ms`) | `43.4` / `57.2` | `94%` | `4,124` | `7.0 + 38.0 ms` | `4,568 / 4,677 MB` (`0`) | Kept |
| **`7A-patch3`** (+ sharded `O(1)` reverse index + zero-TLS + gated `Count`) | 1,626 (14) | **`22.82` (`43.82 ms`)** | **`42.4` / `54.2`** | **`96%`** | `4,237` | **`5.4 + 36.3 ms`** | **`4,580 / 4,659 MB`** (`0`) | **Final — Kept** |

### 3.2 Draw-Count-Matched Bucket Progression

| Draw-Call Density | `1A-base` (`ms` / `p95` / Busy) | `4A` (Defaults + QPC Gate) | **`7A` (Final)** | Delta vs. `1A-base` |
| --- | --- | --- | --- | --- |
| `2,500–3,500` draws/f | `42.4` / `51.7` / `98%` | `38.8` / `50.1` / `97%` | **`38.3` / `47.1` / `99%`** | **`-4.1 ms` (`p95 -4.6 ms`)** |
| `3,500–4,500` draws/f | `45.5` / `57.3` / `93%` | `44.4` / `50.0` / `91%` | **`43.2` / `55.4` / `96%`** | **`-2.3 ms` (`+3%` busy)** |
| **`4,500–6,000` draws/f** | `50.1` / `65.2` / `82%` | `50.8` / `63.7` / `92%` | **`45.9` / `55.2` / `96%`** | **`-4.2 ms` (`p95 -10.0 ms`, `+14%` busy)** |
| **`6,000–12,000` draws/f** (`~8k` peak) | `59.5` / `71.3` / `76%` | `42.4` / `52.4` / `89%` | **`41.3` / `47.3` / `88%`** | **`-18.2 ms` (`p95 -24.0 ms`, `+12%` busy)** |

**Key Takeaway:** Median CPU prep latency (`to_ph`) dropped from **`9.0 ms` -> `5.4 ms`** (`-40%`), dense `4.5–6k` draw scenes climbed from `82%` to **`96%` GPU busy** (`96–100%` across `w09–w13`), and peak `~8k`-draw scenes improved by **`-18.2 ms/frame` (`p95 -24.0 ms`)**. Series X now runs cleanly at the physical GPU shader ceiling of the 75 W RTX 4050 (`~35.6–36.1 ms` real GPU time per `LARP_CARD_TIMES=1`) with **`~493 MB`** of DXGI VRAM headroom (`4,659 / 5,152 MB`).

---

## 4. Disproven & Reverted Experiments (Do Not Re-Enable by Default)

Every experiment below was benchmarked on hardware and rejected or reverted:

| Experiment | Measured Result | Root Cause / Decision |
| --- | --- | --- |
| **Decoupled `present_lock` + `CardClock` OFF + `RemakeBatch` SRV cache + `LARP_HOST_OFFLOCK_PREP`** | Regressed to `19.91 fps` (`50.23 ms`, `p50 48.3`, `p95 62.9`, `to_ph 10.0 ms`); with `CARD_TIMES`: `20.83 fps`, `SentNB` `3.47 -> 4.04 ms`, `Unsent` `9.05 -> 10.05 ms` | Letting `Present()` run outside `graphics_queue_lock` pushed contention into NVIDIA's internal `ID3D12CommandQueue` lock; `RemakeBatch` added `FastMap` insert + `CopyDescriptorsSimple` overhead on unique-texture mip batches. **Reverted completely.** |
| **Thin-LTO + LLVM PGO (`jinx-pgo.exe`, `17.7 MB` `.profraw`)** | Mixed/neutral: `22.00 fps` (`45.46 ms`, `p50 46.9`, `p95 61.8`) vs non-PGO `22.88 fps` (`43.71 ms`, `p50 43.4`, `p95 57.2`), though `sub_span` trimmed `38.0 -> 36.2 ms` | Not a clean win over standard Thin LTO; adds build complexity without beating source-level hotspot fixes. **Keep standard Thin LTO (`--release`).** |
| **Global Ada (`sm_89`) Default-OFF Shader Pass Bundle (`LARP_OPT_ACTIVE=E3-LOAD-VEC-WIDE=1,E3-DEMAND-SINK=1,E3-UNIFORM-VIEWID=1`, `LARP_PS_SPACE4_MAX_INPUTS=255`, `LARP_W32_CBV_REMAT=1`, `LARP_PIXEL_WAVE_SKIP=1`)** | Real GPU time (`gfx - tsrb`) moved only `-0.45 ms` (`36.09 -> 35.64 ms`); top passes mixed (`a6a6702e+43fc2af1` `-0.07 ms`, `df4b2c77+d9fcb8a4` `+0.13 ms`); `21.37 fps` overall | Invalidates the entire shader cache (~32 min cold prewarm + `1,130.8 ms` `pso_wait_ms_sum` hitches under `LARP_PREWARM_TIER=fast`) for noise-floor GPU savings. **Keep OFF globally (`Cache: NONE`).** |
| **`LARP_LIGHTING_SPLIT=0` / `LARP_SUBRENDER_WORKERS=6`** | Regressed frame times and GPU utilization | Keep default lighting split ON and auto worker sizing (`5` workers on 12-LP 4P+4E). |
| **`LARP_DEFER=1`** | `p95` regressed `+17.4 ms` | Parallel deferred command-list recording oversubscribes 4 P-core hybrid CPUs. Keep OFF by default. |
| **`LARP_CORES=tiers`** (on 4P+4E i5-13420H) | `21.95 fps` vs `22.95 fps` default | Pinning/tiering on 4P+4E lost ~1 FPS vs Windows scheduler default; topology fix kept for explicit opt-in users only. |
| **`LARP_REMAKE_QUEUE=1`** | `21.37 fps` (`46.79 ms`), GPU busy dipped to `77%` in dense windows | Pipeline-order draw batching delayed submission too long on CPU-heavy scenes. Keep OFF. |
| **`LARP_REMAKE_KEEP=1` + `LARP_REMAKE_MODEL=1` + `LARP_LPT_EARLY_WAKE=1`** | `20.81 fps` (`48.05 ms`), worst `703.8 ms`, pager refusals jumped to `332,664` | Regressed pacing and streaming pressure. Keep OFF. |
| **`LARP_LARGE_PAGES=1`** (on 16 GB RAM, `SeLockMemoryPrivilege` active) | `21.07 fps` (`47.47 ms`, `p50 47.3`, `p95 60.0`) vs `22.45 fps` (`p50 42.6`, `p95 54.3`) | `mimalloc_large_os_pages=false` and 2 MiB locked pages increased memory pressure on 16 GB RAM systems (`198k` pager refusals). Keep OFF by default. |
| **`VIrage` `0.7.3` Flyover Injection (`virage.dll`)** | `0xC0000005` on `virage: ready-check t=0` | `virage.dll`'s load-time camera hook conflicts with Jinx's title hooks on build `1.0.2.1`; use frozen-save `LARP_DATA_DIR` cloning for A/B benchmarking instead. |
