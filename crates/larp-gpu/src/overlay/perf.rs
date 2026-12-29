//! The performance HUD, anchored via [`super::panels`] (`top-left`, `top-right`, `bottom-left`,
//! `bottom-right`, or centered top/bottom for [`Size::Bar`]): five tiers cycled with F9
//! (`Off`, `Pill`, `Bar`, `Deck`, `Pro`). Shown from the start with `LARP_PERF_OVERLAY`
//! (`off`/`0`, `mini`/`small`/`pill`, `bar`/`strip`/`horizontal`, `1`/`medium`/`deck`,
//! `2`/`pro`/`full`/`diag`/`diagnostics`).
//!
//! Hidden, a present reads one atomic here (and, at most every 50 ms, F9/F12: [`poll_key`]).
//! Shown, each of the title's frames at the host's present notes its time ([`frame`]), and a single
//! unified sampler refreshes [`super::painted`] at 5 Hz (`Pill`) or 10 Hz (`Bar`/`Deck`/`Pro`)
//! from atomics, per-second engine figures ([`second`]), and system memory queries — zero locks on
//! the recording/submission path.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use super::painted::paint::BoundState;

/// The F9 HUD tier: off, pill, horizontal bar, corner deck, or pro diagnostics.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Off = 0,
    Pill = 1,
    Bar = 2,
    Deck = 3,
    Pro = 4,
}

impl Size {
    pub const COUNT: u32 = 5;

    pub fn of(n: u32) -> Size {
        match n % Self::COUNT {
            1 => Size::Pill,
            2 => Size::Bar,
            3 => Size::Deck,
            4 => Size::Pro,
            _ => Size::Off,
        }
    }
}

/// Presses of F9 so far (the tier is this modulo [`Size::COUNT`], [`Size::of`]), with the
/// environment's start tier; [`UNREAD`] until the environment was read.
static TOGGLES: AtomicU32 = AtomicU32::new(UNREAD);
const UNREAD: u32 = u32::MAX;

fn parse_size(raw: &str) -> Size {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => Size::Off,
        "mini" | "small" | "pill" => Size::Pill,
        "bar" | "strip" | "horizontal" => Size::Bar,
        "1" | "medium" | "deck" => Size::Deck,
        "2" | "pro" | "full" | "diag" | "diagnostics" => Size::Pro,
        _ => Size::Deck,
    }
}

/// [`TOGGLES`], read from the environment the first time.
fn toggles() -> u32 {
    let t = TOGGLES.load(Ordering::Acquire);
    if t != UNREAD {
        return t;
    }
    let start = parse_size(&std::env::var("LARP_PERF_OVERLAY").unwrap_or_default());
    let _ = TOGGLES.compare_exchange(UNREAD, start as u32, Ordering::AcqRel, Ordering::Acquire);
    TOGGLES.load(Ordering::Acquire)
}

/// The HUD tier now.
pub fn size() -> Size {
    Size::of(toggles())
}

/// Whether F9 is held, as last seen.
static HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// F9 seen held or not (by the title's input or by [`poll_key`]): a press shows the next tier.
pub fn key(held: bool) {
    if HELD.swap(held, Ordering::AcqRel) != held && held {
        toggle();
    }
}

/// F9/F12 read while the game's window has the focus, at most every [`POLL_EVERY_MS`]: the title
/// does not poll its input at every moment (at the start, while it loads), and a press then was
/// lost. (A press is held for longer than that, and the queries are system calls: not made at each
/// present.)
fn poll_key() {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = START.get_or_init(std::time::Instant::now).elapsed().as_millis() as u64 + 1;
    let last = LAST.load(Ordering::Relaxed);
    if last != 0 && now - last < POLL_EVERY_MS {
        return;
    }
    LAST.store(now, Ordering::Relaxed);
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    // SAFETY: plain queries of the foreground window and the key's state.
    let ours = unsafe {
        let window = GetForegroundWindow();
        !window.is_invalid() && GetWindowThreadProcessId(window, Some(&mut pid)) != 0 && pid == std::process::id()
    };
    if ours {
        // SAFETY: as above.
        key(unsafe { GetAsyncKeyState(0x78) } as u16 & 0x8000 != 0);
        // F12 (0x7B) toggles a 30-second timed benchmark capture cleanly from any screen.
        static F12_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let f12 = unsafe { GetAsyncKeyState(0x7B) } as u16 & 0x8000 != 0;
        if F12_HELD.swap(f12, Ordering::AcqRel) != f12 && f12 {
            super::bench::toggle(super::bench::DEFAULT_DURATION_SECS);
        }
    }
}

/// The time between two readings of F9 by [`poll_key`].
const POLL_EVERY_MS: u64 = 50;

/// Cycles to the next HUD tier: Pill -> Bar -> Deck -> Pro -> Off -> Pill.
pub fn toggle() {
    toggles();
    // Under the sampler's lock, so that a panel being made as it is hidden
    // is not shown after.
    let _sampler = sampler::lock();
    let now = Size::of(TOGGLES.fetch_add(1, Ordering::AcqRel).wrapping_add(1));
    if now == Size::Off {
        super::hide_corner();
    } else {
        super::trigger_corner_anim();
    }
    super::painted::sized(now);
}

/// Shows the HUD at `size` from now on (the settings menu): as F9 would after enough presses.
pub fn set_size(size: Size) {
    let t = toggles();
    let _sampler = sampler::lock();
    let ahead = (size as u32 + Size::COUNT - t % Size::COUNT) % Size::COUNT;
    if ahead == 0 {
        return;
    }
    TOGGLES.store(t + ahead, Ordering::Release);
    if size == Size::Off {
        super::hide_corner();
    } else {
        super::trigger_corner_anim();
    }
    super::painted::sized(size);
}

/// Sessions of the panel so far: one more each time it shows after being off, so that its history
/// starts anew then but not from tier to tier.
fn session(t: u32) -> u32 {
    t / Size::COUNT
}

/// Frame generation now: frames shown for each of the title's (0: off), its name, whether it is
/// AMD's (one added to each), and whether Streamline presents the generated frames (our presents
/// then count only the title's).
pub(super) fn generation() -> (u32, &'static str, bool, bool) {
    if crate::xefg::presents() {
        let shown = crate::xefg::shown_each();
        return if shown > 1 { (shown, "XeFG", false, true) } else { (0, "", false, true) };
    }
    if crate::dlssfg::running() == Some(crate::dlssfg::Generator::Skodar) {
        let shown = crate::skodar::shown_each();
        return if shown > 1 { (shown, "Skodar", false, true) } else { (0, "", false, true) };
    }
    if crate::slfg::live() {
        let n = crate::slfg::shown_per_frame();
        return if n > 1 { (n, "DLSS", false, true) } else { (0, "", false, true) };
    }
    match crate::dlssfg::running() {
        Some(g) => (
            crate::dlssfg::generated_each() + 1,
            g.name(),
            matches!(g, crate::dlssfg::Generator::Fsr | crate::dlssfg::Generator::Ditto),
            false,
        ),
        None => (0, "", false, false),
    }
}

/// Swap chain presents so far, on either path (the title's frames, and
/// frame generation's own with them).
static PRESENTS: AtomicU64 = AtomicU64::new(0);

/// A swap chain present was made.
pub(crate) fn presented() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// The frame line's figures of its last second, as `f32` bits (NaN before the first):
/// GPU busy %, copied MB/frame, draws/frame, CPU prep ms, GPU wait ms.
static BUSY: AtomicU32 = AtomicU32::new(u32::MAX);
static COPIED: AtomicU32 = AtomicU32::new(u32::MAX);
static DRAWS: AtomicU32 = AtomicU32::new(u32::MAX);
static PREP_MS: AtomicU32 = AtomicU32::new(u32::MAX);
static GPU_WAIT_MS: AtomicU32 = AtomicU32::new(u32::MAX);

/// The frame line's figures of the second just counted (`host`'s meter).
pub(crate) fn second(
    busy_percent: Option<f64>,
    copied_mb: f64,
    draws_per_frame: f64,
    prep_ms: f64,
    gpu_wait_ms: f64,
) {
    BUSY.store((busy_percent.unwrap_or(f64::NAN) as f32).to_bits(), Ordering::Relaxed);
    COPIED.store((copied_mb as f32).to_bits(), Ordering::Relaxed);
    DRAWS.store((draws_per_frame as f32).to_bits(), Ordering::Relaxed);
    PREP_MS.store((prep_ms as f32).to_bits(), Ordering::Relaxed);
    GPU_WAIT_MS.store((gpu_wait_ms as f32).to_bits(), Ordering::Relaxed);
}

/// Deterministic bottleneck classifier shared across all F9 HUD tiers.
pub fn classify_bound(
    vram: Option<(u64, u64, u64)>,
    shared_vram: Option<(u64, u64)>,
    gpu_busy_pct: Option<f32>,
    prep_ms: Option<f32>,
    gpu_wait_ms: Option<f32>,
    draws_per_frame: Option<f32>,
    fps: f32,
) -> BoundState {
    if let Some((used, target, budget)) = vram {
        let over_budget = budget > 0 && used > budget;
        let spilling_shared =
            used > target && shared_vram.is_some_and(|(sh, _)| sh >= (512 << 20));
        if over_budget || spilling_shared {
            return BoundState::VramSpill;
        }
    }
    if let Some(busy) = gpu_busy_pct.filter(|v| v.is_finite()) {
        let prep = prep_ms.filter(|v| v.is_finite()).unwrap_or(0.0);
        let wait = gpu_wait_ms.filter(|v| v.is_finite()).unwrap_or(0.0);
        if busy >= 88.0 || (busy >= 76.0 && wait > prep * 1.5) {
            return BoundState::GpuBound;
        }
        let draws = draws_per_frame.filter(|v| v.is_finite()).unwrap_or(0.0);
        if busy < 78.0 && (prep >= 5.5 || (draws >= 3500.0 && fps > 0.0 && fps < 55.0)) {
            return BoundState::CpuBound;
        }
    }
    BoundState::Healthy
}

pub(crate) use sampler::frame;

/// Frame times (ms) for the 1% low, 0.1% low, and longest frame. All F9
/// tiers use the mean duration of the slowest fraction of title frames.
pub(super) fn frame_lows(times: impl ExactSizeIterator<Item = f32>) -> Option<[f32; 3]> {
    let count = times.len();
    if count < 100 {
        return None;
    }
    let mut samples: Vec<_> = times.collect();
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let descending = |a: &f32, b: &f32| b.total_cmp(a);
    samples.select_nth_unstable_by(one - 1, descending);
    let tail = &mut samples[..one];
    tail.sort_unstable_by(descending);
    Some([tail.iter().sum::<f32>() / one as f32, tail[..tenth].iter().sum::<f32>() / tenth as f32, tail[0]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_lows_match_the_sorted_tail_across_cutoffs_and_ties() {
        for n in [0usize, 99, 100, 101, 200, 999, 1000, 1001, 3600] {
            let mut times: Vec<_> = (0..n).map(|i| (i * 37 % 53 + 5) as f32).collect();
            let got = frame_lows(times.iter().copied());
            if n < 100 {
                assert_eq!(got, None);
                continue;
            }
            times.sort_by(|a, b| b.total_cmp(a));
            let mean = |k: usize| times[..k].iter().sum::<f32>() / k as f32;
            assert_eq!(got, Some([mean(n.div_ceil(100)), mean(n.div_ceil(1000)), times[0]]));
        }
    }

    #[test]
    fn size_cycles_five_tiers_and_parses_aliases() {
        assert_eq!(Size::COUNT, 5);
        assert_eq!(Size::of(0), Size::Off);
        assert_eq!(Size::of(1), Size::Pill);
        assert_eq!(Size::of(2), Size::Bar);
        assert_eq!(Size::of(3), Size::Deck);
        assert_eq!(Size::of(4), Size::Pro);
        assert_eq!(Size::of(5), Size::Off);
        assert_eq!(session(0), 0);
        assert_eq!(session(4), 0);
        assert_eq!(session(5), 1);

        for raw in ["", "0", "off", "OFF"] {
            assert_eq!(parse_size(raw), Size::Off, "{raw}");
        }
        for raw in ["mini", "small", "pill"] {
            assert_eq!(parse_size(raw), Size::Pill, "{raw}");
        }
        for raw in ["bar", "strip", "horizontal"] {
            assert_eq!(parse_size(raw), Size::Bar, "{raw}");
        }
        for raw in ["1", "medium", "deck"] {
            assert_eq!(parse_size(raw), Size::Deck, "{raw}");
        }
        for raw in ["2", "pro", "full", "diag", "diagnostics"] {
            assert_eq!(parse_size(raw), Size::Pro, "{raw}");
        }
    }

    #[test]
    fn classify_bound_covers_all_four_states() {
        // VramSpill: over budget takes precedence over GPU/CPU load.
        assert_eq!(
            classify_bound(Some((5200 << 20, 4830 << 20, 5152 << 20)), None, Some(99.0), Some(1.0), Some(15.0), Some(5000.0), 30.0),
            BoundState::VramSpill
        );
        // VramSpill: over target with >= 512 MiB shared sysmem.
        assert_eq!(
            classify_bound(
                Some((4900 << 20, 4830 << 20, 5152 << 20)),
                Some((512 << 20, 4096 << 20)),
                Some(50.0),
                Some(2.0),
                Some(2.0),
                Some(1000.0),
                60.0
            ),
            BoundState::VramSpill
        );
        // Healthy when over target only if shared spill < 512 MiB and load is moderate.
        assert_eq!(
            classify_bound(
                Some((4900 << 20, 4830 << 20, 5152 << 20)),
                Some((256 << 20, 4096 << 20)),
                Some(60.0),
                Some(2.0),
                Some(2.0),
                Some(1000.0),
                60.0
            ),
            BoundState::Healthy
        );
        // GpuBound: busy >= 88%.
        assert_eq!(
            classify_bound(None, None, Some(88.0), Some(3.0), Some(10.0), Some(2000.0), 50.0),
            BoundState::GpuBound
        );
        // GpuBound: busy >= 76% and gpu_wait_ms > prep_ms * 1.5.
        assert_eq!(
            classify_bound(None, None, Some(78.0), Some(4.0), Some(6.5), Some(2000.0), 50.0),
            BoundState::GpuBound
        );
        // CpuBound: busy < 78% and prep_ms >= 5.5.
        assert_eq!(
            classify_bound(None, None, Some(70.0), Some(5.5), Some(2.0), Some(2000.0), 50.0),
            BoundState::CpuBound
        );
        // CpuBound: busy < 78% and high draws at < 55 fps.
        assert_eq!(
            classify_bound(None, None, Some(65.0), Some(3.0), Some(2.0), Some(3600.0), 48.0),
            BoundState::CpuBound
        );
        // Healthy: smooth frame-capped or missing telemetry.
        assert_eq!(
            classify_bound(None, None, Some(62.0), Some(2.5), Some(2.0), Some(1500.0), 60.0),
            BoundState::Healthy
        );
        assert_eq!(
            classify_bound(None, None, None, None, None, None, 0.0),
            BoundState::Healthy
        );
    }
}

mod sampler {
    use std::collections::VecDeque;
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use crate::hostmem::{Place, Pool};

    use super::super::painted::paint::HudSnapshot;
    use super::{AtomicU32, BUSY, COPIED, DRAWS, GPU_WAIT_MS, Ordering, PREP_MS, PRESENTS, Size, TOGGLES, session, toggles};

    /// Maximum recent frame times held for the sparkline curve.
    const SPARKLINE_CAP: usize = 120;
    /// Refresh cadence: 5 Hz for Pill, 10 Hz for Bar / Deck / Pro.
    const REFRESH_PILL: Duration = Duration::from_millis(200);
    const REFRESH_RICH: Duration = Duration::from_millis(100);
    /// Rolling window for smoothed FPS and frame time digits.
    const RATE_OVER_MS: f32 = 1000.0;
    /// Rolling window for 1% low, 0.1% low, longest frame, and hitch count.
    const LOWS_OVER_MS: f32 = 60_000.0;
    /// Number of present-count samples kept to cover ~1 s at 10 Hz.
    const PRESENT_SAMPLES: usize = 12;
    /// Minimum bytes a pool holds to appear in the VRAM legend.
    const ROW_LEAST: u64 = 64 << 20;

    /// Unified telemetry state shared across all active F9 HUD tiers.
    pub(super) struct Sampler {
        /// The [`session`] it was started in: shown again after `Off`, it starts anew.
        session: u32,
        last: Instant,
        /// Recent frame times (ms), oldest first.
        times: VecDeque<f32>,
        /// Frame times of the last [`LOWS_OVER_MS`] ms, oldest first, and their sum.
        minute: VecDeque<f32>,
        minute_ms: f32,
        refreshed: Option<Instant>,
        last_mode: Option<Size>,
        last_theme_epoch: u64,
        last_panels_epoch: u64,
        /// Present counts at recent refreshes, oldest first.
        presents: VecDeque<(Instant, u64)>,
    }

    static SAMPLER: Mutex<Option<Sampler>> = Mutex::new(None);

    pub(super) fn lock() -> MutexGuard<'static, Option<Sampler>> {
        SAMPLER.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn refresh_interval(mode: Size) -> Duration {
        if mode == Size::Pill { REFRESH_PILL } else { REFRESH_RICH }
    }

    /// One of the title's frames reached the host's present (on either path).
    pub(crate) fn frame() {
        super::poll_key();
        if super::super::bench::is_recording() {
            static LAST_BENCH: Mutex<Option<Instant>> = Mutex::new(None);
            let now = Instant::now();
            let prev = LAST_BENCH.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
            if let Some(last) = prev {
                super::super::bench::record_frame(now.duration_since(last).as_secs_f32() * 1000.0);
            }
        }
        if Size::of(toggles()) == Size::Off {
            return;
        }
        let mut held = lock();
        let t = TOGGLES.load(Ordering::Acquire);
        let mode = Size::of(t);
        if mode == Size::Off {
            return;
        }
        let now = Instant::now();
        let cur_theme = super::super::theme::epoch();
        let cur_panels = super::super::panels::epoch();
        if held.as_ref().is_none_or(|s| s.session != session(t)) {
            *held = Some(Sampler {
                session: session(t),
                last: now,
                times: VecDeque::with_capacity(SPARKLINE_CAP + 1),
                minute: VecDeque::new(),
                minute_ms: 0.0,
                refreshed: None,
                last_mode: None,
                last_theme_epoch: cur_theme,
                last_panels_epoch: cur_panels,
                presents: VecDeque::with_capacity(PRESENT_SAMPLES + 1),
            });
        }
        let s = held.as_mut().expect("made above");
        if s.refreshed.is_some() {
            let ms = now.duration_since(s.last).as_secs_f32() * 1000.0;
            if ms > 0.0 {
                s.times.push_back(ms);
                while s.times.len() > SPARKLINE_CAP {
                    s.times.pop_front();
                }
                s.minute.push_back(ms);
                s.minute_ms += ms;
                while s.minute.len() > 1 && s.minute_ms - s.minute[0] >= LOWS_OVER_MS {
                    s.minute_ms -= s.minute.pop_front().unwrap_or(0.0);
                }
            }
        }
        s.last = now;
        let force = s.last_mode != Some(mode)
            || s.last_theme_epoch != cur_theme
            || s.last_panels_epoch != cur_panels;
        if !force && s.refreshed.is_some_and(|at| now.duration_since(at) < refresh_interval(mode)) {
            return;
        }
        s.refreshed = Some(now);
        s.last_mode = Some(mode);
        s.last_theme_epoch = cur_theme;
        s.last_panels_epoch = cur_panels;
        s.presents.push_back((now, PRESENTS.load(Ordering::Relaxed)));
        if s.presents.len() > PRESENT_SAMPLES {
            s.presents.pop_front();
        }
        let snap = s.snapshot(mode);
        super::super::painted::push(snap);
    }

    /// Muted-Carbon VRAM pool palette anchored to the active `UiTheme` accent.
    fn colour(pool: Pool) -> [u8; 3] {
        match pool {
            Pool::Streamed => super::super::theme::palette().accent,
            Pool::Textures => [148, 163, 184],
            Pool::Copies => [94, 158, 148],
            Pool::FedHeap => [186, 158, 112],
            Pool::Geometry => [138, 132, 178],
            Pool::RayTracing => [178, 118, 132],
            Pool::Bind => [96, 154, 168],
            Pool::FrameGen => [156, 128, 156],
            Pool::Sharpen => [108, 162, 136],
            Pool::Upload => [136, 148, 112],
            Pool::ReadBack => [156, 136, 118],
            Pool::Diagnostics => [124, 128, 144],
            Pool::AliasPool => [164, 168, 132],
        }
    }

    impl Sampler {
        fn snapshot(&self, mode: Size) -> HudSnapshot {
            let (mut n, mut sum) = (0u32, 0.0f32);
            for &ms in self.times.iter().rev() {
                if sum >= RATE_OVER_MS {
                    break;
                }
                (n, sum) = (n + 1, sum + ms);
            }
            let fps = if n > 0 && sum > 0.0 { n as f32 * 1000.0 / sum } else { 0.0 };
            let frame_ms = if n > 0 { sum / n as f32 } else { 0.0 };
            let (each, _, _, streamline) = super::generation();
            let screen_fps = if streamline {
                (each > 1 && n > 0).then(|| fps * each as f32)
            } else {
                match (self.presents.front(), self.presents.back()) {
                    (Some(&(t0, c0)), Some(&(t1, c1))) if each > 1 && t1 > t0 => {
                        Some(((c1 - c0) as f64 / t1.duration_since(t0).as_secs_f64()) as f32)
                    }
                    _ => None,
                }
            };
            let lows = super::frame_lows(self.minute.iter().copied());
            let load_opt = |at: &AtomicU32| {
                let v = f32::from_bits(at.load(Ordering::Relaxed));
                (!v.is_nan()).then_some(v)
            };
            let gpu_busy_pct = load_opt(&BUSY);
            let copied_mb_per_frame = load_opt(&COPIED);
            let draws_per_frame = load_opt(&DRAWS);
            let prep_ms = load_opt(&PREP_MS);
            let gpu_wait_ms = load_opt(&GPU_WAIT_MS);
            let vram_groups = crate::host::host_if_initialized().and_then(|h| h.video_memory_groups());
            let vram = vram_groups.map(|g| {
                let target = crate::cardmem::figures().map_or(g[0][0], |f| f.target());
                (g[0][1], target, g[0][0])
            });
            let mut pools: Vec<(String, u64, [u8; 3])> = crate::hostmem::now()
                .largest(Place::Card)
                .into_iter()
                .filter(|&(_, b)| b >= ROW_LEAST)
                .map(|(p, b)| (p.name().to_owned(), b, colour(p)))
                .collect();
            pools.sort_by_key(|&(_, b, _)| std::cmp::Reverse(b));
            let shared_vram = vram_groups
                .filter(|g| g[1][1] >= (1 << 29))
                .map(|g| (g[1][1], g[1][0]));
            let bound = super::classify_bound(
                vram,
                shared_vram,
                gpu_busy_pct,
                prep_ms,
                gpu_wait_ms,
                draws_per_frame,
                fps,
            );
            let [made, loaded, making, waiting] = crate::pipeline::host_counts();
            // Rolling 60-second stutter/hitch count (> 1.5x median frame time).
            let hitch_count = if self.minute.len() >= 10 {
                let mut msorted: Vec<f32> = self.minute.iter().copied().collect();
                msorted.sort_by(f32::total_cmp);
                let median = msorted[msorted.len() / 2].max(1.0);
                let thresh = median * 1.5;
                self.minute.iter().filter(|&&v| v > thresh).count() as u32
            } else {
                0
            };
            let hw = crate::nvapi::gpu_telemetry();
            HudSnapshot {
                mode,
                fps,
                screen_fps,
                frame_ms,
                low1_ms: lows.map(|[a, _, _]| a),
                low01_ms: lows.map(|[_, b, _]| b),
                longest_ms: lows.map(|[_, _, c]| c),
                counted: lows.is_some(),
                hitch_count,
                sparkline: self.times.iter().copied().collect(),
                upscaler_badge: crate::dlss::active_badge(),
                fg_badge: crate::dlssfg::active_badge(),
                vrs_badge: crate::host::vrs_badge(),
                framewarp_status: crate::framewarp::status(),
                gpu_busy_pct,
                copied_mb_per_frame,
                draws_per_frame,
                prep_ms,
                gpu_wait_ms,
                bound,
                gpu_temp_c: hw.and_then(|h| h.temp_c),
                gpu_power_w: hw.and_then(|h| h.power_w),
                gpu_clock_mhz: hw.and_then(|h| h.core_clock_mhz),
                mem_clock_mhz: hw.and_then(|h| h.mem_clock_mhz),
                commit_bytes: crate::host::private_bytes(),
                vram,
                pools,
                shared_vram,
                pipelines_ready: made + loaded,
                pipelines_compiling: (making, waiting.saturating_sub(making)),
                bench_status: super::super::bench::status(),
            }
        }
    }
}
