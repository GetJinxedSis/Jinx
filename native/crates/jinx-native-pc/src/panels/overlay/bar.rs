//! Sleek Jinx Carbon Horizontal Telemetry Strip (`Size::Bar`).
//!
//! Docked Top-Center (or Bottom-Center when `corner[1]` is bottom). Segments separated by `1 px`
//! vertical hairlines: status dot + `FPS → FG` + `ms` + `1%`, live inline scrolling frametime
//! sparkline, GPU % / Temp / Power, inline VRAM bar with target marker, and compact VRS + upscaler
//! pill. Gracefully drops lower-priority optional segments on narrow viewports so it never
//! overflows `picture[0]`.

use super::super::theme::Palette;
use super::draw::{Align, Face, Ground, Sheet, layout_scale, pal};
use super::{BoundState, HudSnapshot, pipeline_badge, status_dot_color, temp_color, vram_color};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bar {
    pub(super) fps: Option<f32>,
    pub(super) screen_fps: Option<f32>,
    pub(super) frame_ms: Option<f32>,
    pub(super) low1_ms: Option<f32>,
    pub(super) sparkline: Vec<f32>,
    pub(super) bound: BoundState,
    pub(super) gpu_busy_pct: Option<f32>,
    pub(super) gpu_temp_c: Option<u32>,
    pub(super) gpu_power_w: Option<f32>,
    pub(super) gpu_clock_mhz: Option<u32>,
    pub(super) vram: Option<(u64, u64, u64)>,
    pub(super) badge: String,
    pub(super) show_graph: bool,
    pub(super) show_sensors: bool,
}

#[derive(Clone)]
struct Run {
    text: String,
    size: f32,
    weight: i32,
    color: [u8; 3],
    mono: bool,
    width: f32,
}

enum Item {
    Runs { items: Vec<Run>, gap: f32, width: f32 },
    Pill { text: String, size: f32, h: f32, fg: [u8; 3], bg: [u8; 3], border: [u8; 3], mono: bool, width: f32 },
    Spark { w: f32, h: f32 },
    VramBar { w: f32, h: f32, ratio: f32, target_frac: f32, spill: bool, fill: [u8; 3] },
    Sep { width: f32 },
}

impl Item {
    fn width(&self) -> f32 {
        match self {
            Item::Runs { width, .. } | Item::Pill { width, .. } | Item::Sep { width } => *width,
            Item::Spark { w, .. } | Item::VramBar { w, .. } => *w,
        }
    }
}

impl Bar {
    /// Builds a horizontal strip from a live [`HudSnapshot`] honoring modular toggles.
    pub(super) fn from_hud(snap: &HudSnapshot, show_graph: bool, show_sensors: bool) -> Bar {
        Bar {
            fps: (snap.fps > 0.5).then_some(snap.fps),
            screen_fps: snap.screen_fps,
            frame_ms: (snap.frame_ms > 0.05).then_some(snap.frame_ms),
            low1_ms: snap.counted.then_some(snap.low1_ms).flatten(),
            sparkline: snap.sparkline.clone(),
            bound: snap.bound,
            gpu_busy_pct: snap.gpu_busy_pct,
            gpu_temp_c: snap.gpu_temp_c,
            gpu_power_w: snap.gpu_power_w,
            gpu_clock_mhz: snap.gpu_clock_mhz,
            vram: snap.vram,
            badge: pipeline_badge(snap),
            show_graph,
            show_sensors,
        }
    }

    #[cfg(test)]
    pub(super) fn build(
        frame_ms: Option<f32>,
        low_1pct_ms: Option<f32>,
        fg_fps: Option<u32>,
        vram_used_mib: Option<u64>,
        vram_budget_mib: Option<u64>,
        vrs_label: &'static str,
    ) -> Bar {
        let vram = match (vram_used_mib, vram_budget_mib) {
            (Some(u), Some(b)) => Some((u << 20, (b * 92 / 100) << 20, b << 20)),
            (Some(u), None) => Some((u << 20, 0, 0)),
            _ => None,
        };
        Bar {
            fps: frame_ms.filter(|&m| m > 0.05).map(|m| 1000.0 / m),
            screen_fps: fg_fps.map(|n| n as f32),
            frame_ms,
            low1_ms: low_1pct_ms,
            sparkline: Vec::new(),
            bound: BoundState::Healthy,
            gpu_busy_pct: None,
            gpu_temp_c: None,
            gpu_power_w: None,
            gpu_clock_mhz: None,
            vram,
            badge: format!("VRS {vrs_label}"),
            show_graph: false,
            show_sensors: false,
        }
    }

    pub(super) fn paint(&self, pct: u32, ground: &Ground, output_w: u32) -> Result<([u32; 2], Vec<u32>), String> {
        let p = pal();
        Ok(self.paint_with(pct, ground, output_w, &p))
    }

    pub(super) fn paint_with(&self, pct: u32, ground: &Ground, output_w: u32, p: &Palette) -> ([u32; 2], Vec<u32>) {
        let k = layout_scale(pct).max(0.55);
        let alpha = (0.58 + 0.30 * ground.covers).clamp(0.45, 0.90);
        let max_w = (output_w as f32 - 36.0 * k).max(200.0).min(output_w as f32);

        let pad_x = 13.0 * k;
        let dot_r = (2.7 * k).max(2.0);
        let dot_gap = 8.0 * k;
        let sep_pad = 8.5 * k;
        let item_gap = 6.0 * k;
        let h = (34.0 * k).ceil() as u32;

        let probe = Sheet::new([4, 4], k);
        let (_, main_h, main_asc) = probe.measure_metrics(Face::Mono, 14.5 * k, 700, "60");

        let want_graph = self.show_graph && self.sparkline.len() >= 2;
        let want_sensors = self.show_sensors
            && (self.gpu_temp_c.is_some() || self.gpu_power_w.is_some() || self.gpu_clock_mhz.is_some());
        let want_badge = !self.badge.is_empty();

        // Auto-adapt ladder: drop badge -> sensors -> graph -> 1% low -> GPU %.
        let tiers = [
            (want_graph, want_sensors, want_badge, true, true),
            (want_graph, want_sensors, false, true, true),
            (want_graph, false, false, true, true),
            (false, false, false, true, true),
            (false, false, false, false, true),
            (false, false, false, false, false),
        ];

        let mut chosen = Vec::new();
        let mut chosen_w = 0.0f32;
        for &(g, sn, b, l1, gpu) in &tiers {
            let items = self.build_items(&probe, k, p, g, sn, b, l1, gpu);
            let tw = measure_total(&items, dot_r, dot_gap, item_gap, sep_pad, pad_x);
            chosen = items;
            chosen_w = tw;
            if tw <= max_w {
                break;
            }
        }

        let w = (chosen_w.ceil().min(max_w.floor()).max(120.0)) as u32;
        let mut c = Sheet::new([w, h], k);

        let radius = (h as f32 * 0.5).min(10.0 * k);
        let (border_col, border_alpha) = if self.bound == BoundState::VramSpill {
            (p.danger, 0.58)
        } else {
            (p.border, 0.92)
        };
        c.backdrop(radius, alpha, p, border_col, border_alpha, true);

        let mid_y = h as f32 * 0.5;
        let baseline_y = mid_y + main_asc - main_h * 0.5;

        let dot_col = status_dot_color(self.bound, p);
        let dot_cx = pad_x + dot_r;
        if self.bound == BoundState::VramSpill {
            c.glow_dot(dot_cx, mid_y, dot_r, dot_col, 0.98);
        } else {
            c.dot(dot_cx, mid_y, dot_r, dot_col, 0.96);
        }

        let mut x = dot_cx + dot_r + dot_gap;
        let max_x = w as f32 - pad_x + 1.0;
        for (i, item) in chosen.iter().enumerate() {
            if i > 0 {
                x += match (&chosen[i - 1], item) {
                    (Item::Sep { .. }, _) | (_, Item::Sep { .. }) => sep_pad,
                    _ => item_gap,
                };
            }
            if x + item.width() > max_x && i > 0 {
                break;
            }
            match item {
                Item::Runs { items, gap, width } => {
                    let mut rx = x;
                    for (j, run) in items.iter().enumerate() {
                        if j > 0 {
                            rx += gap;
                        }
                        if run.mono {
                            c.mono_baseline(rx, baseline_y, run.size, run.weight, run.color, 1.0, Align::Left, &run.text);
                        } else {
                            c.text_baseline(rx, baseline_y, run.size, run.weight, run.color, 1.0, Align::Left, &run.text);
                        }
                        rx += run.width;
                    }
                    x += width;
                }
                Item::Pill { text, size, h: ph, fg, bg, border, mono, width } => {
                    let py = mid_y - ph * 0.5;
                    let border_a = if *border == [255, 255, 255] { 0.14 } else { 0.54 };
                    c.pill(x, py, *width, *ph, *bg, 0.92, *border, border_a);
                    if *mono {
                        c.mono_mid(x + width * 0.5, mid_y, *size, 600, *fg, 1.0, Align::Center, text);
                    } else {
                        c.text_mid(x + width * 0.5, mid_y, *size, 600, *fg, 0.98, Align::Center, text);
                    }
                    x += width;
                }
                Item::Spark { w: sw, h: sh } => {
                    let sy = mid_y - sh * 0.5;
                    c.fill_rounded_rect(x, sy, *sw, *sh, 4.0 * k, p.well, 0.94, Some([255, 255, 255]), 0.09);
                    c.sparkline(&self.sparkline, x, sy, *sw, *sh, p, false);
                    x += sw;
                }
                Item::VramBar { w: bw, h: bh, ratio, target_frac, spill, fill } => {
                    let by = mid_y - bh * 0.5;
                    c.vram_bar(
                        x,
                        by,
                        *bw,
                        *bh,
                        &[(x, x + bw * ratio, *fill, 0.96)],
                        Some(*target_frac),
                        *spill,
                        p,
                    );
                    x += bw;
                }
                Item::Sep { width } => {
                    c.vline(x, mid_y, 13.0 * k, [255, 255, 255], 0.14);
                    x += width;
                }
            }
        }

        (c.size, c.into_texels())
    }

    #[allow(clippy::too_many_arguments)]
    fn build_items(
        &self,
        probe: &Sheet,
        k: f32,
        p: &Palette,
        show_graph: bool,
        show_sensors: bool,
        show_badge: bool,
        show_low1: bool,
        show_gpu: bool,
    ) -> Vec<Item> {
        let main_sz = 14.5 * k;
        let fg_sz = 14.0 * k;
        let num_sz = 12.5 * k;
        let lbl_sz = 10.0 * k;
        let run_gap = 4.0 * k;
        let sep_w = (1.0 * k).clamp(1.0, 1.5);
        let mut items: Vec<Item> = Vec::new();

        // FPS block: 60 FPS [→ 120] [16.7ms] [1% 56]
        let fps_str = self.fps.map_or_else(|| "--".into(), |f| format!("{f:.0}"));
        let mut fps_runs = vec![
            measure_run(probe, fps_str, main_sz, 700, p.accent_hi, true),
            measure_run(probe, "FPS".into(), lbl_sz, 600, p.muted, false),
        ];
        if let Some(screen) = self.screen_fps {
            fps_runs.push(measure_run(probe, "→".into(), lbl_sz, 400, p.muted, false));
            fps_runs.push(measure_run(probe, format!("{screen:.0}"), fg_sz, 700, p.ok, true));
        }
        if let Some(ms) = self.frame_ms {
            fps_runs.push(measure_run(probe, format!("{ms:.1}ms"), num_sz, 600, p.text_sec, true));
        }
        if show_low1 && let Some(low1_ms) = self.low1_ms {
            fps_runs.push(measure_run(probe, "1%".into(), lbl_sz, 400, p.muted, false));
            fps_runs.push(measure_run(
                probe,
                format!("{:.0}", 1000.0 / low1_ms.max(0.01)),
                num_sz,
                600,
                p.text_sec,
                true,
            ));
        }
        items.push(runs_item(fps_runs, run_gap));

        // Live inline scrolling frametime sparkline (68 × 18 px scaled)
        if show_graph && self.sparkline.len() >= 2 {
            items.push(Item::Sep { width: sep_w });
            items.push(Item::Spark { w: 68.0 * k, h: 18.0 * k });
        }

        // Bottleneck pill + GPU %
        if show_gpu {
            let busy = self.gpu_busy_pct.filter(|v| v.is_finite());
            if self.bound != BoundState::Healthy || busy.is_some() {
                items.push(Item::Sep { width: sep_w });
                match self.bound {
                    BoundState::VramSpill => {
                        items.push(pill_item(probe, "SPILL".into(), 9.2 * k, 17.0 * k, 6.0 * k, p.danger, [42, 16, 22], p.danger, true));
                        if let Some(b) = busy {
                            items.push(runs_item(vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)], run_gap));
                        }
                    }
                    BoundState::CpuBound => {
                        items.push(pill_item(probe, "CPU".into(), 9.2 * k, 17.0 * k, 6.0 * k, p.warn, [38, 28, 12], p.warn, true));
                        if let Some(b) = busy {
                            items.push(runs_item(vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)], run_gap));
                        }
                    }
                    BoundState::GpuBound => {
                        let lbl = busy.map_or_else(|| "GPU".into(), |b| format!("GPU {b:.0}%"));
                        items.push(pill_item(probe, lbl, 9.2 * k, 17.0 * k, 6.0 * k, p.accent_hi, p.well, p.accent_dim, true));
                    }
                    BoundState::Healthy => {
                        if let Some(b) = busy {
                            items.push(runs_item(vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)], run_gap));
                        }
                    }
                }
            }
        }

        // Hardware sensors: temp °C · W · MHz
        if show_sensors {
            let mut sruns: Vec<Run> = Vec::new();
            let push_sep = |r: &mut Vec<Run>| {
                if !r.is_empty() {
                    r.push(measure_run(probe, "·".into(), lbl_sz, 400, p.muted, false));
                }
            };
            if let Some(t) = self.gpu_temp_c {
                push_sep(&mut sruns);
                sruns.push(measure_run(probe, format!("{t}°C"), 11.2 * k, 600, temp_color(Some(t), p, p.text_sec), true));
            }
            if let Some(pw) = self.gpu_power_w {
                push_sep(&mut sruns);
                sruns.push(measure_run(probe, format!("{pw:.0}W"), 11.2 * k, 600, p.text_sec, true));
            }
            if let Some(clk) = self.gpu_clock_mhz {
                push_sep(&mut sruns);
                sruns.push(measure_run(probe, format!("{clk}M"), 11.2 * k, 600, p.text_sec, true));
            }
            if !sruns.is_empty() {
                items.push(Item::Sep { width: sep_w });
                items.push(runs_item(sruns, 3.5 * k));
            }
        }

        // Inline VRAM bar + used/budget GB
        if let Some((used, target, budget)) = self.vram {
            items.push(Item::Sep { width: sep_w });
            let used_g = used as f64 / f64::from(1 << 30);
            let txt = if budget > 0 {
                format!("{used_g:.1}/{:.1}G", budget as f64 / f64::from(1 << 30))
            } else {
                format!("{used_g:.1}G")
            };
            let col = vram_color(used, target, budget, p, p.text);
            let fill = vram_color(used, target, budget, p, p.accent);
            items.push(runs_item(vec![measure_run(probe, txt, 11.2 * k, 600, col, true)], run_gap));
            if budget > 0 {
                let scale_b = budget.max(used).max(1) as f32;
                items.push(Item::VramBar {
                    w: 44.0 * k,
                    h: (4.0 * k).max(3.0),
                    ratio: (used as f32 / scale_b).clamp(0.0, 1.0),
                    target_frac: (target as f32 / scale_b).clamp(0.0, 1.0),
                    spill: used > budget,
                    fill,
                });
            }
        }

        // Compact VRS + Upscaler pill
        if show_badge && !self.badge.is_empty() {
            items.push(Item::Sep { width: sep_w });
            items.push(pill_item(probe, self.badge.clone(), 9.6 * k, 19.0 * k, 7.5 * k, p.accent_hi, p.well, [255, 255, 255], false));
        }

        items
    }
}

fn measure_run(probe: &Sheet, text: String, size: f32, weight: i32, color: [u8; 3], mono: bool) -> Run {
    let width = if mono {
        probe.measure_mono(size, weight, &text)
    } else {
        let face = if weight >= 600 { Face::Names } else { Face::Plain };
        probe.measure_face(face, size, weight, &text)
    };
    Run { text, size, weight, color, mono, width }
}

fn runs_item(items: Vec<Run>, gap: f32) -> Item {
    let mut width = 0.0;
    for (i, r) in items.iter().enumerate() {
        if i > 0 {
            width += gap;
        }
        width += r.width;
    }
    Item::Runs { items, gap, width }
}

#[allow(clippy::too_many_arguments)]
fn pill_item(
    probe: &Sheet,
    text: String,
    size: f32,
    h: f32,
    pad_x: f32,
    fg: [u8; 3],
    bg: [u8; 3],
    border: [u8; 3],
    mono: bool,
) -> Item {
    let tw = if mono {
        probe.measure_mono(size, 600, &text)
    } else {
        probe.measure_face(Face::Names, size, 600, &text)
    };
    Item::Pill { text, size, h, fg, bg, border, mono, width: tw + pad_x * 2.0 }
}

fn measure_total(items: &[Item], dot_r: f32, dot_gap: f32, item_gap: f32, sep_pad: f32, pad_x: f32) -> f32 {
    let mut content_w = dot_r * 2.0 + dot_gap;
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            content_w += match (&items[i - 1], item) {
                (Item::Sep { .. }, _) | (_, Item::Sep { .. }) => sep_pad,
                _ => item_gap,
            };
        }
        content_w += item.width();
    }
    content_w + pad_x * 2.0
}

#[cfg(test)]
mod tests {
    use super::super::look::Look;
    use super::*;

    #[test]
    fn bar_paints_compact_horizontal_strip() {
        let bar = Bar::build(Some(21.0), Some(30.0), Some(48), Some(4720), Some(5854), "Safe");
        let ([w, h], texels) = bar.paint(100, &Look::default().ground(), 1920).unwrap();
        assert!(w > 220 && (30..=40).contains(&h), "unexpected bar size {w}x{h}");
        assert_eq!(texels.len(), (w * h) as usize);
    }

    #[test]
    fn bar_with_sparkline_and_sensors_auto_adapts_to_narrow_viewport() {
        let mut bar = Bar::build(Some(16.7), Some(20.0), Some(120), Some(4410), Some(5152), "Safe");
        bar.sparkline = (0..48).map(|i| 15.0 + (i % 7) as f32 * 0.9).collect();
        bar.gpu_busy_pct = Some(88.0);
        bar.gpu_temp_c = Some(72);
        bar.gpu_power_w = Some(68.0);
        bar.gpu_clock_mhz = Some(2355);
        bar.show_graph = true;
        bar.show_sensors = true;
        bar.badge = "DLSS · VRS Safe".into();

        let ([wide_w, _], _) = bar.paint(100, &Look::default().ground(), 1920).unwrap();
        let ([narrow_w, _], _) = bar.paint(100, &Look::default().ground(), 480).unwrap();
        assert!(wide_w <= 1920);
        assert!(narrow_w <= 480, "narrow bar width {narrow_w} overflowed 480");
        assert!(narrow_w < wide_w, "expected graceful segment drop on narrow viewport");
    }
}
