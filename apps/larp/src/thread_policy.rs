//! SMT policy setup and SysDependency job-system spin/recheck policy
//! (adapted from `larp-more-better` / `tequila`, GPL-3.0-or-later).
//!
//! - `LARP_PHASE_AWARE_SPIN` (default ON): spins `48` iterations on `<= 12` LP
//!   or `128` iterations on `> 12` LP (or explicit `LARP_SYSDEP_SPIN`) in the
//!   update half for zero-syscall pickup via `SYSDEP_PARKED`, and `0` while
//!   `run_phases` executes so idle workers yield P-cores immediately to
//!   recording threads.
//! - `LARP_SYSDEP_LINKED_RECHECK` (default ON): checks the linked pool's
//!   lock-free queues once more before parking in `WaitOnAddress`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering, fence};

const SYSDEP_SPIN_ITERS_DEFAULT: u32 = 16;
const UPDATE_SPIN_ITERS_DEFAULT: u32 = 128;
const UPDATE_SPIN_ITERS_COMPACT: u32 = 48;
const COMPACT_LP_LIMIT: usize = 12;
const SYSDEP_SPIN_ITERS_MAX: u32 = 2048;

const SLOT_POOL: usize = 0x08;
const POOL_QUEUES: usize = 0x08;
const POOL_TOP_PRIORITY: usize = 0x18;
const POOL_LINKED: usize = 0x30;
const QUEUE_STRIDE: usize = 0x6008;
const QUEUE_DEQUEUE: usize = 0x04;
const QUEUE_SEQS: usize = 0x08;
const QUEUE_MASK: u32 = 0x7FF;

fn parse_default_on(raw: Option<&str>) -> bool {
    !raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

fn parse_spin_override(raw: Option<&str>) -> Option<u32> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|v| v.parse::<u32>().ok())
        .map(|n| n.min(SYSDEP_SPIN_ITERS_MAX))
}

fn configured_spin_override() -> Option<u32> {
    static BUDGET: OnceLock<Option<u32>> = OnceLock::new();
    *BUDGET.get_or_init(|| parse_spin_override(std::env::var("LARP_SYSDEP_SPIN").ok().as_deref()))
}

fn parse_render_park(raw: Option<&str>) -> bool {
    raw.is_some_and(|value| {
        let value = value.trim();
        value == "1" || value.eq_ignore_ascii_case("on")
    })
}

fn render_park_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED
        .get_or_init(|| parse_render_park(std::env::var("LARP_SYSDEP_RENDER_PARK").ok().as_deref()))
}

fn phase_aware_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| parse_default_on(std::env::var("LARP_PHASE_AWARE_SPIN").ok().as_deref()))
}

pub(crate) fn linked_recheck_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| parse_default_on(std::env::var("LARP_SYSDEP_LINKED_RECHECK").ok().as_deref()))
}

unsafe fn queue_head_published(queue: usize) -> bool {
    let dequeue = unsafe { &*((queue + QUEUE_DEQUEUE) as *const AtomicU32) }.load(Ordering::Acquire);
    let seq = unsafe { &*((queue + QUEUE_SEQS + 4 * (dequeue & QUEUE_MASK) as usize) as *const AtomicU32) };
    seq.load(Ordering::Acquire) == dequeue.wrapping_add(1)
}

pub(crate) unsafe fn pool_has_published_job(pool: usize) -> bool {
    if pool == 0 {
        return false;
    }
    let top = unsafe { ((pool + POOL_TOP_PRIORITY) as *const i32).read_volatile() };
    let queues = unsafe { ((pool + POOL_QUEUES) as *const usize).read_volatile() };
    if top < 0 || top > 64 || queues == 0 {
        return false;
    }
    (0..=top as usize)
        .rev()
        .any(|priority| unsafe { queue_head_published(queues + priority * QUEUE_STRIDE) })
}

/// Non-fenced check of whether the pool linked to `slot`'s owning pool already
/// has a published job waiting.
pub(crate) unsafe fn linked_job_waiting_relaxed(slot: usize) -> bool {
    let pool = unsafe { ((slot + SLOT_POOL) as *const usize).read_volatile() };
    if pool == 0 {
        return false;
    }
    let linked = unsafe { &*((pool + POOL_LINKED) as *const AtomicUsize) }.load(Ordering::Acquire);
    unsafe { pool_has_published_job(linked) }
}

/// Checks whether the pool linked to `slot`'s owning pool already has a
/// published job waiting, preventing a worker from sleeping up to 50 ms.
pub(crate) unsafe fn linked_job_waiting(slot: usize) -> bool {
    fence(Ordering::SeqCst);
    unsafe { linked_job_waiting_relaxed(slot) }
}

pub(crate) fn note_linked_recheck_hit() -> u64 {
    static HITS: AtomicU64 = AtomicU64::new(0);
    let hits = HITS.fetch_add(1, Ordering::Relaxed) + 1;
    if hits.is_power_of_two() {
        tracing::info!(hits, "SysDependency linked-pool recheck kept a worker awake for a queued linked-pool job");
    }
    hits
}

fn default_update_spin_iters(logical_processors: usize) -> u32 {
    if logical_processors <= COMPACT_LP_LIMIT {
        UPDATE_SPIN_ITERS_COMPACT
    } else {
        UPDATE_SPIN_ITERS_DEFAULT
    }
}

fn detected_update_spin_iters() -> u32 {
    static ITERS: OnceLock<u32> = OnceLock::new();
    *ITERS.get_or_init(|| {
        let lp = std::thread::available_parallelism().map_or(0, |n| n.get());
        default_update_spin_iters(lp)
    })
}

fn spin_iters(
    phase_aware: bool,
    render_park: bool,
    in_run_phases: bool,
    explicit: Option<u32>,
    default_update: u32,
) -> u32 {
    match (phase_aware, in_run_phases) {
        (true, true) => 0,
        (true, false) => explicit.unwrap_or(default_update),
        (false, true) if render_park => 0,
        _ => explicit.unwrap_or(SYSDEP_SPIN_ITERS_DEFAULT),
    }
}

#[inline]
pub(crate) fn sysdep_spin_iters() -> u32 {
    let phase_aware = phase_aware_enabled();
    let render_park = render_park_enabled();
    spin_iters(
        phase_aware,
        render_park,
        (phase_aware || render_park) && larp_core::phase::in_run_phases(),
        configured_spin_override(),
        detected_update_spin_iters(),
    )
}

pub(crate) fn start() {
    larp_core::thread_policy::init();
    let phase_aware = phase_aware_enabled();
    let render_park = render_park_enabled();
    if phase_aware || render_park {
        larp_core::phase::enable_run_phases_tracking();
    }
    if phase_aware {
        tracing::info!(
            update = configured_spin_override().unwrap_or_else(detected_update_spin_iters),
            render = 0,
            "LARP_PHASE_AWARE_SPIN=1: SysDependency spin before futex wait depends on run_phases"
        );
    } else if render_park {
        tracing::info!("LARP_SYSDEP_RENDER_PARK requested for SysDependency futex waits");
    }
    tracing::info!(
        enabled = linked_recheck_enabled(),
        "LARP_SYSDEP_LINKED_RECHECK: SysDependency workers recheck the linked pool before sleeping"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::UnsafeCell;

    #[test]
    fn render_park_is_opt_in_and_phase_aware_defaults_on() {
        for value in [None, Some(""), Some("0"), Some("off"), Some("typo")] {
            assert!(!parse_render_park(value), "{value:?}");
        }
        for value in [Some("1"), Some("on"), Some(" ON ")] {
            assert!(parse_render_park(value), "{value:?}");
        }
        assert!(parse_default_on(None));
        assert!(!parse_default_on(Some("0")));
        assert!(!parse_default_on(Some("off")));
    }

    #[test]
    fn phase_aware_spin_scales_for_compact_and_wide_cpus() {
        assert_eq!(default_update_spin_iters(12), UPDATE_SPIN_ITERS_COMPACT);
        assert_eq!(default_update_spin_iters(8), UPDATE_SPIN_ITERS_COMPACT);
        assert_eq!(default_update_spin_iters(13), UPDATE_SPIN_ITERS_DEFAULT);
        assert_eq!(default_update_spin_iters(16), UPDATE_SPIN_ITERS_DEFAULT);

        assert_eq!(
            spin_iters(true, false, false, None, default_update_spin_iters(12)),
            UPDATE_SPIN_ITERS_COMPACT
        );
        assert_eq!(
            spin_iters(true, false, false, None, default_update_spin_iters(16)),
            UPDATE_SPIN_ITERS_DEFAULT
        );
        assert_eq!(
            spin_iters(true, false, true, None, default_update_spin_iters(16)),
            0
        );
        assert_eq!(
            spin_iters(true, false, false, Some(64), default_update_spin_iters(12)),
            64
        );
        assert_eq!(
            spin_iters(true, false, true, Some(64), default_update_spin_iters(16)),
            0
        );
        assert_eq!(
            spin_iters(false, false, true, None, default_update_spin_iters(16)),
            SYSDEP_SPIN_ITERS_DEFAULT
        );
        assert_eq!(
            spin_iters(false, true, true, Some(64), default_update_spin_iters(16)),
            0
        );
        assert_eq!(parse_spin_override(None), None);
        assert_eq!(parse_spin_override(Some("0")), Some(0));
        assert_eq!(parse_spin_override(Some("99999")), Some(SYSDEP_SPIN_ITERS_MAX));
    }

    #[test]
    fn linked_job_waiting_detects_published_head_in_linked_pool() {
        let make_words = |n| -> Box<[UnsafeCell<u64>]> {
            (0..n).map(|_| UnsafeCell::new(0)).collect()
        };
        let linked_queues = make_words(QUEUE_STRIDE / 8);
        let linked_pool = make_words(8);
        let main_pool = make_words(8);
        let slot = make_words(8);
        let lq = linked_queues.as_ptr() as usize;
        let lp = linked_pool.as_ptr() as usize;
        let mp = main_pool.as_ptr() as usize;
        let sl = slot.as_ptr() as usize;
        unsafe {
            ((lp + POOL_QUEUES) as *mut u64).write_volatile(lq as u64);
            ((lp + POOL_TOP_PRIORITY) as *mut i32).write_volatile(0);
            ((mp + POOL_LINKED) as *mut u64).write_volatile(lp as u64);
            ((sl + SLOT_POOL) as *mut u64).write_volatile(mp as u64);
            // Empty queue: dequeue=0, seq[0]=0 -> not published.
            assert!(!linked_job_waiting(sl));
            // Publish item at dequeue=0: seq[0]=1.
            ((lq + QUEUE_SEQS) as *mut u32).write_volatile(1);
            assert!(linked_job_waiting(sl));
        }
    }
}
