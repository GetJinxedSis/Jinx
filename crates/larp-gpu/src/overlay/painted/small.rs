//! Compact Jinx Carbon F9 Performance Pill.
//! One frosted obsidian capsule with a live accent dot, crisp monospace telemetry,
//! hairline dividers, upscaler/FG badge, and a sleek 2px bottom VRAM gauge.

use super::super::panels::{self, Part};
use super::canvas::{Align, Canvas, Face, pal};
use super::paint::Snapshot;

const REF_H: f32 = 1080.0;

pub(super) fn scale(height: u32) -> f32 {
    (height as f32 / REF_H).max(0.55)
}

enum Seg {
    Text { text: String, size: f32, weight: i32, color: [u8; 3], mono: bool },
    Sep,
}

pub(super) fn paint(s: &Snapshot, height: u32) -> Canvas {
    let p = pal();
    let k = scale(height) * panels::scale();
    let opacity = (0.58 + 0.34 * panels::opacity()).clamp(0.48, 0.92);

    let main_sz = 14.5 * k;
    let label_sz = 11.5 * k;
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

    segs.push(Seg::Text {
        text: format!("{:.0}", s.fps),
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
    if s.generation.0 > 1 {
        segs.push(Seg::Text {
            text: "→".into(),
            size: label_sz,
            weight: 400,
            color: p.muted,
            mono: false,
        });
        segs.push(Seg::Text {
            text: format!("{:.0}", s.screen_fps),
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
            size: 13.0 * k,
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
        if s.counted {
            segs.push(Seg::Text {
                text: "1%".into(),
                size: label_sz,
                weight: 400,
                color: p.muted,
                mono: false,
            });
            segs.push(Seg::Text {
                text: format!("{:.0}", s.low1_fps),
                size: 13.0 * k,
                weight: 600,
                color: p.text_sec,
                mono: true,
            });
        }
    }
    if !s.badge.is_empty() {
        segs.push(Seg::Sep);
        segs.push(Seg::Text {
            text: s.badge.clone(),
            size: label_sz,
            weight: 600,
            color: p.accent_hi,
            mono: false,
        });
    }
    if let Some((used, budget)) = s.vram_mb {
        let ratio = if budget > 0 { used as f32 / budget as f32 } else { 0.0 };
        let col = if ratio >= 0.98 {
            p.danger
        } else if ratio >= 0.90 {
            p.warn
        } else {
            p.text
        };
        segs.push(Seg::Sep);
        segs.push(Seg::Text {
            text: format!("{:.1}G", used as f64 / 1024.0),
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
    let h = (36.0 * k).ceil() as u32;

    let mut probe = Canvas::new(4, 4);
    probe.k = k;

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
                    probe.measure_face(Face::Plain, *size, *weight, text)
                }
            }
            Seg::Sep => (1.0 * k).max(1.0),
        };
    }

    let w = (content_w + pad_x * 2.0).ceil() as u32;
    let mut c = Canvas::new(w, h);
    c.k = k;

    let radius = (h as f32 * 0.5).min(11.0 * k);
    let (border_col, border_alpha) = if s.bench_status.is_some() {
        (p.danger, 0.72)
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

    // Live theme / recording indicator dot
    let dot_col = if s.bench_status.is_some() { p.danger } else { p.accent };
    let dot_cx = pad_x + dot_r;
    let dot_cy = (h as f32 - 2.0 * k) * 0.5;
    c.fill_circle(dot_cx, dot_cy, dot_r, dot_col, 0.96);

    let mut x = dot_cx + dot_r + dot_gap;
    let center_y = (h as f32 - 2.0 * k) * 0.5;
    for (i, seg) in segs.iter().enumerate() {
        if i > 0 {
            x += match (&segs[i - 1], seg) {
                (Seg::Sep, _) | (_, Seg::Sep) => sep_pad,
                _ => item_gap,
            };
        }
        match seg {
            Seg::Text { text, size, weight, color, mono } => {
                let y = center_y - *size * 0.66;
                x += if *mono {
                    c.mono(x, y, *size, *weight, *color, 1.0, Align::Left, text)
                } else {
                    c.text_clean(x, y, *size, *weight, *color, 1.0, Align::Left, text)
                };
            }
            Seg::Sep => {
                let sep_w = (1.0 * k).max(1.0);
                let sep_h = 14.0 * k;
                c.rect(x, center_y - sep_h * 0.5, sep_w, sep_h, [255, 255, 255], 0.12);
                x += sep_w;
            }
        }
    }

    // Sleek 2px bottom VRAM gauge
    if let Some((used, budget)) = s.vram_mb
        && budget > 0
    {
        let ratio = (used as f32 / budget as f32).clamp(0.0, 1.0);
        let bar_x = pad_x;
        let bar_w = (w as f32 - pad_x * 2.0).max(1.0);
        let bar_h = (2.0 * k).max(1.5);
        let bar_y = h as f32 - bar_h - 2.5 * k;
        let fill_col = if ratio >= 0.98 {
            p.danger
        } else if ratio >= 0.90 {
            p.warn
        } else {
            p.accent
        };
        c.rect(bar_x, bar_y, bar_w, bar_h, p.track, 0.85);
        c.rect(bar_x, bar_y, bar_w * ratio, bar_h, fill_col, 0.96);
    }

    c
}
