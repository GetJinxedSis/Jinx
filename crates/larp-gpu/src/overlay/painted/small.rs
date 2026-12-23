//! Compact Warm Noir & Champagne Gold F9 Performance Pill.
//! One crisp translucent obsidian capsule showing FPS, FG FPS, active pipeline badge,
//! frametime, 1% low, active F12 benchmark recording dot, and a subtle bottom VRAM budget bar.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas, noir};
use super::paint::Snapshot;

const REF_H: f32 = 1080.0;

pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.55)
}

pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let k = scale(height) * panels::scale();
    let opacity = (0.35 + 0.58 * panels::opacity()).clamp(0.25, 0.96);

    let mut items: Vec<(String, i32, [u8; 3], bool)> = Vec::new();
    if let Some((el, tgt)) = s.bench_status {
        items.push((format!("● REC {el}/{tgt}s"), 700, noir::CORAL, false));
        items.push(("|".into(), 400, noir::BORDER, false));
    }
    items.push((format!("{:.0}", s.fps), 700, noir::IVORY, false));
    items.push(("FPS".into(), 400, noir::MUTED, false));
    if s.generation.0 > 1 {
        items.push(("→".into(), 400, noir::GOLD_DIM, false));
        items.push((format!("{:.0}", s.screen_fps), 700, noir::GOLD_BRIGHT, false));
    }
    if panels::shows(Part::SmallDetail) {
        items.push(("|".into(), 400, noir::BORDER, false));
        items.push((format!("{:.1}", s.frame_ms), 600, noir::IVORY, false));
        items.push(("ms".into(), 400, noir::MUTED, false));
        if s.counted {
            items.push(("1%".into(), 400, noir::MUTED, false));
            items.push((format!("{:.0}", s.low1_fps), 600, noir::GOLD, false));
        }
    }
    if !s.badge.is_empty() {
        items.push(("|".into(), 400, noir::BORDER, false));
        items.push((s.badge.clone(), 600, noir::GOLD, true));
    }
    if let Some((used, budget)) = s.vram_mb {
        let ratio = if budget > 0 { used as f32 / budget as f32 } else { 0.0 };
        let col = if ratio >= 0.98 {
            noir::CORAL
        } else if ratio >= 0.90 {
            noir::AMBER
        } else {
            noir::IVORY
        };
        items.push(("|".into(), 400, noir::BORDER, false));
        items.push((format!("{:.1}G", used as f64 / 1024.0), 600, col, false));
    }

    let font_sz = 16.0 * k;
    let pad_x = 14.0 * k;
    let h = (38.0 * k).ceil() as u32;
    let mut probe = Canvas::new(4, 4);
    probe.k = k;

    let mut content_w = 0.0f32;
    for (i, (text, weight, _, _)) in items.iter().enumerate() {
        if i > 0 {
            content_w += if text == "|" || items[i - 1].0 == "|" { 8.0 * k } else { 5.0 * k };
        }
        content_w += probe.measure(font_sz, *weight, text);
    }
    let w = (content_w + pad_x * 2.0 + 4.0 * k).ceil() as u32;
    let mut c = Canvas::new(w, h);
    c.k = k;

    let radius = (h as f32 * 0.5).min(12.0 * k);
    let border_col = if s.bench_status.is_some() { noir::CORAL } else { noir::GOLD };
    c.rounded_card(
        0.5,
        0.5,
        w as f32 - 1.0,
        h as f32 - 1.0,
        radius,
        noir::BG_TOP,
        noir::BG_BOT,
        opacity,
        Some(border_col),
        0.45,
        (1.0 * k).max(1.0),
    );

    // Subtle top sheen
    c.rect(radius, 1.0, (w as f32 - radius * 2.0).max(0.0), (1.0 * k).max(1.0), noir::GOLD_BRIGHT, 0.22);

    let mut x = pad_x;
    for (i, (text, weight, col, _)) in items.iter().enumerate() {
        if i > 0 {
            x += if text == "|" || items[i - 1].0 == "|" { 8.0 * k } else { 5.0 * k };
        }
        let lift = if *weight >= 600 { 1.5 * k } else { 0.0 };
        let y = (h as f32 - font_sz) * 0.5 - lift - 2.0 * k;
        x += c.text_clean(x, y, font_sz, *weight, *col, 1.0, Align::Left, text);
    }

    // Ultra-slim VRAM gauge embedded along bottom edge of the pill
    if let Some((used, budget)) = s.vram_mb
        && budget > 0
    {
        let ratio = (used as f32 / budget as f32).clamp(0.0, 1.0);
        let bar_x = pad_x;
        let bar_w = (w as f32 - pad_x * 2.0).max(1.0);
        let bar_h = (2.0 * k).max(1.5);
        let bar_y = h as f32 - bar_h - 2.5 * k;
        let fill_col = if ratio >= 0.98 {
            noir::CORAL
        } else if ratio >= 0.90 {
            noir::AMBER
        } else {
            noir::GOLD
        };
        c.rect(bar_x, bar_y, bar_w, bar_h, noir::TRACK, 0.75);
        c.rect(bar_x, bar_y, bar_w * ratio, bar_h, fill_col, 0.95);
    }

    c
}
