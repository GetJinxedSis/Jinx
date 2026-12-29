//! Sleek Horizontal Telemetry Strip (`Size::Bar`) for Top-Center / Bottom-Center docking.
//! Auto-adapts to `output_w` by gracefully dropping lower-priority optional segments
//! (`badge` -> `sensors` -> `graph`, then secondary stats on ultra-narrow viewports).

use super::super::panels::{self, Part};
use super::super::theme::Palette;
use super::canvas::{Align, Canvas, Face, pal};
use super::paint::{BoundState, HudSnapshot};
use super::{
    draw_sparkline, pipeline_badge, rounded_pill_mask, status_dot_color, temp_color, vram_color,
};

const REF_H: f32 = 1080.0;

pub(super) fn paint(s: &HudSnapshot, output_w: u32, output_h: u32) -> Canvas {
    let p = pal();
    paint_with(s, output_w, output_h, &p)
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
    Pill { text: String, size: f32, h: f32, fg: [u8; 3], bg: [u8; 3], border: [u8; 3], width: f32 },
    Spark { w: f32, h: f32 },
    VramBar { w: f32, h: f32, ratio: f32, target_frac: f32, fill: [u8; 3] },
    Sep { width: f32 },
}

impl Item {
    fn width(&self) -> f32 {
        match self {
            Item::Runs { width, .. }
            | Item::Pill { width, .. }
            | Item::Sep { width } => *width,
            Item::Spark { w, .. } | Item::VramBar { w, .. } => *w,
        }
    }
}

fn measure_run(probe: &Canvas, text: String, size: f32, weight: i32, color: [u8; 3], mono: bool) -> Run {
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

fn pill_item(
    probe: &Canvas,
    text: String,
    size: f32,
    h: f32,
    pad_x: f32,
    fg: [u8; 3],
    bg: [u8; 3],
    border: [u8; 3],
) -> Item {
    let tw = probe.measure_mono(size, 600, &text);
    Item::Pill { text, size, h, fg, bg, border, width: tw + pad_x * 2.0 }
}

fn badge_pill_item(
    probe: &Canvas,
    text: String,
    size: f32,
    h: f32,
    pad_x: f32,
    fg: [u8; 3],
    bg: [u8; 3],
    border: [u8; 3],
) -> Item {
    let tw = probe.measure_face(Face::Names, size, 600, &text);
    Item::Pill { text, size, h, fg, bg, border, width: tw + pad_x * 2.0 }
}

fn build_items(
    probe: &Canvas,
    s: &HudSnapshot,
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
    let sep_w = (1.0 * k).max(1.0);
    let mut items: Vec<Item> = Vec::new();

    if let Some((el, tgt)) = s.bench_status {
        items.push(runs_item(
            vec![measure_run(probe, format!("REC {el}/{tgt}s"), lbl_sz, 700, p.danger, true)],
            run_gap,
        ));
        items.push(Item::Sep { width: sep_w });
    }

    // FPS block (baseline-aligned): 60 FPS [→ 120] 16.7ms [1% 56]
    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    let mut fps_runs = vec![
        measure_run(probe, fps_str, main_sz, 700, p.text, true),
        measure_run(probe, "FPS".into(), lbl_sz, 600, p.muted, false),
    ];
    if let Some(screen) = s.screen_fps {
        fps_runs.push(measure_run(probe, "→".into(), lbl_sz, 400, p.muted, false));
        fps_runs.push(measure_run(probe, format!("{screen:.0}"), fg_sz, 700, p.ok, true));
    }
    fps_runs.push(measure_run(probe, format!("{:.1}ms", s.frame_ms), num_sz, 600, p.text_sec, true));
    if show_low1
        && s.counted
        && let Some(low1_ms) = s.low1_ms
    {
        fps_runs.push(measure_run(probe, "1%".into(), lbl_sz, 400, p.muted, false));
        fps_runs.push(measure_run(probe, format!("{:.0}", 1000.0 / low1_ms.max(0.01)), num_sz, 600, p.text_sec, true));
    }
    items.push(runs_item(fps_runs, run_gap));

    // Inline frametime sparkline (92 × 18 px scaled)
    if show_graph && s.sparkline.len() >= 2 {
        items.push(Item::Sep { width: sep_w });
        items.push(Item::Spark { w: 92.0 * k, h: 18.0 * k });
    }

    // Bottleneck pill + GPU % block
    if show_gpu {
        let busy = s.gpu_busy_pct.filter(|v| v.is_finite());
        let noteworthy = s.bound != BoundState::Healthy;
        if noteworthy || busy.is_some() {
            items.push(Item::Sep { width: sep_w });
            match s.bound {
                BoundState::VramSpill => {
                    items.push(pill_item(probe, "SPILL".into(), 9.5 * k, 17.0 * k, 6.0 * k, p.danger, [42, 16, 22], p.danger));
                    if let Some(b) = busy {
                        items.push(runs_item(
                            vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)],
                            run_gap,
                        ));
                    }
                }
                BoundState::CpuBound => {
                    items.push(pill_item(probe, "CPU".into(), 9.5 * k, 17.0 * k, 6.0 * k, p.warn, [38, 28, 12], p.warn));
                    if let Some(b) = busy {
                        items.push(runs_item(
                            vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)],
                            run_gap,
                        ));
                    }
                }
                BoundState::GpuBound => {
                    let lbl = match busy {
                        Some(b) => format!("GPU {b:.0}%"),
                        None => "GPU".into(),
                    };
                    items.push(pill_item(probe, lbl, 9.5 * k, 17.0 * k, 6.0 * k, p.accent_hi, p.well, p.accent_dim));
                }
                BoundState::Healthy => {
                    if let Some(b) = busy {
                        items.push(runs_item(
                            vec![measure_run(probe, format!("GPU {b:.0}%"), 11.5 * k, 600, p.accent_hi, true)],
                            run_gap,
                        ));
                    }
                }
            }
        }
    }

    // Optional sensors: 72°C · 68W · 2355M
    if show_sensors {
        let mut sruns: Vec<Run> = Vec::new();
        let push_sep = |r: &mut Vec<Run>| {
            if !r.is_empty() {
                r.push(measure_run(probe, "·".into(), lbl_sz, 400, p.muted, false));
            }
        };
        if let Some(t) = s.gpu_temp_c {
            push_sep(&mut sruns);
            let tc = temp_color(Some(t), p, p.text_sec);
            sruns.push(measure_run(probe, format!("{t}°C"), 11.5 * k, 600, tc, true));
        }
        if let Some(w_val) = s.gpu_power_w {
            push_sep(&mut sruns);
            sruns.push(measure_run(probe, format!("{w_val:.0}W"), 11.5 * k, 600, p.text_sec, true));
        }
        if let Some(clk) = s.gpu_clock_mhz {
            push_sep(&mut sruns);
            sruns.push(measure_run(probe, format!("{clk}M"), 11.5 * k, 600, p.text_sec, true));
        }
        if !sruns.is_empty() {
            items.push(Item::Sep { width: sep_w });
            items.push(runs_item(sruns, 3.5 * k));
        }
    }

    // VRAM block: 4.4/5.0G + inline 44 × 4 px rounded bar with target tick
    if let Some((used, target, budget)) = s.vram {
        items.push(Item::Sep { width: sep_w });
        let used_g = used as f64 / (1024.0 * 1024.0 * 1024.0);
        let text = if budget > 0 {
            format!("{used_g:.1}/{:.1}G", budget as f64 / (1024.0 * 1024.0 * 1024.0))
        } else {
            format!("{used_g:.1}G")
        };
        let col = vram_color(used, target, budget, p, p.text);
        let fill = vram_color(used, target, budget, p, p.accent);
        items.push(runs_item(
            vec![measure_run(probe, text, 11.5 * k, 600, col, true)],
            run_gap,
        ));
        if budget > 0 {
            let scale_b = budget.max(used).max(1) as f32;
            items.push(Item::VramBar {
                w: 44.0 * k,
                h: (4.0 * k).max(3.0),
                ratio: (used as f32 / scale_b).clamp(0.0, 1.0),
                target_frac: (target as f32 / scale_b).clamp(0.0, 1.0),
                fill,
            });
        }
    }

    // Right pipeline badge pill
    if show_badge {
        let badge = pipeline_badge(s);
        if !badge.is_empty() {
            items.push(Item::Sep { width: sep_w });
            items.push(badge_pill_item(
                probe,
                badge,
                9.8 * k,
                19.0 * k,
                7.5 * k,
                p.accent_hi,
                p.well,
                [255, 255, 255],
            ));
        }
    }

    items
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

pub(super) fn paint_with(s: &HudSnapshot, output_w: u32, output_h: u32, p: &Palette) -> Canvas {
    let k = (output_h as f32 / REF_H).max(0.55) * panels::scale();
    let opacity = (0.58 + 0.34 * panels::opacity()).clamp(0.48, 0.92);
    let max_w = (output_w as f32 - 36.0 * k).max(240.0).min(output_w as f32);

    let pad_x = 13.0 * k;
    let dot_r = (2.7 * k).max(2.0);
    let dot_gap = 8.0 * k;
    let sep_pad = 8.5 * k;
    let item_gap = 6.0 * k;
    let h = (34.0 * k).ceil() as u32;

    let mut probe = Canvas::new(4, 4);
    probe.k = k;
    let (_, main_h, main_asc) = probe.measure_metrics(Face::Mono, 14.5 * k, 700, "60");

    let want_graph = panels::shows(Part::Graph) && s.sparkline.len() >= 2;
    let want_sensors = panels::shows(Part::Sensors)
        && (s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some());
    let want_badge = !pipeline_badge(s).is_empty();

    // Graceful degradation ladder: drop badge -> sensors -> graph -> 1% low -> GPU % only if too wide.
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
        let items = build_items(&probe, s, k, p, g, sn, b, l1, gpu);
        let tw = measure_total(&items, dot_r, dot_gap, item_gap, sep_pad, pad_x);
        chosen = items;
        chosen_w = tw;
        if tw <= max_w {
            break;
        }
    }

    let w = (chosen_w.ceil().min(max_w.floor()).max(120.0)) as u32;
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
    // 1px top specular sheen
    c.rect(
        radius,
        1.0,
        (w as f32 - radius * 2.0).max(0.0),
        (1.0 * k).max(1.0),
        [255, 255, 255],
        0.10,
    );

    let mid_y = h as f32 * 0.5;
    let baseline_y = mid_y + main_asc - main_h * 0.5;

    let dot_col = status_dot_color(s, p);
    let dot_cx = pad_x + dot_r;
    if s.bench_status.is_some() || s.bound == BoundState::VramSpill {
        c.glow_dot(dot_cx, mid_y, dot_r, dot_col, 0.98);
    } else {
        c.fill_circle(dot_cx, mid_y, dot_r, dot_col, 0.96);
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
            Item::Pill { text, size, h: ph, fg, bg, border, width } => {
                let py = mid_y - ph * 0.5;
                let border_a = if *border == [255, 255, 255] { 0.12 } else { 0.52 };
                c.rounded_card(x, py, *width, *ph, ph * 0.5, *bg, *bg, 0.92, Some(*border), border_a, 1.0);
                if *border == [255, 255, 255] {
                    c.text_mid(x + width * 0.5, mid_y, *size, 600, *fg, 0.98, Align::Center, text);
                } else {
                    c.mono_mid(x + width * 0.5, mid_y, *size, 600, *fg, 1.0, Align::Center, text);
                }
                x += width;
            }
            Item::Spark { w: sw, h: sh } => {
                let sy = mid_y - sh * 0.5;
                c.rounded_card(x, sy, *sw, *sh, 4.0 * k, p.well, p.well, 0.94, Some([255, 255, 255]), 0.08, 1.0);
                draw_sparkline(&mut c, &s.sparkline, x, sy, *sw, *sh, k, p, false);
                x += sw;
            }
            Item::VramBar { w: bw, h: bh, ratio, target_frac, fill } => {
                let by = mid_y - bh * 0.5;
                let fill_end = x + bw * ratio;
                let x0 = x.floor().max(0.0) as i32;
                let y0 = by.floor().max(0.0) as i32;
                let x1 = ((x + bw).ceil() as i32).min(c.w as i32);
                let y1 = ((by + bh).ceil() as i32).min(c.h as i32);
                for py in y0..y1 {
                    let fy = py as f32 + 0.5;
                    for px in x0..x1 {
                        let fx = px as f32 + 0.5;
                        let mask = rounded_pill_mask(fx, fy, x, by, *bw, *bh);
                        if mask > 0.0 {
                            c.put(px, py, p.track, 0.92 * mask);
                            if fx <= fill_end {
                                let fcov = (fill_end - (fx - 0.5)).clamp(0.0, 1.0);
                                c.put(px, py, *fill, 0.96 * mask * fcov);
                            }
                        }
                    }
                }
                // Crisp white target tick
                let tick_x = x + target_frac * bw;
                c.rect(tick_x, by - 1.5 * k, (1.2 * k).max(1.0), bh + 3.0 * k, p.text, 0.95);
                x += bw;
            }
            Item::Sep { width } => {
                let sep_h = 13.0 * k;
                c.rect(x, mid_y - sep_h * 0.5, *width, sep_h, [255, 255, 255], 0.12);
                x += width;
            }
        }
    }

    c
}
