//! Compact Jinx Carbon F9 Performance Pill.
//! One frosted obsidian capsule with a live status dot, pixel-baseline-aligned monospace
//! telemetry, hairline dividers, upscaler/FG badge, and a sleek 2px rounded bottom VRAM gauge.

use super::super::panels::{self, Part};
use super::super::theme::Palette;
use super::canvas::{Align, Canvas, Face, pal};
use super::paint::{BoundState, HudSnapshot};
use super::{pipeline_badge, rounded_pill_mask, status_dot_color, vram_color};

const REF_H: f32 = 1080.0;

pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.55)
}

enum Seg {
    Text { text: String, size: f32, weight: i32, color: [u8; 3], mono: bool },
    Sep,
}

pub(super) fn paint(s: &HudSnapshot, height: u32) -> Canvas {
    let p = pal();
    paint_with(s, height, &p)
}

pub(super) fn paint_with(s: &HudSnapshot, height: u32, p: &Palette) -> Canvas {
    let k = scale(height) * panels::scale();
    let opacity = (0.58 + 0.34 * panels::opacity()).clamp(0.48, 0.92);

    let main_sz = 14.5 * k;
    let num_sz = 13.0 * k;
    let label_sz = 10.5 * k;
    let mut segs: Vec<Seg> = Vec::new();

    if let Some((el, tgt)) = s.bench_status {
        segs.push(Seg::Text {
            text: format!("REC {el}/{tgt}s"),
            size: label_sz,
            weight: 700,
            color: p.danger,
            mono: true,
        });
        segs.push(Seg::Sep);
    }

    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    segs.push(Seg::Text {
        text: fps_str,
        size: main_sz,
        weight: 700,
        color: p.text,
        mono: true,
    });
    segs.push(Seg::Text {
        text: "FPS".into(),
        size: label_sz,
        weight: 600,
        color: p.muted,
        mono: false,
    });
    if let Some(screen) = s.screen_fps {
        segs.push(Seg::Text {
            text: "→".into(),
            size: label_sz,
            weight: 400,
            color: p.muted,
            mono: false,
        });
        segs.push(Seg::Text {
            text: format!("{screen:.0}"),
            size: main_sz,
            weight: 700,
            color: p.ok,
            mono: true,
        });
    }
    if panels::shows(Part::SmallDetail) {
        segs.push(Seg::Sep);
        segs.push(Seg::Text {
            text: format!("{:.1}", s.frame_ms),
            size: num_sz,
            weight: 600,
            color: p.text,
            mono: true,
        });
        segs.push(Seg::Text {
            text: "ms".into(),
            size: label_sz,
            weight: 400,
            color: p.muted,
            mono: false,
        });
        if s.counted
            && let Some(low1_ms) = s.low1_ms
        {
            segs.push(Seg::Text {
                text: "1%".into(),
                size: label_sz,
                weight: 400,
                color: p.muted,
                mono: false,
            });
            segs.push(Seg::Text {
                text: format!("{:.0}", 1000.0 / low1_ms.max(0.01)),
                size: num_sz,
                weight: 600,
                color: p.text_sec,
                mono: true,
            });
        }
    }
    let badge = pipeline_badge(s);
    if !badge.is_empty() {
        segs.push(Seg::Sep);
        segs.push(Seg::Text {
            text: badge,
            size: label_sz,
            weight: 600,
            color: p.accent_hi,
            mono: false,
        });
    }
    if let Some((used, target, budget)) = s.vram {
        let col = vram_color(used, target, budget, p, p.text);
        segs.push(Seg::Sep);
        segs.push(Seg::Text {
            text: format!("{:.1}G", used as f64 / (1024.0 * 1024.0 * 1024.0)),
            size: 12.5 * k,
            weight: 600,
            color: col,
            mono: true,
        });
    }

    let pad_x = 13.0 * k;
    let dot_r = (2.6 * k).max(2.0);
    let dot_gap = 8.0 * k;
    let sep_pad = 9.0 * k;
    let item_gap = 4.5 * k;
    let h = (34.0 * k).ceil() as u32;

    let mut probe = Canvas::new(4, 4);
    probe.k = k;
    let (_, main_h, main_asc) = probe.measure_metrics(Face::Mono, main_sz, 700, "60");

    let mut content_w = dot_r * 2.0 + dot_gap;
    for (i, seg) in segs.iter().enumerate() {
        if i > 0 {
            content_w += match (&segs[i - 1], seg) {
                (Seg::Sep, _) | (_, Seg::Sep) => sep_pad,
                _ => item_gap,
            };
        }
        content_w += match seg {
            Seg::Text { text, size, weight, mono, .. } => {
                if *mono {
                    probe.measure_mono(*size, *weight, text)
                } else {
                    let face = if *weight >= 600 { Face::Names } else { Face::Plain };
                    probe.measure_face(face, *size, *weight, text)
                }
            }
            Seg::Sep => (1.0 * k).max(1.0),
        };
    }

    let w = (content_w + pad_x * 2.0).ceil() as u32;
    let mut c = Canvas::new(w, h);
    c.k = k;

    let radius = (h as f32 * 0.5).min(10.0 * k);
    let (border_col, border_alpha) = if s.bench_status.is_some() {
        (p.danger, 0.72)
    } else if s.bound == BoundState::VramSpill {
        (p.danger, 0.52)
    } else {
        ([255, 255, 255], 0.12)
    };
    c.rounded_card(
        0.5,
        0.5,
        w as f32 - 1.0,
        h as f32 - 1.0,
        radius,
        p.bg_top,
        p.bg_bot,
        opacity,
        Some(border_col),
        border_alpha,
        (1.0 * k).max(1.0),
    );

    // Subtle 1px top specular sheen
    c.rect(
        radius,
        1.0,
        (w as f32 - radius * 2.0).max(0.0),
        (1.0 * k).max(1.0),
        [255, 255, 255],
        0.10,
    );

    let has_gauge = s.vram.is_some_and(|(_, _, budget)| budget > 0);
    let body_mid = (h as f32 - if has_gauge { 3.5 * k } else { 0.0 }) * 0.5;
    let baseline_y = body_mid + main_asc - main_h * 0.5;

    // Live status dot (glows softly on REC or VRAM spill)
    let dot_col = status_dot_color(s, p);
    let dot_cx = pad_x + dot_r;
    if s.bench_status.is_some() || s.bound == BoundState::VramSpill {
        c.glow_dot(dot_cx, body_mid, dot_r, dot_col, 0.98);
    } else {
        c.fill_circle(dot_cx, body_mid, dot_r, dot_col, 0.96);
    }

    let mut x = dot_cx + dot_r + dot_gap;
    for (i, seg) in segs.iter().enumerate() {
        if i > 0 {
            x += match (&segs[i - 1], seg) {
                (Seg::Sep, _) | (_, Seg::Sep) => sep_pad,
                _ => item_gap,
            };
        }
        match seg {
            Seg::Text { text, size, weight, color, mono } => {
                x += if *mono {
                    c.mono_baseline(x, baseline_y, *size, *weight, *color, 1.0, Align::Left, text)
                } else {
                    c.text_baseline(x, baseline_y, *size, *weight, *color, 1.0, Align::Left, text)
                };
            }
            Seg::Sep => {
                let sep_w = (1.0 * k).max(1.0);
                let sep_h = 13.0 * k;
                c.rect(x, body_mid - sep_h * 0.5, sep_w, sep_h, [255, 255, 255], 0.12);
                x += sep_w;
            }
        }
    }

    // Sleek 2px rounded bottom VRAM gauge
    if let Some((used, target, budget)) = s.vram
        && budget > 0
    {
        let ratio = (used as f32 / budget as f32).clamp(0.0, 1.0);
        let bar_x = pad_x;
        let bar_w = (w as f32 - pad_x * 2.0).max(2.0);
        let bar_h = (2.0 * k).max(1.5);
        let bar_y = h as f32 - bar_h - 2.5 * k;
        let fill_col = vram_color(used, target, budget, p, p.accent);
        let fill_end = bar_x + bar_w * ratio;

        let x0 = bar_x.floor().max(0.0) as i32;
        let y0 = bar_y.floor().max(0.0) as i32;
        let x1 = ((bar_x + bar_w).ceil() as i32).min(c.w as i32);
        let y1 = ((bar_y + bar_h).ceil() as i32).min(c.h as i32);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let mask = rounded_pill_mask(fx, fy, bar_x, bar_y, bar_w, bar_h);
                if mask > 0.0 {
                    c.put(px, py, p.track, 0.85 * mask);
                    if fx <= fill_end {
                        let fcov = (fill_end - (fx - 0.5)).clamp(0.0, 1.0);
                        c.put(px, py, fill_col, 0.96 * mask * fcov);
                    }
                }
            }
        }
    }

    c
}
