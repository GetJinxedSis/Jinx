//! Jinx Warm Noir & Champagne Gold F10 Side-Drawer Overlay.
//!
//! Replaces the legacy full-screen Darner plum menu and classic monospace panel with a
//! sleek obsidian glass side-drawer docked to the right (or left) edge so visual
//! changes preview live on the unobstructed game scene. Supports:
//! - Basic / Advanced segmented mode toggle (DLSS quality & live preset right in Basic)
//! - Full mouse input (hover, click tabs, toggle switches, left/right steppers, wheel scroll, Apply & Relaunch)
//! - Full keyboard and Xbox / DualSense gamepad navigation
//! - Live active-pipeline badge (e.g., `DLSS · K · XeFG 2x (Cap)`) and restart-pending banner

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use larp_game::settings::{Page, When};
use larp_gpu::overlay::DrawerAnchor;

use crate::modules::gameinput::mouse;

use super::State;
use super::menu::{self, BACK, CONFIRM, DOWN, LEFT, NEXT_PAGE, PREV_PAGE, RESET, RESET_ALL, RIGHT, UP};

#[derive(Default)]
pub(super) struct Place {
    tab: usize,
    row: Vec<usize>,
    ask_reset: bool,
    pub(super) choosing: Option<usize>,
    pub(super) pad: bool,
    scroll: f32,
    hover_row: Option<usize>,
    hover_tab: Option<usize>,
    hover_relaunch: bool,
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
}

struct Section {
    title: &'static str,
    items: Vec<Item>,
}

struct Tab {
    name: &'static str,
    sections: Vec<Section>,
}

/// Mouse event forwarded from `gameinput::mouse::handle_window_message`.
#[derive(Clone, Copy, Debug)]
pub enum MouseEvent {
    Move { x: i32, y: i32, client_w: i32, client_h: i32 },
    LeftDown { x: i32, y: i32, client_w: i32, client_h: i32 },
    RightDown,
    Wheel { delta: i32 },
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
    /// Drawer outer rect in output pixels.
    drawer: Option<Rect>,
    /// Output dimensions used to map client coordinates.
    out_w: f32,
    out_h: f32,
    mode_basic: Option<Rect>,
    mode_advanced: Option<Rect>,
    relaunch_btn: Option<Rect>,
    close_btn: Option<Rect>,
    tabs: Vec<(usize, Rect)>,
    /// `(row_index_in_tab, full_row_rect, left_half_click_rect, right_half_click_rect)`
    rows: Vec<(usize, Rect, Rect, Rect)>,
    reset_yes: Option<Rect>,
    reset_no: Option<Rect>,
    list_area: Option<Rect>,
}

static HITMAP: Mutex<Option<HitMap>> = Mutex::new(None);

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
        "UPSCALING & FG",
        &[
            ("Super Resolution", &["upscaler", "upscaler_mode", "dlss_preset", "upscaler_sharpening", "sharpen_mode", "texture_bias"]),
            ("Ray Reconstruction", &["rr_mode", "rr_preset"]),
            ("Frame Generation", &["frame_generation", "frame_generator", "reflex"]),
        ],
    ),
    (
        "DISPLAY & HDR",
        &[
            ("Output", &["*console", "+display_mode", "resolution", "frame_rate", "sync_interval", "+stretch", "+no_letterbox"]),
            ("Image & HDR", &["+hdr", "+hdr_paper_white", "+hdr_max_nits", "hdr_tonemap", "hdr_brightness", "gamma", "exposure"]),
        ],
    ),
    (
        "VISUALS",
        &[
            ("Core Quality", &["texture_detail", "taa", "+graphics_preset", "vignette", "rain_fix", "motion_blur", "motion_blur_scale"]),
        ],
    ),
    (
        "OVERLAY & INPUT",
        &[
            ("HUD & Drawer", &["+panel_shown", "+perf_overlay", "+panel_corner", "+panel_scale", "+panel_opacity", "*drawer_side", "*overlay_mode", "*text"]),
            ("Controls", &["+sensitivity", "+invert_y", "+wheel_invert", "first_person", "first_person_fov", "+vehicle_auto_center", "+controls", "+prompts", "+mixed_input", "+ds_triggers", "+ds_touchpad_map", "+ds_ps5_feel"]),
            ("Actions", &["*export", "*import", "*restart"]),
        ],
    ),
];

const ADVANCED_EXTRA: &[(&str, &[(&str, &[&str])])] = &[
    (
        "FG & RT TUNING",
        &[
            ("Frame Gen Tuning", &["+fg_backend", "+fg_camera", "+fg_hudless", "+fg_target", "+fg_min_fps", "+mfg_unlocker", "+frame_warp"]),
            ("Ray Reconstruction", &["+dlss_rr_mask", "+rr_sanitize_color", "+beer_rr", "+sun_rr"]),
            ("Ray Tracing & Engine", &["+rt_ultra", "+rt_experimental", "+rt_probes", "+aniso_16", "+hair_shadows", "+weather_mode", "+weather_variance", "+weather_fix", "+host_bounded_reap", "+aim_vignette"]),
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
        "MEMORY & DIAG",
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

fn rows(tab: &Tab) -> Vec<Item> {
    tab.sections.iter().flat_map(|s| s.items.iter().copied()).collect()
}

#[allow(dead_code)]
fn values_of(s: &State, item: &Item) -> Option<(usize, usize)> {
    match *item {
        Item::Opt(o) if s.opts[o].env.is_none() => Some((s.opts[o].def.choices.len() + 1, menu::index(s.opts[o].wanted))),
        Item::Text => Some((TEXTS.len(), TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0))),
        Item::Heap => {
            let now = super::extra::asked().or(super::extra::heap().flatten());
            Some((super::extra::HEAPS.len(), super::extra::HEAPS.iter().position(|&mb| Some(mb) == now).unwrap_or(0)))
        }
        Item::Start(i) if !super::extra::fixed(i) => Some((super::extra::STARTS[i].values.len(), super::extra::current(s, i))),
        Item::Console if !menu::console_fixed() => Some((2, usize::from(menu::series_s(s)))),
        Item::KeyboardDriving => Some((2, usize::from(mouse::keyboard_driving_wanted()))),
        Item::DrawerSide => Some((2, usize::from(drawer_anchor(s) == DrawerAnchor::Left))),
        Item::OverlayMode => Some((2, usize::from(overlay_mode_is_advanced(s)))),
        _ => None,
    }
}

fn set_to(s: &mut State, item: Item, to: usize) {
    match item {
        Item::Opt(o) => {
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
        Item::Text => menu::set_value(s, "text", (to != 0).then_some(TEXTS[to].0)),
        Item::DrawerSide => {
            let val = if to == 1 { "left" } else { "right" };
            menu::set_value(s, "drawer_side", (to != 0).then_some(val));
        }
        Item::OverlayMode => {
            let val = if to == 1 { "advanced" } else { "basic" };
            menu::set_value(s, "overlay_mode", (to != 0).then_some(val));
            s.menu.look.tab = 0;
            s.menu.look.scroll = 0.0;
        }
        Item::Heap => {
            let mb = super::extra::HEAPS[to];
            let now = super::extra::asked().or(super::extra::heap().flatten());
            if Some(mb) != now && !super::extra::set_heap(mb) {
                s.menu.note = Some("Could not launch elevated NVIDIA profile update.".to_owned());
            }
        }
        Item::Start(i) => {
            if super::extra::current(s, i) != to {
                super::extra::set(s, i, to);
            }
        }
        Item::Console => {
            if (to == 1) != menu::series_s(s) {
                menu::switch_console(s);
            }
        }
        Item::KeyboardDriving => menu::set_keyboard_driving(s, to != 0),
        Item::Restart | Item::Export | Item::Import => {}
    }
}

fn step_item(s: &mut State, item: Item, back: bool, reset: bool) {
    match item {
        Item::Export => {
            if !reset {
                let msg = super::share::export(s);
                s.menu.note = Some(msg.clone());
                larp_gpu::overlay::toasts::push("Settings Exported", msg, larp_gpu::overlay::toasts::ToastKind::Gold);
            }
        }
        Item::Import => {
            if !reset {
                s.menu.note = Some(super::share::start_import(s));
            }
        }
        Item::Restart => {
            if !reset && !super::extra::restart() {
                s.menu.note = Some("Restart failed — launch manually.".to_owned());
            }
        }
        Item::Text => {
            let now = TEXTS.iter().position(|t| t.0 == text_size(s).0).unwrap_or(0);
            let n = TEXTS.len();
            let to = if reset { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
            set_to(s, item, to);
        }
        Item::DrawerSide => {
            let now = usize::from(drawer_anchor(s) == DrawerAnchor::Left);
            let to = if reset { 0 } else { 1 - now };
            set_to(s, item, to);
        }
        Item::OverlayMode => {
            let now = usize::from(overlay_mode_is_advanced(s));
            let to = if reset { 0 } else { 1 - now };
            set_to(s, item, to);
        }
        Item::Heap => {
            if !reset {
                let now = super::extra::asked().or(super::extra::heap().flatten());
                let to = match now {
                    Some(1024) if !back => 2048,
                    Some(2048) if back => 1024,
                    _ => 1024,
                };
                if Some(to) != now && !super::extra::set_heap(to) {
                    s.menu.note = Some("Elevated NVIDIA profile update declined.".to_owned());
                }
            }
        }
        Item::Start(i) if super::extra::STARTS[i].key == "graphics_preset" => {
            if reset || back {
                super::extra::restore_performance_preset(s);
            } else {
                super::extra::apply_performance_preset(s);
            }
        }
        Item::Start(i) if super::extra::fixed(i) => {
            s.menu.note = Some("Overridden by environment variable.".to_owned());
        }
        Item::Start(i) => {
            let n = super::extra::STARTS[i].values.len();
            let now = super::extra::current(s, i);
            let to = if reset { 0 } else if back { (now + n - 1) % n } else { (now + 1) % n };
            set_to(s, item, to);
        }
        Item::Console if menu::console_fixed() => {
            s.menu.note = Some("Console profile fixed by --console flag.".to_owned());
        }
        Item::Console => {
            let now = usize::from(menu::series_s(s));
            let to = if reset { 0 } else { 1 - now };
            set_to(s, item, to);
        }
        Item::KeyboardDriving => {
            let now = usize::from(mouse::keyboard_driving_wanted());
            let to = if reset { 0 } else { 1 - now };
            set_to(s, item, to);
        }
        Item::Opt(o) => {
            if let Some(var) = s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
                s.menu.note = Some(format!("Fixed by env {var}"));
                return;
            }
            if reset {
                set_to(s, item, 0);
            } else {
                let count = s.opts[o].def.choices.len() + 1;
                let now = menu::index(s.opts[o].wanted);
                let next = if back { (now + count - 1) % count } else { (now + 1) % count };
                set_to(s, item, next);
            }
        }
    }
}

pub(super) fn act_on(s: &mut State, act: u32) {
    let tabs = tabs(s);
    let n = tabs.len();
    s.menu.look.row.resize(n, 0);
    s.menu.look.tab = s.menu.look.tab.min(n - 1);
    let tab = s.menu.look.tab;
    let list = rows(&tabs[tab]);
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
    } else if act & DOWN != 0 && !list.is_empty() {
        s.menu.look.row[tab] = (at + 1) % list.len();
    } else if act & PREV_PAGE != 0 {
        s.menu.look.tab = (tab + n - 1) % n;
        s.menu.look.scroll = 0.0;
    } else if act & NEXT_PAGE != 0 {
        s.menu.look.tab = (tab + 1) % n;
        s.menu.look.scroll = 0.0;
    } else if act & RESET_ALL != 0 {
        s.menu.look.ask_reset = true;
    } else if act & (LEFT | RIGHT | CONFIRM | RESET) != 0 {
        if let Some(&item) = list.get(at) {
            let back = act & LEFT != 0;
            let reset = act & RESET != 0;
            step_item(s, item, back, reset);
        }
    } else if act & BACK != 0 {
        menu::close(s);
    }
}

/// Handles Win32 mouse events while the F10 drawer is open.
/// Returns `true` if the event was consumed by the overlay.
pub fn handle_mouse(s: &mut State, ev: MouseEvent) -> bool {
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
            let prev_row = s.menu.look.hover_row;
            let prev_tab = s.menu.look.hover_tab;
            let prev_rel = s.menu.look.hover_relaunch;
            s.menu.look.hover_row = map.rows.iter().find(|(_, r, _, _)| r.contains(px, py)).map(|(i, _, _, _)| *i);
            s.menu.look.hover_tab = map.tabs.iter().find(|(_, r)| r.contains(px, py)).map(|(i, _)| *i);
            s.menu.look.hover_relaunch = map.relaunch_btn.is_some_and(|r| r.contains(px, py));
            s.menu.look.pad = false;
            if prev_row != s.menu.look.hover_row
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
                s.menu.look.scroll = 0.0;
                show(s);
                return true;
            }
            if let Some((idx, _full, left_r, right_r)) = map.rows.iter().find(|(_, r, _, _)| r.contains(px, py)) {
                let tabs = tabs(s);
                let tab = s.menu.look.tab.min(tabs.len().saturating_sub(1));
                s.menu.look.row.resize(tabs.len(), 0);
                s.menu.look.row[tab] = *idx;
                let list = rows(&tabs[tab]);
                if let Some(&item) = list.get(*idx) {
                    if left_r.contains(px, py) {
                        step_item(s, item, true, false);
                    } else if right_r.contains(px, py) {
                        step_item(s, item, false, false);
                    } else {
                        step_item(s, item, false, false);
                    }
                    show(s);
                }
                return true;
            }
            // Clicking outside the drawer closes it cleanly? Better keep open on misclick unless close btn/Esc.
            map.drawer.is_some_and(|r| r.contains(px, py))
        }
        MouseEvent::RightDown => {
            if s.menu.look.ask_reset {
                s.menu.look.ask_reset = false;
                show(s);
            } else {
                menu::close(s);
            }
            true
        }
        MouseEvent::Wheel { delta } => {
            let step = if delta > 0 { -68.0 } else { 68.0 };
            s.menu.look.scroll = (s.menu.look.scroll + step).max(0.0);
            show(s);
            true
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Control {
    Switch(bool),
    Choice,
    Action,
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
    hover_tab: Option<usize>,
    hover_relaunch: bool,
    scroll: f32,
    help_title: String,
    help_text: String,
    status_line: String,
    pending_any: bool,
    foot_note: Option<String>,
    pad: bool,
    ask_reset: bool,
    text_scale: f32,
}

const TEXTS: [(&str, &str, f32); 4] = [
    ("small", "Compact", 0.94),
    ("medium", "Standard", 1.04),
    ("large", "Large", 1.15),
    ("xlarge", "Extra Large", 1.26),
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
        None => "512 MiB (Default)".to_owned(),
    }
}

fn view(s: &State) -> View {
    let advanced = overlay_mode_is_advanced(s);
    let tabs = tabs(s);
    let tab = s.menu.look.tab.min(tabs.len().saturating_sub(1));
    let list = rows(&tabs[tab]);
    let at = s.menu.look.row.get(tab).copied().unwrap_or(0).min(list.len().saturating_sub(1));
    let mut lines = Vec::new();
    let mut picked = 0;
    let mut n = 0usize;
    let mut pending_any = false;

    for section in &tabs[tab].sections {
        lines.push(Line::Heading(section.title.to_ascii_uppercase()));
        for item in &section.items {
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
                },
                Item::Import => Line::Row {
                    index: row_idx,
                    label: "Import Preset (.ini)".into(),
                    value: "Browse…".into(),
                    values: vec!["Browse…".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                },
                Item::Restart => Line::Row {
                    index: row_idx,
                    label: "Relaunch Game".into(),
                    value: "Relaunch".into(),
                    values: vec!["Relaunch".into()],
                    control: Control::Action,
                    dim: false,
                    pending: false,
                },
                Item::DrawerSide => {
                    let left = drawer_anchor(s) == DrawerAnchor::Left;
                    Line::Row {
                        index: row_idx,
                        label: "Drawer Position".into(),
                        value: if left { "Left".into() } else { "Right".into() },
                        values: vec!["Right".into(), "Left".into()],
                        control: Control::Choice,
                        dim: false,
                        pending: false,
                    }
                }
                Item::OverlayMode => Line::Row {
                    index: row_idx,
                    label: "Settings View".into(),
                    value: if advanced { "Advanced".into() } else { "Basic".into() },
                    values: vec!["Basic".into(), "Advanced".into()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::KeyboardDriving => {
                    let on = mouse::keyboard_driving_wanted();
                    let pending = on != crate::vehicle::keyboard_driving();
                    pending_any |= pending;
                    Line::Row {
                        index: row_idx,
                        label: "Keyboard Driving".into(),
                        value: if on { "On".into() } else { "Off".into() },
                        values: vec!["Off".into(), "On".into()],
                        control: Control::Switch(on),
                        dim: false,
                        pending,
                    }
                }
                Item::Text => Line::Row {
                    index: row_idx,
                    label: "Overlay Text Size".into(),
                    value: text_size(s).1.into(),
                    values: TEXTS.iter().map(|x| x.1.into()).collect(),
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Item::Heap => {
                    let read = super::extra::heap();
                    let pending = super::extra::asked().is_some_and(|a| Some(Some(a)) != read);
                    pending_any |= pending;
                    let shown = super::extra::asked().map(Some).or(read);
                    Line::Row {
                        index: row_idx,
                        label: "NVIDIA Shader Heap".into(),
                        value: shown.map_or_else(|| "Unknown".into(), heap_name),
                        values: super::extra::HEAPS.iter().map(|&mb| heap_name(Some(mb))).collect(),
                        control: Control::Choice,
                        dim: read.is_none(),
                        pending,
                    }
                }
                Item::Console => {
                    let is_s = menu::series_s(s);
                    let running_s = crate::console::current() == crate::console::Console::SeriesS;
                    let pending = !menu::console_fixed() && is_s != running_s;
                    pending_any |= pending;
                    Line::Row {
                        index: row_idx,
                        label: "Console Profile".into(),
                        value: if is_s { "Series S".into() } else { "Series X".into() },
                        values: vec!["Series X".into(), "Series S".into()],
                        control: Control::Choice,
                        dim: menu::console_fixed(),
                        pending,
                    }
                }
                Item::Start(i) => {
                    let o = &super::extra::STARTS[i];
                    let cur = super::extra::current(s, i);
                    let fixed = super::extra::fixed(i);
                    let values: Vec<String> = o.values.iter().map(|v| super::extra::name(v.1).to_owned()).collect();
                    let is_bool = o.values.len() == 2
                        && o.values.iter().all(|v| matches!(v.0, "0" | "1"));
                    let label = match o.key {
                        "display_mode" => "Display Mode",
                        "stretch" => "Stretch Ultrawide",
                        "perf_overlay" => "Startup Perf HUD",
                        "panel_shown" => "Perf HUD (F9)",
                        "panel_corner" => "HUD Corner",
                        "panel_scale" => "HUD Scale",
                        "panel_opacity" => "HUD Opacity",
                        "panel_color" => "HUD Tint",
                        "panel_small_detail" => "Pill Detail",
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
                        "rt_probes" => "RT GI Probes",
                        "aniso_16" => "Anisotropic 16x",
                        "hair_shadows" => "Hair Tile Shadows",
                        "weather_fix" => "Weather Fix",
                        "weather_mode" => "Weather Mode",
                        "weather_variance" => "Weather Variance",
                        "stream_budget" => "Stream Pool Budget",
                        "card_budget" => "VRAM Budget Override",
                        "crash_dred" => "D3D12 DRED (GPU Diag)",
                        "crash_minidump" => "Crash Minidump (.dmp)",
                        "no_letterbox" => "Remove Cutscene Bars",
                        "aim_vignette" => "Aim / ADS Vignette",
                        "fg_camera" => "FG Camera Mode",
                        "dlss_rr_mask" => "RR Mask Mode",
                        "rr_sanitize_color" => "RR Firefly/NaN Guard",
                        "beer_rr" => "Beer RR (Raw Refl.)",
                        "sun_rr" => "RR Sun Shadows",
                        "host_bounded_reap" => "Bounded COM Reaper",
                        "mixed_input" => "Mixed-Input Switch",
                        "ds_touchpad_map" => "Touchpad Map Pan/Zoom",
                        "ds_ps5_feel" => "DualSense PS5 Feel",
                        _ => o.key,
                    };
                    Line::Row {
                        index: row_idx,
                        label: label.to_owned(),
                        value: values[cur].clone(),
                        control: if is_bool { Control::Switch(o.values[cur].0 == "1") } else { Control::Choice },
                        values,
                        dim: fixed,
                        pending: false,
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
                            values: vec![text.clone()],
                            control: Control::Choice,
                            dim: true,
                            pending: false,
                        },
                        None => {
                            let values: Vec<String> = std::iter::once(opt.display_text(None))
                                .chain((0..opt.def.choices.len()).map(|i| opt.display_text(Some(i))))
                                .collect();
                            let texts: Vec<&str> = opt.def.choices.iter().map(|c| c.text).collect();
                            let control = match opt.wanted {
                                Some(i) if texts == ["off", "on"] => Control::Switch(i == 1),
                                _ => Control::Choice,
                            };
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
                            }
                        }
                    }
                }
            };
            lines.push(built);
        }
    }

    let (help_title, help_text, status_line) = match list.get(at) {
        Some(&Item::Opt(o)) => {
            let opt = &s.opts[o];
            let live_note = super::ours_status(opt.def.target);
            let when = match opt.when(s.live) {
                When::Now => "Applies live immediately.",
                When::Reset => "Applies live (triggers clean renderer reset).",
                When::Start(why) => why,
            };
            (
                opt.def.label.to_owned(),
                opt.def.about.to_owned(),
                if live_note.is_empty() { when.to_owned() } else { live_note },
            )
        }
        Some(&Item::Start(i)) => {
            let o = &super::extra::STARTS[i];
            let desc = if o.key.starts_with("panel_") || o.key == "display_mode" {
                "Updates immediately and persists inside settings.ini [jinx]."
            } else if o.key == "crash_dred" || o.key == "crash_minidump" {
                "Controls remote-ready crash bundle capture. Persists inside settings.ini [jinx]."
            } else {
                "Saved to settings.ini [jinx]; click Apply & Relaunch to activate."
            };
            (o.key.replace('_', " ").to_uppercase(), desc.to_owned(), String::new())
        }
        Some(Item::Console) => (
            "Console Profile".into(),
            "Switches target console memory/GPU profile between Series X and Series S.".into(),
            "Restart required to switch profile.".into(),
        ),
        Some(Item::Restart) => (
            "Relaunch Game".into(),
            "Cleanly exits and asks Jinx Launcher to relaunch with updated settings.ini.".into(),
            String::new(),
        ),
        _ => (
            "Jinx Settings".into(),
            "Two-way synced with Jinx Launcher via settings.ini. Click rows or press Enter/Arrows to adjust.".into(),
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
        format!("XeFG {req}x requested — capped to {cap}x by loaded libxess_fg.dll")
    });

    View {
        anchor: drawer_anchor(s),
        advanced,
        pipeline_badge,
        fg_cap_note,
        tabs: tabs.iter().map(|t| t.name.to_owned()).collect(),
        tab,
        lines,
        picked,
        hover_row: s.menu.look.hover_row,
        hover_tab: s.menu.look.hover_tab,
        hover_relaunch: s.menu.look.hover_relaunch,
        scroll: s.menu.look.scroll,
        help_title,
        help_text,
        status_line,
        pending_any,
        foot_note: s.menu.note.clone(),
        pad: s.menu.look.pad,
        ask_reset: s.menu.look.ask_reset,
        text_scale: text_size(s).2,
    }
}

pub(super) fn show(s: &State) -> bool {
    if s.opts.is_empty() {
        return false;
    }
    let v = view(s);
    let anchor = v.anchor;
    if paint(&v, 640, 360).is_none() {
        return false;
    }
    larp_gpu::overlay::show_painted_drawer(Arc::new(move |w, h| paint(&v, w, h)), anchor);
    true
}

// ------------------------------------------------------------------ Warm Noir GDI Canvas

type Rgb = (u8, u8, u8);

const BG_TOP: Rgb = (0x15, 0x13, 0x18);
const BG_BOT: Rgb = (0x0C, 0x0B, 0x0E);
const CARD: Rgb = (0x1D, 0x1A, 0x20);
const CARD_HI: Rgb = (0x2B, 0x24, 0x1C);
const GOLD: Rgb = (0xE4, 0xB8, 0x6A);
const GOLD_HI: Rgb = (0xF5, 0xD6, 0x98);
const IVORY: Rgb = (0xF5, 0xF1, 0xEB);
const MUTED: Rgb = (0x9C, 0x93, 0x88);
const BORDER: Rgb = (0x3D, 0x36, 0x2D);
const AMBER: Rgb = (0xEE, 0xA8, 0x4C);
const INK: Rgb = (0x0C, 0x0B, 0x0E);

const HEAD_FACE: &str = "Bahnschrift SemiBold Condensed";
const BODY_FACE: &str = "Segoe UI";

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
    fn GdiFlush() -> i32;
}

type Font = (&'static str, u32, i32);

struct Canvas {
    dc: *mut c_void,
    bitmap: *mut c_void,
    old: *mut c_void,
    bits: *mut u8,
    w: i32,
    h: i32,
    fonts: HashMap<Font, *mut c_void>,
}

impl Canvas {
    fn new(w: u32, h: u32) -> Option<Canvas> {
        let info = BitmapInfo {
            header: BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width: w as i32,
                height: -(h as i32),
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
            Some(Canvas { dc, bitmap, old, bits: bits.cast(), w: w as i32, h: h as i32, fonts: HashMap::new() })
        }
    }

    fn px(&mut self) -> &mut [u8] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize)
        }
    }

    fn font(&mut self, key: Font) -> *mut c_void {
        *self.fonts.entry(key).or_insert_with(|| {
            let name: Vec<u16> = key.0.encode_utf16().chain([0]).collect();
            unsafe { CreateFontW(-(key.1 as i32), 0, 0, 0, key.2, 0, 0, 0, 1, 0, 0, 4, 0, name.as_ptr()) }
        })
    }

    fn width(&mut self, text: &str, font: Font) -> f32 {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut sz = GdiSize { cx: 0, cy: 0 };
        unsafe {
            SelectObject(self.dc, f);
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut sz);
        }
        sz.cx as f32
    }

    fn text(&mut self, x: f32, mid: f32, text: &str, font: Font, (r, g, b): Rgb) {
        let f = self.font(font);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let top = mid - font.1 as f32 * 0.62;
        unsafe {
            SelectObject(self.dc, f);
            SetTextColor(self.dc, u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16);
            TextOutW(self.dc, x.round() as i32, top.round() as i32, wide.as_ptr(), wide.len() as i32);
        }
    }

    fn text_right(&mut self, right: f32, mid: f32, text: &str, font: Font, rgb: Rgb) {
        let w = self.width(text, font);
        self.text(right - w, mid, text, font, rgb);
    }

    fn fitted(&mut self, text: &str, font: Font, room: f32) -> String {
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

    fn put(px: &mut [u8], w: i32, h: i32, x: i32, y: i32, (r, g, b): Rgb, a: f32) {
        if x < 0 || y < 0 || x >= w || y >= h || a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let i = (y * w + x) as usize * 4;
        let p = &mut px[i..i + 4];
        p[0] = mix(p[0], b, a);
        p[1] = mix(p[1], g, a);
        p[2] = mix(p[2], r, a);
        let old = if p[3] == 0 { 255.0 } else { f32::from(p[3]) };
        p[3] = (old + (255.0 - old) * a).round().clamp(1.0, 255.0) as u8;
    }

    fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, rgb: Rgb, a: f32) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        for y in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(h) {
            for x in (x0.floor() as i32).max(0)..(x1.ceil() as i32).min(w) {
                Self::put(px, w, h, x, y, rgb, a);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rounded(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32, fill: Rgb, alpha: f32, border: Option<(Rgb, f32)>) {
        let (w, h) = (self.w, self.h);
        let px = self.px();
        let rw = (x1 - x0).max(1.0);
        let rh = (y1 - y0).max(1.0);
        let rr = r.min(rw * 0.5).min(rh * 0.5);
        let cx = (x0 + x1) * 0.5;
        let cy = (y0 + y1) * 0.5;
        let hx = rw * 0.5 - rr;
        let hy = rh * 0.5 - rr;
        for py in (y0.floor() as i32 - 1).max(0)..(y1.ceil() as i32 + 1).min(h) {
            let fy = py as f32 + 0.5;
            let dy = (fy - cy).abs() - hy;
            for p_x in (x0.floor() as i32 - 1).max(0)..(x1.ceil() as i32 + 1).min(w) {
                let fx = p_x as f32 + 0.5;
                let dx = (fx - cx).abs() - hx;
                let sdf = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - rr;
                let cov = (0.5 - sdf).clamp(0.0, 1.0);
                if cov > 0.0 {
                    Self::put(px, w, h, p_x, py, fill, alpha * cov);
                    if let Some((bc, ba)) = border {
                        let inner = (0.5 - (sdf + 1.0)).clamp(0.0, 1.0);
                        let ring = (cov - inner).clamp(0.0, 1.0);
                        if ring > 0.0 {
                            Self::put(px, w, h, p_x, py, bc, ba * ring);
                        }
                    }
                }
            }
        }
    }

    fn finish(mut self) -> Vec<[u8; 4]> {
        self.px()
            .chunks_exact(4)
            .map(|p| [p[2], p[1], p[0], if p[3] == 0 { 255 } else { p[3] }])
            .collect()
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            for &f in self.fonts.values() {
                DeleteObject(f);
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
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

fn paint(v: &View, out_w: u32, out_h: u32) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    if out_w < 320 || out_h < 200 {
        return None;
    }
    let k = (out_h as f32 / 1080.0).max(0.58);
    let ts = v.text_scale;
    // Side-drawer width (~43% of 1080p viewport, clamped so game scene stays clearly visible).
    let dw = ((out_w as f32 * 0.43).clamp(420.0 * k, 860.0 * k)).round() as u32;
    let dh = out_h;
    let mut c = Canvas::new(dw, dh)?;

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

    // Vertical obsidian glass gradient backdrop
    {
        let alpha = 224u8; // ~88% opacity
        let fh = (dh.max(2) - 1) as f32;
        let px = c.px();
        for y in 0..dh as usize {
            let col = mix_rgb(BG_TOP, BG_BOT, y as f32 / fh);
            for x in 0..dw as usize {
                let i = (y * dw as usize + x) * 4;
                px[i..i + 4].copy_from_slice(&[col.2, col.1, col.0, alpha]);
            }
        }
    }

    // Gold hairline separator on the inner game-facing edge
    let edge_x = if v.anchor == DrawerAnchor::Left { dw as f32 - 2.0 * k } else { 0.0 };
    c.rect(edge_x, 0.0, edge_x + (1.5 * k).max(1.0), dh as f32, GOLD, 0.50);

    let pad = 26.0 * k;
    let right = dw as f32 - pad;
    let mut y = 24.0 * k;

    // Header: JINX emblem + active pipeline chip + Basic/Advanced pill + Close button
    let f_brand = (HEAD_FACE, (28.0 * k * ts).round().max(12.0) as u32, 700);
    let f_sub = (BODY_FACE, (13.0 * k * ts).round().max(10.0) as u32, 600);
    let f_tab = (HEAD_FACE, (15.5 * k * ts).round().max(10.0) as u32, 600);
    let f_sec = (HEAD_FACE, (14.0 * k * ts).round().max(10.0) as u32, 600);
    let f_label = (BODY_FACE, (16.5 * k * ts).round().max(10.0) as u32, 400);
    let f_val = (BODY_FACE, (15.5 * k * ts).round().max(10.0) as u32, 600);
    let f_help = (BODY_FACE, (14.0 * k * ts).round().max(10.0) as u32, 400);

    c.rect(pad, y + 4.0 * k, pad + 3.5 * k, y + 26.0 * k, GOLD, 0.95);
    c.text(pad + 12.0 * k, y + 15.0 * k, "JINX OVERLAY", f_brand, GOLD_HI);

    // Close button [X]
    let close_sz = 30.0 * k;
    let cx0 = right - close_sz;
    c.rounded(cx0, y + 1.0 * k, right, y + 1.0 * k + close_sz, 7.0 * k, CARD, 0.95, Some((BORDER, 0.9)));
    let xw = c.width("×", f_brand);
    c.text(cx0 + (close_sz - xw) * 0.5, y + 15.0 * k, "×", f_brand, IVORY);
    hits.close_btn = Some(to_screen(cx0, y + 1.0 * k, right, y + 1.0 * k + close_sz));

    // Basic | Advanced segmented pill
    let seg_w = 176.0 * k;
    let seg_h = 30.0 * k;
    let sx0 = cx0 - 10.0 * k - seg_w;
    let sy0 = y + 1.0 * k;
    c.rounded(sx0, sy0, sx0 + seg_w, sy0 + seg_h, seg_h * 0.5, CARD, 0.95, Some((BORDER, 0.9)));
    let half_w = seg_w * 0.5;
    if !v.advanced {
        c.rounded(sx0 + 2.0, sy0 + 2.0, sx0 + half_w - 1.0, sy0 + seg_h - 2.0, seg_h * 0.5, GOLD, 0.95, None);
    } else {
        c.rounded(sx0 + half_w + 1.0, sy0 + 2.0, sx0 + seg_w - 2.0, sy0 + seg_h - 2.0, seg_h * 0.5, GOLD, 0.95, None);
    }
    let bw = c.width("Basic", f_sub);
    c.text(sx0 + (half_w - bw) * 0.5, sy0 + seg_h * 0.5, "Basic", f_sub, if !v.advanced { INK } else { MUTED });
    let aw = c.width("Advanced", f_sub);
    c.text(sx0 + half_w + (half_w - aw) * 0.5, sy0 + seg_h * 0.5, "Advanced", f_sub, if v.advanced { INK } else { MUTED });
    hits.mode_basic = Some(to_screen(sx0, sy0, sx0 + half_w, sy0 + seg_h));
    hits.mode_advanced = Some(to_screen(sx0 + half_w, sy0, sx0 + seg_w, sy0 + seg_h));

    y += 40.0 * k;

    // Live pipeline badge pill + optional XeFG cap note
    let chip_w = (c.width(&v.pipeline_badge, f_sub) + 22.0 * k).min(right - pad);
    c.rounded(pad, y, pad + chip_w, y + 24.0 * k, 12.0 * k, (0x24, 0x1E, 0x16), 0.95, Some((GOLD, 0.45)));
    c.text(pad + 11.0 * k, y + 12.0 * k, &v.pipeline_badge, f_sub, GOLD_HI);
    if let Some(cap) = &v.fg_cap_note {
        let cap_fit = c.fitted(cap, f_sub, (right - (pad + chip_w + 10.0 * k)).max(40.0));
        c.text(pad + chip_w + 10.0 * k, y + 12.0 * k, &cap_fit, f_sub, AMBER);
    }
    y += 34.0 * k;

    // Pending restart banner with one-click Apply & Relaunch
    if v.pending_any {
        let bh = 38.0 * k;
        c.rounded(pad, y, right, y + bh, 8.0 * k, (0x2D, 0x22, 0x14), 0.95, Some((AMBER, 0.65)));
        c.text(pad + 12.0 * k, y + bh * 0.5, "Restart required to apply pending changes", f_sub, AMBER);
        let btn_w = 138.0 * k;
        let bx0 = right - btn_w - 6.0 * k;
        let bg = if v.hover_relaunch { GOLD_HI } else { GOLD };
        c.rounded(bx0, y + 5.0 * k, bx0 + btn_w, y + bh - 5.0 * k, 6.0 * k, bg, 1.0, None);
        let label = "Apply & Relaunch";
        let lw = c.width(label, f_sub);
        c.text(bx0 + (btn_w - lw) * 0.5, y + bh * 0.5, label, f_sub, INK);
        hits.relaunch_btn = Some(to_screen(bx0, y + 5.0 * k, bx0 + btn_w, y + bh - 5.0 * k));
        y += bh + 10.0 * k;
    }

    // Category tabs strip
    let mut tx = pad;
    let th = 30.0 * k;
    let t_gap = 6.0 * k;
    for (i, tname) in v.tabs.iter().enumerate() {
        let tw = c.width(tname, f_tab) + 22.0 * k;
        if tx + tw > right {
            tx = pad;
            y += th + 6.0 * k;
        }
        let active = i == v.tab;
        let hov = v.hover_tab == Some(i);
        let fill = if active {
            GOLD
        } else if hov {
            CARD_HI
        } else {
            CARD
        };
        let border = if active { None } else { Some((BORDER, 0.8)) };
        c.rounded(tx, y, tx + tw, y + th, 7.0 * k, fill, if active { 0.96 } else { 0.78 }, border);
        let lw = c.width(tname, f_tab);
        c.text(tx + (tw - lw) * 0.5, y + th * 0.5, tname, f_tab, if active { INK } else { IVORY });
        hits.tabs.push((i, to_screen(tx, y, tx + tw, y + th)));
        tx += tw + t_gap;
    }
    y += th + 14.0 * k;
    c.rect(pad, y, right, y + (1.0 * k).max(1.0), GOLD, 0.20);
    y += 12.0 * k;

    // Scrollable settings list region
    let footer_h = 122.0 * k;
    let list_top = y;
    let list_bot = (dh as f32 - footer_h).max(list_top + 120.0 * k);
    hits.list_area = Some(to_screen(pad, list_top, right, list_bot));

    let row_h = 46.0 * k;
    let sec_h = 28.0 * k;
    let mut ys = Vec::with_capacity(v.lines.len());
    let mut ly = list_top;
    for l in &v.lines {
        let h = match l {
            Line::Heading(_) => sec_h,
            Line::Row { .. } => row_h,
        };
        ys.push((ly, ly + h));
        ly += h + 4.0 * k;
    }
    let content_h = (ly - list_top).max(0.0);
    let max_scroll = (content_h - (list_bot - list_top)).max(0.0);
    let mut scroll = v.scroll.clamp(0.0, max_scroll);
    // Keep keyboard-selected row visible
    if let Some(&(sy0, sy1)) = ys.get(v.picked) {
        if sy1 - scroll > list_bot {
            scroll = (sy1 - list_bot).clamp(0.0, max_scroll);
        }
        if sy0 - scroll < list_top {
            scroll = (sy0 - list_top).clamp(0.0, max_scroll);
        }
    }

    for (i, (line, &(y0, y1))) in v.lines.iter().zip(&ys).enumerate() {
        let (ry0, ry1) = (y0 - scroll, y1 - scroll);
        if ry1 < list_top + 1.0 || ry0 > list_bot - 1.0 {
            continue;
        }
        let mid = (ry0 + ry1) * 0.5;
        match line {
            Line::Heading(title) => {
                c.text(pad + 2.0 * k, mid + 2.0 * k, title, f_sec, GOLD);
            }
            Line::Row { index, label, value, values, control, dim, pending } => {
                let selected = i == v.picked;
                let hovered = v.hover_row == Some(*index);
                let fill = if selected {
                    CARD_HI
                } else if hovered {
                    (0x23, 0x1F, 0x26)
                } else {
                    CARD
                };
                let bdr = if selected {
                    Some((GOLD, 0.72))
                } else if hovered {
                    Some((GOLD, 0.30))
                } else {
                    Some((BORDER, 0.45))
                };
                c.rounded(pad, ry0, right, ry1, 8.0 * k, fill, 0.88, bdr);
                if selected {
                    c.rect(pad + 1.0, ry0 + 8.0 * k, pad + 3.5 * k, ry1 - 8.0 * k, GOLD, 1.0);
                }
                let ink = if *dim { MUTED } else { IVORY };
                let lbl = c.fitted(label, f_label, (right - pad) * 0.54);
                c.text(pad + 14.0 * k, mid, &lbl, f_label, ink);
                if *pending {
                    let lw = c.width(&lbl, f_label);
                    c.rounded(pad + 20.0 * k + lw, mid - 3.5 * k, pad + 27.0 * k + lw, mid + 3.5 * k, 3.5 * k, AMBER, 0.95, None);
                }

                // Controls aligned right
                match control {
                    Control::Switch(on) => {
                        let tw = 48.0 * k;
                        let th = 22.0 * k;
                        let tx0 = right - 14.0 * k - tw;
                        let ty0 = mid - th * 0.5;
                        let track = if *on { GOLD } else { (0x3A, 0x34, 0x3E) };
                        c.rounded(tx0, ty0, tx0 + tw, ty0 + th, th * 0.5, track, 1.0, None);
                        let kr = th * 0.5 - 3.0 * k;
                        let kx = if *on { tx0 + tw - th * 0.5 } else { tx0 + th * 0.5 };
                        c.rounded(kx - kr, mid - kr, kx + kr, mid + kr, kr, INK, 0.95, None);
                        let state_lbl = if *on { "ON" } else { "OFF" };
                        c.text_right(tx0 - 10.0 * k, mid, state_lbl, f_sub, if *on { GOLD_HI } else { MUTED });
                    }
                    Control::Action => {
                        let bw = 98.0 * k;
                        let bx0 = right - 14.0 * k - bw;
                        c.rounded(bx0, mid - 13.0 * k, right - 14.0 * k, mid + 13.0 * k, 6.0 * k, GOLD, 0.92, None);
                        let vw = c.width(value, f_sub);
                        c.text(bx0 + (bw - vw) * 0.5, mid, value, f_sub, INK);
                    }
                    Control::Choice => {
                        let shown = c.fitted(value, f_val, (right - pad) * 0.36);
                        if values.len() > 1 {
                            c.text_right(right - 14.0 * k, mid, "›", f_val, GOLD);
                            c.text_right(right - 30.0 * k, mid, &shown, f_val, if selected { GOLD_HI } else { IVORY });
                            let sw = c.width(&shown, f_val);
                            c.text_right(right - 38.0 * k - sw, mid, "‹", f_val, GOLD);
                        } else {
                            c.text_right(right - 14.0 * k, mid, &shown, f_val, MUTED);
                        }
                    }
                }
                let mid_x = (pad + right) * 0.55;
                hits.rows.push((
                    *index,
                    to_screen(pad, ry0, right, ry1),
                    to_screen(pad, ry0, mid_x, ry1),
                    to_screen(mid_x, ry0, right, ry1),
                ));
            }
        }
    }

    // Footer inspector card + key hints
    let fy0 = list_bot + 10.0 * k;
    let fy1 = dh as f32 - 20.0 * k;
    c.rounded(pad, fy0, right, fy1, 10.0 * k, CARD, 0.92, Some((BORDER, 0.7)));
    c.text(pad + 14.0 * k, fy0 + 18.0 * k, &v.help_title, f_sec, GOLD_HI);
    let mut hy = fy0 + 36.0 * k;
    for l in c.wrap(&v.help_text, f_help, right - pad - 28.0 * k).into_iter().take(2) {
        c.text(pad + 14.0 * k, hy, &l, f_help, MUTED);
        hy += 17.0 * k;
    }
    let foot_msg = v.foot_note.as_deref().unwrap_or(&v.status_line);
    if !foot_msg.is_empty() {
        let fit = c.fitted(foot_msg, f_help, right - pad - 28.0 * k);
        c.text(pad + 14.0 * k, fy1 - 30.0 * k, &fit, f_help, GOLD);
    }
    let hints = if v.pad {
        "LB/RB Tabs · D-Pad Navigate · X Reset · Y Reset Tab · B Close"
    } else {
        "Q/E Tabs · Arrows/Click · Wheel Scroll · Space Reset · F Reset Tab · Esc Close"
    };
    c.text(pad + 14.0 * k, fy1 - 12.0 * k, hints, (BODY_FACE, (11.5 * k).max(9.0) as u32, 400), MUTED);

    // Optional Reset-Tab confirmation overlay
    if v.ask_reset {
        c.rect(0.0, 0.0, dw as f32, dh as f32, BG_BOT, 0.85);
        let cw = 360.0 * k;
        let ch = 160.0 * k;
        let x0 = (dw as f32 - cw) * 0.5;
        let y0 = (dh as f32 - ch) * 0.5;
        c.rounded(x0, y0, x0 + cw, y0 + ch, 12.0 * k, CARD, 0.98, Some((GOLD, 0.7)));
        c.text(x0 + 22.0 * k, y0 + 34.0 * k, "RESET THIS TAB?", f_brand, GOLD_HI);
        c.text(x0 + 22.0 * k, y0 + 66.0 * k, "Restore all editable options on this tab to default.", f_help, IVORY);
        let bw = 120.0 * k;
        let bh = 36.0 * k;
        let by = y0 + ch - bh - 20.0 * k;
        c.rounded(x0 + 22.0 * k, by, x0 + 22.0 * k + bw, by + bh, 7.0 * k, GOLD, 1.0, None);
        c.text(x0 + 22.0 * k + 44.0 * k, by + bh * 0.5, "Yes", f_sub, INK);
        c.rounded(x0 + cw - 22.0 * k - bw, by, x0 + cw - 22.0 * k, by + bh, 7.0 * k, CARD_HI, 1.0, Some((BORDER, 1.0)));
        c.text(x0 + cw - 22.0 * k - 78.0 * k, by + bh * 0.5, "Cancel", f_sub, IVORY);
        hits.reset_yes = Some(to_screen(x0 + 22.0 * k, by, x0 + 22.0 * k + bw, by + bh));
        hits.reset_no = Some(to_screen(x0 + cw - 22.0 * k - bw, by, x0 + cw - 22.0 * k, by + bh));
    }

    *HITMAP.lock().unwrap_or_else(|e| e.into_inner()) = Some(hits);
    Some((dw, dh, c.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untested_tab_buckets_match_categories() {
        assert_eq!(untested_tab("shadow_soft_shadows"), 1);
        assert_eq!(untested_tab("rt_local_shadows"), 1);
        assert_eq!(untested_tab("water_quality"), 3);
        assert_eq!(untested_tab("tex_lod_scale_hd"), 2);
        assert_eq!(untested_tab("lighting_quality"), 0);
    }

    #[test]
    fn drawer_paints_warm_noir_rgba() {
        let v = View {
            anchor: DrawerAnchor::Right,
            advanced: false,
            pipeline_badge: "DLSS · K  ·  XeFG 2x (Cap)".into(),
            fg_cap_note: Some("XeFG 3x requested — capped to 2x".into()),
            tabs: vec!["UPSCALING & FG".into(), "DISPLAY & HDR".into()],
            tab: 0,
            lines: vec![
                Line::Heading("SUPER RESOLUTION".into()),
                Line::Row {
                    index: 0,
                    label: "DLSS preset".into(),
                    value: "k".into(),
                    values: vec!["default".into(), "k".into()],
                    control: Control::Choice,
                    dim: false,
                    pending: false,
                },
                Line::Row {
                    index: 1,
                    label: "Native HDR".into(),
                    value: "On".into(),
                    values: vec!["Off".into(), "On".into()],
                    control: Control::Switch(true),
                    dim: false,
                    pending: true,
                },
            ],
            picked: 1,
            hover_row: Some(1),
            hover_tab: None,
            hover_relaunch: false,
            scroll: 0.0,
            help_title: "DLSS preset".into(),
            help_text: "Transformer model preset switches live.".into(),
            status_line: "Live".into(),
            pending_any: true,
            foot_note: None,
            pad: false,
            ask_reset: false,
            text_scale: 1.0,
        };
        let (w, h, px) = paint(&v, 1920, 1080).expect("painted");
        assert!(w > 500 && h == 1080 && px.len() == (w * h) as usize);
        assert!(px.iter().any(|p| p[3] == 224));
    }
}
