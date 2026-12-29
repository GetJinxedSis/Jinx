//! Jinx Carbon F9 performance HUD renderer (Compact Pill & Telemetry Deck).
//! Recording on the frame thread only pushes timestamps; painting happens on a dedicated
//! background thread so gameplay recording loops never block on GDI rasterization.

pub(crate) mod canvas;
pub(crate) mod deck;
pub(crate) mod paint;
mod small;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use paint::{DeckSnapshot, Snapshot};

/// How often the compact pill is painted anew.
const EVERY: Duration = Duration::from_millis(500);
/// What the 1 % low is of.
const MINUTE_MS: f64 = 60_000.0;
/// Warmup period after opening before counting frames toward lows.
const WARM_MS: f64 = 2000.0;
/// Minimum interval over which FPS is computed.
const MIN_RATE_MS: f64 = 100.0;

/// The output's size the panel was last asked for, as `width << 32 | height`.
static OUTPUT: AtomicU64 = AtomicU64::new(0);

enum PaintJob {
    Small(Snapshot),
    Deck(DeckSnapshot, u32),
}

struct Recorder {
    start: Instant,
    minute: VecDeque<(f64, f32)>,
    counts: (u64, f64, u32),
    last_paint: f64,
    last_theme_epoch: u64,
    last_frame: Option<Instant>,
    to_paint: Sender<PaintJob>,
}

static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);
static DECK_PAINTER: Mutex<Option<Sender<PaintJob>>> = Mutex::new(None);

pub(super) fn frame(presents: u64) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if super::perf::size() != super::perf::Size::Small {
        return;
    }
    let cur_epoch = super::theme::epoch();
    let r = held.get_or_insert_with(|| Recorder {
        start: Instant::now(),
        minute: VecDeque::new(),
        counts: (presents, 0.0, 0),
        last_paint: -1e9,
        last_theme_epoch: cur_epoch,
        last_frame: None,
        to_paint: painter(),
    });
    let at = Instant::now();
    let now = at.duration_since(r.start).as_secs_f64() * 1000.0;
    let ms = r
        .last_frame
        .replace(at)
        .map_or(0.0, |last| at.duration_since(last).as_secs_f32() * 1000.0);
    r.counts.2 += 1;
    if ms > 0.0 && now >= WARM_MS {
        r.minute.push_back((now, ms));
        while r.minute.front().is_some_and(|f| now - f.0 > MINUTE_MS) {
            r.minute.pop_front();
        }
    }
    let theme_changed = cur_epoch != r.last_theme_epoch;
    if !theme_changed && (now - r.last_paint < EVERY.as_secs_f64() * 1000.0 || now - r.counts.1 < MIN_RATE_MS) {
        return;
    }
    r.last_paint = now;
    r.last_theme_epoch = cur_epoch;
    let snapshot = r.snapshot(now, presents);
    let _ = r.to_paint.send(PaintJob::Small(snapshot));
}

/// Sends a Telemetry Deck snapshot to the background painter thread (non-blocking).
pub(super) fn push_deck(snapshot: DeckSnapshot) {
    let mut held = DECK_PAINTER.lock().unwrap_or_else(|e| e.into_inner());
    if super::perf::size() != super::perf::Size::Medium {
        return;
    }
    let tx = held.get_or_insert_with(painter);
    let (_, height) = output();
    if tx.send(PaintJob::Deck(snapshot, height)).is_err() {
        *held = Some(painter());
    }
}

pub(super) fn sized(size: super::perf::Size) {
    let mut held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
    if size != super::perf::Size::Small {
        *held = None;
    }
    if size != super::perf::Size::Medium {
        *DECK_PAINTER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    if size == super::perf::Size::Off {
        super::hide_corner();
    }
}

fn pipeline_badge() -> String {
    let up = crate::dlss::active_badge();
    match crate::dlssfg::active_badge() {
        Some(fg) => format!("{up} · {fg}"),
        None => up,
    }
}

fn vram_mb() -> Option<(u64, u64)> {
    let g = crate::host::host()?.video_memory_groups()?;
    Some((g[0][1] >> 20, g[0][0] >> 20))
}

impl Recorder {
    fn snapshot(&mut self, now: f64, presents: u64) -> Snapshot {
        let (presents0, at0, frames) = self.counts;
        let secs = ((now - at0) / 1000.0).max(0.001);
        let title = f64::from(frames) / secs;
        let screen = (presents - presents0) as f64 / secs;
        self.counts = (presents, now, 0);
        let lows = super::perf::frame_lows(self.minute.iter().map(|f| f.1));
        let (times, _, amd, streamline) = super::perf::generation();
        let (_, height) = output();
        Snapshot {
            fps: title,
            frame_ms: if title > 0.0 { 1000.0 / title } else { 0.0 },
            low1_fps: lows.map_or(0.0, |[ms, _, _]| 1000.0 / f64::from(ms)),
            generation: (times, amd),
            screen_fps: if times > 1 && streamline {
                title * f64::from(times)
            } else if times > 1 {
                screen
            } else {
                title
            },
            counted: lows.is_some(),
            badge: pipeline_badge(),
            vram_mb: vram_mb(),
            bench_status: super::bench::status(),
            height,
        }
    }
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => (1920, 1080),
        v => ((v >> 32) as u32, v as u32),
    }
}

type Strip = Arc<(u32, u32, Vec<[u8; 4]>)>;

fn painter() -> Sender<PaintJob> {
    let (to, from) = std::sync::mpsc::channel::<PaintJob>();
    let _ = std::thread::Builder::new()
        .name("larp-perf-panel".into())
        .spawn(move || paint_loop(from));
    to
}

fn paint_loop(from: Receiver<PaintJob>) {
    let mut last_small: Option<Snapshot> = None;
    let mut last_deck: Option<(DeckSnapshot, u32)> = None;
    let mut last_theme_epoch = super::theme::epoch();
    loop {
        let next = match from.recv_timeout(Duration::from_millis(120)) {
            Ok(mut job) => {
                while let Ok(newer) = from.try_recv() {
                    job = newer;
                }
                last_theme_epoch = super::theme::epoch();
                Some(job)
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                let cur_epoch = super::theme::epoch();
                if cur_epoch != last_theme_epoch {
                    last_theme_epoch = cur_epoch;
                    match super::perf::size() {
                        super::perf::Size::Small => last_small.clone().map(PaintJob::Small),
                        super::perf::Size::Medium => last_deck.clone().map(|(d, h)| PaintJob::Deck(d, h)),
                        super::perf::Size::Off => None,
                    }
                } else {
                    None
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let Some(job) = next else { continue };
        match job {
            PaintJob::Small(s) => {
                if RECORDER.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
                    continue;
                }
                last_small = Some(s.clone());
                let canvas = small::paint(&s, s.height);
                let (w, h, px) = canvas.into_straight();
                let strip = Arc::new((w, h, px));
                let held = RECORDER.lock().unwrap_or_else(|e| e.into_inner());
                if held.is_some() && super::perf::size() == super::perf::Size::Small {
                    super::show_painted_in_corner(shows(strip));
                }
            }
            PaintJob::Deck(snap, height) => {
                if super::perf::size() != super::perf::Size::Medium {
                    continue;
                }
                last_deck = Some((snap.clone(), height));
                let (w, h, px) = deck::paint_deck(&snap, height);
                let strip = Arc::new((w, h, px));
                if super::perf::size() == super::perf::Size::Medium {
                    super::show_painted_in_corner(shows(strip));
                }
            }
        }
    }
}

fn shows(strip: Strip) -> super::Painter {
    let painted_for = output();
    Arc::new(move |w, h| {
        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        ((w, h) == painted_for && strip.1 > 0).then(|| (strip.0, strip.1, strip.2.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn recorder_with(frames: usize) -> Recorder {
        let (to_paint, _) = std::sync::mpsc::channel();
        Recorder {
            start: Instant::now(),
            minute: (0..frames).map(|i| (i as f64, 10.0)).collect(),
            counts: (0, 0.0, 0),
            last_paint: -1e9,
            last_theme_epoch: super::super::theme::epoch(),
            last_frame: None,
            to_paint,
        }
    }

    #[test]
    fn low_needs_enough_frames() {
        assert!(!recorder_with(0).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(1).snapshot(1000.0, 0).counted);
        assert!(!recorder_with(99).snapshot(1000.0, 0).counted);
        assert!(recorder_with(100).snapshot(1000.0, 0).counted);
        let mut r = recorder_with(200);
        r.minute[0].1 = 90.0;
        assert_eq!(r.snapshot(2000.0, 0).low1_fps, 20.0);
    }

    #[test]
    fn pill_and_deck_render_non_empty() {
        let s = Snapshot {
            fps: 60.0,
            frame_ms: 16.7,
            low1_fps: 56.0,
            generation: (2, false),
            screen_fps: 120.0,
            counted: true,
            badge: "DLSS · K · XeFG 2x".into(),
            vram_mb: Some((4410, 4830)),
            bench_status: Some((12, 30)),
            height: 1080,
        };
        let c = small::paint(&s, 1080);
        assert!(c.w > 80 && c.h >= 24);
        let d = DeckSnapshot {
            fps: 60.0,
            screen_fps: Some(120.0),
            frame_ms: 16.7,
            low1_ms: Some(18.2),
            low01_ms: Some(21.0),
            longest_ms: Some(26.4),
            hitch_count: 2,
            sparkline: vec![16.6; 60],
            upscaler_badge: "DLSS · K".into(),
            fg_badge: Some("XeFG 2x".into()),
            framewarp_status: None,
            gpu_busy_pct: Some(88.0),
            copied_mb_per_frame: Some(42.0),
            gpu_temp_c: Some(72),
            gpu_power_w: Some(68.0),
            gpu_clock_mhz: Some(2355),
            commit_bytes: 6 << 30,
            vram: Some((4410 << 20, 4830 << 20, 5152 << 20)),
            pools: vec![("streamed".into(), 2600 << 20, [86, 156, 255])],
            shared_vram: None,
            pipelines_ready: 12000,
            pipelines_compiling: (0, 0),
            bench_status: Some((12, 30)),
        };
        let (w, h, px) = deck::paint_deck(&d, 1080);
        assert!(w > 200 && h > 200 && px.len() == (w * h) as usize);
    }
}
