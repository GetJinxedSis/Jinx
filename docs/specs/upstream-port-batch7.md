# Spec: Upstream Port Batch 7 (`Cache: NONE`)

## 1. Goal & Non-Goals

### Goal
Port three high-value, zero-shader-rebuild (`Cache: NONE`) runtime I/O, frame-generation/power-control, and texture-filtering improvements from `recompdev/tequila` (v0.7.2) and `TrustNo1/Darner` (`base-next`) into Jinx (`HEAD` `02a853d`):
1. **Private Graphics-Heap & Open-Write View Fast Reads (`safecopy.rs` + `watch.rs`, default ON):** Eliminates Windows kernel `ReadProcessMemory` fallbacks when reading the title's private `MEM_WRITE_WATCH` graphics heap (`regions::in_graphics_heap`) or committed non-absent title view pages open for writing (`why == 4`), backed by a 4-entry per-thread `VirtualQuery` cache (`RUNS`) and `safecopy::Hold` for 1 MiB block-held sequential reads.
2. **Opt-In Movie Gate & Pause-Menu Idle Power Saver (`moviegate.rs` + `pauseidle.rs`, default OFF):**
   - `LARP_MOVIE_GATE=1` pauses Frame Generation (`slfg.rs`, `dlssfg.rs`) during full-screen Bink movies (`bink.rs`), guarded by a 250 ms `scene_upscaled` window so looping in-world TVs/screens never suppress FG (`Darner #1579/#1600`).
   - `LARP_PAUSE_IDLE_SECS=<n>` / `LARP_PAUSE_IDLE_FPS=<1..30>` paces presents (default `5 FPS`) and pauses FG when idle on the title's pause or shop menu (`mousehook.rs` probe + `gameinput.rs` instant input wake).
3. **Opt-In Texture LOD Bias (`mip_bias.rs`, `LARP_MIP_BIAS=auto|auto-soft|<float>`, default OFF):** Applies NVIDIA DLSS (`log2(render/display) - 1.0`), XeSS/soft (`log2(render/display)`), or fixed float mip LOD bias to mip-filtered samplers alongside `LARP_ANISO`, leaving point, comparison, reduction, and flat-LOD samplers untouched.

### Non-Goals
- Zero edits to `crates/larp-shader/`, `shaders/`, or shader cache keys (`Cache: NONE` enforced).
- Do not port `poolfresh.rs`, `host/preludes.rs`, `draw/watches.rs`, `heapfeed/direct.rs`, `dlss/sr_idle.rs`, `host/priority.rs`, or `refill.rs` — Jinx already covers all of them (`LARP_DISCARD_ZERO`, `LARP_WDDM_BATCH`, 3-tier `BTreeMap` watches, `LARP_REBAR_FED_HEAP`, single-slot DLSS feature, `placement::raised_frame_thread_priority`, and `CREATE[kind]` double-checked locking).

---

## 2. Slice Architecture & Ownership

### Slice 1 — Private Graphics-Heap & Open-Write View Fast Reads
- **Owners:** `crates/larp-gpu/src/watch.rs`, `crates/larp-gpu/src/safecopy.rs`
- **Design:**
  - `watch::read_only_why(at, len)` returns `4` when every block in `[first, last)` is in `g.protected` or `g.views` and none are in `g.absent` (committed non-absent title view memory open for writing, guaranteed never a thread stack guard page).
  - `safecopy.rs` caches up to 4 verified private `MEM_COMMIT | MEM_PRIVATE | PAGE_READWRITE` runs per thread in `RUNS` for addresses inside `regions::in_graphics_heap(at, end)` (`how::PRIVATE`), and accepts `why == 0 || why == 4` under `title_memory_reading_now`.
  - Adds `safecopy::Hold` (`1 MiB` block hold) with `around`, `covers`, and `read` for amortized sequential reads.

### Slice 2 — Movie Gate & Pause-Menu Idle Power Saver
- **Owners:** `crates/larp-gpu/src/moviegate.rs` *(new)*, `crates/larp-gpu/src/pauseidle.rs` *(new)*, `crates/larp-gpu/src/host.rs`, `crates/larp-gpu/src/slfg.rs`, `crates/larp-gpu/src/dlss.rs`, `crates/larp-gpu/src/queue.rs`, `crates/larp-hle/src/modules/bink.rs`, `crates/larp-hle/src/mousehook.rs`, `crates/larp-hle/src/modules/gameinput.rs`
- **Design:**
  - Both features are strictly opt-in (default OFF) with zero overhead when disabled.
  - `bink.rs` auto-enables `Mode::Observe` when `LARP_MOVIE_GATE=1` so Bink movie open/close/decode calls update the movie lease without skipping movies.
  - `mousehook.rs` exposes `is_pause_menu_open()` and registers it with `larp_gpu::pauseidle::set_probe` on title image install.

### Slice 3 — Opt-In Texture LOD Bias (`LARP_MIP_BIAS`)
- **Owners:** `crates/larp-gpu/src/mip_bias.rs` *(new)*, `crates/larp-gpu/src/sampler.rs`, `crates/larp-gpu/src/descriptor/host.rs`, `crates/larp-gpu/src/lib.rs`
- **Design:**
  - Supports `auto` (`log2(render_w / out_w) - 1.0`), `auto-soft` (`log2(render_w / out_w)`), and explicit floats clamped to `[-16.0, 16.0]`, applied in `sampler::console` and `descriptor::host` `View::Sampler` right before `aniso::adjust`.

---

## 3. Verification Criteria
1. Unit tests pass for `safecopy::tests`, `moviegate::tests`, `pauseidle::tests`, `mip_bias::tests`, `watch::`, `modules::bink::tests`, and mandatory `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`.
2. Thin-LTO release build `cargo build --release -p larp` (`DXC=C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe`) succeeds and deploys cleanly to `C:\Games\Jinx\runtime\bin\jinx.exe`.
3. `git status` confirms zero shader files modified (`Cache: NONE`).
