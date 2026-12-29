//! Jinx Carbon premultiplied RGBA canvas with SDF shapes, sparklines, progress bars,
//! and supersampled GDI typography (`Segoe UI Variable` + `Cascadia Mono`).

use std::cell::RefCell;

use super::super::theme::{self, Palette};

/// Legacy palette alias retained for compatibility. Prefer [`pal`] for live theme colors.
#[allow(dead_code)]
pub mod noir {
    pub const BG_TOP: [u8; 3] = [16, 16, 20];
    pub const BG_BOT: [u8; 3] = [10, 10, 13];
    pub const SURFACE: [u8; 3] = [21, 21, 26];
    pub const GOLD: [u8; 3] = [56, 189, 248];
    pub const GOLD_BRIGHT: [u8; 3] = [125, 211, 252];
    pub const GOLD_DIM: [u8; 3] = [2, 132, 199];
    pub const IVORY: [u8; 3] = [244, 244, 246];
    pub const MUTED: [u8; 3] = [113, 113, 122];
    pub const BORDER: [u8; 3] = [38, 38, 46];
    pub const TRACK: [u8; 3] = [36, 36, 44];
    pub const MINT: [u8; 3] = [52, 211, 153];
    pub const AMBER: [u8; 3] = [251, 191, 36];
    pub const CORAL: [u8; 3] = [251, 113, 133];
}

/// Returns the live active Jinx Carbon [`Palette`].
#[inline]
pub(crate) fn pal() -> Palette {
    theme::palette()
}

/// A premultiplied RGBA picture (bytes R, G, B, A).
pub(crate) struct Canvas {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
    pub face: Face,
    pub k: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Face {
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

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub(crate) enum Align {
    Left,
    Right,
    Center,
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        let w = w.max(1);
        let h = h.max(1);
        Canvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
            face: Face::Plain,
            k: 1.0,
        }
    }

    /// Porter-Duff source-over composite in premultiplied RGBA.
    #[inline]
    pub fn put(&mut self, x: i32, y: i32, [r, g, b]: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.0 {
            return;
        }
        let a = alpha.min(1.0);
        let i = ((y as u32 * self.w + x as u32) * 4) as usize;
        let keep = 1.0 - a;
        let p = &mut self.px[i..i + 4];
        p[0] = (f32::from(r) * a + f32::from(p[0]) * keep).round().min(255.0) as u8;
        p[1] = (f32::from(g) * a + f32::from(p[1]) * keep).round().min(255.0) as u8;
        p[2] = (f32::from(b) * a + f32::from(p[2]) * keep).round().min(255.0) as u8;
        p[3] = (255.0 * a + f32::from(p[3]) * keep).round().min(255.0) as u8;
    }

    /// Filled anti-aliased circle using SDF coverage.
    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 3], alpha: f32) {
        if r <= 0.0 || alpha <= 0.0 {
            return;
        }
        let x0 = (cx - r - 1.0).floor().max(0.0) as i32;
        let y0 = (cy - r - 1.0).floor().max(0.0) as i32;
        let x1 = ((cx + r + 1.0).ceil() as i32).min(self.w as i32);
        let y1 = ((cy + r + 1.0).ceil() as i32).min(self.h as i32);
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

    /// Glowing live indicator dot: soft 2.2x outer halo at 0.24 * alpha plus crisp core circle.
    pub fn glow_dot(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 3], alpha: f32) {
        if r <= 0.0 || alpha <= 0.0 {
            return;
        }
        self.fill_circle(cx, cy, r * 2.2, col, alpha * 0.24);
        self.fill_circle(cx, cy, r, col, alpha);
    }

    /// Crisp 1-pixel horizontal hairline divider.
    pub fn hline(&mut self, x: f32, y: f32, w: f32, col: [u8; 3], alpha: f32) {
        if w <= 0.0 || alpha <= 0.0 {
            return;
        }
        self.rect(x, y, w, (1.0 * self.k).max(1.0).min(1.5), col, alpha);
    }

    /// Filled rounded rectangle with vertical gradient and optional hairline border.
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_card(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        top_col: [u8; 3],
        bot_col: [u8; 3],
        alpha: f32,
        border_col: Option<[u8; 3]>,
        border_alpha: f32,
        border_w: f32,
    ) {
        let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
        let x0 = (x.floor() as i32 - 1).max(0);
        let y0 = (y.floor() as i32 - 1).max(0);
        let x1 = ((x + w).ceil() as i32 + 1).min(self.w as i32);
        let y1 = ((y + h).ceil() as i32 + 1).min(self.h as i32);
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
                    self.put(px, py, fill, alpha * fill_cov);
                    if let Some(bc) = border_col {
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

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [u8; 3], alpha: f32) {
        let x0 = x.floor() as i32;
        let y0 = y.floor() as i32;
        let x1 = (x + w).ceil() as i32;
        let y1 = (y + h).ceil() as i32;
        for py in y0.max(0)..y1.min(self.h as i32) {
            let cy = ((y + h).min(py as f32 + 1.0) - y.max(py as f32)).clamp(0.0, 1.0);
            for px in x0.max(0)..x1.min(self.w as i32) {
                let cx = ((x + w).min(px as f32 + 1.0) - x.max(px as f32)).clamp(0.0, 1.0);
                self.put(px, py, color, alpha * cx * cy);
            }
        }
    }

    /// Antialiased line segment with thickness `t`.
    pub fn line(&mut self, (ax, ay): (f32, f32), (bx, by): (f32, f32), t: f32, color: [u8; 3], alpha: f32) {
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let r = t * 0.5;
        let x0 = (ax.min(bx) - r - 1.0).floor() as i32;
        let y0 = (ay.min(by) - r - 1.0).floor() as i32;
        let x1 = (ax.max(bx) + r + 1.0).ceil() as i32;
        let y1 = (ay.max(by) + r + 1.0).ceil() as i32;
        for py in y0.max(0)..y1.min(self.h as i32) {
            for px in x0.max(0)..x1.min(self.w as i32) {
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

    /// Measures `text` width in pixels at `(size, weight)` using the UI face.
    #[allow(dead_code)]
    pub fn measure(&self, size: f32, weight: i32, text: &str) -> f32 {
        let face = if weight >= 600 { Face::Names } else { self.face };
        self.measure_face(face, size, weight, text)
    }

    /// Measures `text` width in pixels using [`Face::Mono`].
    pub fn measure_mono(&self, size: f32, weight: i32, text: &str) -> f32 {
        self.measure_face(Face::Mono, size, weight, text)
    }

    pub(crate) fn measure_face(&self, face: Face, size: f32, weight: i32, text: &str) -> f32 {
        self.measure_metrics(face, size, weight, text).0
    }

    /// Measures `(width, height, ascent)` in pixels for `text` rendered with `(face, size, weight)`.
    pub(crate) fn measure_metrics(&self, face: Face, size: f32, weight: i32, text: &str) -> (f32, f32, f32) {
        GDI.with(|g| {
            let mut g = g.borrow_mut();
            let g = g.get_or_insert_with(Gdi::new);
            g.choose(face);
            g.cached(size, weight, text)
                .map_or((0.0, 0.0, 0.0), |f| (f.0 as f32, f.1 as f32, f.2 as f32))
        })
    }

    /// Draws `text` with optional shadow halo; returns its pixel width.
    #[allow(clippy::too_many_arguments)]
    #[allow(dead_code)]
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { self.face };
        self.text_face(face, x, y, YAlign::Top, size, weight, color, alpha, align, text, true)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text_clean(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { self.face };
        self.text_face(face, x, y, YAlign::Top, size, weight, color, alpha, align, text, false)
    }

    /// Draws crisp tabular monospace text (`Cascadia Mono`, fallback `Consolas`).
    #[allow(clippy::too_many_arguments)]
    pub fn mono(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, y, YAlign::Top, size, weight, color, alpha, align, text, false)
    }

    /// Draws UI text aligned by its GDI typographic baseline (`baseline_y - tmAscent`).
    #[allow(clippy::too_many_arguments)]
    pub fn text_baseline(
        &mut self,
        x: f32,
        baseline_y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { self.face };
        self.text_face(face, x, baseline_y, YAlign::Baseline, size, weight, color, alpha, align, text, false)
    }

    /// Draws monospace text aligned by its GDI typographic baseline (`baseline_y - tmAscent`).
    #[allow(clippy::too_many_arguments)]
    pub fn mono_baseline(
        &mut self,
        x: f32,
        baseline_y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, baseline_y, YAlign::Baseline, size, weight, color, alpha, align, text, false)
    }

    /// Draws UI text vertically centered around `mid_y` (`mid_y - h * 0.5`).
    #[allow(clippy::too_many_arguments)]
    pub fn text_mid(
        &mut self,
        x: f32,
        mid_y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        let face = if weight >= 600 { Face::Names } else { self.face };
        self.text_face(face, x, mid_y, YAlign::Middle, size, weight, color, alpha, align, text, false)
    }

    /// Draws monospace text vertically centered around `mid_y` (`mid_y - h * 0.5`).
    #[allow(clippy::too_many_arguments)]
    pub fn mono_mid(
        &mut self,
        x: f32,
        mid_y: f32,
        size: f32,
        weight: i32,
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
    ) -> f32 {
        self.text_face(Face::Mono, x, mid_y, YAlign::Middle, size, weight, color, alpha, align, text, false)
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
        color: [u8; 3],
        alpha: f32,
        align: Align,
        text: &str,
        halo: bool,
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
            YAlign::Middle => y - h as f32 * 0.5,
        }
        .round() as i32;
        if halo {
            let off = (size / 16.0).round().max(1.0) as i32;
            for (dx, dy, a) in [(off, off, 0.55 * alpha), (0, off, 0.35 * alpha)] {
                for yy in 0..h {
                    for xx in 0..w {
                        let m = mask[(yy * w + xx) as usize];
                        if m > 0 {
                            self.put(x0 + xx as i32 + dx, y0 + yy as i32 + dy, [0, 0, 0], a * f32::from(m) / 255.0);
                        }
                    }
                }
            }
        }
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

    /// Converts premultiplied RGBA bytes into straight-alpha `[u8; 4]` pixels for `overlay::blend` / `glass`.
    pub fn into_straight(self) -> (u32, u32, Vec<[u8; 4]>) {
        let pixels = self
            .px
            .chunks_exact(4)
            .map(|p| {
                let a = p[3];
                if a == 0 {
                    [0, 0, 0, 0]
                } else {
                    let un = |c: u8| ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
                    [un(p[0]), un(p[1]), un(p[2]), a]
                }
            })
            .collect();
        (self.w, self.h, pixels)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum YAlign {
    Top,
    Baseline,
    Middle,
}

#[inline]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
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

struct Gdi {
    dc: windows_sys::Win32::Graphics::Gdi::HDC,
    bits: *mut u8,
    bitmap: windows_sys::Win32::Graphics::Gdi::HBITMAP,
    bw: u32,
    bh: u32,
    fonts: Vec<((Face, &'static str, u32, i32), windows_sys::Win32::Graphics::Gdi::HFONT)>,
    face: Face,
    resolved: std::collections::HashMap<Face, &'static str>,
    cache: std::collections::HashMap<(Face, u32, i32, String), std::rc::Rc<(u32, u32, u32, Vec<u8>)>>,
}

impl Drop for Gdi {
    fn drop(&mut self) {
        use windows_sys::Win32::Graphics::Gdi::{DeleteDC, DeleteObject};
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
                resolved: std::collections::HashMap::new(),
                cache: std::collections::HashMap::new(),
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
        let key = (self.face, family, size.round() as u32, weight);
        let font = match self.fonts.iter().find(|f| f.0 == key) {
            Some(f) => f.1,
            None => {
                let wide_face: Vec<u16> = family.encode_utf16().chain([0]).collect();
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

    fn cached(&mut self, size: f32, weight: i32, text: &str) -> Option<std::rc::Rc<(u32, u32, u32, Vec<u8>)>> {
        let key = (self.face, (size * 4.0).round() as u32, weight, text.to_owned());
        if let Some(found) = self.cache.get(&key) {
            return Some(found.clone());
        }
        if self.cache.len() > 2500 {
            self.cache.clear();
        }
        let made = std::rc::Rc::new(self.draw(size, weight, text)?);
        self.cache.insert(key, made.clone());
        Some(made)
    }

    fn draw(&mut self, size: f32, weight: i32, text: &str) -> Option<(u32, u32, u32, Vec<u8>)> {
        use windows_sys::Win32::Graphics::Gdi::*;
        if self.dc.is_null() || self.bits.is_null() || text.is_empty() {
            return None;
        }
        let times = self.times(size);
        self.font(size.round() * times as f32, weight);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = windows_sys::Win32::Foundation::SIZE::default();
        let mut tm: TEXTMETRICW = unsafe { std::mem::zeroed() };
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
