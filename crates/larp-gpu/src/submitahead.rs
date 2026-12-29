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
const PREP_MIN_LISTS: usize = 4;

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
    Prepare(usize, PrepSlot),
    Fence(crate::queue::FenceCall),
    #[cfg(test)]
    Call(Box<dyn FnOnce() + Send>),
}

impl Work {
    #[inline]
    fn lists_queue(&self) -> Option<usize> {
        match self {
            Work::Lists(a) => Some(a.queue()),
            Work::Prepare(q, _) => Some(*q),
            _ => None,
        }
    }

    #[inline]
    fn signal_queue(&self) -> Option<usize> {
        match self {
            Work::Fence(f) => f.signal_queue(),
            _ => None,
        }
    }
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
    /// Atomically claims a `Closed` slot for coalescing without blocking.
    /// Returns `None` if `prep_worker` has already claimed or finished it, or
    /// if `pred` returns `false` (leaving the slot intact in all `None` cases).
    fn try_claim_for_merge_if(&self, pred: impl FnOnce(&T) -> bool) -> Option<T> {
        let mut stage = self.stage();
        match &*stage {
            Stage::Closed(closed) if pred(closed) => {
                let Stage::Closed(closed) = std::mem::replace(&mut *stage, Stage::Gone) else {
                    unreachable!();
                };
                drop(stage);
                self.changed.notify_one();
                Some(closed)
            }
            _ => None,
        }
    }

    /// Atomically claims two distinct `Closed` slots (in FIFO queue order) for
    /// coalescing without blocking. Leaves both slots intact on failure.
    fn try_claim_pair_for_merge(
        first: &Arc<Self>,
        second: &Arc<Self>,
        pred: impl FnOnce(&T, &T) -> bool,
    ) -> Option<(T, T)> {
        if Arc::ptr_eq(first, second) {
            return None;
        }
        let mut s1 = first.stage();
        let Stage::Closed(ref a) = *s1 else {
            return None;
        };
        let mut s2 = second.stage();
        let Stage::Closed(ref b) = *s2 else {
            return None;
        };
        if !pred(a, b) {
            return None;
        }
        let Stage::Closed(a) = std::mem::replace(&mut *s1, Stage::Gone) else {
            unreachable!();
        };
        let Stage::Closed(b) = std::mem::replace(&mut *s2, Stage::Gone) else {
            unreachable!();
        };
        drop(s2);
        drop(s1);
        first.changed.notify_one();
        second.changed.notify_one();
        Some((a, b))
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

fn coalesce_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        // Default OFF: `Host::submit_held` enforces a per-submission deferred-refresh /
        // snapshot / copyback boundary, so merging across same-queue `Signal` breaks
        // lighting whenever `coalesced > 0`. Opt-in via `LARP_SUBMIT_COALESCE=1`.
        let enabled = parse_default_off(std::env::var("LARP_SUBMIT_COALESCE").ok().as_deref());
        tracing::info!(on = enabled, "perf: adjacent same-queue submission coalescing (LARP_SUBMIT_COALESCE, 1: on)");
        enabled
    })
}

fn boost_prep_worker() {
    crate::host::frame_thread();
    // SAFETY: GetCurrentThread returns a valid pseudo-handle for this thread.
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL};
        if let Err(error) = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL) {
            tracing::warn!(%error, "submit ahead: could not raise larp-submit-translate priority");
        }
    }
}

fn prep_worker() {
    WORKER.set(true);
    boost_prep_worker();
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
const COALESCED: usize = 14;
static COUNTS: [AtomicU64; 15] = [const { AtomicU64::new(0) }; 15];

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

fn parse_default_off(raw: Option<&str>) -> bool {
    raw.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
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
        let q = ahead.queue();
        let slot = Arc::new(Prewait::new(ahead));
        { OFFERED.lock().unwrap_or_else(|e| e.into_inner()).push_back(slot.clone()); }
        OFFER.notify_one();
        push(Work::Prepare(q, slot), began);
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

fn try_coalesce(first: &mut Work, second: Work) -> Result<(), Work> {
    match (first, second) {
        (Work::Lists(a), Work::Lists(b)) => match a.try_merge(b) {
            Ok(()) => Ok(()),
            Err(b) => Err(Work::Lists(b)),
        },
        (Work::Lists(a), Work::Prepare(q_b, slot_b)) => {
            if let Some(b) = slot_b.try_claim_for_merge_if(|b| a.can_merge(b)) {
                let _ = a.try_merge(b);
                Ok(())
            } else {
                Err(Work::Prepare(q_b, slot_b))
            }
        }
        (first_slot @ Work::Prepare(..), Work::Lists(b)) => {
            let Work::Prepare(_, slot_a) = &*first_slot else { unreachable!() };
            if let Some(mut a) = slot_a.try_claim_for_merge_if(|a| a.can_merge(&b)) {
                let _ = a.try_merge(b);
                *first_slot = Work::Lists(a);
                Ok(())
            } else {
                Err(Work::Lists(b))
            }
        }
        (first_slot @ Work::Prepare(..), Work::Prepare(q_b, slot_b)) => {
            let Work::Prepare(_, slot_a) = &*first_slot else { unreachable!() };
            if let Some((mut a, b)) = Prewait::try_claim_pair_for_merge(slot_a, &slot_b, |a, b| a.can_merge(b)) {
                let _ = a.try_merge(b);
                *first_slot = Work::Lists(a);
                Ok(())
            } else {
                Err(Work::Prepare(q_b, slot_b))
            }
        }
        (_, other) => Err(other),
    }
}

/// Coalesces compatible `Lists`/`Prepare` entries on the same queue, including
/// across pure same-queue `FenceCall::Signal` calls (deferred strictly behind
/// the merged submission in original FIFO order).
///
/// Invariants:
/// - Never reorders across `FenceCall::Wait` or cross-queue `Signal`.
/// - Every `Signal` still runs strictly after every `Lists` it originally followed.
/// - `sum(done_credit) == input.len()` always holds.
/// - When a `Lists` hops over deferred signals, its `done_credit` attaches to
///   the last deferred signal so mid-group `finish_early` wakes never report a
///   deferred `Signal` as complete before it executes.
fn coalesce_group_with<T>(
    input: &mut Vec<(T, Instant)>,
    out: &mut Vec<(T, Instant, u64)>,
    deferred_signals: &mut Vec<(T, Instant, u64)>,
    enabled: bool,
    lists_queue: impl Fn(&T) -> Option<usize>,
    signal_queue: impl Fn(&T) -> Option<usize>,
    mut merge: impl FnMut(&mut T, T) -> Result<(), T>,
) -> u64 {
    out.clear();
    deferred_signals.clear();
    let mut coalesced = 0u64;
    for (work, at) in input.drain(..) {
        if enabled
            && let Some(prev) = out.last_mut()
            && let Some(q) = lists_queue(&prev.0)
        {
            if signal_queue(&work) == Some(q) {
                deferred_signals.push((work, at, 1));
                continue;
            }
            if lists_queue(&work).is_some() {
                match merge(&mut prev.0, work) {
                    Ok(()) => {
                        if let Some(last_sig) = deferred_signals.last_mut() {
                            last_sig.2 += 1;
                        } else {
                            prev.2 += 1;
                        }
                        coalesced += 1;
                        continue;
                    }
                    Err(work) => {
                        out.append(deferred_signals);
                        out.push((work, at, 1));
                        continue;
                    }
                }
            }
        }
        out.append(deferred_signals);
        out.push((work, at, 1));
    }
    out.append(deferred_signals);
    coalesced
}

fn coalesce_group(
    input: &mut Vec<(Work, Instant)>,
    out: &mut Vec<(Work, Instant, u64)>,
    deferred_signals: &mut Vec<(Work, Instant, u64)>,
    enabled: bool,
) -> u64 {
    coalesce_group_with(
        input,
        out,
        deferred_signals,
        enabled,
        Work::lists_queue,
        Work::signal_queue,
        try_coalesce,
    )
}

fn run(work: Work) {
    match work {
        Work::Lists(ahead) => ahead.run(None),
        Work::Prepare(_, slot) => match slot.take() {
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
    let mut merged: Vec<(Work, Instant, u64)> = Vec::with_capacity(CALL_GROUP_MOST);
    let mut deferred_signals: Vec<(Work, Instant, u64)> = Vec::with_capacity(CALL_GROUP_MOST);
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
        let coalesced = coalesce_group(&mut group, &mut merged, &mut deferred_signals, coalesce_enabled());
        if coalesced > 0 {
            add(COALESCED, coalesced);
        }
        let total = merged.len();
        let (mut run_us, mut delay_us, mut ran) = (0u64, 0u64, 0u64);
        for (idx, (work, at, merged_count)) in merged.drain(..).enumerate() {
            let began = Instant::now();
            delay_us += began.duration_since(at).as_micros() as u64;
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(work))).is_err() {
                tracing::error!("submit ahead (LARP_SUBMIT_AHEAD): queued call panicked on worker; aborting");
                std::process::abort();
            }
            run_us += began.elapsed().as_micros() as u64;
            ran += merged_count;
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
    let coalesced = take_count(COALESCED);
    tracing::info!(
        "  submit ahead: {:.1} submits ({:.1} lists, {:.1} fences)/frame; detach {:.2} ms, worker {:.2} ms, \
         drain {:.2} ms ({drains}, spun {drain_spun}); avg queue delay {delay_us} us; parks {parks}, spun {spun}, full {full}; prewait {prep_hit}/{prep_offered}; coalesced {coalesced}",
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
        assert!(!parse_default_off(None));
        assert!(!parse_default_off(Some("")));
        assert!(!parse_default_off(Some("0")));
        assert!(!parse_default_off(Some("off")));
        for on in ["1", "on", "TRUE", "yes", " 1 "] {
            assert!(parse_default_off(Some(on)), "{on}");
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

        // try_claim_for_merge_if leaves non-matching and already-claimed slots intact.
        let s3: Prewait<u32, u32> = Prewait::new(11);
        assert_eq!(s3.try_claim_for_merge_if(|&v| v == 12), None);
        assert_eq!(s3.try_claim_for_merge_if(|&v| v == 11), Some(11));
        assert_eq!(s3.claim(), None);

        let s4: Prewait<u32, u32> = Prewait::new(21);
        assert_eq!(s4.claim(), Some(21));
        assert_eq!(s4.try_claim_for_merge_if(|_| true), None);
        s4.made(210);
        assert_eq!(s4.try_claim_for_merge_if(|_| true), None);
        assert!(matches!(s4.take(), Turn::Made(210)));

        // Pair claiming succeeds only when both are Closed and predicate passes.
        let a: Arc<Prewait<u32, u32>> = Arc::new(Prewait::new(1));
        let b: Arc<Prewait<u32, u32>> = Arc::new(Prewait::new(2));
        assert_eq!(Prewait::try_claim_pair_for_merge(&a, &a, |_, _| true), None);
        assert_eq!(Prewait::try_claim_pair_for_merge(&a, &b, |x, y| *x == *y), None);
        assert_eq!(Prewait::try_claim_pair_for_merge(&a, &b, |x, y| *x + 1 == *y), Some((1, 2)));
        assert_eq!(a.claim(), None);
        assert_eq!(b.claim(), None);
    }

    #[test]
    fn coalesce_rules_and_done_accounting() {
        use crate::queue::{ahead_can_merge, merge_order};

        // Compatible same-queue submissions merge with shifted order indices.
        assert!(ahead_can_merge(1, 1, true, true, false, false, false));
        let mut order = vec![0usize, 1];
        merge_order(&mut order, vec![0, 2, 1], 2);
        assert_eq!(order, vec![0, 1, 2, 4, 3]);

        // Never merge across different queues, parts, heapahead on second, or empty heads.
        assert!(!ahead_can_merge(1, 2, true, true, false, false, false));
        assert!(!ahead_can_merge(1, 1, false, true, false, false, false));
        assert!(!ahead_can_merge(1, 1, true, false, false, false, false));
        assert!(!ahead_can_merge(1, 1, true, true, true, false, false));
        assert!(!ahead_can_merge(1, 1, true, true, false, true, false));
        assert!(!ahead_can_merge(1, 1, true, true, false, false, true));

        // Coalescing preserves exact total `merged_count` so DONE == PUSHED and never merges across Fence.
        #[derive(Debug, PartialEq)]
        enum Fake {
            Lists { q: usize, ids: Vec<usize>, parts_empty: bool, heapahead: bool },
            Fence(u64),
        }
        let items = vec![
            Fake::Lists { q: 1, ids: vec![1, 2], parts_empty: true, heapahead: false },
            Fake::Lists { q: 1, ids: vec![3], parts_empty: true, heapahead: false },
            Fake::Fence(99),
            Fake::Lists { q: 1, ids: vec![4], parts_empty: true, heapahead: false },
            Fake::Lists { q: 2, ids: vec![5], parts_empty: true, heapahead: false },
            Fake::Lists { q: 2, ids: vec![6], parts_empty: true, heapahead: true },
            Fake::Lists { q: 2, ids: vec![7], parts_empty: false, heapahead: false },
            Fake::Lists { q: 2, ids: vec![8], parts_empty: true, heapahead: false },
        ];
        let pushed = items.len() as u64;
        let mut out: Vec<(Fake, u64)> = Vec::new();
        let mut coalesced = 0u64;
        for item in items {
            if let (Some((Fake::Lists { q: qa, ids, parts_empty: pa, .. }, count)), Fake::Lists { q: qb, ids: ids_b, parts_empty: pb, heapahead: hb }) =
                (out.last_mut(), &item)
            {
                if ahead_can_merge(*qa, *qb, *pa, *pb, *hb, ids.is_empty(), ids_b.is_empty()) {
                    ids.extend_from_slice(ids_b);
                    *count += 1;
                    coalesced += 1;
                    continue;
                }
            }
            out.push((item, 1));
        }
        assert_eq!(coalesced, 1);
        assert_eq!(out.iter().map(|(_, c)| *c).sum::<u64>(), pushed);
        assert_eq!(out.len(), 7);
        assert_eq!(out[0].0, Fake::Lists { q: 1, ids: vec![1, 2, 3], parts_empty: true, heapahead: false });
        assert_eq!(out[0].1, 2);
        assert_eq!(out[1].0, Fake::Fence(99));
    }

    #[test]
    fn coalesce_across_same_queue_signals_preserves_order_and_credits() {
        use crate::queue::ahead_can_merge;

        #[derive(Debug, PartialEq)]
        enum Item {
            Lists { q: usize, ids: Vec<usize>, parts_empty: bool, heapahead: bool },
            Signal { q: usize, id: u64 },
            Wait { q: usize, id: u64 },
        }

        fn run_case(items: Vec<Item>) -> (Vec<(Item, u64)>, u64) {
            let now = Instant::now();
            let input_len = items.len() as u64;
            let mut input: Vec<(Item, Instant)> = items.into_iter().map(|i| (i, now)).collect();
            let mut out = Vec::new();
            let mut deferred = Vec::new();
            let coalesced = coalesce_group_with(
                &mut input,
                &mut out,
                &mut deferred,
                true,
                |it| match it {
                    Item::Lists { q, .. } => Some(*q),
                    _ => None,
                },
                |it| match it {
                    Item::Signal { q, .. } => Some(*q),
                    _ => None,
                },
                |first, second| match (first, second) {
                    (
                        Item::Lists { q: qa, ids: ids_a, parts_empty: pa, .. },
                        Item::Lists { q: qb, ids: ids_b, parts_empty: pb, heapahead: hb },
                    ) if ahead_can_merge(*qa, qb, *pa, pb, hb, ids_a.is_empty(), ids_b.is_empty()) => {
                        ids_a.extend(ids_b);
                        Ok(())
                    }
                    (_, other) => Err(other),
                },
            );
            assert!(deferred.is_empty());
            assert_eq!(out.iter().map(|(_, _, c)| *c).sum::<u64>(), input_len);
            (out.into_iter().map(|(it, _, c)| (it, c)).collect(), coalesced)
        }

        // Case 1: [Lists(A, q1), Signal(S1, q1), Lists(B, q1), Signal(S2, q1)]
        // -> [Lists(A+B, q1), Signal(S1, q1), Signal(S2, q1)] with exact FIFO signals
        // and deferred credit on S1 so finish_early never reports S1 complete early.
        let (out, coalesced) = run_case(vec![
            Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 10 },
            Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 20 },
        ]);
        assert_eq!(coalesced, 1);
        assert_eq!(
            out,
            vec![
                (Item::Lists { q: 1, ids: vec![1, 2], parts_empty: true, heapahead: false }, 1),
                (Item::Signal { q: 1, id: 10 }, 2),
                (Item::Signal { q: 1, id: 20 }, 1),
            ]
        );

        // Case 1b: Three lists merged across two interleaved signals keep FIFO order and credits.
        let (out, coalesced) = run_case(vec![
            Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 10 },
            Item::Signal { q: 1, id: 11 },
            Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false },
            Item::Lists { q: 1, ids: vec![3], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 12 },
        ]);
        assert_eq!(coalesced, 2);
        assert_eq!(
            out,
            vec![
                (Item::Lists { q: 1, ids: vec![1, 2, 3], parts_empty: true, heapahead: false }, 1),
                (Item::Signal { q: 1, id: 10 }, 1),
                (Item::Signal { q: 1, id: 11 }, 3),
                (Item::Signal { q: 1, id: 12 }, 1),
            ]
        );

        // Case 2: Never coalesce across Wait.
        let (out, coalesced) = run_case(vec![
            Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 10 },
            Item::Wait { q: 1, id: 99 },
            Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false },
        ]);
        assert_eq!(coalesced, 0);
        assert_eq!(
            out,
            vec![
                (Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false }, 1),
                (Item::Signal { q: 1, id: 10 }, 1),
                (Item::Wait { q: 1, id: 99 }, 1),
                (Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false }, 1),
            ]
        );

        // Case 3: Never coalesce across a Signal on a different queue.
        let (out, coalesced) = run_case(vec![
            Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false },
            Item::Signal { q: 2, id: 10 },
            Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false },
        ]);
        assert_eq!(coalesced, 0);
        assert_eq!(
            out,
            vec![
                (Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false }, 1),
                (Item::Signal { q: 2, id: 10 }, 1),
                (Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: false }, 1),
            ]
        );

        // Case 4: Incompatible second Lists (heapahead=true) flushes S1 before B without reordering.
        let (out, coalesced) = run_case(vec![
            Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false },
            Item::Signal { q: 1, id: 10 },
            Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: true },
        ]);
        assert_eq!(coalesced, 0);
        assert_eq!(
            out,
            vec![
                (Item::Lists { q: 1, ids: vec![1], parts_empty: true, heapahead: false }, 1),
                (Item::Signal { q: 1, id: 10 }, 1),
                (Item::Lists { q: 1, ids: vec![2], parts_empty: true, heapahead: true }, 1),
            ]
        );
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
