//! Compact Jinx Carbon F9 Performance Pill (`Size::Pill`).
//!
//! One translucent obsidian capsule with a live status dot, pixel-baseline-aligned monospace
//! telemetry (`FPS → FG`, `ms`, `1%`), compact upscaler/VRS badge, VRAM readout, and a sleek
//! `2 px` rounded bottom VRAM fill gauge.

use super::super::theme::Palette;
use super::draw::{Align, Face, Ground, Sheet, layout_scale, pal};
use super::{BoundState, HudSnapshot, pipeline_badge, status_dot_color, vram_color};

/// Data model for the compact capsule (also reused by [`super::line`] when no F9 panel is open).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Said {
    pub(super) fps: Option<f32>,
    pub(super) shown: Option<f32>,
    pub(super) frame_ms: Option<f32>,
    pub(super) low1_ms: Option<f32>,
    pub(super) badge: String,
    pub(super) vram: Option<(u64, u64, u64)>,
    pub(super) bound: BoundState,
    pub(super) detail: bool,
}

enum Seg {
    Text { text: String, size: f32, weight: i32, color: [u8; 3], mono: bool },
    Sep,
}

impl Said {
    /// Lightweight constructor preserved for [`super::line`] compatibility.
    /// `frame`, `slow`: milliseconds; `shown`: pictures/s with FG; `detail`: show `ms` & `1%` low.
    pub(super) fn of(frame: Option<f32>, slow: Option<f32>, shown: Option<u32>, detail: bool) -> Said {
        let fps = frame.filter(|&ms| ms > 0.05).map(|ms| 1000.0 / ms);
        Said {
            fps,
            shown: shown.map(|n| n as f32),
            frame_ms: frame.filter(|&ms| ms > 0.05),
            low1_ms: slow.filter(|&ms| ms > 0.05),
            badge: String::new(),
            vram: None,
            bound: BoundState::Healthy,
            detail,
        }
    }

    /// Rich Carbon snapshot constructor used by the `Pill` F9 tier.
    pub(super) fn from_hud(snap: &HudSnapshot, detail: bool) -> Said {
        Said {
            fps: (snap.fps > 0.5).then_some(snap.fps),
            shown: snap.screen_fps,
            frame_ms: (snap.frame_ms > 0.05).then_some(snap.frame_ms),
            low1_ms: snap.counted.then_some(snap.low1_ms).flatten(),
            badge: pipeline_badge(snap),
            vram: snap.vram,
            bound: snap.bound,
            detail,
        }
    }

    /// Paints the capsule at `pct` scale over the active Carbon theme, returning `([w, h], texels)`.
    pub(super) fn paint(&self, pct: u32, ground: &Ground) -> Result<([u32; 2], Vec<u32>), String> {
        let p = pal();
        Ok(self.paint_with(pct, ground, &p))
    }

    pub(super) fn paint_with(&self, pct: u32, ground: &Ground, p: &Palette) -> ([u32; 2], Vec<u32>) {
        let k = layout_scale(pct).max(0.55);
        let alpha = (0.58 + 0.30 * ground.covers).clamp(0.45, 0.90);

        let main_sz = 14.5 * k;
        let num_sz = 13.0 * k;
        let label_sz = 10.5 * k;
        let mut segs: Vec<Seg> = Vec::new();

        let fps_str = self.fps.map_or_else(|| "--".into(), |f| format!("{f:.0}"));
        segs.push(Seg::Text { text: fps_str, size: main_sz, weight: 700, color: p.accent_hi, mono: true });
        segs.push(Seg::Text { text: "FPS".into(), size: label_sz, weight: 600, color: p.muted, mono: false });

        if let Some(screen) = self.shown {
            segs.push(Seg::Text { text: "→".into(), size: label_sz, weight: 400, color: p.muted, mono: false });
            segs.push(Seg::Text {
                text: format!("{screen:.0}"),
                size: main_sz,
                weight: 700,
                color: p.ok,
                mono: true,
            });
        }

        if self.detail {
            if let Some(ms) = self.frame_ms {
                segs.push(Seg::Sep);
                segs.push(Seg::Text {
                    text: format!("{ms:.1}"),
                    size: num_sz,
                    weight: 600,
                    color: p.text,
                    mono: true,
                });
                segs.push(Seg::Text { text: "ms".into(), size: label_sz, weight: 400, color: p.muted, mono: false });
            }
            if let Some(low1_ms) = self.low1_ms {
                segs.push(Seg::Text { text: "1%".into(), size: label_sz, weight: 400, color: p.muted, mono: false });
                segs.push(Seg::Text {
                    text: format!("{:.0}", 1000.0 / low1_ms.max(0.01)),
                    size: num_sz,
                    weight: 600,
                    color: p.text_sec,
                    mono: true,
                });
            }
        }

        if !self.badge.is_empty() {
            segs.push(Seg::Sep);
            segs.push(Seg::Text {
                text: self.badge.clone(),
                size: label_sz,
                weight: 600,
                color: p.accent_hi,
                mono: false,
            });
        }

        if let Some((used, target, budget)) = self.vram {
            let col = vram_color(used, target, budget, p, p.text);
            segs.push(Seg::Sep);
            segs.push(Seg::Text {
                text: format!("{:.1}G", used as f64 / f64::from(1 << 30)),
                size: 12.2 * k,
                weight: 600,
                color: col,
                mono: true,
            });
        }

        let pad_x = 13.0 * k;
        let dot_r = (2.6 * k).max(2.0);
        let dot_gap = 8.0 * k;
        let sep_pad = 8.5 * k;
        let item_gap = 4.5 * k;
        let h = (34.0 * k).ceil() as u32;

        let probe = Sheet::new([4, 4], k);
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
                Seg::Sep => (1.0 * k).clamp(1.0, 1.5),
            };
        }

        let w = (content_w + pad_x * 2.0).ceil() as u32;
        let mut c = Sheet::new([w, h], k);

        let radius = (h as f32 * 0.5).min(10.0 * k);
        let (border_col, border_alpha) = if self.bound == BoundState::VramSpill {
            (p.danger, 0.58)
        } else {
            (p.border, 0.92)
        };
        c.backdrop(radius, alpha, p, border_col, border_alpha, true);

        let has_gauge = self.vram.is_some_and(|(_, _, budget)| budget > 0);
        let body_mid = (h as f32 - if has_gauge { 3.5 * k } else { 0.0 }) * 0.5;
        let baseline_y = body_mid + main_asc - main_h * 0.5;

        let dot_col = status_dot_color(self.bound, p);
        let dot_cx = pad_x + dot_r;
        if self.bound == BoundState::VramSpill {
            c.glow_dot(dot_cx, body_mid, dot_r, dot_col, 0.98);
        } else {
            c.dot(dot_cx, body_mid, dot_r, dot_col, 0.96);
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
                    let sep_w = (1.0 * k).clamp(1.0, 1.5);
                    c.vline(x, body_mid, 13.0 * k, [255, 255, 255], 0.14);
                    x += sep_w;
                }
            }
        }

        if let Some((used, target, budget)) = self.vram
            && budget > 0
        {
            let ratio = (used as f32 / budget as f32).clamp(0.0, 1.0);
            let bar_x = pad_x;
            let bar_w = (w as f32 - pad_x * 2.0).max(2.0);
            let bar_h = (2.0 * k).max(1.5);
            let bar_y = h as f32 - bar_h - 2.5 * k;
            let fill_col = vram_color(used, target, budget, p, p.accent);
            let spill = used > budget;
            c.vram_bar(
                bar_x,
                bar_y,
                bar_w,
                bar_h,
                &[(bar_x, bar_x + bar_w * ratio, fill_col, 0.96)],
                None,
                spill,
                p,
            );
        }

        (c.size, c.into_texels())
    }
}

#[cfg(test)]
mod tests {
    use super::super::look::Look;
    use super::*;

    #[test]
    fn pill_renders_baseline_aligned_capsule_with_vram_gauge() {
        let mut said = Said::of(Some(16.7), Some(20.0), Some(118), true);
        said.badge = "DLSS · VRS Safe".into();
        said.vram = Some((4410 << 20, 4830 << 20, 5152 << 20));
        let ([w, h], texels) = said.paint(100, &Look::default().ground()).unwrap();
        assert_eq!((h, texels.len()), (34, (w * h) as usize));
        assert_eq!(texels[0] >> 24, 0, "rounded corners must be transparent");
        let mid_a = texels[(w * h / 2 + 4) as usize] >> 24;
        assert!((140..=235).contains(&mid_a), "expected translucent glass backdrop, got alpha {mid_a}");
        assert!(
            texels.iter().filter(|&&t| (t & 0x00ff_ffff) == 0x007d_d3fc).count() > 20,
            "expected accent_hi digits in Obsidian Ice pill"
        );
    }

    #[test]
    fn line_mode_without_detail_is_narrower_than_detailed_pill() {
        let short = Said::of(Some(16.7), Some(20.0), Some(118), false);
        let full = Said::of(Some(16.7), Some(20.0), Some(118), true);
        let ([sw, sh], _) = short.paint(100, &Look::default().ground()).unwrap();
        let ([fw, fh], _) = full.paint(100, &Look::default().ground()).unwrap();
        assert_eq!(sh, fh);
        assert!(sw < fw, "short width {sw} should be narrower than full width {fw}");
    }
}
