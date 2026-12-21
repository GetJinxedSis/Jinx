# Low-VRAM (4 GB & 6 GB) Architecture, IDA Pro Streaming Findings & Telemetry

This document records the reverse-engineering findings, architectural changes, verified hardware telemetry, and disproven experiments behind Jinx's low-VRAM (`< 7 GiB` and `< 5 GiB`) memory management, streaming pager, and frame-generation pipeline.

---

## 1. Validation Hardware Profiles

| Profile | GPU | Dedicated VRAM | DXGI Local Budget | DXGI Shared Budget | System RAM / Notes |
| --- | --- | --- | --- | --- | --- |
| **6 GB Reference** | NVIDIA RTX 4050 Laptop | `5,920 MiB` (`< 7 GiB`, `tiny_card`) | `5,152 MB` (`4,830 MB` target) | `7,350 MB` | 16 GB RAM, 4 P-core + 4 E-core hybrid CPU, ReBAR enabled, `DRS 0x001ABC0F = 2048 MiB`, ~40 GiB Windows commit limit |
| **4 GB Tight** | NVIDIA RTX 3050 Laptop | `3,962 MiB` (`< 5 GiB`, `ultra_tight_card`) | `3,367 MB` | `7,402 MB` | 16 GB RAM, 12 logical cores; tested in Xbox Series S mode with DLSS + XeSS 2x FG |

---

## 2. IDA Pro Reverse Engineering: The Streaming Pager & Starvation Spiral

Binary analysis of `game_scarlett_master.exe` (Xbox Series master build `b99f876b...`) mapped every reader and writer of the title's streaming pool globals and explained why lowering a unified console budget on 4 GB and 6 GB PCs triggers a sudden streaming death spiral after ~60 seconds of play.

### 2.1 Verified Globals & Functions

| Symbol / Role | VA (`imagebase = 0x140000000`) | RVA | Behavior |
| --- | --- | --- | --- |
| `g_mem_stream_pool_used` | `0x1498D26D8` | `0x98D26D8` | Unified 64-bit byte counter of live streaming pool usage (updated under `g_xmem_pager_lock` at `0x71BFAD8`). |
| `g_mem_stream_pool_budget` | `0x149C3E060` | `0x9C3E060` | Total pool ceiling (`6,236 MiB` Series X, `3,977 MiB` Series S). |
| `g_mem_stream_starved` | `0x1498D26D0` | `0x98D26D0` | Starvation flag set to `1` on budget refusal; polled & cleared each frame by `sub_142279A30`. |
| `g_mem_stream_category_budgets[10]` | `0x1498D26E0` | `0x98D26E0` | Per-category streaming caps initialized in `xmem_set_stream_budgets` (`sub_142479690`). |
| Starvation panic latch | `0x1498CC2A6` | `0x98CC2A6` | Latched to `1` in `sub_142279A30` whenever `g_mem_stream_starved != 0`. |
| Artificial eviction bias | `0x1498CC298` | `0x98CC298` | Ramped up over 1 second in `sub_143E446E0` while `byte_1498CC2A6 == 1`; added to `used` in `sub_143E44840`. |
| `xmem_pager_alloc_resource_map` | `0x14014C640` | `0x14C640` | Replaced whole by `crates/larp-gpu/src/pager.rs::alloc_map`. |
| `xmem_pager_free_resource_map` | `0x144F8ED40` | `0x4F8ED40` | Replaced whole by `crates/larp-gpu/src/pager.rs::free_map`. |
| `xmem_stream_pool_reserve` | `0x14221C0C0` | `0x221C0C0` | Called only from `sub_1443C50A0` (mip job submit). Adds `(pages << 16)` to `g_mem_stream_pool_used`; sets `g_mem_stream_starved = 1` if `used + a1 > budget`. |
| `xmem_stream_pool_unreserve` | `0x14221C130` | `0x221C130` | Called from 5 mip release sites. **Hard invariant:** `if (g_mem_stream_pool_used < a1) __debugbreak();` before subtracting `a1`. |
| `tex_mip_job_dispatch` | `0x1401B2BC0` | `0x1B2BC0` | Computes `free_bytes = budget - used` and passes it into `sub_1420CF700(free_bytes)` (`mip_job_alloc`). When `used ≈ budget`, mip promotion freezes completely. |
| `xmem_set_stream_budgets` | `0x142479690` | `0x2479690` | Sets Series X (`6,236 MB`) and Series S (`3,977 MB`) pool and category budgets. Categories `[3, 4, 6, 8]` (`80 / 100 / 8 / 1 MiB`) are identical on both consoles. |
| Streaming fit / eviction | `0x143E44840` & `0x143E439F0` | `0x3E44840` / `0x3E439F0` | Computes `free = budget - (qword_1498CC298 + used)` and evicts lowest-priority streamed owners when negative. |

### 2.2 Why Unified Pool Accounting Collapses on 4 GB and 6 GB PCs

On Xbox consoles, CPU and GPU share unified physical memory, so `g_mem_stream_pool_used` counts three workloads together:

1. **Virtual (`Kind::Cpu`) chunks:** Title scripts, collision, physics, metadata, and CPU-side structures. On PC, these live **entirely in system RAM (`0 B` GPU VRAM)** and consistently grow to **`850–915 MB`** during open-world play.
2. **Physical (`Kind::Gpu`) chunks:** Streamed vertex/index geometry buffers and GPU-side resource data (backed by `pieces.rs` and `rt.rs` in VRAM).
3. **Mip-texture reservations (`other`):** Reserved by `sub_14221C0C0` for streamed texture mip bands (`cat[0]`).

When Jinx scales the unified pool budget down to fit a small discrete GPU's VRAM (`2,020 MB` on 4 GB, or `2,624 MB` on 6 GB), the fixed `~900–915 MB` of `Kind::Cpu` system-RAM allocations consumes **35–45% of the VRAM-scaled budget**:

- **Observed on 4 GB (`2,020.6 MB` unified):** `cpu = 914.6 MB`, `gpu = 762.4 MB`, `other (mips) = 343.5 MB` (below `cat[0] = 588.1 MB`). Once `used` pins at `2,020.5 MB`:
  1. `alloc_map` refuses `1.30M–2.38M` maps per minute (`100% map_ref, small_ref = 0`) and sets `g_mem_stream_starved = 1`.
  2. `sub_142279A30` latches `byte_1498CC2A6 = 1`, and `sub_143E446E0` ramps `qword_1498CC298` up.
  3. `sub_1401B2BC0` sees `budget - used ≈ 0`, freezing mip promotion (`mips grown/shrunk` collapsed from `1,245/1,396` to `48/47` per 30 s) while `sub_143E44840` churns evictions — producing blurry/low-LOD roads and starved character textures after ~60 seconds of play.
- **Observed on 6 GB Series X (`2,624 MB` unified):** Lowering the unified 6 GB floor from `2,720 MiB` (`0` refusals) by just `96 MiB` to `2,624 MiB` crossed the exact same starvation cliff as `Kind::Cpu` grew from `704.9 MB` to `903.8 MB` over a 10-minute session:
  - `other (mips)` was squeezed from `1,049.8 MB` down to `553.1 MB`.
  - Pager refusals exploded from `0` to **`8.22M` in 9 minutes (`~1.0M/min`)**.
  - `keptagain` churn climbed to **`327,233` drops (`950.2 / 1,000` asked again)** and `streamed textures` dropped from `1,022 MB` to `590–685 MB`.

### 2.3 Default Policy & Experimental `LARP_PAGER_CPU_OFF_BUDGET=1` (`pager.rs`)

Hardware testing on 6 GB Series X (`#30D793D50213`) proved two critical rules about RAGE's category fit loop (`sub_143E439F0`):

1. **Default unified pool (`AUTO_FLOOR_TINY_6G = 2,720 MiB` on 6 GB, `60%` / `~2,020 MiB` on 4 GB) with proportional `cat[0]`:**
   - Boosting `cat[0]` by `+12.5%` (`874.6–906.6 MB`) kept `cat[0]` above actual mip usage (`553–742 MB`), preventing `sub_143E439F0` from thinning textures proactively before `alloc_map` hit the pool ceiling. Restoring proportional `cat[0]` (`809.1 MB` at `2,720 MiB` on Series X, `703.8 MB` on Series S) while keeping console-invariant `cat[3, 4, 6, 8]` intact lets the title's own fit loop regulate texture memory cleanly.
2. **Experimental opt-in `LARP_PAGER_CPU_OFF_BUDGET=1` (default OFF):**
   - Because `pager.rs` completely replaces `sub_14014C640` / `sub_144F8ED40` and the only other writers of `g_mem_stream_pool_used` are `sub_14221C0C0` / `sub_14221C130`, `Kind::Cpu` virtual chunks can be decoupled cleanly into a separate `1,536..2,048 MiB` PC RAM cap (`CPU_STREAM_CAP`) without underflow risk.
   - However, on **6 GB Series X (`#30D793D50213`, `1,932 MiB` GPU-only pool)**, enabling it **regressed** every metric (`+178 MB` med / `+243 MB` max VRAM to `5,335–5,471 MB`, `3.19M/min` refusals, `frag` up to `273 MB`, `texture_send = 7.0–8.1 ms`, `+28 ms` present p50) because `gpu + other = 1,932 MB` was `+212 MB` higher than the `1,720 MB` that fit inside `5,152 MB` and `cat[0] = 845.2 MB` prevented proactive fit-loop thinning.
   - `LARP_PAGER_CPU_OFF_BUDGET` therefore defaults **OFF** and remains available strictly as an opt-in diagnostic/experiment (`LARP_PAGER_CPU_OFF_BUDGET=1`, `1,473 MiB` GPU-only on 4 GB / `1,932 MiB` on 6 GB) for targeted 4 GB A/B testing.

---

## 3. Low-VRAM Heap, Pool, Frame-Gen & Diagnostic Improvements

| Subsystem | Files | Change & Measured Impact |
| --- | --- | --- |
| **Fine Sparse Geometry & RT Packing (`< 7 GiB`)** | `heaps.rs`, `pieces.rs`, `rt.rs`, `sparse.rs` | Pack `128 KiB` geometry/RT sparse chunks into `512 KiB` `CardTiles`/`CardRtTiles`/`CardRtStructTiles` heaps (4 chunks/heap, fullest-first), isolate `<= 16 KiB` small pieces (`SMALL_PIECE`) so headers never pin large meshes, cap `< 10 GiB` regular RT spare slabs at `2`, and cut over-budget sparse idle unmap dwell from `2.0 s` to `0.5 s` (`IDLE_US_OVER_BUDGET`). Cuts trapped mixed-lifetime geometry waste by 4× while keeping live WDDM heaps ~`1,100–1,600` (well below the ~`5,800` WDDM stall cliff). |
| **ReBAR-Safe Upload Arenas (`< 7 GiB` / `< 5 GiB`)** | `staging.rs`, `pieces.rs`, `texevents.rs`, `host.rs` | Sized upload arenas to `4 MiB` (`staging.rs`) and `8 MiB` (`pieces.rs`) on `< 7 GiB` so allocations pack inside `16 MiB` `Kind::Upload` heaps instead of bypassing to committed VRAM buffers. Added `< 5 GiB` `UPLOAD_POOL` tier (`24 MiB` cap / `12 MiB` soft / `60` idle frames vs. `48 / 24 / 120` on 6 GB). |
| **Affine Command Allocator & Budget-Buffer Reclaim** | `allocators.rs`, `host.rs` | Registered per-thread affine `Home` pools in `HOMES` so `trim_idle()` trims peak-grown command allocators down to `HOME_CAP_OVER_BUDGET = 1` under VRAM pressure. Returned `HostList` budget buffers to `CARD_BUDGET_SPARE` on close/clear so idle lists do not pin ~`40 MiB` of 64 KiB `card_pool` slots. |
| **Pipelined Ended-View Sweep** | `host.rs` | Added `EndedSweepGate` (`ENDED_SWEEP_FRAMES = 3` + submission fence) so pipelined ended-view sweeps wait 3 frames and fence completion before returning descriptor ranges. |
| **Direct Skodar HUDLess Reuse & XeFG 3.0+ Handshake** | `dlssfg.rs`, `hudless.rs`, `xefg.rs`, `cardmem.rs` | Tagged `hudless::presented()` directly in `COPY_DEST` (`SKODAR_KEEP = 6` paired with 8 `HUD_TEXTURES` slots) when no overlay draws, avoiding the 9-texture `SKODAR_HUDLESS` RT pool (`-72 MB`). Gated `xefg::on()` on an active multiplier (`>= 2x`) so idle `frame_generator = xess` does not waste `~120–180 MiB` VRAM, and called `xefgAILSetAppXeFGVersion` (1.3.0) so XeSS SDK 3.0+ exposes 3x/4x interpolation. Updated `cardmem::fg_active()` to detect configured FG/RR before Frame 1. |
| **`LARP_KEPT_AGAIN` Protection & `O(N)` Trim** | `mips.rs` | Added monotonic `scan_from` cursor in `drop_oldest_with_policy_from` (`O(N)` per frame without BTreeMap rotation) and `PROTECTED_MIN_SLOTS` floor in `hold_share_for_pressure` so transient `kept` drains under VRAM pressure never latch protection capacity to `0`. |
| **Always-On Release `tex_diag (30s)` & `vram_audit` Fix** | `texevents.rs`, `mips.rs`, `hostmem.rs`, `resource.rs` | Added release-safe 30 s `tex_diag (30s)` counters (`texevents[refused, no_entry, other_desc, creation_null, none_there, not_detiled, missing_reads, nulled]` + `mips[no_upload, not_detiled, unmade, other_desc, grown, shrunk, not_found, dropped]`) and `pager` `[cpu=... gpu=... other=... cpu_off=... map_ref=... small_ref=...]` logging. Fixed `vram_audit` to print `geom[pieces=busy live=?MB ...]` instead of fake `0` pieces / `771 MB` waste when `pieces::STATE.try_lock()` is contended. |
| **Crash Bundler `pshpack4` Fix** | `crates/larp-loader/src/crash_bundle.rs` | Fixed `MINIDUMP_EXCEPTION_INFORMATION` struct packing (`#[repr(C, packed(4))]`, matching Windows SDK `<pshpack4.h>` so `ExceptionPointers` sits at byte offset 4 on x64 instead of 8, preventing `0xC0000005` inside `dbgcore.dll::MiniDumpWriteDump`) and persisted text/JSON/manifest reports before calling `MiniDumpWriteDump`. |
| **Launcher Two-Way `settings.ini` Sync & UI Clarity** | `launcher/src-tauri/src/{main.rs, presets_io.rs}`, `launcher/src/components/{DisplayPanel.tsx, ConfigurePanels.tsx, GameSettingsPanel.tsx}` | Unified `collect_f10_ini_updates()` across both Apply (`save_config`) and Play (`launch_game`), preserved Streamline preference when non-DLSS generators or Frame Warp force `fg_backend = native`, and added explicit default-value labels and DLSS delivery mode clarity in Display settings. |

---

## 4. Measured Cross-Rig Telemetry & Diagnostic Findings

### 4.1 What `tex_diag` Ruled Out on 4 GB (`#3E26C7C497DC`)

Across five consecutive 30 s gameplay windows on the 4 GB RTX 3050 (`play.log` lines `678–1237`):
- `texevents`: `refused=0`, `no_entry=0`, `other_desc=0`, `none_there=0`, `not_detiled=0`, `missing_reads=0`, `creation_null=0..1`, `nulled=0..9`.
- `mips`: `no_upload=0`, `not_detiled=0`, `unmade=0`, `other_desc=0`.
- `driving telemetry`: `tex_not_made=0`, `tex_lacking=0`, `0` dropped draws.

**Conclusion:** Host texture creation, detiling, upload staging, compaction (`Hosted::moved` + `Op::Copy` before `Op::Shows`), and descriptor binding had **zero faults**. The 4 GB low-LOD road and character-texture starvation happened upstream in the title's own streamer due to the `2.38M/min` `alloc_map` refusal wall.

### 4.2 Side-by-Side Build Progression

| Build / Config | Rig & Console | Pager Budget & Mode | Pager Refusals | `dxgi_local` / Budget | `streamed textures` | `geometry pieces` | FPS (raw) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `#44BEA86FFD7B` | 6 GB Series S | `2,720 MB` (`cpu_off=0`) | `167` in `159 s` | `4,606–4,947 / 5,152 MB` (`0%` OB) | `953–1,031 MB` | `604–613 MB` | `15.0–20.3` |
| `#44BEA86FFD7B` | 6 GB Series X | `2,720 MB` (`cpu_off=0`) | `0` logged | `5,132–5,239 / 5,152 MB` (med `5,179`) | `903–965 MB` | `761–776 MB` | `14.0–15.9` |
| `#3E26C7C497DC` | 4 GB Series S | `2,020 MB` (`cpu_off=0`) | **`2.38M / 60 s`** (`cpu=915, gpu=762, other=344`) | `3,609–3,684 / 3,367 MB` (`100%` OB) | `444–556 MB` | `505–579 MB` | `12.5–18.0` (`25–30` XeFG) |
| `#7FA223BA` (10 min) | 6 GB Series X + DLSS-RR + Skodar 2x | `2,624 MB` (`cpu_off=0`, `+12.5%` `cat[0]`) | `~1.0M / 60 s` (`cpu=904, gpu=1,155, other=565`) | `5,012–5,249 / 5,152 MB` (med `5,157`) | `590–1,022 MB` (`327k` drops) | `613–797 MB` | `10.6–24.5` (med `16.5`, p50 `50 ms`) |
| `#30D793D50213` (5.5 min, **reverted**) | 6 GB Series X + DLSS-RR + Skodar 2x | `1,932 MB` (`cpu_off=1`, `cat[0]=845`) | **`3.02M–3.19M / 60 s`** (`cpu=896, gpu=1,182, other=786`) | `5,216–5,471 / 5,152 MB` (med `5,335`, `95.5%` OB) | `642–1,024 MB` (`frag` `273 MB`) | `682–828 MB` | `10.6–23.3` (late p50 **`78–80 ms`**) |
| **`#33153DA213E8` (6 min, verified)** | 6 GB Series X + DLSS-RR + Skodar 2x | `2,720 MB` (`cpu_off=0`, proportional `cat[0]=809`) | `334k–1.01M` → self-healed to **`40.7k`** (`2,291 / 2,720 MB`) | `5,027–5,377 / 5,152 MB` (med `5,216`, late `5,027`) | `754–1,091 MB` (`frag` `<=189 MB`, `kept_mips=95`) | `497–806 MB` | `10.5–20.1` (late p50 **`54.0 ms`**, p95 `60.9 ms`, `texture_send=0.87 ms`) |

### 4.3 Long-Session VRAM Growth Breakdown (10-Minute 6 GB Series X Run)

Even with zero leaks in geometry, bind scratch (`49 MB` flat), or copies (`369 MB` flat), `texture objects` grew by **`+217 MB`** (`750 → 967 MB`) over 10 minutes of world traversal:
- **`rt_ds` (`513 → 645 MB`, `+132 MB`):** Driven by accumulated Bink video targets (`8× 1920x1088 f29 = 64 MB`, `bink_sightings=36`) and late-created shadow/render targets.
- **`twins` (`11 → 80 MB`, `+69 MB`):** Lazy depth UAV twins grew from `3` to `50` out of `316` total depth-UAV textures (`50/50` touched, `0` untouched/wasted): `9× 1024² f53` (`26 MB`), `12× 512² f53` (`16 MB`), `2× 768² f53` (`13 MB`), `16× 256² f53` (`9 MB`), plus pooled full/render-res depth twins (`13 MB`). Lazy creation still avoided allocating `266` unused twins.

### 4.4 Host Environment Pitfalls on 16 GB RAM / 4 GB VRAM Laptops

1. **NVIDIA Shader Heap (`DRS 0x001ABC0F`):** Defaulting to `1024 MiB` logs `WARN jinx::nvprofile: ... under 2048 MiB`. Always apply the `2048 MiB` profile via Jinx Launcher (`docs/launchers/2-Fix-NVIDIA-ShaderHeap-RunAsAdmin.bat`).
2. **Windows Pagefile / Commit Limit (`DRAWN_COMMIT_LOW`):** With 16 GB physical RAM and an `11,776 MB` pagefile (`~27.9 GiB` commit limit), world entry hits `24.5 GiB` committed (`< 4 GiB` headroom), tripping `pipelines: Windows commit headroom fell below 4 GiB; pausing drawn and blocking pipeline retention`. Raising the pagefile max to `24–32 GiB` (`~40+ GiB` total commit limit) prevents retention pauses completely.

---

## 5. Reverted & Disproven Experiments (Do Not Repeat)

1. **`CUSTOM + WRITE_BACK + L0` upload buffers on ReBAR GPUs:** Reclaimed VRAM on paper, but caused `+4.4 ms` median / `+11.5 ms` p95 PCIe cache-snoop stalls. Keep native write-combined `D3D12_HEAP_TYPE_UPLOAD` with `16 MiB` heaps and tiered `UPLOAD_POOL` caps.
2. **Disabling `keep_drawn_pipelines` on 4 GB GPUs:** Did not solve 4 GB VRAM pressure and increased runtime PSO stutter/rebuild risk; reverted.
3. **`unmake_ended_placed_textures`:** Reverted after ruling out placed-texture leaks as a driver of 4 GB black characters.
4. **Lowering 6 GB unified stream floor to `2,624 MiB` + `+12.5%` `cat[0]` boost:** Triggered a `1.0M/min` refusal cliff once `Kind::Cpu` reached `~900 MB` in 10-minute sessions (`cat[0]=875 MB` prevented proactive fit-loop thinning). Keep `AUTO_FLOOR_TINY_6G = 2,720 MiB` with proportional `cat[0]` (`809 MiB` on Series X).
5. **Default-ON `CPU_OFF_BUDGET` (`1,932 MiB` GPU-only pool) on 6 GB Series X (`#30D793D50213`):** Regressed `dxgi_local` by `+178 MB` med / `+243 MB` max (`5,335–5,471 MB`, `95.5%` OB), tripled `alloc_map` refusals to `3.19M/min`, spiked `texheap` fragmentation to `273 MB` (`texture_send = 8.1 ms`), and regressed late-run present p50 by `+28 ms` (`78–80 ms`). Reverted to opt-in (`LARP_PAGER_CPU_OFF_BUDGET=1`, default OFF).
6. **Unwrapping `pieces::audit_live().unwrap_or((0, 0))` in `vram_audit`:** Produced misleading `geom[pieces=0 live=0MB waste=771MB]` spikes whenever `pieces::STATE` was busy; now logs `pieces=busy live=?MB`.
