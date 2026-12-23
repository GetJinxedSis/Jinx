//! Warm Noir & Champagne Gold F9 Telemetry Deck.
//! Displays FPS + Screen FG FPS, active Upscaler/FG badges, 120-frame rolling frametime
//! sparkline, 1%/0.1%/Max lows + 60s hitch counter, GPU busy + copy bandwidth + NVML thermals/power/clocks,
//! VRAM budget gauge + pressure status dot + pool breakdown, pipeline status, and F12 benchmark status.

use super::super::panels;
use super::canvas::{Align, Canvas, noir};
use super::paint::DeckSnapshot;

const REF_H: f32 = 1080.0;

pub fn paint_deck(s: &DeckSnapshot, output_h: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let k = (output_h as f32 / REF_H).max(0.55) * panels::scale();
    let opacity = (0.48 + 0.46 * panels::opacity()).clamp(0.35, 0.96);

    let pad = 14.0 * k;
    let w = (344.0 * k).round() as u32;
    let pool_rows = s.pools.len().min(5);
    let extra_fw = if s.framewarp_status.is_some() { 18.0 } else { 0.0 };
    let extra_hw = if s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some() { 18.0 } else { 0.0 };
    let extra_shared = if s.shared_vram.is_some() { 18.0 } else { 0.0 };
    let extra_compile = if s.pipelines_compiling.0 + s.pipelines_compiling.1 > 0 { 18.0 } else { 0.0 };
    let extra_bench = if s.bench_status.is_some() { 22.0 } else { 0.0 };
    let base_h = 286.0 + extra_fw + extra_hw + extra_shared + extra_compile + extra_bench + (pool_rows as f32) * 18.0;
    let h = (base_h * k).ceil() as u32;

    let mut c = Canvas::new(w, h);
    c.k = k;

    let radius = 12.0 * k;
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
        0.38,
        (1.0 * k).max(1.0),
    );
    // Champagne gold left accent bar inside header
    c.rect(pad, 12.0 * k, 3.0 * k, 16.0 * k, noir::GOLD, 0.95);

    let mut y = 10.0 * k;
    let right = w as f32 - pad;

    // Header: JINX TELEMETRY + active pipeline badge
    c.text_clean(pad + 8.0 * k, y, 13.0 * k, 700, noir::GOLD_BRIGHT, 1.0, Align::Left, "JINX TELEMETRY");
    let badge = match &s.fg_badge {
        Some(fg) => format!("{} · {}", s.upscaler_badge, fg),
        None => s.upscaler_badge.clone(),
    };
    c.text_clean(right, y + 1.0 * k, 12.0 * k, 600, noir::GOLD, 0.95, Align::Right, &badge);
    y += 26.0 * k;
    c.rect(pad, y, right - pad, (1.0 * k).max(1.0), noir::GOLD, 0.18);
    y += 8.0 * k;

    if let Some((el, tgt)) = s.bench_status {
        c.rounded_card(
            pad,
            y - 2.0 * k,
            right - pad,
            19.0 * k,
            5.0 * k,
            [52, 20, 22],
            [36, 14, 16],
            0.92,
            Some(noir::CORAL),
            0.65,
            1.0,
        );
        c.text_clean(pad + 8.0 * k, y, 11.5 * k, 700, noir::CORAL, 1.0, Align::Left, "● BENCHMARK RECORDING");
        c.text_clean(right - 8.0 * k, y, 11.5 * k, 600, noir::IVORY, 1.0, Align::Right, &format!("{el}s / {tgt}s (F12)"));
        y += 22.0 * k;
    }

    // Hero FPS row
    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    let mut x = pad;
    x += c.text_clean(x, y - 4.0 * k, 28.0 * k, 700, noir::IVORY, 1.0, Align::Left, &fps_str);
    x += 5.0 * k;
    x += c.text_clean(x, y + 9.0 * k, 12.5 * k, 400, noir::MUTED, 1.0, Align::Left, "FPS");
    if let Some(screen) = s.screen_fps {
        x += 8.0 * k;
        let fg_str = format!("→ {:.0}", screen);
        c.text_clean(x, y + 4.0 * k, 18.0 * k, 700, noir::MINT, 1.0, Align::Left, &fg_str);
    }
    let ms_str = if s.frame_ms > 0.05 { format!("{:.1} ms", s.frame_ms) } else { "-- ms".into() };
    c.text_clean(right, y + 5.0 * k, 16.5 * k, 600, noir::GOLD_BRIGHT, 1.0, Align::Right, &ms_str);
    y += 34.0 * k;

    if let Some(fw) = &s.framewarp_status {
        c.text_clean(pad, y, 11.5 * k, 400, noir::GOLD, 0.9, Align::Left, fw);
        y += 18.0 * k;
    }

    // 120-frame rolling frametime sparkline box
    let graph_h = 44.0 * k;
    let graph_w = right - pad;
    c.rounded_card(
        pad,
        y,
        graph_w,
        graph_h,
        6.0 * k,
        [15, 13, 18],
        [10, 9, 12],
        0.85,
        Some(noir::BORDER),
        0.65,
        1.0,
    );
    if s.sparkline.len() >= 2 {
        let mut sorted = s.sparkline.clone();
        sorted.sort_by(f32::total_cmp);
        let median = sorted[sorted.len() / 2].max(1.0);
        let max_ms = sorted.last().copied().unwrap_or(33.3).max(33.3);
        let y60 = y + graph_h - (16.667 / max_ms).clamp(0.0, 1.0) * (graph_h - 6.0 * k) - 3.0 * k;
        c.rect(pad + 2.0 * k, y60, graph_w - 4.0 * k, 1.0, noir::GOLD, 0.16);

        let n = s.sparkline.len();
        let step_x = (graph_w - 6.0 * k) / (n.saturating_sub(1).max(1) as f32);
        let inner_h = graph_h - 8.0 * k;
        let base_y = y + graph_h - 4.0 * k;
        let mut prev: Option<(f32, f32)> = None;
        for (i, &ms) in s.sparkline.iter().enumerate() {
            let px = pad + 3.0 * k + i as f32 * step_x;
            let py = base_y - (ms / max_ms).clamp(0.0, 1.0) * inner_h;
            let hitch = ms > median * 1.5;
            let col = if ms > 50.0 {
                noir::CORAL
            } else if hitch {
                noir::AMBER
            } else {
                noir::GOLD
            };
            c.rect(px, py, step_x.max(1.0), (base_y - py).max(0.0), col, if hitch { 0.22 } else { 0.10 });
            if let Some(p) = prev {
                c.line(p, (px, py), (1.6 * k).max(1.2), col, 0.95);
            }
            prev = Some((px, py));
        }
    }
    y += graph_h + 10.0 * k;

    // Lows + 60s hitch counter
    let fmt_low = |opt: Option<f32>| match opt {
        Some(ms) => format!("{:.0} fps ({:.1}ms)", 1000.0 / ms.max(0.1), ms),
        None => "--".into(),
    };
    let row_sz = 12.5 * k;
    let draw_kv = |c: &mut Canvas, y: f32, label: &str, val: &str, val_col: [u8; 3]| {
        c.text_clean(pad, y, row_sz, 400, noir::MUTED, 1.0, Align::Left, label);
        c.text_clean(right, y, row_sz, 600, val_col, 1.0, Align::Right, val);
    };
    draw_kv(&mut c, y, "1% Low", &fmt_low(s.low1_ms), noir::IVORY);
    y += 18.0 * k;
    draw_kv(&mut c, y, "0.1% Low", &fmt_low(s.low01_ms), noir::IVORY);
    y += 18.0 * k;
    draw_kv(&mut c, y, "Max Frame", &fmt_low(s.longest_ms), noir::MUTED);
    y += 18.0 * k;
    let hitch_col = if s.hitch_count >= 12 {
        noir::CORAL
    } else if s.hitch_count >= 4 {
        noir::AMBER
    } else {
        noir::MINT
    };
    draw_kv(&mut c, y, "Hitches (60s)", &format!("{}", s.hitch_count), hitch_col);
    y += 22.0 * k;

    // GPU Load + NVML Thermals/Power/Clocks + Commit
    if let (Some(busy), Some(copied)) = (s.gpu_busy_pct, s.copied_mb_per_frame) {
        let gpu_txt = if busy.is_nan() {
            format!("{copied:.0} MB/f")
        } else {
            format!("{busy:.0}% · {copied:.0} MB/f")
        };
        draw_kv(&mut c, y, "GPU Load", &gpu_txt, noir::GOLD_BRIGHT);
        y += 18.0 * k;
    }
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
            Some(t) if t >= 86 => noir::CORAL,
            Some(t) if t >= 78 => noir::AMBER,
            _ => noir::IVORY,
        };
        draw_kv(&mut c, y, "GPU Sensors", &parts.join(" · "), temp_col);
        y += 18.0 * k;
    }
    draw_kv(
        &mut c,
        y,
        "Commit RAM",
        &format!("{:.2} GB", s.commit_bytes as f64 / (1024.0 * 1024.0 * 1024.0)),
        noir::IVORY,
    );
    y += 22.0 * k;

    // VRAM Gauge against active target & DXGI budget + pressure dot
    if let Some((used, target, budget)) = s.vram {
        let used_mb = used >> 20;
        let target_mb = target >> 20;
        let budget_mb = budget >> 20;
        let ratio = if budget > 0 { used as f32 / budget as f32 } else { 0.0 };
        let vram_col = if used > budget {
            noir::CORAL
        } else if used > target {
            noir::AMBER
        } else {
            noir::MINT
        };
        // VRAM pressure status dot
        let dot_sz = (6.0 * k).max(4.0);
        c.rounded_card(pad, y + 4.0 * k, dot_sz, dot_sz, dot_sz * 0.5, vram_col, vram_col, 1.0, None, 0.0, 0.0);
        c.text_clean(pad + dot_sz + 6.0 * k, y, row_sz, 400, noir::MUTED, 1.0, Align::Left, "VRAM");
        c.text_clean(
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
        c.rounded_card(pad, y, graph_w, bar_h, bar_h * 0.5, noir::TRACK, noir::TRACK, 0.9, None, 0.0, 0.0);
        let scale_b = budget.max(used).max(1) as f32;
        let mut bx = pad;
        for (_, bytes, col) in &s.pools {
            let seg_w = (*bytes as f32 / scale_b) * graph_w;
            if seg_w >= 1.0 {
                c.rect(bx, y, seg_w.min(right - bx), bar_h, *col, 0.92);
                bx += seg_w;
            }
        }
        let used_end = pad + (ratio.clamp(0.0, 1.0) * graph_w);
        if used_end > bx + 1.0 {
            c.rect(bx, y, used_end - bx, bar_h, [104, 100, 114], 0.85);
        }
        let target_x = pad + ((target as f32 / scale_b).clamp(0.0, 1.0) * graph_w);
        c.rect(target_x, y - 2.0 * k, (1.5 * k).max(1.0), bar_h + 4.0 * k, noir::GOLD_BRIGHT, 0.9);
        y += bar_h + 8.0 * k;

        for (name, bytes, col) in s.pools.iter().take(5) {
            c.rect(pad, y + 4.0 * k, 6.0 * k, 6.0 * k, *col, 0.95);
            c.text_clean(pad + 11.0 * k, y, 11.5 * k, 400, noir::IVORY, 0.9, Align::Left, name);
            let sz = if *bytes >= 1 << 30 {
                format!("{:.2} GB", *bytes as f64 / (1024.0 * 1024.0 * 1024.0))
            } else {
                format!("{} MB", *bytes >> 20)
            };
            c.text_clean(right, y, 11.5 * k, 600, noir::MUTED, 1.0, Align::Right, &sz);
            y += 18.0 * k;
        }
        if let Some((sh_used, sh_bud)) = s.shared_vram {
            draw_kv(
                &mut c,
                y,
                "Shared Sysmem",
                &format!("{} / {} MB", sh_used >> 20, sh_bud >> 20),
                if sh_used > sh_bud { noir::CORAL } else { noir::MUTED },
            );
            y += 18.0 * k;
        }
    }

    // Pipelines footer
    draw_kv(&mut c, y, "Pipelines", &format!("{}", s.pipelines_ready), noir::MUTED);
    y += 18.0 * k;
    let (making, queued) = s.pipelines_compiling;
    if making + queued > 0 {
        draw_kv(&mut c, y, "Compiling", &format!("{making} active · {queued} queued"), noir::AMBER);
    }

    c.into_straight()
}
