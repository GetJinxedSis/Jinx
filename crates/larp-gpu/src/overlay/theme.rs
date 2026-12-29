//! Shared Jinx Carbon theme registry and color palettes for the in-game D3D12 overlay.
//!
//! Synchronized with the launcher (`data-theme` in `launcher/src/index.css`) and F10 menu
//! (`settings.ini [jinx] ui_theme` / `LARP_UI_THEME`). Reads are lock-free; changing the
//! active theme bumps [`epoch`] so cached HUD and drawer painters know to repaint.

use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

/// Curated Jinx Carbon color themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiTheme {
    ObsidianIce = 0,
    ViceCrimson = 1,
    TacticalAmber = 2,
}

impl UiTheme {
    /// All available themes in display order.
    pub const ALL: [UiTheme; 3] = [
        UiTheme::ObsidianIce,
        UiTheme::ViceCrimson,
        UiTheme::TacticalAmber,
    ];

    /// Parses a theme identifier (case-insensitive, `-` or `_`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "obsidian-ice" => Some(Self::ObsidianIce),
            "vice-crimson" => Some(Self::ViceCrimson),
            "tactical-amber" => Some(Self::TacticalAmber),
            _ => None,
        }
    }

    /// Canonical config/env identifier (`obsidian-ice`, `vice-crimson`, `tactical-amber`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ObsidianIce => "obsidian-ice",
            Self::ViceCrimson => "vice-crimson",
            Self::TacticalAmber => "tactical-amber",
        }
    }

    /// Human-readable display label.
    pub const fn label(self) -> &'static str {
        match self {
            Self::ObsidianIce => "Obsidian Ice",
            Self::ViceCrimson => "Vice Crimson",
            Self::TacticalAmber => "Tactical Amber",
        }
    }

    /// Next theme in [`UiTheme::ALL`] order.
    pub const fn next(self) -> Self {
        match self {
            Self::ObsidianIce => Self::ViceCrimson,
            Self::ViceCrimson => Self::TacticalAmber,
            Self::TacticalAmber => Self::ObsidianIce,
        }
    }

    const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::ViceCrimson,
            2 => Self::TacticalAmber,
            _ => Self::ObsidianIce,
        }
    }

    /// Returns the exact sRGB `[u8; 3]` palette for this theme.
    pub const fn palette(self) -> Palette {
        let (accent, accent_hi, accent_dim, cta_ink) = match self {
            Self::ObsidianIce => ([56, 189, 248], [125, 211, 252], [2, 132, 199], [6, 19, 28]),
            Self::ViceCrimson => ([244, 63, 94], [251, 113, 133], [190, 18, 60], [255, 245, 247]),
            Self::TacticalAmber => ([245, 158, 11], [251, 191, 36], [180, 83, 9], [9, 9, 11]),
        };
        Palette {
            bg_void: [8, 8, 10],
            bg_top: [16, 16, 20],
            bg_bot: [10, 10, 13],
            surface: [21, 21, 26],
            elevated: [29, 29, 36],
            well: [12, 12, 16],
            border: [38, 38, 46],
            border_strong: [58, 58, 68],
            track: [36, 36, 44],
            text: [244, 244, 246],
            text_sec: [161, 161, 170],
            muted: [113, 113, 122],
            ink: [9, 9, 11],
            accent,
            accent_hi,
            accent_dim,
            cta_ink,
            ok: [52, 211, 153],
            warn: [251, 191, 36],
            danger: [251, 113, 133],
        }
    }
}

/// Complete sRGB `[u8; 3]` color token set for the Jinx Carbon design system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub bg_void: [u8; 3],
    pub bg_top: [u8; 3],
    pub bg_bot: [u8; 3],
    pub surface: [u8; 3],
    pub elevated: [u8; 3],
    pub well: [u8; 3],
    pub border: [u8; 3],
    pub border_strong: [u8; 3],
    pub track: [u8; 3],
    pub text: [u8; 3],
    pub text_sec: [u8; 3],
    pub muted: [u8; 3],
    pub ink: [u8; 3],
    pub accent: [u8; 3],
    pub accent_hi: [u8; 3],
    pub accent_dim: [u8; 3],
    pub cta_ink: [u8; 3],
    pub ok: [u8; 3],
    pub warn: [u8; 3],
    pub danger: [u8; 3],
}

/// All available themes in display order (module-level re-export).
pub const ALL: [UiTheme; 3] = UiTheme::ALL;

const UNREAD: u8 = u8::MAX;
static THEME: AtomicU8 = AtomicU8::new(UNREAD);
static EPOCH: AtomicU64 = AtomicU64::new(1);

fn ensure_init() -> u8 {
    let cur = THEME.load(Ordering::Acquire);
    if cur != UNREAD {
        return cur;
    }
    let parsed = std::env::var("LARP_UI_THEME")
        .ok()
        .and_then(|v| UiTheme::parse(&v))
        .unwrap_or(UiTheme::ObsidianIce) as u8;
    match THEME.compare_exchange(UNREAD, parsed, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => parsed,
        Err(existing) => existing,
    }
}

/// Returns the currently active [`UiTheme`], lazily initialized from `LARP_UI_THEME`.
pub fn current() -> UiTheme {
    UiTheme::from_u8(ensure_init())
}

/// Returns the [`Palette`] for the currently active theme.
pub fn palette() -> Palette {
    current().palette()
}

/// Sets the active theme immediately, bumping [`epoch`] if it changed.
pub fn set(theme: UiTheme) {
    let _ = ensure_init();
    let prev = THEME.swap(theme as u8, Ordering::AcqRel);
    if prev != theme as u8 {
        EPOCH.fetch_add(1, Ordering::AcqRel);
    }
}

/// Parses `name` and applies it if valid; returns `true` on match.
pub fn set_by_name(name: &str) -> bool {
    let Some(theme) = UiTheme::parse(name) else {
        return false;
    };
    set(theme);
    true
}

/// Monotonic counter incremented whenever the active theme changes.
pub fn epoch() -> u64 {
    EPOCH.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn parse_and_roundtrip_themes() {
        assert_eq!(UiTheme::parse("obsidian-ice"), Some(UiTheme::ObsidianIce));
        assert_eq!(UiTheme::parse(" OBSIDIAN_ICE "), Some(UiTheme::ObsidianIce));
        assert_eq!(UiTheme::parse("vice-crimson"), Some(UiTheme::ViceCrimson));
        assert_eq!(UiTheme::parse("tactical-amber"), Some(UiTheme::TacticalAmber));
        assert_eq!(UiTheme::parse("unknown"), None);
        for t in ALL {
            assert_eq!(UiTheme::parse(t.as_str()), Some(t));
            assert!(!t.label().is_empty());
        }
    }

    #[test]
    fn cycle_wraps_all_themes() {
        assert_eq!(UiTheme::ObsidianIce.next(), UiTheme::ViceCrimson);
        assert_eq!(UiTheme::ViceCrimson.next(), UiTheme::TacticalAmber);
        assert_eq!(UiTheme::TacticalAmber.next(), UiTheme::ObsidianIce);
    }

    #[test]
    fn set_updates_palette_and_bumps_epoch() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved = current();
        set(UiTheme::ObsidianIce);
        let e0 = epoch();
        assert_eq!(current(), UiTheme::ObsidianIce);
        assert_eq!(palette().accent, [56, 189, 248]);

        // Setting the same theme does not bump epoch.
        set(UiTheme::ObsidianIce);
        assert_eq!(epoch(), e0);

        // Switching theme updates palette and bumps epoch.
        assert!(set_by_name("vice-crimson"));
        assert_eq!(current(), UiTheme::ViceCrimson);
        assert_eq!(palette().accent, [244, 63, 94]);
        let e1 = epoch();
        assert!(e1 > e0);

        assert!(set_by_name("tactical-amber"));
        assert_eq!(palette().accent, [245, 158, 11]);
        assert!(epoch() > e1);

        // Invalid name is ignored.
        let e2 = epoch();
        assert!(!set_by_name("neon-lime"));
        assert_eq!(epoch(), e2);
        assert_eq!(current(), UiTheme::TacticalAmber);

        set(saved);
    }
}
