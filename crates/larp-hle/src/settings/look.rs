//! Jinx Carbon F10 Command Drawer Overlay.
//!
//! Translucent obsidian-carbon side-drawer docked to the right (or left) edge so visual
//! changes preview live over the GPU Dual-Kawase frosted backdrop. Features:
//! - Background painter thread (`larp-drawer-paint`) with persistent 2× supersampled GDI
//!   text mask cache and procedural SDF vector icons
//! - Slim 56px vertical icon rail replacing wrapping tab pills
//! - Pill toggle switches, recessed alabaster segmented controls, expandable dropdowns,
//!   and precision sliders with monospace readouts
//! - Hairline-divided rows with inline active-row help and smooth inertial scrolling
//! - Quick search (`/` or `Ctrl+F`), Modified filter, Peek + A/B Compare, Keybinds tab,
//!   Launcher User Presets, Emergency VRAM Trim, and F12 Benchmark toggle

use std::collections::HashMap;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use larp_game::settings::{Page, When};
use larp_gpu::overlay::DrawerAnchor;
use larp_gpu::overlay::theme::{self, Palette};

use crate::modules::gameinput::mouse;

use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};
use super::{Pick, State};

#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    row: Vec<usize>,
    ask_reset: bool,
    pub(super) choosing: Option<usize>,
    pub(super) pad: bool,
    scroll: f32,
    target_scroll: f32,
    expanded_dropdown: Option<usize>,
    hover_row: Option<usize>,
    hover_chip: Option<(usize, usize)>,
    hover_tab: Option<usize>,
    hover_relaunch: bool,
    /// Active drag state for a slider or scrollbar thumb.
    dragging_slider: Option<usize>,
    dragging_scrollbar: bool,
    /// Quick search query across all tabs.
    pub(super) search: String,
    pub(super) search_focused: bool,
    /// Show only modified or restart-pending rows.
    modified_only: bool,
    /// Peek mode: collapses drawer into a tiny floating pill so the scene is fully unobstructed.
    peek: bool,
    /// Pre-open snapshot of live `s.opts` values for A/B comparison during Peek.
    ab_before: Option<Vec<Pick>>,
    /// Saved live values when currently viewing the "Before" snapshot in A/B mode.
    ab_after: Option<Vec<Pick>>,
    ab_showing_before: bool,
}

impl Place {
    pub(super) fn on_open(&mut self, opts: &[super::Opt]) {
        self.ab_before = Some(opts.iter().map(|o| o.wanted).collect());
        self.ab_after = None;
        self.ab_showing_before = false;
        self.peek = false;
        self.search_focused = false;
        self.dragging_slider = None;
        self.dragging_scrollbar = false;
        self.expanded_dropdown = None;
        self.target_scroll = self.scroll;
    }

    pub(super) fn on_close(&mut self) {
        self.peek = false;
        self.search_focused = false;
        self.dragging_slider = None;
        self.dragging_scrollbar = false;
        self.expanded_dropdown = None;
        self.ab_showing_before = false;
        self.ab_after = None;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Item {
    Opt(usize),
    Console,
    Text,
    Heap,
    Start(usize),
    Export,
    Import,
    Restart,
    KeyboardDriving,
    DrawerSide,
    OverlayMode,
    NativeBindings,
    ControlsProfile,
    Bind(usize),
    ResetKeybinds,
    EmergencyVramTrim,
    BenchmarkToggle,
    UserPreset(usize),
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// Mouse & text input events forwarded from `gameinput::mouse::handle_window_message`.
#[derive(Clone, Copy, Debug)]
pub enum MouseEvent {
    Move { x: i32, y: i32, client_w: i32, client_h: i32 },
    LeftDown { x: i32, y: i32, client_w: i32, client_h: i32 },
    LeftUp,
    RightDown,
    Wheel { delta: i32 },
    Char(char),
    KeyDown { vk: u16, ctrl: bool },
}

#[derive(Clone, Copy, Debug)]
struct Rect {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
}

#[derive(Default, Clone)]
struct HitMap {
    drawer: Option<Rect>,
    out_w: f32,
    out_h: f32,
    peek_mode: bool,
    peek_restore_btn: Option<Rect>,
    peek_ab_btn: Option<Rect>,
    mode_basic: Option<Rect>,
    mode_advanced: Option<Rect>,
    relaunch_btn: Option<Rect>,
    close_btn: Option<Rect>,
    search_box: Option<Rect>,
    search_clear_btn: Option<Rect>,
    modified_btn: Option<Rect>,
    peek_btn: Option<Rect>,
    tabs: Vec<(usize, Rect)>,
    /// `(row_index_in_list, full_card_rect)`
    rows: Vec<(usize, Rect)>,
    /// `(row_index_in_list, choice_index, chip_rect)`
    chips: Vec<(usize, usize, Rect)>,
    /// `(row_index_in_list, switch_rect, next_choice_index)`
    toggles: Vec<(usize, Rect, usize)>,
    /// `(row_index_in_list, selector_rect)`
    dropdown_toggles: Vec<(usize, Rect)>,
    /// `(row_index_in_list, choice_index, item_rect)`
    dropdown_items: Vec<(usize, usize, Rect)>,
    /// `(row_index_in_list, track_rect, option_count)`
    sliders: Vec<(usize, Rect, usize)>,
    /// `(row_index_in_list, action_or_keybind_btn_rect)`
    actions: Vec<(usize, Rect)>,
    scrollbar_track: Option<Rect>,
    max_scroll: f32,
    reset_yes: Option<Rect>,
    reset_no: Option<Rect>,
    list_area: Option<Rect>,
}

static HITMAP: Mutex<Option<HitMap>> = Mutex::new(None);

#[derive(Clone, Debug)]
struct UserPresetEntry {
    name: String,
    settings: Vec<(String, String)>,
}

static USER_PRESETS_CACHE: Mutex<Option<(std::time::Instant, Vec<UserPresetEntry>)>> = Mutex::new(None);

fn user_presets_file(s: &State) -> PathBuf {
    // Launcher writes `jinx-user-presets.ini` into `<runtime>/data/` (parent of user dir or beside settings.ini).
    if let Ok(data_dir) = std::env::var("LARP_DATA_DIR") {
        let p = PathBuf::from(data_dir).join("jinx-user-presets.ini");
        if p.is_file() {
            return p;
        }
    }
    s.path
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or_else(|| s.path.parent().unwrap_or(s.path.as_path()))
        .join("jinx-user-presets.ini")
}

fn load_user_presets(s: &State) -> Vec<UserPresetEntry> {
    let now = std::time::Instant::now();
    {
        let guard = USER_PRESETS_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, list)) = guard.as_ref()
            && now.duration_since(*at) < std::time::Duration::from_secs(3)
        {
            return list.clone();
        }
    }
    let path = user_presets_file(s);
    let mut out = Vec::new();
    if let Ok(raw) = std::fs::read_to_string(&path) {
        let mut cur: Option<UserPresetEntry> = None;
        for line in raw.lines() {
            let t = line.split(';').next().unwrap_or("").trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('[') && t.ends_with(']') {
                if let Some(done) = cur.take() {
                    out.push(done);
                }
                let inner = &t[1..t.len() - 1];
                let name = inner.strip_prefix("preset:").unwrap_or(inner).trim();
                if !name.is_empty() {
                    cur = Some(UserPresetEntry {
                        name: name.to_owned(),
                        settings: Vec::new(),
                    });
                }
            } else if let Some((k, v)) = t.split_once('=')
                && let Some(entry) = cur.as_mut()
            {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_owned();
                if !key.is_empty() && !val.is_empty() {
                    entry.settings.push((key, val));
                }
            }
        }
        if let Some(done) = cur.take() {
            out.push(done);
        }
    }
    *USER_PRESETS_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((now, out.clone()));
    out
}

fn overlay_mode_is_advanced(s: &State) -> bool {
    menu::value(s, "overlay_mode").as_deref() == Some("advanced")
}

fn drawer_anchor(s: &State) -> DrawerAnchor {
    match menu::value(s, "drawer_side").as_deref() {
        Some("left") => DrawerAnchor::Left,
        _ => DrawerAnchor::Right,
    }
}

const BASIC_LAYOUT: &[(&str, &[(&str, &[&str])])] = &[
    (
        "UPSCALING",
        &[
            ("Super Resolution", &["upscaler", "upscaler_mode", "dlss_preset", "upscaler_sharpening", "sharpen_mode", "texture_bias"]),
            ("Ray Reconstruction", &["rr_mode", "rr_preset"]),
            ("Frame Generation", &["frame_generation", "frame_generator", "reflex"]),
        ],
    ),
    (
        "DISPLAY",
        &[
            ("Output", &["*console", "+display_mode", "resolution", "frame_rate", "sync_interval", "+stretch", "+no_letterbox"]),
            ("Image & HDR", &["+hdr", "+hdr_paper_white", "+hdr_max_nits", "hdr_tonemap", "hdr_brightness", "gamma", "exposure"]),
        ],
    ),
    (
        "VISUALS",
        &[
            ("Core Quality", &["texture_detail", "taa", "+graphics_preset", "+vrs_mode", "vignette", "rain_fix", "motion_blur", "motion_blur_scale"]),
        ],
    ),
    (
        "HUD & TOOLS",
        &[
            ("Perf HUD & Drawer", &["+panel_shown", "+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "+ui_theme", "+panel_graph", "+panel_sensors", "+panel_vram_pools", "+panel_engine_stats", "+panel_small_detail", "*drawer_side", "*overlay_mode", "*text"]),
            ("Controls & Camera", &["+sensitivity", "+invert_y", "+wheel_invert", "first_person", "first_person_fov", "+vehicle_auto_center", "+controls", "+prompts", "+mixed_input", "+ds_triggers", "+ds_touchpad_map", "+ds_ps5_feel"]),
            ("Quick Tools", &["*vram_trim", "*benchmark", "*export", "*import", "*restart"]),
        ],
    ),
];

const ADVANCED_EXTRA: &[(&str, &[(&str, &[&str])])] = &[
    (
        "FG & RT",
        &[
            ("Frame Gen Tuning", &["+fg_backend", "+fg_camera", "+fg_hudless", "+fg_target", "+fg_min_fps", "+mfg_unlocker", "+frame_warp"]),
            ("Ray Reconstruction", &["+dlss_rr_mask", "+rr_sanitize_color", "+beer_rr", "+sun_rr"]),
            ("Ray Tracing & Engine", &["+rt_ultra", "+rt_experimental", "+rt_gi_ultra", "+sun_shadows_above_medium", "+rt_probes", "+aniso_16", "+hair_shadows", "+water_disturber_order", "+ui_half", "+weather_mode", "+weather_variance", "+weather_fix", "+host_bounded_reap", "+aim_vignette"]),
        ],
    ),
    (
        "RENODX HDR",
        &[
            ("Tone Mapping & Peak", &["hdr_peak_nits", "hdr_game_nits", "hdr_black_floor", "hdr_vignette", "hdr_dither"]),
            ("Grading", &["hdr_exposure", "hdr_highlights", "hdr_shadows", "hdr_contrast", "hdr_saturation", "hdr_highlight_saturation", "hdr_blowout", "hdr_hue_correction", "hdr_grade_strength"]),
            ("RenoDX Controls", &["hdr_white_clip", "hdr_gamma_correction", "hdr_hue_processor", "hdr_per_channel", "hdr_blowout_restoration", "hdr_saturation_correction", "hdr_grade_hue_correction", "hdr_renodx_upgrade"]),
        ],
    ),
    (
        "MEMORY",
        &[
            ("Memory Budgets", &["+stream_budget", "+card_budget", "vram_limit", "*heap", "nvapi_cvv"]),
            ("Crash Diagnostics", &["+crash_dred", "+crash_minidump", "+advisor"]),
            ("Controls (Boot)", &["*keyboard_driving"]),
        ],
    ),
];

const UNTESTED_TABS: [&str; 4] = ["QUALITY", "SHADOWS", "TEXTURES", "WATER"];

fn untested_tab(key: &str) -> usize {
    if key.contains("shadow") || key.starts_with("rt_") {
        1
    } else if key.starts_with("water") || key.starts_with("volumetrics") {
        3
    } else if key.starts_with("tex_")
        || key.contains("lod")
        || key.contains("texture")
        || key.contains("mip")
        || key.contains("cull")
        || key.contains("decoration")
    {
        2
    } else {
        0
    }
}

fn is_slider_key(key: &str) -> bool {
    matches!(
        key,
        "sensitivity"
            | "panel_scale"
            | "panel_opacity"
            | "hdr_paper_white"
            | "hdr_max_nits"
            | "upscaler_sharpening"
            | "hdr_brightness"
            | "gamma"
            | "exposure"
            | "motion_blur_scale"
            | "first_person_fov"
            | "texture_bias"
            | "rt_probes"
            | "stream_budget"
            | "card_budget"
            | "vram_limit"
    ) || (key.starts_with("hdr_") && !matches!(key, "hdr" | "hdr_tonemap" | "hdr_vignette" | "hdr_dither" | "hdr_per_channel" | "hdr_renodx_upgrade" | "hdr_hue_processor"))
}

fn tabs(s: &State) -> Vec<Tab> {
    let advanced = overlay_mode_is_advanced(s);
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    let mut placed = vec![false; s.opts.len()];

    let mut push_layout = |out: &mut Vec<Tab>, layout: &[(&'static str, &[(&'static str, &[&'static str])])]| {
        for (name, sections) in layout {
            let mut built_secs = Vec::new();
            for (title, keys) in *sections {
                let items: Vec<Item> = keys
                    .iter()
                    .filter_map(|&k| match k {
                        "*text" => Some(Item::Text),
                        "*heap" => Some(Item::Heap),
                        "*restart" => Some(Item::Restart),
                        "*export" => Some(Item::Export),
                        "*import" => Some(Item::Import),
                        "*keyboard_driving" => Some(Item::KeyboardDriving),
                        "*console" => Some(Item::Console),
                        "*drawer_side" => Some(Item::DrawerSide),
                        "*overlay_mode" => Some(Item::OverlayMode),
                        "*vram_trim" => Some(Item::EmergencyVramTrim),
                        "*benchmark" => Some(Item::BenchmarkToggle),
                        _ if k.starts_with('+') => super::extra::start(&k[1..]).map(Item::Start),
                        _ => {
                            let o = find(k).filter(|&o| s.opts[o].def.page == Page::Picture)?;
                            placed[o] = true;
                            Some(Item::Opt(o))
                        }
                    })
                    .collect();
                if !items.is_empty() {
                    built_secs.push(Section { title, items });
                }
            }
            if !built_secs.is_empty() {
                out.push(Tab { name, sections: built_secs });
            }
        }
    };

    let mut out = Vec::new();
    push_layout(&mut out, BASIC_LAYOUT);

    // Append Launcher User Presets section inside HUD & TOOLS when present.
    let user_presets = load_user_presets(s);
    if !user_presets.is_empty()
        && let Some(hud_tab) = out.iter_mut().find(|t| t.name == "HUD & TOOLS")
    {
        let items = (0..user_presets.len()).map(Item::UserPreset).collect();
        hud_tab.sections.push(Section {
            title: "Launcher User Presets",
            items,
        });
    }

    // Dedicated Keybinds tab (parity with legacy menu + native RDR2 preset).
    let mut kb_items = vec![Item::NativeBindings, Item::ControlsProfile];
    for i in 0..mouse::CONTROLS.len() {
        kb_items.push(Item::Bind(i));
    }
    kb_items.push(Item::ResetKeybinds);
    out.push(Tab {
        name: "KEYBINDS",
        sections: vec![Section {
            title: "Native & MnK Keybinds",
            items: kb_items,
        }],
    });

    if advanced {
        push_layout(&mut out, ADVANCED_EXTRA);
        let other: Vec<Item> = (0..s.opts.len())
            .filter(|&o| !placed[o] && s.opts[o].def.page == Page::Picture)
            .map(Item::Opt)
            .collect();
        if !other.is_empty()
            && let Some(t) = out.last_mut()
        {
            t.sections.push(Section { title: "Other Picture Options", items: other });
        }
        let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_TABS.len()];
        for (o, opt) in s.opts.iter().enumerate() {
            if opt.def.page == Page::Untested {
                untested[untested_tab(opt.def.key)].push(Item::Opt(o));
            }
        }
        for (name, items) in UNTESTED_TABS.iter().zip(untested) {
            if !items.is_empty() {
                out.push(Tab { name, sections: vec![Section { title: "Untested Title Settings", items }] });
            }
        }
    }
    out
}

fn all_searchable_tabs(s: &State) -> Vec<Tab> {
    // When searching or viewing Modified-only, scan every tab including Advanced so nothing hides.
    let saved = menu::value(s, "overlay_mode");
    if saved.as_deref() == Some("advanced") {
        return tabs(s);
    }
    // Build full list without mutating disk config.
    let mut out = tabs(s);
    let find = |key: &str| s.opts.iter().position(|o| o.def.key == key);
    for (name, sections) in ADVANCED_EXTRA {
        let mut built_secs = Vec::new();
        for (title, keys) in *sections {
            let items: Vec<Item> = keys
                .iter()
                .filter_map(|&k| match k {
                    "*heap" => Some(Item::Heap),
                    "*keyboard_driving" => Some(Item::KeyboardDriving),
                    _ if k.starts_with('+') => super::extra::start(&k[1..]).map(Item::Start),
                    _ => find(k).map(Item::Opt),
                })
                .collect();
            if !items.is_empty() {
                built_secs.push(Section { title, items });
            }
        }
        if !built_secs.is_empty() {
            out.push(Tab { name, sections: built_secs });
        }
    }
    let mut untested: Vec<Vec<Item>> = vec![Vec::new(); UNTESTED_TABS.len()];
    for (o, opt) in s.opts.iter().enumerate() {
        if opt.def.page == Page::Untested {
            untested[untested_tab(opt.def.key)].push(Item::Opt(o));
        }
    }
    for (name, items) in UNTESTED_TABS.iter().zip(untested) {
        if !items.is_empty() {
            out.push(Tab { name, sections: vec![Section { title: "Untested Title Settings", items }] });
        }
    }
    out
}

fn item_label(s: &State, item: Item, presets: &[UserPresetEntry]) -> String {
    match item {
        Item::Export => "Export Preset (.ini)".into(),
        Item::Import => "Import Preset (.ini)".into(),
        Item::Restart => "Relaunch Game".into(),
        Item::DrawerSide => "Drawer Side".into(),
        Item::OverlayMode => "Settings View".into(),
        Item::KeyboardDriving => "Keyboard Driving".into(),
        Item::Text => "Overlay Text Size".into(),
        Item::Heap => "NVIDIA Shader Heap".into(),
        Item::Console => "Console Profile".into(),
        Item::NativeBindings => "Native Key Preset".into(),
        Item::ControlsProfile => "Controls Profile".into(),
        Item::Bind(i) => mouse::CONTROLS.get(i).map_or_else(|| "Bind".into(), |m| m.label.to_owned()),
        Item::ResetKeybinds => "Reset Keybinds".into(),
        Item::EmergencyVramTrim => "Emergency VRAM Trim".into(),
        Item::BenchmarkToggle => "Timed Benchmark (F12)".into(),
        Item::UserPreset(i) => presets.get(i).map_or_else(|| "Preset".into(), |p| p.name.clone()),
        Item::Opt(o) => s.opts[o].def.label.to_owned(),
        Item::Start(i) => start_label(super::extra::STARTS[i].key).to_owned(),
    }
}

fn item_is_modified(s: &State, item: Item) -> bool {
    match item {
        Item::Opt(o) => s.opts[o].wanted.is_some() || s.opts[o].wanted != s.opts[o].running,
        Item::Start(i) => super::extra::current(s, i) != 0,
        Item::Console => !menu::console_fixed() && menu::series_s(s) != (crate::console::current() == crate::console::Console::SeriesS),
        Item::KeyboardDriving => mouse::keyboard_driving_wanted() != crate::vehicle::keyboard_driving(),
        Item::Heap => super::extra::asked().is_some_and(|a| Some(Some(a)) != super::extra::heap()),
        _ => false,
    }
}

/// Active item list shown in the drawer (either current tab, or filtered across all tabs).
fn visible_sections(s: &State) -> (Vec<String>, usize, Vec<(&'static str, Vec<Item>)>) {
    let presets = load_user_presets(s);
    let q = s.menu.look.search.trim().to_ascii_lowercase();
    let mod_only = s.menu.look.modified_only;
    let tab_list = tabs(s);
    let tab_names: Vec<String> = tab_list.iter().map(|t| t.name.to_owned()).collect();
    let tab_idx = s.menu.look.tab.min(tab_list.len().saturating_sub(1));

    if !q.is_empty() || mod_only {
        let mut secs: Vec<(&'static str, Vec<Item>)> = Vec::new();
        for t in all_searchable_tabs(s) {
            let mut hits = Vec::new();
            for sec in t.sections {
                for item in sec.items {
                    if mod_only && !item_is_modified(s, item) {
                        continue;
                    }
                    if !q.is_empty() {
                        let lbl = item_label(s, item, &presets).to_ascii_lowercase();
                        let key_match = match item {
                            Item::Opt(o) => s.opts[o].def.key.to_ascii_lowercase().contains(&q)
                                || s.opts[o].def.about.to_ascii_lowercase().contains(&q),
                            Item::Start(i) => super::extra::STARTS[i].key.to_ascii_lowercase().contains(&q),
                            Item::Bind(i) => mouse::CONTROLS.get(i).is_some_and(|m| m.key.to_ascii_lowercase().contains(&q)),
                            _ => false,
                        };
                        if !lbl.contains(&q) && !key_match {
                            continue;
                        }
                    }
                    hits.push(item);
                }
            }
            if !hits.is_empty() {
                secs.push((t.name, hits));
            }
        }
        return (tab_names, tab_idx, secs);
    }

    let secs = tab_list[tab_idx]
        .sections
        .iter()
        .map(|sec| (sec.title, sec.items.clone()))
        .collect();
    (tab_names, tab_idx, secs)
}

fn flat_items(secs: &[(&'static str, Vec<Item>)]) -> Vec<Item> {
    secs.iter().flat_map(|(_, items)| items.iter().copied()).collect()
}

fn apply_user_preset(s: &mut State, preset: &UserPresetEntry) {
    let mut applied = 0usize;
    let mut restart_needed = 0usize;
    for (key, val) in &preset.settings {
        if let Some(o) = s.opts.iter().position(|o| o.def.key == key)
            && s.opts[o].env.is_none()
            && let Some(pick) = super::parse(s.opts[o].def, val)
        {
            menu::change(s, o, pick);
            applied += 1;
            if matches!(s.opts[o].when(s.live), When::Start(_)) {
                restart_needed += 1;
            }
            continue;
        }
        if let Some(i) = super::extra::start(key)
            && !super::extra::fixed(i)
            && let Some(idx) = super::extra::STARTS[i].values.iter().position(|(v, _)| v.eq_ignore_ascii_case(val))
        {
            super::extra::set(s, i, idx);
            applied += 1;
        }
    }
    let detail = if restart_needed > 0 {
        format!("{applied} keys applied ({restart_needed} need relaunch)")
    } else {
        format!("{applied} settings applied live")
    };
    s.menu.note = Some(format!("Preset \"{}\": {detail}", preset.name));
    larp_gpu::overlay::toasts::push(
        format!("Preset: {}", preset.name),
        detail,
        larp_gpu::overlay::toasts::ToastKind::Gold,
    );
}

fn toggle_ab_compare(s: &mut State) {
    let Some(before) = s.menu.look.ab_before.clone() else {
        return;
    };
    if s.menu.look.ab_showing_before {
        // Restore user's live edits ("After")
        if let Some(after) = s.menu.look.ab_after.take() {
            for (o, pick) in after.into_iter().enumerate() {
                if o < s.opts.len() && s.opts[o].env.is_none() && s.opts[o].wanted != pick && !matches!(s.opts[o].when(s.live), When::Start(_)) {
                    menu::change(s, o, pick);
                }
            }
        }
        s.menu.look.ab_showing_before = false;
        larp_gpu::overlay::toasts::push("A/B Compare: Live", "Showing your current tweaks", larp_gpu::overlay::toasts::ToastKind::Gold);
    } else {
        // Save current live edits and temporarily restore pre-open snapshot ("Before")
        let after: Vec<Pick> = s.opts.iter().map(|o| o.wanted).collect();
        s.menu.look.ab_after = Some(after);
        for (o, pick) in before.into_iter().enumerate() {
            if o < s.opts.len() && s.opts[o].env.is_none() && s.opts[o].wanted != pick && !matches!(s.opts[o].when(s.live), When::Start(_)) {
                menu::change(s, o, pick);
            }
        }
        s.menu.look.ab_showing_before = true;
        larp_gpu::overlay::toasts::push("A/B Compare: Before", "Showing pre-open snapshot", larp_gpu::overlay::toasts::ToastKind::Info);
    }
}

fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
            if s.opts[o].env.is_some() {
                if let Some(var) = s.opts[o].def.env {
                    s.menu.note = Some(format!("Fixed by env {var}"));
                }
                return;
            }
            let max_i = s.opts[o].def.choices.len();
            let to = to.min(max_i);
            if menu::index(s.opts[o].wanted) != to {
                menu::change(s, o, menu::pick(to));
                let opt = &s.opts[o];
                let val_txt = opt.display_text(opt.wanted);
                if matches!(opt.when(s.live), When::Start(_)) {
                    larp_gpu::overlay::toasts::push(
                        format!("{} -> {val_txt}", opt.def.label),
                        "Restart required (click Apply & Relaunch)",
                        larp_gpu::overlay::toasts::ToastKind::Warn,
                    );
                } else {
                    larp_gpu::overlay::toasts::push(
                        opt.def.label,
                        format!("Applied: {val_txt}"),
                        larp_gpu::overlay::toasts::ToastKind::Gold,
                    );
                }
            }
        }
        Item::Text => {
            let to = to.min(TEXTS.len() - 1);
            menu::set_value(s, "text", (to != 1).then_some(TEXTS[to].0));
        }
        Item::DrawerSide => {
            let val = if to == 1 { "left" } else { "right" };
            menu::set_value(s, "drawer_side", (to != 0).then_some(val));
        }
        Item::OverlayMode => {
            let val = if to == 1 { "advanced" } else { "basic" };
            menu::set_value(s, "overlay_mode", (to != 0).then_some(val));
            s.menu.look.tab = 0;
            reset_scroll(s);
        }
        Item::Heap => {
            let mb = super::extra::HEAPS[to.min(super::extra::HEAPS.len() - 1)];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some("Could not launch elevated NVIDIA profile update.".to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::fixed(i) {
                s.menu.note = Some("Overridden by environment variable.".to_owned());
                return;
            }
            if super::extra::STARTS[i].key == "graphics_preset" {
                if to == 0 {
                    super::extra::apply_performance_preset(s);
                } else {
                    super::extra::restore_performance_preset(s);
                }
                return;
            }
            let max_i = super::extra::STARTS[i].values.len().saturating_sub(1);
            let to = to.min(max_i);
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::Console => {
            if menu::console_fixed() {
                s.menu.note = Some("Console profile fixed by --console flag.".to_owned());
                return;
            }
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::NativeBindings => {
            let all = crate::native_keys::NativePreset::ALL;
            let p = all[to.min(all.len() - 1)];
            if p != crate::native_keys::current_preset() {
                match crate::native_keys::set_preset(p) {
                    Ok(_) => {
                        let msg = format!("Native bindings -> {}", crate::native_keys::status_summary());
                        s.menu.note = Some(msg.clone());
                        larp_gpu::overlay::toasts::push("Native Keybinds", msg, larp_gpu::overlay::toasts::ToastKind::Gold);
                    }
                    Err(e) => s.menu.note = Some(format!("Failed to save bindings.ini: {e}")),
                }
            }
        }
        Item::ControlsProfile => {
            let all = mouse::Profile::ALL;
            let p = all[to.min(all.len() - 1)];
            if p != mouse::profile() {
                match mouse::set_profile(p) {
                    Ok(_) => {
                        let msg = format!("Controls profile -> {}", p.label());
                        s.menu.note = Some(msg.clone());
                        larp_gpu::overlay::toasts::push("Controls Profile", msg, larp_gpu::overlay::toasts::ToastKind::Gold);
                    }
                    Err(e) => s.menu.note = Some(format!("Failed to save controls.ini: {e}")),
                }
            }
        }
        Item::Bind(idx) => {
            menu::start_rebind(s, idx);
        }
        Item::ResetKeybinds => {
            if let Ok(_) = mouse::reset_defaults() {
                s.menu.note = Some("Controls reset to Standard PC defaults.".to_owned());
                larp_gpu::overlay::toasts::push("Keybinds Reset", "Restored Standard PC defaults", larp_gpu::overlay::toasts::ToastKind::Info);
            }
        }
        Item::EmergencyVramTrim => {
            let (before, after) = larp_gpu::cardmem::emergency_vram_trim();
            let freed = before.saturating_sub(after);
            let msg = format!("VRAM trim: {before} MB -> {after} MB (freed {freed} MB)");
            s.menu.note = Some(msg.clone());
            larp_gpu::overlay::toasts::push("Emergency VRAM Trim", msg, larp_gpu::overlay::toasts::ToastKind::Gold);
        }
        Item::BenchmarkToggle => {
            larp_gpu::overlay::bench::toggle(larp_gpu::overlay::bench::DEFAULT_DURATION_SECS);
            if larp_gpu::overlay::bench::is_recording() {
                s.menu.note = Some("Benchmark started (30s). Press F12 to stop early.".to_owned());
            } else {
                s.menu.note = Some("Benchmark stopped — saving JSON/CSV to logs/benchmarks/.".to_owned());
            }
        }
        Item::UserPreset(idx) => {
            let presets = load_user_presets(s);
            if let Some(p) = presets.get(idx) {
                apply_user_preset(s, p);
            }
        }
        Item::Export => {
            let msg = super::share::export(s);
            s.menu.note = Some(msg.clone());
            larp_gpu::overlay::toasts::push("Settings Exported", msg, larp_gpu::overlay::toasts::ToastKind::Gold);
        }
        Item::Import => {
            s.menu.note = Some(super::share::start_import(s));
        }
        Item::Restart => {
            if !super::extra::restart() {
                s.menu.note = Some("Restart failed — launch manually.".to_owned());
            }
        }
    }
}

fn step_item(s: &mut State, item: Item, back: bool, reset: bool) {
    match item {
        Item::Export | Item::Import | Item::Restart | Item::EmergencyVramTrim | Item::BenchmarkToggle | Item::ResetKeybinds | Item::UserPreset(_) => {
            if !reset {
                set_to(s, item, 0);
            }
        }
        Item::Bind(idx) => {
            if reset {
                if let Some(meta) = mouse::CONTROLS.get(idx) {
                    let _ = mouse::clear_control(meta.key);
                    s.menu.note = Some(format!("Cleared {}", meta.label));
                }
            } else {
                menu::start_rebind(s, idx);
            }
        }
        Item::NativeBindings => {
            let all = crate::native_keys::NativePreset::ALL;
            let now = all.iter().position(|&p| p == crate::native_keys::current_preset()).unwrap_or(0);
            let to = if reset { 0 } else if back { (now + all.len() - 1) % all.len() } else { (now + 1) % all.len() };
            set_to(s, item, to);
        }
        Item::ControlsProfile => {
            let all = mouse::Profile::ALL;
            let now = all.iter().position(|&p| p == mouse::profile()).unwrap_or(0);
            let to = if reset { 0 } else if back { (now + all.len() - 1) % all.len() } else { (now + 1) % all.len() };
            set_to(s, item, to);
        }
        Item::Text => {
            let now = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(1);
            let n = TEXTS.len();
            let to = if reset { 1 } else if back { (now + n - 1) % n } else { (now + 1) % n };
            set_to(s, item, to);
        }
        Item::DrawerSide => {
            let now = usize::from(drawer_anchor(s) == DrawerAnchor::Left);
            set_to(s, item, if reset { 0 } else { 1 - now });
        }
        Item::OverlayMode => {
            let now = usize::from(overlay_mode_is_advanced(s));
            set_to(s, item, if reset { 0 } else { 1 - now });
        }
        Item::Heap => {
            if !reset {
                let now = super::extra::asked().or(super::extra::heap().flatten());
                let idx = match now {
                    Some(1024) if !back => 1,
                    Some(2048) if back => 0,
                    _ => 0,
                };
                set_to(s, item, idx);
            }
        }
        Item::Start(i) if super::extra::STARTS[i].key == "graphics_preset" => {
            set_to(s, item, usize::from(reset || back));
        }
        Item::Start(i) => {
            let n = super::extra::STARTS[i].values.len();
            let now = super::extra::current(s, i);
            let to = if reset { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
            set_to(s, item, to);
        }
        Item::Console => {
            let now = usize::from(menu::series_s(s));
            set_to(s, item, if reset { 0 } else { 1 - now });
        }
        Item::KeyboardDriving => {
            let now = usize::from(mouse::keyboard_driving_wanted());
            set_to(s, item, if reset { 0 } else { 1 - now });
        }
        Item::Opt(o) => {
            let count = s.opts[o].def.choices.len() + 1;
            let now = menu::index(s.opts[o].wanted);
            let to = if reset { 0 } else if back { (now + count - 1) % count } else { (now + 1) % count };
            set_to(s, item, to);
        }
    }
}

pub(super) fn act_on(s: &mut State, act: u32) {
    // While typing in the search bar, ignore Q/E/F/Space shortcuts so text entry stays clean.
    if s.menu.look.search_focused {
        if act & BACK != 0 {
            if !s.menu.look.search.is_empty() {
                s.menu.look.search.clear();
            } else {
                s.menu.look.search_focused = false;
            }
            return;
        }
        if act & CONFIRM != 0 {
            s.menu.look.search_focused = false;
            return;
        }
        return;
    }

    if s.menu.look.peek {
        if act & BACK != 0 {
            s.menu.look.peek = false;
        } else if act & CONFIRM != 0 {
            toggle_ab_compare(s);
        }
        return;
    }

    let (tab_names, tab, secs) = visible_sections(s);
    let n = tab_names.len().max(1);
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = tab;
    let list = flat_items(&secs);
    let at = s.menu.look.row[tab].min(list.len().saturating_sub(1));
    s.menu.note = None;

    if s.menu.look.ask_reset {
        if act & CONFIRM != 0 {
            for item in &list {
                if let Item::Opt(o) = *item
                    && s.opts[o].env.is_none()
                {
                    menu::change(s, o, None);
                }
            }
            s.menu.look.ask_reset = false;
            larp_gpu::overlay::toasts::push("Tab Reset", "Options restored to defaults.", larp_gpu::overlay::toasts::ToastKind::Info);
        } else if act & BACK != 0 {
            s.menu.look.ask_reset = false;
        }
        return;
    }

    if act & UP != 0 && !list.is_empty() {
        s.menu.look.row[tab] = (at + list.len() - 1) % list.len();
        s.menu.look.expanded_dropdown = None;
    } else if act & DOWN != 0 && !list.is_empty() {
        s.menu.look.row[tab] = (at + 1) % list.len();
        s.menu.look.expanded_dropdown = None;
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
        reset_scroll(s);
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
        reset_scroll(s);
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        if let Some(&item) = list.get(at) {
            step_item(s, item, act & LEFT != 0, act & RESET != 0);
        }
    } else if act & BACK != 0 {
        if s.menu.look.expanded_dropdown.is_some() {
            s.menu.look.expanded_dropdown = None;
        } else if !s.menu.look.search.is_empty() {
            s.menu.look.search.clear();
            reset_scroll(s);
        } else if s.menu.look.modified_only {
            s.menu.look.modified_only = false;
            reset_scroll(s);
        } else {
            menu::close(s);
        }
    }
}

/// Live scroll position currently rendered by `drawer_paint_loop` (smooth easing).
static ANIM_SCROLL: AtomicU32 = AtomicU32::new(0);

fn anim_scroll() -> f32 {
    f32::from_bits(ANIM_SCROLL.load(Ordering::Relaxed))
}

fn set_anim_scroll(v: f32) {
    ANIM_SCROLL.store(v.to_bits(), Ordering::Relaxed);
}

fn reset_scroll(s: &mut State) {
    s.menu.look.scroll = 0.0;
    s.menu.look.target_scroll = 0.0;
    s.menu.look.expanded_dropdown = None;
    set_anim_scroll(0.0);
}

fn slider_index_from_x(px: f32, r: Rect, count: usize) -> usize {
    if count <= 1 {
        return 0;
    }
    let w = (r.x1 - r.x0).max(1.0);
    let frac = ((px - r.x0) / w).clamp(0.0, 1.0);
    (frac * (count - 1) as f32).round() as usize
}

/// Handles Win32 mouse & search text events while the F10 drawer is open.
pub fn handle_mouse(s: &mut State, ev: MouseEvent) -> bool {
    match ev {
        MouseEvent::Char(ch) => {
            if ch == '/' && !s.menu.look.search_focused {
                s.menu.look.search_focused = true;
                s.menu.look.peek = false;
                show(s);
                return true;
            }
            if s.menu.look.search_focused {
                if ch == '\u{08}' {
                    s.menu.look.search.pop();
                    reset_scroll(s);
                    show(s);
                } else if !ch.is_control() && s.menu.look.search.len() < 36 {
                    s.menu.look.search.push(ch);
                    reset_scroll(s);
                    show(s);
                }
                return true;
            }
            return false;
        }
        MouseEvent::KeyDown { vk, ctrl } => {
            if ctrl && vk == 0x46 /* Ctrl+F */ {
                s.menu.look.search_focused = true;
                s.menu.look.peek = false;
                show(s);
                return true;
            }
            if vk == 0x1B /* Esc */ && s.menu.look.search_focused {
                if !s.menu.look.search.is_empty() {
                    s.menu.look.search.clear();
                } else {
                    s.menu.look.search_focused = false;
                }
                reset_scroll(s);
                show(s);
                return true;
            }
            if vk == 0x0D /* Enter */ && s.menu.look.search_focused {
                s.menu.look.search_focused = false;
                show(s);
                return true;
            }
            return s.menu.look.search_focused;
        }
        MouseEvent::LeftUp => {
            let was = s.menu.look.dragging_slider.is_some() || s.menu.look.dragging_scrollbar;
            s.menu.look.dragging_slider = None;
            s.menu.look.dragging_scrollbar = false;
            return was;
        }
        _ => {}
    }

    let map = match HITMAP.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        Some(m) => m,
        None => return false,
    };
    let scale_pt = |x: i32, y: i32, cw: i32, ch: i32| -> (f32, f32) {
        let sx = if cw > 0 { map.out_w / cw as f32 } else { 1.0 };
        let sy = if ch > 0 { map.out_h / ch as f32 } else { 1.0 };
        (x as f32 * sx, y as f32 * sy)
    };

    match ev {
        MouseEvent::Move { x, y, client_w, client_h } => {
            let (px, py) = scale_pt(x, y, client_w, client_h);
            s.menu.look.pad = false;

            if s.menu.look.dragging_scrollbar
                && let Some(track) = map.scrollbar_track
            {
                let frac = ((py - track.y0) / (track.y1 - track.y0).max(1.0)).clamp(0.0, 1.0);
                let next = frac * map.max_scroll;
                if (next - anim_scroll()).abs() > 0.5 || (next - s.menu.look.target_scroll).abs() > 0.5 {
                    s.menu.look.scroll = next;
                    s.menu.look.target_scroll = next;
                    set_anim_scroll(next);
                    show(s);
                }
                return true;
            }

            if let Some(drag_row) = s.menu.look.dragging_slider
                && let Some(&(_, r, count)) = map.sliders.iter().find(|(i, _, _)| *i == drag_row)
            {
                let (_, _, secs) = visible_sections(s);
                let list = flat_items(&secs);
                if let Some(&item) = list.get(drag_row) {
                    let idx = slider_index_from_x(px, r, count);
                    set_to(s, item, idx);
                    show(s);
                }
                return true;
            }

            let prev_row = s.menu.look.hover_row;
            let prev_chip = s.menu.look.hover_chip;
            let prev_tab = s.menu.look.hover_tab;
            let prev_rel = s.menu.look.hover_relaunch;
            s.menu.look.hover_row = map.rows.iter().find(|(_, r)| r.contains(px, py)).map(|(i, _)| *i);
            s.menu.look.hover_chip = map
                .chips
                .iter()
                .chain(map.dropdown_items.iter())
                .find(|(_, _, r)| r.contains(px, py))
                .map(|(ri, ci, _)| (*ri, *ci));
            s.menu.look.hover_tab = map.tabs.iter().find(|(_, r)| r.contains(px, py)).map(|(i, _)| *i);
            s.menu.look.hover_relaunch = map.relaunch_btn.is_some_and(|r| r.contains(px, py));
            if prev_row != s.menu.look.hover_row
                || prev_chip != s.menu.look.hover_chip
                || prev_tab != s.menu.look.hover_tab
                || prev_rel != s.menu.look.hover_relaunch
            {
                show(s);
            }
            true
        }
        MouseEvent::LeftDown { x, y, client_w, client_h } => {
            let (px, py) = scale_pt(x, y, client_w, client_h);
            s.menu.look.pad = false;

            if map.peek_mode {
                if map.peek_restore_btn.is_some_and(|r| r.contains(px, py)) {
                    s.menu.look.peek = false;
                    show(s);
                    return true;
                }
                if map.peek_ab_btn.is_some_and(|r| r.contains(px, py)) {
                    toggle_ab_compare(s);
                    show(s);
                    return true;
                }
                return map.drawer.is_some_and(|r| r.contains(px, py));
            }

            if s.menu.look.ask_reset {
                if map.reset_yes.is_some_and(|r| r.contains(px, py)) {
                    act_on(s, CONFIRM);
                } else if map.reset_no.is_some_and(|r| r.contains(px, py)) {
                    s.menu.look.ask_reset = false;
                }
                show(s);
                return true;
            }
            if map.close_btn.is_some_and(|r| r.contains(px, py)) {
                menu::close(s);
                return true;
            }
            if map.search_clear_btn.is_some_and(|r| r.contains(px, py)) {
                s.menu.look.search.clear();
                s.menu.look.search_focused = false;
                reset_scroll(s);
                show(s);
                return true;
            }
            if map.search_box.is_some_and(|r| r.contains(px, py)) {
                s.menu.look.search_focused = true;
                show(s);
                return true;
            }
            s.menu.look.search_focused = false;

            if map.modified_btn.is_some_and(|r| r.contains(px, py)) {
                s.menu.look.modified_only = !s.menu.look.modified_only;
                reset_scroll(s);
                show(s);
                return true;
            }
            if map.peek_btn.is_some_and(|r| r.contains(px, py)) {
                s.menu.look.peek = true;
                show(s);
                return true;
            }
            if map.mode_basic.is_some_and(|r| r.contains(px, py)) {
                set_to(s, Item::OverlayMode, 0);
                show(s);
                return true;
            }
            if map.mode_advanced.is_some_and(|r| r.contains(px, py)) {
                set_to(s, Item::OverlayMode, 1);
                show(s);
                return true;
            }
            if map.relaunch_btn.is_some_and(|r| r.contains(px, py)) {
                if !super::extra::restart() {
                    s.menu.note = Some("Restart failed — launch manually.".to_owned());
                    show(s);
                }
                return true;
            }
            if let Some((ti, _)) = map.tabs.iter().find(|(_, r)| r.contains(px, py)) {
                s.menu.look.tab = *ti;
                s.menu.look.search.clear();
                s.menu.look.modified_only = false;
                reset_scroll(s);
                show(s);
                return true;
            }
            if let Some(track) = map.scrollbar_track
                && track.contains(px, py)
            {
                s.menu.look.dragging_scrollbar = true;
                let frac = ((py - track.y0) / (track.y1 - track.y0).max(1.0)).clamp(0.0, 1.0);
                let next = frac * map.max_scroll;
                s.menu.look.scroll = next;
                s.menu.look.target_scroll = next;
                set_anim_scroll(next);
                show(s);
                return true;
            }

            let (tab_names, tab, secs) = visible_sections(s);
            let list = flat_items(&secs);
            s.menu.look.row.resize(tab_names.len().max(1), 0);

            // 1. Boolean pill toggle switch
            if let Some(&(row_idx, _, next_idx)) = map.toggles.iter().find(|(_, r, _)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = None;
                if let Some(&item) = list.get(row_idx) {
                    set_to(s, item, next_idx);
                    show(s);
                }
                return true;
            }
            // 2. Expanded dropdown option click (selects value & collapses)
            if let Some(&(row_idx, choice_idx, _)) = map.dropdown_items.iter().find(|(_, _, r)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = None;
                if let Some(&item) = list.get(row_idx) {
                    set_to(s, item, choice_idx);
                    show(s);
                }
                return true;
            }
            // 3. Dropdown selector button click (expands / collapses inline option grid)
            if let Some(&(row_idx, _)) = map.dropdown_toggles.iter().find(|(_, r)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = if s.menu.look.expanded_dropdown == Some(row_idx) {
                    None
                } else {
                    Some(row_idx)
                };
                show(s);
                return true;
            }
            // 4. Direct segmented chip click (selects exact option immediately)
            if let Some(&(row_idx, choice_idx, _)) = map.chips.iter().find(|(_, _, r)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = None;
                if let Some(&item) = list.get(row_idx) {
                    set_to(s, item, choice_idx);
                    show(s);
                }
                return true;
            }
            // 5. Slider track click & drag start
            if let Some(&(row_idx, r, count)) = map.sliders.iter().find(|(_, r, _)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = None;
                s.menu.look.dragging_slider = Some(row_idx);
                if let Some(&item) = list.get(row_idx) {
                    let idx = slider_index_from_x(px, r, count);
                    set_to(s, item, idx);
                    show(s);
                }
                return true;
            }
            // 6. Action / keybind button click
            if let Some(&(row_idx, _)) = map.actions.iter().find(|(_, r)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                s.menu.look.expanded_dropdown = None;
                if let Some(&item) = list.get(row_idx) {
                    set_to(s, item, 0);
                    show(s);
                }
                return true;
            }
            // 7. Clicking row label ONLY selects it (expands inline help) without mutating value
            if let Some(&(row_idx, _)) = map.rows.iter().find(|(_, r)| r.contains(px, py)) {
                s.menu.look.row[tab] = row_idx;
                if s.menu.look.expanded_dropdown != Some(row_idx) {
                    s.menu.look.expanded_dropdown = None;
                }
                show(s);
                return true;
            }
            s.menu.look.expanded_dropdown = None;
            map.drawer.is_some_and(|r| r.contains(px, py))
        }
        MouseEvent::RightDown => {
            if s.menu.look.peek {
                s.menu.look.peek = false;
                show(s);
            } else if s.menu.look.ask_reset {
                s.menu.look.ask_reset = false;
                show(s);
            } else if s.menu.look.expanded_dropdown.is_some() {
                s.menu.look.expanded_dropdown = None;
                show(s);
            } else {
                menu::close(s);
            }
            true
        }
        MouseEvent::Wheel { delta } => {
            if map.peek_mode {
                return false;
            }
            let step = if delta > 0 { -84.0 } else { 84.0 };
            s.menu.look.scroll = anim_scroll().clamp(0.0, map.max_scroll.max(0.0));
            s.menu.look.target_scroll = (s.menu.look.target_scroll + step).clamp(0.0, map.max_scroll.max(0.0));
            show(s);
            true
        }
        MouseEvent::LeftUp | MouseEvent::Char(_) | MouseEvent::KeyDown { .. } => false,
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Control {
    Toggle {
        on: bool,
        off_idx: usize,
        on_idx: usize,
    },
    Chips {
        selected: usize,
        default_idx: Option<usize>,
    },
    Dropdown {
        selected: usize,
        default_idx: Option<usize>,
        expanded: bool,
    },
    Slider {
        selected: usize,
        count: usize,
    },
    Action,
    Keybind {
        listening: bool,
    },
}

fn toggle_pair(values: &[String]) -> Option<(usize, usize)> {
    if values.len() != 2 {
        return None;
    }
    let a = values[0].trim().to_ascii_lowercase();
    let b = values[1].trim().to_ascii_lowercase();
    match (a.as_str(), b.as_str()) {
        ("off", "on") | ("disabled", "enabled") => Some((0, 1)),
        ("on", "off") | ("enabled", "disabled") => Some((1, 0)),
        _ => None,
    }
}

fn classify_choice_control(
    values: &[String],
    selected: usize,
    default_idx: Option<usize>,
    is_slider: bool,
    expanded: bool,
) -> Control {
    if let Some((off_idx, on_idx)) = toggle_pair(values) {
        return Control::Toggle {
            on: selected == on_idx,
            off_idx,
            on_idx,
        };
    }
    if is_slider && values.len() >= 5 {
        return Control::Slider { selected, count: values.len() };
    }
    if values.len() >= 5 {
        return Control::Dropdown { selected, default_idx, expanded };
    }
    Control::Chips { selected, default_idx }
}

#[derive(Clone)]
enum Line {
    Heading(String),
    Row {
        index: usize,
        label: String,
        value: String,
        values: Vec<String>,
        control: Control,
        dim: bool,
        pending: bool,
        modified: bool,
    },
}

#[derive(Clone)]
struct View {
    anchor: DrawerAnchor,
    advanced: bool,
    pipeline_badge: String,
    fg_cap_note: Option<String>,
    tabs: Vec<String>,
    tab: usize,
    lines: Vec<Line>,
    picked: usize,
    hover_row: Option<usize>,
    hover_chip: Option<(usize, usize)>,
    hover_tab: Option<usize>,
    hover_relaunch: bool,
    scroll: f32,
    target_scroll: f32,
    help_badge: String,
    help_badge_warn: bool,
    help_text: String,
    status_line: String,
    pending_any: bool,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    text_scale: f32,
    search: String,
    search_focused: bool,
    modified_only: bool,
    peek: bool,
    ab_showing_before: bool,
}

const TEXTS: [(&str, &str, f32); 4] = [
    ("small", "Compact", 0.92),
    ("medium", "Standard", 1.00),
    ("large", "Large", 1.12),
    ("xlarge", "Extra Large", 1.22),
];

fn text_size(s: &State) -> (&'static str, &'static str, f32) {
    let kept = menu::value(s, "text");
    TEXTS.iter().copied().find(|t| Some(t.0) == kept.as_deref()).unwrap_or(TEXTS[1])
}

pub(super) fn text_name(s: &State) -> &'static str {
    text_size(s).0
}

pub(super) fn text_names() -> Vec<&'static str> {
    TEXTS.iter().map(|t| t.0).collect()
}

fn heap_name(mb: Option<u32>) -> String {
    match mb {
        Some(mb) => format!("{mb} MiB"),
        None => "512 MiB".to_owned(),
    }
}

fn start_label(key: &str) -> &'static str {
    match key {
        "display_mode" => "Display Mode",
        "stretch" => "Stretch Ultrawide",
        "perf_overlay" => "Startup Perf HUD",
        "panel_shown" => "Perf HUD (F9)",
        "panel_corner" => "HUD Corner",
        "panel_scale" => "HUD Scale",
        "panel_opacity" => "HUD Opacity",
        "ui_theme" => "Overlay Theme",
        "panel_graph" => "HUD Frametime Graph",
        "panel_sensors" => "HUD GPU Sensors",
        "panel_vram_pools" => "HUD VRAM Pools",
        "panel_engine_stats" => "HUD Engine Stats",
        "panel_small_detail" => "Pill Extra Detail",
        "advisor" => "Advisor Hints",
        "sensitivity" => "Mouse Sensitivity",
        "invert_y" => "Invert Mouse Y",
        "wheel_invert" => "Invert Scroll",
        "vehicle_auto_center" => "Vehicle Auto-Center",
        "controls" => "Controls Mode",
        "prompts" => "Button Prompts",
        "ds_triggers" => "Adaptive Triggers",
        "graphics_preset" => "Quick Perf Preset",
        "fg_backend" => "FG Backend",
        "fg_hudless" => "FG HUD-less UI",
        "fg_target" => "FG Target FPS",
        "fg_min_fps" => "FG Min Base FPS",
        "mfg_unlocker" => "MFG Unlocker",
        "frame_warp" => "Frame Warp (Reflex 2)",
        "hdr" => "Native HDR",
        "hdr_paper_white" => "HDR Paper White",
        "hdr_max_nits" => "HDR Peak Nits",
        "rt_ultra" => "RT Ultra Tier",
        "rt_experimental" => "RT Experimental",
        "rt_gi_ultra" => "Unlock Ultra GI",
        "sun_shadows_above_medium" => "Sun Shadows > Med",
        "rt_probes" => "RT GI Probes",
        "aniso_16" => "Anisotropic 16x",
        "hair_shadows" => "Hair Tile Shadows",
        "water_disturber_order" => "Water Disturber",
        "vrs_mode" => "Hardware VRS",
        "ui_half" => "Half-Size UI Targets",
        "weather_fix" => "Weather Fix",
        "weather_mode" => "Weather Mode",
        "weather_variance" => "Weather Variance",
        "stream_budget" => "Stream Pool Budget",
        "card_budget" => "VRAM Budget Override",
        "crash_dred" => "D3D12 DRED Diag",
        "crash_minidump" => "Crash Minidump",
        "no_letterbox" => "No Cutscene Bars",
        "aim_vignette" => "Aim / ADS Vignette",
        "fg_camera" => "FG Camera Mode",
        "dlss_rr_mask" => "RR Mask Mode",
        "rr_sanitize_color" => "RR Firefly Guard",
        "beer_rr" => "Beer RR (Raw Refl.)",
        "sun_rr" => "RR Sun Shadows",
        "host_bounded_reap" => "Bounded COM Reaper",
        "mixed_input" => "Mixed-Input Switch",
        "ds_touchpad_map" => "Touchpad Map Pan",
        "ds_ps5_feel" => "DualSense PS5 Feel",
        _ => "Setting",
    }
}

fn short_chip_text(s: &str) -> String {
    if let Some(inner) = s.strip_prefix("default (").and_then(|x| x.strip_suffix(')')) {
        if inner.len() <= 10 {
            return format!("Auto ({inner})");
        }
        return "Auto".to_owned();
    }
    if s.starts_with("title (") && s.ends_with(')') {
        return "Title".to_owned();
    }
    s.to_owned()
}

fn view(s: &State) -> View {
    let advanced = overlay_mode_is_advanced(s);
    let presets = load_user_presets(s);
    let (tab_names, tab, secs) = visible_sections(s);
    let list = flat_items(&secs);
    let at = s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0usize;

    // Check restart-pending globally across all options so the banner always stays accurate.
    let mut pending_any = s.opts.iter().any(|o| o.env.is_none() && o.wanted != o.running && matches!(o.when(s.live), When::Start(_)))
        || (!menu::console_fixed() && menu::series_s(s) != (crate::console::current() == crate::console::Console::SeriesS))
        || (mouse::keyboard_driving_wanted() != crate::vehicle::keyboard_driving())
        || super::extra::asked().is_some_and(|a| Some(Some(a)) != super::extra::heap());

    let rebind_idx = menu::rebind_control_idx(s);

    for (sec_title, items) in &secs {
        lines.push(Line::Heading(sec_title.to_ascii_uppercase()));
        for item in items {
            if n == at {
                picked = lines.len();
            }
            let row_idx = n;
            n += 1;
            let built = match *item {
                Item::Export => Line::Row {
                    index: row_idx,
                    label: "Export Preset (.ini)".into(),
                    value: "Export".into(),
                    values: vec!["Export".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                    modified: false,
                },
                Item::Import => Line::Row {
                    index: row_idx,
                    label: "Import Preset (.ini)".into(),
                    value: "Browse…".into(),
                    values: vec!["Browse…".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                    modified: false,
                },
                Item::Restart => Line::Row {
                    index: row_idx,
                    label: "Relaunch Game".into(),
                    value: "Relaunch".into(),
                    values: vec!["Relaunch".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                    modified: false,
                },
                Item::EmergencyVramTrim => {
                    let (used, bud) = larp_gpu::cardmem::vram_used_budget_mb();
                    let label = if bud > 0 {
                        format!("Emergency VRAM Trim ({used}/{bud} MB)")
                    } else {
                        "Emergency VRAM Trim".into()
                    };
                    Line::Row {
                        index: row_idx,
                        label,
                        value: "Trim Now".into(),
                        values: vec!["Trim Now".into()],
                        control: Control::Action,
                        dim: false,
                        pending: false,
                        modified: false,
                    }
                }
                Item::BenchmarkToggle => {
                    let rec = larp_gpu::overlay::bench::status();
                    Line::Row {
                        index: row_idx,
                        label: "Timed Benchmark (F12)".into(),
                        value: match rec {
                            Some((el, tgt)) => format!("Stop ({el}/{tgt}s)"),
                            None => "Start 30s".into(),
                        },
                        values: vec![],
                        control: Control::Action,
                        dim: false,
                        pending: false,
                        modified: rec.is_some(),
                    }
                }
                Item::UserPreset(idx) => {
                    let name = presets.get(idx).map_or_else(|| "User Preset".into(), |p| p.name.clone());
                    Line::Row {
                        index: row_idx,
                        label: name,
                        value: "Apply".into(),
                        values: vec!["Apply".into()],
                        control: Control::Action,
                        dim: false,
                        pending: false,
                        modified: false,
                    }
                }
                Item::NativeBindings => {
                    let all = crate::native_keys::NativePreset::ALL;
                    let cur = all.iter().position(|&p| p == crate::native_keys::current_preset()).unwrap_or(0);
                    let values: Vec<String> = all.iter().map(|p| p.label().to_owned()).collect();
                    Line::Row {
                        index: row_idx,
                        label: "Native Key Preset".into(),
                        value: values[cur].clone(),
                        values,
                        control: Control::Chips { selected: cur, default_idx: Some(0) },
                        dim: false,
                        pending: false,
                        modified: cur != 0,
                    }
                }
                Item::ControlsProfile => {
                    let all = mouse::Profile::ALL;
                    let cur = all.iter().position(|&p| p == mouse::profile()).unwrap_or(0);
                    let values: Vec<String> = all.iter().map(|p| p.label().to_owned()).collect();
                    Line::Row {
                        index: row_idx,
                        label: "Controls Profile".into(),
                        value: values[cur].clone(),
                        values,
                        control: Control::Chips { selected: cur, default_idx: Some(0) },
                        dim: false,
                        pending: false,
                        modified: cur != 0,
                    }
                }
                Item::Bind(idx) => {
                    let meta = mouse::CONTROLS[idx];
                    let listening = rebind_idx == Some(idx);
                    let val = if listening {
                        "Press key…".into()
                    } else {
                        mouse::binding_text(meta.key).unwrap_or_else(|| "Unbound".into())
                    };
                    Line::Row {
                        index: row_idx,
                        label: meta.label.to_owned(),
                        value: val,
                        values: vec![],
                        control: Control::Keybind { listening },
                        dim: false,
                        pending: false,
                        modified: false,
                    }
                }
                Item::ResetKeybinds => Line::Row {
                    index: row_idx,
                    label: "Reset All Keybinds".into(),
                    value: "Reset".into(),
                    values: vec!["Reset".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                    modified: false,
                },
                Item::DrawerSide => {
                    let left = usize::from(drawer_anchor(s) == DrawerAnchor::Left);
                    Line::Row {
                        index: row_idx,
                        label: "Drawer Position".into(),
                        value: if left == 1 { "Left".into() } else { "Right".into() },
                        values: vec!["Right".into(), "Left".into()],
                        control: Control::Chips { selected: left, default_idx: Some(0) },
                        dim: false,
                        pending: false,
                        modified: left != 0,
                    }
                }
                Item::OverlayMode => {
                    let idx = usize::from(advanced);
                    Line::Row {
                        index: row_idx,
                        label: "Settings View".into(),
                        value: if advanced { "Advanced".into() } else { "Basic".into() },
                        values: vec!["Basic".into(), "Advanced".into()],
                        control: Control::Chips { selected: idx, default_idx: Some(0) },
                        dim: false,
                        pending: false,
                        modified: advanced,
                    }
                }
                Item::KeyboardDriving => {
                    let on = usize::from(mouse::keyboard_driving_wanted());
                    let pending = (on != 0) != crate::vehicle::keyboard_driving();
                    pending_any |= pending;
                    Line::Row {
                        index: row_idx,
                        label: "Keyboard Driving".into(),
                        value: if on == 1 { "On".into() } else { "Off".into() },
                        values: vec!["Off".into(), "On".into()],
                        control: Control::Toggle { on: on == 1, off_idx: 0, on_idx: 1 },
                        dim: false,
                        pending,
                        modified: on != 0,
                    }
                }
                Item::Text => {
                    let cur = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(1);
                    Line::Row {
                        index: row_idx,
                        label: "Overlay Text Size".into(),
                        value: TEXTS[cur].1.into(),
                        values: TEXTS.iter().map(|x| x.1.into()).collect(),
                        control: Control::Chips { selected: cur, default_idx: Some(1) },
                        dim: false,
                        pending: false,
                        modified: cur != 1,
                    }
                }
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    let cur = super::extra::HEAPS.iter().position(|&mb| Some(Some(mb)) == shown).unwrap_or(0);
                    Line::Row {
                        index: row_idx,
                        label: "NVIDIA Shader Heap".into(),
                        value: shown.map_or_else(|| "Unknown".into(), heap_name),
                        values: super::extra::HEAPS.iter().map(|&mb| heap_name(Some(mb))).collect(),
                        control: Control::Chips { selected: cur, default_idx: None },
                        dim: read.is_none(),
                        pending,
                        modified: pending,
                    }
                }
                Item::Console => {
                    let is_s = usize::from(menu::series_s(s));
                    let running_s = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && (is_s == 1) != running_s;
                    pending_any |= pending;
                    Line::Row {
                        index: row_idx,
                        label: "Console Profile".into(),
                        value: if is_s == 1 { "Series S".into() } else { "Series X".into() },
                        values: vec!["Series X".into(), "Series S".into()],
                        control: Control::Chips { selected: is_s, default_idx: Some(0) },
                        dim: menu::console_fixed(),
                        pending,
                        modified: pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let cur = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let expanded = s.menu.look.expanded_dropdown == Some(row_idx);
                    let control = if fixed {
                        Control::Chips { selected: cur, default_idx: Some(0) }
                    } else {
                        classify_choice_control(&values, cur, Some(0), is_slider_key(o.key), expanded)
                    };
                    Line::Row {
                        index: row_idx,
                        label: start_label(o.key).to_owned(),
                        value: values[cur].clone(),
                        values,
                        control,
                        dim: fixed,
                        pending: false,
                        modified: cur != 0,
                    }
                }
                Item::Opt(o) => {
                    let opt = &s.opts[o];
                    let label = opt.def.label.to_owned();
                    match &opt.env {
                        Some((text, _)) => Line::Row {
                            index: row_idx,
                            label,
                            value: format!("{text} (env)"),
                            values: vec![format!("{text} (env)")],
                            control: Control::Chips { selected: 0, default_idx: None },
                            dim: true,
                            pending: false,
                            modified: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(short_chip_text(&opt.display_text(None)))
                                .chain((0..opt.def.choices.len()).map(|i| short_chip_text(&opt.display_text(Some(i)))))
                                .collect();
                            let sel = menu::index(opt.wanted);
                            let expanded = s.menu.look.expanded_dropdown == Some(row_idx);
                            let control = classify_choice_control(
                                &values,
                                sel,
                                Some(0),
                                is_slider_key(opt.def.key),
                                expanded,
                            );
                            let pending = opt.wanted != opt.running && matches!(opt.when(s.live), When::Start(_));
                            pending_any |= pending;
                            Line::Row {
                                index: row_idx,
                                label,
                                value: opt.display_text(opt.wanted),
                                values,
                                control,
                                dim: false,
                                pending,
                                modified: opt.wanted.is_some(),
                            }
                        }
                    }
                }
            };
            lines.push(built);
        }
    }

    let (help_badge, help_badge_warn, help_text, status_line) = match list.get(at) {
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            let live_note = super::ours_status(opt.def.target);
            let (badge, warn, when_txt) = match opt.when(s.live) {
                When::Now => ("LIVE", false, "Applies immediately while playing."),
                When::Reset => ("LIVE RESET", false, "Applies immediately with clean renderer reset."),
                When::Start(why) => ("RELAUNCH", true, why),
            };
            (
                badge.to_owned(),
                warn,
                opt.def.about.to_owned(),
                if live_note.is_empty() { when_txt.to_owned() } else { live_note },
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let live_ok = o.key.starts_with("panel_")
                || o.key == "ui_theme"
                || matches!(o.key, "display_mode" | "sensitivity" | "invert_y" | "wheel_invert" | "vehicle_auto_center" | "graphics_preset");
            let desc = if live_ok {
                "Updates immediately and two-way syncs with Jinx Launcher via settings.ini."
            } else {
                "Saved to settings.ini [jinx]; click Apply & Relaunch to activate."
            };
            (
                if live_ok { "LIVE" } else { "RELAUNCH" }.to_owned(),
                !live_ok,
                desc.to_owned(),
                String::new(),
            )
        }
        Some(Item::Bind(_)) => (
            "LIVE BIND".into(),
            false,
            "Click button or press Enter, then press any key or Mouse3-5. Esc cancels, Delete clears.".into(),
            format!("Saved live to {}", mouse::controls_path().file_name().unwrap_or_default().to_string_lossy()),
        ),
        Some(Item::EmergencyVramTrim) => (
            "INSTANT".into(),
            false,
            "Immediately evicts idle card heaps and kept streamed mip caches to recover VRAM headroom.".into(),
            String::new(),
        ),
        Some(Item::BenchmarkToggle) => (
            "30s RUN".into(),
            false,
            "Captures 30s frametime, 1%/0.1% lows, hitches, and peak VRAM into logs/benchmarks/.".into(),
            "Compare saved runs A vs B inside Jinx Launcher -> Telemetry.".into(),
        ),
        Some(Item::UserPreset(_)) => (
            "PRESET".into(),
            false,
            "Applies your saved Jinx Launcher user preset live to this session.".into(),
            String::new(),
        ),
        Some(Item::Console) => (
            "RELAUNCH".into(),
            true,
            "Switches target console memory/GPU profile between Series X and Series S.".into(),
            "Restart required to switch profile.".into(),
        ),
        Some(Item::Restart) => (
            "ACTION".into(),
            false,
            "Cleanly exits and asks Jinx Launcher to relaunch with your updated settings.ini.".into(),
            String::new(),
        ),
        _ => (
            "SYNCED".into(),
            false,
            "Click any option chip directly, drag sliders, or press / to search across all tabs.".into(),
            String::new(),
        ),
    };

    let up_badge = larp_gpu::dlss::active_badge();
    let fg_badge = larp_gpu::dlssfg::active_badge();
    let pipeline_badge = match fg_badge {
        Some(fg) => format!("{up_badge}  ·  {fg}"),
        None => up_badge,
    };
    let fg_cap_note = larp_gpu::xefg::capped().map(|(req, cap)| {
        format!("XeFG {req}x capped -> {cap}x")
    });

    View {
        anchor: drawer_anchor(s),
        advanced,
        pipeline_badge,
        fg_cap_note,
        tabs: tab_names,
        tab,
        lines,
        picked,
        hover_row: s.menu.look.hover_row,
        hover_chip: s.menu.look.hover_chip,
        hover_tab: s.menu.look.hover_tab,
        hover_relaunch: s.menu.look.hover_relaunch,
        scroll: s.menu.look.scroll,
        target_scroll: s.menu.look.target_scroll,
        help_badge,
        help_badge_warn,
        help_text,
        status_line,
        pending_any,
        foot_note: s.menu.note.clone(),
        pad: s.menu.look.pad,
        ask_reset: s.menu.look.ask_reset,
        text_scale: text_size(s).2,
        search: s.menu.look.search.clone(),
        search_focused: s.menu.look.search_focused,
        modified_only: s.menu.look.modified_only,
        peek: s.menu.look.peek,
        ab_showing_before: s.menu.look.ab_showing_before,
    }
}

// ------------------------------------------------------------------ Background Drawer Painter

struct PaintJob {
    view: View,
    out_w: u32,
    out_h: u32,
}

static DRAWER_PAINTER: OnceLock<Mutex<Sender<PaintJob>>> = OnceLock::new();

fn drawer_sender() -> &'static Mutex<Sender<PaintJob>> {
    DRAWER_PAINTER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<PaintJob>();
        let _ = std::thread::Builder::new()
            .name("larp-drawer-paint".into())
            .spawn(move || drawer_paint_loop(rx));
        Mutex::new(tx)
    })
}

fn drawer_paint_loop(rx: Receiver<PaintJob>) {
    let mut cached_canvas: Option<Canvas> = None;
    let mut active_job: Option<PaintJob> = None;
    let mut cur_scroll: f32 = 0.0;

    loop {
        let mut received = false;
        if active_job.is_none() {
            match rx.recv() {
                Ok(j) => {
                    cur_scroll = j.view.scroll;
                    active_job = Some(j);
                    received = true;
                }
                Err(_) => return,
            }
        } else {
            match rx.recv_timeout(Duration::from_millis(16)) {
                Ok(j) => {
                    cur_scroll = j.view.scroll;
                    active_job = Some(j);
                    received = true;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }

        // Latest-wins coalescing: fast mouse wheel or hover never queues stale frames.
        while let Ok(newer) = rx.try_recv() {
            cur_scroll = newer.view.scroll;
            active_job = Some(newer);
            received = true;
        }

        if !super::menu_open() {
            active_job = None;
            continue;
        }

        let Some(job) = active_job.as_mut() else {
            continue;
        };

        let target = job.view.target_scroll;
        let diff = target - cur_scroll;
        let animating = if diff.abs() >= 0.75 {
            cur_scroll += diff * 0.35;
            true
        } else {
            cur_scroll = target;
            false
        };
        job.view.scroll = cur_scroll;
        set_anim_scroll(cur_scroll);

        // Skip redundant repaint if timeout fired without actual scroll movement.
        if !received && !animating && diff.abs() < 0.01 {
            active_job = None;
            continue;
        }

        let anchor = job.view.anchor;
        if let Some((w, h, pixels)) = paint_with_cache(&job.view, job.out_w, job.out_h, &mut cached_canvas) {
            if !super::menu_open() {
                active_job = None;
                continue;
            }
            // Clamp eased scroll if list height shrank (e.g. collapsed dropdown or filter).
            let max_s = HITMAP
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .map_or(0.0, |m| m.max_scroll);
            if cur_scroll > max_s {
                cur_scroll = max_s;
                job.view.scroll = cur_scroll;
                job.view.target_scroll = job.view.target_scroll.min(max_s);
                set_anim_scroll(cur_scroll);
            }

            let buf = Arc::new((w, h, pixels));
            let painted_for = (job.out_w, job.out_h);
            let job_view = job.view.clone();
            larp_gpu::overlay::show_painted_drawer(
                Arc::new(move |cur_w, cur_h| {
                    if (cur_w, cur_h) != painted_for && cur_w >= 320 && cur_h >= 200 {
                        // Resolution changed mid-open: request one async repaint at the new size.
                        if let Ok(tx) = drawer_sender().lock() {
                            let _ = tx.send(PaintJob {
                                view: job_view.clone(),
                                out_w: cur_w,
                                out_h: cur_h,
                            });
                        }
                    }
                    Some((buf.0, buf.1, buf.2.clone()))
                }),
                anchor,
            );
        }

        if !animating || (target - cur_scroll).abs() < 0.75 {
            cur_scroll = target.min(cur_scroll.max(target));
            active_job = None;
        }
    }
}

pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    let (out_w, out_h) = larp_gpu::overlay::output_size();
    if let Ok(tx) = drawer_sender().lock() {
        let _ = tx.send(PaintJob { view: v, out_w, out_h });
    }
    true
}

// ------------------------------------------------------------------ Jinx Carbon Supersampled Canvas

type Rgb = (u8, u8, u8);

#[inline]
const fn to_rgb(c: [u8; 3]) -> Rgb {
    (c[0], c[1], c[2])
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Face {
    Ui,
    Mono,
}

impl Face {
    fn family(self) -> &'static str {
        static UI_FAMILY: OnceLock<&'static str> = OnceLock::new();
        static MONO_FAMILY: OnceLock<&'static str> = OnceLock::new();
        match self {
            Face::Ui => UI_FAMILY.get_or_init(|| pick_face(&["Segoe UI Variable Text", "Segoe UI"])),
            Face::Mono => MONO_FAMILY.get_or_init(|| pick_face(&["Cascadia Mono", "Consolas"])),
        }
    }
}

fn pick_face(candidates: &[&'static str]) -> &'static str {
    let dc = unsafe { CreateCompatibleDC(std::ptr::null_mut()) };
    if dc.is_null() {
        return candidates[candidates.len() - 1];
    }
    let mut chosen = candidates[candidates.len() - 1];
    for &cand in candidates {
        let wide: Vec<u16> = cand.encode_utf16().chain([0]).collect();
        let f = unsafe { CreateFontW(-24, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, wide.as_ptr()) };
        if !f.is_null() {
            let old = unsafe { SelectObject(dc, f) };
            let mut buf = [0u16; 64];
            let n = unsafe { GetTextFaceW(dc, buf.len() as i32, buf.as_mut_ptr()) };
            unsafe {
                SelectObject(dc, old);
                DeleteObject(f);
            }
            if n > 0 {
                let got = String::from_utf16_lossy(&buf[..n as usize]).trim_end_matches('\0').to_owned();
                if got.eq_ignore_ascii_case(cand)
                    || (cand.starts_with("Segoe UI Variable") && got.starts_with("Segoe UI Variable"))
                {
                    chosen = cand;
                    break;
                }
            }
        }
    }
    unsafe { DeleteDC(dc) };
    chosen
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
    fn CreateDIBSection(
        hdc: *mut c_void,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, object: *mut c_void) -> *mut c_void;
    fn DeleteObject(object: *mut c_void) -> i32;
    #[allow(clippy::too_many_arguments)]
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
    fn GetTextFaceW(hdc: *mut c_void, count: i32, name: *mut u16) -> i32;
    fn GdiFlush() -> i32;
}

/// `(Face, size_q4 = (px * 4.0).round(), weight)`
type Font = (Face, u32, i32);

#[inline]
fn font(face: Face, px: f32, weight: i32) -> Font {
    let q4 = (px.max(6.0) * 4.0).round() as u32;
    (face, q4, weight)
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct TextKey {
    face: Face,
    size_q4: u32,
    weight: i32,
    text: String,
}

struct TextMask {
    w: i32,
    h: i32,
    alpha: Vec<u8>,
}

struct ScratchDib {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
}

impl ScratchDib {
    fn new(w: i32, h: i32) -> Option<Self> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w,
                height: -h,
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
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            SetBkMode(dc, 1);
            SetTextColor(dc, 0x00FF_FFFF);
            Some(Self {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }

    fn clear_region(&mut self, rw: i32, rh: i32) {
        let cw = rw.min(self.w).max(0) as usize;
        let ch = rh.min(self.h).max(0) as usize;
        let stride = self.w as usize * 4;
        unsafe {
            GdiFlush();
            let slice = std::slice::from_raw_parts_mut(self.bits, stride * self.h as usize);
            for row in 0..ch {
                let off = row * stride;
                slice[off..off + cw * 4].fill(0);
            }
        }
    }
}

impl Drop for ScratchDib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Canvas {
    px: Vec<u8>,
    w: i32,
    h: i32,
    clip_y: Option<(i32, i32)>,
    scratch: Option<ScratchDib>,
    fonts: HashMap<(Face, u32, i32), *mut c_void>,
    masks: HashMap<TextKey, Arc<TextMask>>,
}

// SAFETY: `Canvas` is owned exclusively by the single `larp-drawer-paint` worker thread (or local in tests).
unsafe impl Send for Canvas {}

const MAX_TEXT_CACHE: usize = 3000;

impl Canvas {
    fn new(w: u32, h: u32) -> Option<Canvas> {
        let scratch = ScratchDib::new(1280, 144)?;
        Some(Canvas {
            px: vec![0u8; (w * h * 4) as usize],
            w: w as i32,
            h: h as i32,
            clip_y: None,
            scratch: Some(scratch),
            fonts: HashMap::new(),
            masks: HashMap::with_capacity(512),
        })
    }

    fn resize(&mut self, w: u32, h: u32) {
        self.w = w as i32;
        self.h = h as i32;
        self.px.resize((w * h * 4) as usize, 0);
        self.clip_y = None;
    }

    fn px(&mut self) -> &mut [u8] {
        &mut self.px
    }

    /// Ensures we have a 2× supersampled GDI font handle cached for `key`.
    fn font_2x(&mut self, key: Font) -> *mut c_void {
        *self.fonts.entry(key).or_insert_with(|| {
            let h2x = -((key.1 as f32 * 0.5).round().max(12.0) as i32);
            let name: Vec<u16> = key.0.family().encode_utf16().chain([0]).collect();
            unsafe { CreateFontW(h2x, 0, 0, 0, key.2, 0, 0, 0, 1, 0, 0, 4, 0, name.as_ptr()) }
        })
    }

    fn rasterize_mask(&mut self, text: &str, fkey: Font) -> Arc<TextMask> {
        if text.is_empty() {
            return Arc::new(TextMask { w: 0, h: 0, alpha: Vec::new() });
        }
        let key = TextKey {
            face: fkey.0,
            size_q4: fkey.1,
            weight: fkey.2,
            text: text.to_owned(),
        };
        if let Some(hit) = self.masks.get(&key) {
            return hit.clone();
        }
        if self.masks.len() >= MAX_TEXT_CACHE {
            self.masks.clear();
        }

        let f = self.font_2x(fkey);
        let wide: Vec<u16> = text.encode_utf16().collect();

        let (sw, sh) = {
            let Some(sc) = self.scratch.as_ref() else {
                return Arc::new(TextMask { w: 0, h: 0, alpha: Vec::new() });
            };
            let mut sz = GdiSize { cx: 0, cy: 0 };
            unsafe {
                SelectObject(sc.dc, f);
                GetTextExtentPoint32W(sc.dc, wide.as_ptr(), wide.len() as i32, &mut sz);
            }
            (sz.cx.max(1) + 4, sz.cy.max(1) + 4)
        };

        // Even dimensions for clean 2x2 box downsample
        let rw = (sw + 1) & !1;
        let rh = (sh + 1) & !1;

        if self.scratch.as_ref().is_none_or(|s| s.w < rw || s.h < rh) {
            let nw = rw.max(self.scratch.as_ref().map_or(1280, |s| s.w)).min(4096);
            let nh = rh.max(self.scratch.as_ref().map_or(144, |s| s.h)).min(512);
            self.scratch = ScratchDib::new(nw, nh);
        }

        let Some(sc) = self.scratch.as_mut() else {
            return Arc::new(TextMask { w: 0, h: 0, alpha: Vec::new() });
        };
        let cw = rw.min(sc.w);
        let ch = rh.min(sc.h);
        sc.clear_region(cw, ch);

        unsafe {
            SelectObject(sc.dc, f);
            SetBkMode(sc.dc, 1);
            SetTextColor(sc.dc, 0x00FF_FFFF);
            TextOutW(sc.dc, 1, 1, wide.as_ptr(), wide.len() as i32);
            GdiFlush();
        }

        let out_w = (cw / 2).max(1);
        let out_h = (ch / 2).max(1);
        let mut alpha = vec![0u8; (out_w * out_h) as usize];
        let stride = sc.w as usize * 4;
        let src = unsafe { std::slice::from_raw_parts(sc.bits, stride * sc.h as usize) };

        for oy in 0..out_h as usize {
            let sy0 = oy * 2 * stride;
            let sy1 = sy0 + stride;
            for ox in 0..out_w as usize {
                let sx0 = ox * 8;
                let lum = |off: usize| -> u32 {
                    (u32::from(src[off]) + u32::from(src[off + 1]) + u32::from(src[off + 2])) / 3
                };
                let sum = lum(sy0 + sx0) + lum(sy0 + sx0 + 4) + lum(sy1 + sx0) + lum(sy1 + sx0 + 4);
                alpha[oy * out_w as usize + ox] = (sum / 4) as u8;
            }
        }

        let mask = Arc::new(TextMask { w: out_w, h: out_h, alpha });
        self.masks.insert(key, mask.clone());
        mask
    }

    fn measure(&mut self, text: &str, fkey: Font) -> (f32, f32) {
        if text.is_empty() {
            return (0.0, 0.0);
        }
        let m = self.rasterize_mask(text, fkey);
        (m.w as f32, m.h as f32)
    }

    fn width(&mut self, text: &str, fkey: Font) -> f32 {
        self.measure(text, fkey).0
    }

    fn text(&mut self, x: f32, mid: f32, text: &str, fkey: Font, rgb: Rgb) {
        self.text_a(x, mid, text, fkey, rgb, 1.0);
    }

    fn text_a(&mut self, x: f32, mid: f32, text: &str, fkey: Font, rgb: Rgb, alpha_scale: f32) {
        if text.is_empty() || alpha_scale <= 0.0 {
            return;
        }
        let mask = self.rasterize_mask(text, fkey);
        let ox = x.round() as i32;
        let oy = (mid - mask.h as f32 * 0.5).round() as i32;
        let (w, h, clip) = (self.w, self.h, self.clip_y);
        let px = &mut self.px;

        let mut my0 = 0;
        let mut my1 = mask.h;
        if let Some((cy0, cy1)) = clip {
            my0 = my0.max(cy0 - oy);
            my1 = my1.min(cy1 - oy);
        }
        my0 = my0.max(-oy);
        my1 = my1.min(h - oy);
        if my0 >= my1 {
            return;
        }
        let mx0 = (-ox).max(0);
        let mx1 = mask.w.min(w - ox);
        for my in my0..my1 {
            let py = oy + my;
            let row_off = (my * mask.w) as usize;
            for mx in mx0..mx1 {
                let cov = mask.alpha[row_off + mx as usize];
                if cov == 0 {
                    continue;
                }
                let a = (f32::from(cov) / 255.0) * alpha_scale;
                Self::put(px, w, h, clip, ox + mx, py, rgb, a);
            }
        }
    }

    fn text_center(&mut self, cx: f32, mid: f32, text: &str, fkey: Font, rgb: Rgb) {
        let w = self.width(text, fkey);
        self.text(cx - w * 0.5, mid, text, fkey, rgb);
    }

    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
        if room <= 4.0 {
            return String::new();
        }
        if self.width(text, font) <= room {
            return text.to_owned();
        }
        let chars: Vec<char> = text.chars().collect();
        for n in (0..chars.len()).rev() {
            let cut = chars[..n].iter().collect::<String>().trim_end().to_owned() + "…";
            if self.width(&cut, font) <= room {
                return cut;
            }
        }
        String::new()
    }

    fn wrap(&mut self, text: &str, font: Font, room: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut cur = String::new();
        for word in text.split_whitespace() {
            let cand = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
            if !cur.is_empty() && self.width(&cand, font) > room {
                lines.push(cur);
                cur = word.to_owned();
            } else {
                cur = cand;
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        lines
    }

    #[inline]
    fn put(px: &mut [u8], w: i32, h: i32, clip_y: Option<(i32, i32)>, x: i32, y: i32, (r, g, b): Rgb, a: f32) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        if let Some((cy0, cy1)) = clip_y
            && (y < cy0 || y >= cy1)
        {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        if p[3] == 0 {
            p[0] = b;
            p[1] = g;
            p[2] = r;
            p[3] = (255.0 * a).round().clamp(1.0, 255.0) as u8;
        } else {
            p[0] = mix(p[0], b, a);
            p[1] = mix(p[1], g, a);
            p[2] = mix(p[2], r, a);
            let old = f32::from(p[3]);
            p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
        }
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32) {
        let (w, h, clip) = (self.w, self.h, self.clip_y);
        let px = self.px();
        let mut iy0 = (y0.floor() as i32).max(0);
        let mut iy1 = (y1.ceil() as i32).min(h);
        if let Some((cy0, cy1)) = clip {
            iy0 = iy0.max(cy0);
            iy1 = iy1.min(cy1);
        }
        let ix0 = (x0.floor() as i32).max(0);
        let ix1 = (x1.ceil() as i32).min(w);
        for y in iy0..iy1 {
            for x in ix0..ix1 {
                Self::put(px, w, h, clip, x, y, rgb, a);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rounded(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, fill: Rgb, alpha: f32, border: Option<(Rgb, f32)>) {
        let (w, h, clip) = (self.w, self.h, self.clip_y);
        let px = self.px();
        let rw = (x1 - x0).max(1.0);
        let rh = (y1 - y0).max(1.0);
        let rr = r.min(rw * 0.5).min(rh * 0.5);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hx = rw * 0.5 - rr;
        let hy = rh * 0.5 - rr;
        let mut py0 = (y0.floor() as i32 - 1).max(0);
        let mut py1 = (y1.ceil() as i32 + 1).min(h);
        if let Some((cy0, cy1)) = clip {
            py0 = py0.max(cy0);
            py1 = py1.min(cy1);
        }
        let px0 = (x0.floor() as i32 - 1).max(0);
        let px1 = (x1.ceil() as i32 + 1).min(w);
        for py in py0..py1 {
            let fy = py as f32 + 0.5;
            let dy = (fy - cy).abs() - hy;
            for p_x in px0..px1 {
                let fx = p_x as f32 + 0.5;
                let dx = (fx - cx).abs() - hx;
                let sdf = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - rr;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                if cov > 0.0 {
                    Self::put(px, w, h, clip, p_x, py, fill, alpha * cov);
                    if let Some((bc, ba)) = border {
                        let inner = (0.5 - (sdf + 1.0)).clamp(0.0, 1.0);
                        let ring = (cov - inner).clamp(0.0, 1.0);
                        if ring > 0.0 {
                            Self::put(px, w, h, clip, p_x, py, bc, ba * ring);
                        }
                    }
                }
            }
        }
    }

    fn export_rgba(&mut self) -> Vec<[u8; 4]> {
        self.px()
            .chunks_exact(4)
            .map(|p| [p[2], p[1], p[0], p[3]])
            .collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
        }
    }
}

#[inline]
fn mix(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

#[inline]
fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (mix(a.0, b.0, t), mix(a.1, b.1, t), mix(a.2, b.2, t))
}

// ------------------------------------------------------------------ Procedural SDF Vector Icons

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Icon {
    Sliders,
    Monitor,
    Sparkles,
    Gauge,
    Keyboard,
    Zap,
    Sun,
    Cpu,
    Layers,
    Shadow,
    Grid,
    Droplet,
    Search,
    Filter,
    Eye,
    Close,
    ChevronDown,
    ChevronRight,
    RotateCcw,
}

fn tab_icon_meta(name: &str) -> (Icon, &'static str) {
    match name {
        "UPSCALING" => (Icon::Sliders, "UPSCALE"),
        "DISPLAY" => (Icon::Monitor, "DISPLAY"),
        "VISUALS" => (Icon::Sparkles, "VISUALS"),
        "HUD & TOOLS" => (Icon::Gauge, "TOOLS"),
        "KEYBINDS" => (Icon::Keyboard, "KEYS"),
        "FG & RT" => (Icon::Zap, "FG/RT"),
        "RENODX HDR" => (Icon::Sun, "HDR"),
        "MEMORY" => (Icon::Cpu, "MEM"),
        "QUALITY" => (Icon::Layers, "QUAL"),
        "SHADOWS" => (Icon::Shadow, "SHDW"),
        "TEXTURES" => (Icon::Grid, "TEX"),
        "WATER" => (Icon::Droplet, "WATR"),
        _ => (Icon::Layers, "TAB"),
    }
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let h = ((pax * bax + pay * bay) / (bax * bax + bay * bay).max(1e-6)).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn sd_circle(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
}

#[inline]
fn sd_ring(px: f32, py: f32, cx: f32, cy: f32, r: f32, half_t: f32) -> f32 {
    sd_circle(px, py, cx, cy, r).abs() - half_t
}

#[inline]
fn sd_round_box(px: f32, py: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (px - cx).abs() - (hw - r);
    let dy = (py - cy).abs() - (hh - r);
    (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r
}

fn icon_sdf(icon: Icon, u: f32, v: f32, sw: f32) -> f32 {
    let seg = |ax, ay, bx, by| sd_segment(u, v, ax, ay, bx, by) - sw;
    match icon {
        Icon::Sliders => {
            let mut d = seg(-0.72, -0.45, 0.72, -0.45);
            d = d.min(seg(-0.72, 0.0, 0.72, 0.0));
            d = d.min(seg(-0.72, 0.45, 0.72, 0.45));
            d = d.min(sd_circle(u, v, -0.25, -0.45, 0.19));
            d = d.min(sd_circle(u, v, 0.30, 0.0, 0.19));
            d.min(sd_circle(u, v, -0.10, 0.45, 0.19))
        }
        Icon::Monitor => {
            let mut d = sd_round_box(u, v, 0.0, -0.12, 0.72, 0.48, 0.12).abs() - sw;
            d = d.min(seg(0.0, 0.36, 0.0, 0.64));
            d.min(seg(-0.36, 0.64, 0.36, 0.64))
        }
        Icon::Sparkles => {
            // 4-point star + small accent star
            let big = ((u * 1.1).abs().powf(0.55) + ((v + 0.02) * 1.1).abs().powf(0.55)) - 0.85;
            let s1 = big * 0.62;
            let s2 = sd_circle(u, v, 0.56, -0.52, 0.14);
            let s3 = seg(0.56, -0.74, 0.56, -0.30).min(seg(0.34, -0.52, 0.78, -0.52));
            s1.min(s2).min(s3)
        }
        Icon::Gauge => {
            let ring = sd_ring(u, v, 0.0, 0.10, 0.66, sw);
            let arc = if v > 0.44 { ring + 0.5 } else { ring };
            let needle = seg(0.0, 0.12, 0.38, -0.28);
            let hub = sd_circle(u, v, 0.0, 0.12, 0.14);
            arc.min(needle).min(hub)
        }
        Icon::Keyboard => {
            let mut d = sd_round_box(u, v, 0.0, 0.0, 0.78, 0.48, 0.12).abs() - sw;
            for &kx in &[-0.45, -0.15, 0.15, 0.45] {
                d = d.min(sd_circle(u, v, kx, -0.16, 0.075));
            }
            d.min(seg(-0.34, 0.20, 0.34, 0.20))
        }
        Icon::Zap => {
            let a = seg(0.14, -0.74, -0.42, 0.05);
            let b = seg(-0.42, 0.05, 0.08, 0.05);
            let c = seg(0.08, 0.05, -0.14, 0.74);
            let e = seg(-0.14, 0.74, 0.44, -0.06);
            let f = seg(0.44, -0.06, -0.04, -0.06);
            let g = seg(-0.04, -0.06, 0.14, -0.74);
            a.min(b).min(c).min(e).min(f).min(g)
        }
        Icon::Sun => {
            let mut d = sd_ring(u, v, 0.0, 0.0, 0.32, sw);
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sa, ca) = ang.sin_cos();
                d = d.min(seg(ca * 0.54, sa * 0.54, ca * 0.76, sa * 0.76));
            }
            d
        }
        Icon::Cpu => {
            let mut d = sd_round_box(u, v, 0.0, 0.0, 0.44, 0.44, 0.08).abs() - sw;
            d = d.min(sd_round_box(u, v, 0.0, 0.0, 0.18, 0.18, 0.03));
            for &p in &[-0.22, 0.22] {
                d = d.min(seg(p, -0.44, p, -0.72));
                d = d.min(seg(p, 0.44, p, 0.72));
                d = d.min(seg(-0.44, p, -0.72, p));
                d = d.min(seg(0.44, p, 0.72, p));
            }
            d
        }
        Icon::Layers => {
            let top = seg(0.0, -0.58, 0.66, -0.22)
                .min(seg(0.66, -0.22, 0.0, 0.14))
                .min(seg(0.0, 0.14, -0.66, -0.22))
                .min(seg(-0.66, -0.22, 0.0, -0.58));
            let mid = seg(-0.62, 0.16, 0.0, 0.48).min(seg(0.0, 0.48, 0.62, 0.16));
            let bot = seg(-0.62, 0.42, 0.0, 0.72).min(seg(0.0, 0.72, 0.62, 0.42));
            top.min(mid).min(bot)
        }
        Icon::Shadow => {
            let outer = sd_ring(u, v, 0.0, 0.0, 0.62, sw);
            let half = sd_circle(u, v, 0.0, 0.0, 0.56).max(-u);
            outer.min(half)
        }
        Icon::Grid => {
            let mut d = sd_round_box(u, v, 0.0, 0.0, 0.60, 0.60, 0.10).abs() - sw;
            d = d.min(seg(-0.60, 0.0, 0.60, 0.0));
            d.min(seg(0.0, -0.60, 0.0, 0.60))
        }
        Icon::Droplet => {
            let bot = sd_ring(u, v, 0.0, 0.22, 0.44, sw);
            let left = seg(-0.39, 0.02, 0.0, -0.68);
            let right = seg(0.39, 0.02, 0.0, -0.68);
            let clip = if v < 0.02 { bot + 0.5 } else { bot };
            clip.min(left).min(right)
        }
        Icon::Search => {
            let lens = sd_ring(u, v, -0.14, -0.14, 0.44, sw);
            let handle = seg(0.18, 0.18, 0.64, 0.64);
            lens.min(handle)
        }
        Icon::Filter => {
            let a = seg(-0.66, -0.42, 0.66, -0.42);
            let b = seg(-0.42, 0.02, 0.42, 0.02);
            let c = seg(-0.18, 0.46, 0.18, 0.46);
            a.min(b).min(c)
        }
        Icon::Eye => {
            let top = sd_segment(u, v, -0.72, 0.0, 0.0, -0.44).min(sd_segment(u, v, 0.0, -0.44, 0.72, 0.0)) - sw;
            let bot = sd_segment(u, v, -0.72, 0.0, 0.0, 0.44).min(sd_segment(u, v, 0.0, 0.44, 0.72, 0.0)) - sw;
            let pupil = sd_circle(u, v, 0.0, 0.0, 0.20);
            top.min(bot).min(pupil)
        }
        Icon::Close => seg(-0.48, -0.48, 0.48, 0.48).min(seg(0.48, -0.48, -0.48, 0.48)),
        Icon::ChevronDown => seg(-0.48, -0.22, 0.0, 0.28).min(seg(0.0, 0.28, 0.48, -0.22)),
        Icon::ChevronRight => seg(-0.22, -0.48, 0.28, 0.0).min(seg(0.28, 0.0, -0.22, 0.48)),
        Icon::RotateCcw => {
            let ring = sd_ring(u, v, 0.0, 0.04, 0.52, sw);
            let gap = if u < 0.0 && v < -0.24 { ring + 0.5 } else { ring };
            let head = seg(-0.56, -0.18, -0.20, -0.18).min(seg(-0.56, -0.18, -0.56, -0.54));
            gap.min(head)
        }
    }
}

fn draw_icon(c: &mut Canvas, icon: Icon, cx: f32, cy: f32, sz: f32, rgb: Rgb, alpha: f32) {
    let half = sz * 0.5;
    let inv = 1.0 / half.max(1.0);
    let sw = 0.088;
    let aa = (1.15 * inv).max(0.06);
    let (w, h, clip) = (c.w, c.h, c.clip_y);
    let px = c.px();
    let mut py0 = ((cy - half - 1.5).floor() as i32).max(0);
    let mut py1 = ((cy + half + 1.5).ceil() as i32).min(h);
    if let Some((cy0, cy1)) = clip {
        py0 = py0.max(cy0);
        py1 = py1.min(cy1);
    }
    let px0 = ((cx - half - 1.5).floor() as i32).max(0);
    let px1 = ((cx + half + 1.5).ceil() as i32).min(w);
    for py in py0..py1 {
        let v = (py as f32 + 0.5 - cy) * inv;
        for p_x in px0..px1 {
            let u = (p_x as f32 + 0.5 - cx) * inv;
            let d = icon_sdf(icon, u, v, sw);
            let cov = ((aa * 0.5 - d) / aa).clamp(0.0, 1.0);
            if cov > 0.0 {
                Canvas::put(px, w, h, clip, p_x, py, rgb, alpha * cov);
            }
        }
    }
}

struct ChipLayout {
    inline: bool,
    /// `(choice_index, rel_x, rel_y, w, h)` relative to row `(row_x0, ry0)`
    items: Vec<(usize, f32, f32, f32, f32)>,
    trough: Option<(f32, f32, f32, f32)>,
    body_h: f32,
}

fn layout_chips(
    c: &mut Canvas,
    values: &[String],
    f_chip: Font,
    row_w: f32,
    k: f32,
) -> ChipLayout {
    let chip_h = 22.0 * k;
    let gap_x = 2.0 * k;
    let pad_x = 10.0 * k;
    let trough_pad = 3.0 * k;
    let inner_pad = 12.0 * k;
    let max_chip_w = (row_w - inner_pad * 2.0 - trough_pad * 2.0).max(52.0 * k);

    let widths: Vec<f32> = values
        .iter()
        .map(|v| (c.width(v, f_chip) + pad_x * 2.0).clamp(32.0 * k, max_chip_w))
        .collect();
    let total_pills: f32 = widths.iter().sum::<f32>() + gap_x * widths.len().saturating_sub(1) as f32;
    let trough_w = total_pills + trough_pad * 2.0;
    let trough_h = chip_h + trough_pad * 2.0;

    // Inline recessed segmented control on the right when compact enough.
    if values.len() <= 4 && trough_w <= row_w * 0.56 {
        let body_h = 38.0 * k;
        let tx0 = row_w - inner_pad - trough_w;
        let ty0 = (body_h - trough_h) * 0.5;
        let mut items = Vec::with_capacity(values.len());
        let mut x = tx0 + trough_pad;
        let y = ty0 + trough_pad;
        for (i, &w) in widths.iter().enumerate() {
            items.push((i, x, y, w, chip_h));
            x += w + gap_x;
        }
        return ChipLayout {
            inline: true,
            items,
            trough: Some((tx0, ty0, tx0 + trough_w, ty0 + trough_h)),
            body_h,
        };
    }

    // Stacked segmented grid below the label when options are wider.
    let gap_grid_x = 4.0 * k;
    let gap_grid_y = 4.0 * k;
    let start_x = inner_pad + trough_pad;
    let right_limit = row_w - inner_pad - trough_pad;
    let mut items = Vec::with_capacity(values.len());
    let mut x = start_x;
    let mut y = 28.0 * k + trough_pad;
    for (i, &w) in widths.iter().enumerate() {
        if x > start_x && x + w > right_limit {
            x = start_x;
            y += chip_h + gap_grid_y;
        }
        items.push((i, x, y, w, chip_h));
        x += w + gap_grid_x;
    }
    let bot = y + chip_h + trough_pad;
    ChipLayout {
        inline: false,
        items,
        trough: Some((inner_pad, 28.0 * k, row_w - inner_pad, bot)),
        body_h: bot + 8.0 * k,
    }
}

fn layout_dropdown_grid(
    c: &mut Canvas,
    values: &[String],
    f_chip: Font,
    row_w: f32,
    k: f32,
) -> (Vec<(usize, f32, f32, f32, f32)>, f32) {
    let inner_pad = 12.0 * k;
    let box_pad = 5.0 * k;
    let gap_x = 4.0 * k;
    let gap_y = 4.0 * k;
    let item_h = 22.0 * k;
    let avail = (row_w - inner_pad * 2.0 - box_pad * 2.0).max(80.0 * k);
    let widths: Vec<f32> = values
        .iter()
        .map(|v| (c.width(v, f_chip) + 18.0 * k).clamp(38.0 * k, avail))
        .collect();
    let mut items = Vec::with_capacity(values.len());
    let mut x = inner_pad + box_pad;
    let mut y = box_pad;
    let limit = inner_pad + box_pad + avail;
    for (i, &w) in widths.iter().enumerate() {
        if x > inner_pad + box_pad && x + w > limit {
            x = inner_pad + box_pad;
            y += item_h + gap_y;
        }
        items.push((i, x, y, w, item_h));
        x += w + gap_x;
    }
    (items, y + item_h + box_pad)
}

fn paint_peek(v: &View, out_w: u32, out_h: u32, cache: &mut Option<Canvas>) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let pal: Palette = theme::palette();
    let bg_top = to_rgb(pal.bg_top);
    let elevated = to_rgb(pal.elevated);
    let border_strong = to_rgb(pal.border_strong);
    let text_primary = to_rgb(pal.text);
    let ink = to_rgb(pal.ink);
    let accent = to_rgb(pal.accent);
    let cta_ink = to_rgb(pal.cta_ink);
    let warn = to_rgb(pal.warn);

    let k = (out_h as f32 / 1080.0).max(0.60);
    let pw = (324.0 * k).round() as u32;
    let ph = (44.0 * k).round() as u32;
    match cache.as_mut() {
        Some(c) if c.w == pw as i32 && c.h == ph as i32 => {}
        Some(c) => c.resize(pw, ph),
        None => *cache = Canvas::new(pw, ph),
    }
    let c = cache.as_mut()?;
    c.clip_y = None;
    c.px().fill(0);

    let offset_x = match v.anchor {
        DrawerAnchor::Right => (out_w.saturating_sub(pw)) as f32,
        DrawerAnchor::Left => 0.0,
        DrawerAnchor::Center => ((out_w.saturating_sub(pw)) / 2) as f32,
    };
    let offset_y = ((out_h.saturating_sub(ph)) / 2) as f32;

    c.rounded(0.5, 0.5, pw as f32 - 0.5, ph as f32 - 0.5, 10.0 * k, bg_top, 0.84, Some((border_strong, 0.85)));
    let f_btn = font(Face::Ui, 12.5 * k, 600);
    let pad = 6.0 * k;
    let bh = ph as f32 - pad * 2.0;
    let b1_w = 148.0 * k;
    c.rounded(pad, pad, pad + b1_w, pad + bh, 7.0 * k, accent, 0.96, None);
    draw_icon(c, Icon::Eye, pad + 18.0 * k, pad + bh * 0.5, 13.0 * k, cta_ink, 0.95);
    c.text(pad + 30.0 * k, pad + bh * 0.5, "Restore Drawer", f_btn, cta_ink);

    let b2_x0 = pad + b1_w + 6.0 * k;
    let b2_x1 = pw as f32 - pad;
    let ab_bg = if v.ab_showing_before { warn } else { elevated };
    let ab_fg = if v.ab_showing_before { ink } else { text_primary };
    let ab_bdr = if v.ab_showing_before { None } else { Some((border_strong, 0.8)) };
    c.rounded(b2_x0, pad, b2_x1, pad + bh, 7.0 * k, ab_bg, 0.96, ab_bdr);
    let ab_lbl = if v.ab_showing_before { "A/B: Before" } else { "A/B: Live" };
    c.text_center((b2_x0 + b2_x1) * 0.5, pad + bh * 0.5, ab_lbl, f_btn, ab_fg);

    let hits = HitMap {
        drawer: Some(Rect { x0: offset_x, y0: offset_y, x1: offset_x + pw as f32, y1: offset_y + ph as f32 }),
        out_w: out_w as f32,
        out_h: out_h as f32,
        peek_mode: true,
        peek_restore_btn: Some(Rect {
            x0: offset_x + pad,
            y0: offset_y + pad,
            x1: offset_x + pad + b1_w,
            y1: offset_y + pad + bh,
        }),
        peek_ab_btn: Some(Rect {
            x0: offset_x + b2_x0,
            y0: offset_y + pad,
            x1: offset_x + b2_x1,
            y1: offset_y + pad + bh,
        }),
        ..Default::default()
    };
    *HITMAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(hits);
    Some((pw, ph, c.export_rgba()))
}

fn paint_with_cache(v: &View, out_w: u32, out_h: u32, cache: &mut Option<Canvas>) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if out_w < 320 || out_h < 200 {
        return None;
    }
    if v.peek {
        return paint_peek(v, out_w, out_h, cache);
    }

    let k = (out_h as f32 / 1080.0).max(0.58);
    let pal: Palette = theme::palette();
    let bg_top = to_rgb(pal.bg_top);
    let bg_bot = to_rgb(pal.bg_bot);
    let surface = to_rgb(pal.surface);
    let elevated = to_rgb(pal.elevated);
    let well = to_rgb(pal.well);
    let border = to_rgb(pal.border);
    let border_strong = to_rgb(pal.border_strong);
    let text_primary = to_rgb(pal.text);
    let text_sec = to_rgb(pal.text_sec);
    let muted = to_rgb(pal.muted);
    let ink = to_rgb(pal.ink);
    let accent = to_rgb(pal.accent);
    let accent_hi = to_rgb(pal.accent_hi);
    let accent_dim = to_rgb(pal.accent_dim);
    let cta_ink = to_rgb(pal.cta_ink);
    let ok = to_rgb(pal.ok);
    let warn = to_rgb(pal.warn);

    let ts = v.text_scale;
    // Spacious command drawer with 56px slim icon rail + ~384-504px content column.
    let dw = ((out_w as f32 * 0.31).clamp(440.0 * k, 560.0 * k)).round() as u32;
    let dh = out_h;
    match cache.as_mut() {
        Some(c) if c.w == dw as i32 && c.h == dh as i32 => {}
        Some(c) => c.resize(dw, dh),
        None => *cache = Canvas::new(dw, dh),
    }
    let c = cache.as_mut()?;
    c.clip_y = None;

    let offset_x = match v.anchor {
        DrawerAnchor::Right => (out_w - dw) as f32,
        DrawerAnchor::Left => 0.0,
        DrawerAnchor::Center => ((out_w - dw) / 2) as f32,
    };

    let mut hits = HitMap {
        drawer: Some(Rect { x0: offset_x, y0: 0.0, x1: offset_x + dw as f32, y1: dh as f32 }),
        out_w: out_w as f32,
        out_h: out_h as f32,
        ..Default::default()
    };
    let to_screen = |x0: f32, y0: f32, x1: f32, y1: f32| Rect {
        x0: offset_x + x0,
        y0,
        x1: offset_x + x1,
        y1,
    };

    // Translucent Carbon glass backdrop (~80% alpha) so GPU Dual-Kawase blur shines through.
    {
        let alpha = 204u8;
        let fh = (dh.max(2) - 1) as f32;
        let px = c.px();
        for y in 0..dh as usize {
            let col = mix_rgb(bg_top, bg_bot, y as f32 / fh);
            for x in 0..dw as usize {
                let i = (y * dw as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
            }
        }
    }

    // Subtle darkened backing strip for the slim 56px vertical icon rail.
    let rail_w = (56.0 * k).round();
    c.rect(0.0, 0.0, rail_w, dh as f32, to_rgb(pal.bg_void), 0.36);
    c.rect(rail_w, 0.0, rail_w + 1.0, dh as f32, border, 0.90);

    // Crisp 1px specular inner edge along the game-facing edge of the drawer.
    let spec_x = if v.anchor == DrawerAnchor::Left { dw as f32 - 1.0 } else { 0.0 };
    c.rect(spec_x, 0.0, spec_x + 1.0, dh as f32, (255, 255, 255), 0.12);

    let f_brand = font(Face::Ui, 13.5 * k * ts, 700);
    let f_sub = font(Face::Ui, 11.5 * k * ts, 500);
    let f_mono = font(Face::Mono, 11.0 * k * ts, 500);
    let f_rail = font(Face::Ui, 8.6 * k, 600);
    let f_sec = font(Face::Ui, 10.5 * k * ts, 700);
    let f_label = font(Face::Ui, 13.0 * k * ts, 500);
    let f_chip = font(Face::Ui, 11.2 * k * ts, 600);
    let f_help = font(Face::Ui, 11.2 * k * ts, 400);
    let f_hint = font(Face::Mono, 9.6 * k, 400);

    // Slim Left Icon Rail (56px wide, 44x40px targets auto-compacted on small heights)
    let filtering = !v.search.trim().is_empty() || v.modified_only;
    let rail_top = 12.0 * k;
    let rail_bot = dh as f32 - 12.0 * k;
    let tab_count = v.tabs.len().max(1);
    let avail_rail_h = (rail_bot - rail_top).max(120.0);
    let step_h = (45.0 * k).min(avail_rail_h / tab_count as f32);
    let btn_h = (40.0 * k).min((step_h - 3.0 * k).max(26.0 * k));
    let btn_w = (44.0 * k).min(rail_w - 8.0 * k);
    let btn_x0 = (rail_w - btn_w) * 0.5;
    let icon_sz = if btn_h < 34.0 * k { 13.0 * k } else { 15.0 * k };
    let show_micro = btn_h >= 33.0 * k;

    for (i, tname) in v.tabs.iter().enumerate() {
        let (icon, short_lbl) = tab_icon_meta(tname);
        let ry0 = rail_top + i as f32 * step_h;
        let ry1 = ry0 + btn_h;
        let active = !filtering && i == v.tab;
        let hov = v.hover_tab == Some(i);

        if active {
            c.rounded(btn_x0, ry0, btn_x0 + btn_w, ry1, 7.0 * k, elevated, 0.96, Some((border_strong, 0.7)));
            c.rounded(1.5 * k, ry0 + 7.0 * k, 4.0 * k, ry1 - 7.0 * k, 1.5 * k, accent, 1.0, None);
        } else if hov {
            c.rounded(btn_x0, ry0, btn_x0 + btn_w, ry1, 7.0 * k, surface, 0.85, None);
        }

        let ic_col = if active { text_primary } else if hov { text_primary } else { text_sec };
        let ic_y = if show_micro { ry0 + btn_h * 0.36 } else { (ry0 + ry1) * 0.5 };
        draw_icon(c, icon, rail_w * 0.5, ic_y, icon_sz, ic_col, if active { 1.0 } else { 0.82 });
        if show_micro {
            let lbl_col = if active { text_primary } else if hov { text_sec } else { muted };
            let fit = c.fitted(short_lbl, f_rail, btn_w + 4.0 * k);
            c.text_center(rail_w * 0.5, ry1 - 7.5 * k, &fit, f_rail, lbl_col);
        }
        hits.tabs.push((i, to_screen(btn_x0, ry0, btn_x0 + btn_w, ry1)));
    }

    // Content column geometry (right of rail divider)
    let pad = rail_w + 15.0 * k;
    let right = dw as f32 - 14.0 * k;
    let content_w = (right - pad).max(180.0 * k);
    let mut y = 0.0;

    // Header (44px): accent dot + JINX / ACTIVE TAB + Basic|Pro segmented switch + Close
    let hdr_h = 44.0 * k;
    let hdr_mid = hdr_h * 0.5;
    let dot_r = 3.0 * k;
    c.rounded(pad, hdr_mid - dot_r, pad + dot_r * 2.0, hdr_mid + dot_r, dot_r, accent, 1.0, None);

    let close_sz = 24.0 * k;
    let cx0 = right - close_sz;
    c.rounded(cx0, hdr_mid - close_sz * 0.5, right, hdr_mid + close_sz * 0.5, 6.0 * k, surface, 0.72, Some((border, 0.85)));
    draw_icon(c, Icon::Close, cx0 + close_sz * 0.5, hdr_mid, 10.5 * k, text_sec, 0.95);
    hits.close_btn = Some(to_screen(cx0, hdr_mid - close_sz * 0.5, right, hdr_mid + close_sz * 0.5));

    let seg_w = 104.0 * k;
    let seg_h = 24.0 * k;
    let sx0 = cx0 - 7.0 * k - seg_w;
    let sy0 = hdr_mid - seg_h * 0.5;
    c.rounded(sx0, sy0, sx0 + seg_w, sy0 + seg_h, 6.0 * k, well, 0.95, Some((border, 0.9)));
    let half_w = seg_w * 0.5;
    if !v.advanced {
        c.rounded(sx0 + 2.0, sy0 + 2.0, sx0 + half_w - 1.0, sy0 + seg_h - 2.0, 4.5 * k, text_primary, 0.98, None);
    } else {
        c.rounded(sx0 + half_w + 1.0, sy0 + 2.0, sx0 + seg_w - 2.0, sy0 + seg_h - 2.0, 4.5 * k, text_primary, 0.98, None);
    }
    c.text_center(sx0 + half_w * 0.5, hdr_mid, "Basic", f_sub, if !v.advanced { ink } else { text_sec });
    c.text_center(sx0 + half_w * 1.5, hdr_mid, "Pro", f_sub, if v.advanced { ink } else { text_sec });
    hits.mode_basic = Some(to_screen(sx0, sy0, sx0 + half_w, sy0 + seg_h));
    hits.mode_advanced = Some(to_screen(sx0 + half_w, sy0, sx0 + seg_w, sy0 + seg_h));

    let title_room = (sx0 - (pad + 14.0 * k) - 8.0 * k).max(60.0);
    let active_tab_name = if !v.search.trim().is_empty() {
        "SEARCH"
    } else if v.modified_only {
        "MODIFIED"
    } else {
        v.tabs.get(v.tab).map_or("SETTINGS", String::as_str)
    };
    let jinx_w = c.width("JINX", f_brand);
    c.text(pad + 13.0 * k, hdr_mid, "JINX", f_brand, text_primary);
    let slash_txt = format!(" / {active_tab_name}");
    let slash_fit = c.fitted(&slash_txt, f_brand, (title_room - jinx_w).max(20.0));
    c.text(pad + 13.0 * k + jinx_w, hdr_mid, &slash_fit, f_brand, text_sec);
    y += hdr_h;

    // Live Pipeline Strip (24px): monospace pill + ok live dot + optional fg_cap_note
    let pipe_h = 21.0 * k;
    let pipe_text_w = c.width(&v.pipeline_badge, f_mono);
    let chip_w = (pipe_text_w + 26.0 * k).min(content_w);
    c.rounded(pad, y, pad + chip_w, y + pipe_h, pipe_h * 0.5, well, 0.90, Some((border, 0.95)));
    let ldot = 2.8 * k;
    c.rounded(pad + 9.0 * k - ldot, y + pipe_h * 0.5 - ldot, pad + 9.0 * k + ldot, y + pipe_h * 0.5 + ldot, ldot, ok, 1.0, None);
    let p_fit = c.fitted(&v.pipeline_badge, f_mono, (chip_w - 22.0 * k).max(20.0));
    c.text(pad + 16.0 * k, y + pipe_h * 0.5, &p_fit, f_mono, text_primary);
    if let Some(cap) = &v.fg_cap_note {
        let cap_room = (right - (pad + chip_w + 8.0 * k)).max(24.0);
        if cap_room >= 48.0 * k {
            let cap_fit = c.fitted(cap, f_mono, cap_room);
            c.text(pad + chip_w + 8.0 * k, y + pipe_h * 0.5, &cap_fit, f_mono, warn);
        }
    }
    y += 28.0 * k;

    // Toolbar (28px): recessed search input + Modified icon button + Peek icon button
    let tb_h = 28.0 * k;
    let peek_w = 58.0 * k;
    let mod_w = 80.0 * k;
    let peek_x0 = right - peek_w;
    let mod_x0 = peek_x0 - 6.0 * k - mod_w;
    let search_x1 = mod_x0 - 6.0 * k;

    let s_bdr = if v.search_focused { Some((accent, 0.95)) } else { Some((border, 0.9)) };
    c.rounded(pad, y, search_x1, y + tb_h, 6.0 * k, well, 0.94, s_bdr);
    draw_icon(c, Icon::Search, pad + 13.0 * k, y + tb_h * 0.5, 11.5 * k, if v.search_focused { accent_hi } else { muted }, 0.95);
    let search_disp = if v.search.is_empty() {
        if v.search_focused { "Type to filter...|" } else { "Search...  /" }
    } else {
        &v.search
    };
    let s_col = if v.search.is_empty() { muted } else { text_primary };
    let clear_room = if v.search.is_empty() { 0.0 } else { 22.0 * k };
    let s_fit = c.fitted(search_disp, f_sub, (search_x1 - pad - 30.0 * k - clear_room).max(20.0));
    c.text(pad + 24.0 * k, y + tb_h * 0.5, &s_fit, f_sub, s_col);
    hits.search_box = Some(to_screen(pad, y, search_x1 - clear_room, y + tb_h));
    if !v.search.is_empty() {
        let clr_x0 = search_x1 - 22.0 * k;
        draw_icon(c, Icon::Close, clr_x0 + 11.0 * k, y + tb_h * 0.5, 9.0 * k, text_sec, 0.95);
        hits.search_clear_btn = Some(to_screen(clr_x0, y, search_x1, y + tb_h));
    }

    let mod_fill = if v.modified_only { text_primary } else { surface };
    let mod_fg = if v.modified_only { ink } else { text_sec };
    let mod_bdr = if v.modified_only { None } else { Some((border, 0.85)) };
    c.rounded(mod_x0, y, mod_x0 + mod_w, y + tb_h, 6.0 * k, mod_fill, 0.90, mod_bdr);
    draw_icon(c, Icon::Filter, mod_x0 + 13.0 * k, y + tb_h * 0.5, 11.0 * k, mod_fg, 0.95);
    c.text(mod_x0 + 23.0 * k, y + tb_h * 0.5, "Modified", f_sub, mod_fg);
    hits.modified_btn = Some(to_screen(mod_x0, y, mod_x0 + mod_w, y + tb_h));

    c.rounded(peek_x0, y, right, y + tb_h, 6.0 * k, surface, 0.90, Some((border, 0.85)));
    draw_icon(c, Icon::Eye, peek_x0 + 13.0 * k, y + tb_h * 0.5, 11.5 * k, text_sec, 0.95);
    c.text(peek_x0 + 23.0 * k, y + tb_h * 0.5, "Peek", f_sub, text_primary);
    hits.peek_btn = Some(to_screen(peek_x0, y, right, y + tb_h));
    y += tb_h + 8.0 * k;

    // Optional Pending Restart Banner
    if v.pending_any {
        let bh = 30.0 * k;
        c.rounded(pad, y, right, y + bh, 6.0 * k, mix_rgb(bg_top, warn, 0.14), 0.94, Some((warn, 0.55)));
        let btn_w = 78.0 * k;
        let bx0 = right - btn_w - 4.0 * k;
        let msg_fit = c.fitted("Restart required for pending changes", f_sub, (bx0 - pad - 14.0 * k).max(40.0));
        c.text(pad + 10.0 * k, y + bh * 0.5, &msg_fit, f_sub, warn);
        let bg = if v.hover_relaunch { text_primary } else { warn };
        c.rounded(bx0, y + 4.0 * k, bx0 + btn_w, y + bh - 4.0 * k, 4.5 * k, bg, 1.0, None);
        c.text_center(bx0 + btn_w * 0.5, y + bh * 0.5, "Relaunch", f_sub, ink);
        hits.relaunch_btn = Some(to_screen(bx0, y + 4.0 * k, bx0 + btn_w, y + bh - 4.0 * k));
        y += bh + 8.0 * k;
    }

    // Subtle hairline separating chrome from scrollable row list.
    c.rect(pad, y, right, y + 1.0, border, 0.9);
    y += 4.0 * k;

    // Sleek 30px bottom key-hint bar (no bulky fixed footer!)
    let bottom_h = (30.0 * k).round();
    let list_top = y;
    let list_bot = (dh as f32 - bottom_h - 4.0 * k).max(list_top + 100.0 * k);
    let sb_w = (4.0 * k).max(3.0);
    let list_right = right - sb_w - 6.0 * k;
    let row_w = (list_right - pad).max(160.0 * k);
    hits.list_area = Some(to_screen(pad, list_top, right, list_bot));

    // Pre-measure inline help lines for the selected row.
    let help_inner_w = (row_w - 24.0 * k).max(80.0 * k);
    let help_wrapped: Vec<String> = c.wrap(&v.help_text, f_help, help_inner_w).into_iter().take(2).collect();
    let help_note = v.foot_note.as_deref().unwrap_or(&v.status_line);
    let help_line_step = (14.5 * k * ts.max(0.95)).round();
    let inline_help_h = 20.0 * k
        + help_wrapped.len() as f32 * help_line_step
        + if help_note.is_empty() { 0.0 } else { 15.0 * k }
        + 6.0 * k;

    enum RowExtra {
        None,
        Chips(ChipLayout),
        Dropdown(Vec<(usize, f32, f32, f32, f32)>, f32),
    }

    // Pre-measure every row height (dynamic height for chips, expanded dropdown, & inline help)
    let sec_h = 24.0 * k;
    let mut extras: Vec<RowExtra> = Vec::with_capacity(v.lines.len());
    let mut ys: Vec<(f32, f32, f32)> = Vec::with_capacity(v.lines.len()); // (y0, body_end, y1)
    let mut ly = list_top;
    for (i, l) in v.lines.iter().enumerate() {
        let selected = i == v.picked;
        let (body_h, extra) = match l {
            Line::Heading(_) => (sec_h, RowExtra::None),
            Line::Row { values, control, .. } => match control {
                Control::Toggle { .. } => (38.0 * k, RowExtra::None),
                Control::Chips { .. } => {
                    let layout = layout_chips(c, values, f_chip, row_w, k);
                    let bh = layout.body_h;
                    (bh, RowExtra::Chips(layout))
                }
                Control::Dropdown { expanded, .. } => {
                    if *expanded {
                        let (items, gh) = layout_dropdown_grid(c, values, f_chip, row_w, k);
                        (38.0 * k + gh + 8.0 * k, RowExtra::Dropdown(items, gh))
                    } else {
                        (38.0 * k, RowExtra::None)
                    }
                }
                Control::Slider { .. } => (48.0 * k, RowExtra::None),
                Control::Action | Control::Keybind { .. } => (38.0 * k, RowExtra::None),
            },
        };
        let extra_help = if selected && matches!(l, Line::Row { .. }) { inline_help_h } else { 0.0 };
        let body_end = ly + body_h;
        let y1 = body_end + extra_help;
        ys.push((ly, body_end, y1));
        extras.push(extra);
        ly = y1;
    }

    let content_h = (ly - list_top).max(0.0);
    let view_h = (list_bot - list_top).max(1.0);
    let max_scroll = (content_h - view_h).max(0.0);
    hits.max_scroll = max_scroll;
    let mut scroll = v.scroll.clamp(0.0, max_scroll);
    if !v.pad && v.hover_row.is_none() && (v.target_scroll - v.scroll).abs() < 0.75 {
        if let Some(&(sy0, _, sy1)) = ys.get(v.picked) {
            if sy1 - scroll > list_bot {
                scroll = (sy1 - list_bot).clamp(0.0, max_scroll);
            }
            if sy0 - scroll < list_top {
                scroll = (sy0 - list_top).clamp(0.0, max_scroll);
            }
        }
    }

    // Strict clip-rect for the scrollable row list.
    c.clip_y = Some((list_top.floor() as i32, list_bot.ceil() as i32));

    if v.lines.is_empty() {
        c.text(pad + 6.0 * k, list_top + 26.0 * k, "No matching settings found.", f_label, muted);
    }

    for (i, ((line, &(y0, body_end, y1)), extra)) in v.lines.iter().zip(&ys).zip(&extras).enumerate() {
        let (ry0, r_bend, ry1) = (y0 - scroll, body_end - scroll, y1 - scroll);
        if ry1 < list_top || ry0 > list_bot {
            continue;
        }
        match line {
            Line::Heading(title) => {
                c.text(pad + 2.0 * k, (ry0 + ry1) * 0.5 + 3.0 * k, title, f_sec, muted);
            }
            Line::Row { index, label, value, values, control, dim, pending, modified } => {
                let selected = i == v.picked;
                let hovered = v.hover_row == Some(*index);

                // Clean hairline row fills (no heavy box-in-box cards).
                if selected {
                    c.rect(pad, ry0, list_right, ry1, surface, 0.90);
                } else if hovered {
                    c.rect(pad, ry0, list_right, ry1, elevated, 0.55);
                }
                // Crisp 2.5px left accent bar (selected: accent, modified: accent_dim)
                if selected {
                    c.rect(pad, ry0 + 1.0, pad + 2.5 * k, ry1 - 1.0, accent, 1.0);
                } else if *modified {
                    c.rect(pad, ry0 + 5.0 * k, pad + 2.5 * k, ry1 - 5.0 * k, accent_dim, 0.92);
                }
                // Bottom 1px hairline divider
                c.rect(pad, ry1 - 1.0, list_right, ry1, border, 0.95);

                let ink_txt = if *dim { muted } else { text_primary };
                let vis_y0 = ry0.max(list_top);
                let vis_y1 = ry1.min(list_bot);
                if vis_y1 > vis_y0 {
                    hits.rows.push((*index, to_screen(pad, vis_y0, list_right, vis_y1)));
                }

                let row_mid = (ry0 + r_bend) * 0.5;
                match control {
                    Control::Toggle { on, off_idx, on_idx } => {
                        let sw_w = 38.0 * k;
                        let sw_h = 20.0 * k;
                        let sw_x1 = list_right - 12.0 * k;
                        let sw_x0 = sw_x1 - sw_w;
                        let sw_y0 = row_mid - sw_h * 0.5;
                        let sw_y1 = row_mid + sw_h * 0.5;

                        let lbl = c.fitted(label, f_label, (sw_x0 - pad - 24.0 * k).max(60.0 * k));
                        c.text(pad + 12.0 * k, row_mid, &lbl, f_label, ink_txt);
                        if *pending {
                            let lw = c.width(&lbl, f_label);
                            c.rounded(pad + 18.0 * k + lw, row_mid - 2.8 * k, pad + 23.6 * k + lw, row_mid + 2.8 * k, 2.8 * k, warn, 1.0, None);
                        }

                        let (track_bg, track_bdr) = if *on {
                            (accent, None)
                        } else {
                            (well, Some((border_strong, 1.0)))
                        };
                        c.rounded(sw_x0, sw_y0, sw_x1, sw_y1, sw_h * 0.5, track_bg, if *dim { 0.45 } else { 0.98 }, track_bdr);
                        let thumb_d = 14.0 * k;
                        let thumb_pad = (sw_h - thumb_d) * 0.5;
                        let tx0 = if *on { sw_x1 - thumb_pad - thumb_d } else { sw_x0 + thumb_pad };
                        c.rounded(tx0, sw_y0 + thumb_pad, tx0 + thumb_d, sw_y0 + thumb_pad + thumb_d, thumb_d * 0.5, (248, 248, 250), 1.0, Some(((0, 0, 0), 0.25)));

                        let next_idx = if *on { *off_idx } else { *on_idx };
                        let hv0 = (sw_y0 - 4.0 * k).max(list_top);
                        let hv1 = (sw_y1 + 4.0 * k).min(list_bot);
                        if hv1 > hv0 {
                            hits.toggles.push((*index, to_screen(sw_x0 - 4.0 * k, hv0, sw_x1 + 4.0 * k, hv1), next_idx));
                        }
                    }
                    Control::Chips { selected: sel_idx, default_idx } => {
                        let RowExtra::Chips(layout) = extra else { continue; };
                        let label_mid = if layout.inline { row_mid } else { ry0 + 15.0 * k };
                        let label_room = if layout.inline {
                            (row_w * 0.42).max(70.0 * k)
                        } else {
                            (row_w - 28.0 * k).max(100.0 * k)
                        };
                        let lbl = c.fitted(label, f_label, label_room);
                        c.text(pad + 12.0 * k, label_mid, &lbl, f_label, ink_txt);
                        if *pending {
                            let lw = c.width(&lbl, f_label);
                            c.rounded(pad + 18.0 * k + lw, label_mid - 2.8 * k, pad + 23.6 * k + lw, label_mid + 2.8 * k, 2.8 * k, warn, 1.0, None);
                        }

                        if let Some((tx0, ty0, tx1, ty1)) = layout.trough {
                            c.rounded(pad + tx0, ry0 + ty0, pad + tx1, ry0 + ty1, 6.0 * k, well, 0.96, Some((border, 0.95)));
                        }

                        for &(ci, rx, ry, cw, ch) in &layout.items {
                            let cx0 = pad + rx;
                            let cy0 = ry0 + ry;
                            let cx1 = cx0 + cw;
                            let cy1 = cy0 + ch;
                            let is_sel = ci == *sel_idx;
                            let is_hov = v.hover_chip == Some((*index, ci));
                            let is_def = *default_idx == Some(ci) && !is_sel;
                            if is_sel {
                                let fill = if *dim { border_strong } else { text_primary };
                                c.rounded(cx0, cy0, cx1, cy1, 4.0 * k, fill, 0.98, None);
                            } else if is_hov {
                                c.rounded(cx0, cy0, cx1, cy1, 4.0 * k, elevated, 0.92, None);
                            }
                            let txt_col = if is_sel { ink } else if is_hov { text_primary } else { text_sec };
                            let txt = c.fitted(&values[ci], f_chip, cw - 8.0 * k);
                            let tw = c.width(&txt, f_chip);
                            let dot_off = if is_def { 4.0 * k } else { 0.0 };
                            let tx = cx0 + (cw - tw + dot_off) * 0.5;
                            if is_def {
                                let dsz = (3.6 * k).max(2.8);
                                c.rounded(tx - 6.5 * k, (cy0 + cy1 - dsz) * 0.5, tx - 6.5 * k + dsz, (cy0 + cy1 + dsz) * 0.5, dsz * 0.5, accent, 0.92, None);
                            }
                            c.text(tx, (cy0 + cy1) * 0.5, &txt, f_chip, txt_col);

                            let cv0 = cy0.max(list_top);
                            let cv1 = cy1.min(list_bot);
                            if cv1 > cv0 {
                                hits.chips.push((*index, ci, to_screen(cx0, cv0, cx1, cv1)));
                            }
                        }
                    }
                    Control::Dropdown { selected: sel_idx, default_idx, expanded } => {
                        let top_mid = ry0 + 19.0 * k;
                        let val_disp = values.get(*sel_idx).map_or(value.as_str(), String::as_str);
                        let sel_w = (c.width(val_disp, f_chip) + 34.0 * k).clamp(84.0 * k, row_w * 0.48);
                        let bx1 = list_right - 12.0 * k;
                        let bx0 = bx1 - sel_w;
                        let by0 = top_mid - 12.0 * k;
                        let by1 = top_mid + 12.0 * k;

                        let lbl = c.fitted(label, f_label, (bx0 - pad - 22.0 * k).max(60.0 * k));
                        c.text(pad + 12.0 * k, top_mid, &lbl, f_label, ink_txt);
                        if *pending {
                            let lw = c.width(&lbl, f_label);
                            c.rounded(pad + 18.0 * k + lw, top_mid - 2.8 * k, pad + 23.6 * k + lw, top_mid + 2.8 * k, 2.8 * k, warn, 1.0, None);
                        }

                        let bdr = if *expanded { Some((accent, 0.90)) } else { Some((border_strong, 0.85)) };
                        c.rounded(bx0, by0, bx1, by1, 5.0 * k, well, 0.96, bdr);
                        let vf = c.fitted(val_disp, f_chip, sel_w - 26.0 * k);
                        c.text(bx0 + 9.0 * k, top_mid, &vf, f_chip, if *expanded { accent_hi } else { text_primary });
                        let chev = if *expanded { Icon::ChevronDown } else { Icon::ChevronRight };
                        draw_icon(c, chev, bx1 - 11.0 * k, top_mid, 8.5 * k, if *expanded { accent_hi } else { text_sec }, 0.95);

                        let tv0 = by0.max(list_top);
                        let tv1 = by1.min(list_bot);
                        if tv1 > tv0 {
                            hits.dropdown_toggles.push((*index, to_screen(bx0, tv0, bx1, tv1)));
                        }

                        if *expanded
                            && let RowExtra::Dropdown(grid_items, gh) = extra
                        {
                            let gx0 = pad + 12.0 * k;
                            let gy0 = ry0 + 38.0 * k;
                            let gx1 = list_right - 12.0 * k;
                            let gy1 = gy0 + *gh;
                            c.rounded(gx0, gy0, gx1, gy1, 6.0 * k, well, 0.96, Some((border_strong, 0.80)));
                            for &(ci, rx, ry, cw, ch) in grid_items {
                                let ix0 = pad + rx;
                                let iy0 = gy0 + ry;
                                let ix1 = ix0 + cw;
                                let iy1 = iy0 + ch;
                                let is_sel = ci == *sel_idx;
                                let is_hov = v.hover_chip == Some((*index, ci));
                                let is_def = *default_idx == Some(ci) && !is_sel;
                                if is_sel {
                                    c.rounded(ix0, iy0, ix1, iy1, 4.0 * k, text_primary, 0.98, None);
                                } else if is_hov {
                                    c.rounded(ix0, iy0, ix1, iy1, 4.0 * k, elevated, 0.95, None);
                                }
                                let txt_col = if is_sel { ink } else if is_hov { text_primary } else { text_sec };
                                let txt = c.fitted(&values[ci], f_chip, cw - 8.0 * k);
                                let tw = c.width(&txt, f_chip);
                                let dot_off = if is_def { 4.0 * k } else { 0.0 };
                                let tx = ix0 + (cw - tw + dot_off) * 0.5;
                                if is_def {
                                    let dsz = (3.4 * k).max(2.6);
                                    c.rounded(tx - 6.0 * k, (iy0 + iy1 - dsz) * 0.5, tx - 6.0 * k + dsz, (iy0 + iy1 + dsz) * 0.5, dsz * 0.5, accent, 0.92, None);
                                }
                                c.text(tx, (iy0 + iy1) * 0.5, &txt, f_chip, txt_col);

                                let iv0 = iy0.max(list_top);
                                let iv1 = iy1.min(list_bot);
                                if iv1 > iv0 {
                                    hits.dropdown_items.push((*index, ci, to_screen(ix0, iv0, ix1, iv1)));
                                }
                            }
                        }
                    }
                    Control::Slider { selected: sel_idx, count } => {
                        let top_mid = ry0 + 15.0 * k;
                        let val_fit = c.fitted(value, f_mono, 92.0 * k);
                        let pill_w = (c.width(&val_fit, f_mono) + 14.0 * k).max(40.0 * k);
                        let px1 = list_right - 12.0 * k;
                        let px0 = px1 - pill_w;
                        let lbl = c.fitted(label, f_label, (px0 - pad - 22.0 * k).max(60.0 * k));
                        c.text(pad + 12.0 * k, top_mid, &lbl, f_label, ink_txt);
                        if *pending {
                            let lw = c.width(&lbl, f_label);
                            c.rounded(pad + 18.0 * k + lw, top_mid - 2.8 * k, pad + 23.6 * k + lw, top_mid + 2.8 * k, 2.8 * k, warn, 1.0, None);
                        }
                        c.rounded(px0, top_mid - 9.5 * k, px1, top_mid + 9.5 * k, 4.0 * k, well, 0.94, Some((border, 0.9)));
                        c.text_center((px0 + px1) * 0.5, top_mid, &val_fit, f_mono, accent_hi);

                        let tr_x0 = pad + 13.0 * k;
                        let tr_x1 = list_right - 13.0 * k;
                        let tr_mid = ry0 + 35.0 * k;
                        let tr_h = (4.0 * k).max(3.5);
                        c.rounded(tr_x0, tr_mid - tr_h * 0.5, tr_x1, tr_mid + tr_h * 0.5, tr_h * 0.5, well, 0.96, Some((border, 0.85)));
                        let frac = if *count > 1 { (*sel_idx as f32 / (*count - 1) as f32).clamp(0.0, 1.0) } else { 0.0 };
                        let fill_x1 = tr_x0 + (tr_x1 - tr_x0) * frac;
                        if fill_x1 > tr_x0 + 1.0 {
                            c.rounded(tr_x0, tr_mid - tr_h * 0.5, fill_x1, tr_mid + tr_h * 0.5, tr_h * 0.5, accent, 1.0, None);
                        }
                        let kr = 6.0 * k;
                        c.rounded(fill_x1 - kr, tr_mid - kr, fill_x1 + kr, tr_mid + kr, kr, (248, 248, 250), 1.0, Some(((9, 9, 11), 0.72)));

                        let hit_y0 = (tr_mid - 11.0 * k).max(list_top);
                        let hit_y1 = (tr_mid + 11.0 * k).min(list_bot);
                        if hit_y1 > hit_y0 {
                            hits.sliders.push((*index, to_screen(tr_x0, hit_y0, tr_x1, hit_y1), *count));
                        }
                    }
                    Control::Action => {
                        let bw = (c.width(value, f_chip) + 22.0 * k).clamp(72.0 * k, 132.0 * k);
                        let bx0 = list_right - 12.0 * k - bw;
                        let lbl = c.fitted(label, f_label, (bx0 - pad - 20.0 * k).max(60.0 * k));
                        c.text(pad + 12.0 * k, row_mid, &lbl, f_label, ink_txt);
                        let is_primary = *modified || label.contains("Relaunch");
                        let (bg, fg, bdr) = if is_primary {
                            (accent, cta_ink, None)
                        } else {
                            (elevated, text_primary, Some((border_strong, 0.90)))
                        };
                        c.rounded(bx0, row_mid - 12.0 * k, bx0 + bw, row_mid + 12.0 * k, 5.0 * k, bg, 0.96, bdr);
                        c.text_center(bx0 + bw * 0.5, row_mid, value, f_chip, fg);
                        let av0 = (row_mid - 12.0 * k).max(list_top);
                        let av1 = (row_mid + 12.0 * k).min(list_bot);
                        if av1 > av0 {
                            hits.actions.push((*index, to_screen(bx0, av0, bx0 + bw, av1)));
                        }
                    }
                    Control::Keybind { listening } => {
                        let bw = (c.width(value, f_mono) + 20.0 * k).clamp(78.0 * k, 152.0 * k);
                        let bx0 = list_right - 12.0 * k - bw;
                        let lbl = c.fitted(label, f_label, (bx0 - pad - 20.0 * k).max(60.0 * k));
                        c.text(pad + 12.0 * k, row_mid, &lbl, f_label, ink_txt);
                        let (bg, fg, bdr) = if *listening {
                            (warn, ink, None)
                        } else {
                            (elevated, accent_hi, Some((border_strong, 0.85)))
                        };
                        c.rounded(bx0, row_mid - 11.5 * k, bx0 + bw, row_mid + 11.5 * k, 5.0 * k, bg, 0.96, bdr);
                        c.text_center(bx0 + bw * 0.5, row_mid, value, f_mono, fg);
                        let av0 = (row_mid - 11.5 * k).max(list_top);
                        let av1 = (row_mid + 11.5 * k).min(list_bot);
                        if av1 > av0 {
                            hits.actions.push((*index, to_screen(bx0, av0, bx0 + bw, av1)));
                        }
                    }
                }

                // Inline help directly below the selected row's label/control
                if selected {
                    let mut hy = r_bend + 9.0 * k;
                    let b_col = if v.help_badge_warn { warn } else { ok };
                    let bw = (c.width(&v.help_badge, f_hint) + 12.0 * k).max(36.0 * k);
                    c.rounded(pad + 12.0 * k, hy - 7.5 * k, pad + 12.0 * k + bw, hy + 7.5 * k, 3.5 * k, well, 0.95, Some((b_col, 0.65)));
                    c.text_center(pad + 12.0 * k + bw * 0.5, hy, &v.help_badge, f_hint, b_col);
                    hy += 17.0 * k;
                    for wl in &help_wrapped {
                        let lf = c.fitted(wl, f_help, help_inner_w);
                        c.text(pad + 12.0 * k, hy, &lf, f_help, text_sec);
                        hy += help_line_step;
                    }
                    if !help_note.is_empty() {
                        let nf = c.fitted(help_note, f_help, help_inner_w);
                        c.text(pad + 12.0 * k, hy + 1.0 * k, &nf, f_help, accent_hi);
                    }
                }
            }
        }
    }

    // Release list clip before drawing scrollbar & bottom bar.
    c.clip_y = None;

    // Slim scrollbar track + thumb
    if max_scroll > 0.5 {
        let sb_x0 = right - sb_w;
        c.rounded(sb_x0, list_top, right, list_bot, sb_w * 0.5, well, 0.70, None);
        let thumb_h = ((view_h / content_h.max(1.0)) * view_h).clamp(28.0 * k, view_h);
        let travel = (view_h - thumb_h).max(1.0);
        let thumb_y0 = list_top + (scroll / max_scroll).clamp(0.0, 1.0) * travel;
        c.rounded(sb_x0, thumb_y0, right, thumb_y0 + thumb_h, sb_w * 0.5, accent, 0.85, None);
        hits.scrollbar_track = Some(to_screen(sb_x0 - 5.0 * k, list_top, right + 2.0 * k, list_bot));
    }

    // Sleek 30px Bottom Key-Hint Bar
    let by_top = dh as f32 - bottom_h;
    c.rect(pad, by_top, right, by_top + 1.0, border, 0.90);
    let hints = if v.pad {
        "LB/RB Tabs · D-Pad Move · A Select · X Reset · B Close"
    } else {
        "Click controls · / Search · Q/E Tabs · Space Reset · Esc Close"
    };
    let hints_fit = c.fitted(hints, f_hint, content_w);
    c.text(pad, by_top + bottom_h * 0.5, &hints_fit, f_hint, muted);

    // Optional Reset-Tab confirmation modal
    if v.ask_reset {
        c.rect(0.0, 0.0, dw as f32, dh as f32, bg_bot, 0.86);
        let cw = (dw as f32 - 48.0 * k).min(340.0 * k);
        let ch = 152.0 * k;
        let x0 = (dw as f32 - cw) * 0.5;
        let y0 = (dh as f32 - ch) * 0.5;
        c.rounded(x0, y0, x0 + cw, y0 + ch, 10.0 * k, elevated, 0.98, Some((border_strong, 0.95)));
        draw_icon(c, Icon::RotateCcw, x0 + 28.0 * k, y0 + 30.0 * k, 15.0 * k, warn, 1.0);
        c.text(x0 + 44.0 * k, y0 + 30.0 * k, "Reset This Tab?", f_brand, text_primary);
        let msg = c.fitted("Restore all editable options on this tab to default.", f_help, cw - 40.0 * k);
        c.text(x0 + 20.0 * k, y0 + 64.0 * k, &msg, f_help, text_sec);
        let bw = 112.0 * k;
        let bh = 32.0 * k;
        let by = y0 + ch - bh - 18.0 * k;
        c.rounded(x0 + 20.0 * k, by, x0 + 20.0 * k + bw, by + bh, 6.0 * k, accent, 1.0, None);
        c.text_center(x0 + 20.0 * k + bw * 0.5, by + bh * 0.5, "Yes", f_sub, cta_ink);
        c.rounded(x0 + cw - 20.0 * k - bw, by, x0 + cw - 20.0 * k, by + bh, 6.0 * k, surface, 1.0, Some((border_strong, 0.9)));
        c.text_center(x0 + cw - 20.0 * k - bw * 0.5, by + bh * 0.5, "Cancel", f_sub, text_primary);
        hits.reset_yes = Some(to_screen(x0 + 20.0 * k, by, x0 + 20.0 * k + bw, by + bh));
        hits.reset_no = Some(to_screen(x0 + cw - 20.0 * k - bw, by, x0 + cw - 20.0 * k, by + bh));
    }

    *HITMAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(hits);
    Some((dw, dh, c.export_rgba()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serializes tests that share global `HITMAP` / `theme` state.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn sample_view(lines: Vec<Line>, picked: usize) -> View {
        View {
            anchor: DrawerAnchor::Right,
            advanced: false,
            pipeline_badge: "DLSS · K · XeFG 2x".into(),
            fg_cap_note: Some("XeFG 3x capped -> 2x".into()),
            tabs: vec!["UPSCALING".into(), "DISPLAY".into(), "VISUALS".into(), "HUD & TOOLS".into(), "KEYBINDS".into()],
            tab: 0,
            lines,
            picked,
            hover_row: Some(1),
            hover_chip: None,
            hover_tab: None,
            hover_relaunch: false,
            scroll: 0.0,
            target_scroll: 0.0,
            help_badge: "LIVE".into(),
            help_badge_warn: false,
            help_text: "Transformer model preset switches live.".into(),
            status_line: "Applies immediately while playing.".into(),
            pending_any: true,
            foot_note: None,
            pad: false,
            ask_reset: false,
            text_scale: 1.0,
            search: String::new(),
            search_focused: false,
            modified_only: false,
            peek: false,
            ab_showing_before: false,
        }
    }

    #[test]
    fn untested_tab_buckets_match_categories() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("tex_lod_scale_hd"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn drawer_paints_compact_chips_and_sliders() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let v = sample_view(
            vec![
                Line::Heading("SUPER RESOLUTION".into()),
                Line::Row {
                    index: 0,
                    label: "DLSS preset".into(),
                    value: "K".into(),
                    values: vec!["Auto".into(), "A".into(), "B".into(), "C".into(), "J".into(), "K".into()],
                    control: Control::Dropdown { selected: 5, default_idx: Some(0), expanded: false },
                    dim: false,
                    pending: false,
                    modified: true,
                },
                Line::Row {
                    index: 1,
                    label: "Sharpening".into(),
                    value: "0.50".into(),
                    values: vec!["0.0".into(), "0.25".into(), "0.50".into(), "0.75".into(), "1.0".into()],
                    control: Control::Slider { selected: 2, count: 5 },
                    dim: false,
                    pending: false,
                    modified: true,
                },
            ],
            1,
        );
        let mut cache = None;
        let (w, h, px) = paint_with_cache(&v, 1920, 1080, &mut cache).expect("painted");
        assert!((440..=560).contains(&w) && h == 1080 && px.len() == (w * h) as usize);
        assert!(px.iter().any(|p| p[3] == 204));
        // Peek pill must preserve transparent rounded corners (alpha == 0 at outer corner pixel).
        let mut v_peek = v;
        v_peek.peek = true;
        let (pw, ph, ppx) = paint_with_cache(&v_peek, 1920, 1080, &mut cache).expect("painted peek");
        assert!(pw > 200 && ph >= 32 && ppx[0][3] == 0);
    }

    #[test]
    fn toggle_and_dropdown_classification_and_paint() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let on_off = vec!["Off".into(), "On".into()];
        assert!(matches!(
            classify_choice_control(&on_off, 1, Some(0), false, false),
            Control::Toggle { on: true, off_idx: 0, on_idx: 1 }
        ));
        let dis_en = vec!["enabled".into(), "disabled".into()];
        assert!(matches!(
            classify_choice_control(&dis_en, 0, Some(1), false, false),
            Control::Toggle { on: true, off_idx: 1, on_idx: 0 }
        ));
        let seg = vec!["Low".into(), "Medium".into(), "High".into()];
        assert!(matches!(
            classify_choice_control(&seg, 2, Some(1), false, false),
            Control::Chips { selected: 2, default_idx: Some(1) }
        ));
        let many: Vec<String> = (0..6).map(|i| format!("Opt {i}")).collect();
        assert!(matches!(
            classify_choice_control(&many, 3, Some(0), false, true),
            Control::Dropdown { selected: 3, default_idx: Some(0), expanded: true }
        ));

        let v = sample_view(
            vec![
                Line::Heading("CONTROLS".into()),
                Line::Row {
                    index: 0,
                    label: "Native HDR".into(),
                    value: "On".into(),
                    values: on_off,
                    control: Control::Toggle { on: true, off_idx: 0, on_idx: 1 },
                    dim: false,
                    pending: false,
                    modified: true,
                },
                Line::Row {
                    index: 1,
                    label: "DLSS Preset".into(),
                    value: "Opt 3".into(),
                    values: many,
                    control: Control::Dropdown { selected: 3, default_idx: Some(0), expanded: true },
                    dim: false,
                    pending: false,
                    modified: true,
                },
            ],
            2,
        );
        let mut cache = None;
        let (w, h, px) = paint_with_cache(&v, 1920, 1080, &mut cache).expect("painted toggle+dropdown");
        assert!(px.len() == (w * h) as usize);
        let map = HITMAP.lock().unwrap_or_else(|e| e.into_inner()).clone().expect("hitmap");
        assert_eq!(map.toggles.len(), 1);
        assert_eq!(map.dropdown_toggles.len(), 1);
        assert_eq!(map.dropdown_items.len(), 6);
        assert_eq!(map.tabs.len(), 5);
    }

    #[test]
    fn icon_rail_renders_across_all_three_themes() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let prev = theme::current();
        let all_tabs = vec![
            "UPSCALING", "DISPLAY", "VISUALS", "HUD & TOOLS", "KEYBINDS", "FG & RT",
            "RENODX HDR", "MEMORY", "QUALITY", "SHADOWS", "TEXTURES", "WATER",
        ]
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
        let mut cache = None;
        for &t in &theme::ALL {
            theme::set(t);
            let mut v = sample_view(vec![Line::Heading("TEST".into())], 0);
            v.advanced = true;
            v.tabs = all_tabs.clone();
            let (w, h, px) = paint_with_cache(&v, 1280, 720, &mut cache).expect("painted theme");
            assert!(px.len() == (w * h) as usize);
            let map = HITMAP.lock().unwrap_or_else(|e| e.into_inner()).clone().expect("hitmap");
            assert_eq!(map.tabs.len(), all_tabs.len());
            // Ensure auto-compacted rail buttons never overlap vertically at 720p.
            for pair in map.tabs.windows(2) {
                assert!(pair[0].1.y1 <= pair[1].1.y0 + 0.5, "rail overlap for {:?}", t);
            }
            // Verify theme accent pixels are visibly painted.
            let acc = t.palette().accent;
            assert!(px.iter().any(|p| p[0] == acc[0] && p[1] == acc[1] && p[2] == acc[2]));
        }
        theme::set(prev);
    }

    #[test]
    fn hud_controls_layout_includes_modular_toggles_without_panel_color() {
        let hud_keys = BASIC_LAYOUT
            .iter()
            .find(|(tab, _)| *tab == "HUD & TOOLS")
            .and_then(|(_, secs)| secs.iter().find(|(sec, _)| *sec == "Perf HUD & Drawer"))
            .map(|(_, keys)| *keys)
            .expect("Perf HUD & Drawer section");
        for expected in [
            "+panel_shown",
            "+perf_overlay",
            "+panel_corner",
            "+panel_scale",
            "+panel_opacity",
            "+ui_theme",
            "+panel_graph",
            "+panel_sensors",
            "+panel_vram_pools",
            "+panel_engine_stats",
            "+panel_small_detail",
            "*drawer_side",
            "*overlay_mode",
            "*text",
        ] {
            assert!(hud_keys.contains(&expected), "missing {expected}");
            if let Some(k) = expected.strip_prefix('+') {
                assert!(super::super::extra::start(k).is_some(), "unregistered start key {k}");
            }
        }
        assert!(!hud_keys.contains(&"+panel_color"));
        assert_eq!(start_label("panel_graph"), "HUD Frametime Graph");
        assert_eq!(start_label("panel_sensors"), "HUD GPU Sensors");
        assert_eq!(start_label("panel_vram_pools"), "HUD VRAM Pools");
        assert_eq!(start_label("panel_engine_stats"), "HUD Engine Stats");
        assert_eq!(start_label("panel_small_detail"), "Pill Extra Detail");
        assert_eq!(start_label("panel_color"), "Setting");
    }
}
