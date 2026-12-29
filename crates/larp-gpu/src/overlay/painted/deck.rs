//! Jinx Carbon F9 Telemetry Deck.
//! Precision 352px frosted instrument card with hero monospace FPS, gradient-filled
//! frametime curve, compact 2×2 KPI cells, hardware sensors, and segmented VRAM bar.

use super::super::panels;
use super::canvas::{Align, Canvas, Face, pal};
use super::paint::DeckSnapshot;

const REF_H: f32 = 1080.0;

pub fn paint_deck(s: &DeckSnapshot, output_h: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let p = pal();
    let k = (output_h as f32 / REF_H).max(0.55) * panels::scale();
    let opacity = (0.58 + 0.34 * panels::opacity()).clamp(0.48, 0.92);

    let pad = 14.0 * k;
    let w = (352.0 * k).round() as u32;
    let pool_rows = s.pools.len().min(5);
    let extra_fw = if s.framewarp_status.is_some() { 18.0 } else { 0.0 };
    let extra_hw = if s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some() {
        18.0
    } else {
        0.0
    };
    let extra_shared = if s.shared_vram.is_some() { 18.0 } else { 0.0 };
    let extra_compile = if s.pipelines_compiling.0 + s.pipelines_compiling.1 > 0 { 18.0 } else { 0.0 };
    let extra_bench = if s.bench_status.is_some() { 26.0 } else { 0.0 };
    let base_h = 328.0 + extra_fw + extra_hw + extra_shared + extra_compile + extra_bench + (pool_rows as f32) * 18.0;
    let h = (base_h * k).ceil() as u32;

    let mut c = Canvas::new(w, h);
    c.k = k;

    let radius = 12.0 * k;
    let (border_col, border_alpha) = if s.bench_status.is_some() {
        (p.danger, 0.72)
    } else {
        ([255, 255, 255], 0.11)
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
    // Subtle top specular sheen
    c.rect(
        radius,
        1.0,
        (w as f32 - radius * 2.0).max(0.0),
        (1.0 * k).max(1.0),
        [255, 255, 255],
        0.09,
    );

    let mut y = 12.0 * k;
    let right = w as f32 - pad;
    let inner_w = right - pad;

    // Header: 6px accent dot + JINX + TELEMETRY tag on left, compact pill badge on right
    let dot_r = (3.0 * k).max(2.2);
    let dot_col = if s.bench_status.is_some() { p.danger } else { p.accent };
    c.fill_circle(pad + dot_r, y + 8.5 * k, dot_r, dot_col, 0.98);
    let hx = pad + dot_r * 2.0 + 7.0 * k;
    let jinx_w = c.text_clean(hx, y, 12.5 * k, 700, p.text, 1.0, Align::Left, "JINX");
    c.text_clean(hx + jinx_w + 5.0 * k, y + 1.0 * k, 11.0 * k, 600, p.muted, 0.95, Align::Left, "TELEMETRY");

    let badge = match &s.fg_badge {
        Some(fg) => format!("{} · {}", s.upscaler_badge, fg),
        None => s.upscaler_badge.clone(),
    };
    if !badge.is_empty() {
        let badge_sz = 10.5 * k;
        let bw = c.measure_face(Face::Plain, badge_sz, 600, &badge) + 12.0 * k;
        let bh = 18.0 * k;
        let bx = right - bw;
        let by = y - 1.0 * k;
        c.rounded_card(
            bx,
            by,
            bw,
            bh,
            bh * 0.5,
            p.well,
            p.well,
            0.92,
            Some([255, 255, 255]),
            0.10,
            1.0,
        );
        c.text_clean(
            bx + bw * 0.5,
            by + 2.0 * k,
            badge_sz,
            600,
            p.accent_hi,
            0.98,
            Align::Center,
            &badge,
        );
    }
    y += 24.0 * k;
    c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
    y += 8.0 * k;

    if let Some((el, tgt)) = s.bench_status {
        c.rounded_card(
            pad,
            y,
            inner_w,
            20.0 * k,
            5.0 * k,
            [44, 16, 22],
            [30, 12, 16],
            0.94,
            Some(p.danger),
            0.60,
            1.0,
        );
        c.fill_circle(pad + 9.0 * k, y + 10.0 * k, (2.5 * k).max(2.0), p.danger, 1.0);
        c.text_clean(pad + 17.0 * k, y + 2.5 * k, 11.0 * k, 700, p.danger, 1.0, Align::Left, "BENCHMARK REC");
        c.mono(
            right - 8.0 * k,
            y + 2.5 * k,
            11.0 * k,
            600,
            p.text,
            1.0,
            Align::Right,
            &format!("{el}s / {tgt}s · F12"),
        );
        y += 26.0 * k;
    }

    // Hero FPS row: 30px bold monospace FPS + FPS unit + -> XX FG FPS, right-aligned ms
    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    let mut x = pad;
    x += c.mono(x, y - 5.0 * k, 30.0 * k, 700, p.text, 1.0, Align::Left, &fps_str);
    x += 5.0 * k;
    x += c.text_clean(x, y + 11.0 * k, 11.5 * k, 600, p.muted, 1.0, Align::Left, "FPS");
    if let Some(screen) = s.screen_fps {
        x += 9.0 * k;
        c.mono(x, y + 5.0 * k, 18.0 * k, 700, p.ok, 1.0, Align::Left, &format!("→ {:.0}", screen));
    }
    let ms_str = if s.frame_ms > 0.05 { format!("{:.1} ms", s.frame_ms) } else { "-- ms".into() };
    c.mono(right, y + 7.0 * k, 16.0 * k, 600, p.accent_hi, 1.0, Align::Right, &ms_str);
    y += 38.0 * k;

    if let Some(fw) = &s.framewarp_status {
        c.text_clean(pad, y, 11.0 * k, 400, p.accent_hi, 0.92, Align::Left, fw);
        y += 18.0 * k;
    }

    // Frametime graph (50px tall): recessed #0C0C10 well with 16.7ms & 33.3ms reference hairlines
    let graph_h = 50.0 * k;
    c.rounded_card(
        pad,
        y,
        inner_w,
        graph_h,
        6.0 * k,
        p.well,
        p.well,
        0.92,
        Some([255, 255, 255]),
        0.075,
        1.0,
    );
    if s.sparkline.len() >= 2 {
        let mut sorted = s.sparkline.clone();
        sorted.sort_by(f32::total_cmp);
        let median = sorted[sorted.len() / 2].max(1.0);
        let max_ms = sorted.last().copied().unwrap_or(33.3).max(38.0);
        let inner_h = graph_h - 8.0 * k;
        let base_y = y + graph_h - 4.0 * k;

        let y60 = base_y - (16.667 / max_ms).clamp(0.0, 1.0) * inner_h;
        let y30 = base_y - (33.333 / max_ms).clamp(0.0, 1.0) * inner_h;
        c.hline(pad + 3.0 * k, y60, inner_w - 6.0 * k, [255, 255, 255], 0.08);
        c.hline(pad + 3.0 * k, y30, inner_w - 6.0 * k, p.warn, 0.14);

        let n = s.sparkline.len();
        let step_x = (inner_w - 6.0 * k) / (n.saturating_sub(1).max(1) as f32);
        let mut prev: Option<(f32, f32)> = None;
        for (i, &ms) in s.sparkline.iter().enumerate() {
            let px = pad + 3.0 * k + i as f32 * step_x;
            let py = base_y - (ms / max_ms).clamp(0.0, 1.0) * inner_h;
            let hitch = ms > median * 1.5;
            let col = if ms > 50.0 {
                p.danger
            } else if hitch {
                p.warn
            } else {
                p.accent
            };
            // Vertical gradient fill under curve (stronger near curve, fading to well)
            let col_h = (base_y - py).max(0.0);
            if col_h > 0.5 {
                let top_a = if hitch { 0.28 } else { 0.20 };
                let segs = 4;
                let slice_h = col_h / segs as f32;
                for s_idx in 0..segs {
                    let frac = 1.0 - (s_idx as f32 / segs as f32);
                    c.rect(px, py + s_idx as f32 * slice_h, step_x.max(1.0), slice_h + 0.5, col, top_a * frac * frac);
                }
            }
            if let Some(prev_pt) = prev {
                c.line(prev_pt, (px, py), (1.6 * k).max(1.2), col, 0.96);
            }
            prev = Some((px, py));
        }

        // Tiny reference labels clamped inside the sparkline well
        let lbl_min_y = y + 2.0 * k;
        let lbl_max_y = (base_y - 10.5 * k).max(lbl_min_y);
        let y30_lbl = if y30 - 11.0 * k < lbl_min_y {
            (y30 + 2.0 * k).clamp(lbl_min_y, lbl_max_y)
        } else {
            (y30 - 11.0 * k).clamp(lbl_min_y, lbl_max_y)
        };
        let y60_lbl = (y60 - 11.0 * k).clamp(lbl_min_y, lbl_max_y);
        c.mono(pad + 5.0 * k, y30_lbl, 8.5 * k, 400, p.muted, 0.72, Align::Left, "33.3");
        if (y60_lbl - y30_lbl).abs() >= 10.0 * k {
            c.mono(pad + 5.0 * k, y60_lbl, 8.5 * k, 400, p.muted, 0.72, Align::Left, "16.7");
        }
    }
    y += graph_h + 9.0 * k;

    // Compact 2×2 KPI cards (1% LOW, 0.1% LOW, HITCHES 60S, GPU LOAD)
    let gap = 6.0 * k;
    let cell_w = (inner_w - gap) * 0.5;
    let cell_h = 40.0 * k;

    let fmt_fps_ms = |opt: Option<f32>| match opt {
        Some(ms) => (format!("{:.0}", 1000.0 / ms.max(0.1)), format!("{:.1} ms", ms)),
        None => ("--".into(), String::new()),
    };
    let (low1_val, low1_sub) = fmt_fps_ms(s.low1_ms);
    let (low01_val, low01_sub) = fmt_fps_ms(s.low01_ms);
    let hitch_col = if s.hitch_count >= 12 {
        p.danger
    } else if s.hitch_count >= 4 {
        p.warn
    } else {
        p.ok
    };
    let (gpu_val, gpu_sub, gpu_col) = match (s.gpu_busy_pct, s.copied_mb_per_frame) {
        (Some(busy), Some(copied)) if !busy.is_nan() => {
            (format!("{busy:.0}%"), format!("{copied:.0} MB/f"), p.accent_hi)
        }
        (_, Some(copied)) => (format!("{copied:.0}"), "MB/f".into(), p.accent_hi),
        _ => ("--".into(), String::new(), p.text_sec),
    };

    let draw_cell = |c: &mut Canvas, cx: f32, cy: f32, label: &str, val: &str, sub: &str, val_col: [u8; 3]| {
        c.rounded_card(
            cx,
            cy,
            cell_w,
            cell_h,
            6.0 * k,
            p.surface,
            p.surface,
            0.90,
            Some([255, 255, 255]),
            0.075,
            1.0,
        );
        c.text_clean(cx + 9.0 * k, cy + 4.5 * k, 9.5 * k, 600, p.muted, 0.95, Align::Left, label);
        let vw = c.mono(cx + 9.0 * k, cy + 17.5 * k, 14.5 * k, 700, val_col, 1.0, Align::Left, val);
        if !sub.is_empty() {
            c.mono(cx + 9.0 * k + vw + 5.0 * k, cy + 20.5 * k, 10.0 * k, 400, p.text_sec, 0.9, Align::Left, sub);
        }
    };

    draw_cell(&mut c, pad, y, "1% LOW", &low1_val, &low1_sub, p.text);
    draw_cell(&mut c, pad + cell_w + gap, y, "0.1% LOW", &low01_val, &low01_sub, p.text);
    y += cell_h + gap;
    draw_cell(&mut c, pad, y, "HITCHES 60S", &format!("{}", s.hitch_count), "", hitch_col);
    draw_cell(&mut c, pad + cell_w + gap, y, "GPU LOAD", &gpu_val, &gpu_sub, gpu_col);
    y += cell_h + 10.0 * k;

    // Hardware sensors + Commit RAM rows
    let row_sz = 11.5 * k;
    let draw_kv = |c: &mut Canvas, y: f32, label: &str, val: &str, val_col: [u8; 3]| {
        c.text_clean(pad, y, row_sz, 400, p.text_sec, 0.92, Align::Left, label);
        c.mono(right, y, row_sz, 600, val_col, 1.0, Align::Right, val);
    };
    if s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some() {
        let mut parts = Vec::new();
        if let Some(t) = s.gpu_temp_c {
            parts.push(format!("{t}°C"));
        }
        if let Some(w_val) = s.gpu_power_w {
            parts.push(format!("{w_val:.0}W"));
        }
        if let Some(clk) = s.gpu_clock_mhz {
            parts.push(format!("{clk} MHz"));
        }
        let temp_col = match s.gpu_temp_c {
            Some(t) if t >= 86 => p.danger,
            Some(t) if t >= 78 => p.warn,
            _ => p.text,
        };
        draw_kv(&mut c, y, "GPU Sensors", &parts.join(" · "), temp_col);
        y += 18.0 * k;
    }
    draw_kv(
        &mut c,
        y,
        "Commit RAM",
        &format!("{:.2} GB", s.commit_bytes as f64 / (1024.0 * 1024.0 * 1024.0)),
        p.text,
    );
    y += 22.0 * k;

    // VRAM section: status dot + VRAM + used/target/budget MB, segmented bar + target marker
    if let Some((used, target, budget)) = s.vram {
        let used_mb = used >> 20;
        let target_mb = target >> 20;
        let budget_mb = budget >> 20;
        let ratio = if budget > 0 { used as f32 / budget as f32 } else { 0.0 };
        let vram_col = if used > budget {
            p.danger
        } else if used > target {
            p.warn
        } else {
            p.ok
        };
        c.hline(pad, y - 4.0 * k, inner_w, [255, 255, 255], 0.07);
        let dot_vr = (3.0 * k).max(2.0);
        c.fill_circle(pad + dot_vr, y + 7.5 * k, dot_vr, vram_col, 1.0);
        c.text_clean(pad + dot_vr * 2.0 + 6.0 * k, y, row_sz, 600, p.text_sec, 1.0, Align::Left, "VRAM");
        c.mono(
            right,
            y,
            row_sz,
            600,
            vram_col,
            1.0,
            Align::Right,
            &format!("{used_mb} / {target_mb} / {budget_mb} MB"),
        );
        y += 18.0 * k;

        let bar_h = (6.0 * k).max(4.0);
        c.rounded_card(pad, y, inner_w, bar_h, bar_h * 0.5, p.track, p.track, 0.92, None, 0.0, 0.0);
        let scale_b = budget.max(used).max(1) as f32;
        let mut bx = pad;
        for (_, bytes, col) in &s.pools {
            let seg_w = (*bytes as f32 / scale_b) * inner_w;
            if seg_w >= 1.0 {
                c.rect(bx, y, seg_w.min(right - bx), bar_h, *col, 0.94);
                bx += seg_w;
            }
        }
        let used_end = pad + (ratio.clamp(0.0, 1.0) * inner_w);
        if used_end > bx + 1.0 {
            c.rect(bx, y, used_end - bx, bar_h, p.muted, 0.65);
        }
        let target_x = pad + ((target as f32 / scale_b).clamp(0.0, 1.0) * inner_w);
        c.rect(target_x, y - 2.0 * k, (1.5 * k).max(1.0), bar_h + 4.0 * k, p.text, 0.95);
        y += bar_h + 8.0 * k;

        for (name, bytes, col) in s.pools.iter().take(5) {
            c.fill_circle(pad + 3.0 * k, y + 6.5 * k, (2.6 * k).max(2.0), *col, 0.96);
            c.text_clean(pad + 11.0 * k, y, 11.0 * k, 400, p.text, 0.88, Align::Left, name);
            let sz = if *bytes >= 1 << 30 {
                format!("{:.2} GB", *bytes as f64 / (1024.0 * 1024.0 * 1024.0))
            } else {
                format!("{} MB", *bytes >> 20)
            };
            c.mono(right, y, 11.0 * k, 600, p.text_sec, 1.0, Align::Right, &sz);
            y += 18.0 * k;
        }
        if let Some((sh_used, sh_bud)) = s.shared_vram {
            draw_kv(
                &mut c,
                y,
                "Shared Sysmem",
                &format!("{} / {} MB", sh_used >> 20, sh_bud >> 20),
                if sh_used > sh_bud { p.danger } else { p.text_sec },
            );
            y += 18.0 * k;
        }
    }

    // Pipelines footer
    c.hline(pad, y - 2.0 * k, inner_w, [255, 255, 255], 0.06);
    y += 3.0 * k;
    draw_kv(&mut c, y, "Pipelines", &format!("{}", s.pipelines_ready), p.text_sec);
    y += 18.0 * k;
    let (making, queued) = s.pipelines_compiling;
    if making + queued > 0 {
        draw_kv(&mut c, y, "Compiling", &format!("{making} active · {queued} queued"), p.warn);
    }

    c.into_straight()
}
