//! Opt-in pause-menu idle power saver (`LARP_PAUSE_IDLE_SECS` /
//! `LARP_PAUSE_IDLE_FPS`, default OFF).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/pauseidle.rs`
//! (GPL-3.0-or-later).
//!
//! When `LARP_PAUSE_IDLE_SECS=<n>` (`n > 0`), staying on the title's pause or
//! shop menu with no pad/keyboard/mouse input for `n` seconds throttles title
//! presents to `LARP_PAUSE_IDLE_FPS` (`5` by default, clamped `1..=30`) and
//! holds Frame Generation off to save laptop GPU power and thermals. Any input
//! (`note_input`) or leaving the menu wakes immediately.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

static PROBE: OnceLock<fn() -> bool> = OnceLock::new();
static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config {
    after: Duration,
    interval: Duration,
    fps: u32,
}

fn parse_config(secs: Option<&str>, fps: Option<&str>) -> Option<Config> {
    let secs = secs?.trim().parse::<u64>().ok()?;
    if secs == 0 {
        return None;
    }
    let fps = fps
        .and_then(|v| v.trim().parse::<u32>().ok())
        .unwrap_or(5)
        .clamp(1, 30);
    Some(Config {
        after: Duration::from_secs(secs),
        interval: Duration::from_micros(1_000_000 / u64::from(fps)),
        fps,
    })
}

fn config() -> Option<Config> {
    static CFG: OnceLock<Option<Config>> = OnceLock::new();
    *CFG.get_or_init(|| {
        let secs = std::env::var("LARP_PAUSE_IDLE_SECS")
            .or_else(|_| std::env::var("DARNER_PAUSE_IDLE_SECS"))
            .ok();
        let fps = std::env::var("LARP_PAUSE_IDLE_FPS")
            .or_else(|_| std::env::var("DARNER_PAUSE_IDLE_FPS"))
            .ok();
        let cfg = parse_config(secs.as_deref(), fps.as_deref());
        if let Some(cfg) = cfg {
            tracing::info!(
                after_secs = cfg.after.as_secs(),
                target_fps = cfg.fps,
                "pause-menu idle power-saver enabled (LARP_PAUSE_IDLE_SECS=0 disables)"
            );
        }
        cfg
    })
}

/// Whether `LARP_PAUSE_IDLE_SECS` is configured (`> 0`).
pub fn enabled() -> bool {
    config().is_some()
}

#[derive(Default)]
struct State {
    paused_since: Option<Instant>,
    last_input: Option<Instant>,
    last_present: Option<Instant>,
    active: bool,
    entered_at: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Normal,
    Resumed(&'static str, Duration),
    Throttle { entered: bool, deadline: Instant },
}

impl State {
    fn wake(&mut self, now: Instant) -> Duration {
        self.active = false;
        self.entered_at
            .take()
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t))
    }

    fn note_input(&mut self, now: Instant) -> Option<Duration> {
        self.last_input = Some(now);
        self.last_present = None;
        self.active.then(|| self.wake(now))
    }

    fn evaluate(&mut self, paused: bool, now: Instant, cfg: Config) -> Step {
        if !paused {
            self.paused_since = None;
            self.last_present = None;
            return if self.active {
                Step::Resumed("unpaused", self.wake(now))
            } else {
                Step::Normal
            };
        }
        let since = *self.paused_since.get_or_insert(now);
        let idle_from = self.last_input.map_or(since, |input| input.max(since));
        if now.saturating_duration_since(idle_from) < cfg.after {
            self.last_present = None;
            return if self.active {
                Step::Resumed("input", self.wake(now))
            } else {
                Step::Normal
            };
        }
        let entered = !self.active;
        if entered {
            self.active = true;
            self.entered_at = Some(now);
        }
        Step::Throttle {
            entered,
            deadline: self.last_present.unwrap_or(now) + cfg.interval,
        }
    }
}

struct Gate {
    state: Mutex<State>,
    wake: Condvar,
}

fn gate() -> &'static Gate {
    static GATE: OnceLock<Gate> = OnceLock::new();
    GATE.get_or_init(|| Gate {
        state: Mutex::new(State::default()),
        wake: Condvar::new(),
    })
}

/// Registers the read-only pause-menu probe from `larp-hle`.
pub fn set_probe(probe: fn() -> bool) {
    let _ = PROBE.set(probe);
}

/// Whether the idle power saver is actively throttling frames (FG held off).
#[inline]
pub(crate) fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Resets the idle timer and immediately wakes any throttled present.
pub fn note_input() {
    if config().is_none() {
        return;
    }
    let g = gate();
    let mut s = g.state.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(slept) = s.note_input(Instant::now()) {
        ACTIVE.store(false, Ordering::Release);
        drop(s);
        g.wake.notify_all();
        tracing::info!(
            slept_s = slept.as_secs(),
            reason = "input",
            "pause-menu idle power-saver resumed"
        );
    }
}

/// Called after each title present to pace idle pause-menu frames.
pub(crate) fn pace() {
    let Some(cfg) = config() else { return };
    let Some(&probe) = PROBE.get() else { return };
    let paused = probe();
    let g = gate();
    let mut s = g.state.lock().unwrap_or_else(|e| e.into_inner());
    match s.evaluate(paused, Instant::now(), cfg) {
        Step::Normal => ACTIVE.store(false, Ordering::Release),
        Step::Resumed(reason, slept) => {
            ACTIVE.store(false, Ordering::Release);
            drop(s);
            tracing::info!(
                slept_s = slept.as_secs(),
                reason,
                "pause-menu idle power-saver resumed"
            );
        }
        Step::Throttle { entered, deadline } => {
            ACTIVE.store(true, Ordering::Release);
            if entered {
                tracing::info!(
                    after_secs = cfg.after.as_secs(),
                    target_fps = cfg.fps,
                    "pause-menu idle power-saver engaged (LARP_PAUSE_IDLE_SECS=0 disables)"
                );
            }
            while s.active {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let slice = (deadline - now).min(Duration::from_millis(50));
                let (guard, _) = g.wake.wait_timeout(s, slice).unwrap_or_else(|e| e.into_inner());
                s = guard;
                if !s.active {
                    return;
                }
                if !probe() {
                    s.paused_since = None;
                    s.last_present = None;
                    let slept = s.wake(Instant::now());
                    ACTIVE.store(false, Ordering::Release);
                    drop(s);
                    tracing::info!(
                        slept_s = slept.as_secs(),
                        reason = "unpaused",
                        "pause-menu idle power-saver resumed"
                    );
                    return;
                }
            }
            if s.active {
                s.last_present = Some(Instant::now());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_secs_and_clamps_fps() {
        assert_eq!(parse_config(None, None), None);
        assert_eq!(parse_config(Some("0"), Some("5")), None);
        let cfg = parse_config(Some("60"), None).unwrap();
        assert_eq!(cfg.after, Duration::from_secs(60));
        assert_eq!(cfg.fps, 5);
        assert_eq!(parse_config(Some("10"), Some("99")).unwrap().fps, 30);
        assert_eq!(parse_config(Some("10"), Some("0")).unwrap().fps, 1);
    }

    #[test]
    fn engages_after_idle_and_wakes_on_input_or_unpause() {
        let cfg = parse_config(Some("10"), Some("5")).unwrap();
        let mut s = State::default();
        let t0 = Instant::now();
        assert_eq!(s.evaluate(true, t0, cfg), Step::Normal);
        assert_eq!(s.evaluate(true, t0 + Duration::from_secs(9), cfg), Step::Normal);
        assert!(matches!(
            s.evaluate(true, t0 + Duration::from_secs(10), cfg),
            Step::Throttle { entered: true, .. }
        ));
        assert!(s.note_input(t0 + Duration::from_secs(12)).is_some());
        assert_eq!(s.evaluate(true, t0 + Duration::from_secs(15), cfg), Step::Normal);
        assert!(matches!(
            s.evaluate(true, t0 + Duration::from_secs(22), cfg),
            Step::Throttle { entered: true, .. }
        ));
        assert!(matches!(
            s.evaluate(false, t0 + Duration::from_secs(25), cfg),
            Step::Resumed("unpaused", _)
        ));
    }
}
