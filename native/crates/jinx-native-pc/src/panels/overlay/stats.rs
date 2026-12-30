//! Jinx Carbon F9 Telemetry Deck (`336 px`) & Pro Engine Diagnostics (`356 px`).
//!
//! Computes exact section heights before allocating the [`Sheet`] so toggling any modular
//! [`Part`] (`panel_graph`, `panel_sensors`, `panel_vram_pools`, `panel_engine_stats`) resizes
//! cleanly with zero dead space. Uses a muted-Carbon VRAM pool palette anchored to the active
//! [`Palette`] (no rainbow stripes).

use super::super::theme::Palette;
use super::draw::{Align, Face, Ground, Sheet, layout_scale, pal};
use super::look::{Look, Part};
use super::{BoundState, HudSnapshot, status_dot_color, temp_color, vram_color};

/// Base logical card widths at 100% scale.
pub(super) const DECK_WIDTH: f32 = 336.0;
pub(super) const PRO_WIDTH: f32 = 356.0;
/// Number of samples kept in the sparkline history.
pub(super) const HISTORY: usize = 120;

/// Full layout plan computed before allocating the [`Sheet`].
struct Layout {
    is_pro: bool,
    w: u32,
    h: u32,
    pad_x: f32,
    pad_top: f32,
    show_graph: bool,
    show_sensors: bool,
    has_hw_chips: bool,
    show_engine: bool,
    show_vram: bool,
    show_pools: bool,
    pool_count: usize,
    show_shared: bool,
    show_moved_out: bool,
    show_cache: bool,
    show_specs: bool,
    spec_count: usize,
    show_cost: bool,
    show_pipes: bool,
    show_compiling: bool,
}

impl Layout {
    fn compute(s: &HudSnapshot, is_pro: bool, look: &Look, k: f32) -> Self {
        let w = ((if is_pro { PRO_WIDTH } else { DECK_WIDTH }) * k).round() as u32;
        let pad_x = 14.0 * k;
        let pad_top = 12.0 * k;
        let pad_bot = 12.0 * k;

        let show_graph = look.has(Part::Graphs) && s.sparkline.len() >= 2;
        let show_sensors = look.has(Part::Warm);
        let has_hw_chips =
            s.gpu_temp_c.is_some() || s.gpu_power_w.is_some() || s.gpu_clock_mhz.is_some() || s.mem_clock_mhz.is_some();
        let show_engine = is_pro && look.has(Part::EngineStats);
        let show_vram = s.vram.is_some() && look.has(Part::Memory);
        let max_pools = if is_pro { 6 } else { 5 };
        let pool_count = if show_vram && look.has(Part::VramPools) {
            s.pools.len().min(max_pools)
        } else {
            0
        };
        let show_pools = pool_count > 0;
        let show_shared = show_vram && s.shared_vram.is_some();
        let show_moved_out = show_vram && s.moved_out_bytes >= crate::render::strayed::WORTH_A_WORD;
        let show_cache = show_engine && s.host_cache.is_some();
        let spec_count = if is_pro && look.has(Part::Specs) { s.specs.len() } else { 0 };
        let show_specs = spec_count > 0;
        let show_cost = is_pro && look.has(Part::Cost);
        let show_compiling = s.pipelines_compiling > 0;
        let show_pipes = show_engine || show_compiling;

        let mut total = pad_top;
        // Header row + hairline divider
        total += 22.0 * k + 9.0 * k;
        // Hero FPS block
        total += 38.0 * k + 6.0 * k;
        // Frametime sparkline well
        if show_graph {
            total += 52.0 * k + 8.0 * k;
        }
        // 2×2 KPI grid
        total += 38.0 * k * 2.0 + 6.0 * k + 9.0 * k;
        // Hardware sensors + Commit RAM row
        if show_sensors {
            total += if has_hw_chips { 22.0 * k } else { 17.0 * k } + 6.0 * k;
        }
        // Pro Engine diagnostics
        if show_engine {
            // Divider + ENGINE label row + 3-col cards + 3 compact detail rows
            total += 9.0 * k + 18.0 * k + 36.0 * k + 6.0 * k + 16.0 * k * 3.0 + 4.0 * k;
            if s.pcie_lanes_warn.is_some() {
                total += 16.0 * k;
            }
            if show_cache {
                total += 16.0 * k * 2.0;
            }
            if look.has(Part::Game) && !s.console_model.is_empty() {
                total += 16.0 * k;
            }
            total += 4.0 * k;
        }
        // VRAM section
        if show_vram {
            total += 9.0 * k + 17.0 * k + 6.0 * k + 7.0 * k;
            if show_pools {
                let row_h = if is_pro { 20.0 * k } else { 17.0 * k };
                total += pool_count as f32 * row_h;
            }
            if show_shared {
                total += 16.5 * k;
            }
            if show_moved_out {
                total += 16.5 * k;
            }
        }
        // Pipelines footer
        if show_pipes {
            total += 9.0 * k + 16.0 * k;
            if show_compiling {
                total += 16.0 * k;
            }
        }
        // Specs & self-cost footer (Pro)
        if show_specs {
            total += 9.0 * k + spec_count as f32 * 14.5 * k;
        }
        if show_cost {
            total += 15.0 * k;
        }
        total += pad_bot;

        Layout {
            is_pro,
            w,
            h: total.ceil() as u32,
            pad_x,
            pad_top,
            show_graph,
            show_sensors,
            has_hw_chips,
            show_engine,
            show_vram,
            show_pools,
            pool_count,
            show_shared,
            show_moved_out,
            show_cache,
            show_specs,
            spec_count,
            show_cost,
            show_pipes,
            show_compiling,
        }
    }
}

/// Scales the requested `pct` down (to at most 55%) if the card would exceed `room`.
pub(super) fn fit_pct(s: &HudSnapshot, is_pro: bool, look: &Look, wanted: u32, room: [u32; 2]) -> u32 {
    let mut pct = wanted.max(55);
    let least = (wanted * 3 / 5).max(55);
    while pct > least {
        let lay = Layout::compute(s, is_pro, look, layout_scale(pct));
        if lay.w <= room[0] && lay.h <= room[1] {
            break;
        }
        pct = pct.saturating_sub((pct / 16).max(2)).max(least);
    }
    pct
}

/// Paints either `Deck` (`is_pro == false`) or `Pro` (`is_pro == true`) over the live theme.
pub(super) fn paint(
    s: &HudSnapshot,
    is_pro: bool,
    look: &Look,
    pct: u32,
    ground: &Ground,
) -> Result<([u32; 2], Vec<u32>), String> {
    let p = pal();
    Ok(paint_with(s, is_pro, look, pct, ground, &p))
}

pub(super) fn paint_with(
    s: &HudSnapshot,
    is_pro: bool,
    look: &Look,
    pct: u32,
    ground: &Ground,
    p: &Palette,
) -> ([u32; 2], Vec<u32>) {
    let k = layout_scale(pct).max(0.55);
    let alpha = (0.58 + 0.30 * ground.covers).clamp(0.45, 0.90);
    let lay = Layout::compute(s, is_pro, look, k);

    let mut c = Sheet::new([lay.w, lay.h], k);
    let radius = 12.0 * k;
    let (border_col, border_alpha) = if s.bound == BoundState::VramSpill {
        (p.danger, 0.56)
    } else {
        (p.border, 0.92)
    };
    c.backdrop(radius, alpha, p, border_col, border_alpha, true);

    let pad = lay.pad_x;
    let right = lay.w as f32 - pad;
    let inner_w = right - pad;
    let mut y = lay.pad_top;

    // Header row: status dot + "JINX NATIVE" + live bottleneck pill + right-aligned VRS pill
    let hdr_mid = y + 9.0 * k;
    let dot_r = (3.0 * k).max(2.2);
    let dot_col = status_dot_color(s.bound, p);
    if s.bound == BoundState::VramSpill {
        c.glow_dot(pad + dot_r, hdr_mid, dot_r, dot_col, 0.98);
    } else {
        c.dot(pad + dot_r, hdr_mid, dot_r, dot_col, 0.98);
    }
    let hx = pad + dot_r * 2.0 + 7.0 * k;
    let title_w = c.text_mid(hx, hdr_mid, 11.8 * k, 700, p.text, 1.0, Align::Left, "JINX NATIVE");

    // Live bottleneck pill right beside title
    let (blbl, bfg, bbg) = bound_badge(s.bound, p);
    let bsz = 8.4 * k;
    let bw = c.measure_mono(bsz, 700, blbl) + 10.0 * k;
    let bh = 15.0 * k;
    let bx = hx + title_w + 7.0 * k;
    let by = hdr_mid - bh * 0.5;
    c.pill(bx, by, bw, bh, bbg, 0.94, bfg, 0.56);
    c.mono_mid(bx + bw * 0.5, hdr_mid, bsz, 700, bfg, 1.0, Align::Center, blbl);

    // Right-aligned VRS badge pill
    if let Some(vrs) = s.vrs_badge {
        let vsz = 8.8 * k;
        let vw = c.measure_mono(vsz, 600, vrs) + 11.0 * k;
        let vh = 16.0 * k;
        let vx = right - vw;
        let vy = hdr_mid - vh * 0.5;
        if vx > bx + bw + 6.0 * k {
            c.pill(vx, vy, vw, vh, p.well, 0.94, p.accent_dim, 0.72);
            c.mono_mid(vx + vw * 0.5, hdr_mid, vsz, 600, p.accent_hi, 1.0, Align::Center, vrs);
        }
    }
    y += 22.0 * k;
    c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
    y += 9.0 * k;

    // Hero FPS row (exact tmAscent baseline alignment)
    let (_, hero_h, hero_asc) = c.measure_metrics(Face::Mono, 30.0 * k, 700, "60");
    let hero_mid = y + 19.0 * k;
    let hero_base = hero_mid + hero_asc - hero_h * 0.5;
    let fps_str = if s.fps > 0.5 { format!("{:.0}", s.fps) } else { "--".into() };
    let mut x = pad;
    x += c.mono_baseline(x, hero_base, 30.0 * k, 700, p.accent_hi, 1.0, Align::Left, &fps_str);
    x += 5.0 * k;
    x += c.text_baseline(x, hero_base, 11.0 * k, 600, p.muted, 1.0, Align::Left, "FPS");
    if let Some(screen) = s.screen_fps {
        x += 8.0 * k;
        x += c.text_baseline(x, hero_base, 12.5 * k, 400, p.muted, 0.9, Align::Left, "→");
        x += 4.0 * k;
        c.mono_baseline(x, hero_base, 18.0 * k, 700, p.ok, 1.0, Align::Left, &format!("{screen:.0}"));
    }

    let ms_str = if s.frame_ms > 0.05 { format!("{:.1} ms", s.frame_ms) } else { "-- ms".into() };
    c.mono_baseline(right, y + 15.0 * k, 14.5 * k, 600, p.text, 1.0, Align::Right, &ms_str);
    let sub_right = match (s.low1_ms, s.low01_ms) {
        (Some(l1), Some(l01)) if s.counted => {
            format!("1% {:.0} · 0.1% {:.0}", 1000.0 / l1.max(0.1), 1000.0 / l01.max(0.1))
        }
        (Some(l1), _) if s.counted => format!("1% {:.0} FPS", 1000.0 / l1.max(0.1)),
        _ => String::new(),
    };
    if !sub_right.is_empty() {
        c.mono_baseline(right, y + 30.5 * k, 9.6 * k, 400, p.text_sec, 0.92, Align::Right, &sub_right);
    }
    y += 38.0 * k + 6.0 * k;

    // Frametime sparkline well (52 px) with 16.7 ms / 33.3 ms hairlines & glowing live tip
    if lay.show_graph {
        let graph_h = 52.0 * k;
        c.fill_rounded_rect(pad, y, inner_w, graph_h, 6.0 * k, p.well, 0.94, Some([255, 255, 255]), 0.08);
        c.sparkline(&s.sparkline, pad, y, inner_w, graph_h, p, true);
        y += graph_h + 8.0 * k;
    }

    // 2×2 KPI Grid: GPU %, 1% LOW, VRAM, RAM (or CPU % when RAM unavailable)
    let gap = 6.0 * k;
    let cell_w = (inner_w - gap) * 0.5;
    let cell_h = 38.0 * k;

    let (gpu_val, gpu_sub, gpu_col) = match (s.gpu_busy_pct, s.cpu_pct) {
        (Some(busy), Some(cpu)) if busy.is_finite() => (format!("{busy:.0}%"), format!("CPU {cpu:.0}%"), p.accent_hi),
        (Some(busy), None) if busy.is_finite() => (format!("{busy:.0}%"), String::new(), p.accent_hi),
        (_, Some(cpu)) => (format!("{cpu:.0}%"), "CPU".into(), p.text_sec),
        _ => ("--".into(), String::new(), p.text_sec),
    };
    let (low1_val, low1_sub) = match s.low1_ms.filter(|_| s.counted) {
        Some(ms) => (format!("{:.0}", 1000.0 / ms.max(0.1)), format!("{ms:.1} ms")),
        None => ("--".into(), String::new()),
    };
    let (vram_val, vram_sub, vram_col) = match s.vram {
        Some((used, target, budget)) => {
            let col = vram_color(used, target, budget, p, p.text);
            let sub = if budget > 0 {
                format!("/ {:.1}G", budget as f64 / f64::from(1 << 30))
            } else {
                String::new()
            };
            (format!("{:.2}G", used as f64 / f64::from(1 << 30)), sub, col)
        }
        None => ("--".into(), String::new(), p.text_sec),
    };
    let (ram_label, ram_val, ram_sub, ram_col) = match (s.ram_used_bytes, s.ram_total_bytes) {
        (Some(used), Some(total)) if total > 0 => {
            let free = total.saturating_sub(used);
            let col = if free < (3 << 30) { p.warn } else { p.text };
            (
                "RAM",
                format!("{:.1}G", used as f64 / f64::from(1 << 30)),
                format!("/ {:.0}G", total as f64 / f64::from(1 << 30)),
                col,
            )
        }
        _ => (
            "CPU %",
            s.cpu_pct.map_or_else(|| "--".into(), |v| format!("{v:.0}%")),
            String::new(),
            p.text,
        ),
    };

    draw_kpi_cell(&mut c, pad, y, cell_w, cell_h, "GPU %", &gpu_val, &gpu_sub, gpu_col, 14.5 * k, k, p);
    draw_kpi_cell(&mut c, pad + cell_w + gap, y, cell_w, cell_h, "1% LOW", &low1_val, &low1_sub, p.text, 14.5 * k, k, p);
    y += cell_h + gap;
    draw_kpi_cell(&mut c, pad, y, cell_w, cell_h, "VRAM", &vram_val, &vram_sub, vram_col, 14.0 * k, k, p);
    draw_kpi_cell(&mut c, pad + cell_w + gap, y, cell_w, cell_h, ram_label, &ram_val, &ram_sub, ram_col, 14.0 * k, k, p);
    y += cell_h + 9.0 * k;

    // Hardware sensors row + Commit RAM
    if lay.show_sensors {
        let commit_str = format!("{:.2} GB", s.commit_bytes as f64 / f64::from(1 << 30));
        if lay.has_hw_chips {
            let ch = 19.0 * k;
            let cmid = y + ch * 0.5;
            let mut cx = pad;
            let chips_limit = right - 72.0 * k;
            let mut draw_chip = |text: String, col: [u8; 3]| {
                let csz = 9.8 * k;
                let cw = c.measure_mono(csz, 600, &text) + 10.0 * k;
                if cx + cw > chips_limit {
                    return;
                }
                c.fill_rounded_rect(cx, y, cw, ch, 5.0 * k, p.surface, 0.92, Some([255, 255, 255]), 0.09);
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
            if let Some(mclk) = s.mem_clock_mhz {
                draw_chip(format!("{mclk}M"), p.muted);
            }
            let cval_w = c.mono_mid(right, cmid, 10.2 * k, 600, p.text, 1.0, Align::Right, &commit_str);
            c.text_mid(right - cval_w - 5.0 * k, cmid, 9.2 * k, 400, p.muted, 0.92, Align::Right, "Commit");
            y += 22.0 * k + 6.0 * k;
        } else {
            let rmid = y + 8.0 * k;
            c.text_mid(pad, rmid, 10.5 * k, 400, p.text_sec, 0.92, Align::Left, "Commit RAM");
            c.mono_mid(right, rmid, 10.5 * k, 600, p.text, 1.0, Align::Right, &commit_str);
            y += 17.0 * k + 6.0 * k;
        }
    }

    // Pro Engine Diagnostics section
    if lay.show_engine {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
        y += 9.0 * k;
        let emid = y + 7.5 * k;
        c.text_mid(pad, emid, 9.5 * k, 700, p.muted, 0.95, Align::Left, "ENGINE PRO");
        if s.hitch_count > 0 {
            let htxt = format!("{} hitches", s.hitch_count);
            let hcol = if s.hitch_count >= 12 {
                p.danger
            } else if s.hitch_count >= 4 {
                p.warn
            } else {
                p.text_sec
            };
            c.mono_mid(right, emid, 9.4 * k, 600, hcol, 1.0, Align::Right, &htxt);
        }
        y += 18.0 * k;

        let tri_w = (inner_w - gap * 2.0) / 3.0;
        let tri_h = 36.0 * k;
        let draws_str = s
            .draws_per_frame
            .filter(|v| v.is_finite())
            .map_or_else(|| "--".into(), |d| fmt_commas(d.max(0.0).round() as u64));
        let (card_val, card_sub) = s
            .card_wait_ms
            .filter(|v| v.is_finite())
            .map_or_else(|| ("--".into(), String::new()), |v| (format!("{v:.1}"), "ms".into()));
        let (idle_lbl, idle_val, idle_sub) = match s.idle_or_reflex_ms.filter(|v| v.is_finite()) {
            Some(v) => ("REFLEX", format!("{v:.1}"), "ms"),
            None => (
                "IDLE MS",
                s.idle_ms.filter(|v| v.is_finite()).map_or_else(|| "--".into(), |v| format!("{v:.1}")),
                "ms",
            ),
        };
        let card_col = if s.bound == BoundState::GpuBound { p.accent_hi } else { p.text };

        draw_kpi_cell(&mut c, pad, y, tri_w, tri_h, "DRAWS/F", &draws_str, "", p.text, 12.6 * k, k, p);
        draw_kpi_cell(&mut c, pad + tri_w + gap, y, tri_w, tri_h, "CARD MS", &card_val, &card_sub, card_col, 12.6 * k, k, p);
        draw_kpi_cell(&mut c, pad + (tri_w + gap) * 2.0, y, tri_w, tri_h, idle_lbl, &idle_val, idle_sub, p.text, 12.6 * k, k, p);
        y += tri_h + 6.0 * k;

        let draw_row = |c: &mut Sheet, ry: f32, lbl: &str, val: &str, col: [u8; 3]| {
            let mid = ry + 7.5 * k;
            c.text_mid(pad, mid, 10.2 * k, 400, p.text_sec, 0.90, Align::Left, lbl);
            c.mono_mid(right, mid, 10.2 * k, 600, col, 0.98, Align::Right, val);
        };

        let up_col = if s.rr_warning { p.warn } else { p.accent_hi };
        draw_row(&mut c, y, "Upscaler + RR", &s.upscaler_rr, up_col);
        y += 16.0 * k;
        let reflex_col = if s.reflex_label != "Off" { p.ok } else { p.muted };
        draw_row(&mut c, y, "Reflex", &s.reflex_label, reflex_col);
        y += 16.0 * k;
        let rt_txt = if s.ray_tracing { "Hardware (DXR)" } else { "Off" };
        let rt_col = if s.ray_tracing { p.accent_hi } else { p.muted };
        draw_row(&mut c, y, "Ray Tracing", rt_txt, rt_col);
        y += 16.0 * k;

        if let Some(lanes) = s.pcie_lanes_warn {
            draw_row(&mut c, y, "PCIe Link", &format!("only x{lanes}"), p.danger);
            y += 16.0 * k;
        }
        if let Some(cache) = &s.host_cache {
            let pct_c = if cache.limit > 0 { (cache.used.saturating_mul(100) / cache.limit).min(100) } else { 0 };
            let ctxt = format!(
                "{:.2}/{:.2}G ({pct_c}%)",
                cache.used as f64 / f64::from(1 << 30),
                cache.limit as f64 / f64::from(1 << 30)
            );
            let ccol = if pct_c >= 90 { p.warn } else { p.text };
            draw_row(&mut c, y, "RAM Cache", &ctxt, ccol);
            y += 16.0 * k;
            let saved = if cache.saved >= 1 << 30 {
                format!("{:.1} GB", cache.saved as f64 / f64::from(1 << 30))
            } else {
                format!("{} MiB", cache.saved >> 20)
            };
            let rest = if cache.restores >= 10_000 {
                format!("{}k", cache.restores / 1000)
            } else {
                cache.restores.to_string()
            };
            draw_row(
                &mut c,
                y,
                "Cache Saved",
                &format!("{saved} · {rest} hits"),
                if cache.errors > 0 { p.warn } else { p.text_sec },
            );
            y += 16.0 * k;
        }
        if look.has(Part::Game) && !s.console_model.is_empty() {
            draw_row(&mut c, y, "Target", &s.console_model, p.text_sec);
            y += 16.0 * k;
        }
        y += 4.0 * k;
    }

    // VRAM section: status dot + used / target / budget MB + muted-Carbon segmented bar
    if lay.show_vram && let Some((used, target, budget)) = s.vram {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.08);
        y += 9.0 * k;
        let used_mb = used >> 20;
        let target_mb = target >> 20;
        let budget_mb = budget >> 20;
        let vram_col = vram_color(used, target, budget, p, p.ok);
        let rmid = y + 7.5 * k;
        let dot_vr = (2.8 * k).max(2.0);
        c.dot(pad + dot_vr, rmid, dot_vr, vram_col, 1.0);
        c.text_mid(pad + dot_vr * 2.0 + 6.0 * k, rmid, 10.6 * k, 600, p.text_sec, 1.0, Align::Left, "VRAM");
        let vram_txt = if target_mb > 0 && target_mb != budget_mb {
            format!("{used_mb} / {target_mb} / {budget_mb} MB")
        } else {
            format!("{used_mb} / {budget_mb} MB")
        };
        c.mono_mid(right, rmid, 10.4 * k, 600, vram_col, 1.0, Align::Right, &vram_txt);
        y += 17.0 * k;

        let bar_h = (6.0 * k).max(4.0);
        let scale_b = budget.max(used).max(1) as f32;
        let used_end = pad + (used as f32 / scale_b).clamp(0.0, 1.0) * inner_w;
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
        let spill = budget > 0 && used > budget;
        let marker = if target > 0 { Some((target as f32 / scale_b).clamp(0.0, 1.0)) } else { None };
        c.vram_bar(pad, y, inner_w, bar_h, &segs, marker, spill, p);
        y += bar_h + 7.0 * k;

        if lay.show_pools {
            for (name, bytes, col) in s.pools.iter().take(lay.pool_count) {
                let pmid = y + 7.0 * k;
                c.dot(pad + 3.0 * k, pmid, (2.4 * k).max(1.8), *col, 0.96);
                c.text_mid(pad + 11.0 * k, pmid, 10.2 * k, 400, p.text, 0.88, Align::Left, name);
                c.mono_mid(right, pmid, 10.2 * k, 600, p.text_sec, 1.0, Align::Right, &fmt_bytes(*bytes));
                if lay.is_pro {
                    let sbar_x = pad + 11.0 * k;
                    let sbar_w = (inner_w - 11.0 * k).max(1.0);
                    let sbar_y = y + 15.0 * k;
                    let sbar_h = (2.0 * k).max(1.5);
                    let frac = (*bytes as f32 / scale_b).clamp(0.0, 1.0);
                    c.rect(sbar_x, sbar_y, sbar_w, sbar_h, super::draw::TRACK, 0.72);
                    if frac > 0.0 {
                        c.rect(sbar_x, sbar_y, (sbar_w * frac).max(2.0), sbar_h, *col, 0.88);
                    }
                    y += 20.0 * k;
                } else {
                    y += 17.0 * k;
                }
            }
        }

        if lay.show_shared && let Some((sh_used, sh_bud)) = s.shared_vram {
            let rmid = y + 7.0 * k;
            let scol = if sh_bud > 0 && sh_used > sh_bud { p.danger } else { p.text_sec };
            c.text_mid(pad, rmid, 10.0 * k, 400, p.text_sec, 0.90, Align::Left, "Shared");
            c.mono_mid(
                right,
                rmid,
                10.0 * k,
                600,
                scol,
                1.0,
                Align::Right,
                &format!("{} / {} MB", sh_used >> 20, sh_bud >> 20),
            );
            y += 16.5 * k;
        }
        if lay.show_moved_out {
            let rmid = y + 7.0 * k;
            c.text_mid(pad, rmid, 10.0 * k, 400, p.warn, 0.95, Align::Left, "Moved out");
            c.mono_mid(right, rmid, 10.0 * k, 600, p.warn, 1.0, Align::Right, &fmt_bytes(s.moved_out_bytes));
            y += 16.5 * k;
        }
    }

    // Pipelines / shader queue footer
    if lay.show_pipes {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.07);
        y += 9.0 * k;
        let pmid = y + 7.0 * k;
        c.text_mid(pad, pmid, 10.0 * k, 400, p.text_sec, 0.90, Align::Left, "Pipelines");
        c.mono_mid(right, pmid, 10.0 * k, 600, p.text_sec, 1.0, Align::Right, &fmt_commas(s.pipelines_ready));
        y += 16.0 * k;
        if lay.show_compiling {
            let cmid = y + 7.0 * k;
            c.text_mid(pad, cmid, 10.0 * k, 400, p.text_sec, 0.90, Align::Left, "Shader Queue");
            c.mono_mid(
                right,
                cmid,
                10.0 * k,
                600,
                p.warn,
                1.0,
                Align::Right,
                &format!("{} queued", s.pipelines_compiling),
            );
            y += 16.0 * k;
        }
    }

    if lay.show_specs {
        c.hline(pad, y, inner_w, [255, 255, 255], 0.06);
        y += 9.0 * k;
        for line in s.specs.iter().take(lay.spec_count) {
            let smid = y + 6.5 * k;
            let txt = c.fitted(Face::Plain, 9.5 * k, 400, line, inner_w).to_owned();
            c.text_mid(pad, smid, 9.5 * k, 400, p.muted, 0.92, Align::Left, &txt);
            y += 14.5 * k;
        }
    }

    if lay.show_cost {
        let cmid = y + 6.5 * k;
        c.text_mid(pad, cmid, 9.5 * k, 400, p.muted, 0.88, Align::Left, "HUD Cost");
        c.mono_mid(right, cmid, 9.5 * k, 600, p.muted, 0.92, Align::Right, &format!("{:.0} µs/f", s.cost_us));
    }

    (c.size, c.into_texels())
}

#[allow(clippy::too_many_arguments)]
fn draw_kpi_cell(
    c: &mut Sheet,
    cx: f32,
    cy: f32,
    cw: f32,
    ch: f32,
    label: &str,
    val: &str,
    sub: &str,
    val_col: [u8; 3],
    val_sz: f32,
    k: f32,
    p: &Palette,
) {
    c.fill_rounded_rect(cx, cy, cw, ch, 6.0 * k, p.surface, 0.90, Some([255, 255, 255]), 0.075);
    c.text_mid(cx + 8.5 * k, cy + 9.5 * k, 8.6 * k, 600, p.muted, 0.95, Align::Left, label);
    let (_, vh, vasc) = c.measure_metrics(Face::Mono, val_sz, 700, "0");
    let base_y = cy + ch - 11.5 * k + vasc - vh * 0.5;
    let vw = c.mono_baseline(cx + 8.5 * k, base_y, val_sz, 700, val_col, 1.0, Align::Left, val);
    if !sub.is_empty() {
        c.mono_baseline(cx + 8.5 * k + vw + 4.0 * k, base_y, 9.2 * k, 400, p.text_sec, 0.9, Align::Left, sub);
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
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn fmt_bytes(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GB", bytes as f64 / f64::from(1 << 30))
    } else {
        format!("{} MB", bytes >> 20)
    }
}
