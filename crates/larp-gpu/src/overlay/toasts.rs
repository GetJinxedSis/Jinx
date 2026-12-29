//! Jinx Carbon status toasts and slim shader compilation progress pill.
//! Non-blocking slide-in notifications that auto-dismiss after 3.6 seconds with zero
//! cost when no toast is active.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::painted::canvas::{Align, Canvas, pal};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Gold,
    Warn,
}

#[derive(Clone)]
struct ToastEntry {
    title: String,
    detail: String,
    kind: ToastKind,
    expires: Instant,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static QUEUE: Mutex<Vec<ToastEntry>> = Mutex::new(Vec::new());

const DURATION: Duration = Duration::from_millis(3600);
const MAX_VISIBLE: usize = 3;

/// Pushes a Jinx Carbon status toast visible on the next present.
pub fn push(title: impl Into<String>, detail: impl Into<String>, kind: ToastKind) {
    let entry = ToastEntry {
        title: title.into(),
        detail: detail.into(),
        kind,
        expires: Instant::now() + DURATION,
    };
    let snapshot = {
        let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        q.retain(|t| t.expires > now);
        q.push(entry);
        while q.len() > MAX_VISIBLE {
            q.remove(0);
        }
        q.clone()
    };
    ACTIVE.store(true, Ordering::Release);
    render_toasts(snapshot);
}

/// Checks toast expiration; cheap single atomic load when idle.
pub(crate) fn tick() {
    if !ACTIVE.load(Ordering::Acquire) {
        return;
    }
    let snapshot = {
        let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        let before = q.len();
        q.retain(|t| t.expires > now);
        if q.is_empty() {
            ACTIVE.store(false, Ordering::Release);
            drop(q);
            super::hide_toast();
            return;
        }
        if q.len() == before {
            return;
        }
        q.clone()
    };
    render_toasts(snapshot);
}

fn render_toasts(entries: Vec<ToastEntry>) {
    super::show_painted_toast(Arc::new(move |_w, h| Some(paint_toasts(&entries, h))));
}

fn paint_toasts(entries: &[ToastEntry], output_h: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let p = pal();
    let k = (output_h as f32 / 1080.0).max(0.55);
    let card_w = (324.0 * k).round();
    let card_h = (52.0 * k).round();
    let gap = (8.0 * k).round();
    let total_h = ((entries.len() as f32 * (card_h + gap)) - gap).max(card_h).ceil() as u32;
    let total_w = card_w.ceil() as u32;
    let mut c = Canvas::new(total_w, total_h);
    c.k = k;

    for (i, t) in entries.iter().enumerate() {
        let y = i as f32 * (card_h + gap);
        let accent = match t.kind {
            ToastKind::Info => p.text_sec,
            ToastKind::Gold => p.accent,
            ToastKind::Warn => p.warn,
        };
        let radius = 10.0 * k;
        c.rounded_card(
            0.5,
            y + 0.5,
            card_w - 1.0,
            card_h - 1.0,
            radius,
            p.bg_top,
            p.bg_bot,
            0.84,
            Some([255, 255, 255]),
            0.12,
            (1.0 * k).max(1.0),
        );
        c.rect(
            radius,
            y + 1.0,
            (card_w - radius * 2.0).max(0.0),
            (1.0 * k).max(1.0),
            [255, 255, 255],
            0.09,
        );
        // 3px left accent vertical bar
        c.rounded_card(
            5.0 * k,
            y + 10.0 * k,
            (3.0 * k).max(2.0),
            card_h - 20.0 * k,
            (1.5 * k).max(1.0),
            accent,
            accent,
            0.96,
            None,
            0.0,
            0.0,
        );
        c.text_clean(16.0 * k, y + 8.0 * k, 13.0 * k, 700, p.text, 1.0, Align::Left, &t.title);
        if !t.detail.is_empty() {
            c.text_clean(16.0 * k, y + 27.5 * k, 11.2 * k, 400, p.text_sec, 0.96, Align::Left, &t.detail);
        }
    }
    c.into_straight()
}

/// Renders the Jinx Carbon pipeline compilation progress pill for `Place::Top`.
pub fn show_pipeline_progress(made: u64, of: u64, loading_cache: bool) {
    let title = if loading_cache {
        "Loading Pipeline Cache"
    } else {
        "Compiling Shaders"
    };
    let count = format!("{made} / {of}");
    let pct = if of == 0 {
        1.0
    } else {
        (made as f32 / of as f32).clamp(0.0, 1.0)
    };
    super::show_painted_at_top(Arc::new(move |_w, h| {
        let p = pal();
        let k = (h as f32 / 1080.0).max(0.55);
        let w = (344.0 * k).round() as u32;
        let ph = (46.0 * k).round() as u32;
        let pad = 14.0 * k;
        let radius = 10.0 * k;
        let mut c = Canvas::new(w, ph);
        c.k = k;
        c.rounded_card(
            0.5,
            0.5,
            w as f32 - 1.0,
            ph as f32 - 1.0,
            radius,
            p.bg_top,
            p.bg_bot,
            0.84,
            Some([255, 255, 255]),
            0.12,
            (1.0 * k).max(1.0),
        );
        c.rect(
            radius,
            1.0,
            (w as f32 - radius * 2.0).max(0.0),
            (1.0 * k).max(1.0),
            [255, 255, 255],
            0.09,
        );
        c.text_clean(pad, 7.5 * k, 12.5 * k, 600, p.text, 1.0, Align::Left, title);
        c.mono(w as f32 - pad, 8.0 * k, 11.8 * k, 600, p.accent_hi, 1.0, Align::Right, &count);
        let bar_y = ph as f32 - 11.5 * k;
        let bar_w = w as f32 - pad * 2.0;
        let bar_h = (4.0 * k).max(3.0);
        c.rounded_card(pad, bar_y, bar_w, bar_h, bar_h * 0.5, p.track, p.track, 0.92, None, 0.0, 0.0);
        if pct > 0.0 {
            c.rounded_card(
                pad,
                bar_y,
                (bar_w * pct).max(bar_h),
                bar_h,
                bar_h * 0.5,
                p.accent,
                p.accent_hi,
                0.98,
                None,
                0.0,
                0.0,
            );
        }
        Some(c.into_straight())
    }));
}
