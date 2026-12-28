//! Opt-in Frame Generation pause during full-screen Bink movies
//! (`LARP_MOVIE_GATE=1`, default OFF).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/moviegate.rs`
//! (GPL-3.0-or-later).
//!
//! Frame generation interpolates static letterbox borders of pre-rendered video
//! and can cause border flicker. When `LARP_MOVIE_GATE=1`, Bink open/decode/close
//! calls renew a lease that holds FG off for full-screen video presents, while
//! a recent 3D scene upscale (`scene_upscaled`, 250 ms window) keeps FG active
//! during gameplay even when looping in-world TVs/billboards decode every frame
//! (`Darner #1579`, `#1600`). Set `LARP_MOVIE_GATE_SCENE=0` to ignore the scene
//! check.

use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const HOLD_PRESENTS: u64 = 4;
const IDLE_PRESENTS: u64 = 1200;
const IDLE_MS: u64 = 5000;
const SCENE_UPSCALED_MS: u64 = 250;

static PRESENTS: AtomicU64 = AtomicU64::new(0);
static LEASE: Lease = Lease::new();
static OPEN: AtomicUsize = AtomicUsize::new(0);
static TAKES: AtomicU64 = AtomicU64::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
static UPSCALED: Mutex<Option<Instant>> = Mutex::new(None);

fn now_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn env_truthy(val: Option<&str>) -> bool {
    val.map(str::trim).is_some_and(|v| {
        v == "1"
            || v.eq_ignore_ascii_case("on")
            || v.eq_ignore_ascii_case("true")
            || v.eq_ignore_ascii_case("yes")
    })
}

/// Whether `LARP_MOVIE_GATE=1` (or `DARNER_MOVIE_GATE=1`) is enabled.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let raw = std::env::var("LARP_MOVIE_GATE")
            .or_else(|_| std::env::var("DARNER_MOVIE_GATE"))
            .ok();
        let enabled = env_truthy(raw.as_deref());
        if enabled {
            tracing::info!("movie gate: frame generation pauses during full-screen Bink movies (LARP_MOVIE_GATE=1)");
        }
        enabled
    })
}

struct Lease {
    until: AtomicU64,
    idle_until: AtomicU64,
    idle_until_ms: AtomicU64,
}

impl Lease {
    const fn new() -> Self {
        Self {
            until: AtomicU64::new(0),
            idle_until: AtomicU64::new(0),
            idle_until_ms: AtomicU64::new(0),
        }
    }

    fn note(&self, at: u64, ms: u64) {
        self.until.fetch_max(at.saturating_add(HOLD_PRESENTS), AcqRel);
        self.idle_until.fetch_max(at.saturating_add(IDLE_PRESENTS), AcqRel);
        self.idle_until_ms.fetch_max(ms.saturating_add(IDLE_MS), AcqRel);
    }

    fn movie(&self, at: u64, ms: u64) -> bool {
        at <= self.until.load(Acquire)
            || (at <= self.idle_until.load(Acquire) && ms <= self.idle_until_ms.load(Acquire))
    }
}

pub fn note_bink_movie() {
    if on() {
        LEASE.note(PRESENTS.load(Acquire), now_ms());
    }
}

pub fn bink_movie_opened() {
    if on() {
        OPEN.fetch_add(1, Relaxed);
        LEASE.note(PRESENTS.load(Acquire), now_ms());
    }
}

pub fn bink_movie_closed() {
    if on() {
        let _ = OPEN.fetch_update(AcqRel, Acquire, |n| n.checked_sub(1));
        LEASE.note(PRESENTS.load(Acquire), now_ms());
    }
}

pub(crate) fn scene_upscaled() {
    if on() {
        *UPSCALED.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    }
}

fn scene_upscaled_lately() -> bool {
    static CHECK_SCENE: OnceLock<bool> = OnceLock::new();
    let check = *CHECK_SCENE.get_or_init(|| {
        std::env::var("LARP_MOVIE_GATE_SCENE")
            .or_else(|_| std::env::var("DARNER_MOVIE_GATE_SCENE"))
            .ok()
            .as_deref()
            .is_none_or(|v| v.trim() != "0")
    });
    if !check {
        return false;
    }
    let last = *UPSCALED.lock().unwrap_or_else(|e| e.into_inner());
    last.is_some_and(|at| at.elapsed() <= Duration::from_millis(SCENE_UPSCALED_MS))
}

/// Evaluates the movie gate once per title present; always `false` when disabled.
pub(crate) fn take() -> bool {
    let at = PRESENTS.fetch_add(1, AcqRel) + 1;
    let held = on() && LEASE.movie(at, now_ms()) && !scene_upscaled_lately();
    if held {
        let n = TAKES.fetch_add(1, Relaxed) + 1;
        if n == 1 || (n.is_power_of_two() && n >= 1024) {
            tracing::info!(
                presents = n,
                open = OPEN.load(Relaxed),
                "movie gate: frame generation held off for a Bink movie (LARP_MOVIE_GATE)"
            );
        }
    }
    HELD.store(held, Relaxed);
    held
}

/// Whether the current present is held off by the movie gate.
#[inline]
pub(crate) fn held_now() -> bool {
    HELD.load(Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lease_holds_and_expires_by_presents_and_wall_clock() {
        let lease = Lease::new();
        assert!(!lease.movie(1, 0));
        lease.note(10, 1000);
        // Active within HOLD_PRESENTS even if wall clock jumped past IDLE_MS.
        assert!(lease.movie(14, 99_999));
        // Still active within IDLE_PRESENTS AND IDLE_MS.
        assert!(lease.movie(15, 6000));
        // Expires once past HOLD_PRESENTS and wall clock exceeds IDLE_MS.
        assert!(!lease.movie(15, 6001));
        // Expires once past IDLE_PRESENTS even if clock is fast.
        assert!(!lease.movie(10 + IDLE_PRESENTS + 1, 1001));
    }
}
