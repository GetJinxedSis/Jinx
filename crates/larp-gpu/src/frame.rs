//! Frame pacing: the title sets a frame interval and waits for each frame
//! to begin. Ours is a clock started by the first interval set, ticking
//! once per interval; the token is the frame number. Each event kind
//! (origin, vblank, flip) happens once per tick, so two waits for the same
//! kind never end on the same tick: the title polls the origin
//! with "token on time-out" (starting its next frame at once) and is paced
//! by a blocking wait for the flip before each present.
//!
//! shortcut: event offsets are ignored (every event is at the tick); tie
//! the clock to presentation if a title paces by them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use std::cell::RefCell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::object::{HRESULT, S_FALSE, S_OK, This};

/// Spin tail after a high-resolution waitable timer wakes: Windows high-res
/// waitable timers still exhibit ~0.3–0.6 ms wake jitter, so waking ~1.2 ms
/// early and spinning to the exact `Instant` achieves sub-50 us frame pacing
/// while sleeping ~93% of a 16.67 ms interval.
const SPIN_TAIL: Duration = Duration::from_micros(1_200);

/// Thread-local high-resolution waitable timer handle (`CreateWaitableTimerExW`
/// with `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION`, Windows 10 1803+). Falls back
/// to `None` on environments that refuse it so `sleep_precise` degrades cleanly
/// to `std::thread::sleep`.
struct HighResTimer(windows_sys::Win32::Foundation::HANDLE);

impl HighResTimer {
    fn open() -> Option<Self> {
        use windows_sys::Win32::System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, TIMER_ALL_ACCESS,
        };
        // SAFETY: creating an unnamed, auto-reset high-resolution waitable timer.
        let handle = unsafe {
            CreateWaitableTimerExW(
                std::ptr::null(),
                std::ptr::null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        if handle.is_null() { None } else { Some(Self(handle)) }
    }

    fn wait(&self, dur: Duration) -> bool {
        use windows_sys::Win32::System::Threading::{INFINITE, SetWaitableTimer, WaitForSingleObject};
        // Relative waitable timer due time is negative in 100-nanosecond units.
        let ticks_100ns = dur.as_nanos() / 100;
        let Ok(ticks) = i64::try_from(ticks_100ns) else {
            return false;
        };
        if ticks <= 0 {
            return true;
        }
        let due = -ticks;
        // SAFETY: `self.0` is a valid waitable timer handle owned by this thread.
        unsafe {
            if SetWaitableTimer(self.0, &due, 0, None, std::ptr::null(), 0) == 0 {
                return false;
            }
            WaitForSingleObject(self.0, INFINITE) == 0
        }
    }
}

impl Drop for HighResTimer {
    fn drop(&mut self) {
        // SAFETY: `self.0` was returned by `CreateWaitableTimerExW` and is non-null.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

thread_local! {
    static WAIT_TIMER: RefCell<Option<Option<HighResTimer>>> = const { RefCell::new(None) };
}

/// Sleeps for `dur` with sub-50 us precision on Windows 10 1803+ using a
/// cached thread-local high-resolution waitable timer plus a short spin tail.
/// Returns immediately without yielding on `Duration::ZERO` (zero-timeout
/// origin polls and already-late frames).
fn sleep_precise(dur: Duration) {
    if dur.is_zero() {
        return;
    }
    let deadline = Instant::now() + dur;
    if dur > SPIN_TAIL {
        let coarse = dur - SPIN_TAIL;
        let waited = WAIT_TIMER.with(|cell| {
            let mut slot = cell.borrow_mut();
            let timer = slot.get_or_insert_with(HighResTimer::open);
            timer.as_ref().is_some_and(|t| t.wait(coarse))
        });
        if !waited {
            // Fallback for environments without high-resolution waitable timers:
            // coarse `std::thread::sleep` only when there is enough slack to avoid
            // overshooting the spin tail on a 1 ms tick.
            if coarse > Duration::from_millis(2) {
                std::thread::sleep(coarse - Duration::from_millis(1));
            } else {
                std::thread::sleep(dur);
                return;
            }
        }
    }
    // Cap the spin loop to `2 * SPIN_TAIL` in case a fallback sleep returned
    // unexpectedly early, so we never burn CPU indefinitely.
    let mut now = Instant::now();
    if deadline.saturating_duration_since(now) <= SPIN_TAIL * 2 {
        while now < deadline {
            std::hint::spin_loop();
            now = Instant::now();
        }
    } else if now < deadline {
        std::thread::sleep(deadline - now);
    }
}

/// Sleeps without a busy spin tail when the window is unfocused under an
/// explicit `LARP_UNFOCUSED_FPS` cap, yielding CPU time instead of spinning.
fn sleep_unfocused(dur: Duration) {
    if dur.is_zero() {
        return;
    }
    let waited = WAIT_TIMER.with(|cell| {
        let mut slot = cell.borrow_mut();
        let timer = slot.get_or_insert_with(HighResTimer::open);
        timer.as_ref().is_some_and(|t| t.wait(dur))
    });
    if !waited {
        std::thread::sleep(dur);
    }
}

/// What a wait returns when its time is up first.
const TIMEOUT: HRESULT = S_FALSE;
/// The frame-origin event: the one that starts frames and makes tokens.
const ORIGIN: u32 = 0;
/// Make the frame's token even if the wait times out (the title starts the
/// frame early).
const TOKEN_ON_TIMEOUT: u32 = 2;
const SIXTIETH: Duration = Duration::from_micros(16_667);

struct Clock {
    start: Instant,
    interval: Duration,
    /// The tick number at `start` (ticks go on across interval changes).
    first: u64,
}

static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);
static FRAME: AtomicU64 = AtomicU64::new(0);
/// Live `frame_rate` override from F10 (`larp_hle::settings::asking`, issue #219):
/// `(interval_us, until_frame)`. When the title commits a live `frame_rate` change,
/// its `frame_settings_apply_display_q` reads the previous value and calls
/// `SetFrameIntervalX` with the stale interval right before committing the new
/// block. Applying the new interval immediately and correcting any stale
/// `SetFrameIntervalX` during that commit window eliminates the 1-change lag.
static LIVE_OVERRIDE_US: AtomicU64 = AtomicU64::new(0);
static LIVE_OVERRIDE_UNTIL: AtomicU64 = AtomicU64::new(0);
/// Persistent startup cap from the settings file or `LARP_FRAME_RATE` in microseconds (`0` = inactive).
/// When `LARP_FRAME_RATE` is explicitly set in the environment, pins the frame-clock
/// interval for the session across every `SetFrameIntervalX` call the title emits
/// (matching `larp_hle::settings`'s "fixed by env" semantics). Cleared if
/// `apply_live_fps` is called.
static STARTUP_OVERRIDE_US: AtomicU64 = AtomicU64::new(0);
static STARTUP_OVERRIDE_INIT: std::sync::Once = std::sync::Once::new();
/// Foreground focus state of the presentation window (`true` by default so
/// headless / automated runs never throttle unless `LARP_UNFOCUSED_FPS > 0`).
static WINDOW_FOCUSED: AtomicBool = AtomicBool::new(true);
/// Optional FPS cap in microseconds while unfocused (`LARP_UNFOCUSED_FPS`;
/// `0` = disabled by default).
static UNFOCUSED_CAP_US: AtomicU64 = AtomicU64::new(0);
static UNFOCUSED_CAP_INIT: std::sync::Once = std::sync::Once::new();

#[inline]
fn fps_to_interval_us(fps: u32) -> u64 {
    let clamped = fps.clamp(1, 1000);
    (1_000_000u64 + u64::from(clamped) / 2) / u64::from(clamped)
}

/// Parses `LARP_FRAME_RATE` from an env string: `"0"` / `"unlimited"` -> `1000` fps,
/// `1..=1000` -> `Some(v)`, out-of-range (`> 1000`) / unset / invalid -> `None`
/// (matching `larp_game::settings` / `larp_hle::settings` validation).
fn parse_env_fps(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    if s == "0" || s.eq_ignore_ascii_case("unlimited") {
        return Some(1000);
    }
    s.parse::<u32>().ok().filter(|&v| (1..=1000).contains(&v))
}

/// Parses `LARP_UNFOCUSED_FPS`: unset / `"0"` / `"off"` / `"false"` / `"no"` -> `None`
/// (cap disabled by default so unfocused benchmarks never throttle); `1..=1000` -> `Some(fps)`.
fn parse_unfocused_fps(raw: Option<&str>) -> Option<u32> {
    let s = raw?.trim();
    if s.is_empty()
        || s == "0"
        || s.eq_ignore_ascii_case("off")
        || s.eq_ignore_ascii_case("false")
        || s.eq_ignore_ascii_case("no")
    {
        return None;
    }
    s.parse::<u32>().ok().filter(|&v| (1..=1000).contains(&v))
}

fn ensure_unfocused_cap_initialized() {
    UNFOCUSED_CAP_INIT.call_once(|| {
        if let Some(fps) = parse_unfocused_fps(std::env::var("LARP_UNFOCUSED_FPS").ok().as_deref()) {
            let us = fps_to_interval_us(fps);
            UNFOCUSED_CAP_US.store(us, Ordering::Release);
            let interval = Duration::from_micros(us);
            tracing::info!(
                fps,
                ?interval,
                "frame interval: unfocused FPS cap armed (LARP_UNFOCUSED_FPS)"
            );
        }
    });
}

#[inline]
fn unfocused_cap_us() -> u64 {
    ensure_unfocused_cap_initialized();
    UNFOCUSED_CAP_US.load(Ordering::Acquire)
}

#[inline]
fn interval_for_focus(base: Duration, focused: bool, unfocused_cap_us: u64) -> Duration {
    if focused || unfocused_cap_us == 0 {
        base
    } else {
        base.max(Duration::from_micros(unfocused_cap_us))
    }
}

#[inline]
fn unfocused_throttled() -> bool {
    !WINDOW_FOCUSED.load(Ordering::Relaxed) && unfocused_cap_us() != 0
}

fn reanchor_clock() {
    let first = LAST
        .iter()
        .map(|t| t.load(Ordering::Relaxed))
        .max()
        .unwrap_or(0);
    if let Some(c) = clock().as_mut() {
        c.start = Instant::now();
        c.first = first;
    }
}

/// Applies an unfocused FPS cap at runtime (`None` or `Some(0)` disables it).
pub fn apply_unfocused_fps(fps: Option<u32>) {
    ensure_unfocused_cap_initialized();
    let us = fps.filter(|&f| f > 0).map_or(0, fps_to_interval_us);
    let prev = UNFOCUSED_CAP_US.swap(us, Ordering::AcqRel);
    if prev != us && !WINDOW_FOCUSED.load(Ordering::Relaxed) {
        reanchor_clock();
    }
}

/// Updates foreground focus of the presentation window (`host.rs` `WM_ACTIVATE`).
pub(crate) fn set_window_focused(focused: bool) {
    let prev = WINDOW_FOCUSED.swap(focused, Ordering::AcqRel);
    if prev != focused && unfocused_cap_us() != 0 {
        reanchor_clock();
    }
}

fn ensure_startup_override_initialized() {
    STARTUP_OVERRIDE_INIT.call_once(|| {
        if let Some(fps) = parse_env_fps(std::env::var("LARP_FRAME_RATE").ok().as_deref()) {
            let us = fps_to_interval_us(fps);
            STARTUP_OVERRIDE_US.store(us, Ordering::Release);
            let interval = Duration::from_micros(us);
            tracing::info!(
                fps,
                ?interval,
                "frame interval: armed startup LARP_FRAME_RATE env override"
            );
        }
    });
}

/// Applies a saved or environment-supplied startup cap immediately and keeps it
/// across subsequent title `SetFrameIntervalX` calls until changed in F10.
pub fn apply_startup_fps(fps: Option<u32>) {
    ensure_startup_override_initialized();
    let Some(fps) = fps.filter(|&f| f > 0) else {
        STARTUP_OVERRIDE_US.store(0, Ordering::Release);
        return;
    };
    let us = fps_to_interval_us(fps);
    STARTUP_OVERRIDE_US.store(us, Ordering::Release);
    let interval = Duration::from_micros(us);
    tracing::info!(
        fps,
        ?interval,
        "frame interval: applied startup LARP_FRAME_RATE setting"
    );
    set_clock_interval(interval);
}

/// Applies a live `frame_rate` cap from the layer's F10 settings menu immediately
/// and shields the clock against the title's stale `SetFrameIntervalX` calls
/// emitted during the same settings commit (#219).
pub fn apply_live_fps(fps: Option<u32>) {
    ensure_startup_override_initialized();
    // Explicit F10 menu selection takes ownership from any startup env override.
    STARTUP_OVERRIDE_US.store(0, Ordering::Release);
    let Some(fps) = fps.filter(|&f| f > 0) else {
        LIVE_OVERRIDE_US.store(0, Ordering::Relaxed);
        LIVE_OVERRIDE_UNTIL.store(0, Ordering::Relaxed);
        return;
    };
    let us = fps_to_interval_us(fps);
    let until = FRAME.load(Ordering::Relaxed).saturating_add(4);
    LIVE_OVERRIDE_US.store(us, Ordering::Relaxed);
    LIVE_OVERRIDE_UNTIL.store(until, Ordering::Release);
    let interval = Duration::from_micros(us);
    tracing::info!(fps, ?interval, "frame interval: applied live frame_rate setting");
    set_clock_interval(interval);
}

fn set_clock_interval(interval: Duration) {
    // A new interval starts from now, after the last tick handed out.
    let first = LAST
        .iter()
        .map(|t| t.load(Ordering::Relaxed))
        .max()
        .unwrap_or(0);
    *clock() = Some(Clock {
        start: Instant::now(),
        interval,
        first,
    });
}

fn effective_interval_us(asked_us: u32) -> Duration {
    ensure_startup_override_initialized();
    let override_us = LIVE_OVERRIDE_US.load(Ordering::Relaxed);
    if override_us != 0 && FRAME.load(Ordering::Relaxed) <= LIVE_OVERRIDE_UNTIL.load(Ordering::Acquire) {
        return Duration::from_micros(override_us);
    }
    if override_us != 0 {
        LIVE_OVERRIDE_US.store(0, Ordering::Relaxed);
    }
    let startup_us = STARTUP_OVERRIDE_US.load(Ordering::Acquire);
    if startup_us != 0 {
        return Duration::from_micros(startup_us);
    }
    match asked_us {
        0 => SIXTIETH,
        us => Duration::from_micros(u64::from(us)),
    }
}

fn clock() -> std::sync::MutexGuard<'static, Option<Clock>> {
    CLOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Device method: a frame every `length` microseconds. The period is how
/// many intervals a frame may take to reach the display (pipeline depth),
/// not part of the rate.
pub(crate) extern "system" fn set_interval(
    _: This,
    _output: This,
    length: u32,
    _period: u32,
    _flags: u32,
) -> HRESULT {
    let interval = effective_interval_us(length);
    tracing::info!(?interval, asked_us = length, "frame interval: asked by the title");
    set_clock_interval(interval);
    S_OK
}

/// The clock's interval now (startup `LARP_FRAME_RATE` override or a sixtieth before the title set one).
fn clock_interval() -> Duration {
    ensure_startup_override_initialized();
    let fallback = match STARTUP_OVERRIDE_US.load(Ordering::Acquire) {
        0 => SIXTIETH,
        us => Duration::from_micros(us),
    };
    let base = clock().as_ref().map_or(fallback, |c| c.interval);
    interval_for_focus(base, WINDOW_FOCUSED.load(Ordering::Relaxed), unfocused_cap_us())
}

/// Device method: events are scheduled at every tick.
pub(crate) extern "system" fn schedule(
    _: This,
    _kind: u32,
    _offset: u32,
    _list: *const u8,
    _flags: u32,
) -> HRESULT {
    S_OK
}

/// Frames begun so far (frame waits that ended).
pub fn current() -> u64 {
    FRAME.load(Ordering::Relaxed)
}

#[cfg(test)]
pub(crate) fn begin_next() -> u64 {
    FRAME.fetch_add(1, Ordering::Relaxed) + 1
}

/// Per event kind (origin, vblank, flip and later kinds): the last tick a
/// wait for it ended on.
static LAST: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

fn last(kind: u32) -> &'static AtomicU64 {
    &LAST[(kind as usize).min(LAST.len() - 1)]
}

/// The next tick after now and after the last one a wait for `kind` ended
/// on (an event happens once per tick: a wait woken a little early must not
/// let the next one end on the same tick), and how long until it.
fn next_tick(kind: u32) -> (u64, Duration) {
    let mut clock = clock();
    let c = clock.get_or_insert_with(|| Clock {
        start: Instant::now(),
        interval: SIXTIETH,
        first: 0,
    });
    let elapsed = c.start.elapsed().as_nanos();
    let effective = interval_for_focus(
        c.interval,
        WINDOW_FOCUSED.load(Ordering::Relaxed),
        unfocused_cap_us(),
    );
    let interval = effective.as_nanos().max(1);
    let tick =
        (c.first + (elapsed / interval + 1) as u64).max(last(kind).load(Ordering::Relaxed) + 1);
    let at = u128::from(tick - c.first) * interval;
    (
        tick,
        Duration::from_nanos(at.saturating_sub(elapsed) as u64),
    )
}

/// Device method: blocks until the next tick (or the time-out); an origin
/// wait then hands out the new frame's token. Other events keep the token
/// the title passes. Ticks are absolute (start plus whole intervals), so
/// lateness never accumulates.
pub(crate) extern "system" fn wait(
    _: This,
    kind: u32,
    timeout_ms: u32,
    _list: *const u8,
    flags: u32,
    token: *mut u64,
) -> HRESULT {
    larp_tracy::title_thread_name("title: waits for frame events");
    let _zones = crate::submitzones::enter(crate::submitzones::Place::FrameWait);
    let origin = kind == ORIGIN;
    let (mut tick, mut wait) = next_tick(kind);
    let limit = Duration::from_millis(u64::from(timeout_ms));
    // A poll: its time is up before the clock's next tick can come.
    let _timed = crate::framewaits::call(if limit < clock_interval() {
        crate::framewaits::Call::EventPoll
    } else {
        crate::framewaits::Call::EventWait
    });
    // A blocking wait for an event that has happened since the last wait
    // for it ended (a frame took longer than a tick) ends at once, on the
    // tick that passed: sleeping on to the next one cost 17 ms of every
    // 730 ms frame (one run: "2.0 frame waits sleeping 16.8 ms"). Polls (a
    // time-out shorter than a tick) answer as before.
    if limit >= wait
        && tick > last(kind).load(Ordering::Relaxed) + 1
    {
        tick -= 1;
        wait = Duration::ZERO;
    }
    crate::framewaits::slept(wait.min(limit).as_micros() as u64);
    let sleep_for = |dur: Duration| {
        if unfocused_throttled() {
            sleep_unfocused(dur);
        } else {
            sleep_precise(dur);
        }
    };
    let hr = if wait > limit {
        sleep_for(limit);
        TIMEOUT
    } else {
        sleep_for(wait);
        last(kind).fetch_max(tick, Ordering::Relaxed);
        S_OK
    };
    #[cfg(feature = "diagnostics")]
    {
        use crate::copystat::{C, add};
        add(C::PaceWaits, 1);
        add(C::PaceUs, wait.min(limit).as_micros() as u64);
    }
    // A frame begun on a time-out takes no tick: its flip still does.
    if origin && (hr == S_OK || flags & TOKEN_ON_TIMEOUT != 0) {
        // Tokens count frames (consecutive), not ticks.
        let frame = FRAME.fetch_add(1, Ordering::Relaxed) + 1;
        // The title's frame as it begins one: the origin event's new token.
        larp_tracy::frame_mark_named!("title frame (origin event)");
        crate::host::tick();
        crate::stall::start();
        crate::reflex::submit_begin();
        if !token.is_null() {
            // SAFETY: checked non-null; the title passes its token.
            unsafe { token.write(frame) };
        }
    }
    #[cfg(feature = "diagnostics")]
    tracing::trace!(
        kind,
        timeout_ms,
        flags,
        hr,
        tick,
        wait_us = wait.as_micros() as u64,
        frame = current(),
        "frame wait: returned"
    );
    hr
}

/// Device method: no statistics are kept, so none are returned.
pub(crate) extern "system" fn statistics(
    _: This,
    _token: u64,
    _kinds: u32,
    count: *mut u32,
    _out: *mut u8,
) -> HRESULT {
    if !count.is_null() {
        // SAFETY: checked non-null.
        unsafe { count.write(0) };
    }
    S_OK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_precise_zero_returns_immediately() {
        let t = Instant::now();
        for _ in 0..1000 {
            sleep_precise(Duration::ZERO);
        }
        assert!(t.elapsed() < Duration::from_millis(50));
    }

    #[test]
    fn sleep_precise_reaches_deadline() {
        let target = Duration::from_millis(5);
        let t = Instant::now();
        sleep_precise(target);
        let elapsed = t.elapsed();
        assert!(elapsed >= target, "woke early: {elapsed:?} < {target:?}");
    }

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn live_fps_override_absorbs_stale_title_set_interval_during_commit() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved_frame = FRAME.load(Ordering::Relaxed);
        FRAME.store(100, Ordering::Relaxed);

        apply_live_fps(Some(60));
        assert_eq!(effective_interval_us(33_333), Duration::from_micros(16_667));
        apply_live_fps(Some(30));
        assert_eq!(effective_interval_us(16_667), Duration::from_micros(33_333));
        FRAME.store(105, Ordering::Relaxed);
        assert_eq!(effective_interval_us(25_000), Duration::from_micros(25_000));

        apply_live_fps(None);
        FRAME.store(saved_frame, Ordering::Relaxed);
    }

    #[test]
    fn startup_fps_override_persists_across_title_set_interval_until_cleared() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved_frame = FRAME.load(Ordering::Relaxed);
        assert_eq!(parse_env_fps(None), None);
        assert_eq!(parse_env_fps(Some("")), None);
        assert_eq!(parse_env_fps(Some("bad")), None);
        assert_eq!(parse_env_fps(Some("0")), Some(1000));
        assert_eq!(parse_env_fps(Some("unlimited")), Some(1000));
        assert_eq!(parse_env_fps(Some(" 240 ")), Some(240));
        assert_eq!(parse_env_fps(Some("9999")), None);

        FRAME.store(0, Ordering::Relaxed);
        apply_startup_fps(Some(240));
        assert_eq!(effective_interval_us(16_667), Duration::from_micros(4_167));
        assert_eq!(effective_interval_us(33_333), Duration::from_micros(4_167));
        FRAME.store(500, Ordering::Relaxed);
        assert_eq!(effective_interval_us(16_667), Duration::from_micros(4_167));

        apply_live_fps(Some(60));
        assert_eq!(effective_interval_us(33_333), Duration::from_micros(16_667));
        FRAME.store(510, Ordering::Relaxed);
        assert_eq!(effective_interval_us(16_667), Duration::from_micros(16_667));

        apply_live_fps(None);
        apply_startup_fps(None);
        FRAME.store(saved_frame, Ordering::Relaxed);
    }

    #[test]
    fn unfocused_fps_defaults_off_and_caps_interval_only_when_unfocused_and_explicitly_set() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(parse_unfocused_fps(None), None);
        assert_eq!(parse_unfocused_fps(Some("")), None);
        assert_eq!(parse_unfocused_fps(Some("0")), None);
        assert_eq!(parse_unfocused_fps(Some("off")), None);
        assert_eq!(parse_unfocused_fps(Some("false")), None);
        assert_eq!(parse_unfocused_fps(Some("no")), None);
        assert_eq!(parse_unfocused_fps(Some("bad")), None);
        assert_eq!(parse_unfocused_fps(Some("9999")), None);
        assert_eq!(parse_unfocused_fps(Some(" 20 ")), Some(20));
        assert_eq!(parse_unfocused_fps(Some("15")), Some(15));
        assert_eq!(parse_unfocused_fps(Some("60")), Some(60));

        let fps60 = Duration::from_micros(16_667);
        let fps10 = Duration::from_micros(100_000);
        let cap20 = fps_to_interval_us(20);
        assert_eq!(cap20, 50_000);

        // Default cap == 0 never throttles when unfocused (protects unfocused benchmarks).
        assert_eq!(interval_for_focus(fps60, false, 0), fps60);
        // Focused window never throttles even when a cap is armed.
        assert_eq!(interval_for_focus(fps60, true, cap20), fps60);
        // Unfocused with explicit cap slows 60 FPS -> 20 FPS, never speeds up 10 FPS.
        assert_eq!(interval_for_focus(fps60, false, cap20), Duration::from_micros(50_000));
        assert_eq!(interval_for_focus(fps10, false, cap20), fps10);

        // Live focus transitions update clock_interval() cleanly and restore on refocus.
        apply_live_fps(Some(60));
        apply_unfocused_fps(None);
        set_window_focused(false);
        assert_eq!(clock_interval(), Duration::from_micros(16_667));
        assert!(!unfocused_throttled());

        apply_unfocused_fps(Some(20));
        assert_eq!(clock_interval(), Duration::from_micros(50_000));
        assert!(unfocused_throttled());

        set_window_focused(true);
        assert_eq!(clock_interval(), Duration::from_micros(16_667));
        assert!(!unfocused_throttled());

        apply_unfocused_fps(None);
        apply_live_fps(None);
    }
}
