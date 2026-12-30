//! Jinx Carbon premultiplied RGBA sheet for the F9 telemetry HUD.
//!
//! Uses Win32 GDI supersampled typography (`Segoe UI Variable Display` / `Segoe UI Variable Text` /
//! `Cascadia Mono`, with `Segoe UI` / `Consolas` fallbacks) and cached `TEXTMETRICW.tmAscent`
//! metrics so mixed-size digits and labels align on an exact typographic baseline.
//! Completely self-contained (zero dependency on `f1::overlay::dfont`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::super::page::Colour;
use super::super::theme::{self as carbon, Palette};

/// Subtle muted track color behind progress bars and gauges.
pub(super) const TRACK: Colour = [36, 36, 44];

/// Legacy compatibility palette constants matching Jinx Carbon Obsidian Ice.
#[allow(dead_code)]
pub(super) mod theme {
    use super::Colour;
    pub const BG: Colour = [16, 16, 20];
    pub const BG_FAR: Colour = [21, 21, 26];
    pub const BORDER: Colour = [38, 38, 46];
    pub const GRAPH_BG: Colour = [12, 12, 16];
    pub const PINK: Colour = [244, 63, 94];
    pub const CYAN: Colour = [56, 189, 248];
    pub const MINT: Colour = [52, 211, 153];
    pub const AMBER: Colour = [251, 191, 36];
    pub const CORAL: Colour = [251, 113, 133];
    pub const TEXT: Colour = [244, 244, 246];
    pub const LABEL: Colour = [161, 161, 170];
    pub const MUTED: Colour = [113, 113, 122];
    pub const SHADOW: Colour = [0, 0, 0];
}

/// Returns the live active Jinx Carbon [`Palette`].
#[inline]
pub(super) fn pal() -> Palette {
    carbon::current()
}

/// Reference height used for resolution-proportional overlay scaling.
const REF_H: f32 = 1080.0;

/// Default scale percentage for a picture `height` pixels tall (100 at 1080p).
pub(super) fn scale_for(height: u32) -> u32 {
    ((height as f32 / REF_H) * 100.0).round().clamp(55.0, 260.0) as u32
}

/// Multiplier for `pct` (100 => 1.0).
#[inline]
pub(super) fn layout_scale(pct: u32) -> f32 {
    (pct.max(40) as f32) / 100.0
}

/// Scales a logical base pixel measurement by `scale`.
#[inline]
pub(super) fn s(base: u32, scale: f32) -> u32 {
    ((base as f32) * scale).round().max(1.0) as u32
}

/// Scales a font size in pixels for `pct`.
#[inline]
pub(super) fn text_px(base: f32, pct: u32) -> f32 {
    (base * layout_scale(pct)).max(7.0)
}

/// Typographic face choice for the Carbon HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Face {
    #[default]
    Plain,
    Names,
    Mono,
}

impl Face {
    fn preferred(self) -> &'static str {
        match self {
            Face::Plain => "Segoe UI Variable Text",
            Face::Names => "Segoe UI Variable Display",
            Face::Mono => "Cascadia Mono",
        }
    }

    fn fallback(self) -> &'static str {
        match self {
            Face::Plain | Face::Names => "Segoe UI",
            Face::Mono => "Consolas",
        }
    }

    fn family_flags(self) -> u32 {
        use windows_sys::Win32::Graphics::Gdi::{FF_MODERN, FF_SWISS, FIXED_PITCH, VARIABLE_PITCH};
        match self {
            Face::Mono => u32::from(FIXED_PITCH | FF_MODERN),
            Face::Plain | Face::Names => u32::from(VARIABLE_PITCH | FF_SWISS),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    Left,
    Right,
    Center,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum YAlign {
    Top,
    Baseline,
    Middle,
}

/// Backdrop configuration passed from [`super::look::Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ground {
    pub(super) colours: [Colour; 4],
    pub(super) covers: f32,
}

/// Premultiplied RGBA drawing canvas for one F9 HUD surface.
pub(super) struct Sheet {
    pub(super) size: [u32; 2],
    pub(super) px: Vec<u8>,
    pub(super) k: f32,
}

impl Sheet {
    /// Creates an empty transparent sheet of `size` (`[w, h]`) at scale factor `k`.
    pub(super) fn new(size: [u32; 2], k: f32) -> Sheet {
        let w = size[0].max(1);
        let h = size[1].max(1);
        Sheet {
            size: [w, h],
            px: vec![0u8; (w as usize) * (h as usize) * 4],
            k: k.max(0.45),
        }
    }

    /// Draws the translucent Jinx Carbon backdrop (`bg_top -> bg_bot` at `alpha`, `1 px` border
    /// hairline, optional `2 px` top accent line, and crisp `1 px` specular inner sheen).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn backdrop(
        &mut self,
        radius: f32,
        alpha: f32,
        p: &Palette,
        border_col: Colour,
        border_alpha: f32,
        accent_top: bool,
    ) {
        let (w, h) = (self.size[0] as f32, self.size[1] as f32);
        let bw = (1.0 * self.k).max(1.0);
        self.rounded_card(
            0.5,
            0.5,
            (w - 1.0).max(1.0),
            (h - 1.0).max(1.0),
            radius,
            p.bg_top,
            p.bg_bot,
            alpha,
            Some(border_col),
            border_alpha,
            bw,
        );
        // Subtle 1 px top specular inner sheen.
        let sheen_x = radius.min(w * 0.45);
        self.rect(
            sheen_x,
            1.0,
            (w - sheen_x * 2.0).max(0.0),
            (1.0 * self.k).max(1.0),
            [255, 255, 255],
            0.10,
        );
        // Optional subtle 2 px top accent bar clipped to the rounded top curve.
        if accent_top {
            let bar_h = (2.0 * self.k).max(1.5).min(3.0);
            let x0 = sheen_x.max(2.0);
            let x1 = (w - x0).max(x0);
            let steps = ((x1 - x0).ceil() as usize).max(1);
            let span = (x1 - x0).max(1.0);
            for i in 0..steps {
                let fx = x0 + i as f32;
                let t = ((fx - x0) / span).clamp(0.0, 1.0);
                let col = [
                    lerp_u8(p.accent[0], p.accent_hi[0], t),
                    lerp_u8(p.accent[1], p.accent_hi[1], t),
                    lerp_u8(p.accent[2], p.accent_hi[2], t),
                ];
                let edge_fade = (t * 8.0).min((1.0 - t) * 8.0).clamp(0.0, 1.0);
                self.rect(fx, 0.5, 1.0, bar_h, col, 0.72 * edge_fade);
            }
        }
    }

    /// Porter-Duff source-over composite in premultiplied RGBA.
    #[inline]
    pub(super) fn put(&mut self, x: i32, y: i32, [r, g, b]: Colour, alpha: f32) {
        if x < 0 || y < 0 || x >= self.size[0] as i32 || y >= self.size[1] as i32 || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let i = ((y as usize) * (self.size[0] as usize) + (x as usize)) * 4;
        let keep = 1.0 - a;
        let p = &mut self.px[i..i + 4];
        p[0] = (f32::from(r) * a + f32::from(p[0]) * keep).round().min(255.0) as u8;
        p[1] = (f32::from(g) * a + f32::from(p[1]) * keep).round().min(255.0) as u8;
        p[2] = (f32::from(b) * a + f32::from(p[2]) * keep).round().min(255.0) as u8;
        p[3] = (255.0 * a + f32::from(p[3]) * keep).round().min(255.0) as u8;
    }

    /// Filled axis-aligned rectangle with sub-pixel coverage.
    pub(super) fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Colour, alpha: f32) {
        if w <= 0.0 || h <= 0.0 || alpha <= 0.0 {
            return;
        }
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + w).ceil().min(self.size[0] as f32) as i32;
        let y1 = (y + h).ceil().min(self.size[1] as f32) as i32;
        for py in y0..y1 {
            let cy = ((y + h).min(py as f32 + 1.0) - y.max(py as f32)).clamp(0.0, 1.0);
            for px in x0..x1 {
                let cx = ((x + w).min(px as f32 + 1.0) - x.max(px as f32)).clamp(0.0, 1.0);
                self.put(px, py, color, alpha * cx * cy);
            }
        }
    }

    /// Crisp 1 px horizontal hairline divider.
    pub(super) fn hline(&mut self, x: f32, y: f32, w: f32, col: Colour, alpha: f32) {
        if w <= 0.0 || alpha <= 0.0 {
            return;
        }
        self.rect(x, y, w, (1.0 * self.k).clamp(1.0, 1.5), col, alpha);
    }

    /// Crisp 1 px vertical hairline divider centered on `mid_y`.
    pub(super) fn vline(&mut self, x: f32, mid_y: f32, h: f32, col: Colour, alpha: f32) {
        if h <= 0.0 || alpha <= 0.0 {
            return;
        }
        self.rect(x, mid_y - h * 0.5, (1.0 * self.k).clamp(1.0, 1.5), h, col, alpha);
    }

    /// Anti-aliased filled circle (status dot).
    pub(super) fn dot(&mut self, cx: f32, cy: f32, r: f32, col: Colour, alpha: f32) {
        if r <= 0.0 || alpha <= 0.0 {
            return;
        }
        let x0 = (cx - r - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - r - 1.0).floor().max(0.0) as i32;
        let x1 = ((cx + r + 1.0).ceil() as i32).min(self.size[0] as i32);
        let y1 = ((cy + r + 1.0).ceil() as i32).min(self.size[1] as i32);
        for py in y0..y1 {
            let dy = py as f32 + 0.5 - cy;
            for px in x0..x1 {
                let dx = px as f32 + 0.5 - cx;
                let dist = (dx * dx + dy * dy).sqrt() - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.put(px, py, col, alpha * cov);
                }
            }
        }
    }

    /// Glowing status/live-tip indicator dot: soft 2.2x halo + crisp inner core.
    pub(super) fn glow_dot(&mut self, cx: f32, cy: f32, r: f32, col: Colour, alpha: f32) {
        if r <= 0.0 || alpha <= 0.0 {
            return;
        }
        self.dot(cx, cy, r * 2.2, col, alpha * 0.24);
        self.dot(cx, cy, r, col, alpha);
    }

    /// Rounded pill capsule with translucent surface fill and hairline border.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pill(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        bg: Colour,
        bg_alpha: f32,
        border_col: Colour,
        border_alpha: f32,
    ) {
        self.rounded_card(
            x,
            y,
            w,
            h,
            h * 0.5,
            bg,
            bg,
            bg_alpha,
            Some(border_col),
            border_alpha,
            (1.0 * self.k).clamp(1.0, 1.5),
        );
    }

    /// Convenience rounded rectangle using a uniform fill color and optional border.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fill_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Colour,
        alpha: f32,
        border_col: Option<Colour>,
        border_alpha: f32,
    ) {
        self.rounded_card(
            x,
            y,
            w,
            h,
            radius,
            fill,
            fill,
            alpha,
            border_col,
            border_alpha,
            (1.0 * self.k).clamp(1.0, 1.5),
        );
    }

    /// Filled SDF rounded rectangle with vertical gradient and optional hairline border.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rounded_card(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top_col: Colour,
        bot_col: Colour,
        alpha: f32,
        border_col: Option<Colour>,
        border_alpha: f32,
        border_w: f32,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32 - 1).max(0);
        let y0 = (y.floor() as i32 - 1).max(0);
        let x1 = ((x + w).ceil() as i32 + 1).min(self.size[0] as i32);
        let y1 = ((y + h).ceil() as i32 + 1).min(self.size[1] as i32);
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hx = w * 0.5 - r;
        let hy = h * 0.5 - r;
        let inv_h = 1.0 / h.max(1.0);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            let ty = ((fy - y) * inv_h).clamp(0.0, 1.0);
            let fill = [
                lerp_u8(top_col[0], bot_col[0], ty),
                lerp_u8(top_col[1], bot_col[1], ty),
                lerp_u8(top_col[2], bot_col[2], ty),
            ];
            let dy = (fy - cy).abs() - hy;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let dx = (fx - cx).abs() - hx;
                let out_d = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
                let in_d = dx.max(dy).min(0.0);
                let sdf = out_d + in_d - r;
                let fill_cov = (0.5 - sdf).clamp(0.0, 1.0);
                if fill_cov > 0.0 {
                    if alpha > 0.0 {
                        self.put(px, py, fill, alpha * fill_cov);
                    }
                    if let Some(bc) = border_col
                        && border_alpha > 0.0
                    {
                        let inner_cov = (0.5 - (sdf + border_w)).clamp(0.0, 1.0);
                        let ring = (fill_cov - inner_cov).clamp(0.0, 1.0);
                        if ring > 0.0 {
                            self.put(px, py, bc, border_alpha * ring);
                        }
                    }
                }
            }
        }
    }

    /// Anti-aliased line segment of thickness `t`.
    pub(super) fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, color: Colour, alpha: f32) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t * 0.5;
        let x0 = (ax.min(bx) - r - 1.0).floor().max(0.0) as i32;
        let y0 = (ay.min(by) - r - 1.0).floor().max(0.0) as i32;
        let x1 = ((ax.max(bx) + r + 1.0).ceil() as i32).min(self.size[0] as i32);
        let y1 = ((ay.max(by) + r + 1.0).ceil() as i32).min(self.size[1] as i32);
        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let s = (((fx - ax) * dx + (fy - ay) * dy) / len2).clamp(0.0, 1.0);
                let dist = ((fx - ax - s * dx).powi(2) + (fy - ay - s * dy).powi(2)).sqrt() - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.put(px, py, color, alpha * cov);
                }
            }
        }
    }

    /// Smooth anti-aliased frametime sparkline with vertical gradient fill under the curve,
    /// optional `16.7 ms` / `33.3 ms` reference hairlines, and a bright glowing tip dot.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sparkline(
        &mut self,
        samples: &[f32],
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        p: &Palette,
        show_labels: bool,
    ) {
        if samples.len() < 2 || w <= 4.0 || h <= 4.0 {
            return;
        }
        let k = self.k;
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
        self.hline(x + pad_x, y60, inner_w, [255, 255, 255], if show_labels { 0.09 } else { 0.12 });
        let y30 = base_y - (33.333 / max_ms).clamp(0.0, 1.0) * inner_h;
        if show_labels {
            self.hline(x + pad_x, y30, inner_w, p.warn, 0.16);
        }

        let n = samples.len();
        let step_x = inner_w / (n.saturating_sub(1).max(1) as f32);
        let line_w = (if show_labels { 1.55 } else { 1.3 } * k).max(1.05);
        let fill_segs = if show_labels { 4 } else { 3 };
        let mut prev: Option<(f32, f32)> = None;
        let mut last_pt: Option<(f32, f32, Colour)> = None;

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
                let top_a = if hitch { 0.28 } else { 0.22 };
                let slice_h = col_h / fill_segs as f32;
                for s_idx in 0..fill_segs {
                    let frac = 1.0 - (s_idx as f32 / fill_segs as f32);
                    self.rect(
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
                self.line(prev_pt, (px, py), line_w, col, 0.96);
            }
            prev = Some((px, py));
            last_pt = Some((px, py, col));
        }

        if let Some((lx, ly, lcol)) = last_pt {
            let dot_r = (if show_labels { 2.4 } else { 1.9 } * k).max(1.5);
            self.glow_dot(lx, ly, dot_r, lcol, 1.0);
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
            self.mono(x + pad_x + 2.0 * k, y30_lbl, 8.5 * k, 400, p.muted, 0.78, Align::Left, "33.3");
            if (y60_lbl - y30_lbl).abs() >= 10.0 * k {
                self.mono(x + pad_x + 2.0 * k, y60_lbl, 8.5 * k, 400, p.muted, 0.78, Align::Left, "16.7");
            }
        }
    }

    /// Segmented muted-Carbon rounded VRAM bar with an optional white budget/target marker tick
    /// and a spill warning tint when `spill` is true.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn vram_bar(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        segments: &[(f32, f32, Colour, f32)],
        marker_frac: Option<f32>,
        spill: bool,
        p: &Palette,
    ) {
        if w <= 1.0 || h <= 1.0 {
            return;
        }
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = ((x + w).ceil() as i32).min(self.size[0] as i32);
        let y1 = ((y + h).ceil() as i32).min(self.size[1] as i32);
        let mark_x = marker_frac.map(|f| x + f.clamp(0.0, 1.0) * w);
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let mask = rounded_pill_mask(fx, fy, x, y, w, h);
                if mask <= 0.0 {
                    continue;
                }
                self.put(px, py, TRACK, 0.90 * mask);
                if spill
                    && let Some(mx) = mark_x
                    && fx >= mx
                {
                    self.put(px, py, p.danger, 0.28 * mask);
                }
                for &(sx0, sx1, col, sa) in segments {
                    if fx >= sx0 && fx <= sx1 {
                        self.put(px, py, col, sa * mask);
                        break;
                    }
                }
            }
        }
        if let Some(mx) = mark_x {
            let tick_w = (1.4 * self.k).max(1.0);
            let tick_pad = (1.8 * self.k).max(1.5);
            let tick_col = if spill { p.danger } else { p.text };
            self.rect(mx - tick_w * 0.5, y - tick_pad, tick_w, h + tick_pad * 2.0, tick_col, 0.96);
        }
    }

    /// Measures `(width, height, ascent)` in pixels for `text` rendered with `(face, size, weight)`.
    pub(super) fn measure_metrics(&self, face: Face, size: f32, weight: i32, text: &str) -> (f32, f32, f32) {
        GDI.with(|g| {
            let mut g = g.borrow_mut();
            let g = g.get_or_insert_with(Gdi::new);
            g.choose(face);
            g.cached(size, weight, text)
                .map_or((0.0, 0.0, 0.0), |f| (f.0 as f32, f.1 as f32, f.2 as f32))
        })
    }

    /// Measures text width using [`Face::Names`] (when `weight >= 600`) or [`Face::Plain`].
    #[allow(dead_code)]
    pub(super) fn measure(&self, size: f32, weight: i32, text: &str) -> f32 {
        let face = if weight >= 600 { Face::Names } else { Face::Plain };
        self.measure_face(face, size, weight, text)
    }

    /// Measures text width using the given [`Face`].
    pub(super) fn measure_face(&self, face: Face, size: f32, weight: i32, text: &str) -> f32 {
        self.measure_metrics(face, size, weight, text).0
    }

    /// Measures text width using [`Face::Mono`].
    pub(super) fn measure_mono(&self, size: f32, weight: i32, text: &str) -> f32 {
        self.measure_metrics(Face::Mono, size, weight, text).0
    }

    /// Draws text aligned by its top edge; returns width in pixels.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mono(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, y, YAlign::Top, size, weight, color, alpha, align, text)
    }

    /// Draws UI text aligned by its GDI typographic baseline (`baseline_y - tmAscent`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_baseline(
        &mut self,
        x: f32,
        baseline_y: f32,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { Face::Plain };
        self.text_face(face, x, baseline_y, YAlign::Baseline, size, weight, color, alpha, align, text)
    }

    /// Draws monospace text aligned by its GDI typographic baseline (`baseline_y - tmAscent`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mono_baseline(
        &mut self,
        x: f32,
        baseline_y: f32,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, baseline_y, YAlign::Baseline, size, weight, color, alpha, align, text)
    }

    /// Draws UI text vertically centered around `mid_y`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text_mid(
        &mut self,
        x: f32,
        mid_y: f32,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { Face::Plain };
        self.text_face(face, x, mid_y, YAlign::Middle, size, weight, color, alpha, align, text)
    }

    /// Draws monospace text vertically centered around `mid_y`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn mono_mid(
        &mut self,
        x: f32,
        mid_y: f32,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, mid_y, YAlign::Middle, size, weight, color, alpha, align, text)
    }

    /// Fits `text` to `room` pixels using `(face, size, weight)`.
    #[allow(dead_code)]
    pub(super) fn fitted<'a>(&self, face: Face, size: f32, weight: i32, text: &'a str, room: f32) -> &'a str {
        let mut left = text;
        while !left.is_empty() && self.measure_face(face, size, weight, left) > room {
            left = &left[..left.char_indices().next_back().map_or(0, |(at, _)| at)];
        }
        left
    }

    #[allow(clippy::too_many_arguments)]
    fn text_face(
        &mut self,
        face: Face,
        x: f32,
        y: f32,
        y_align: YAlign,
        size: f32,
        weight: i32,
        color: Colour,
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let Some(found) = GDI.with(|g| {
            let mut g = g.borrow_mut();
            let g = g.get_or_insert_with(Gdi::new);
            g.choose(face);
            g.cached(size, weight, text)
        }) else {
            return 0.0;
        };
        let (w, h, ascent, mask) = (found.0, found.1, found.2, &found.3);
        let x0 = match align {
            Align::Left => x,
            Align::Right => x - w as f32,
            Align::Center => x - (w as f32) * 0.5,
        }
        .round() as i32;
        let y0 = match y_align {
            YAlign::Top => y,
            YAlign::Baseline => y - ascent as f32,
            YAlign::Middle => y - (h as f32) * 0.5,
        }
        .round() as i32;
        for yy in 0..h {
            for xx in 0..w {
                let m = mask[(yy * w + xx) as usize];
                if m > 0 {
                    self.put(x0 + xx as i32, y0 + yy as i32, color, alpha * f32::from(m) / 255.0);
                }
            }
        }
        w as f32
    }

    /// Converts premultiplied RGBA bytes into premultiplied `0xAA_RR_GG_BB` texels for `Pane`.
    pub(super) fn into_texels(self) -> Vec<u32> {
        self.px
            .chunks_exact(4)
            .map(|p| u32::from(p[3]) << 24 | u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]))
            .collect()
    }
}

/// SDF coverage mask for a horizontal capsule (`pill`).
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

#[inline]
pub(super) fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn is_digit(unit: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&unit)
}

fn tabular(weight: i32, wide: &[u16]) -> bool {
    weight >= 600 && wide.iter().any(|&u| is_digit(u)) && !wide.iter().any(|u| (0xD800..0xE000).contains(u))
}

thread_local! {
    static GDI: RefCell<Option<Gdi>> = const { RefCell::new(None) };
}

type GlyphEntry = Rc<(u32, u32, u32, Vec<u8>)>;

struct Gdi {
    dc: windows_sys::Win32::Graphics::Gdi::HDC,
    bits: *mut u8,
    bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    bw: u32,
    bh: u32,
    fonts: Vec<((Face, &'static str, u32, i32), windows_sys::Win32::Graphics::Gdi::HFONT)>,
    face: Face,
    resolved: HashMap<Face, &'static str>,
    cache: HashMap<(Face, u32, i32, String), GlyphEntry>,
}

impl Drop for Gdi {
    fn drop(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::{DeleteDC, DeleteObject};
        // SAFETY: handles created by Gdi::new and owned exclusively by this thread-local Gdi.
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bitmap);
            for &(_, font) in &self.fonts {
                DeleteObject(font);
            }
        }
    }
}

impl Gdi {
    fn new() -> Gdi {
        use windows_sys::Win32::Graphics::Gdi::*;
        let (bw, bh) = (4096u32, 512u32);
        // SAFETY: standard Win32 DIB section setup; all pointers/sizes initialized before use.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = bw as i32;
            bi.bmiHeader.biHeight = -(bh as i32);
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            Gdi {
                dc,
                bits: bits.cast(),
                bitmap: bmp,
                bw,
                bh,
                fonts: Vec::new(),
                face: Face::Plain,
                resolved: HashMap::new(),
                cache: HashMap::new(),
            }
        }
    }

    fn choose(&mut self, face: Face) {
        use windows_sys::Win32::Graphics::Gdi::GetTextFaceW;
        if !self.resolved.contains_key(&face) {
            let want = face.preferred();
            self.face = face;
            self.font_named(want, 20.0, 400);
            let mut name = [0u16; 64];
            // SAFETY: valid DC and output buffer of exact length `name.len()`.
            let n = unsafe { GetTextFaceW(self.dc, name.len() as i32, name.as_mut_ptr()) };
            let got_raw = String::from_utf16_lossy(&name[..(n.max(0) as usize).min(name.len())]);
            let got = got_raw.trim_end_matches('\0');
            let matched = got.eq_ignore_ascii_case(want)
                || (want.starts_with("Segoe UI Variable") && got.starts_with("Segoe UI Variable"));
            self.resolved.insert(face, if matched { want } else { face.fallback() });
        }
        self.face = face;
    }

    fn font_named(&mut self, family: &'static str, size: f32, weight: i32) {
        use windows_sys::Win32::Graphics::Gdi::*;
        let key = (self.face, family, size.round().max(1.0) as u32, weight);
        let font = match self.fonts.iter().find(|f| f.0 == key) {
            Some(f) => f.1,
            None => {
                let wide_face: Vec<u16> = family.encode_utf16().chain([0]).collect();
                // SAFETY: NUL-terminated font face name and valid font parameters.
                let f = unsafe {
                    CreateFontW(
                        -(key.2 as i32),
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        u32::from(DEFAULT_CHARSET),
                        u32::from(OUT_TT_PRECIS),
                        u32::from(CLIP_DEFAULT_PRECIS),
                        u32::from(ANTIALIASED_QUALITY),
                        self.face.family_flags(),
                        wide_face.as_ptr(),
                    )
                };
                self.fonts.push((key, f));
                f
            }
        };
        // SAFETY: valid DC and cached font handle.
        unsafe { SelectObject(self.dc, font) };
    }

    fn font(&mut self, size: f32, weight: i32) {
        let family = self.resolved.get(&self.face).copied().unwrap_or_else(|| self.face.fallback());
        self.font_named(family, size, weight);
    }

    fn times(&self, size: f32) -> u32 {
        (self.bh / (size.round().max(1.0) as u32 * 2)).clamp(1, 4)
    }

    fn places(&self, wide: &[u16]) -> (Vec<i32>, u32) {
        use windows_sys::Win32::Graphics::Gdi::GetTextExtentPoint32W;
        let width = |unit: u16| {
            let mut sz = windows_sys::Win32::Foundation::SIZE::default();
            // SAFETY: valid DC, single UTF-16 code unit, output SIZE struct.
            unsafe { GetTextExtentPoint32W(self.dc, &unit, 1, &mut sz) };
            sz.cx.max(0)
        };
        let cell = (u16::from(b'0')..=u16::from(b'9')).map(width).max().unwrap_or(0);
        let mut x = 0;
        let places = wide
            .iter()
            .map(|&unit| {
                let own = width(unit);
                let room = if is_digit(unit) { cell } else { own };
                let at = x + (room - own) / 2;
                x += room;
                at
            })
            .collect();
        (places, x.max(0) as u32)
    }

    fn cached(&mut self, size: f32, weight: i32, text: &str) -> Option<GlyphEntry> {
        let key = (self.face, (size * 4.0).round() as u32, weight, text.to_owned());
        if let Some(found) = self.cache.get(&key) {
            return Some(found.clone());
        }
        if self.cache.len() > 2500 {
            self.cache.clear();
        }
        let made = Rc::new(self.draw(size, weight, text)?);
        self.cache.insert(key, made.clone());
        Some(made)
    }

    fn draw(&mut self, size: f32, weight: i32, text: &str) -> Option<(u32, u32, u32, Vec<u8>)> {
        use windows_sys::Win32::Graphics::Gdi::*;
        if self.dc.is_null() || self.bits.is_null() || text.is_empty() {
            return None;
        }
        let times = self.times(size);
        self.font(size.round().max(1.0) * times as f32, weight);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = windows_sys::Win32::Foundation::SIZE::default();
        // SAFETY: zeroed POD struct filled by GetTextMetricsW below.
        let mut tm: TEXTMETRICW = unsafe { std::mem::zeroed() };
        // SAFETY: `self.dc` and `self.bits` are valid `bw x bh` 32-bpp DIB buffers; `lw <= bw`, `lh <= bh`.
        unsafe {
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut sz);
            let ok_tm = GetTextMetricsW(self.dc, &mut tm);
            let places = (self.face != Face::Mono && tabular(weight, &wide)).then(|| self.places(&wide));
            if let Some((_, total)) = &places {
                sz.cx = *total as i32;
            }
            let (w, h) = (
                ((sz.cx.max(1) as u32).div_ceil(times) + 4).min(self.bw / times),
                ((sz.cy.max(1) as u32).div_ceil(times) + 2).min(self.bh / times),
            );
            let ascent = if ok_tm != 0 {
                (tm.tmAscent.max(1) as u32).div_ceil(times).min(h)
            } else {
                h.saturating_sub(1)
            };
            let (lw, lh) = (w * times, h * times);
            for row in 0..lh {
                std::ptr::write_bytes(self.bits.add((row * self.bw * 4) as usize), 0, (lw * 4) as usize);
            }
            if let Some((places, _)) = &places {
                for (unit, &at) in wide.iter().zip(places) {
                    TextOutW(self.dc, at, 0, unit, 1);
                }
            } else {
                TextOutW(self.dc, 0, 0, wide.as_ptr(), wide.len() as i32);
            }
            GdiFlush();
            let mut sum = vec![0u32; (w * h) as usize];
            for row in 0..lh {
                for col in 0..lw {
                    let p = self.bits.add(((row * self.bw + col) * 4) as usize);
                    let cover = (*p).max(*p.add(1)).max(*p.add(2));
                    sum[((row / times) * w + col / times) as usize] += u32::from(cover);
                }
            }
            let whole = (times * times * 255) as f32;
            let mask = sum
                .iter()
                .map(|&v| ((v as f32 / whole).powf(0.8) * 255.0).round() as u8)
                .collect();
            Some((w, h, ascent, mask))
        }
    }
}
