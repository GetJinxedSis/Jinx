//! Jinx Carbon F9 Telemetry Deck (`Size::Deck`) & Pro Engine Diagnostics (`Size::Pro`).
//! Auto-measured frosted instrument card: computes exact section heights before allocating
//! the canvas so toggling any modular part resizes cleanly with balanced top/bottom padding.

use super::super::panels::{self, Part};
use super::super::perf::Size;
use super::super::theme::Palette;
use super::canvas::{Align, Canvas, Face, pal};
use super::paint::{BoundState, HudSnapshot};
use super::{
    draw_sparkline, pipeline_badge, rounded_pill_mask, status_dot_color, temp_color, vram_color,
};

const REF_H: f32 = 1080.0;

pub(super) fn paint(s: &HudSnapshot, output_h: u32) -> Canvas {
    let p = pal();
    paint_with(s, output_h, &p)
}

struct Layout {
    is_pro: bool,
    w: u32,
    h: u32,
    pad_x: f32,
    pad_top: f32,
    show_bench: bool,
    show_bound: bool,
    show_graph: bool,
    show_engine: bool,
    show_sensors: bool,
    has_hw_chips: bool,
    show_vram: bool,
    show_pools: bool,
    pool_count: usize,
    show_shared: bool,
    show_pipes: bool,
    show_compiling: bool,
}

impl Layout {
    fn compute(s: &HudSnapshot, k: f32) -> Self {
        let is_pro = s.mode == Size::Pro;
        let w = ((if is_pro { 356.0 } else { 336.0 }) * k).round() as u32;
        let pad_x = 14.0 * k;
        let pad_top = 12.0 * k;
        let pad_bot = 12.0 * k;

        let show_bench = s.bench_status.is_some();
        let show_bound = panels::shows(Part::EngineStats) || s.bound == BoundState::VramSpill;
        let show_fw = s.framewarp_status.is_some();
        let show_graph = panels::shows(Part::Graph);
        let show_engine = is_pro && panels::shows(Part::EngineStats);
        let show_sensors = panels::shows(Part::Sensors);
        let has_hw_chips =
            s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some();
        let show_vram = s.vram.is_some();
        let max_pools = if is_pro { 6 } else { 4 };
        let pool_count = if show_vram && panels::shows(Part::VramPools) {
            s.pools.len().min(max_pools)
        } else {
            0
        };
        let show_pools = pool_count > 0;
        let show_shared = show_vram && s.shared_vram.is_some();
        let show_compiling = s.pipelines_compiling.0 + s.pipelines_compiling.1 > 0;
        let show_pipes = is_pro || show_compiling;

        let mut total = pad_top;
        // Header + hairline divider
        total += 22.0 * k + 9.0 * k;
        if show_bench {
            total += 26.0 * k;
        }
        // Hero FPS row
        total += 38.0 * k + 6.0 * k;
        if show_fw {
            total += 16.0 * k;
        }
        // Frametime sparkline
        if show_graph {
            total += 52.0 * k + 8.0 * k;
        }
        // 2×2 KPI grid
        total += 38.0 * k * 2.0 + 6.0 * k + 9.0 * k;
        // Pro engine diagnostics
        if show_engine {
            total += 9.0 * k + 18.0 * k + 36.0 * k + 6.0 * k + 17.0 * k + 6.0 * k;
        }
        // Hardware sensors + Commit RAM
        if show_sensors {
            total += if has_hw_chips { 22.0 * k } else { 17.0 * k } + 6.0 * k;
        }
        // VRAM section
        if show_vram {
            total += 9.0 * k + 17.0 * k + 6.0 * k + 7.0 * k;
            if show_pools {
                let row_h = if is_pro { 21.0 * k } else { 17.0 * k };
                total += pool_count as f32 * row_h;
            }
            if show_shared {
                total += 17.0 * k;
            }
        }
        // Pipelines footer
        if show_pipes {
            total += 9.0 * k + 16.0 * k;
            if show_compiling {
                total += 16.0 * k;
            }
        }
        total += pad_bot;

        Layout {
            is_pro,
            w,
            h: total.ceil() as u32,
            pad_x,
            pad_top,
            show_bench,
            show_bound,
            show_graph,
            show_engine,
            show_sensors,
            has_hw_chips,
            show_vram,
            show_pools,
            pool_count,
            show_shared,
            show_pipes,
            show_compiling,
        }
    }
}

fn bound_badge(bound: BoundState, p: &Palette) -> (&'static str, [u8; 3], [u8; 3]) {
    match bound {
        BoundState::VramSpill => ("VRAM SPILL", p.danger, [44, 16, 22]),
        BoundState::CpuBound => ("CPU BOUND", p.warn, [40, 30, 12]),
        BoundState::GpuBound => ("GPU BOUND", p.accent_hi, p.well),
        BoundState::Healthy => ("OK", p.ok, [12, 34, 26]),
    }
}

fn fmt_commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else {
        format!("{} MB", bytes >> 20)
    }
}

pub(super) fn paint_with(s: &HudSnapshot, output_h: u32, p: &Palette) -> Canvas {
    let k = (output_h as f32 / REF_H).max(0.55) * panels::scale();
    let opacity = (0.58 + 0.34 * panels::opacity()).clamp(0.48, 0.92);
    let lay = Layout::compute(s, k);

    let mut c = Canvas::new(lay.w, lay.h);
    c.k = k;

    let radius = 12.0 * k;
    let (border_col, border_alpha) = if lay.show_bench {
        (p.danger, 0.72)
    } else if s.bound == BoundState::VramSpill {
        (p.danger, 0.50)
    } else {
        ([255, 255, 255], 0.12)
    };
    c.rounded_card(
        0.5,
        0.5,
        lay.w as f32 - 1.0,
        lay.h as f32 - 1.0,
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
        (lay.w as f32 - radius * 2.0).max(0.0),
        (1.0 * k).max(1.0),
        [255, 255, 255],
        0.10,
    );

    let pad = lay.pad_x;
    let right = lay.w as f32 - pad;
    let inner_w = right - pad;
    let mut y = lay.pad_top;

    // Header: status dot + JINX + HUD / ENGINE PRO + right-aligned upscaler/FG badge
    let hdr_mid = y + 9.0 * k;
    let dot_r = (3.0 * k).max(2.2);
    let dot_col = status_dot_color(s, p);
    if lay.show_bench || s.bound == BoundState::VramSpill {
        c.glow_dot(pad + dot_r, hdr_mid, dot_r, dot_col, 0.98);
    } else {
        c.fill_circle(pad + dot_r, hdr_mid, dot_r, dot_col, 0.98);
    }
    let hx = pad + dot_r * 2.0 + 7.0 * k;
    let jinx_w = c.text_mid(hx, hdr_mid, 12.5 * k, 700, p.text, 1.0, Align::Left, "JINX");
    let tag = if lay.is_pro { "ENGINE PRO" } else { "HUD" };
    c.text_mid(hx + jinx_w + 5.5 * k, hdr_mid, 10.5 * k, 600, p.muted, 0.95, Align::Left, tag);

    let badge = pipeline_badge(s);
    if !badge.is_empty() {
        let badge_sz = 10.0 * k;
        let bw = c.measure_face(Face::Names, badge_sz, 600, &badge) + 13.0 * k;
        let bh = 18.0 * k;
        let bx = right - bw;
        let by = hdr_mid - bh * 0.5;
        c.rounded_card(bx, by, bw, bh, bh * 0.5, p.well, p.well, 0.92, Some([255, 255, 255]), 0.11, 1.0);
        c.text_mid(bx + bw * 0.5, hdr_mid, badge_sz, 600, p.accent_hi, 0.98, Align::Center, &badge);
    }
    y += 22.0 * k;
    c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
    y += 9.0 * k;

    // Optional F12 benchmark recording banner
    if let Some((el, tgt)) = s.bench_status {
        let bh = 20.0 * k;
        c.rounded_card(
            pad,
            y,
            inner_w,
            bh,
            5.0 * k,
            [44, 16, 22],
            [30, 12, 16],
            0.94,
            Some(p.danger),
            0.60,
            1.0,
        );
        let bmid = y + bh * 0.5;
        c.glow_dot(pad + 9.0 * k, bmid, (2.3 * k).max(1.8), p.danger, 1.0);
        c.text_mid(pad + 17.0 * k, bmid, 10.5 * k, 700, p.danger, 1.0, Align::Left, "BENCHMARK REC");
        c.mono_mid(
            right - 8.0 * k,
            bmid,
            10.5 * k,
            600,
            p.text,
            1.0,
            Align::Right,
            &format!("{el}s / {tgt}s · F12"),
        );
        y += 26.0 * k;
    }

    // Hero FPS row (baseline-aligned): 30px bold mono FPS + FPS + → XX + right-aligned ms + bound pill
    let (_, hero_h, hero_asc) = c.measure_metrics(Face::Mono, 30.0 * k, 700, "60");
    let hero_mid = y + 19.0 * k;
    let hero_base = hero_mid + hero_asc - hero_h * 0.5;
    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    let mut x = pad;
    x += c.mono_baseline(x, hero_base, 30.0 * k, 700, p.text, 1.0, Align::Left, &fps_str);
    x += 5.0 * k;
    x += c.text_baseline(x, hero_base, 11.0 * k, 600, p.muted, 1.0, Align::Left, "FPS");
    if let Some(screen) = s.screen_fps {
        x += 8.0 * k;
        x += c.text_baseline(x, hero_base, 12.5 * k, 400, p.muted, 0.9, Align::Left, "→");
        x += 4.0 * k;
        c.mono_baseline(x, hero_base, 18.0 * k, 700, p.ok, 1.0, Align::Left, &format!("{screen:.0}"));
    }

    let ms_str = if s.frame_ms > 0.05 { format!("{:.1} ms", s.frame_ms) } else { "-- ms".into() };
    if lay.show_bound {
        c.mono_baseline(right, y + 15.0 * k, 14.5 * k, 600, p.accent_hi, 1.0, Align::Right, &ms_str);
        let (blbl, bfg, bbg) = bound_badge(s.bound, p);
        let bsz = 8.8 * k;
        let bw = c.measure_mono(bsz, 700, blbl) + 10.0 * k;
        let bh = 15.0 * k;
        let bx = right - bw;
        let by = y + 21.0 * k;
        c.rounded_card(bx, by, bw, bh, bh * 0.5, bbg, bbg, 0.94, Some(bfg), 0.52, 1.0);
        c.mono_mid(bx + bw * 0.5, by + bh * 0.5, bsz, 700, bfg, 1.0, Align::Center, blbl);
    } else {
        c.mono_baseline(right, hero_base, 15.5 * k, 600, p.accent_hi, 1.0, Align::Right, &ms_str);
    }
    y += 38.0 * k + 6.0 * k;

    if let Some(fw) = &s.framewarp_status {
        c.text_mid(pad, y + 7.0 * k, 10.5 * k, 400, p.accent_hi, 0.92, Align::Left, fw);
        y += 16.0 * k;
    }

    // Optional frametime sparkline (52px tall recessed #0C0C10 well with glowing tip dot)
    if lay.show_graph {
        let graph_h = 52.0 * k;
        c.rounded_card(
            pad,
            y,
            inner_w,
            graph_h,
            6.0 * k,
            p.well,
            p.well,
            0.94,
            Some([255, 255, 255]),
            0.08,
            1.0,
        );
        draw_sparkline(&mut c, &s.sparkline, pad, y, inner_w, graph_h, k, p, true);
        y += graph_h + 8.0 * k;
    }

    // 2×2 KPI Grid (38px tall cells, baseline-aligned value + sub-unit)
    let gap = 6.0 * k;
    let cell_w = (inner_w - gap) * 0.5;
    let cell_h = 38.0 * k;
    let fmt_fps_ms = |opt: Option<f32>| match opt {
        Some(ms) => (format!("{:.0}", 1000.0 / ms.max(0.1)), format!("{ms:.1} ms")),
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
        (Some(busy), Some(copied)) if busy.is_finite() => {
            (format!("{busy:.0}%"), format!("{copied:.0} MB/f"), p.accent_hi)
        }
        (Some(busy), None) if busy.is_finite() => (format!("{busy:.0}%"), String::new(), p.accent_hi),
        (_, Some(copied)) => (format!("{copied:.0}"), "MB/f".into(), p.accent_hi),
        _ => ("--".into(), String::new(), p.text_sec),
    };

    let draw_cell = |c: &mut Canvas, cx: f32, cy: f32, cw: f32, ch: f32, label: &str, val: &str, sub: &str, val_col: [u8; 3], val_sz: f32| {
        c.rounded_card(
            cx,
            cy,
            cw,
            ch,
            6.0 * k,
            p.surface,
            p.surface,
            0.90,
            Some([255, 255, 255]),
            0.075,
            1.0,
        );
        c.text_mid(cx + 8.5 * k, cy + 9.5 * k, 8.8 * k, 600, p.muted, 0.95, Align::Left, label);
        let (_, vh, vasc) = c.measure_metrics(Face::Mono, val_sz, 700, "0");
        let base_y = cy + ch - 11.5 * k + vasc - vh * 0.5;
        let vw = c.mono_baseline(cx + 8.5 * k, base_y, val_sz, 700, val_col, 1.0, Align::Left, val);
        if !sub.is_empty() {
            c.mono_baseline(cx + 8.5 * k + vw + 4.5 * k, base_y, 9.5 * k, 400, p.text_sec, 0.9, Align::Left, sub);
        }
    };

    draw_cell(&mut c, pad, y, cell_w, cell_h, "1% LOW", &low1_val, &low1_sub, p.text, 14.5 * k);
    draw_cell(&mut c, pad + cell_w + gap, y, cell_w, cell_h, "0.1% LOW", &low01_val, &low01_sub, p.text, 14.5 * k);
    y += cell_h + gap;
    draw_cell(&mut c, pad, y, cell_w, cell_h, "HITCHES 60S", &s.hitch_count.to_string(), "", hitch_col, 14.5 * k);
    draw_cell(&mut c, pad + cell_w + gap, y, cell_w, cell_h, "GPU LOAD", &gpu_val, &gpu_sub, gpu_col, 14.5 * k);
    y += cell_h + 9.0 * k;

    // Pro Engine Diagnostics section (ONLY in Size::Pro when Part::EngineStats is ON)
    if lay.show_engine {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
        y += 9.0 * k;
        let emid = y + 7.5 * k;
        c.text_mid(pad, emid, 9.5 * k, 700, p.muted, 0.95, Align::Left, "ENGINE");
        if let Some(vrs) = s.vrs_badge {
            let vsz = 8.8 * k;
            let vw = c.measure_mono(vsz, 600, vrs) + 10.0 * k;
            let vh = 15.0 * k;
            let vx = right - vw;
            let vy = emid - vh * 0.5;
            c.rounded_card(vx, vy, vw, vh, vh * 0.5, p.well, p.well, 0.94, Some(p.accent_dim), 0.72, 1.0);
            c.mono_mid(vx + vw * 0.5, emid, vsz, 600, p.accent_hi, 1.0, Align::Center, vrs);
        }
        y += 18.0 * k;

        let tri_w = (inner_w - gap * 2.0) / 3.0;
        let tri_h = 36.0 * k;
        let draws_str = s
            .draws_per_frame
            .filter(|v| v.is_finite())
            .map_or_else(|| "--".into(), |d| fmt_commas(d.max(0.0).round() as u64));
        let (prep_val, prep_sub) = s
            .prep_ms
            .filter(|v| v.is_finite())
            .map_or_else(|| ("--".into(), String::new()), |v| (format!("{v:.1}"), "ms".into()));
        let (wait_val, wait_sub) = s
            .gpu_wait_ms
            .filter(|v| v.is_finite())
            .map_or_else(|| ("--".into(), String::new()), |v| (format!("{v:.1}"), "ms".into()));
        let prep_col = if s.bound == BoundState::CpuBound { p.warn } else { p.text };
        let wait_col = if s.bound == BoundState::GpuBound { p.accent_hi } else { p.text };

        draw_cell(&mut c, pad, y, tri_w, tri_h, "DRAWS/F", &draws_str, "", p.text, 13.0 * k);
        draw_cell(&mut c, pad + tri_w + gap, y, tri_w, tri_h, "CPU PREP", &prep_val, &prep_sub, prep_col, 13.0 * k);
        draw_cell(&mut c, pad + (tri_w + gap) * 2.0, y, tri_w, tri_h, "GPU WAIT", &wait_val, &wait_sub, wait_col, 13.0 * k);
        y += tri_h + 6.0 * k;

        let smid = y + 7.5 * k;
        let copy_str = s
            .copied_mb_per_frame
            .filter(|v| v.is_finite())
            .map_or_else(|| "--".into(), |v| format!("{v:.0} MB/f"));
        let mut sx = pad;
        sx += c.text_mid(sx, smid, 10.5 * k, 400, p.text_sec, 0.90, Align::Left, "Copy BW");
        c.mono_mid(sx + 6.0 * k, smid, 10.5 * k, 600, p.text, 0.98, Align::Left, &copy_str);
        if let Some(mclk) = s.mem_clock_mhz {
            let mval = format!("{mclk} MHz");
            let mw = c.mono_mid(right, smid, 10.5 * k, 600, p.text, 0.98, Align::Right, &mval);
            c.text_mid(right - mw - 6.0 * k, smid, 10.5 * k, 400, p.text_sec, 0.90, Align::Right, "Mem Clk");
        }
        y += 17.0 * k + 6.0 * k;
    }

    // Optional Hardware Sensors + Commit RAM row
    let row_sz = 11.0 * k;
    if lay.show_sensors {
        let commit_str = format!("{:.2} GB", s.commit_bytes as f64 / (1024.0 * 1024.0 * 1024.0));
        if lay.has_hw_chips {
            let ch = 19.0 * k;
            let cmid = y + ch * 0.5;
            let mut cx = pad;
            let mut draw_chip = |text: String, col: [u8; 3]| {
                let csz = 10.0 * k;
                let cw = c.measure_mono(csz, 600, &text) + 11.0 * k;
                c.rounded_card(cx, y, cw, ch, 5.0 * k, p.surface, p.surface, 0.92, Some([255, 255, 255]), 0.09, 1.0);
                c.mono_mid(cx + cw * 0.5, cmid, csz, 600, col, 1.0, Align::Center, &text);
                cx += cw + 4.5 * k;
            };
            if let Some(t) = s.gpu_temp_c {
                draw_chip(format!("{t}°C"), temp_color(Some(t), p, p.text));
            }
            if let Some(pw) = s.gpu_power_w {
                draw_chip(format!("{pw:.0}W"), p.text);
            }
            if let Some(clk) = s.gpu_clock_mhz {
                draw_chip(format!("{clk} MHz"), p.text_sec);
            }
            // Right-aligned Commit RAM figure
            let cval_w = c.mono_mid(right, cmid, 10.5 * k, 600, p.text, 1.0, Align::Right, &commit_str);
            c.text_mid(right - cval_w - 5.0 * k, cmid, 9.5 * k, 400, p.muted, 0.92, Align::Right, "Commit");
            y += 22.0 * k + 6.0 * k;
        } else {
            let rmid = y + 8.0 * k;
            c.text_mid(pad, rmid, row_sz, 400, p.text_sec, 0.92, Align::Left, "Commit RAM");
            c.mono_mid(right, rmid, row_sz, 600, p.text, 1.0, Align::Right, &commit_str);
            y += 17.0 * k + 6.0 * k;
        }
    }

    // VRAM section: status dot + VRAM + used/target/budget MB, rounded segmented bar + target marker
    if lay.show_vram
        && let Some((used, target, budget)) = s.vram
    {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
        y += 9.0 * k;
        let used_mb = used >> 20;
        let target_mb = target >> 20;
        let budget_mb = budget >> 20;
        let vram_col = vram_color(used, target, budget, p, p.ok);
        let rmid = y + 7.5 * k;
        let dot_vr = (2.8 * k).max(2.0);
        c.fill_circle(pad + dot_vr, rmid, dot_vr, vram_col, 1.0);
        c.text_mid(pad + dot_vr * 2.0 + 6.0 * k, rmid, row_sz, 600, p.text_sec, 1.0, Align::Left, "VRAM");
        c.mono_mid(
            right,
            rmid,
            row_sz,
            600,
            vram_col,
            1.0,
            Align::Right,
            &format!("{used_mb} / {target_mb} / {budget_mb} MB"),
        );
        y += 17.0 * k;

        let bar_h = (6.0 * k).max(4.0);
        let scale_b = budget.max(used).max(1) as f32;
        let used_end = pad + (used as f32 / scale_b).clamp(0.0, 1.0) * inner_w;

        // Build segment endpoints across the rounded 6px pill bar
        let mut segs: Vec<(f32, f32, [u8; 3], f32)> = Vec::new();
        let mut bx = pad;
        for (_, bytes, col) in &s.pools {
            let sw = (*bytes as f32 / scale_b) * inner_w;
            if sw >= 1.0 {
                let end = (bx + sw).min(right);
                segs.push((bx, end, *col, 0.94));
                bx = end;
            }
        }
        if used_end > bx + 1.0 {
            segs.push((bx, used_end.min(right), p.muted, 0.65));
        }

        let x0 = pad.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = ((pad + inner_w).ceil() as i32).min(c.w as i32);
        let y1 = ((y + bar_h).ceil() as i32).min(c.h as i32);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let mask = rounded_pill_mask(fx, fy, pad, y, inner_w, bar_h);
                if mask > 0.0 {
                    c.put(px, py, p.track, 0.92 * mask);
                    for &(sx0, sx1, scol, sa) in &segs {
                        if fx >= sx0 && fx <= sx1 {
                            c.put(px, py, scol, sa * mask);
                            break;
                        }
                    }
                }
            }
        }
        // Crisp white target marker
        let target_x = pad + (target as f32 / scale_b).clamp(0.0, 1.0) * inner_w;
        c.rect(target_x, y - 2.0 * k, (1.5 * k).max(1.0), bar_h + 4.0 * k, p.text, 0.95);
        y += bar_h + 7.0 * k;

        if lay.show_pools {
            for (name, bytes, col) in s.pools.iter().take(lay.pool_count) {
                let pmid = y + 7.0 * k;
                c.fill_circle(pad + 3.0 * k, pmid, (2.5 * k).max(1.9), *col, 0.96);
                c.text_mid(pad + 11.0 * k, pmid, 10.5 * k, 400, p.text, 0.88, Align::Left, name);
                c.mono_mid(right, pmid, 10.5 * k, 600, p.text_sec, 1.0, Align::Right, &fmt_bytes(*bytes));
                if lay.is_pro {
                    // Subtle 2px proportional share bar under each pool name
                    let sbar_x = pad + 11.0 * k;
                    let sbar_w = (inner_w - 11.0 * k).max(1.0);
                    let sbar_y = y + 15.5 * k;
                    let sbar_h = (2.0 * k).max(1.5);
                    let frac = (*bytes as f32 / scale_b).clamp(0.0, 1.0);
                    c.rect(sbar_x, sbar_y, sbar_w, sbar_h, p.track, 0.72);
                    if frac > 0.0 {
                        c.rect(sbar_x, sbar_y, (sbar_w * frac).max(2.0), sbar_h, *col, 0.86);
                    }
                    y += 21.0 * k;
                } else {
                    y += 17.0 * k;
                }
            }
        }

        if lay.show_shared
            && let Some((sh_used, sh_bud)) = s.shared_vram
        {
            let rmid = y + 7.5 * k;
            let scol = if sh_bud > 0 && sh_used > sh_bud { p.danger } else { p.warn };
            c.text_mid(pad, rmid, 10.5 * k, 400, p.text_sec, 0.92, Align::Left, "Shared Sysmem");
            c.mono_mid(
                right,
                rmid,
                10.5 * k,
                600,
                scol,
                1.0,
                Align::Right,
                &format!("{} / {} MB", sh_used >> 20, sh_bud >> 20),
            );
            y += 17.0 * k;
        }
    }

    // Pipelines footer (always shown in Pro, or in Deck when compiling is active)
    if lay.show_pipes {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.07);
        y += 9.0 * k;
        let pmid = y + 7.0 * k;
        c.text_mid(pad, pmid, 10.5 * k, 400, p.text_sec, 0.92, Align::Left, "Pipelines");
        c.mono_mid(right, pmid, 10.5 * k, 600, p.text_sec, 1.0, Align::Right, &fmt_commas(s.pipelines_ready));
        y += 16.0 * k;
        if lay.show_compiling {
            let (making, queued) = s.pipelines_compiling;
            let cmid = y + 7.0 * k;
            c.text_mid(pad, cmid, 10.5 * k, 400, p.text_sec, 0.92, Align::Left, "Compiling");
            c.mono_mid(
                right,
                cmid,
                10.5 * k,
                600,
                p.warn,
                1.0,
                Align::Right,
                &format!("{making} active · {queued} queued"),
            );
        }
    }

    c
}
