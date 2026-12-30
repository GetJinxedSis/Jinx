//! Shared Jinx Carbon theme registry and color palettes for the Native D3D12 overlay (F9 & F1/F10).
//!
//! Synchronized with the launcher (`settings.ini [jinx] ui_theme` / `JINX_NATIVE_UI_THEME` / `LARP_UI_THEME`).
//! Reads are lock-free; changing the active theme bumps [`epoch`] so cached HUD and drawer painters repaint.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};

use super::page::Colour;

/// Curated Jinx Carbon color themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum UiTheme {
    ObsidianIce = 0,
    ViceCrimson = 1,
    TacticalAmber = 2,
}

impl UiTheme {
    pub(crate) const ALL: [UiTheme; 3] = [
        UiTheme::ObsidianIce,
        UiTheme::ViceCrimson,
        UiTheme::TacticalAmber,
    ];

    pub(crate) fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "" | "obsidian-ice" | "obsidian" | "ice" | "default" => Some(Self::ObsidianIce),
            "vice-crimson" | "crimson" | "vice" => Some(Self::ViceCrimson),
            "tactical-amber" | "amber" | "tactical" => Some(Self::TacticalAmber),
            _ => None,
        }
    }

    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::ObsidianIce => "obsidian-ice",
            Self::ViceCrimson => "vice-crimson",
            Self::TacticalAmber => "tactical-amber",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::ObsidianIce => "Obsidian Ice",
            Self::ViceCrimson => "Vice Crimson",
            Self::TacticalAmber => "Tactical Amber",
        }
    }

    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::ViceCrimson,
            2 => Self::TacticalAmber,
            _ => Self::ObsidianIce,
        }
    }

    /// Exact sRGB `[u8; 3]` palette matching Jinx Classic & Desktop Launcher Carbon tokens.
    pub(crate) const fn palette(self) -> Palette {
        let (accent, accent_hi, accent_dim) = match self {
            Self::ObsidianIce => ([56, 189, 248], [125, 211, 252], [2, 132, 199]),
            Self::ViceCrimson => ([244, 63, 94], [251, 113, 133], [190, 18, 60]),
            Self::TacticalAmber => ([245, 158, 11], [251, 191, 36], [180, 83, 9]),
        };
        Palette {
            bg_top: [16, 16, 20],
            bg_bot: [10, 10, 13],
            surface: [21, 21, 26],
            elevated: [29, 29, 36],
            well: [12, 12, 16],
            border: [38, 38, 46],
            text: [244, 244, 246],
            text_sec: [161, 161, 170],
            muted: [113, 113, 122],
            accent,
            accent_hi,
            accent_dim,
            ok: [52, 211, 153],
            warn: [251, 191, 36],
            danger: [251, 113, 133],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Palette {
    pub(crate) bg_top: Colour,
    pub(crate) bg_bot: Colour,
    pub(crate) surface: Colour,
    pub(crate) elevated: Colour,
    pub(crate) well: Colour,
    pub(crate) border: Colour,
    pub(crate) text: Colour,
    pub(crate) text_sec: Colour,
    pub(crate) muted: Colour,
    pub(crate) accent: Colour,
    pub(crate) accent_hi: Colour,
    pub(crate) accent_dim: Colour,
    pub(crate) ok: Colour,
    pub(crate) warn: Colour,
    pub(crate) danger: Colour,
}

static ACTIVE: AtomicU8 = AtomicU8::new(UiTheme::ObsidianIce as u8);
static INIT: AtomicBool = AtomicBool::new(false);
static EPOCH: AtomicU64 = AtomicU64::new(1);

fn ensure_init() {
    if !INIT.swap(true, Relaxed) {
        if let Ok(val) = jinx_native_core::switch::env_var("JINX_NATIVE_UI_THEME") {
            if let Some(t) = UiTheme::parse(&val) {
                ACTIVE.store(t as u8, Relaxed);
            }
        }
    }
}

pub(crate) fn active() -> UiTheme {
    ensure_init();
    UiTheme::from_u8(ACTIVE.load(Relaxed))
}

pub(crate) fn current() -> Palette {
    active().palette()
}

pub(crate) fn epoch() -> u64 {
    EPOCH.load(Relaxed)
}

pub(crate) fn set(theme: UiTheme) {
    INIT.store(true, Relaxed);
    let prev = ACTIVE.swap(theme as u8, Relaxed);
    if prev != theme as u8 {
        EPOCH.fetch_add(1, Relaxed);
        tracing::info!("overlay: Carbon UI theme -> {}", theme.label());
    }
}

pub(crate) fn set_by_name(name: &str) -> bool {
    let Some(t) = UiTheme::parse(name) else { return false };
    set(t);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_carbon_themes() {
        assert_eq!(UiTheme::parse("obsidian-ice"), Some(UiTheme::ObsidianIce));
        assert_eq!(UiTheme::parse("vice_crimson"), Some(UiTheme::ViceCrimson));
        assert_eq!(UiTheme::parse("Tactical-Amber"), Some(UiTheme::TacticalAmber));
        assert_eq!(UiTheme::parse("unknown"), None);
    }

    #[test]
    fn set_bumps_epoch() {
        let e0 = epoch();
        set(UiTheme::ViceCrimson);
        assert!(epoch() >= e0);
        assert_eq!(active(), UiTheme::ViceCrimson);
        set(UiTheme::ObsidianIce);
        assert_eq!(active(), UiTheme::ObsidianIce);
    }
}
