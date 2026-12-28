//! `LARP_SUBMIT_AHEAD` (default ON when `crate::host::late()` is active; `0`,
//! `off`, `false`, or `no` disables): offloads title queue submissions and
//! subsequent queue `Signal`/`Wait` calls onto a dedicated layer thread
//! (`larp-submit-ahead`), preserving strict FIFO call order while letting the
//! title's `ExecuteCommandLists` return as soon as host command lists are
//! detached.
//!
//! Adapted from LarpCity PR #5706 / `recompdev/tequila` `submitahead.rs`
//! (GPL-3.0-or-later).
//!
//! Drain boundaries (`drain`) where the calling thread waits until every call
//! queued so far has executed:
//! - `PresentX` (before `release_held_at_present`)
//! - Final `Queue::Release` (before destroying the `Queue` box or locking `RELEASING`)
//! - Blocking `Fence::SetEventOnCompletion` with a null event handle
//! - Null-queue `ExecuteCommandLists`

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Relaxed, Release}};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant};

/// Bounded queue depth sized above heavy combat/driving submission bursts.
const MOST_QUEUED: usize = 128;
/// Maximum consecutive calls pulled under one lock acquisition.
const CALL_GROUP_MOST: usize = MOST_QUEUED;
/// Microseconds the idle worker spins before parking on `GIVEN`.
const IDLE_SPIN: Duration = Duration::from_micros(500);
/// Consecutive dry spins before disabling spin until a rapid wake arrives.
const MISSES_TO_PARK: u32 = 4;
/// Park duration at or below which spin-before-park re-arms.
const REARM: Duration = Duration::from_millis(2);
/// Microseconds a drain spins on lock-free `DONE` before blocking on `RAN`.
const DRAIN_SPIN: Duration = Duration::from_micros(50);
const PREP_MIN_LISTS: usize = 8;

/// Why a caller drained the submit-ahead worker.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drain {
    Present = 0,
    QueueRelease = 1,
    FenceWait = 2,
    NullQueue = 3,
}

type PrepSlot = Arc<Prewait<crate::queue::Ahead, (crate::queue::Ahead, crate::host::AheadPrep)>>;

enum Work {
    Lists(crate::queue::Ahead),
    Prepare(PrepSlot),
    Fence(crate::queue::FenceCall),
    #[cfg(test)]
    Call(Box<dyn FnOnce() + Send>),
}

struct Prewait<T, U> {
    stage: Mutex<Stage<T, U>>,
    ready: AtomicBool,
    changed: Condvar,
}

enum Stage<T, U> { Closed(T), Ahead, Made(U), Worker, Gone }
enum Turn<T, U> { Made(U), Closed(T) }

impl<T, U> Prewait<T, U> {
    fn new(closed: T) -> Self {
        Self { stage: Mutex::new(Stage::Closed(closed)), ready: AtomicBool::new(false), changed: Condvar::new() }
    }
    fn stage(&self) -> MutexGuard<'_, Stage<T, U>> {
        self.stage.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn claim(&self) -> Option<T> {
        let mut stage = self.stage();
        loop {
            match std::mem::replace(&mut *stage, Stage::Ahead) {
                Stage::Closed(closed) => return Some(closed),
                Stage::Worker => { *stage = Stage::Worker; stage = self.changed.wait(stage).unwrap_or_else(|e| e.into_inner()); }
                other => { *stage = other; return None; }
            }
        }
    }
    fn made(&self, made: U) {
        let mut stage = self.stage();
        *stage = Stage::Made(made);
        self.ready.store(true, Release);
        drop(stage);
        self.changed.notify_one();
    }
    fn take(&self) -> Turn<T, U> {
        let mut stage = self.stage();
        let mut spun = false;
        loop {
            match std::mem::replace(&mut *stage, Stage::Gone) {
                Stage::Closed(closed) => { *stage = Stage::Worker; return Turn::Closed(closed); }
                Stage::Made(made) => return Turn::Made(made),
                Stage::Ahead => {
                    *stage = Stage::Ahead;
                    if !spun {
                        spun = true;
                        drop(stage);
                        spin_until(Duration::from_micros(20), || self.ready.load(Acquire));
                        stage = self.stage();
                    } else {
                        stage = self.changed.wait(stage).unwrap_or_else(|e| e.into_inner());
                    }
                }
                Stage::Worker | Stage::Gone => unreachable!("Prewait slot taken twice"),
            }
        }
    }
    fn waited(&self) {
        *self.stage() = Stage::Gone;
        self.changed.notify_one();
    }
}

static OFFERED: Mutex<VecDeque<PrepSlot>> = Mutex::new(VecDeque::new());
static OFFER: Condvar = Condvar::new();

fn prewait_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let enabled = parse_default_on(std::env::var("LARP_SUBMIT_AHEAD_PREWAIT").ok().as_deref());
        let started = enabled && match std::thread::Builder::new().name("larp-submit-translate".into()).spawn(prep_worker) {
            Ok(_) => true,
            Err(e) => { tracing::warn!(error = %e, "submit ahead: failed to spawn larp-submit-translate"); false }
        };
        tracing::info!(on = started, "perf: background submission pre-preparation thread (LARP_SUBMIT_AHEAD_PREWAIT, 0: off)");
        started
    })
}

fn prep_worker() {
    WORKER.set(true);
    crate::host::frame_thread();
    loop {
        let slot = {
            let mut offered = OFFERED.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(slot) = offered.pop_front() { break slot; }
                offered = OFFER.wait(offered).unwrap_or_else(|e| e.into_inner());
            }
        };
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let Some(ahead) = slot.claim() else { return };
            let prep = ahead.prepare();
            slot.made((ahead, prep));
        })).is_err() {
            tracing::error!("submit ahead: larp-submit-translate panicked; aborting");
            std::process::abort();
        }
    }
}

struct Line {
    queue: VecDeque<(Work, Instant)>,
    pushed: u64,
    done: u64,
    /// Sorted ascending target `pushed` counts of currently waiting drains.
    drains: Vec<u64>,
    blocked_producers: usize,
    parked: bool,
}

impl Line {
    const fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            pushed: 0,
            done: 0,
            drains: Vec::new(),
            blocked_producers: 0,
            parked: false,
        }
    }

    fn register_drain(&mut self, target: u64) {
        if let Err(pos) = self.drains.binary_search(&target) {
            self.drains.insert(pos, target);
            DRAIN_AT.store(self.drains[0], Release);
        }
    }

    /// Removes all drain targets satisfied by `self.done`; returns `true` if any woke.
    fn finish_drains(&mut self) -> bool {
        let before = self.drains.len();
        while self.drains.first().is_some_and(|&t| t <= self.done) {
            self.drains.remove(0);
        }
        if self.drains.len() != before {
            DRAIN_AT.store(self.drains.first().copied().unwrap_or(0), Release);
            return true;
        }
        false
    }
}

static LINE: Mutex<Line> = Mutex::new(Line::new());
static GIVEN: Condvar = Condvar::new();
static RAN: Condvar = Condvar::new();
static ROOM: Condvar = Condvar::new();
static PUSHED: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
/// Earliest waiting drain target (0 when no drain is parked).
static DRAIN_AT: AtomicU64 = AtomicU64::new(0);
static STARTED: Once = Once::new();
static LIVE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static WORKER: Cell<bool> = const { Cell::new(false) };
}

// Periodic telemetry counters (reported alongside the 5 s frame line).
const CALLS: usize = 0;
const LISTS: usize = 1;
const FENCES: usize = 2;
const TAKE_US: usize = 3;
const RUN_US: usize = 4;
const DELAY_US: usize = 5;
const PARKS: usize = 6;
const SPUN: usize = 7;
const DRAINS: usize = 8;
const DRAIN_US: usize = 9;
const DRAIN_SPUN: usize = 10;
const FULL: usize = 11;
const PREP_OFFERED: usize = 12;
const PREP_HIT: usize = 13;
static COUNTS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];

#[inline]
fn add(i: usize, n: u64) {
    COUNTS[i].fetch_add(n, Relaxed);
}

#[inline]
fn take_count(i: usize) -> u64 {
    COUNTS[i].swap(0, Relaxed)
}

fn lock() -> MutexGuard<'static, Line> {
    LINE.lock().unwrap_or_else(|e| e.into_inner())
}

fn parse_default_on(raw: Option<&str>) -> bool {
    !raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Whether `LARP_SUBMIT_AHEAD` is enabled for this run.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        if !crate::host::late() {
            tracing::info!("submit ahead: disabled because late flights are off (LARP_SUBMIT_AHEAD)");
            return false;
        }
        let enabled = parse_default_on(std::env::var("LARP_SUBMIT_AHEAD").ok().as_deref());
        tracing::info!(
            on = enabled,
            "perf: async command-list submission thread (LARP_SUBMIT_AHEAD, 0: off)"
        );
        enabled
    })
}

/// Whether the worker has been started and has calls not yet known finished.
/// Callers on the worker thread itself see `false` so nested operations run inline.
#[inline]
pub(crate) fn busy() -> bool {
    if !LIVE.load(Acquire) || WORKER.get() {
        return false;
    }
    PUSHED.load(Acquire) != DONE.load(Acquire)
}

fn ensure_started() -> bool {
    STARTED.call_once(|| {
        match std::thread::Builder::new()
            .name("larp-submit-ahead".into())
            .spawn(worker)
        {
            Ok(_) => LIVE.store(true, Release),
            Err(e) => tracing::warn!(error = %e, "submit ahead: failed to spawn larp-submit-ahead; running inline"),
        }
    });
    LIVE.load(Acquire)
}

fn push(work: Work, began: Instant) -> bool {
    if !ensure_started() {
        run(work);
        return false;
    }
    let mut line = lock();
    if line.queue.len() >= MOST_QUEUED {
        add(FULL, 1);
        line.blocked_producers += 1;
        while line.queue.len() >= MOST_QUEUED {
            line = ROOM.wait(line).unwrap_or_else(|e| e.into_inner());
        }
        line.blocked_producers -= 1;
    }
    line.queue.push_back((work, began));
    line.pushed += 1;
    PUSHED.store(line.pushed, Release);
    let wake = line.parked;
    drop(line);
    if wake {
        GIVEN.notify_one();
    }
    true
}

/// Enqueues a detached title submission onto `larp-submit-ahead`.
pub(crate) fn push_lists(ahead: crate::queue::Ahead, began: Instant) {
    add(CALLS, 1);
    add(LISTS, ahead.lists() as u64);
    if ahead.head_len() >= PREP_MIN_LISTS && prewait_enabled() {
        add(PREP_OFFERED, 1);
        let slot = Arc::new(Prewait::new(ahead));
        { OFFERED.lock().unwrap_or_else(|e| e.into_inner()).push_back(slot.clone()); }
        OFFER.notify_one();
        push(Work::Prepare(slot), began);
    } else {
        push(Work::Lists(ahead), began);
    }
    add(TAKE_US, began.elapsed().as_micros() as u64);
}

/// Enqueues a queue `Signal` or `Wait` in strict FIFO order behind pending submissions.
pub(crate) fn push_fence(call: crate::queue::FenceCall) {
    add(FENCES, 1);
    push(Work::Fence(call), Instant::now());
}

/// Waits until every call enqueued before this point has finished executing.
pub(crate) fn drain(_why: Drain) {
    if !busy() || WORKER.get() {
        return;
    }
    let began = Instant::now();
    let target = PUSHED.load(Acquire);
    if spin_until(DRAIN_SPIN, || DONE.load(Acquire) >= target) {
        add(DRAIN_SPUN, 1);
        add(DRAINS, 1);
        add(DRAIN_US, began.elapsed().as_micros() as u64);
        return;
    }
    let mut line = lock();
    let target = line.pushed;
    if line.done < target {
        line.register_drain(target);
        while line.done < target {
            line = RAN.wait(line).unwrap_or_else(|e| e.into_inner());
        }
    }
    drop(line);
    add(DRAINS, 1);
    add(DRAIN_US, began.elapsed().as_micros() as u64);
}

/// Whether `worker()` should publish `done` mid-group to wake a waiting drain early.
#[inline]
fn finish_early(drain_at: u64, base: u64, ran: u64, left: bool) -> bool {
    left && drain_at != 0 && drain_at <= base.saturating_add(ran)
}

fn spin_until(limit: Duration, mut ready: impl FnMut() -> bool) -> bool {
    if ready() {
        return true;
    }
    let started = Instant::now();
    loop {
        for _ in 0..32 {
            if ready() {
                return true;
            }
            std::hint::spin_loop();
        }
        if started.elapsed() >= limit {
            return ready();
        }
    }
}

struct Spin {
    on: bool,
    misses: u32,
}

impl Spin {
    const fn new() -> Self {
        Self { on: true, misses: 0 }
    }

    fn spun(&mut self, found: bool) {
        if found {
            self.misses = 0;
        } else {
            self.misses = self.misses.saturating_add(1);
            if self.misses >= MISSES_TO_PARK {
                self.on = false;
                self.misses = 0;
            }
        }
    }

    fn woke_after(&mut self, parked: Duration) {
        if parked <= REARM {
            self.on = true;
            self.misses = 0;
        }
    }
}

fn run(work: Work) {
    match work {
        Work::Lists(ahead) => ahead.run(None),
        Work::Prepare(slot) => match slot.take() {
            Turn::Made((ahead, prep)) => { add(PREP_HIT, 1); ahead.run(Some(prep)); }
            Turn::Closed(ahead) => { slot.waited(); ahead.run(None); }
        },
        Work::Fence(call) => call.run(),
        #[cfg(test)]
        Work::Call(f) => f(),
    }
}

fn boost_worker() {
    crate::host::frame_thread();
    // SAFETY: GetCurrentThread returns a valid pseudo-handle for this thread.
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
        if let Err(error) = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) {
            tracing::warn!(%error, "submit ahead: could not raise larp-submit-ahead priority");
        }
    }
}

fn worker() {
    WORKER.set(true);
    boost_worker();
    let mut group: Vec<(Work, Instant)> = Vec::with_capacity(CALL_GROUP_MOST);
    let mut spin = Spin::new();
    let mut looked = false;
    let mut line = lock();
    line.queue.reserve(MOST_QUEUED);
    loop {
        while group.len() < CALL_GROUP_MOST {
            let Some(item) = line.queue.pop_front() else {
                break;
            };
            group.push(item);
        }
        if group.is_empty() {
            if !looked && spin.on {
                let idle_at = line.pushed;
                drop(line);
                let found = spin_until(IDLE_SPIN, || PUSHED.load(Acquire) != idle_at);
                spin.spun(found);
                add(SPUN, u64::from(found));
                looked = true;
                line = lock();
                continue;
            }
            looked = true;
            line.parked = true;
            let parked = Instant::now();
            line = GIVEN.wait(line).unwrap_or_else(|e| e.into_inner());
            line.parked = false;
            spin.woke_after(parked.elapsed());
            add(PARKS, 1);
            continue;
        }
        looked = false;
        let needs_room = line.blocked_producers != 0;
        let mut base = line.done;
        drop(line);
        if needs_room {
            if group.len() > 1 {
                ROOM.notify_all();
            } else {
                ROOM.notify_one();
            }
        }
        let total = group.len();
        let (mut run_us, mut delay_us, mut ran) = (0u64, 0u64, 0u64);
        for (idx, (work, at)) in group.drain(..).enumerate() {
            let began = Instant::now();
            delay_us += began.duration_since(at).as_micros() as u64;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(work))).is_err() {
                tracing::error!("submit ahead (LARP_SUBMIT_AHEAD): queued call panicked on worker; aborting");
                std::process::abort();
            }
            run_us += began.elapsed().as_micros() as u64;
            ran += 1;
            let left = idx + 1 < total;
            if finish_early(DRAIN_AT.load(Acquire), base, ran, left) {
                let mut mid = lock();
                mid.done += ran;
                DONE.store(mid.done, Release);
                base = mid.done;
                ran = 0;
                if mid.finish_drains() {
                    RAN.notify_all();
                }
            }
        }
        add(RUN_US, run_us);
        add(DELAY_US, delay_us);
        line = lock();
        if ran > 0 {
            line.done += ran;
            DONE.store(line.done, Release);
        }
        if line.finish_drains() || line.queue.is_empty() {
            RAN.notify_all();
        }
    }
}

/// Logs periodic submit-ahead summary alongside the frame line when active.
pub(crate) fn line(frames: f64) {
    let calls = take_count(CALLS);
    if calls == 0 || frames <= 0.0 {
        return;
    }
    let lists = take_count(LISTS);
    let fences = take_count(FENCES);
    let take_ms = take_count(TAKE_US) as f64 / 1000.0 / frames;
    let run_ms = take_count(RUN_US) as f64 / 1000.0 / frames;
    let delay_us = take_count(DELAY_US) / (calls + fences).max(1);
    let parks = take_count(PARKS);
    let spun = take_count(SPUN);
    let drains = take_count(DRAINS);
    let drain_ms = take_count(DRAIN_US) as f64 / 1000.0 / frames;
    let drain_spun = take_count(DRAIN_SPUN);
    let full = take_count(FULL);
    let prep_offered = take_count(PREP_OFFERED);
    let prep_hit = take_count(PREP_HIT);
    tracing::info!(
        "  submit ahead: {:.1} submits ({:.1} lists, {:.1} fences)/frame; detach {:.2} ms, worker {:.2} ms, \
         drain {:.2} ms ({drains}, spun {drain_spun}); avg queue delay {delay_us} us; parks {parks}, spun {spun}, full {full}; prewait {prep_hit}/{prep_offered}",
        calls as f64 / frames,
        lists as f64 / frames,
        fences as f64 / frames,
        take_ms,
        run_ms,
        drain_ms,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn parse_default_on_handles_switches() {
        assert!(parse_default_on(None));
        assert!(parse_default_on(Some("")));
        assert!(parse_default_on(Some("1")));
        assert!(parse_default_on(Some("on")));
        for off in ["0", "off", "FALSE", "no", " 0 "] {
            assert!(!parse_default_on(Some(off)), "{off}");
        }
    }

    #[test]
    fn prewait_handoff_supports_helper_first_and_worker_first_orderings() {
        let s1: Prewait<u32, u32> = Prewait::new(7);
        assert_eq!(s1.claim(), Some(7));
        s1.made(70);
        assert!(matches!(s1.take(), Turn::Made(70)));
        let s2: Prewait<u32, u32> = Prewait::new(9);
        assert!(matches!(s2.take(), Turn::Closed(9)));
        s2.waited();
        assert_eq!(s2.claim(), None);
    }

    #[test]
    fn finish_early_wakes_mid_group_drains_only_when_target_met_with_work_remaining() {
        assert!(!finish_early(0, 10, 2, true));
        assert!(!finish_early(13, 10, 2, true));
        assert!(finish_early(12, 10, 2, true));
        assert!(finish_early(11, 10, 2, true));
        assert!(!finish_early(12, 10, 2, false));
    }

    #[test]
    fn spin_backs_off_after_dry_misses_and_rearms_on_rapid_wake() {
        let mut s = Spin::new();
        assert!(s.on);
        for _ in 0..MISSES_TO_PARK - 1 {
            s.spun(false);
            assert!(s.on);
        }
        s.spun(false);
        assert!(!s.on);
        s.woke_after(REARM + Duration::from_millis(5));
        assert!(!s.on);
        s.woke_after(REARM);
        assert!(s.on);
    }

    #[test]
    fn worker_executes_strictly_fifo_and_drain_waits_for_all() {
        let order = Arc::new(Mutex::new(Vec::new()));
        for i in 0..32u32 {
            let log = order.clone();
            push(
                Work::Call(Box::new(move || {
                    log.lock().unwrap().push(i);
                })),
                Instant::now(),
            );
        }
        drain(Drain::Present);
        assert!(!busy());
        let got = order.lock().unwrap().clone();
        assert_eq!(got, (0..32u32).collect::<Vec<_>>());
    }
}
