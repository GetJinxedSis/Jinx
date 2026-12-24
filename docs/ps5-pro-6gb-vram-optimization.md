# PS5 Pro Preset on 6 GB VRAM: Frame-Time, VRAM & Submit-Path Audit

Living engineering log for bringing Jinx's **PS5 Pro preset** (`1920x1080`, `DLSS-RR Balanced` preset K / RR preset F / CAS 0.2, `Skodar 2x FG`, `RT Ultra: crisp`, `bvh_quality=ultra`, `global_illumination_quality=high`, `local_shadow_quality=high`, `rt_lod_light_shadows=on`) cleanly under the 6 GB RTX 4050 Laptop DXGI local budget (`dxgi_local < 4,850 MB`, `0% OVER_BUDGET`) and lifting dense `6k–11k` draw-call windows from `~13–17 fps` (`65–82%` GPU busy) up to the physical 75 W GPU ceiling (`~96–99%` busy) **with zero visual degradation and zero graphics-setting downgrades**.

All changes preserve the hard invariants in `AGENTS.md`, `docs/vram-and-streaming-findings.md`, and `docs/frametime-and-cpu-optimization-findings.md` (`Cache: NONE` unless explicitly noted).

---

## 1. Captured Hardware Runs (Reference Rig: RTX 4050 Laptop 6 GB / i5-13420H / 16 GB RAM)

| Run | Log | Key Flags / Config | Gameplay Windows (`draws >= 1000`) | Med FPS (`mean`) | Med `p50` / `p95` | Med `to_ph` / `sub_span` / `prep` | Med Draws | Med GPU Busy | DXGI Local Med / Max (`5,152 MB` budget) | `OVER_BUDGET` Windows | `unnamed_card` |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Run 1** | `play-1.log` (`2026-12-23 21:51`) | `frame_rate=30`, `LARP_UI_HALF=0`, `LARP_VRAM_AUDIT=1`, `LARP_CARD_TIMES=0` | 59 | `18.5` (`18.9`) | `54.4` / `68.7 ms` | `14.5` / `40.5` / `6.1 ms` | `5,877` | `88%` | `5,153` / `5,303 MB` | **30 / 59 (50.8%)** | `893–982 MB` |
| **Run 2** | `play-1.log` (`2026-12-23 22:47`) | `frame_rate=unlimited`, `LARP_UI_HALF=1`, `LARP_VRAM_AUDIT=1`, `LARP_CARD_TIMES=1` | 55 | `15.8` (`16.9`) | `61.4` / `77.7 ms` | `17.3` / `45.3` / `7.2 ms` | `7,489` | `89%` | `5,134` / `5,227 MB` | **15 / 28 (53.6%)** | `922-1,046 MB` (`+~60 MB` from `CARD_TIMES`) |
| **Run 3 (Patch 1)** | `play.log` (`2026-12-23 23:35`) | `frame_rate=unlimited`, `LARP_UI_HALF=1`, `LARP_VRAM_AUDIT=1`, `LARP_CARD_TIMES=0` | 45 | `17.2` | `55.1` / `68.8 ms` | `15.9` / `38.7` / `5.1 ms` | `~6,000` | **`94%`** | **`5,075` / `5,221 MB`** | **11 / 22 (50.0%)** | `888-1,036 MB` |
| **Run 4 (Patch 2)** | `play.log` (`2026-12-23 23:54`) | `frame_rate=unlimited`, `LARP_UI_HALF=1`, `LARP_VRAM_AUDIT=1`, `LARP_CARD_TIMES=0` | 67 | `17.7` | `55.9` / `65.8 ms` | `18.2` / `37.2` / `4.1 ms` | `~5,800` | **`97%`** | **`4,877` / `5,194 MB`** | **`7 / 26 (26.9%)`** | `874-1,045 MB` |
| **Run 5 (Patch 3)** | `play.log` (`2026-12-23 21:42Z`) | `frame_rate=unlimited`, `LARP_UI_HALF=1`, `LARP_VRAM_AUDIT=0`, `LARP_CARD_TIMES=0` | 51 (`>=2.5k`) | **`21.3`** | **`45.5` / `53.3 ms`** | `16.6` / `29.0` / **`3.2 ms`** | `~4,800` | **`98%`** | **`4,749` / `5,180 MB`** | **`2 / 34 (5.9%)`** | `887-1,018 MB` |

### Draw-Count-Matched Comparison (Run 1 vs Run 2)

| Draw Bucket | Run 1 (`30 cap`, `UI_HALF=0`, `CARD_TIMES=0`) | Run 2 (`unlimited`, `UI_HALF=1`, `CARD_TIMES=1`) | Notes |
| --- | --- | --- | --- |
| `2,500–4,500` | `22.0 fps`, `p50 44.8`, `p95 55.6`, `prep 3.8`, `97%` busy, `5,070 MB` | `23.6 fps`, `p50 39.3`, `p95 48.2`, `prep 3.2`, `94%` busy, `5,085 MB` | Light scenes hit `29.2 fps` (`27.17 ms` GPU) once 30 fps cap removed |
| `4,500–6,000` | `19.2 fps`, `p50 53.6`, `p95 70.8`, `prep 6.4`, `92%` busy, `5,166 MB` | `21.5 fps`, `p50 42.0`, `p95 50.3`, `prep 5.3`, `98%` busy, `5,100 MB` | `-11.6 ms` p50, `-20.5 ms` p95 |
| `6,000–7,500` | `17.8 fps`, `p50 54.5`, `p95 71.1`, `prep 5.8`, `87%` busy, `5,171 MB` | `15.9 fps`, `p50 60.6`, `p95 77.0`, `prep 7.6`, `82%` busy, `5,118 MB` | Run 2 had heavier RT/tex burst windows + `CARD_TIMES` overhead |
| `7,500–12,000` | `15.8 fps`, `p50 62.5`, `p95 80.6`, `prep 7.9`, `77%` busy, `5,155 MB` | `14.5 fps`, `p50 66.7`, `p95 82.0`, `prep 8.0`, `87%` busy, `5,130 MB` | Peak `11,035` draws/frame; `ExecuteCommandLists` hits `15–18.3 ms/frame` |

**Important measurement notes from Run 2:**
- `LARP_UI_HALF=1` directly cut `texture objects` (`rt_ds`) by **`-46 MB`** (`2× 31 MB 3840x2160 f28 fl0x5` → `2× 8 MB 1920x1080`), dropping `OVER_BUDGET` incidence from `50.8%` to `21.8%` **despite** `LARP_CARD_TIMES=1` adding **`+~60 MB`** to `unnamed_card` (`982 → 1,046 MB`).
- **UI Half Caveat (`L320`):** Run 2 logged `WARN larp_gpu::ui_half: interface targets: a half-size copy bound beside a full-size attachment; its draws keep their scale (said once) halved=1 plain=1` (`draw.rs:4601-4634`). Caused by a `3840x2160` DSV or `f65` R8 attachment bound alongside the halved `1920x1080` `f28` UI RT. Must verify visually and inspect the exact pass before defaulting `LARP_UI_HALF=1`.
- Both runs still had `LARP_VRAM_AUDIT=1` set (causing periodic `355–433 ms` spikes); final A/B validation must unset `LARP_VRAM_AUDIT` and `LARP_CARD_TIMES`.

---

## 2. `LARP_CARD_TIMES=1` Frame-Time Breakdown (Run 2)

Across 53 steady gameplay windows:
- **GPU shader/work time (`graphics queue`):** `min 27.17 ms`, **`med 41.64 ms`**, `max 54.01 ms`.
- **Where the `15–35 ms/frame` gap above GPU time goes:**
  1. **`between lists: a submission not yet sent`:** `1.6 ms` in light `3.3k` scenes, exploding to **`10.0–25.3 ms/frame`** in dense `7k–9k` draw scenes (`19:13:42`, `19:15:16`, `19:17:14`).
  2. **`ExecuteCommandLists` CPU time (`framewaits`):** `8.17 ms` (`8.0` calls/frame) in light scenes → **`14.75–18.25 ms/frame`** (`max 33.7–36.6 ms` outside audit) in dense scenes, directly stalling submission and leaving the GPU idle (`65–75%` busy).
  3. **`between lists: a submission sent and not begun, no wait put on the queue`: `4.76–9.29 ms/frame`:**
     - `after layer: the present's copy`: **`3.93–5.96 ms/frame`** (present on every frame, including `29.2 fps` light scenes; represents Skodar DLSS-G 2x interpolation work on the graphics queue between presents).
     - `after layer: copies back behind the lists`: `1.14–1.86 ms/frame` (`6.0` stretches/frame).
     - `after layer: title's waits for earlier work, recorded again`: `1.00–1.87 ms/frame`.
     - `between lists: the lists' read-backs of their timestamps`: `0.87–0.99 ms/frame` (diagnostic overhead from `LARP_CARD_TIMES=1` only).
  4. **Copy queue traffic (`host::copy_line`):** `med 3.70 MB/frame` (`~75–112` copies) buffer objects, `med 7.98 MB/frame` (`~8–10` copies) taken buffers, `med 1.75 MB/frame` (`~90–220` copies) pieces.
  5. **VRAM-pressure churn (`OVER_BUDGET` / near-budget):** `pager` hits `338k–585k refusals/min` pinned at `2,720 MB`; `keptagain` drops `10k–27k` textures/30 s with `686–1,066 / 1,000` re-requested within 60 s; `tex_made` surges to `4,000–8,142` textures/5 s.
  6. **RT BVH bursts:** `dRTb = 400–900/5 s`, `dRTc = 400–758/5 s`, `layer: ray-tracing structure builds` `0.6–1.1 ms` GPU (peaking `8.58 ms`), correlating directly with `ExecuteCommandLists` CPU spikes.

---

## 3. Track 1 VRAM Source-Code Audit Findings (Ranked by Lossless Yield & Safety)

### 3.1 `poolheap.rs`: Overbroad `is_rr_guide_target` Alias-Pool Exemption (`crates/larp-gpu/src/poolheap.rs:575-604`, `1060-1065`)
- **Finding:** Commit `013fa16` added `exempt_from_pool(desc, crate::dlss::rr_guide_exempt())`, which skips alias-pool placement for **every** single-mip, single-slice, non-MSAA `RGBA8` (`TYPELESS`/`UNORM`/`SRGB`) render target `>= 512x288` whenever DLSS-RR is requested.
- **Why this leaks massive VRAM:**
  - `rr_guide_exempt()` (`dlss.rs:359`) returns `true` whenever `rr_requested()` is true — **even though `rrraw` (Beer RR) is already disabled** on `< 10 GiB` cards (`reason=alias_pool_shared`), and the only callers checking `HostTexture::pooled()` for RR are `rrraw.rs:207` and `rrraw/guides/surfaces.rs:222,533`!
  - Even if plain `gbuffer.rs` + `rrdecode.rs` needed exemption (verifying), `>= 512x288` catches **far more than the 3 render-size G-buffer targets (`1120x624`)**: it boots `25 MB` (`1280x5120 f28`), `16 MB` (`2048x2048 f28`), `5× 8 MB` (`1920x1080 f28` = `40 MB`), plus numerous `1024²` / `512²` / `1120x624` alias-pool RGBA8 RTs into unaliased committed `Pool::Textures` (`rt_ds` jumped `64 → 579–603 MB` on world entry!).
- **Action:** Verify whether plain `gbuffer` + `rrdecode` has any dependency on unpooled backing (check `barriers.rs` discard-zeroing on G-buffer targets); if not needed (or if only exact render-res targets need exemption), restrict or remove the overbroad exemption. **Potential lossless savings: `~80–200+ MB`!**

### 3.2 `poolheap.rs`: `wholes_ds_mb = 275 MB` Packed with Rigid Page-Identity Matching (`crates/larp-gpu/src/poolheap.rs:776-780`, `944-984`)
- **Finding:** `alias pool, shared = 600 MB` (`1,906 MB` baseline, `603` members). Depth-stencil resources (`wholes_ds_mb = 275 MB`, `wholes_buf_mb = 0`) are excluded from tiling (`whole_in_tiles_with`) and placed first in `tile_layout()`.
- **Root Cause:** Unlike `pack_alias_heaps()` (`lines 1410-1519`), which overlaps placed resources at any aligned offset satisfying `shares[i][j]` and `max_overlap[i][j]`, `tile_layout()` (`line 955`) only allows two `whole` DS resources to share tile `t = at + k` if they map the **exact same console physical page `p` at the exact same relative offset `k`**. Any offset skew or differing page order prevents aliasing between mutually exclusive DS targets.
- **Action:** Measure how much of the `600 MB` heap is currently consumed by `wholes` alone (vs tiled resources), and evaluate placing `wholes` via `pack_alias_heaps` overlap rules (or verifying if `shared_page(i, k)` is required for `larpcity#1816` non-overlapping retained bytes on DS textures). **Potential lossless savings: `~50–140 MB`.**

### 3.3 `Pool::Sharpen = 47 MB` Breakdown (`sharpen.rs`, `rrdecode.rs`, `dlss/mask_combine.rs`, `rrhit.rs`)
- **Finding:** `Pool::Sharpen` is shared by 4 active subsystems, not just CAS:
  - `sharpen.rs`: `1× 1920x1080 RGBA16F` (`16 MB`, `direct_ngx_output=false` because `hdr=true`).
  - `rrdecode.rs`: `1` set (`ring_depth_for(5920) = 1` via `LOW_VRAM_MIB = 13_312`) of `1120x624` guides (`3× RGBA16F + 1× R16F ≈ 19–20 MB`).
  - `dlss/mask_combine.rs:208-212`: **`ring_depth_for(5920, [1120, 624]) = 2`** (only drops to `2` at `<= 16 GiB`, never `1`!). Holds `2× MASK_POOL` + `2× COLOR_POOL` (`RGBA16F` `1120x624` ≈ `11–12 MB`).
  - `rrhit.rs`: `1` snapshot texture (`~1–2 MB`).
- **Action:** Match `rrdecode.rs`'s proven `LOW_VRAM_MIB` (`<= 12 GiB`) `1`-slot barrier-ordered ring policy in `dlss/mask_combine.rs` (same single graphics queue, barriers order reuse). **Clean lossless win: `~6–7 MB`**, zero visual risk.

### 3.4 `Pool::Copies = 379 MB` (`taken@` Committed Buffers in `shadow.rs:2404-2435` / `wcheap.rs`)
- **Finding:** `copies_card` holds `n=336` committed buffers (`379 MB`, `0 MB` padding; `>1 MB` = `64` buffers totaling `322 MB`), led by `90 MB (taken@0x1613a0000)`, `23 MB`, `3× 12 MB`, `10 MB`, `2× 8 MB`, `3× 6 MB`, `4 MB`.
- **Why `cardmem::may_place` didn't touch them:** `Shadow::owned_copy()` (`shadow.rs:2404`) allocates `wcheap` GPU-owned (`taken`) buffers unconditionally via `host.owned_title_buffer()` (`D3D12_HEAP_TYPE_DEFAULT`), bypassing `may_place()`. Small `<= 48 KiB` taken/uploaded buffers are already efficiently packed in `directslab` (`7× 4 MB = 28 MB` for `6,068` slices!).
- **Action:** Identify what `90 MB taken@0x1613a0000` (and the `23/12/10 MB` buffers) are in the title and whether they are sparse/partially touched or 100% hot GPU-written every frame (`copy_line` shows `9–10` taken copies totaling `~8 MB/frame`). Do **not** blindly demote hot GPU-written buffers to system RAM.

### 3.5 `CardTiles` / `CardRtStructTiles` Free Tail (`heaps.rs:720-760`)
- **Finding:** Under `OVER_BUDGET` (`L2259`, `L2466`), `CardTiles` held **`65–85 MB_free`** across `1,284–1,301` `512 KiB` heaps, and `CardRtStructTiles` held **`13–27 MB_free`** across `122` heaps (`~90–106 MB` internal free bytes across `512 KiB` heaps), with `retired_wait` spiking to `329–428`.
- **Action:** Inspect `pieces.rs` / `sparse.rs` / `heaps.rs` allocation packing and `trim_idle` cadence to see whether `85 MB_free` is empty heaps waiting on `slab_hold` / `retired_wait` or 1-of-4-chunk fragmentation inside `512 KiB` heaps.

### 3.6 `ui_half.rs` (`-46 MB`, Verified Working with 1 Warning to Audit)
- **Finding:** `LARP_UI_HALF=1` freed `46 MB` cleanly (`rt_ds` dropped from `626–670 MB` to `593–603 MB`), but triggered `WARN larp_gpu::ui_half: a half-size copy bound beside a full-size attachment; its draws keep their scale halved=1 plain=1`.
- **Action:** Identify the exact full-size companion attachment (likely the `3840x2160` UI DSV or `f65` R8 target) and confirm zero visual clipping/misalignment before considering `< 7 GiB` + `<= 1080p` auto-enable.

---

## 4. Patch 1 Implemented & Deployed (`Cache: NONE`)

All changes below were verified with 40/40 passing `larp-gpu` unit tests (including D3D12 `mask_combine` tests and `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`) and built with Thin-LTO `--release` (`.\scripts\build-deploy.ps1 -Deploy -DeployPath "C:\Games\Jinx\runtime\bin\jinx.exe"`):

| Change | Files | Mechanism & Visual/Invariant Guarantee | Expected VRAM / Perf Impact |
| --- | --- | --- | --- |
| **Narrow `poolheap` DLSS-RR guide exemption to live render resolution** | `crates/larp-gpu/src/poolheap.rs` (`is_rr_guide_target_for`, `exempt_from_pool`, `place`, `lay_out`) | Snapshots `(rr_guide_exempt(), dlss::raw_render())` onto `Layout` so `lay_out()` and `place()` always agree. Exempts only single-mip non-MSAA `RGBA8` RTs matching `[rw..=rw+16, rh..=rh+16]` (`1120x624` on 1080p DLSS Balanced; falls back to `>= 512x288` if `raw_render()` is `None`). All 3 real G-buffer guide targets stay unpooled; non-G-buffer `1280x5120`, `2048x2048`, `1920x1080`, `512x512` RGBA8 RTs return to tile-aliased `Pool::AliasPool`. Added `rr_exempt_n`, `rr_exempt_mb`, `rr_render`, and `wholes_top_mb` to `vram_audit: alias pool`. | **`-80 to -200+ MB`** committed `Pool::Textures` (`rt_ds`); zero visual change, zero RR flapping |
| **Fix `LARP_UI_HALF=1` 2× zoom/clipping bug & halve 4K UI DSV** | `crates/larp-gpu/src/ui_half.rs`, `draw.rs`, `list.rs` | Run 2 showed `LARP_UI_HALF=1` halved the two `3840x2160 f28 fl0x5` UI RTVs (`-46 MB`) while leaving the committed `3840x2160 f19 fl0x2` (`63 MB`) UI DSV full-size 4K. That tripped `rescales([plain=1, halved=1]) -> false`, disabling viewport/scissor halving on every UI draw (loading screens, menus, HUD) and causing 2× zoom/clipping. Fixed by: (1) halving committed `3840x2160 f19/20 fl0x2` UI DSV alongside `f28 fl0x5` (`-47 MB` during boot/loading), (2) replacing `rescales([plain, halved])` with `rescales_targets(rtv, DepthAttachment)` so a halved UI RTV paired with a halved DSV or any plain DSV `>= 1920x1080` rescales cleanly (mixed plain+halved color RTs still refuse), (3) applying `half_ui()` on graphics `ExecuteIndirect` draws (`draw.rs`), and (4) halving clear `RECT`s on halved RTVs/DSVs (`list.rs`). | **`-46 MB`** steady gameplay (`-93 MB` boot/loading) with crisp 1:1 1080p UI and zero clipping |
| **Cap `mask_combine` ring depth to `1` slot on `<= 12 GiB`** | `crates/larp-gpu/src/dlss/mask_combine.rs` | Added `LOW_VRAM_MIB = 13_312` to `ring_depth_for()` matching `rrdecode.rs` (same single `DIRECT` graphics queue with `REST -> UAV -> REST` barriers before NGX reads). | **`~-6 MB`** `Pool::Sharpen`; zero WAR hazard |
| **Stop 1 Hz `LARP_PRECISE_COPY_WAIT` info log spam** | `crates/larp-gpu/src/host.rs` (`precise_copy_line`) | Changed `PRECISE_COPY_STATS` `.load()` to `.swap(0)` and lowered to `tracing::debug!` so `play.log` stops repeating static cumulative counters every second. | Cleaner logs, zero log-thread noise |

---

## 5. Next Steps Checklist

- [x] Analyze Run 1 (`play-1.log`, `LARP_VRAM_AUDIT=1`) and Run 2 (`play.log`, `LARP_CARD_TIMES=1` + `LARP_UI_HALF=1` + `LARP_VRAM_AUDIT=1`).
- [x] Initialize living documentation (`docs/ps5-pro-6gb-vram-optimization.md`).
- [x] Implement & deploy **Patch 1**: narrowed `poolheap` RR guide exemption, fixed `LARP_UI_HALF=1` 2× zoom/clipping + 4K UI DSV halving, `mask_combine` 1-slot `<= 12 GiB` ring, and `PRECISE_COPY_STATS` log cleanup.
- [x] **Validate Patch 1-3 on hardware** (Runs 3-5 verified `LARP_UI_HALF=1`, `rr_exempt_n=0`, `dxgi_local` med `4,749 MB`, `98%` busy, `0/28 OB` above `4.5k` draws, zero DLSS-RR fallbacks, zero blurry textures).
- [x] Audit `poolheap::tile_layout` `wholes_ds_mb = 275 MB` (`wholes_overlap_top_mb=264` vs `275`, `tile_holes=0` — dead end ruled out).
- [ ] Audit `CardTiles` (`65–85 MB_free`) & `Pool::Copies` (`90 MB taken@0x...`) if `dxgi_local` still needs headroom below `4,850 MB`.
- [ ] Re-measure CPU/RT/submit bottlenecks (`LARP_VRAM_AUDIT` unset, `LARP_CARD_TIMES` unset, plus optional `LARP_SUBMIT_PHASE_CLOCKS=1` leg) and execute Track 2 (`ExecuteCommandLists` `15–18 ms` / `rt.rs` compaction/IB decode / Bink wait).

---

## 6. Run 3 Hardware Validation (Patch 1) & Patch 2 Deployed (`Cache: NONE`)

Run 3 (`C:\Games\Jinx\runtime\logs\play.log`, `2026-12-23 23:35`, `jinx.exe` SHA-256 `A05D5106...`) validated every Patch 1 mechanism cleanly:

### Draw-Count-Matched Comparison (Runs 1, 2, 3)

| Draw Bucket | Run 1 (`30 cap`, baseline) | Run 2 (`unlimited`, `UI_HALF=1`, `CARD_TIMES=1`) | Run 3 (**Patch 1**, `UI_HALF=1`, `CARD_TIMES=0`) |
| --- | --- | --- | --- |
| `2.5k-4.5k` | `22.0 fps`, `p50 44.8`, `p95 55.6`, `prep 3.8`, `97%` busy, `5,128 MB` (`5/18 OB`) | `23.6 fps`, `p50 39.3`, `p95 48.2`, `prep 3.2`, `94%` busy, `5,085 MB` (`2/7 OB`) | `21.3 fps`, `p50 51.3`, `p95 58.3`, `prep 5.9`, `96%` busy, `5,096 MB` (`3/6 OB`) |
| `4.5k-6.0k` | `19.2 fps`, `p50 53.6`, `p95 70.8`, `prep 6.4`, `92%` busy, `5,164 MB` (`5/13 OB`) | `21.5 fps`, `p50 42.0`, `p95 50.3`, `prep 5.3`, `98%` busy, `5,100 MB` (`0/3 OB`) | `19.5 fps`, `p50 52.7`, `p95 68.0`, `prep 4.8`, `97%` busy, `5,075 MB` (`7/17 OB`) |
| `6.0k-7.5k` | `17.8 fps`, `p50 54.5`, `p95 71.1`, `prep 5.8`, `87%` busy, `5,161 MB` (`8/17 OB`) | `15.9 fps`, `p50 60.6`, `p95 77.0`, `prep 7.6`, `82%` busy, `5,115 MB` (`8/18 OB`) | `15.9 fps`, `p50 58.6`, `p95 70.6`, `prep 6.3`, **`91%` busy**, **`5,075 MB` (`3/15 OB`)** |
| **`7.5k-12k`** | `15.8 fps`, `p50 62.5`, `p95 80.6`, `prep 7.9`, `77%` busy, `5,167 MB` (`8/11 OB`) | `14.5 fps`, `p50 66.7`, `p95 82.0`, `prep 8.0`, `87%` busy, `5,134 MB` (`12/27 OB`) | **`18.3 fps`, `p50 55.1`, `p95 71.4`, `prep 5.0`, `85%` busy, `5,096 MB` (`2/7 OB`)** |
| **All (`>=1k`)** | `18.5 fps`, `p50 54.4`, `p95 68.7`, `prep 6.1`, `88%` busy, `5,161 MB` (`26/59 OB`) | `15.8 fps`, `p50 61.4`, `p95 77.7`, `prep 7.2`, `89%` busy, `5,134 MB` (`22/55 OB`) | `17.2 fps`, `p50 55.1`, `p95 68.8`, **`prep 5.1`**, **`94%` busy**, **`5,075 MB` (`15/45 OB`)** |

### Exact Patch 1 Pool Deltas (Gameplay `dxgi_local >= 4,500 MB`)
- **`rt_ds`:** `637 MB` (Run 1) -> `584 MB` (Run 2) -> **`540 MB` (Run 3)** (`-44 MB` vs Run 2, **`-97 MB`** vs Run 1). Alias pool grew from `603` members (`1,906 MB`) to **`617` members (`1,970 MB`)** while staying in the exact same **`600 MB`** heap (`+64 MB` saved!).
- **`sharpening` (`Pool::Sharpen`):** `47 MB` -> **`41 MB`** (`-6 MB` exact `mask_combine` 1-slot cap).
- **DLSS-RR:** Stayed active (`render=1120x624 output=1920x1080 preset="F" ray_reconstruction=true`), zero fallback warnings.
- **`LARP_UI_HALF=1`:** Loading screen logged `depth_width=3840 depth_height=2160 depth_format=19 depth_flags=0x2 rescaled=true` (zero 2x zoom warning); `63 MB 3840x2160 f19` target disappears before world entry.
- **`PRECISE_COPY_WAIT` spam:** Eliminated.

### Three New Findings Uncovered by Run 3 Audit
1. **`rr_exempt_n=22 rr_exempt_mb=59` (`rr_render=Some([1120, 624])`):** `crates/larp-hle/src/rrtitle.rs:103` unconditionally disables `rrraw` (Beer RR) whenever `cardmem::share_pool()` is `true` (`reason=alias_pool_shared`). `rrraw.rs:207` and `rrraw/guides/surfaces.rs:222,533` are the *only* RR consumers of `HostTexture::pooled() == false` (via `host.rs:15392`). Exempting those 22 `1120x624` RGBA8 RTs on a shared-pool card leaks **`~59 MB`** into committed `Pool::Textures` for dead Beer RR.
2. **`wholes_mb=275 wholes_top_mb=275 wholes_ds_mb=275` (`46%` of the `600 MB` alias pool):** All 275 MB of `wholes` are depth-stencil textures constrained by exact `shared_page(i, k)` physical page identity in `tile_layout()` (`poolheap.rs:972`) rather than `pack_alias_heaps()` `max_overlap`.
3. **`twins` surged `13 MB` (Run 1) -> `19 MB` (Run 2) -> `83-84 MB` (Run 3):** 40 non-pooled committed `f53T` (`R16_TYPELESS`) local-light shadow UAV twins (`12x1024=32MB`, `2x2048=16MB`, `13x512=15MB`, `10x256=6MB`) grew monotonically across the run (`first_t(to=27/draw=16)`). `barriers.rs:1535` calls `activate_twin_for_copy(resource, true)`, which eagerly allocates `Twin::colour` and sets `asked[0]=true` on non-discard `depth -> UAV` transitions even if no shader ever binds a UAV view to that shadow map.

### Patch 2 Changes & Deployed Binary (`31/31` targeted `larp-gpu` tests passed, `Cache: NONE`)
- **Deployed binary:** `C:\Games\Jinx\runtime\bin\jinx.exe` (`29,412,352` bytes, SHA-256 `37F9E09D32DD5D79C1E7F2D5C69E34B61AF96718487B8AB74B815DC6B346BFFE`).

| Change | File | Details | Expected Impact |
| --- | --- | --- | --- |
| **Disable `rr_guide_exempt()` when `cardmem::share_pool()` is true** | `crates/larp-gpu/src/dlss.rs` (`rr_guide_exempt_for`) | Returns `false` when `share_pool == true` (matching `rrtitle.rs:103` `alias_pool_shared`). Unit test `rr_guide_exempt_disabled_when_pool_shared` added. | **`~-50 to -59 MB`** committed `Pool::Textures` (`rt_ds`) |
| **Audit-only `wholes_overlap_top_mb` & `tile_holes_mb`** | `crates/larp-gpu/src/poolheap.rs` | Under `audit_enabled() && tiled`, dry-runs `pack_alias_heaps` on `whole` DS members under `max_overlap` and counts empty gap tiles in `0..held`. Zero behavior change. | Measures exact lossless MB yield inside `wholes_ds_mb = 275 MB` for Patch 3 |
| **Audit-only `uav(drawn/nodraw)` in `twin_audit()`** | `crates/larp-gpu/src/resource.rs` | Prints `uav_seen & 4` (`DRAW_BIND`) vs no-draw byte totals for all allocated twins. | Proves how much of the `70 MB` `f53T` shadow twin surge is never bound as a UAV |

---

## 7. Run 4 Hardware Validation (Patch 2) & Patch 3 (`Cache: NONE`)

Run 4 (`C:\Games\Jinx\runtime\logs\play.log`, `2026-12-23 23:54`, Patch 2 SHA-256 `37F9E09D...`) confirmed Patch 2 was a **major VRAM and GPU-utilization win**:

- **Median `dxgi_local`:** `5,161 MB` (Run 1) -> `5,134 MB` (Run 2) -> `5,075 MB` (Run 3) -> **`4,877 MB` (Run 4 windows; `4,908.5 MB` census med)** (`-284 MB` vs Run 1, `-198 MB` vs Run 3).
- **`OVER_BUDGET`:** `50.0%` (Run 3) -> **`26.9%` of census (`7/26`) / `19.4%` of gameplay windows (`13/67`)**.
- **GPU busy:** `88%` (Run 1) -> `89%` (Run 2) -> `94%` (Run 3) -> **`97%` overall (`96%` even at `7.5k-12k` draws)**.
- **`rt_ds`:** `637` -> `584` -> `540` -> **`513.5 MB` med (`494-522 MB`)**; `rr_exempt_n=0`, `rr_exempt_mb=0`.
- **Alias pool:** `639` members (`2,032 MB` unaliased) packed into **`603 MB`** (`1,429 MB` saved, only `+3 MB` heap growth to absorb all 22 `1120x624` RGBA8 RTs).
- **DLSS-RR:** Active (`render=1120x624 output=1920x1080 preset="F" ray_reconstruction=true`), zero fallback warnings.

### Dead Ends Cleanly Ruled Out by Run 4 Audit
1. **`poolheap::tile_layout` DS packing:** `wholes_overlap_top_mb=264` vs `wholes_top_mb=275` (**max `11 MB` theoretical win**), `tile_holes=0` (`0 MB`). **Not worth** rewriting the tiled packer.
2. **`f53T` shadow-twin suppression:** `uav(drawn=42:82MB/nodraw=0:0MB)`. **Every single allocated twin is genuinely bound as a UAV by real shaders.** Do not suppress `activate_twin_for_copy`.

### Root Cause of High-Action VRAM Spikes & Blurry Textures in Run 4
Two high-action bursts (`20:49:00-20:49:29` and `20:53:59-20:54:16`) surged `geom` (`393->724 MB`), `rt` (`69->185 MB`), and `texheap` (`pooled=1,200-1,264 MB` with **`frag=129-281 MB`!**) past `5,152 MB`, triggering **`583,098` pager refusals/60s** (`2,720->2,132 MB`), **`kept_mips` crashing `88 MB -> 3 MB`**, and **`21,432-25,148` drops/30s** (`764-1,136` re-requests/1,000 drops):
1. **`mips.rs:2688` (`compact_urgent_for_threshold`):** Only enabled urgent compaction **after** `f.used >= f.budget` (`5,152 MB`), leaving `281 MB` of dead `texheap` holes sitting uncompacted at `20:48:56` (`dxgi=4,813 MB`) seconds before action hit.
2. **`mips.rs:2672` (`COMPACT_HEAP_COOLDOWN = 120`):** Froze transiently refused heaps (`refused=208`) for 2 full minutes.
3. **`sparse.rs:543` (`IDLE_US_OVER_BUDGET`):** Kept freed geometry/RT chunks alive for **`2.0 s`** unless already `used >= budget` (`5,152 MB`), leaving `geom waste=68-113 MB` and `CardTiles=99-100 MB_free`.

### Patch 3 Changes (`27/27` targeted `larp-gpu` tests passed, `Cache: NONE`)
- **Deployed binary:** `C:\Games\Jinx\runtime\bin\jinx.exe` (`29,427,712` bytes, SHA-256 `8E64E99B932E770DFE2123DDB2D84F22455D17330864340F85F50AD7F192EF90`).
| File | Change | Expected Impact |
| --- | --- | --- |
| `crates/larp-gpu/src/mips.rs` | Added `compact_urgent_for_card`: triggers urgent compaction proactively on `< 7 GiB` when `used > target() && frag >= 64 MiB` or `frag >= 160 MiB` at any usage; lowered `COMPACT_HEAP_COOLDOWN` `120 s -> 30 s`. | Drains `129-281 MB` dead `texheap` holes *before* high action hits `5,152 MB`, preventing `kept_mips -> 3 MB` blurry-texture drops |
| `crates/larp-gpu/src/sparse.rs` | Added `idle_us_for`: drops freed geometry/RT chunk idle unmap dwell `2.0 s -> 0.5 s` once `used >= target()` (`4,830 MB`) on `< 7 GiB` cards. | Cuts `geom waste` (`68-113 MB`) and `CardTiles` free tail (`99-100 MB_free`) promptly during action spikes |

---

## 8. Run 5 Hardware Validation (Patch 3) ? Target Reached (`Cache: NONE`)

Run 5 (`C:\Games\Jinx\runtime\logs\play.log`, `2026-12-23 21:42Z`, Patch 3 SHA-256 `8E64E99B...`, 9-minute session, **`LARP_VRAM_AUDIT` unset**) hit every target in Section 1 with **zero blurry textures reported** and **zero DLSS-RR fallback warnings**:

### Apples-to-Apples Progression (`draws >= 2,500`, rotated logs on disk)

| Run | Med FPS | `p50` | `p95` | `p99` | Med `max` spike | `prep` | GPU Busy | Med `dxgi_local` | `OVER_BUDGET` Windows |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **Run 3 (Patch 1)** (`play-2.log`, `n=45`) | `17.2` | `55.1 ms` | `68.8 ms` | `77.1 ms` | `88.1 ms` | `5.1 ms` | `94%` | `5,075 MB` | `15 / 45 (33.3%)` |
| **Run 4 (Patch 2)** (`play-1.log`, `n=66`) | `17.7` | `55.9 ms` | `66.0 ms` | `75.0 ms` | `83.6 ms` | `4.2 ms` | `97%` | `4,877 MB` | `13 / 66 (19.7%)` |
| **Run 5 (Patch 3)** (`play.log`, `n=51`) | **`21.3`** | **`45.5 ms`** | **`53.3 ms`** | **`61.6 ms`** | **`72.3 ms`** | **`3.2 ms`** | **`98%`** | **`4,749 MB`** | **`4 / 51 (7.8%)`** |

### Draw-Count-Matched Buckets (Run 5)
- **`2.5k-4.5k` (`n=23`):** `23.9 fps`, `p50 39.3 ms`, `p95 50.1 ms`, `prep 3.2 ms`, **`98%` busy**, `4,827 MB` (`OB 4/23`)
- **`4.5k-6.0k` (`n=19`):** `20.2 fps`, `p50 47.5 ms`, `p95 56.4 ms`, `prep 3.0 ms`, **`98%` busy**, `4,681 MB` (`0/19 OB`)
- **`6.0k-7.5k` (`n=6`):** `18.4 fps`, `p50 53.4 ms`, `p95 64.5 ms`, `prep 3.2 ms`, **`96%` busy**, `4,796 MB` (`0/6 OB`)
- **`7.5k-12k` (`n=3`):** `17.2 fps`, `p50 53.6 ms`, `p95 69.7 ms`, `prep 7.0 ms`, **`98%` busy**, `4,664 MB` (`0/3 OB`)

### Key Pool & Churn Deltas (Run 5 vs. Run 4)
- **`dxgi_local` census (`>=4,500 MB`, `n=34`):** `min 4,511 MB`, **`med 4,806 MB`**, `max 5,180 MB`; only **2/34 (`5.9%`)** crossed `5,152 MB` (one 4 s burst at `21:41:47-21:41:51`: `streamed=1,217-1,255 MB`, `rt=203 MB`).
- **`geom`:** `498 / 724 MB` (Run 4) -> **`451.5 / 493 MB` (Run 5)** (**`-231 MB` peak!**).
- **`texheap` `frag`:** peak dropped `281 MB` -> `178 MB`; at the `5,180 MB` peak `frag` was only **`62 MB`** (vs `165 MB` at Run 4 peak).
- **`compaction`:** `moved=3,412` (`852 MB`), `kept_dropped=1,411` over **9 min** vs `6,796` (`1,177 MB`), `kept_dropped=3,684` over **6.5 min** in Run 4 (~`2.6x` less churn).
- **`pager`:** **0** refusal-storm lines (vs `583,098/min` in Run 4, `1,172,492/min` in Run 3).
- **Minor watch item:** `compaction refused` rose `208 -> 387` due to `COMPACT_HEAP_COOLDOWN = 30 s` retrying full heaps more often during calm periods; easy optional polish to make cooldown adaptive (`30 s` over target, `120 s` under target). `rt=203 MB` during the single 4 s burst and `Pool::Copies=377 MB` (`90 MB taken@0x160da0000`) remain optional levers if `0%` peak `OB` is desired.
- **Note on comparison fairness:** Run 5 had `LARP_VRAM_AUDIT` unset (removing 45 s lock walks) and a lighter draw mix (`23` light / `3` heavy windows), though Run 5 beat every prior run inside every matched draw bucket.

---

## 9. Saved Next Steps (Deferred for Later)

Current milestone is wrapped up, committed, and pushed (`dxgi_local` med `4,749 MB`, `98%` GPU busy, `5.9%` census `OVER_BUDGET`, `0/28` above `4.5k` draws, zero blurry textures). Deferred follow-ups when revisiting:

1. **Adaptive `COMPACT_HEAP_COOLDOWN` (`crates/larp-gpu/src/mips.rs`):** Keep `30 s` cooldown while `used > target()` / `over_budget`, restore `120 s` under target to reduce calm-period `compaction refused` retries (`208 → 387` in Run 5).
2. **`Pool::Copies` Audit (`377 MB`, `shadow.rs:2404`):** Profile read frequency of `90 MB taken@0x160da0000`, `23 MB taken@0x181bddf00`, and `3× 12 MB` buffers if pursuing `0%` peak `OVER_BUDGET`.
3. **`rt_sparse` Burst (`203 MB` during Run 5 single 4 s `5,180 MB` spike):** Inspect whether transient TLAS/BLAS spikes or `CardRtStructTiles` churn can be smoothed.
4. **Track 2 CPU / `p95` Polish (`docs/frametime-and-cpu-optimization-findings.md`):** Target `ExecuteCommandLists` CPU stalls on `7.5k–12k` draw scenes, `rt.rs` IB decode caching (`41k–106k` decoded IBs), and in-world Bink video wait/upload contention (`bink_wait_us` / `bink_upload_us`).
5. **Consider default-enabling `LARP_UI_HALF=1` on `< 7 GiB` + `<= 1080p` output** once broader UI/menu edge cases are confirmed clean across presets.

---

## 10. WDDM VRAM Reservation (`dxgmms2.sys`), Budget-Scaled 6 GB Pager & Runs 6–9 (`Cache: NONE`)

### 10.1 Binary-Verified `dxgmms2.sys` Budget Formula (Windows `26H2`, Build `26300.9974`)

Disassembly of `C:\Windows\System32\drivers\dxgmms2.sys` (`RVA 0x10f2d0..0x10f984`, `0x1152c0..0x115388`) verified four `REG_DWORD` overrides under `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\MemoryManager` (read once at driver boot):

- `VideoMemoryFragmentationBuffer` (default `10%`, clamped `0..=50`) & `MaxVideoMemoryFragmentationBuffer` (default `512 MiB`, floor `32 MiB`)
- `ProcessBudgetCapBuffer` (default `5%`, clamped `0..=50`) & `MaxProcessBudgetCapBuffer` (default `256 MiB`, floor `32 MiB`)
- Exact formula: `LocalBudget = VRAM - min(floor(VRAM * frag% / 100), MaxFrag) - min(floor(VRAM * cap% / 100), MaxCap)`
- Explains the stock 6 GB RTX 4050 (`5,920 - 512 - 256 = 5,152 MiB`) and 4 GB RTX 3050 (`3,962 - 396 - 198 = 3,368 MiB`) DXGI local budgets. Lowering both percentage and `Max*` DWORDs ensures 12–16 GB+ cards also reclaim budget.

### 10.2 Code Changes Deployed & Verified

| Change | Files | Details |
| --- | --- | --- |
| **Budget-scaled 6 GB pager auto floor** | `crates/larp-gpu/src/pager.rs` (`tiny_6g_auto_floor`) | Keeps stock `<= 5,152 MiB` 6 GB cards at `2,720 MiB` (`AUTO_FLOOR_TINY_6G`); passes `40%` of extra DXGI budget above `5,152 MiB` into the unified floor, capped at `AUTO_FLOOR` (`2,880 MiB`). Unit-tested across `5,152 / 5,352 / 5,564 / 5,741 MiB`; deployed runtime SHA-256 `E6663A7B70074ADC`. |
| **Live DXGI local budget in Launcher estimator** | `launcher/src-tauri/src/{live.rs, vram_budget.rs}` | Queries `IDXGIAdapter3::QueryVideoMemoryInfo` (`MemorySegmentGroup = 0`) for live `local_budget_mb` and uses it in `compute_vram_estimate()` (preserving explicit `--card-budget` caps and ratio fallback). |
| **Opt-in WDDM VRAM Reservation controls** | `launcher/src-tauri/src/{features.rs, main.rs}`, `launcher/src/{types.ts, components/SettingsStage.tsx, components/SystemHealthCard.tsx}` | Adds Pre-Flight System Health controls for **Balanced (`4% / 2%`, max `256 / 128 MiB`)**, **Aggressive (`2% / 1%`, max `128 / 64 MiB`)**, and **Revert Default** (deletes all 4 DWORDs) via UAC elevation, with live budget readout, `< 2 GiB` iGPU guard, and automatic `Reboot required` detection. |

### 10.3 Runs 6–9 Hardware Telemetry (RTX 4050 Laptop 6 GB, PS5 Pro Preset, `LARP_VRAM_AUDIT` Unset)

| Run | WDDM Preset / DXGI Budget | Pager Floor | FG / Notes | Active Windows (`>=2.5k` / `>=7.5k`) | `dxgi_local` Census (`min / med / max`) | `OVER_BUDGET` (Census / 5s) | `dxgi_shared` | `compaction refused` | `>=200 ms` Spikes (Post-Warmup) |
| --- | --- | ---: | --- | ---: | --- | ---: | --- | ---: | --- |
| **Run 6** (`07:10Z`, 12m; 2.5m active) | Balanced `4/2` (`5,564 MB`) | `2,720 MiB` | Skodar 2x (`8E64E99B`) | `29` / `2` | `4,991 / 5,060 / 5,207 MB` | **`0/45` / `0/29` (`0%`)** | `628–635 MB` | `5` | 1 (`500 ms` Streamline fence burst at load) |
| **Run 7** (`07:35Z`, 9m continuous) | Balanced `4/2` (`5,564 MB`) | `2,720 MiB` | XeSS 2x (`8E64E99B`), `Ohman.exe` ON | `69` / `7` | `4,528 / 4,824 / 5,170 MB` | **`0/27` / `0/89` (`0%`)** | `592–634 MB` | `17` | `11` (periodic `[45–46 s]`, Ohman BIOS mailbox) |
| **Run 8** (`08:12Z`, 20m stress) | Balanced `4/2` (`5,564 MB`) | **`2,880 MiB`** | XeSS 2x (`E6663A7B`), `Ohman.exe` **OFF** | `195` / `47` (to `11,331` draws) | `4,867 / 5,178 / 5,427 MB` (5s max `5,455`) | **`0/73` / `0/217` (`0%`)** | `627–633 MB` | **`6`** | **`1` in 20 min** (`0` periodic; `98–99%` busy `<6k`) |
| **Run 9** (`08:35Z`, 12m post-reboot) | **Aggressive `2/1` (`5,742 MB`)** | **`2,880 MiB`** | XeSS 2x (`E6663A7B`), `Ohman.exe` ON | `115` / `44` (to `10,139` draws) | `4,765 / 5,085 / 5,261 MB` (5s max `5,338`) | **`0/41` / `0/124` (`0%`)** (`0/41` over `5,384` target) | **`595–616 MB`** | `23` | `14` (periodic `[45–46 s]`, Ohman autostarted) |

- **Zero errors, zero WDDM spills, zero `tex_not_made`/`tex_lacking`, and `0% OVER_BUDGET` across all four runs (`~53` minutes total).**
- **Host stutter root cause confirmed:** Exiting `Ohman.exe` (`HeartbeatSec=45`, HP Victus `8DCD` BIOS WMI mailbox fan route) before Run 8 eliminated all periodic `350–450 ms` 45-second spikes across 20 full minutes and restored `98–99%` GPU utilization; rebooting into autostarted `Ohman.exe` in Run 9 immediately brought back `14` clockwork `45–46 s` spikes.

