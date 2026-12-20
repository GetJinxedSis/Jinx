//! Warm Noir & Champagne Gold status toasts and slim shader compilation progress strip.
//! Non-blocking slide-in notifications that auto-dismiss after 3.5 seconds with zero
//! cost when no toast is active.

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::painted::canvas::{Align, Canvas, noir};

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

/// Pushes a Warm Noir status toast visible on the next present.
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
    let k = (output_h as f32 / 1080.0).max(0.55);
    let card_w = (320.0 * k).round();
    let card_h = (52.0 * k).round();
    let gap = (8.0 * k).round();
    let total_h = ((entries.len() as f32 * (card_h + gap)) - gap).max(card_h).ceil() as u32;
    let total_w = card_w.ceil() as u32;
    let mut c = Canvas::new(total_w, total_h);
    c.k = k;

    for (i, t) in entries.iter().enumerate() {
        let y = i as f32 * (card_h + gap);
        let accent = match t.kind {
            ToastKind::Info => noir::IVORY,
            ToastKind::Gold => noir::GOLD,
            ToastKind::Warn => noir::AMBER,
        };
        c.rounded_card(
            0.5,
            y + 0.5,
            card_w - 1.0,
            card_h - 1.0,
            10.0 * k,
            noir::BG_TOP,
            noir::BG_BOT,
            0.90,
            Some(accent),
            0.40,
            (1.0 * k).max(1.0),
        );
        // Left accent stripe
        c.rect(5.0 * k, y + 10.0 * k, 3.0 * k, card_h - 20.0 * k, accent, 0.95);
        c.text_clean(16.0 * k, y + 8.0 * k, 13.5 * k, 700, noir::IVORY, 1.0, Align::Left, &t.title);
        if !t.detail.is_empty() {
            c.text_clean(16.0 * k, y + 27.0 * k, 11.5 * k, 400, noir::MUTED, 1.0, Align::Left, &t.detail);
        }
    }
    c.into_straight()
}

/// Renders the Warm Noir & Champagne Gold pipeline compilation progress pill for `Place::Top`.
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
        let k = (h as f32 / 1080.0).max(0.55);
        let w = (340.0 * k).round() as u32;
        let ph = (44.0 * k).round() as u32;
        let pad = 14.0 * k;
        let mut c = Canvas::new(w, ph);
        c.k = k;
        c.rounded_card(
            0.5,
            0.5,
            w as f32 - 1.0,
            ph as f32 - 1.0,
            10.0 * k,
            noir::BG_TOP,
            noir::BG_BOT,
            0.88,
            Some(noir::GOLD),
            0.38,
            (1.0 * k).max(1.0),
        );
        c.text_clean(pad, 7.0 * k, 13.0 * k, 600, noir::IVORY, 1.0, Align::Left, title);
        c.text_clean(w as f32 - pad, 7.0 * k, 12.5 * k, 600, noir::GOLD_BRIGHT, 1.0, Align::Right, &count);
        let bar_y = ph as f32 - 11.0 * k;
        let bar_w = w as f32 - pad * 2.0;
        let bar_h = (4.0 * k).max(3.0);
        c.rounded_card(pad, bar_y, bar_w, bar_h, bar_h * 0.5, noir::TRACK, noir::TRACK, 0.9, None, 0.0, 0.0);
        if pct > 0.0 {
            c.rounded_card(
                pad,
                bar_y,
                (bar_w * pct).max(bar_h),
                bar_h,
                bar_h * 0.5,
                noir::GOLD_BRIGHT,
                noir::GOLD,
                0.98,
                None,
                0.0,
                0.0,
            );
        }
        Some(c.into_straight())
    }));
}
