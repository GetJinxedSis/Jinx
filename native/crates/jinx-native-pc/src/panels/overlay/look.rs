//! How the F9 telemetry overlay looks: Jinx Carbon modular `panel_*` toggles and legacy
//! Darner `stats_*` keys, routed through `jinx_native_core::switch::env_var` so
//! `JINX_NATIVE_*`, `LARP_*`, and `DARNER_*` prefixes all work seamlessly.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::super::page::Colour;
use super::draw::{Ground, theme};

/// Parts of the F9 HUD that can be toggled independently.
/// Tuple: `(env_var, legacy_or_primary_key, default_on)`.
const PARTS: [(&str, &str, bool); 12] = [
    ("DARNER_PANEL_FPS", "stats_fps", true),
    ("DARNER_PANEL_GAME", "stats_game", true),
    ("DARNER_PANEL_PICTURE", "stats_picture", true),
    ("DARNER_PANEL_GPU", "stats_gpu", true),
    ("DARNER_PANEL_MEMORY", "stats_memory", true),
    ("DARNER_PANEL_CPU", "stats_cpu", true),
    ("DARNER_PANEL_SPECS", "stats_specs", true),
    ("DARNER_PANEL_GRAPH", "stats_graphs", true),
    ("DARNER_PANEL_COST", "stats_cost", false),
    ("DARNER_PANEL_SENSORS", "stats_gpu_temp", true),
    ("DARNER_PANEL_VRAM_POOLS", "panel_vram_pools", true),
    ("DARNER_PANEL_ENGINE_STATS", "panel_engine_stats", true),
];

/// Carbon modular toggle aliases mapped onto [`PARTS`] indices.
const PART_ALIASES: [(&str, &str, Part); 5] = [
    ("DARNER_PANEL_GRAPHS", "panel_graph", Part::Graphs),
    ("DARNER_PANEL_GPU_TEMP", "panel_sensors", Part::Warm),
    ("DARNER_PANEL_GRAPH", "panel_graphs", Part::Graphs),
    ("DARNER_PANEL_VRAM_POOLS", "stats_vram_pools", Part::VramPools),
    ("DARNER_PANEL_ENGINE_STATS", "stats_engine", Part::EngineStats),
];

/// One toggleable section of the F9 HUD, indexed directly into [`PARTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Fps = 0,
    Game = 1,
    Picture = 2,
    Gpu = 3,
    Memory = 4,
    Cpu = 5,
    Specs = 6,
    Graphs = 7,
    Cost = 8,
    Warm = 9,
    VramPools = 10,
    EngineStats = 11,
}

/// Non-part options: `(env_var, key)`.
const OTHERS: [(&str, &str); 6] = [
    ("DARNER_PANEL_CORNER", "panel_corner"),
    ("DARNER_PANEL_OPACITY", "panel_opacity"),
    ("DARNER_PANEL_COLOR", "panel_color"),
    ("DARNER_PANEL_SMALL_DETAIL", "panel_small_detail"),
    ("DARNER_PANEL_SEE", "stats_see"),
    ("DARNER_UI_PCT", "ui_pct"),
];

/// Legacy colour presets retained so existing `settings.ini` values remain accepted cleanly.
/// Carbon HUD surfaces always derive their live translucent backdrop from `panels::theme::current()`.
const COLOURS: [(&str, [Colour; 4]); 11] = [
    ("darner", [theme::BG, theme::BG_FAR, theme::BG, theme::BG_FAR]),
    ("black", [[0, 0, 0], [22, 22, 26], [0, 0, 0], [8, 8, 10]]),
    ("plum", [[90, 46, 99], [146, 77, 138], [69, 36, 86], [91, 37, 101]]),
    ("graphite", [[38, 40, 44], [62, 65, 70], [30, 32, 35], [44, 46, 50]]),
    ("navy", [[14, 24, 58], [32, 52, 104], [10, 18, 44], [18, 30, 70]]),
    ("petrol", [[8, 50, 60], [18, 88, 100], [6, 38, 46], [10, 58, 68]]),
    ("forest", [[16, 52, 30], [34, 90, 52], [12, 40, 22], [20, 58, 34]]),
    ("wine", [[76, 14, 30], [124, 30, 52], [58, 10, 22], [86, 18, 34]]),
    ("violet", [[52, 26, 96], [90, 52, 150], [40, 18, 76], [60, 30, 106]]),
    ("brown", [[64, 40, 22], [104, 70, 42], [50, 30, 16], [72, 46, 26]]),
    ("midnight", [[10, 12, 30], [26, 30, 64], [6, 8, 22], [14, 16, 38]]),
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    /// Whether the HUD is on the right side (`[0]`) and at the bottom (`[1]`).
    /// `None` defers side selection to `settings::panel_left()`.
    pub(super) corner: Option<[bool; 2]>,
    /// Backdrop opacity (0.0 to 1.0).
    pub(super) opacity: f32,
    /// Optional transparency override for the `Pro` tier (`stats_see`).
    pub(super) see: Option<f32>,
    colour: usize,
    /// Whether `Pill` displays frame time (`ms`) and `1%` low details.
    pub(super) detail: bool,
    /// Optional explicit UI scale percentage overriding resolution scaling.
    pub(super) percent: Option<u32>,
    parts: [bool; PARTS.len()],
}

impl Default for Look {
    fn default() -> Look {
        Look {
            corner: None,
            opacity: 0.78,
            see: None,
            colour: 0,
            detail: true,
            percent: None,
            parts: PARTS.map(|p| p.2),
        }
    }
}

impl Look {
    pub(super) fn of(says: impl Fn(&str) -> Option<String>) -> Look {
        let mut look = Look::default();
        for (variable, key) in OTHERS {
            if let Some(value) = says(variable).filter(|v| !v.trim().is_empty()) {
                look.set(key, &value);
            }
        }
        // Apply legacy env vars first, then primary/Carbon env vars so Carbon wins if both are set.
        for &(variable, key, _) in &PARTS {
            if let Some(value) = says(variable).filter(|v| !v.trim().is_empty()) {
                look.set(key, &value);
            }
        }
        for &(variable, key, _) in &PART_ALIASES {
            if let Some(value) = says(variable).filter(|v| !v.trim().is_empty()) {
                look.set(key, &value);
            }
        }
        look
    }

    /// Updates an option by either its Jinx Carbon name (`panel_*`) or legacy Darner name (`stats_*`).
    /// Returns `false` if `key` is not an overlay option.
    pub(super) fn set(&mut self, key: &str, value: &str) -> bool {
        let (value, usual) = (value.trim(), Look::default());
        let part_pct = || value.trim_end_matches('%').parse::<f32>().ok().map(|n| n.clamp(0.0, 100.0) / 100.0);
        let lower = value.to_ascii_lowercase();
        let off = matches!(lower.as_str(), "0" | "off" | "false" | "no" | "hidden");
        match key {
            "panel_corner" => {
                self.corner = match lower.as_str() {
                    "top-left" | "left" => Some([false, false]),
                    "top-right" | "right" => Some([true, false]),
                    "bottom-left" => Some([false, true]),
                    "bottom-right" => Some([true, true]),
                    _ => None,
                }
            }
            "panel_opacity" => self.opacity = part_pct().unwrap_or(usual.opacity),
            "panel_color" => self.colour = COLOURS.iter().position(|c| c.0 == lower).unwrap_or(0),
            "panel_small_detail" => self.detail = !off,
            "stats_see" => self.see = part_pct(),
            "ui_pct" => self.percent = value.parse().ok().filter(|&n| n >= 50).map(|n: u32| n.min(400)),
            _ => {
                if let Some(i) = PARTS.iter().position(|p| p.1 == key) {
                    self.parts[i] = if value.is_empty() { PARTS[i].2 } else { !off };
                } else if let Some(&(_, _, target)) = PART_ALIASES.iter().find(|a| a.1 == key) {
                    let idx = target as usize;
                    self.parts[idx] = if value.is_empty() { PARTS[idx].2 } else { !off };
                } else {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn has(&self, part: Part) -> bool {
        self.parts[part as usize]
    }

    #[cfg(test)]
    pub(super) fn set_part(&mut self, part: Part, on: bool) {
        self.parts[part as usize] = on;
    }

    /// Translucent backdrop parameters for `Pill`, `Bar`, and `Deck`.
    pub(super) fn ground(&self) -> Ground {
        let dark = |c: u8| if self.colour > 1 { (u16::from(c) * 3 / 5) as u8 } else { c };
        Ground { colours: COLOURS[self.colour].1.map(|colour| colour.map(dark)), covers: self.opacity }
    }

    /// Translucent backdrop parameters for `Pro` (honoring `stats_see` if set).
    pub(super) fn whole_ground(&self) -> Ground {
        Ground { covers: self.see.map_or(self.opacity, |see| (1.0 - see).clamp(0.0, 1.0)), ..self.ground() }
    }
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);
static EPOCH: AtomicU64 = AtomicU64::new(1);

fn held() -> MutexGuard<'static, Option<Look>> {
    LOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

fn from_start() -> Look {
    Look::of(|name| jinx_native_core::switch::env_var(name).ok())
}

pub(super) fn now() -> Look {
    held().get_or_insert_with(from_start).clone()
}

pub(super) fn epoch() -> u64 {
    EPOCH.load(Relaxed)
}

/// Updates an overlay option from the F10/F1 menu by either Carbon (`panel_*`) or legacy (`stats_*`) key.
/// Bumps [`epoch`] so the next frame repaints immediately.
#[allow(dead_code, reason = "called by the F10/F1 menu settings dispatch")]
pub(crate) fn set(key: &str, value: &str) -> bool {
    let changed = held().get_or_insert_with(from_start).set(key, value);
    if changed {
        EPOCH.fetch_add(1, Relaxed);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_come_from_the_start_and_from_the_menu() {
        assert_eq!(Look::of(|_| None), Look::default());
        let says = [
            ("DARNER_PANEL_CORNER", "bottom-right"),
            ("DARNER_PANEL_OPACITY", "100"),
            ("DARNER_PANEL_GRAPH", "0"),
            ("DARNER_PANEL_COST", "1"),
            ("DARNER_UI_PCT", "20"),
        ];
        let mut look = Look::of(|name| says.iter().find(|s| s.0 == name).map(|s| s.1.to_owned()));
        assert_eq!((look.corner, look.opacity, look.percent), (Some([true, true]), 1.0, None));
        assert!(!look.has(Part::Graphs) && look.has(Part::Cost) && look.has(Part::Fps));
        assert!(
            look.set("panel_color", "navy")
                && look.set("stats_see", "25%")
                && look.set("stats_graphs", "1")
                && look.set("panel_opacity", "much")
        );
        assert_eq!(
            (look.ground().colours[0], look.see, look.has(Part::Graphs), look.opacity),
            ([8, 14, 34], Some(0.25), true, 0.78)
        );
        assert_eq!((look.ground().covers, look.whole_ground().covers), (0.78, 0.75));
        assert!(look.set("panel_opacity", "100") && look.set("stats_see", ""));
        assert_eq!(look.whole_ground().covers, 1.0);
        assert_eq!((Look::default().ground(), Look::default().ground().colours[0]), (Look::default().whole_ground(), theme::BG));
        assert!(!look.set("vignette", "off"));
        assert_eq!([Part::Fps, Part::Specs, Part::Cost].map(|p| PARTS[p as usize].1), ["stats_fps", "stats_specs", "stats_cost"]);
    }

    #[test]
    fn carbon_modular_toggles_map_cleanly_with_legacy_aliases() {
        let mut look = Look::default();
        assert!(look.has(Part::Graphs));
        assert!(look.has(Part::Warm));
        assert!(look.has(Part::VramPools));
        assert!(look.has(Part::EngineStats));
        assert!(look.detail);

        assert!(look.set("panel_graph", "0"));
        assert!(!look.has(Part::Graphs));
        assert!(look.set("stats_graphs", "1"));
        assert!(look.has(Part::Graphs));

        assert!(look.set("panel_sensors", "off"));
        assert!(!look.has(Part::Warm));
        assert!(look.set("stats_gpu_temp", "on"));
        assert!(look.has(Part::Warm));

        assert!(look.set("panel_vram_pools", "false"));
        assert!(!look.has(Part::VramPools));
        assert!(look.set("panel_engine_stats", "0"));
        assert!(!look.has(Part::EngineStats));
        assert!(look.set("panel_small_detail", "0"));
        assert!(!look.detail);

        assert!(set("panel_graph", "1"));
        let e0 = epoch();
        assert!(set("panel_graph", "0"));
        assert!(epoch() > e0);
        assert!(set("panel_graph", "1"));
    }
}
