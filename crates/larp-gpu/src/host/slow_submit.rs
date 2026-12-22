use std::cell::Cell;
use std::marker::PhantomData;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};
use std::time::{Duration, Instant};

use crate::submitzones::Place;

const DEFAULT_MS: u64 = 12;
const STAGES: usize = 19;
const NAMES: [&str; STAGES] = [
    "sweep",
    "lock",
    "plan",
    "blocked",
    "begin",
    "ask_once",
    "steps",
    "preludes",
    "flush",
    "snapshots",
    "pieces_send",
    "texture_send",
    "small_send",
    "card_before",
    "execute",
    "after",
    "sync",
    "most",
    "other",
];
const SHOWN: usize = 5;
const GAP: Duration = Duration::from_millis(250);
const QUEUED: usize = 16;

fn stage(place: Place) -> usize {
    match place {
        Place::Sweep => 0,
        Place::Lock => 1,
        Place::Plan => 2,
        Place::Blocked => 3,
        Place::Begin => 4,
        Place::AskOnce => 5,
        Place::Steps => 6,
        Place::Preludes => 7,
        Place::Flush => 8,
        Place::Snapshots => 9,
        Place::PiecesSend => 10,
        Place::TextureSend => 11,
        Place::SmallSend => 12,
        Place::CardBefore => 13,
        Place::Execute => 14,
        Place::After => 15,
        Place::Sync => 16,
        Place::Most => 17,
        _ => 18,
    }
}

pub(super) fn threshold_from(raw: Option<&str>) -> Option<Duration> {
    let ms = match raw.map(str::trim) {
        None | Some("") => 0,
        Some(v) if v.eq_ignore_ascii_case("off") => 0,
        Some(v) => v.parse().unwrap_or(DEFAULT_MS),
    };
    (ms > 0).then(|| Duration::from_millis(ms))
}

struct Settings {
    threshold: Option<Duration>,
    detailed: bool,
    summary: bool,
}

fn detailed_from(raw: Option<&str>) -> bool {
    raw.and_then(|v| v.trim().parse::<u64>().ok()).is_some_and(|ms| ms > 0)
}

fn settings() -> &'static Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        let raw = std::env::var("LARP_SLOW_SUBMIT_MS").ok();
        Settings {
            threshold: threshold_from(raw.as_deref()),
            detailed: detailed_from(raw.as_deref()),
            summary: crate::perf_flags::submit_phase_clocks_enabled(),
        }
    })
}

struct Clock {
    started: Instant,
    at: Instant,
    stage: usize,
    spent: [Duration; STAGES],
}

impl Clock {
    fn new(now: Instant) -> Self {
        Self {
            started: now,
            at: now,
            stage: STAGES - 1,
            spent: [Duration::ZERO; STAGES],
        }
    }

    fn to_at(&mut self, place: Place, now: Instant) {
        self.spent[self.stage] += now.saturating_duration_since(self.at);
        self.at = now;
        self.stage = stage(place);
    }

    fn finish(&mut self, now: Instant) -> Duration {
        self.spent[self.stage] += now.saturating_duration_since(self.at);
        self.at = now;
        now.saturating_duration_since(self.started)
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Detail {
    TexCreate,
    TexEventsDue,
    UploadAlloc,
    Ecl,
    CopyWait,
    Copyback,
    DrainHeld,
    PresentWait,
}

const DETAILS: [&str; 8] = [
    "tex_create",
    "texevents::due",
    "upload_alloc",
    "ecl",
    "copy_wait",
    "copyback::behind",
    "drain_held",
    "present_wait",
];

struct DetailClock {
    spent: [Duration; DETAILS.len()],
    active: Option<(Detail, Instant)>,
}

thread_local! {
    static DETAIL: Cell<Option<DetailClock>> = const { Cell::new(None) };
}

pub(crate) struct Measuring(Option<Detail>);

impl DetailClock {
    fn switch(&mut self, next: Option<Detail>, now: Instant) -> Option<Detail> {
        let before = std::mem::replace(&mut self.active, next.map(|detail| (detail, now)));
        before.map(|(detail, at)| {
            self.spent[detail as usize] += now.saturating_duration_since(at);
            detail
        })
    }
}

impl Drop for Measuring {
    fn drop(&mut self) {
        let _ = DETAIL.try_with(|cell| {
            if let Some(mut clock) = cell.take() {
                clock.switch(self.0, Instant::now());
                cell.set(Some(clock));
            }
        });
    }
}

#[inline]
pub(crate) fn begin_detail(detail: Detail) -> Option<Measuring> {
    if !settings().detailed {
        return None;
    }
    DETAIL.try_with(|cell| {
        let mut clock = cell.take()?;
        let previous = clock.switch(Some(detail), Instant::now());
        cell.set(Some(clock));
        Some(Measuring(previous))
    }).ok().flatten()
}

#[inline]
pub(crate) fn measure<T>(detail: Detail, work: impl FnOnce() -> T) -> T {
    let _timer = begin_detail(detail);
    work()
}

pub(super) fn report<T>(label: &'static str, detail: Detail, work: impl FnOnce() -> T) -> T {
    if !settings().detailed {
        return work();
    }
    let mut stages = Stages::begin(false, 0);
    stages.label = label;
    measure(detail, work)
}

struct Sample {
    label: &'static str,
    detail: [Duration; DETAILS.len()],
    spent: [Duration; STAGES],
    total: Duration,
    ended: Instant,
    late: bool,
    lists: usize,
    skipped: u64,
}

struct Limiter {
    last: Option<Instant>,
    skipped: u64,
}

impl Limiter {
    const fn new() -> Self {
        Self {
            last: None,
            skipped: 0,
        }
    }

    fn admit(&mut self, now: Instant) -> Option<u64> {
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < GAP)
        {
            self.skipped += 1;
            return None;
        }
        Some(std::mem::take(&mut self.skipped))
    }

    fn wrote(&mut self, now: Instant) {
        self.last = Some(now);
    }
}

static DROPPED: AtomicU64 = AtomicU64::new(0);
static STAGE_US: [AtomicU64; STAGES] = [const { AtomicU64::new(0) }; STAGES];
static STAGE_SUBMITS: AtomicU64 = AtomicU64::new(0);

/// Returns a 5-second per-frame breakdown of `Host::submit` CPU stages
/// (swapping the atomic accumulators to 0). Returns `None` if no submissions
/// were recorded in the window.
pub(super) fn stage_breakdown_line(frames: f64) -> Option<String> {
    let submits = STAGE_SUBMITS.swap(0, Ordering::Relaxed);
    let mut us = [0u64; STAGES];
    let mut total_us = 0u64;
    for (i, slot) in STAGE_US.iter().enumerate() {
        let v = slot.swap(0, Ordering::Relaxed);
        us[i] = v;
        total_us = total_us.saturating_add(v);
    }
    if submits == 0 || frames <= 0.0 {
        return None;
    }
    let mut order: Vec<usize> = (0..STAGES).filter(|&i| us[i] > 0).collect();
    order.sort_by(|&a, &b| us[b].cmp(&us[a]).then(a.cmp(&b)));
    let top = order
        .iter()
        .take(8)
        .map(|&i| format!("{}={:.2}ms", NAMES[i], us[i] as f64 / 1000.0 / frames))
        .collect::<Vec<_>>()
        .join(" ");
    let total_ms = total_us as f64 / 1000.0 / frames;
    let submits_pf = submits as f64 / frames;
    Some(format!(
        "submit stages per frame ({submits_pf:.1} submits, {total_ms:.2} ms): {top}"
    ))
}

fn writer() -> Option<&'static SyncSender<Sample>> {
    static WRITER: OnceLock<Option<SyncSender<Sample>>> = OnceLock::new();
    WRITER
        .get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel(QUEUED);
            match std::thread::Builder::new()
                .name("larp-slow-submit".into())
                .spawn(move || write_lines(rx, &DROPPED, Instant::now, |text| tracing::warn!("{text}")))
            {
                Ok(_) => Some(tx),
                Err(err) => {
                    tracing::warn!("host: no slow submission lines this run, their writer thread did not start: {err}");
                    None
                }
            }
        })
        .as_ref()
}

pub(super) fn start() {
    if settings().threshold.is_some() {
        writer();
    }
}

fn hand_off(writer: &SyncSender<Sample>, sample: Sample, dropped: &AtomicU64) {
    if writer.try_send(sample).is_err() {
        dropped.fetch_add(1, Ordering::Relaxed);
    }
}

fn write_lines(
    samples: Receiver<Sample>,
    dropped: &AtomicU64,
    mut now: impl FnMut() -> Instant,
    mut write: impl FnMut(String),
) {
    let mut submissions = Limiter::new();
    let mut presents = Limiter::new();
    let mut releases = Limiter::new();
    for mut sample in samples {
        let limiter = match sample.label {
            "present" => &mut presents,
            "release_held helper" => &mut releases,
            _ => &mut submissions,
        };
        let Some(skipped) = limiter.admit(sample.ended) else {
            continue;
        };
        sample.skipped = skipped + dropped.swap(0, Ordering::Relaxed);
        write(line(&sample));
        limiter.wrote(now());
    }
}

pub(super) struct Stages {
    label: &'static str,
    outer: Option<DetailClock>,
    detailed: bool,
    _thread_local: PhantomData<*const ()>,
    clock: Option<(Clock, Duration, &'static SyncSender<Sample>)>,
    summary: Option<(Instant, usize)>,
    late: bool,
    lists: usize,
}

impl Stages {
    pub(super) fn begin(late: bool, lists: usize) -> Self {
        let settings = settings();
        let mut s = Self::begin_with(settings.threshold, settings.detailed, writer, late, lists);
        if settings.summary {
            s.summary = Some((Instant::now(), STAGES - 1));
        }
        s
    }

    fn begin_with(
        threshold: Option<Duration>,
        detailed: bool,
        writer: impl FnOnce() -> Option<&'static SyncSender<Sample>>,
        late: bool,
        lists: usize,
    ) -> Self {
        let clock = threshold
            .and_then(|threshold| Some((Clock::new(Instant::now()), threshold, writer()?)));
        let detailed = detailed && clock.is_some();
        let outer = if detailed {
            DETAIL.with(|d| {
                d.replace(Some(DetailClock {
                    spent: [Duration::ZERO; DETAILS.len()],
                    active: None,
                }))
            })
        } else {
            None
        };
        Self {
            label: "submission",
            clock,
            summary: None,
            outer,
            detailed,
            _thread_local: PhantomData,
            late,
            lists,
        }
    }

    pub(super) fn to(&mut self, place: Place) {
        crate::submitzones::to(place);
        if let Some((at, idx)) = &mut self.summary
            && self.label == "submission"
        {
            let now = Instant::now();
            let us = now.saturating_duration_since(*at).as_micros() as u64;
            if us > 0 {
                STAGE_US[*idx].fetch_add(us, Ordering::Relaxed);
            }
            *at = now;
            *idx = stage(place);
            if let Some((clock, _, _)) = &mut self.clock {
                clock.to_at(place, now);
            }
            return;
        }
        self.to_with(place, Instant::now);
    }

    fn to_with(&mut self, place: Place, now: impl FnOnce() -> Instant) {
        if let Some((clock, _, _)) = &mut self.clock {
            clock.to_at(place, now());
        }
    }

    fn finish_with(&mut self, now: impl FnOnce() -> Instant) {
        if let Some((at, idx)) = self.summary.take()
            && self.label == "submission"
        {
            let t = Instant::now();
            let us = t.saturating_duration_since(at).as_micros() as u64;
            if us > 0 {
                STAGE_US[idx].fetch_add(us, Ordering::Relaxed);
            }
            STAGE_SUBMITS.fetch_add(1, Ordering::Relaxed);
        }
        let Some((mut clock, threshold, writer)) = self.clock.take() else {
            return;
        };
        let now = now();
        let total = clock.finish(now);
        let detail = if self.detailed {
            DETAIL.try_with(|d| d.replace(self.outer.take())).ok().flatten()
                .map_or([Duration::ZERO; DETAILS.len()], |clock| clock.spent)
        } else {
            [Duration::ZERO; DETAILS.len()]
        };
        if total < threshold {
            return;
        }
        let sample = Sample {
            label: self.label,
            detail,
            spent: clock.spent,
            total,
            ended: now,
            late: self.late,
            lists: self.lists,
            skipped: 0,
        };
        hand_off(writer, sample, &DROPPED);
    }
}

impl Drop for Stages {
    fn drop(&mut self) {
        self.finish_with(Instant::now);
    }
}

fn line(sample: &Sample) -> String {
    let spent = &sample.spent;
    let mut order: Vec<usize> = (0..STAGES).filter(|&i| !spent[i].is_zero()).collect();
    order.sort_by(|&a, &b| spent[b].cmp(&spent[a]).then(a.cmp(&b)));
    let stages = order
        .iter()
        .take(SHOWN)
        .map(|&i| format!("{} {:.2}", NAMES[i], spent[i].as_secs_f64() * 1e3))
        .collect::<Vec<_>>()
        .join(", ");
    let details = DETAILS
        .iter()
        .zip(sample.detail)
        .filter(|(_, time)| !time.is_zero())
        .map(|(name, time)| format!("{name} {:.2}", time.as_secs_f64() * 1e3))
        .collect::<Vec<_>>()
        .join(", ");
    let suffix = if details.is_empty() {
        String::new()
    } else {
        format!("; detail {details}")
    };
    let label = sample.label;
    let total = sample.total.as_secs_f64() * 1e3;
    if label != "submission" {
        return format!(
            "host: slow {label} {total:.2} ms{suffix}; {} more since the last line",
            sample.skipped
        );
    }
    format!(
        "host: slow {label} {total:.2} ms ({} lists, {}): {stages}{suffix}; {} more since the last line",
        sample.lists,
        if sample.late {
            "sent ahead"
        } else {
            "waited for"
        },
        sample.skipped,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(v: f64) -> Duration {
        Duration::from_secs_f64(v / 1e3)
    }

    fn sample_ending(total: f64, ended: Instant) -> Sample {
        Sample {
            label: "submission",
            detail: [Duration::ZERO; DETAILS.len()],
            spent: [Duration::ZERO; STAGES],
            total: ms(total),
            ended,
            late: false,
            lists: 1,
            skipped: 0,
        }
    }

    fn sample(total: f64) -> Sample {
        sample_ending(total, Instant::now())
    }

    #[test]
    fn unset_is_off_and_an_explicit_twelve_enables_the_breakdown() {
        assert_eq!(threshold_from(None), None);
        assert_eq!(threshold_from(Some(" ")), None);
        assert_eq!(threshold_from(Some("12")), Some(Duration::from_millis(12)));
        assert!(detailed_from(Some("12")));
        assert_eq!(
            threshold_from(Some("junk")),
            Some(Duration::from_millis(12))
        );
        assert_eq!(
            threshold_from(Some(" 20 ")),
            Some(Duration::from_millis(20))
        );
        assert_eq!(threshold_from(Some("0")), None);
        assert_eq!(threshold_from(Some("OFF")), None);
        for raw in [None, Some(" "), Some("junk"), Some("0"), Some("OFF")] {
            assert!(!detailed_from(raw));
        }
        assert!(detailed_from(Some(" 20 ")));
    }

    #[test]
    fn child_detail_is_not_double_counted_in_its_parent() {
        let start = Instant::now();
        let mut detail = DetailClock {
            spent: [Duration::ZERO; DETAILS.len()],
            active: None,
        };
        assert!(detail.switch(Some(Detail::TexEventsDue), start).is_none());
        let parent = detail.switch(Some(Detail::TexCreate), start + ms(2.0));
        assert!(matches!(parent, Some(Detail::TexEventsDue)));
        detail.switch(parent, start + ms(6.0));
        detail.switch(None, start + ms(9.0));
        assert_eq!(detail.spent[Detail::TexCreate as usize], ms(4.0));
        assert_eq!(detail.spent[Detail::TexEventsDue as usize], ms(5.0));
        let mut incident = sample(25.0);
        incident.detail = detail.spent;
        assert!(line(&incident).contains("detail tex_create 4.00, texevents::due 5.00"));
    }

    #[test]
    fn every_submit_stage_has_its_own_name() {
        let places = [
            Place::Sweep,
            Place::Lock,
            Place::Plan,
            Place::Blocked,
            Place::Begin,
            Place::AskOnce,
            Place::Steps,
            Place::Preludes,
            Place::Flush,
            Place::Snapshots,
            Place::PiecesSend,
            Place::TextureSend,
            Place::SmallSend,
            Place::CardBefore,
            Place::Execute,
            Place::After,
            Place::Sync,
            Place::Most,
        ];
        let named: Vec<&str> = places.iter().map(|&p| NAMES[stage(p)]).collect();
        assert_eq!(named, NAMES[..STAGES - 1]);
        assert_eq!(NAMES[stage(Place::Present)], "other");
    }

    #[test]
    fn each_interval_goes_to_the_stage_it_was_spent_in_and_the_last_one_to_its_end() {
        let t0 = Instant::now();
        let at = |v: f64| t0 + ms(v);
        let mut clock = Clock::new(t0);
        clock.to_at(Place::Sweep, at(0.5));
        clock.to_at(Place::Lock, at(1.0));
        clock.to_at(Place::Blocked, at(4.0));
        clock.to_at(Place::Steps, at(14.0));
        clock.to_at(Place::Blocked, at(15.0));
        clock.to_at(Place::Sync, at(17.5));
        let total = clock.finish(at(20.0));

        let mut expected = [Duration::ZERO; STAGES];
        expected[stage(Place::Present)] = ms(0.5);
        expected[stage(Place::Sweep)] = ms(0.5);
        expected[stage(Place::Lock)] = ms(3.0);
        expected[stage(Place::Blocked)] = ms(10.0) + ms(2.5);
        expected[stage(Place::Steps)] = ms(1.0);
        expected[stage(Place::Sync)] = ms(2.5);
        assert_eq!(total, ms(20.0));
        for i in 0..STAGES {
            let off = clock.spent[i].abs_diff(expected[i]);
            assert!(off < Duration::from_nanos(10), "{}: {:?} vs {:?}", NAMES[i], clock.spent[i], expected[i]);
        }
        let summed: Duration = clock.spent.iter().sum();
        assert!(summed.abs_diff(total) < Duration::from_nanos(50));
    }

    #[test]
    fn one_line_per_gap_counted_when_written_and_the_next_says_how_many_it_left_out() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let mut limiter = Limiter::new();
        let admitted: Vec<Option<u64>> = [0, 10, 100, 250, 260, 600, 1000, 1015, 1249, 1250]
            .map(|ms| {
                let admitted = limiter.admit(at(ms));
                if admitted.is_some() {
                    limiter.wrote(at(ms));
                }
                admitted
            })
            .into();
        assert_eq!(
            admitted,
            [Some(0), None, None, Some(2), None, Some(1), Some(0), None, None, Some(2)]
        );
    }

    #[test]
    fn a_full_queue_never_blocks_the_submission_and_its_samples_are_counted_as_left_out() {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let dropped = AtomicU64::new(0);
        hand_off(&tx, sample(20.0), &dropped);
        hand_off(&tx, sample(30.0), &dropped);
        hand_off(&tx, sample(40.0), &dropped);
        assert_eq!(dropped.load(Ordering::Relaxed), 2);
        drop(tx);
        let queued: Vec<Duration> = rx.iter().map(|s| s.total).collect();
        assert_eq!(queued, [ms(20.0)]);
    }

    #[test]
    fn the_writer_writes_one_line_per_gap_with_queue_drops_counted_as_left_out() {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let dropped = AtomicU64::new(3);
        let t0 = Instant::now();
        tx.send(sample_ending(20.0, t0)).unwrap();
        tx.send(sample_ending(30.0, t0 + ms(249.0))).unwrap();
        drop(tx);
        let mut lines = Vec::new();
        write_lines(rx, &dropped, || t0, |text| lines.push(text));
        assert_eq!(lines, ["host: slow submission 20.00 ms (1 lists, waited for): ; 3 more since the last line"]);
        assert_eq!(dropped.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn present_and_held_release_cannot_rate_limit_a_submission() {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let now = Instant::now();
        for label in ["present", "release_held helper", "submission"] {
            let mut sample = sample_ending(20.0, now);
            sample.label = label;
            tx.send(sample).unwrap();
        }
        drop(tx);
        let mut lines = Vec::new();
        write_lines(rx, &AtomicU64::new(0), || now, |text| lines.push(text));
        assert_eq!(lines.len(), 3);
        assert!(lines[2].starts_with("host: slow submission "));
    }

    #[test]
    fn the_gap_runs_from_when_the_last_line_finished_writing_to_when_the_next_submission_ended() {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let t0 = Instant::now();
        for (total, ended) in [(20.0, 0.0), (30.0, 290.0), (40.0, 550.0)] {
            tx.send(sample_ending(total, t0 + ms(ended))).unwrap();
        }
        drop(tx);
        let clock = std::cell::Cell::new(t0);
        let mut lines = Vec::new();
        write_lines(rx, &AtomicU64::new(0), || clock.get(), |text| {
            lines.push(text);
            clock.set(clock.get() + ms(300.0));
        });
        assert_eq!(
            lines,
            [
                "host: slow submission 20.00 ms (1 lists, waited for): ; 0 more since the last line",
                "host: slow submission 40.00 ms (1 lists, waited for): ; 1 more since the last line",
            ]
        );
        assert_eq!(clock.get(), t0 + ms(600.0));
    }

    #[test]
    fn with_reporting_off_no_stage_reads_the_clock() {
        let reads = std::cell::Cell::new(0);
        let read = || {
            reads.set(reads.get() + 1);
            Instant::now()
        };
        let mut stages = Stages::begin_with(None, false, || None, false, 1);
        stages.to_with(Place::Lock, read);
        stages.to_with(Place::Execute, read);
        stages.finish_with(read);
        assert_eq!(reads.get(), 0);
    }

    #[test]
    fn with_reporting_off_no_writer_is_started_and_nothing_is_timed() {
        let started = std::cell::Cell::new(0);
        let stages = Stages::begin_with(
            None,
            false,
            || {
                started.set(started.get() + 1);
                None
            },
            false,
            1,
        );
        assert!(stages.clock.is_none());
        drop(stages);
        assert_eq!(started.get(), 0);

        let stages = Stages::begin_with(
            Some(Duration::from_millis(12)),
            false,
            || {
                started.set(started.get() + 1);
                None
            },
            false,
            1,
        );
        assert!(stages.clock.is_none());
        assert_eq!(started.get(), 1);
    }

    fn reporting(threshold: f64) -> (Stages, Instant, Receiver<Sample>) {
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        let writer: &'static SyncSender<Sample> = Box::leak(Box::new(tx));
        let stages = Stages::begin_with(Some(ms(threshold)), true, || Some(writer), true, 3);
        let started = stages.clock.as_ref().expect("reporting is on").0.started;
        (stages, started, rx)
    }

    #[test]
    fn a_submission_at_the_threshold_hands_over_its_stages_once_and_one_under_it_hands_over_nothing() {
        let (mut under, t0, rx) = reporting(12.0);
        under.to_with(Place::Lock, || t0 + ms(2.0));
        under.finish_with(|| t0 + ms(11.9));
        drop(under);
        assert_eq!(rx.try_iter().count(), 0);

        let (mut at, t0, rx) = reporting(12.0);
        at.to_with(Place::Lock, || t0 + ms(2.0));
        at.to_with(Place::Execute, || t0 + ms(5.0));
        at.finish_with(|| t0 + ms(12.0));
        drop(at);
        let handed: Vec<Sample> = rx.try_iter().collect();
        assert_eq!(handed.len(), 1);
        let s = &handed[0];
        let mut expected = [Duration::ZERO; STAGES];
        expected[stage(Place::Present)] = ms(2.0);
        expected[stage(Place::Lock)] = ms(3.0);
        expected[stage(Place::Execute)] = ms(7.0);
        assert_eq!((s.total, s.ended, s.late, s.lists, s.skipped), (ms(12.0), t0 + ms(12.0), true, 3, 0));
        for i in 0..STAGES {
            assert!(s.spent[i].abs_diff(expected[i]) < Duration::from_nanos(10), "{}: {:?}", NAMES[i], s.spent[i]);
        }
    }

    #[test]
    fn line_lists_the_five_longest_stages_longest_first() {
        let mut s = sample(20.21);
        for (i, v) in [(3, 15.2), (6, 1.1), (0, 0.4), (14, 2.5), (9, 0.05), (11, 0.9), (1, 0.01)] {
            s.spent[i] = ms(v);
        }
        s.late = true;
        s.lists = 7;
        s.skipped = 3;
        assert_eq!(
            line(&s),
            "host: slow submission 20.21 ms (7 lists, sent ahead): blocked 15.20, execute 2.50, steps 1.10, texture_send 0.90, sweep 0.40; 3 more since the last line"
        );
    }

    #[test]
    fn dropping_a_slow_submission_hands_over_its_stages_with_the_last_stage_running_to_the_drop() {
        let (mut stages, t0, rx) = reporting(0.0);
        stages.to_with(Place::Sync, || t0);
        drop(stages);
        let handed: Vec<Sample> = rx.try_iter().collect();
        assert_eq!(handed.len(), 1);
        let s = &handed[0];
        assert_eq!(s.spent[stage(Place::Sync)], s.total);
        assert_eq!(s.ended, t0 + s.total);
        assert_eq!(s.spent.iter().sum::<Duration>(), s.total);
    }
}
