//! How the performance panels look, from the settings menu (live) or the
//! start (`LARP_PANEL_*`, set by `larp run` from the menu's file): the corner
//! (or top/bottom center for the horizontal bar), how dark the shade behind
//! the panels is, and which of their modular sections show.

use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

/// A modular section of the F9 HUD that can be toggled independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The frame time and 1% low after the rate (pill).
    SmallDetail = 0,
    /// The inline / card frametime sparkline graph (bar, deck, pro).
    Graph = 1,
    /// GPU sensors and commit RAM strip (bar, deck, pro).
    Sensors = 2,
    /// VRAM pool breakdown legend (deck, pro).
    VramPools = 3,
    /// Engine diagnostics section (pro).
    EngineStats = 4,
}

/// Each part's start variable and key in the menu's file.
pub const PARTS: [(Part, &str); 5] = [
    (Part::SmallDetail, "panel_small_detail"),
    (Part::Graph, "panel_graph"),
    (Part::Sensors, "panel_sensors"),
    (Part::VramPools, "panel_vram_pools"),
    (Part::EngineStats, "panel_engine_stats"),
];

const UNREAD: u32 = u32::MAX;
/// The hidden parts, a bit each ([`UNREAD`] until the start was read).
static HIDDEN: AtomicU32 = AtomicU32::new(UNREAD);
/// The corner: bit 0 the right side, bit 1 the bottom (`u8::MAX` unread).
static CORNER: AtomicU8 = AtomicU8::new(u8::MAX);
/// The shade's strength in percent (`u8::MAX` unread).
static OPACITY: AtomicU8 = AtomicU8::new(u8::MAX);
/// Monotonic counter incremented whenever any panel setting changes via [`set`].
static EPOCH: AtomicU64 = AtomicU64::new(1);

/// Monotonic change counter so background HUD painters repaint immediately on live F10 tweaks.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

fn var(key: &str) -> Option<String> {
    std::env::var(format!("LARP_{}", key.to_ascii_uppercase())).ok().filter(|v| !v.trim().is_empty())
}

fn corner_of(value: &str) -> u8 {
    match value.trim() {
        "top-right" | "right" => 1,
        "bottom-left" => 2,
        "bottom-right" => 3,
        _ => 0,
    }
}

fn opacity_of(value: &str) -> u8 {
    value.trim().parse::<u32>().map_or(50, |p| p.min(100) as u8)
}

fn off(value: &str) -> bool {
    matches!(value.trim(), "0" | "off" | "false")
}

fn hidden() -> u32 {
    let h = HIDDEN.load(Ordering::Acquire);
    if h != UNREAD {
        return h;
    }
    let read = PARTS.iter().fold(0, |acc, (part, key)| match var(key) {
        Some(v) if off(&v) => acc | 1 << *part as u32,
        _ => acc,
    });
    let _ = HIDDEN.compare_exchange(UNREAD, read, Ordering::AcqRel, Ordering::Acquire);
    HIDDEN.load(Ordering::Acquire)
}

/// Whether `part` shows.
pub fn shows(part: Part) -> bool {
    hidden() & 1 << part as u32 == 0
}

/// The corner: whether it is on the right, and whether at the bottom.
pub fn sides() -> (bool, bool) {
    let mut c = CORNER.load(Ordering::Relaxed);
    if c == u8::MAX {
        c = corner_of(&var("panel_corner").unwrap_or_default());
        CORNER.store(c, Ordering::Relaxed);
    }
    (c & 1 != 0, c & 2 != 0)
}

/// The shade's strength behind the panels, 0 to 1.
pub fn opacity() -> f32 {
    let mut p = OPACITY.load(Ordering::Relaxed);
    if p == u8::MAX {
        p = var("panel_opacity").map_or(50, |v| opacity_of(&v));
        OPACITY.store(p, Ordering::Relaxed);
    }
    f32::from(p) / 100.0
}

/// The panels' size and their letters' size, in percent (`u8::MAX` unread).
static SCALE: AtomicU8 = AtomicU8::new(u8::MAX);

fn percent(at: &AtomicU8, key: &str) -> f32 {
    let mut p = at.load(Ordering::Relaxed);
    if p == u8::MAX {
        p = var(key).and_then(|v| v.trim().parse::<u32>().ok()).map_or(100, |v| v.clamp(50, 200) as u8);
        at.store(p, Ordering::Relaxed);
    }
    f32::from(p) / 100.0
}

/// How much larger (or smaller) the panels are drawn than their own size.
pub fn scale() -> f32 {
    percent(&SCALE, "panel_scale")
}

/// Sets an option of the panels by its key in the menu's file, at once.
/// False if the key is not one of theirs.
pub fn set(key: &str, value: &str) -> bool {
    match key {
        "panel_corner" => CORNER.store(corner_of(value), Ordering::Relaxed),
        "panel_opacity" => OPACITY.store(opacity_of(value), Ordering::Relaxed),
        "panel_scale" => SCALE.store(value.trim().parse::<u32>().map_or(100, |v| v.clamp(50, 200)) as u8, Ordering::Relaxed),
        // Legacy key retired in F9 HUD v2; accept silently so old settings.ini files never error.
        "panel_color" => return true,
        "ui_theme" => return super::theme::set_by_name(value),
        _ => {
            let Some(&(part, _)) = PARTS.iter().find(|(_, k)| *k == key) else { return false };
            let bit = 1 << part as u32;
            let _ = hidden();
            if off(value) {
                HIDDEN.fetch_or(bit, Ordering::AcqRel);
            } else {
                HIDDEN.fetch_and(!bit, Ordering::AcqRel);
            }
        }
    }
    EPOCH.fetch_add(1, Ordering::AcqRel);
    true
}

/// Where a box `(w, h)` goes in an output `(width, height)`: in the corner,
/// `margin` from its edges (at the edge where it does not fit).
pub(crate) fn place((w, h): (u32, u32), (width, height): (u32, u32), margin: u32) -> (u32, u32) {
    let (right, bottom) = sides();
    let (room_x, room_y) = (width.saturating_sub(w), height.saturating_sub(h));
    let x = if right { room_x.saturating_sub(margin) } else { margin.min(room_x) };
    let y = if bottom { room_y.saturating_sub(margin) } else { margin.min(room_y) };
    (x, y)
}

/// Where a box `(w, h)` goes for `mode`: [`super::perf::Size::Bar`] centers
/// horizontally along the top or bottom edge; all other modes use [`place`].
pub(crate) fn place_for_size(
    mode: super::perf::Size,
    (w, h): (u32, u32),
    (width, height): (u32, u32),
    margin: u32,
) -> (u32, u32) {
    if mode == super::perf::Size::Bar {
        let (_, bottom) = sides();
        let room_y = height.saturating_sub(h);
        let x = width.saturating_sub(w) / 2;
        let y = if bottom { room_y.saturating_sub(margin) } else { margin.min(room_y) };
        return (x, y);
    }
    place((w, h), (width, height), margin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn part_defaults_toggle_and_epoch_bump() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (part, key) in PARTS {
            assert!(set(key, "1"));
            assert!(shows(part), "{key} should default ON");
        }
        let e0 = epoch();
        assert!(set("panel_graph", "0"));
        assert!(!shows(Part::Graph));
        let e1 = epoch();
        assert!(e1 > e0);
        assert!(set("panel_graph", "1"));
        assert!(shows(Part::Graph));
        assert!(epoch() > e1);

        let e2 = epoch();
        assert!(set("panel_engine_stats", "off"));
        assert!(!shows(Part::EngineStats));
        assert!(epoch() > e2);
        assert!(set("panel_engine_stats", "1"));

        let e3 = epoch();
        assert!(set("panel_corner", "bottom-right"));
        assert!(epoch() > e3);
        let e4 = epoch();
        assert!(set("panel_opacity", "75"));
        assert!(epoch() > e4);
        let e5 = epoch();
        assert!(set("panel_scale", "125"));
        assert!(epoch() > e5);
        // Retired key stays a silent no-op.
        let e6 = epoch();
        assert!(set("panel_color", "plum"));
        assert_eq!(epoch(), e6);
        assert!(!set("panel_unknown", "1"));

        // Restore defaults.
        assert!(set("panel_corner", "top-left"));
        assert!(set("panel_opacity", "50"));
        assert!(set("panel_scale", "100"));
    }

    #[test]
    fn place_for_size_centers_bar_top_and_bottom() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert!(set("panel_corner", "top-right"));
        assert_eq!(
            place_for_size(super::super::perf::Size::Bar, (400, 34), (1920, 1080), 16),
            (760, 16)
        );
        assert_eq!(
            place_for_size(super::super::perf::Size::Deck, (336, 320), (1920, 1080), 16),
            place((336, 320), (1920, 1080), 16)
        );

        assert!(set("panel_corner", "bottom-left"));
        assert_eq!(
            place_for_size(super::super::perf::Size::Bar, (400, 34), (1920, 1080), 16),
            (760, 1080 - 34 - 16)
        );
        assert_eq!(
            place_for_size(super::super::perf::Size::Pill, (220, 34), (1920, 1080), 16),
            (16, 1080 - 34 - 16)
        );

        // Restore default.
        assert!(set("panel_corner", "top-left"));
    }
}
