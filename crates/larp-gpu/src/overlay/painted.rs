//! Jinx Carbon F9 performance HUD renderer (Pill, Bar, Deck & Pro).
//! Sampling on the present thread only pushes snapshots; painting happens on a dedicated
//! background thread so gameplay recording loops never block on GDI rasterization.

mod bar;
pub(crate) mod canvas;
pub(crate) mod deck;
pub(crate) mod paint;
mod small;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::perf::Size;
use canvas::Canvas;
use paint::{BoundState, HudSnapshot};

/// The output's size the panel was last asked for, as `width << 32 | height`.
static OUTPUT: AtomicU64 = AtomicU64::new(0);

struct PaintJob {
    snapshot: HudSnapshot,
    width: u32,
    height: u32,
}

static PAINTER: Mutex<Option<Sender<PaintJob>>> = Mutex::new(None);

/// Sends a unified [`HudSnapshot`] to the background painter thread (non-blocking).
pub(super) fn push(snapshot: HudSnapshot) {
    let mut held = PAINTER.lock().unwrap_or_else(|e| e.into_inner());
    if super::perf::size() == Size::Off {
        return;
    }
    let tx = held.get_or_insert_with(painter);
    let (width, height) = output();
    if tx.send(PaintJob { snapshot: snapshot.clone(), width, height }).is_err() {
        let new_tx = painter();
        let _ = new_tx.send(PaintJob { snapshot, width, height });
        *held = Some(new_tx);
    }
}

pub(super) fn sized(size: Size) {
    if size == Size::Off {
        *PAINTER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        super::hide_corner();
    }
}

fn output() -> (u32, u32) {
    match OUTPUT.load(Ordering::Relaxed) {
        0 => super::output_size(),
        v => ((v >> 32) as u32, v as u32),
    }
}

type Strip = Arc<(u32, u32, Vec<[u8; 4]>)>;

fn painter() -> Sender<PaintJob> {
    let (to, from) = std::sync::mpsc::channel::<PaintJob>();
    let _ = std::thread::Builder::new()
        .name("larp-perf-panel".into())
        .spawn(move || paint_loop(from));
    to
}

fn paint_loop(from: Receiver<PaintJob>) {
    let mut last_hud: Option<PaintJob> = None;
    let mut last_theme_epoch = super::theme::epoch();
    let mut last_panel_epoch = super::panels::epoch();
    let mut last_mode: Option<Size> = None;
    let mut last_output: (u32, u32) = (0, 0);
    loop {
        let next = match from.recv_timeout(Duration::from_millis(100)) {
            Ok(mut job) => {
                while let Ok(newer) = from.try_recv() {
                    job = newer;
                }
                last_theme_epoch = super::theme::epoch();
                last_panel_epoch = super::panels::epoch();
                Some(job)
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                let cur_theme = super::theme::epoch();
                let cur_panel = super::panels::epoch();
                let cur_mode = super::perf::size();
                let cur_output = output();
                let mode_changed = last_mode.is_some() && last_mode != Some(cur_mode);
                let resized = last_output != (0, 0) && cur_output != last_output;
                if cur_theme != last_theme_epoch
                    || cur_panel != last_panel_epoch
                    || mode_changed
                    || resized
                {
                    last_theme_epoch = cur_theme;
                    last_panel_epoch = cur_panel;
                    (cur_mode != Size::Off)
                        .then(|| {
                            last_hud.as_ref().map(|prev| {
                                let mut snapshot = prev.snapshot.clone();
                                snapshot.mode = cur_mode;
                                PaintJob {
                                    snapshot,
                                    width: cur_output.0,
                                    height: cur_output.1,
                                }
                            })
                        })
                        .flatten()
                } else {
                    None
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        };
        let Some(job) = next else { continue };
        let mode = job.snapshot.mode;
        if mode == Size::Off || super::perf::size() != mode {
            continue;
        }
        let canvas = match mode {
            Size::Off => continue,
            Size::Pill => small::paint(&job.snapshot, job.height),
            Size::Bar => bar::paint(&job.snapshot, job.width, job.height),
            Size::Deck | Size::Pro => deck::paint(&job.snapshot, job.height),
        };
        let painted_for = (job.width, job.height);
        let strip = Arc::new(canvas.into_straight());
        last_mode = Some(mode);
        last_output = painted_for;
        last_hud = Some(job);
        if super::perf::size() == mode {
            super::show_painted_in_corner(shows(strip, painted_for, mode == Size::Bar));
        }
    }
}

fn shows(strip: Strip, painted_for: (u32, u32), is_bar: bool) -> super::Painter {
    Arc::new(move |w, h| {
        OUTPUT.store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
        if (w, h) == painted_for && strip.1 > 0 {
            super::set_corner_is_bar(is_bar);
            Some((strip.0, strip.1, strip.2.clone()))
        } else {
            None
        }
    })
}

/// Combined upscaler + frame generation badge (e.g. `"DLSS · K · XeFG 2x"`).
pub(super) fn pipeline_badge(s: &HudSnapshot) -> String {
    match (&s.upscaler_badge, &s.fg_badge) {
        (up, Some(fg)) if !up.is_empty() && !fg.is_empty() => format!("{up} · {fg}"),
        (_, Some(fg)) if !fg.is_empty() => fg.clone(),
        (up, _) => up.clone(),
    }
}

/// Accent dot color reflecting recording state and bottleneck severity.
pub(super) fn status_dot_color(s: &HudSnapshot, p: &super::theme::Palette) -> [u8; 3] {
    if s.bench_status.is_some() || s.bound == BoundState::VramSpill {
        p.danger
    } else if s.bound == BoundState::CpuBound {
        p.warn
    } else {
        p.accent
    }
}

/// Semantic color for local VRAM usage against target and budget thresholds.
pub(super) fn vram_color(
    used: u64,
    target: u64,
    budget: u64,
    p: &super::theme::Palette,
    healthy: [u8; 3],
) -> [u8; 3] {
    if budget > 0 && used > budget {
        p.danger
    } else if target > 0 && used > target {
        p.warn
    } else {
        healthy
    }
}

/// Semantic color for GPU die temperature.
pub(super) fn temp_color(temp_c: Option<u32>, p: &super::theme::Palette, healthy: [u8; 3]) -> [u8; 3] {
    match temp_c {
        Some(t) if t >= 86 => p.danger,
        Some(t) if t >= 78 => p.warn,
        _ => healthy,
    }
}

/// Smooth anti-aliased frametime sparkline with vertical gradient fill and glowing live tip dot.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_sparkline(
    c: &mut Canvas,
    samples: &[f32],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    k: f32,
    p: &super::theme::Palette,
    show_labels: bool,
) {
    if samples.len() < 2 || w <= 4.0 || h <= 4.0 {
        return;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2].max(1.0);
    let min_ceiling = if show_labels { 38.0 } else { 28.0 };
    let max_ms = sorted.last().copied().unwrap_or(33.3).max(min_ceiling);

    let pad_x = (3.0 * k).min(w * 0.1);
    let pad_y = (if show_labels { 4.0 } else { 2.5 } * k).min(h * 0.2);
    let inner_w = (w - pad_x * 2.0).max(1.0);
    let inner_h = (h - pad_y * 2.0).max(1.0);
    let base_y = y + h - pad_y;

    let y60 = base_y - (16.667 / max_ms).clamp(0.0, 1.0) * inner_h;
    c.hline(x + pad_x, y60, inner_w, [255, 255, 255], if show_labels { 0.08 } else { 0.11 });
    let y30 = base_y - (33.333 / max_ms).clamp(0.0, 1.0) * inner_h;
    if show_labels {
        c.hline(x + pad_x, y30, inner_w, p.warn, 0.14);
    }

    let n = samples.len();
    let step_x = inner_w / (n.saturating_sub(1).max(1) as f32);
    let line_w = (if show_labels { 1.55 } else { 1.3 } * k).max(1.05);
    let fill_segs = if show_labels { 4 } else { 3 };
    let mut prev: Option<(f32, f32)> = None;
    let mut last_pt: Option<(f32, f32, [u8; 3])> = None;

    for (i, &ms) in samples.iter().enumerate() {
        let px = x + pad_x + i as f32 * step_x;
        let py = base_y - (ms / max_ms).clamp(0.0, 1.0) * inner_h;
        let hitch = ms > median * 1.5;
        let col = if ms > 50.0 {
            p.danger
        } else if hitch {
            p.warn
        } else {
            p.accent
        };
        let col_h = (base_y - py).max(0.0);
        if col_h > 0.5 {
            let top_a = if hitch { 0.28 } else { 0.20 };
            let slice_h = col_h / fill_segs as f32;
            for s_idx in 0..fill_segs {
                let frac = 1.0 - (s_idx as f32 / fill_segs as f32);
                c.rect(
                    px,
                    py + s_idx as f32 * slice_h,
                    step_x.max(1.0),
                    slice_h + 0.5,
                    col,
                    top_a * frac * frac,
                );
            }
        }
        if let Some(prev_pt) = prev {
            c.line(prev_pt, (px, py), line_w, col, 0.96);
        }
        prev = Some((px, py));
        last_pt = Some((px, py, col));
    }

    if let Some((lx, ly, lcol)) = last_pt {
        let dot_r = (if show_labels { 2.4 } else { 1.9 } * k).max(1.5);
        c.glow_dot(lx, ly, dot_r, lcol, 1.0);
    }

    if show_labels {
        let lbl_min_y = y + 2.0 * k;
        let lbl_max_y = (base_y - 10.5 * k).max(lbl_min_y);
        let y30_lbl = if y30 - 11.0 * k < lbl_min_y {
            (y30 + 2.0 * k).clamp(lbl_min_y, lbl_max_y)
        } else {
            (y30 - 11.0 * k).clamp(lbl_min_y, lbl_max_y)
        };
        let y60_lbl = (y60 - 11.0 * k).clamp(lbl_min_y, lbl_max_y);
        c.mono(x + pad_x + 2.0 * k, y30_lbl, 8.5 * k, 400, p.muted, 0.72, canvas::Align::Left, "33.3");
        if (y60_lbl - y30_lbl).abs() >= 10.0 * k {
            c.mono(x + pad_x + 2.0 * k, y60_lbl, 8.5 * k, 400, p.muted, 0.72, canvas::Align::Left, "16.7");
        }
    }
}

/// Draws a rounded horizontal bar filled across `fill_frac` (or custom segments via closure).
pub(super) fn rounded_pill_mask(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32) -> f32 {
    let r = h * 0.5;
    let cx = x + w * 0.5;
    let cy = y + h * 0.5;
    let hx = (w * 0.5 - r).max(0.0);
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs();
    let out_d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
    let in_d = dx.max(dy).min(0.0);
    (0.5 - (out_d + in_d - r)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::super::theme::UiTheme;
    use super::*;

    fn sample_hud(mode: Size) -> HudSnapshot {
        HudSnapshot {
            mode,
            fps: 60.0,
            screen_fps: Some(120.0),
            frame_ms: 16.7,
            low1_ms: Some(18.2),
            low01_ms: Some(21.0),
            longest_ms: Some(26.4),
            counted: true,
            hitch_count: 2,
            sparkline: (0..60).map(|i| 15.0 + (i % 7) as f32 * 0.8 + if i == 42 { 19.0 } else { 0.0 }).collect(),
            upscaler_badge: "DLSS · K".into(),
            fg_badge: Some("XeFG 2x".into()),
            vrs_badge: Some("VRS Safe"),
            framewarp_status: None,
            gpu_busy_pct: Some(88.0),
            copied_mb_per_frame: Some(42.0),
            draws_per_frame: Some(5840.0),
            prep_ms: Some(3.8),
            gpu_wait_ms: Some(14.2),
            bound: BoundState::GpuBound,
            gpu_temp_c: Some(72),
            gpu_power_w: Some(68.0),
            gpu_clock_mhz: Some(2355),
            mem_clock_mhz: Some(8001),
            commit_bytes: 6 << 30,
            vram: Some((4410 << 20, 4830 << 20, 5152 << 20)),
            pools: vec![
                ("streamed".into(), 2600 << 20, [56, 189, 248]),
                ("textures".into(), 820 << 20, [148, 163, 184]),
                ("copies".into(), 410 << 20, [94, 158, 148]),
                ("geometry".into(), 290 << 20, [138, 132, 178]),
                ("bind".into(), 140 << 20, [96, 154, 168]),
                ("framegen".into(), 96 << 20, [156, 128, 156]),
            ],
            shared_vram: Some((640 << 20, 8192 << 20)),
            pipelines_ready: 12000,
            pipelines_compiling: (2, 5),
            bench_status: Some((12, 30)),
        }
    }

    fn assert_valid_rgba(c: Canvas, min_w: u32, min_h: u32, max_w: Option<u32>) {
        assert!(c.w >= min_w && c.h >= min_h, "unexpected dims {}x{}", c.w, c.h);
        if let Some(limit) = max_w {
            assert!(c.w <= limit, "width {} exceeded max_w {}", c.w, limit);
        }
        let (w, h, px) = c.into_straight();
        assert_eq!(px.len(), (w * h) as usize);
        let lit = px.iter().filter(|p| p[3] > 0).count();
        assert!(lit > 100, "expected visible pixels, got {lit}");
    }

    #[test]
    fn all_four_modes_render_across_all_three_themes() {
        for theme in UiTheme::ALL {
            let p = theme.palette();

            let pill = small::paint_with(&sample_hud(Size::Pill), 1080, &p);
            assert_valid_rgba(pill, 100, 28, None);

            let bar = bar::paint_with(&sample_hud(Size::Bar), 1920, 1080, &p);
            assert_valid_rgba(bar, 240, 28, Some(1920));

            let deck = deck::paint_with(&sample_hud(Size::Deck), 1080, &p);
            assert_valid_rgba(deck, 280, 200, None);

            let pro = deck::paint_with(&sample_hud(Size::Pro), 1080, &p);
            assert_valid_rgba(pro, 300, 240, None);
        }

        // Also smoke-test the default live-palette entry points.
        assert_valid_rgba(small::paint(&sample_hud(Size::Pill), 1080), 100, 28, None);
        assert_valid_rgba(bar::paint(&sample_hud(Size::Bar), 1920, 1080), 240, 28, Some(1920));
        assert_valid_rgba(deck::paint(&sample_hud(Size::Deck), 1080), 280, 200, None);
        assert_valid_rgba(deck::paint(&sample_hud(Size::Pro), 1080), 300, 240, None);
    }

    #[test]
    fn bar_gracefully_drops_segments_on_narrow_viewports() {
        let p = UiTheme::ObsidianIce.palette();
        let snap = sample_hud(Size::Bar);
        for (width, height) in [(1280u32, 720u32), (960u32, 540u32), (640u32, 480u32)] {
            let c = bar::paint_with(&snap, width, height, &p);
            assert_valid_rgba(c, 180, 19, Some(width));
        }
        // Check 1080p narrow viewport stays strictly within output_w - 36.
        let c960 = bar::paint_with(&snap, 960, 1080, &p);
        assert_valid_rgba(c960, 200, 28, Some(960 - 36));
    }

    #[test]
    fn canvas_baseline_metrics_and_glow_dot() {
        let mut c = Canvas::new(64, 64);
        let (w, h, ascent) = c.measure_metrics(canvas::Face::Mono, 14.0, 600, "60 FPS");
        assert!(w > 0.0 && h > 0.0 && ascent > 0.0 && ascent <= h);
        c.glow_dot(32.0, 32.0, 2.5, [56, 189, 248], 1.0);
        let lit = c.px.chunks_exact(4).filter(|p| p[3] > 0).count();
        assert!(lit > 10);
        let bw = c.text_baseline(4.0, 30.0, 12.0, 400, [255, 255, 255], 1.0, canvas::Align::Left, "FPS");
        let mw = c.mono_baseline(4.0, 30.0, 20.0, 700, [255, 255, 255], 1.0, canvas::Align::Left, "60");
        let tw = c.text_mid(4.0, 48.0, 12.0, 400, [255, 255, 255], 1.0, canvas::Align::Left, "OK");
        let mmw = c.mono_mid(24.0, 48.0, 12.0, 600, [255, 255, 255], 1.0, canvas::Align::Left, "16.7");
        assert!(bw > 0.0 && mw > 0.0 && tw > 0.0 && mmw > 0.0);
    }

    #[test]
    fn pro_deck_is_wider_and_taller_than_compact_deck() {
        let p = UiTheme::TacticalAmber.palette();
        let d = deck::paint_with(&sample_hud(Size::Deck), 1080, &p);
        let pr = deck::paint_with(&sample_hud(Size::Pro), 1080, &p);
        assert!(pr.w > d.w, "pro width {} should exceed deck width {}", pr.w, d.w);
        assert!(pr.h >= d.h, "pro height {} should be >= deck height {}", pr.h, d.h);
    }
}
