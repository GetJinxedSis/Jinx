//! What Darner's stats panel (F3, `dstats.rs`) is drawn with, as in Darner (its
//! `host/font.rs`): a canvas of Windows' own text drawing (GDI, anti-aliased:
//! Segoe UI for headings, Consolas where columns must line up), each text with a drop shadow,
//! its pixels given to the overlay as RGBA (`super::Painter`), which blends them over the
//! picture in the swap chain's format. Also the measures every box is
//! scaled by, the colours they share, and the old 5x7 dot letters ([`glyph`]), which still
//! say which characters a save's name is shown with.

// Darner's settings menu (F1) draws with the rest of these (its port is the next milestone).
#![allow(dead_code)]

use std::ffi::c_void;
use std::sync::OnceLock;

/// A colour (sRGB, 0 to 255 each).
pub(in crate::panels) type Rgb = (u8, u8, u8);

/// The faces: the rows and numbers that line up.
pub(in crate::panels) const MONO: &str = "Consolas";
/// Modern Carbon monospace face for numeric readouts, FPS badges, and keycaps.
pub(in crate::panels) const CARBON_MONO: &str = "Cascadia Mono";
const CJK: &str = "Microsoft YaHei UI";
/// The settings menu's face (Windows' own; GDI falls back to Segoe UI / Tahoma where missing).
pub(in crate::panels) const UI: &str = "Segoe UI Variable Text";
/// Display face for Carbon headers and hero badges.
pub(in crate::panels) const UI_DISPLAY: &str = "Segoe UI Variable Display";

/// Dynamic Jinx Carbon palette resolved live from [`crate::panels::theme::current()`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::panels) struct CarbonColors {
    pub(in crate::panels) bg_void: Rgb,
    pub(in crate::panels) bg_top: Rgb,
    pub(in crate::panels) bg_bot: Rgb,
    pub(in crate::panels) rail_bg: Rgb,
    pub(in crate::panels) surface: Rgb,
    pub(in crate::panels) elevated: Rgb,
    pub(in crate::panels) well: Rgb,
    pub(in crate::panels) border: Rgb,
    pub(in crate::panels) border_strong: Rgb,
    pub(in crate::panels) text: Rgb,
    pub(in crate::panels) text_sec: Rgb,
    pub(in crate::panels) muted: Rgb,
    pub(in crate::panels) ink: Rgb,
    pub(in crate::panels) accent: Rgb,
    pub(in crate::panels) accent_hi: Rgb,
    pub(in crate::panels) accent_dim: Rgb,
    pub(in crate::panels) cta_ink: Rgb,
    pub(in crate::panels) ok: Rgb,
    pub(in crate::panels) warn: Rgb,
    pub(in crate::panels) danger: Rgb,
    pub(in crate::panels) shadow: Rgb,
    pub(in crate::panels) white: Rgb,
}

/// Returns the active Jinx Carbon theme colors as `(r, g, b)` tuples.
pub(in crate::panels) fn carbon() -> CarbonColors {
    use crate::panels::theme as pt;
    let active = pt::active();
    let pal = active.palette();
    let rgb = |c: [u8; 3]| (c[0], c[1], c[2]);
    let cta_ink = match active {
        pt::UiTheme::ObsidianIce => (6, 19, 28),
        pt::UiTheme::ViceCrimson => (255, 245, 247),
        pt::UiTheme::TacticalAmber => (9, 9, 11),
    };
    CarbonColors {
        bg_void: (8, 8, 10),
        bg_top: rgb(pal.bg_top),
        bg_bot: rgb(pal.bg_bot),
        rail_bg: (7, 7, 10),
        surface: rgb(pal.surface),
        elevated: rgb(pal.elevated),
        well: rgb(pal.well),
        border: rgb(pal.border),
        border_strong: (58, 58, 68),
        text: rgb(pal.text),
        text_sec: rgb(pal.text_sec),
        muted: rgb(pal.muted),
        ink: (9, 9, 11),
        accent: rgb(pal.accent),
        accent_hi: rgb(pal.accent_hi),
        accent_dim: rgb(pal.accent_dim),
        cta_ink,
        ok: rgb(pal.ok),
        warn: rgb(pal.warn),
        danger: rgb(pal.danger),
        shadow: (5, 5, 7),
        white: (255, 255, 255),
    }
}

/// The colours of every box.
pub(in crate::panels) mod theme {
    use super::Rgb;
    /// The box's background, its border, and the line between its parts (Jinx Carbon tokens).
    pub const BG: Rgb = (16, 16, 20);
    pub const BORDER: Rgb = (38, 38, 46);
    pub const DIVIDER: Rgb = (29, 29, 36);
    /// The bar behind the row picked, and behind a graph.
    pub const ROW_HI: Rgb = (24, 24, 31);
    pub const GRAPH_BG: Rgb = (12, 12, 16);
    /// The two accents: the bar on top runs from one to the other.
    pub const PINK: Rgb = (56, 189, 248);
    pub const CYAN: Rgb = (125, 211, 252);
    /// On and live; changed and notes; warnings.
    pub const MINT: Rgb = (52, 211, 153);
    pub const AMBER: Rgb = (251, 191, 36);
    pub const CORAL: Rgb = (251, 113, 133);
    /// Text, a label beside a value, and what matters less (hints, off, the link).
    pub const TEXT: Rgb = (244, 244, 246);
    pub const LABEL: Rgb = (161, 161, 170);
    pub const MUTED: Rgb = (113, 113, 122);
    /// The shadow under every text.
    pub const SHADOW: Rgb = (5, 5, 7);
    /// White, laid over at a part (the settings menu's action bar: its pills' outline, the
    /// focus' fill, a menu's border and dividers).
    pub const WHITE: Rgb = (255, 255, 255);
    /// The ground of a menu opened from the settings menu's action bar.
    pub const MENU_BG: Rgb = (21, 21, 26);
}

/// The scale of every box in percent for a picture `height` lines high: 100 at about 920
/// lines, never under 95 nor over 275. `over` (`DARNER_UI_PCT`, 50 or more) replaces it.
pub(in crate::panels) fn scale_for(height: u32, over: Option<u32>) -> u32 {
    over.filter(|&pct| pct >= 50).map_or_else(|| (height * 117 / 1080).clamp(95, 275), |pct| pct.min(400))
}

/// [`scale_for`] with `DARNER_UI_PCT` as it was at the start.
pub(in crate::panels) fn ui_scale(height: u32) -> u32 {
    static OVER: OnceLock<Option<u32>> = OnceLock::new();
    scale_for(height, *OVER.get_or_init(|| jinx_native_core::switch::env_var("DARNER_UI_PCT").ok().and_then(|v| v.trim().parse().ok())))
}

/// `base` pixels (at 100%) at `pct` percent.
pub(in crate::panels) const fn s(base: u32, pct: u32) -> u32 {
    (base * pct + 50) / 100
}

/// The height of a text of `base` pixels (at 100%) at `pct` percent: never under the
/// smallest that still reads.
pub(in crate::panels) const fn text_px(base: u32, pct: u32) -> u32 {
    let px = s(base, pct);
    if px < SMALLEST { SMALLEST } else { px }
}

/// The scale a box's measures are taken at for `pct` percent. Under [`LEAST_LAYOUT`] the
/// text is not made smaller with the scale (it would not read), so its room is not either.
pub(in crate::panels) const fn layout_scale(pct: u32) -> u32 {
    if pct < LEAST_LAYOUT { LEAST_LAYOUT } else { pct }
}

const LEAST_LAYOUT: u32 = 73;

/// How thick a border or a dividing line is at `pct` percent.
pub(in crate::panels) const fn border(pct: u32) -> u32 {
    if pct < 200 { 1 } else { pct / 100 }
}

/// How far a text's shadow lies from it at `pct` percent.
pub(in crate::panels) const fn shadow(pct: u32) -> i32 {
    if pct < 220 { 1 } else { (pct / 110) as i32 }
}

#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    size_image: u32,
    x_pels_per_meter: i32,
    y_pels_per_meter: i32,
    clr_used: u32,
    clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    header: BitmapInfoHeader,
    colors: [u32; 1],
}

#[repr(C)]
struct GdiSize {
    cx: i32,
    cy: i32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn CreateDIBSection(hdc: *mut c_void, info: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: *mut c_void, offset: u32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        out_precision: u32,
        clip_precision: u32,
        quality: u32,
        pitch_and_family: u32,
        face: *const u16,
    ) -> *mut c_void;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn TextOutW(hdc: *mut c_void, x: i32, y: i32, text: *const u16, count: i32) -> i32;
    fn GetTextExtentPoint32W(hdc: *mut c_void, text: *const u16, count: i32, size: *mut GdiSize) -> i32;
    fn GetTextExtentExPointW(hdc: *mut c_void, text: *const u16, count: i32, room: i32, fit: *mut i32, widths: *mut i32, size: *mut GdiSize) -> i32;
    fn GetTextFaceW(hdc: *mut c_void, count: i32, face: *mut u16) -> i32;
    fn GdiFlush() -> i32;
}

const TRANSPARENT: i32 = 1;
const ANTIALIASED_QUALITY: u32 = 4;
const FW_NORMAL: i32 = 400;
const FW_BOLD: i32 = 700;
/// The smallest text drawn, in pixels.
const SMALLEST: u32 = 8;

/// The host's name for the first of `families` it has. Wine has no Consolas,
/// Bahnschrift or Microsoft YaHei UI and draws another face in their place,
/// a proportional one for Consolas, so a face Wine has comes next in the list.
fn installed(families: &[&str]) -> (Vec<u16>, bool) {
    let wide = |name: &str| name.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // SAFETY: a device context and fonts of our own, each deleted after its
    // test; every name is a terminated string that outlives its call.
    let found = unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return (wide(families[0]), false);
        }
        let found = families.iter().copied().find(|family| {
            let asked = wide(family);
            let font = CreateFontW(-16, 0, 0, 0, FW_NORMAL, 0, 0, 0, 1, 0, 0, 0, 0, asked.as_ptr());
            if font.is_null() {
                return false;
            }
            let old = SelectObject(dc, font);
            if old.is_null() {
                DeleteObject(font);
                return false;
            }
            let mut got = [0u16; 64];
            let len = GetTextFaceW(dc, got.len() as i32, got.as_mut_ptr());
            SelectObject(dc, old);
            DeleteObject(font);
            let len = usize::try_from(len).unwrap_or(0).min(got.len());
            let got = String::from_utf16_lossy(&got[..len]);
            got.trim_end_matches('\0').eq_ignore_ascii_case(family)
        });
        DeleteDC(dc);
        found
    };
    let stand_in = found.is_some_and(|family| family != families[0]);
    (wide(found.unwrap_or(families[0])), stand_in)
}

/// The face drawn for `name` on this host ([`installed`]), looked up once,
/// and whether it stands in for the one asked for.
fn host_face(name: &'static str) -> &'static (Vec<u16>, bool) {
    static MONO_FACE: OnceLock<(Vec<u16>, bool)> = OnceLock::new();
    static CARBON_MONO_FACE: OnceLock<(Vec<u16>, bool)> = OnceLock::new();
    static UI_FACE: OnceLock<(Vec<u16>, bool)> = OnceLock::new();
    static UI_DISPLAY_FACE: OnceLock<(Vec<u16>, bool)> = OnceLock::new();
    static CJK_FACE: OnceLock<(Vec<u16>, bool)> = OnceLock::new();
    match name {
        CJK => CJK_FACE.get_or_init(|| installed(&[CJK, "Microsoft YaHei"])),
        UI => UI_FACE.get_or_init(|| installed(&[UI, "Segoe UI", "Tahoma"])),
        UI_DISPLAY => UI_DISPLAY_FACE.get_or_init(|| installed(&[UI_DISPLAY, UI, "Segoe UI", "Tahoma"])),
        CARBON_MONO => CARBON_MONO_FACE.get_or_init(|| installed(&[CARBON_MONO, MONO, "Courier New", "Lucida Console"])),
        _ => MONO_FACE.get_or_init(|| installed(&[MONO, "Courier New", "Lucida Console"])),
    }
}

/// Consolas' advance, 1126 of its 2048 units an em: a monospaced face standing
/// in for it is drawn this wide, so the columns the boxes were sized for stay.
fn consolas_advance(px: u32) -> i32 {
    ((px * 1126 + 1024) / 2048) as i32
}

/// The width to ask GDI for so that the stand-in for Consolas advances as far
/// as Consolas does. GDI takes the asked width as an average and Wine makes
/// bold one pixel wider, so the width is measured once and corrected.
fn stand_in_width(name: &[u16], px: u32, bold: bool) -> i32 {
    static WIDTHS: std::sync::Mutex<Vec<(u32, bool, i32)>> = std::sync::Mutex::new(Vec::new());
    let mut widths = WIDTHS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(&(_, _, width)) = widths.iter().find(|w| (w.0, w.1) == (px, bold)) {
        return width;
    }
    let want = consolas_advance(px);
    let weight = if bold { FW_BOLD } else { FW_NORMAL };
    // SAFETY: a device context and a font of our own, deleted before returning;
    // `name` is a terminated string that outlives the call.
    let got = unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let font = CreateFontW(-(px as i32), want, 0, 0, weight, 0, 0, 0, 0, 0, 0, ANTIALIASED_QUALITY, 0, name.as_ptr());
        let mut size = GdiSize { cx: want, cy: 0 };
        if !dc.is_null() && !font.is_null() {
            let old = SelectObject(dc, font);
            let zero = [u16::from(b'0'), 0];
            GetTextExtentPoint32W(dc, zero.as_ptr(), 1, &mut size);
            SelectObject(dc, old);
        }
        if !font.is_null() {
            DeleteObject(font);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        size.cx
    };
    let width = (2 * want - got).max(1);
    widths.push((px, bold, width));
    width
}

fn colorref((r, g, b): Rgb) -> u32 {
    u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16)
}

/// A text as it is drawn: its face, its height in pixels, and whether it is bold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::panels) struct Face {
    pub(in crate::panels) name: &'static str,
    pub(in crate::panels) px: u32,
    pub(in crate::panels) bold: bool,
}

impl Face {
    pub(in crate::panels) const fn mono(px: u32, bold: bool) -> Face {
        Face { name: MONO, px, bold }
    }

    pub(in crate::panels) const fn carbon_mono(px: u32, bold: bool) -> Face {
        Face { name: CARBON_MONO, px, bold }
    }

    pub(in crate::panels) const fn ui(px: u32, bold: bool) -> Face {
        Face { name: UI, px, bold }
    }

    pub(in crate::panels) const fn ui_display(px: u32, bold: bool) -> Face {
        Face { name: UI_DISPLAY, px, bold }
    }

    fn for_text(self, text: &str) -> Face {
        if !text.is_ascii() && text.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)) {
            Face { name: CJK, ..self }
        } else {
            self
        }
    }
}

/// Vector icon kinds for the Carbon drawer chrome and vertical icon rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::panels) enum IconKind {
    Quick,
    Display,
    Effects,
    Light,
    Memory,
    Frames,
    Screen,
    Hud,
    Input,
    Audio,
    Tools,
    Advanced,
    Search,
    Eye,
    Close,
    ChevronDown,
    ChevronUp,
}

/// Maps a localized or English tab name to its Carbon vector icon and concise micro-label.
pub(in crate::panels) fn tab_icon_meta(tab_name: &str) -> (IconKind, &'static str) {
    let lower = tab_name.trim().to_ascii_lowercase();
    if lower.contains("quick") || lower.contains("home") {
        (IconKind::Quick, "Quick")
    } else if lower.contains("effect") || lower.contains("post") {
        (IconKind::Effects, "FX")
    } else if lower.contains("light") || lower.contains("shadow") || lower.contains("water") {
        (IconKind::Light, "Light")
    } else if lower.contains("mem") || lower.contains("vram") || lower.contains("texture") {
        (IconKind::Memory, "VRAM")
    } else if lower.contains("frame") || lower.contains("dlss") || lower.contains("upscal") {
        (IconKind::Frames, "Frames")
    } else if lower.contains("stat") || lower.contains("hud") || lower.contains("perf") || lower.contains("overlay") {
        (IconKind::Hud, "HUD")
    } else if lower.contains("control") || lower.contains("input") || lower.contains("pad") || lower.contains("key") {
        (IconKind::Input, "Input")
    } else if lower.contains("audio") || lower.contains("sound") {
        (IconKind::Audio, "Audio")
    } else if lower.contains("tool") || lower.contains("file") || lower.contains("folder") {
        (IconKind::Tools, "Tools")
    } else if lower.contains("adv") || lower.contains("engine") || lower.contains("pro") {
        (IconKind::Advanced, "Adv")
    } else if lower.contains("display") || lower.contains("interface") || lower.contains("info") || lower.contains("screen") {
        (IconKind::Screen, "Screen")
    } else if lower.contains("picture") || lower.contains("graphic") || lower.contains("visual") {
        (IconKind::Display, "Visual")
    } else {
        (IconKind::Advanced, "Menu")
    }
}

/// Short overlay strings fit on the stack; longer strings use one allocation.
fn with_text_utf16<R>(text: &str, use_text: impl FnOnce(&[u16]) -> R) -> R {
    let mut short = [0u16; 128];
    if text.len() >= short.len() {
        let mut long = Vec::with_capacity(text.len() + 1);
        long.extend(text.encode_utf16().chain(Some(0)));
        return use_text(&long);
    }
    let mut count = 0;
    for unit in text.encode_utf16() {
        short[count] = unit;
        count += 1;
    }
    use_text(&short[..=count])
}

/// `a` running into `b` by `t` (0 to 1).
pub(in crate::panels) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0)).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// `colour` laid over the pixel `px` (blue, green, red, unused) by `alpha`.
fn over(px: &mut [u8], colour: Rgb, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let m = |old: u8, new: u8| (f32::from(old) + (f32::from(new) - f32::from(old)) * a).round() as u8;
    px[0] = m(px[0], colour.2);
    px[1] = m(px[1], colour.1);
    px[2] = m(px[2], colour.0);
    px[3] = 0xFF;
}

/// A picture in memory that GDI draws into: 32 bits a pixel (blue, green, red, unused), the
/// top row first.
pub(in crate::panels) struct Canvas {
    hdc: *mut c_void,
    bitmap: *mut c_void,
    old_bitmap: *mut c_void,
    bits: *mut u8,
    /// The fonts made for this picture, each once ([`Canvas::with_face`]).
    fonts: Vec<(Face, *mut c_void)>,
    pub(in crate::panels) width: u32,
    pub(in crate::panels) height: u32,
}

impl Canvas {
    pub(in crate::panels) fn new(width: u32, height: u32) -> Option<Canvas> {
        if width == 0 || height == 0 {
            return None;
        }
        // SAFETY: a device context and a bitmap of our own, freed in `drop`; the bitmap's
        // memory is `width * height * 4` bytes for as long as the bitmap lives.
        unsafe {
            let hdc = CreateCompatibleDC(std::ptr::null_mut());
            if hdc.is_null() {
                return None;
            }
            let info = BitmapInfo {
                header: BitmapInfoHeader {
                    size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    width: width as i32,
                    // Negative: the top row first.
                    height: -(height as i32),
                    planes: 1,
                    bit_count: 32,
                    compression: 0,
                    size_image: 0,
                    x_pels_per_meter: 0,
                    y_pels_per_meter: 0,
                    clr_used: 0,
                    clr_important: 0,
                },
                colors: [0],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(hdc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(hdc);
                return None;
            }
            let old_bitmap = SelectObject(hdc, bitmap);
            SetBkMode(hdc, TRANSPARENT);
            Some(Canvas { hdc, bitmap, old_bitmap, bits: bits.cast::<u8>(), fonts: Vec::new(), width, height })
        }
    }

    /// Its texels: blue, green, red, and one that says nothing.
    pub(in crate::panels) fn pixels(&self) -> &[u8] {
        // SAFETY: the bitmap's memory (`new`); GDI has finished what it was asked to draw.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts(self.bits, self.width as usize * self.height as usize * 4)
        }
    }

    fn pixels_mut(&mut self) -> &mut [u8] {
        // SAFETY: as `pixels`, and ours alone.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, self.width as usize * self.height as usize * 4)
        }
    }

    pub(in crate::panels) fn clear(&mut self, (r, g, b): Rgb) {
        let px = [b, g, r, 0xFF];
        for chunk in self.pixels_mut().chunks_exact_mut(4) {
            chunk.copy_from_slice(&px);
        }
    }

    /// Fills the pixels from `(x0, y0)` to before `(x1, y1)`, as far as they lie in the picture.
    pub(in crate::panels) fn fill_rect(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, (r, g, b): Rgb) {
        let (x0, x1) = (x0.min(self.width), x1.min(self.width));
        let (y0, y1) = (y0.min(self.height), y1.min(self.height));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let px = [b, g, r, 0xFF];
        let buf = self.pixels_mut();
        for y in y0..y1 {
            let row = y as usize * w * 4;
            for chunk in buf[row + x0 as usize * 4..row + x1 as usize * 4].chunks_exact_mut(4) {
                chunk.copy_from_slice(&px);
            }
        }
    }

    /// A translucent filled rectangle blended over the canvas (0.0..=1.0 alpha).
    pub(in crate::panels) fn fill_alpha_rect(&mut self, x0: u32, y0: u32, x1: u32, y1: u32, col: Rgb, alpha: f32) {
        let (x0, x1) = (x0.min(self.width), x1.min(self.width));
        let (y0, y1) = (y0.min(self.height), y1.min(self.height));
        if x0 >= x1 || y0 >= y1 || alpha <= 0.0 {
            return;
        }
        let w = self.width as usize;
        let a = alpha.clamp(0.0, 1.0);
        let buf = self.pixels_mut();
        for y in y0..y1 {
            let row = y as usize * w * 4;
            for chunk in buf[row + x0 as usize * 4..row + x1 as usize * 4].chunks_exact_mut(4) {
                over(chunk, col, a);
            }
        }
    }

    /// A rounded rectangle supporting translucent glass alpha (0.0..=1.0).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::panels) fn round_rect_alpha(&mut self, rect: (f32, f32, f32, f32), radius: f32, left: Rgb, right: Rgb, alpha: f32, line: Option<f32>) {
        self.round_rect(rect, radius, left, right, alpha, line);
    }

    /// Anti-aliased line segment drawn via SDF distance.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::panels) fn draw_line_aa(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: Rgb, alpha: f32) {
        let (w, h) = (self.width as i32, self.height as i32);
        let pad = width * 0.5 + 1.5;
        let min_x = ((x0.min(x1) - pad).floor() as i32).max(0);
        let max_x = ((x0.max(x1) + pad).ceil() as i32).min(w);
        let min_y = ((y0.min(y1) - pad).floor() as i32).max(0);
        let max_y = ((y0.max(y1) + pad).ceil() as i32).min(h);
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len_sq = dx * dx + dy * dy;
        let hw = width * 0.5;
        let buf = self.pixels_mut();
        for py in min_y..max_y {
            for px in min_x..max_x {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let t = if len_sq > 1e-4 { (((fx - x0) * dx + (fy - y0) * dy) / len_sq).clamp(0.0, 1.0) } else { 0.0 };
                let dist = ((fx - (x0 + t * dx)).powi(2) + (fy - (y0 + t * dy)).powi(2)).sqrt();
                let cover = (hw + 0.5 - dist).clamp(0.0, 1.0);
                if cover > 0.0 {
                    let at = (py * w + px) as usize * 4;
                    over(&mut buf[at..at + 4], col, cover * alpha);
                }
            }
        }
    }

    /// Anti-aliased circle or ring drawn via SDF distance.
    pub(in crate::panels) fn draw_circle_aa(&mut self, cx: f32, cy: f32, r: f32, col: Rgb, alpha: f32, line: Option<f32>) {
        let (w, h) = (self.width as i32, self.height as i32);
        let pad = r + line.unwrap_or(0.0) + 1.5;
        let min_x = ((cx - pad).floor() as i32).max(0);
        let max_x = ((cx + pad).ceil() as i32).min(w);
        let min_y = ((cy - pad).floor() as i32).max(0);
        let max_y = ((cy + pad).ceil() as i32).min(h);
        let buf = self.pixels_mut();
        for py in min_y..max_y {
            for px in min_x..max_x {
                let dist = ((px as f32 + 0.5 - cx).powi(2) + (py as f32 + 0.5 - cy).powi(2)).sqrt();
                let cover = match line {
                    None => (r + 0.5 - dist).clamp(0.0, 1.0),
                    Some(lw) => (lw * 0.5 + 0.5 - (dist - r).abs()).clamp(0.0, 1.0),
                };
                if cover > 0.0 {
                    let at = (py * w + px) as usize * 4;
                    over(&mut buf[at..at + 4], col, cover * alpha);
                }
            }
        }
    }

    /// True Jinx Carbon rounded pill toggle switch with sliding white/ink knob.
    pub(in crate::panels) fn pill_switch(&mut self, rect: (f32, f32, f32, f32), on: bool, active: bool, pal: &CarbonColors) {
        let (x0, y0, x1, y1) = rect;
        let h = (y1 - y0).max(8.0);
        let r = h * 0.5;
        let track = if on { pal.accent } else { pal.well };
        self.round_rect(rect, r, track, track, 1.0, None);
        let stroke = if on {
            if active { pal.accent_hi } else { pal.accent }
        } else if active {
            pal.border_strong
        } else {
            pal.border
        };
        self.round_rect(rect, r, stroke, stroke, 0.95, Some(1.0));
        let pad = (h * 0.16).max(2.0);
        let knob = (h - 2.0 * pad).max(4.0);
        let kx0 = if on { x1 - pad - knob } else { x0 + pad };
        let ky0 = y0 + pad;
        let knob_col = if on { pal.cta_ink } else if active { pal.text } else { pal.text_sec };
        self.round_rect((kx0, ky0, kx0 + knob, ky0 + knob), knob * 0.5, knob_col, knob_col, 1.0, None);
    }

    /// Recessed Carbon segmented bar with monochrome alabaster active pill (`#F4F4F6` + `#09090B` ink).
    /// Returns the pixel rectangles of each segment.
    pub(in crate::panels) fn segmented_bar(
        &mut self,
        rect: (f32, f32, f32, f32),
        labels: &[&str],
        active_idx: Option<usize>,
        face: Face,
        pal: &CarbonColors,
    ) -> Vec<(f32, f32, f32, f32)> {
        let (x0, y0, x1, y1) = rect;
        let n = labels.len();
        if n == 0 {
            return Vec::new();
        }
        let h = (y1 - y0).max(12.0);
        self.round_rect(rect, (h * 0.28).min(6.0), pal.well, pal.well, 0.96, None);
        self.round_rect(rect, (h * 0.28).min(6.0), pal.border, pal.border, 0.95, Some(1.0));
        let pad = 2.0;
        let inner_w = (x1 - x0 - pad * 2.0).max(1.0);
        let seg_w = inner_w / n as f32;
        let mid_y = ((y0 + y1) * 0.5).round() as i32;
        let mut out = Vec::with_capacity(n);
        for (i, label) in labels.iter().enumerate() {
            let sx0 = x0 + pad + i as f32 * seg_w;
            let sx1 = if i + 1 == n { x1 - pad } else { sx0 + seg_w };
            let sy0 = y0 + pad;
            let sy1 = y1 - pad;
            let is_on = active_idx == Some(i);
            if is_on {
                self.round_rect((sx0, sy0, sx1, sy1), ((sy1 - sy0) * 0.26).min(4.5), pal.text, pal.text, 0.98, None);
            }
            let fit = self.fitted(label, face, ((sx1 - sx0) - 6.0).max(8.0) as i32);
            let tw = self.text_width(fit, face);
            let tx = (((sx0 + sx1) * 0.5).round() as i32) - tw / 2;
            self.text_mid(tx, mid_y, fit, face, if is_on { pal.ink } else { pal.text_sec }, false);
            out.push((sx0, sy0, sx1, sy1));
        }
        out
    }

    /// Sleek Carbon precision slider track with accent fill, crisp thumb, and monospace readout pill.
    /// Returns the track rect `(tx0, ty0, tx1, ty1)`.
    pub(in crate::panels) fn slider_bar(
        &mut self,
        rect: (f32, f32, f32, f32),
        frac: f32,
        value_text: &str,
        focused: bool,
        face: Face,
        pal: &CarbonColors,
    ) -> (f32, f32, f32, f32) {
        let (x0, y0, x1, y1) = rect;
        let mid_y = (y0 + y1) * 0.5;
        let pill_w = (self.text_width(value_text, face) as f32 + 12.0).max(38.0).min((x1 - x0) * 0.52);
        let px0 = x1 - pill_w;
        let ph = ((y1 - y0) * 0.78).max(16.0);
        let py0 = mid_y - ph * 0.5;
        self.round_rect((px0, py0, x1, py0 + ph), 4.0, pal.well, pal.well, 0.95, None);
        let pbdr = if focused { pal.accent } else { pal.border };
        self.round_rect((px0, py0, x1, py0 + ph), 4.0, pbdr, pbdr, 0.9, Some(1.0));
        let fit = self.fitted(value_text, face, (pill_w - 6.0).max(6.0) as i32);
        let tw = self.text_width(fit, face);
        self.text_mid(
            ((px0 + x1) * 0.5).round() as i32 - tw / 2,
            mid_y.round() as i32,
            fit,
            face,
            if focused { pal.accent_hi } else { pal.text },
            false,
        );

        let tr_x0 = x0;
        let tr_x1 = (px0 - 10.0).max(tr_x0 + 24.0);
        let th = 4.0;
        let tr_y0 = mid_y - th * 0.5;
        self.round_rect((tr_x0, tr_y0, tr_x1, tr_y0 + th), th * 0.5, pal.well, pal.well, 1.0, None);
        self.round_rect((tr_x0, tr_y0, tr_x1, tr_y0 + th), th * 0.5, pal.border, pal.border, 0.85, Some(1.0));
        let f = frac.clamp(0.0, 1.0);
        let fx = tr_x0 + (tr_x1 - tr_x0) * f;
        if fx > tr_x0 + 1.0 {
            self.round_rect((tr_x0, tr_y0, fx, tr_y0 + th), th * 0.5, pal.accent_dim, pal.accent, 1.0, None);
        }
        let thumb_r = if focused { 6.0 } else { 5.0 };
        let tcx = fx.clamp(tr_x0 + thumb_r, tr_x1 - thumb_r);
        self.draw_circle_aa(tcx, mid_y, thumb_r, if focused { pal.text } else { pal.accent_hi }, 1.0, None);
        self.draw_circle_aa(tcx, mid_y, thumb_r, pal.bg_bot, 0.9, Some(1.2));
        (tr_x0, tr_y0 - 6.0, tr_x1, tr_y0 + th + 6.0)
    }

    /// Procedural crisp vector glyph for the vertical icon rail and drawer toolbar.
    pub(in crate::panels) fn rail_icon(&mut self, cx: f32, cy: f32, size: f32, kind: IconKind, col: Rgb, alpha: f32) {
        let r = size * 0.5;
        let lw = (size * 0.11).clamp(1.2, 2.0);
        match kind {
            IconKind::Quick => {
                // Sharp lightning bolt
                self.draw_line_aa(cx + r * 0.15, cy - r * 0.85, cx - r * 0.45, cy + r * 0.06, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.45, cy + r * 0.06, cx + r * 0.12, cy + r * 0.06, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.12, cy + r * 0.06, cx - r * 0.18, cy + r * 0.85, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.18, cy + r * 0.85, cx + r * 0.48, cy - r * 0.08, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.48, cy - r * 0.08, cx - r * 0.08, cy - r * 0.08, lw, col, alpha);
            }
            IconKind::Display | IconKind::Screen => {
                // Monitor outline + stand
                self.round_rect((cx - r * 0.88, cy - r * 0.65, cx + r * 0.88, cy + r * 0.42), (lw * 1.1).max(1.5), col, col, alpha, Some(lw));
                self.draw_line_aa(cx, cy + r * 0.42, cx, cy + r * 0.78, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.42, cy + r * 0.78, cx + r * 0.42, cy + r * 0.78, lw, col, alpha);
            }
            IconKind::Effects => {
                // 4-point sparkle star
                self.draw_line_aa(cx, cy - r * 0.85, cx, cy + r * 0.85, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.85, cy, cx + r * 0.85, cy, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.45, cy - r * 0.45, cx + r * 0.45, cy + r * 0.45, lw * 0.85, col, alpha * 0.85);
                self.draw_line_aa(cx + r * 0.45, cy - r * 0.45, cx - r * 0.45, cy + r * 0.45, lw * 0.85, col, alpha * 0.85);
            }
            IconKind::Light => {
                // Sun ring + short cardinal rays
                self.draw_circle_aa(cx, cy, r * 0.36, col, alpha, Some(lw));
                for (dx, dy) in [(0.0, -1.0), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
                    self.draw_line_aa(cx + dx * r * 0.62, cy + dy * r * 0.62, cx + dx * r * 0.88, cy + dy * r * 0.88, lw * 0.9, col, alpha);
                }
            }
            IconKind::Memory => {
                // Stacked memory layers
                for dy in [-0.48, 0.0, 0.48] {
                    self.draw_line_aa(cx - r * 0.75, cy + r * dy, cx + r * 0.75, cy + r * dy, lw * 1.15, col, alpha);
                }
                self.draw_circle_aa(cx - r * 0.38, cy - r * 0.48, lw * 0.7, col, alpha, None);
                self.draw_circle_aa(cx + r * 0.32, cy, lw * 0.7, col, alpha, None);
                self.draw_circle_aa(cx - r * 0.12, cy + r * 0.48, lw * 0.7, col, alpha, None);
            }
            IconKind::Frames => {
                // Dual forward chevrons (frame generation / upscaling)
                self.draw_line_aa(cx - r * 0.62, cy - r * 0.55, cx - r * 0.05, cy, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.05, cy, cx - r * 0.62, cy + r * 0.55, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.08, cy - r * 0.55, cx + r * 0.65, cy, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.65, cy, cx + r * 0.08, cy + r * 0.55, lw, col, alpha);
            }
            IconKind::Hud => {
                // Precision gauge / bars
                self.round_rect((cx - r * 0.78, cy + r * 0.10, cx - r * 0.36, cy + r * 0.75), 1.0, col, col, alpha, None);
                self.round_rect((cx - r * 0.21, cy - r * 0.72, cx + r * 0.21, cy + r * 0.75), 1.0, col, col, alpha, None);
                self.round_rect((cx + r * 0.36, cy - r * 0.28, cx + r * 0.78, cy + r * 0.75), 1.0, col, col, alpha, None);
            }
            IconKind::Input => {
                // Gamepad outline + d-pad + buttons
                self.round_rect((cx - r * 0.90, cy - r * 0.48, cx + r * 0.90, cy + r * 0.52), r * 0.38, col, col, alpha, Some(lw));
                self.draw_line_aa(cx - r * 0.58, cy + r * 0.02, cx - r * 0.22, cy + r * 0.02, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.40, cy - r * 0.16, cx - r * 0.40, cy + r * 0.20, lw, col, alpha);
                self.draw_circle_aa(cx + r * 0.44, cy - r * 0.08, lw * 0.85, col, alpha, None);
                self.draw_circle_aa(cx + r * 0.26, cy + r * 0.14, lw * 0.85, col, alpha, None);
            }
            IconKind::Audio => {
                // Speaker + wave
                self.draw_line_aa(cx - r * 0.75, cy - r * 0.24, cx - r * 0.35, cy - r * 0.24, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.75, cy + r * 0.24, cx - r * 0.35, cy + r * 0.24, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.75, cy - r * 0.24, cx - r * 0.75, cy + r * 0.24, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.35, cy - r * 0.24, cx + r * 0.12, cy - r * 0.65, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.35, cy + r * 0.24, cx + r * 0.12, cy + r * 0.65, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.12, cy - r * 0.65, cx + r * 0.12, cy + r * 0.65, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.48, cy - r * 0.32, cx + r * 0.60, cy, lw * 0.9, col, alpha);
                self.draw_line_aa(cx + r * 0.60, cy, cx + r * 0.48, cy + r * 0.32, lw * 0.9, col, alpha);
            }
            IconKind::Tools => {
                // Wrench diagonal
                self.draw_line_aa(cx - r * 0.60, cy + r * 0.60, cx + r * 0.38, cy - r * 0.38, lw * 1.25, col, alpha);
                self.draw_circle_aa(cx + r * 0.48, cy - r * 0.48, r * 0.28, col, alpha, Some(lw));
                self.draw_circle_aa(cx - r * 0.62, cy + r * 0.62, lw * 0.8, col, alpha, None);
            }
            IconKind::Advanced => {
                // Three precision sliders
                for (dy, kx) in [(-0.52, -0.28), (0.0, 0.32), (0.52, -0.10)] {
                    self.draw_line_aa(cx - r * 0.78, cy + r * dy, cx + r * 0.78, cy + r * dy, lw * 0.9, col, alpha * 0.8);
                    self.draw_circle_aa(cx + r * kx, cy + r * dy, lw * 1.15, col, alpha, None);
                }
            }
            IconKind::Search => {
                self.draw_circle_aa(cx - r * 0.16, cy - r * 0.16, r * 0.50, col, alpha, Some(lw));
                self.draw_line_aa(cx + r * 0.20, cy + r * 0.20, cx + r * 0.78, cy + r * 0.78, lw * 1.15, col, alpha);
            }
            IconKind::Eye => {
                self.draw_line_aa(cx - r * 0.85, cy, cx, cy - r * 0.52, lw, col, alpha);
                self.draw_line_aa(cx, cy - r * 0.52, cx + r * 0.85, cy, lw, col, alpha);
                self.draw_line_aa(cx - r * 0.85, cy, cx, cy + r * 0.52, lw, col, alpha);
                self.draw_line_aa(cx, cy + r * 0.52, cx + r * 0.85, cy, lw, col, alpha);
                self.draw_circle_aa(cx, cy, r * 0.22, col, alpha, None);
            }
            IconKind::Close => {
                self.draw_line_aa(cx - r * 0.55, cy - r * 0.55, cx + r * 0.55, cy + r * 0.55, lw, col, alpha);
                self.draw_line_aa(cx + r * 0.55, cy - r * 0.55, cx - r * 0.55, cy + r * 0.55, lw, col, alpha);
            }
            IconKind::ChevronDown => {
                self.draw_line_aa(cx - r * 0.55, cy - r * 0.22, cx, cy + r * 0.30, lw, col, alpha);
                self.draw_line_aa(cx, cy + r * 0.30, cx + r * 0.55, cy - r * 0.22, lw, col, alpha);
            }
            IconKind::ChevronUp => {
                self.draw_line_aa(cx - r * 0.55, cy + r * 0.22, cx, cy - r * 0.30, lw, col, alpha);
                self.draw_line_aa(cx, cy - r * 0.30, cx + r * 0.55, cy + r * 0.22, lw, col, alpha);
            }
        }
    }

    /// Exports RGBA pixels where Carbon glass backdrop pixels carry `glass_alpha` (~204 / 80%)
    /// so GPU Dual-Kawase blur shines through, while text, icons, pills, and borders stay solid.
    pub(in crate::panels) fn rgba_glass(&self, bg_top: Rgb, bg_bot: Rgb, rail_bg: Rgb, glass_alpha: u8) -> Vec<[u8; 4]> {
        let near = |a: u8, lo: u8, hi: u8| (lo.saturating_sub(3)..=hi.saturating_add(3)).contains(&a);
        let lo_r = bg_bot.0.min(bg_top.0);
        let hi_r = bg_bot.0.max(bg_top.0);
        let lo_g = bg_bot.1.min(bg_top.1);
        let hi_g = bg_bot.1.max(bg_top.1);
        let lo_b = bg_bot.2.min(bg_top.2);
        let hi_b = bg_bot.2.max(bg_top.2);
        let is_glass = |r: u8, g: u8, b: u8| {
            let main_bg = near(r, lo_r, hi_r) && near(g, lo_g, hi_g) && near(b, lo_b, hi_b);
            let rail = near(r, rail_bg.0, rail_bg.0) && near(g, rail_bg.1, rail_bg.1) && near(b, rail_bg.2, rail_bg.2);
            main_bg || rail
        };
        let rail_alpha = glass_alpha.saturating_add(16).min(242);
        self.pixels()
            .chunks_exact(4)
            .map(|s| {
                let (r, g, b) = (s[2], s[1], s[0]);
                let a = if glass_alpha >= 0xFF {
                    0xFF
                } else if near(r, rail_bg.0, rail_bg.0) && near(g, rail_bg.1, rail_bg.1) && near(b, rail_bg.2, rail_bg.2) {
                    rail_alpha
                } else if is_glass(r, g, b) {
                    glass_alpha
                } else {
                    0xFF
                };
                [r, g, b, a]
            })
            .collect()
    }

    /// A border `thickness` wide round the picture's first `height` rows.
    pub(in crate::panels) fn stroke_border(&mut self, thickness: u32, height: u32, col: Rgb) {
        let t = thickness.max(1);
        let (w, h) = (self.width, height.min(self.height));
        self.fill_rect(0, 0, w, t, col);
        self.fill_rect(0, h.saturating_sub(t), w, h, col);
        self.fill_rect(0, 0, t, h, col);
        self.fill_rect(w.saturating_sub(t), 0, w, h, col);
    }

    /// A bar `bar_h` high along the top of the first `width` columns, `left`'s colour
    /// running into `right`'s.
    pub(in crate::panels) fn top_gradient_bar(&mut self, width: u32, bar_h: u32, left: Rgb, right: Rgb) {
        let w = width.min(self.width);
        let span = w.saturating_sub(1).max(1) as f32;
        let mix = |a: u8, b: u8, t: f32| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        for x in 0..w {
            let t = x as f32 / span;
            self.fill_rect(x, 0, x + 1, bar_h, (mix(left.0, right.0, t), mix(left.1, right.1, t), mix(left.2, right.2, t)));
        }
    }

    /// The pixels from `x0` to `x1` and `y0` to `y1` (fractions of a pixel count, as far as
    /// they are covered), in a colour that runs from `left` to `right` across them and over
    /// what is there by `alpha_left` to `alpha_right`.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::panels) fn shade(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), left: Rgb, right: Rgb, alpha_left: f32, alpha_right: f32) {
        let (w, h) = (self.width as i32, self.height as i32);
        let span = (x1 - x0).max(1.0);
        let from = (x0.floor() as i32).max(0);
        // Each column's colour, and its alpha before the row's cover: the same in every row. (They
        // were worked out for each pixel: the box's ground alone is millions of them at 4K.)
        let columns: Vec<(Rgb, f32)> = (from..(x1.ceil() as i32).min(w))
            .map(|px| {
                let cover_x = ((px + 1) as f32).min(x1) - (px as f32).max(x0);
                let t = ((px as f32 + 0.5 - x0) / span).clamp(0.0, 1.0);
                (mix(left, right, t), (alpha_left + (alpha_right - alpha_left) * t) * cover_x.clamp(0.0, 1.0))
            })
            .collect();
        if columns.is_empty() {
            return;
        }
        // Where every pixel of a whole row is solid, the row's bytes, copied.
        let solid: Option<Vec<u8>> = columns
            .iter()
            .all(|&(_, alpha)| alpha >= 1.0)
            .then(|| columns.iter().flat_map(|&((r, g, b), _)| [b, g, r, 0xFF]).collect());
        let buf = self.pixels_mut();
        for py in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            let cover_y = (((py + 1) as f32).min(y1) - (py as f32).max(y0)).clamp(0.0, 1.0);
            let at = (py * w + from) as usize * 4;
            let row = &mut buf[at..at + columns.len() * 4];
            match &solid {
                Some(solid) if cover_y >= 1.0 => row.copy_from_slice(solid),
                _ => {
                    for (px, &(colour, alpha)) in row.chunks_exact_mut(4).zip(&columns) {
                        over(px, colour, alpha * cover_y);
                    }
                }
            }
        }
    }

    /// A rectangle with rounded corners of `radius` and smoothed edges, filled with a colour
    /// that runs from `left` to `right` across it (or only its outline, `line` wide), over
    /// what is there by `alpha`. In pixels.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::panels) fn round_rect(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), radius: f32, left: Rgb, right: Rgb, alpha: f32, line: Option<f32>) {
        let (w, h) = (self.width as i32, self.height as i32);
        let r = radius.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (hx, hy) = ((x1 - x0) / 2.0 - r, (y1 - y0) / 2.0 - r);
        let span = (x1 - x0).max(1.0);
        let buf = self.pixels_mut();
        for py in ((y0.floor() as i32) - 1).max(0)..((y1.ceil() as i32) + 1).min(h) {
            for px in ((x0.floor() as i32) - 1).max(0)..((x1.ceil() as i32) + 1).min(w) {
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                // How far outside the rounded rectangle the pixel's middle lies (negative: inside).
                let qx = (fx - cx).abs() - hx;
                let qy = (fy - cy).abs() - hy;
                let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
                let inside = (0.5 - outside).clamp(0.0, 1.0);
                let cover = match line {
                    None => inside,
                    Some(l) => inside * (0.5 + outside + l).clamp(0.0, 1.0),
                };
                if cover > 0.0 {
                    let t = ((fx - x0) / span).clamp(0.0, 1.0);
                    let at = (py * w + px) as usize * 4;
                    over(&mut buf[at..at + 4], mix(left, right, t), cover * alpha);
                }
            }
        }
    }

    /// How wide and how high `text` is in `face`, in pixels.
    pub(in crate::panels) fn text_size(&mut self, text: &str, face: Face) -> (i32, i32) {
        let utf16: Vec<u16> = if text.is_empty() { "Hg".encode_utf16().collect() } else { text.encode_utf16().collect() };
        // Measured in the face it is drawn in (Chinese text: a Chinese face).
        let size = self.with_face(face.for_text(text), |hdc| {
            let mut size = GdiSize { cx: 0, cy: 0 };
            // SAFETY: `utf16` holds the characters counted; room for the answer.
            unsafe { GetTextExtentPoint32W(hdc, utf16.as_ptr(), utf16.len() as i32, &mut size) };
            (size.cx, size.cy)
        });
        if text.is_empty() { (0, size.1) } else { size }
    }

    /// Draws `text` with its middle at height `mid`, its left edge (or, with `from_right`, its
    /// right edge) at `x`, without a shadow. How wide it is.
    pub(in crate::panels) fn text_mid(&mut self, x: i32, mid: i32, text: &str, face: Face, color: Rgb, from_right: bool) -> i32 {
        let (w, h) = self.text_size(text, face);
        let left = if from_right { x - w } else { x };
        self.text_from(left, mid - h / 2, text, face, color, 0, false);
        w
    }

    /// Runs `drawn` with `face` picked into the picture's device context.
    fn with_face<R>(&mut self, face: Face, drawn: impl FnOnce(*mut c_void) -> R) -> R {
        let font = self.font(face);
        // SAFETY: the picture's device context and a font of ours that lives as long as it does,
        // picked for the call; without a font the context's own draws.
        unsafe {
            let old = if font.is_null() { std::ptr::null_mut() } else { SelectObject(self.hdc, font) };
            let out = drawn(self.hdc);
            if !font.is_null() {
                SelectObject(self.hdc, old);
            }
            out
        }
    }

    /// `face`'s font, made at its first use in this picture: a menu has a hundred texts and more in
    /// a dozen faces, and a font was made and deleted for each. Null if Windows makes none.
    fn font(&mut self, face: Face) -> *mut c_void {
        if let Some(&(_, font)) = self.fonts.iter().find(|(f, _)| *f == face) {
            return font;
        }
        let (name, stand_in) = host_face(face.name);
        let charset = if face.name == CJK { 134 } else { 0 }; // GB2312_CHARSET
        let px = face.px.max(SMALLEST);
        let width = if *stand_in && face.name == MONO { stand_in_width(name, px, face.bold) } else { 0 };
        // SAFETY: `name` is a terminated string that outlives the call; the font is ours, deleted
        // with the picture.
        let font = unsafe {
            CreateFontW(
                -(px as i32),
                width,
                0,
                0,
                if face.bold { FW_BOLD } else { FW_NORMAL },
                0,
                0,
                0,
                charset,
                0,
                0,
                ANTIALIASED_QUALITY,
                0,
                name.as_ptr(),
            )
        };
        if !font.is_null() {
            self.fonts.push((face, font));
        }
        font
    }

    /// How wide `text` is in `face`, in pixels.
    pub(in crate::panels) fn text_width(&mut self, text: &str, face: Face) -> i32 {
        if text.is_empty() {
            return 0;
        }
        with_text_utf16(text, |utf16| self.with_face(face.for_text(text), |hdc| {
            let mut size = GdiSize { cx: 0, cy: 0 };
            // SAFETY: the count excludes the terminating NUL; size has room for the answer.
            unsafe { GetTextExtentPoint32W(hdc, utf16.as_ptr(), (utf16.len() - 1) as i32, &mut size) };
            size.cx
        }))
    }

    /// As much of `text` from its start as is at most `room` pixels wide in `face`.
    pub(in crate::panels) fn fitted<'a>(&mut self, text: &'a str, face: Face, room: i32) -> &'a str {
        if text.is_empty() || room <= 0 {
            return "";
        }
        let selected = face.for_text(text);
        let fit = with_text_utf16(text, |utf16| self.with_face(selected, |hdc| {
            let mut fit = 0;
            let mut size = GdiSize { cx: 0, cy: 0 };
            // SAFETY: the string is NUL-terminated and both outputs have room. Partial widths are not needed.
            unsafe {
                GetTextExtentExPointW(hdc, utf16.as_ptr(), (utf16.len() - 1) as i32, room, &mut fit, std::ptr::null_mut(), &mut size);
            }
            fit as usize
        }));
        let mut left = fit;
        let end = text.char_indices().find_map(|(at, c)| {
            let units = c.len_utf16();
            if units > left {
                return Some(at);
            }
            left -= units;
            None
        }).unwrap_or(text.len());
        let prefix = &text[..end];
        // Clipping can remove the last CJK character and change the face used to draw.
        if selected != face.for_text(prefix) {
            return self.fitted(prefix, face, room);
        }
        prefix
    }

    /// Draws `text` with its upper left corner at `(x, y)`, over a shadow `shadow` pixels
    /// down and to the right (0: none).
    pub(in crate::panels) fn text(&mut self, x: i32, y: i32, text: &str, face: Face, color: Rgb, shadow: i32) {
        self.text_from(x, y, text, face, color, shadow, false);
    }

    /// [`Canvas::text`], its upper right corner at `(right, y)`.
    pub(in crate::panels) fn text_right(&mut self, right: i32, y: i32, text: &str, face: Face, color: Rgb, shadow: i32) {
        self.text_from(right, y, text, face, color, shadow, true);
    }

    #[allow(clippy::too_many_arguments)]
    fn text_from(&mut self, x: i32, y: i32, text: &str, face: Face, color: Rgb, shadow: i32, from_right: bool) {
        if text.is_empty() {
            return;
        }
        with_text_utf16(text, |utf16| self.with_face(face.for_text(text), |hdc| {
            let count = (utf16.len() - 1) as i32;
            // SAFETY: the count excludes the terminating NUL; GDI clips to the picture.
            unsafe {
                let x = if from_right {
                    let mut size = GdiSize { cx: 0, cy: 0 };
                    GetTextExtentPoint32W(hdc, utf16.as_ptr(), count, &mut size);
                    x - size.cx
                } else {
                    x
                };
                if shadow > 0 {
                    SetTextColor(hdc, colorref(theme::SHADOW));
                    TextOutW(hdc, x + shadow, y + shadow, utf16.as_ptr(), count);
                }
                SetTextColor(hdc, colorref(color));
                TextOutW(hdc, x, y, utf16.as_ptr(), count);
            }
        }));
    }

    /// The colour of the pixel at `(x, y)`.
    #[cfg(test)]
    pub(in crate::panels) fn pixel(&self, x: u32, y: u32) -> Rgb {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let px = &self.pixels()[at..at + 4];
        (px[2], px[1], px[0])
    }

    /// The picture as RGBA pixels for the overlay (`super::Painter`): every pixel solid but
    /// those of the box's ground (`ground`), which are `ground_alpha` solid.
    /// A square straight-alpha BGRA picture `side` pixels a side, scaled into
    /// `(x0, y0)`..`(x0 + size, y0 + size)` with corners rounded by `radius`; greyed and
    /// dimmed when `dim`.
    pub(in crate::panels) fn image(&mut self, bgra: &[u8], side: u32, (x0, y0, size): (f32, f32, f32), radius: f32, dim: bool) {
        if side == 0 || bgra.len() < (side * side * 4) as usize || size < 1.0 {
            return;
        }
        let (w, h) = (self.width as i32, self.height as i32);
        let (left, top) = (x0.floor().max(0.0) as i32, y0.floor().max(0.0) as i32);
        let (right, bottom) = (((x0 + size).ceil() as i32).min(w), ((y0 + size).ceil() as i32).min(h));
        let width = self.width as usize;
        let px = self.pixels_mut();
        let scale = side as f32 / size;
        for y in top..bottom {
            for x in left..right {
                let (cx, cy) = (x as f32 + 0.5 - x0, y as f32 + 0.5 - y0);
                if cx < 0.0 || cy < 0.0 || cx >= size || cy >= size {
                    continue;
                }
                // Rounded corners: coverage by the distance to the corner's circle.
                let dx = (radius - cx).max(cx - (size - radius)).max(0.0);
                let dy = (radius - cy).max(cy - (size - radius)).max(0.0);
                // Square corners (radius 0) cover every pixel fully; the formula alone gave 0.5.
                let edge = if radius <= 0.0 { 1.0 } else { (radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0) };
                // Bilinear sample.
                let (u, v) = ((cx * scale - 0.5).max(0.0), (cy * scale - 0.5).max(0.0));
                let (u0, v0) = ((u as u32).min(side - 1), (v as u32).min(side - 1));
                let (u1, v1) = ((u0 + 1).min(side - 1), (v0 + 1).min(side - 1));
                let (fu, fv) = (u - u0 as f32, v - v0 as f32);
                let at = |uu: u32, vv: u32, c: usize| f32::from(bgra[((vv * side + uu) * 4) as usize + c]);
                let mut c = [0f32; 4];
                for (k, ck) in c.iter_mut().enumerate() {
                    let top = at(u0, v0, k) * (1.0 - fu) + at(u1, v0, k) * fu;
                    let low = at(u0, v1, k) * (1.0 - fu) + at(u1, v1, k) * fu;
                    *ck = top * (1.0 - fv) + low * fv;
                }
                let (mut b, mut g, mut r) = (c[0], c[1], c[2]);
                if dim {
                    let grey = 0.299 * r + 0.587 * g + 0.114 * b;
                    (r, g, b) = (grey * 0.55, grey * 0.55, grey * 0.55);
                }
                let alpha = c[3] / 255.0 * edge;
                if alpha <= 0.0 {
                    continue;
                }
                let i = (y as usize * width + x as usize) * 4;
                for (k, value) in [b, g, r].into_iter().enumerate() {
                    px[i + k] = (f32::from(px[i + k]) * (1.0 - alpha) + value * alpha).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Fills the whole canvas from `bgr` (3 bytes a pixel, the canvas's size).
    pub(in crate::panels) fn fill_bgr(&mut self, bgr: &[u8]) {
        let n = (self.width * self.height) as usize;
        if bgr.len() != n * 3 {
            return;
        }
        let px = self.pixels_mut();
        for (d, s) in px.chunks_exact_mut(4).zip(bgr.chunks_exact(3)) {
            d[..3].copy_from_slice(s);
        }
    }

    pub(in crate::panels) fn rgba(&self, ground: Rgb, ground_alpha: u8) -> Vec<[u8; 4]> {
        self.pixels()
            .chunks_exact(4)
            .map(|s| {
                let rgb = (s[2], s[1], s[0]);
                [rgb.0, rgb.1, rgb.2, if rgb == ground { ground_alpha } else { 0xFF }]
            })
            .collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: the objects `new` made, given back in the order they were taken, and the fonts,
        // none of them picked into the context between calls.
        unsafe {
            SelectObject(self.hdc, self.old_bitmap);
            DeleteObject(self.bitmap);
            DeleteDC(self.hdc);
            for &(_, font) in &self.fonts {
                DeleteObject(font);
            }
        }
    }
}

/// Seven rows of five dots, the leftmost the highest bit.
#[rustfmt::skip]
#[allow(unreachable_patterns, clippy::match_overlapping_arm)]
pub(in crate::panels) const fn glyph(c: u8) -> [u8; 7] {
    match c {
        b'0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        b'1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        b'3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        b'4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        b'5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        b'6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        b'7' => [0b11111, 0b00001, 0b00010, 0b00010, 0b00100, 0b00100, 0b00100],
        b'8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        b'9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        b'A' => [0b00100, 0b01010, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        b'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        b'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111],
        b'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        b'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        b'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        b'G' => [0b01111, 0b10000, 0b10000, 0b10011, 0b10001, 0b10001, 0b01111],
        b'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        b'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        b'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        b'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        b'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        b'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        b'N' => [0b10001, 0b11001, 0b11001, 0b10101, 0b10011, 0b10011, 0b10001],
        b'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        b'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        b'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        b'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        b'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        b'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        b'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        b'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        b'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        b'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        b'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        b'.' => [0, 0, 0, 0, 0, 0b01100, 0b01100],
        b'/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        b'%' => [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011],
        b'-' => [0, 0, 0, 0b11111, 0, 0, 0],
        // For the settings menu (menu.rs).
        b'>' => [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000],
        b'<' => [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010],
        b'*' => [0, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0],
        b':' => [0, 0b01100, 0b01100, 0, 0b01100, 0b01100, 0],
        b'_' => [0, 0, 0, 0, 0, 0, 0b11111],
        b'=' => [0, 0, 0b11111, 0, 0b11111, 0, 0],
        b'(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        b')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        b'+' => [0, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0],
        b',' => [0, 0, 0, 0, 0b01100, 0b00100, 0b01000],
        b'!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        b'?' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0, 0b00100],
        b' ' => [0; 7],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}
