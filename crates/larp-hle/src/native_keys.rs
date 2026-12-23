//! Native per-action mouse & keyboard mapper (`bindings.ini`) for build `1.0.2.1`.
//!
//! Reverse-engineered from `game_scarlett_master.exe` (preferred base `0x140000000`):
//! - The title imports `GameInput.dll` ordinal `#1` (`GameInputCreate`) and polls
//!   only `GameInputKindGamepad` (`0x40000`) and `GameInputKindKeyboard` (`0x10`);
//!   it never queries `GameInputKindMouse` (`0x20`).
//! - RAGE 9's full `INPUT_*` action table (`0x35a` = 858 JOAAT hashes) sits at
//!   RVA `0x0619_1240`.
//! - `g_ActionHashMap` (`0x0ab7_7b90`) is a Swiss table mapping `input_hash: u32`
//!   to `(ctx_idx: u16, scheme: u8)` entries (`0x140b1b050`).
//! - `g_ActionCtxArray` (`0x0ab7_7bd8`) points to `0x160`-byte action entries:
//!   - `+0xd0`: `ioValue` (`+0xd4`: channel count `u32`, `+0xd8`: channel ptr,
//!     `+0x114`: active flag, `+0x115`: enabled, `+0x116`: disabled, `+0x118`: flags)
//!   - `+0x158`: state bits (`bit 0` = non-zero this tick, `bit 1` = initialized)
//! - Each input tick (`0x1441cb900`), after `0x14544ac20` rotates `prev <- cur`
//!   and `0x1441cbcc0` dispatches queued source events, `0x1441cb957` calls
//!   `0x1455ca7f0` while holding the `0x14ab77b98` lock.
//!
//! We redirect the 5-byte call at `0x041c_b957` (`e8 94 ee 3f 01`) to run our
//! `bindings.ini` evaluator right after `0x1455ca7f0` returns (still on the
//! single input thread under the already-held lock, zero lock recursion). Each
//! matched `INPUT_*` action is written via the title's own
//! `ioValue::WriteChannel` (`0x043a_25f0`), preserving native `IsPressed`,
//! `IsJustPressed`, `IsJustReleased`, `GetNormal`, history ring buffers, and
//! context gating.
//!
//! Grammar supported in `bindings.ini`:
//! - Settings: `Sensitivity`, `AimSensitivity`, `InvertY`, `NativeAim`, `MenuMouse`, `Scheme`
//! - Pad button binds: `MoveUp/Down/Left/Right`, `RT`, `LT`, `RB`, `LB`, `A`, `B`, `X`, `Y`,
//!   `LS`, `RS`, `View`, `Menu`, `DpadUp/Down/Left/Right` (used for key-cap prompts and
//!   compatible with `gameinput::mouse`)
//! - Action binds: `INPUT_NAME = key, ... [@ INPUT_CONTEXT]` (leading `none` clears the
//!   inherited pad-button channels when no physical controller is active)
//! - Axis binds: `Axis INPUT_NAME = pos_key, neg_key [, Mouse] [@ INPUT_CONTEXT]`
//! - Aliases: `Alias INPUT_NEW = INPUT_EXISTING`
//! - Raw hex hashes: `INPUT_0xE0C80020 = 1 @ INPUT_JUMP`
//!
//! Controlled by `LARP_NATIVE_KEYS`:
//! - unset / `auto` (default): active when a `bindings.ini` containing at least one
//!   `INPUT_*` / `Axis` rule is found and the image matches build `1.0.2.1`
//! - `1` / `on` / `true`: force enabled (still requires build `1.0.2.1` and verified bytes)
//! - `0` / `off` / `false`: disable completely

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use larp_core::pad::PadControl;
use larp_loader::callhook::{self, Regs};

use crate::modules::gameinput::mouse;

/// First 16 hex digits of build 1.0.2.1's BLAKE3 hash.
const BUILD_1_0_2_1: &str = "b99f876b74d4a77f";

// Verified RVAs (build 1.0.2.1, preferred base 0x140000000).
const MAPPER_FINALIZE_SITE: usize = 0x041c_b957;
const MAPPER_FINALIZE_TARGET: usize = 0x055c_a7f0;
const ACTION_HASH_MAP: usize = 0x0ab7_7b90;
const ACTION_CTX_ARRAY: usize = 0x0ab7_7bd8;
const ACTIVE_SCHEME: usize = 0x0ab7_a315;
const IO_VALUE_WRITE_CHANNEL: usize = 0x043a_25f0;

const ACTION_ENTRY_STRIDE: usize = 0x160;
const ACTION_IO_VALUE_OFF: usize = 0xd0;
const ACTION_CHAN_COUNT_OFF: usize = 0xd4;
const ACTION_CHAN_PTR_OFF: usize = 0xd8;
const ACTION_ENABLED_OFF: usize = 0x115;
const ACTION_DISABLED_OFF: usize = 0x116;
const ACTION_FLAGS_OFF: usize = 0x118;
const ACTION_STATE_BITS_OFF: usize = 0x158;
const CHAN_CUR_VAL_OFF: usize = 0x04;
const MAX_SANITY_CHANNELS: u32 = 16;

/// Source ID passed to `ioValue::WriteChannel` for keyboard-driven actions (slot 0 = keyboard).
const SRC_KEYBOARD: u32 = 0x0000_00fe;
/// Source ID passed to `ioValue::WriteChannel` for mouse-driven actions (slot 0 = mouse).
const SRC_MOUSE: u32 = 0x0000_1000;

/// Swiss-table empty slot marker (`vpsignb(0x80, 0x80) == 0x80`, negative).
const SWISS_EMPTY: u8 = 0x80;
const SWISS_GROUP_STRIDE: usize = 0x90;

const DEFAULT_AXIS_SCALE: f32 = 24.0;
const MAX_WHEEL_PULSES_PER_TICK: i32 = 8;

/// Jenkins One-At-A-Time hash (lowercase ASCII), matching RAGE `atStringHash`.
pub fn joaat(text: &str) -> u32 {
    let mut h: u32 = 0;
    for b in text.bytes() {
        h = h.wrapping_add(u32::from(b.to_ascii_lowercase()));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h = h.wrapping_add(h << 15);
    h
}

/// Parses either a named `INPUT_*` token (hashed via [`joaat`]) or raw `INPUT_0xXXXXXXXX`.
pub fn parse_input_hash(name: &str) -> Option<u32> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed
        .strip_prefix("INPUT_0x")
        .or_else(|| trimmed.strip_prefix("INPUT_0X"))
        .or_else(|| trimmed.strip_prefix("0x"))
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        return u32::from_str_radix(rest, 16).ok();
    }
    Some(joaat(trimmed))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputToken {
    Vk(u8),
    WheelUp,
    WheelDown,
    MouseAxis,
}

impl InputToken {
    pub fn parse(raw: &str) -> Option<Self> {
        let s = raw.trim();
        if s.is_empty() {
            return None;
        }
        match s.to_ascii_lowercase().as_str() {
            "wheelup" | "wheel_up" | "mwheelup" | "scrollup" => Some(Self::WheelUp),
            "wheeldown" | "wheel_down" | "mwheeldown" | "scrolldown" => Some(Self::WheelDown),
            "mouse" | "mouseaxis" | "mouse_axis" => Some(Self::MouseAxis),
            _ => mouse::parse_vk(s).map(Self::Vk),
        }
    }

    fn is_mouse(self) -> bool {
        match self {
            Self::Vk(vk) => matches!(vk, 0x01 | 0x02 | 0x04 | 0x05 | 0x06),
            Self::WheelUp | Self::WheelDown | Self::MouseAxis => true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum RuleKind {
    /// Digital action (`0.0` or `1.0`).
    Button { tokens: Vec<InputToken> },
    /// Signed axis (`-1.0..=1.0`): positive token, negative token, optional mouse axis.
    Axis {
        pos: Option<InputToken>,
        neg: Option<InputToken>,
        mouse: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActionRule {
    pub action_name: String,
    pub action_hash: u32,
    pub context_hash: Option<u32>,
    pub clear_existing: bool,
    pub kind: RuleKind,
}

#[derive(Clone, Debug, Default)]
pub struct BindingsConfig {
    pub path: Option<PathBuf>,
    pub scheme: Option<String>,
    pub sensitivity: Option<f32>,
    pub aim_sensitivity: Option<f32>,
    pub invert_y: Option<bool>,
    pub native_aim: bool,
    pub menu_mouse: bool,
    pub buttons: Vec<(PadControl, Vec<u8>)>,
    pub move_up: Option<u8>,
    pub move_down: Option<u8>,
    pub move_left: Option<u8>,
    pub move_right: Option<u8>,
    pub aliases: HashMap<String, String>,
    pub rules: Vec<ActionRule>,
}

impl BindingsConfig {
    pub fn has_action_rules(&self) -> bool {
        !self.rules.is_empty()
    }
}

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn pad_control_of(name: &str) -> Option<PadControl> {
    use PadControl as C;
    match name.trim().to_ascii_lowercase().as_str() {
        "a" => Some(C::A),
        "b" => Some(C::B),
        "x" => Some(C::X),
        "y" => Some(C::Y),
        "lb" | "leftshoulder" => Some(C::LeftShoulder),
        "rb" | "rightshoulder" => Some(C::RightShoulder),
        "lt" | "lefttrigger" => Some(C::LeftTrigger),
        "rt" | "righttrigger" => Some(C::RightTrigger),
        "ls" | "leftstick" => Some(C::LeftStick),
        "rs" | "rightstick" => Some(C::RightStick),
        "view" | "back" | "select" => Some(C::View),
        "menu" | "start" => Some(C::Menu),
        "dpadup" | "dpad_up" => Some(C::Up),
        "dpaddown" | "dpad_down" => Some(C::Down),
        "dpadleft" | "dpad_left" => Some(C::Left),
        "dpadright" | "dpad_right" => Some(C::Right),
        _ => None,
    }
}

fn resolve_alias<'a>(name: &'a str, aliases: &'a HashMap<String, String>) -> &'a str {
    let mut cur = name;
    for _ in 0..8 {
        let key = cur.to_ascii_uppercase();
        let Some(next) = aliases.get(&key) else {
            break;
        };
        if next.eq_ignore_ascii_case(cur) {
            break;
        }
        cur = next.as_str();
    }
    cur
}

/// Parses a `bindings.ini` text document (BOM-safe, `#` and `;` comments).
pub fn parse_bindings_ini(text: &str) -> BindingsConfig {
    let mut cfg = BindingsConfig {
        native_aim: true,
        menu_mouse: true,
        ..Default::default()
    };
    let mut raw_rules: Vec<(bool, String, String)> = Vec::new();
    let mut button_map: Vec<(PadControl, Vec<u8>)> = Vec::new();
    let button_order = [
        PadControl::Menu,
        PadControl::View,
        PadControl::A,
        PadControl::B,
        PadControl::X,
        PadControl::Y,
        PadControl::Up,
        PadControl::Down,
        PadControl::Left,
        PadControl::Right,
        PadControl::LeftShoulder,
        PadControl::RightShoulder,
        PadControl::LeftStick,
        PadControl::RightStick,
        PadControl::LeftTrigger,
        PadControl::RightTrigger,
    ];

    for raw_line in text.trim_start_matches('\u{FEFF}').lines() {
        let trimmed = raw_line.trim();
        if let Some(comment) = trimmed.strip_prefix('#').or_else(|| trimmed.strip_prefix(';')) {
            if let Some((k, v)) = comment.split_once('=')
                && k.trim().eq_ignore_ascii_case("scheme")
            {
                let scheme = v.trim();
                if !scheme.is_empty() {
                    cfg.scheme = Some(scheme.to_ascii_lowercase());
                }
            }
            continue;
        }
        let code = raw_line.split(['#', ';']).next().unwrap_or("").trim();
        if code.is_empty() || code.starts_with('[') {
            continue;
        }
        let Some((lhs, rhs)) = code.split_once('=') else {
            continue;
        };
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if lhs.is_empty() {
            continue;
        }

        if let Some(rest) = lhs
            .strip_prefix("Alias ")
            .or_else(|| lhs.strip_prefix("alias "))
        {
            let from = rest.trim().to_ascii_uppercase();
            let to = rhs.trim().to_owned();
            if !from.is_empty() && !to.is_empty() {
                cfg.aliases.insert(from, to);
            }
            continue;
        }
        if let Some(rest) = lhs
            .strip_prefix("Axis ")
            .or_else(|| lhs.strip_prefix("axis "))
        {
            raw_rules.push((true, rest.trim().to_owned(), rhs.to_owned()));
            continue;
        }

        match lhs.to_ascii_lowercase().as_str() {
            "scheme" => {
                if !rhs.is_empty() {
                    cfg.scheme = Some(rhs.to_ascii_lowercase());
                }
            }
            "sensitivity" => {
                cfg.sensitivity = rhs
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.01);
            }
            "aimsensitivity" | "aim_sensitivity" | "ads_sensitivity" => {
                cfg.aim_sensitivity = rhs
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.01);
            }
            "inverty" | "invert_y" => cfg.invert_y = parse_bool(rhs),
            "nativeaim" | "native_aim" => {
                if let Some(b) = parse_bool(rhs) {
                    cfg.native_aim = b;
                }
            }
            "menumouse" | "menu_mouse" => {
                if let Some(b) = parse_bool(rhs) {
                    cfg.menu_mouse = b;
                }
            }
            "moveup" | "move_up" => {
                cfg.move_up = rhs.split(',').find_map(|p| mouse::parse_vk(p.trim()));
            }
            "movedown" | "move_down" => {
                cfg.move_down = rhs.split(',').find_map(|p| mouse::parse_vk(p.trim()));
            }
            "moveleft" | "move_left" => {
                cfg.move_left = rhs.split(',').find_map(|p| mouse::parse_vk(p.trim()));
            }
            "moveright" | "move_right" => {
                cfg.move_right = rhs.split(',').find_map(|p| mouse::parse_vk(p.trim()));
            }
            _ => {
                if lhs.len() > 6 && lhs[..6].eq_ignore_ascii_case("INPUT_") {
                    raw_rules.push((false, lhs.to_owned(), rhs.to_owned()));
                } else if let Some(ctrl) = pad_control_of(lhs) {
                    let vks: Vec<u8> = rhs
                        .split(',')
                        .filter_map(|p| {
                            let p = p.trim();
                            if p.eq_ignore_ascii_case("none") || p.eq_ignore_ascii_case("unbound") {
                                None
                            } else {
                                mouse::parse_vk(p)
                            }
                        })
                        .collect();
                    if !vks.is_empty() {
                        if let Some(existing) = button_map.iter_mut().find(|(c, _)| *c == ctrl) {
                            existing.1 = vks;
                        } else {
                            button_map.push((ctrl, vks));
                        }
                    }
                }
            }
        }
    }

    for ctrl in button_order {
        if let Some(pos) = button_map.iter().position(|(c, _)| *c == ctrl) {
            cfg.buttons.push(button_map.swap_remove(pos));
        }
    }

    for (is_axis, raw_name, rhs) in raw_rules {
        let resolved = resolve_alias(&raw_name, &cfg.aliases);
        let Some(action_hash) = parse_input_hash(resolved) else {
            continue;
        };
        let (tokens_part, context_hash) = match rhs.split_once('@') {
            Some((left, ctx)) => {
                let ctx_resolved = resolve_alias(ctx.trim(), &cfg.aliases);
                (left.trim(), parse_input_hash(ctx_resolved))
            }
            None => (rhs.as_str(), None),
        };
        let parts: Vec<&str> = tokens_part
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let clear_existing = parts
            .first()
            .is_some_and(|p| p.eq_ignore_ascii_case("none") || p.eq_ignore_ascii_case("unbound"));
        let active_parts = if clear_existing {
            &parts[1..]
        } else {
            &parts[..]
        };

        if is_axis {
            let mut pos = None;
            let mut neg = None;
            let mut mouse = false;
            for part in active_parts {
                let Some(tok) = InputToken::parse(part) else {
                    continue;
                };
                if tok == InputToken::MouseAxis {
                    mouse = true;
                } else if pos.is_none() {
                    pos = Some(tok);
                } else if neg.is_none() {
                    neg = Some(tok);
                }
            }
            cfg.rules.push(ActionRule {
                action_name: raw_name,
                action_hash,
                context_hash,
                clear_existing,
                kind: RuleKind::Axis { pos, neg, mouse },
            });
        } else {
            let tokens: Vec<InputToken> = active_parts
                .iter()
                .filter_map(|p| InputToken::parse(p))
                .collect();
            if clear_existing || !tokens.is_empty() {
                cfg.rules.push(ActionRule {
                    action_name: raw_name,
                    action_hash,
                    context_hash,
                    clear_existing,
                    kind: RuleKind::Button { tokens },
                });
            }
        }
    }

    cfg
}

fn find_bindings_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(explicit) = std::env::var("LARP_BINDINGS_INI") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent().and_then(Path::parent) {
            candidates.push(root.join("bindings.ini"));
            candidates.push(root.join("data").join("7952987A").join("bindings.ini"));
        }
        if let Some(bin) = exe.parent() {
            candidates.push(bin.join("bindings.ini"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("bindings.ini"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn load_config_from_disk() -> BindingsConfig {
    let Some(path) = find_bindings_path() else {
        return BindingsConfig::default();
    };
    let Ok(bytes) = std::fs::read(&path) else {
        return BindingsConfig::default();
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut cfg = parse_bindings_ini(&text);
    cfg.path = Some(path);
    cfg
}

fn parse_enable_env(raw: Option<&str>) -> Option<bool> {
    let s = raw?.trim().to_ascii_lowercase();
    match s.as_str() {
        "" | "auto" => None,
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// Built-in `bindings.ini` presets selectable live from `F10 -> Controls`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativePreset {
    Rdr2,
    DefaultPc,
    ClassicPc,
    Custom,
    Off,
}

impl NativePreset {
    pub const ALL: [Self; 4] = [Self::Rdr2, Self::DefaultPc, Self::ClassicPc, Self::Off];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rdr2 => "rdr2",
            Self::DefaultPc => "default",
            Self::ClassicPc => "classic",
            Self::Custom => "custom",
            Self::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Rdr2 => "RDR2 PC",
            Self::DefaultPc => "Default PC",
            Self::ClassicPc => "Classic PC",
            Self::Custom => "Custom",
            Self::Off => "Off (controls.ini only)",
        }
    }

    fn text(self) -> Option<&'static str> {
        match self {
            Self::Rdr2 => Some(include_str!("../../../docs/bindings.rdr2.ini")),
            Self::DefaultPc => Some(include_str!(
                "../../../packaging/frontier-launcher/bin/presets/default.ini"
            )),
            Self::ClassicPc => Some(include_str!(
                "../../../packaging/frontier-launcher/bin/presets/classic.ini"
            )),
            Self::Custom | Self::Off => None,
        }
    }
}

fn default_bindings_save_path() -> PathBuf {
    if let Ok(explicit) = std::env::var("LARP_BINDINGS_INI") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(root) = exe.parent().and_then(Path::parent)
    {
        return root.join("bindings.ini");
    }
    PathBuf::from("bindings.ini")
}

fn save_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("ini.tmp");
    std::fs::write(&tmp, text)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path).map_err(|_| e)?;
    }
    Ok(())
}

static CONFIG_STORE: OnceLock<Mutex<Arc<BindingsConfig>>> = OnceLock::new();
static CONFIG_REV: AtomicU64 = AtomicU64::new(1);
static BASE: AtomicUsize = AtomicUsize::new(0);
static AFTER: AtomicUsize = AtomicUsize::new(0);
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static USER_ENABLED: AtomicBool = AtomicBool::new(true);
static IMAGE_SIZE: AtomicUsize = AtomicUsize::new(0);
static ACTIVE_STICK_MINIGAME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static LOGGED_FIRST_TICK: AtomicBool = AtomicBool::new(false);
static PAD_OVERLAY_CACHE: OnceLock<Mutex<(u64, Option<Arc<PadOverlay>>)>> = OnceLock::new();

/// Pad-button & movement layout from `bindings.ini`, consumed by `gameinput::mouse`
/// so `controls.ini` (`profile = modern`) never fights `bindings.ini` (e.g. `Shift` jumping).
#[derive(Clone, Debug, Default)]
pub(crate) struct PadOverlay {
    pub buttons: Vec<(u8, u32)>,
    pub move_up: Option<u8>,
    pub move_down: Option<u8>,
    pub move_left: Option<u8>,
    pub move_right: Option<u8>,
    pub left_trigger: Option<u8>,
    pub right_trigger: Option<u8>,
}

fn pad_bit(ctrl: PadControl) -> Option<u32> {
    use super::modules::gameinput as gi;
    use PadControl as C;
    match ctrl {
        C::Menu => Some(gi::MENU),
        C::View => Some(gi::VIEW),
        C::A => Some(gi::A),
        C::B => Some(gi::B),
        C::X => Some(gi::X),
        C::Y => Some(gi::Y),
        C::Up => Some(gi::UP),
        C::Down => Some(gi::DOWN),
        C::Left => Some(gi::LEFT),
        C::Right => Some(gi::RIGHT),
        C::LeftShoulder => Some(gi::LEFT_SHOULDER),
        C::RightShoulder => Some(gi::RIGHT_SHOULDER),
        C::LeftStick => Some(gi::LEFT_STICK),
        C::RightStick => Some(gi::RIGHT_STICK),
        _ => None,
    }
}

/// Current `bindings.ini` configuration revision (monotonically incremented on live reload).
#[inline]
pub(crate) fn config_rev() -> u64 {
    CONFIG_REV.load(Ordering::Acquire)
}

/// Returns `bindings.ini`'s authoritative pad button/move/trigger map when
/// `native_keys` is active and `bindings.ini` defines action rules + buttons.
pub(crate) fn active_pad_overlay() -> Option<Arc<PadOverlay>> {
    if !active() {
        return None;
    }
    let rev = CONFIG_REV.load(Ordering::Acquire);
    let cache = PAD_OVERLAY_CACHE.get_or_init(|| Mutex::new((0, None)));
    if let Ok(g) = cache.lock()
        && g.0 == rev
    {
        return g.1.clone();
    }
    let cfg = config_snapshot();
    let built = (cfg.has_action_rules() && !cfg.buttons.is_empty()).then(|| {
        let mut buttons = Vec::new();
        let mut left_trigger = None;
        let mut right_trigger = None;
        for (ctrl, vks) in &cfg.buttons {
            if *ctrl == PadControl::LeftTrigger {
                left_trigger = vks.first().copied();
            } else if *ctrl == PadControl::RightTrigger {
                right_trigger = vks.first().copied();
            } else if let Some(bit) = pad_bit(*ctrl) {
                for &vk in vks {
                    buttons.push((vk, bit));
                }
            }
        }
        Arc::new(PadOverlay {
            buttons,
            move_up: cfg.move_up,
            move_down: cfg.move_down,
            move_left: cfg.move_left,
            move_right: cfg.move_right,
            left_trigger,
            right_trigger,
        })
    });
    if let Ok(mut g) = cache.lock() {
        *g = (rev, built.clone());
    }
    built
}

// Verified lockpick / hotwire / script-axis INPUT_* hashes from build 1.0.2.1 (`0x146191240`).
const INPUT_LOCKPICK_LEFT_LR: u32 = 0xf742_c141;
const INPUT_LOCKPICK_LEFT_UD: u32 = 0xd155_cccb;
const INPUT_LOCKPICK_RIGHT_LR: u32 = 0xbd20_44f6;
const INPUT_LOCKPICK_RIGHT_UD: u32 = 0x1aaa_e62a;
const INPUT_LOCKPICK_SINGLE_STICK_LR: u32 = 0x8ca2_e22a;
const INPUT_LOCKPICK_SINGLE_STICK_UD: u32 = 0xbba2_a415;
const INPUT_SCRIPT_LEFT_AXIS_X: u32 = 0x1f8e_ef84;
const INPUT_SCRIPT_LEFT_AXIS_Y: u32 = 0x5418_d8ab;
const INPUT_SCRIPT_RIGHT_AXIS_X: u32 = 0xa6b7_69e9;
const INPUT_SCRIPT_RIGHT_AXIS_Y: u32 = 0x27a5_ebc0;
const INPUT_LOOK_UD: u32 = 0xd204_7988;

/// Active stick-based minigame detected from `INPUT_LOCKPICK_*` action states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum StickMinigame {
    #[default]
    None = 0,
    Right = 1,
    Left = 2,
    Dual = 3,
}

impl StickMinigame {
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Right,
            2 => Self::Left,
            3 => Self::Dual,
            _ => Self::None,
        }
    }
}

/// Returns the currently auto-detected lockpick / hotwire stick minigame, if any.
#[inline]
pub fn active_stick_minigame() -> StickMinigame {
    if !ACTIVE.load(Ordering::Acquire) {
        return StickMinigame::None;
    }
    StickMinigame::from_u8(ACTIVE_STICK_MINIGAME.load(Ordering::Relaxed))
}

fn is_vertical_axis(action_name: &str, action_hash: u32) -> bool {
    if matches!(
        action_hash,
        INPUT_LOCKPICK_LEFT_UD
            | INPUT_LOCKPICK_RIGHT_UD
            | INPUT_LOCKPICK_SINGLE_STICK_UD
            | INPUT_SCRIPT_LEFT_AXIS_Y
            | INPUT_SCRIPT_RIGHT_AXIS_Y
            | INPUT_LOOK_UD
    ) {
        return true;
    }
    let upper = action_name.to_ascii_uppercase();
    upper.contains("_UD") || upper.ends_with("_Y") || upper.contains("VERTICAL")
}

fn is_right_stick_axis(action_hash: u32) -> bool {
    matches!(
        action_hash,
        INPUT_LOCKPICK_RIGHT_LR
            | INPUT_LOCKPICK_RIGHT_UD
            | INPUT_LOCKPICK_SINGLE_STICK_LR
            | INPUT_LOCKPICK_SINGLE_STICK_UD
            | INPUT_SCRIPT_RIGHT_AXIS_X
            | INPUT_SCRIPT_RIGHT_AXIS_Y
    )
}

fn is_left_stick_axis(action_hash: u32) -> bool {
    matches!(
        action_hash,
        INPUT_LOCKPICK_LEFT_LR
            | INPUT_LOCKPICK_LEFT_UD
            | INPUT_SCRIPT_LEFT_AXIS_X
            | INPUT_SCRIPT_LEFT_AXIS_Y
    )
}

fn config_store() -> &'static Mutex<Arc<BindingsConfig>> {
    CONFIG_STORE.get_or_init(|| Mutex::new(Arc::new(load_config_from_disk())))
}

// Raw input taps fed by `gameinput::mouse` (single relaxed atomic per packet when inactive).
static WHEEL_ACCUM: AtomicI32 = AtomicI32::new(0);
static MOUSE_PAIR: AtomicU64 = AtomicU64::new(0);

fn pack_pair(dx: i32, dy: i32) -> u64 {
    u64::from(dx as u32) | (u64::from(dy as u32) << 32)
}

fn unpack_pair(bits: u64) -> (i32, i32) {
    (bits as u32 as i32, (bits >> 32) as u32 as i32)
}

/// Records raw mouse motion counts for `Axis ... = ..., Mouse` rules.
#[inline]
pub fn add_mouse_delta(dx: i32, dy: i32) {
    if !ACTIVE.load(Ordering::Relaxed) || (dx == 0 && dy == 0) {
        return;
    }
    let mut cur = MOUSE_PAIR.load(Ordering::Relaxed);
    loop {
        let (cx, cy) = unpack_pair(cur);
        let next = pack_pair(cx.wrapping_add(dx), cy.wrapping_add(dy));
        match MOUSE_PAIR.compare_exchange_weak(cur, next, Ordering::Release, Ordering::Relaxed) {
            Ok(_) => return,
            Err(actual) => cur = actual,
        }
    }
}

/// Records mouse wheel delta (`WM_MOUSEWHEEL`, 120 units per notch) for `WheelUp` / `WheelDown` rules.
#[inline]
pub fn add_wheel_delta(delta: i32) {
    if !ACTIVE.load(Ordering::Relaxed) || delta == 0 {
        return;
    }
    WHEEL_ACCUM.fetch_add(delta, Ordering::Relaxed);
}

/// Drops queued wheel/mouse deltas (called when capture is released or focus is lost).
pub fn clear_motion() {
    WHEEL_ACCUM.store(0, Ordering::Relaxed);
    MOUSE_PAIR.store(0, Ordering::Relaxed);
}

/// Returns a snapshot of the live `bindings.ini` config.
pub fn config_snapshot() -> Arc<BindingsConfig> {
    Arc::clone(&config_store().lock().unwrap_or_else(|e| e.into_inner()))
}

/// Returns the loaded `bindings.ini` file path or the default save path.
pub fn bindings_path() -> PathBuf {
    let cfg = config_snapshot();
    cfg.path.clone().unwrap_or_else(default_bindings_save_path)
}

/// Returns the active [`NativePreset`] derived from live config state.
pub fn current_preset() -> NativePreset {
    if !USER_ENABLED.load(Ordering::Relaxed) {
        return NativePreset::Off;
    }
    let cfg = config_snapshot();
    if !cfg.has_action_rules() {
        return NativePreset::Off;
    }
    match cfg.scheme.as_deref() {
        Some("rdr2") => NativePreset::Rdr2,
        Some("default") | Some("modern") => NativePreset::DefaultPc,
        Some("classic") => NativePreset::ClassicPc,
        _ => NativePreset::Custom,
    }
}

/// Returns a concise status string for the `F10 -> Controls` drawer.
pub fn status_summary() -> String {
    let p = current_preset();
    if p == NativePreset::Off {
        return "Off".to_owned();
    }
    let cfg = config_snapshot();
    format!("{} ({} rules)", p.label(), cfg.rules.len())
}

/// Returns whether the `bindings.ini` call hook is installed on this build.
#[inline]
pub fn hook_installed() -> bool {
    HOOK_INSTALLED.load(Ordering::Acquire)
}

/// Switches the active `bindings.ini` preset live and writes it to disk.
pub fn set_preset(preset: NativePreset) -> Result<PathBuf, String> {
    let path = bindings_path();
    match preset {
        NativePreset::Off => {
            USER_ENABLED.store(false, Ordering::Release);
            ACTIVE.store(false, Ordering::Release);
            clear_motion();
            Ok(path)
        }
        NativePreset::Custom => Ok(path),
        NativePreset::Rdr2 | NativePreset::DefaultPc | NativePreset::ClassicPc => {
            let text = preset
                .text()
                .ok_or_else(|| "missing preset text".to_owned())?;
            save_atomic(&path, text).map_err(|e| format!("save {}: {e}", path.display()))?;
            let mut next = parse_bindings_ini(text);
            next.path = Some(path.clone());
            {
                let mut guard = config_store().lock().unwrap_or_else(|e| e.into_inner());
                *guard = Arc::new(next);
            }
            CONFIG_REV.fetch_add(1, Ordering::Release);
            USER_ENABLED.store(true, Ordering::Release);
            if HOOK_INSTALLED.load(Ordering::Acquire) {
                ACTIVE.store(true, Ordering::Release);
            }
            clear_motion();
            tracing::info!(
                preset = preset.as_str(),
                path = %path.display(),
                "native keys: switched bindings.ini preset live"
            );
            Ok(path)
        }
    }
}

/// Returns `true` when the native per-action hook is installed and active.
#[inline]
pub fn active() -> bool {
    ACTIVE.load(Ordering::Acquire)
}

/// Button key-caps from `bindings.ini` for `larp_game::prompts::use_bound_keys`,
/// if a `bindings.ini` with action rules and button mappings is loaded and enabled.
pub fn configured_button_keys() -> Option<Vec<(PadControl, Vec<u8>)>> {
    if parse_enable_env(std::env::var("LARP_NATIVE_KEYS").ok().as_deref()) == Some(false) {
        return None;
    }
    let cfg = config_snapshot();
    if cfg.has_action_rules() && !cfg.buttons.is_empty() {
        Some(cfg.buttons.clone())
    } else {
        None
    }
}

/// Lock-free read of RAGE's Swiss table (`g_ActionHashMap`, verified at `0x140b1b050`).
///
/// # Safety
/// `buckets` must point to at least `bucket_count * SWISS_GROUP_STRIDE` readable bytes,
/// and `bucket_count` must be a power of two.
unsafe fn swiss_table_find(
    buckets: *const u8,
    bucket_count: u32,
    hash: u32,
) -> Option<(u16, u8)> {
    if hash == 0 || buckets.is_null() || bucket_count == 0 || !bucket_count.is_power_of_two() {
        return None;
    }
    let mask = bucket_count - 1;
    let tag = (hash & 0x7f) as u8;
    let mut group_idx = (hash >> 7) & mask;
    for _ in 0..bucket_count {
        // SAFETY: `group_idx < bucket_count` and caller guarantees readability.
        let group = unsafe { buckets.add((group_idx as usize) * SWISS_GROUP_STRIDE) };
        let mut saw_empty = false;
        for slot in 0..16usize {
            let ctrl = unsafe { group.add(slot).read() };
            if ctrl == tag {
                let entry = unsafe { group.add(0x10 + slot * 8) };
                let key = unsafe { entry.cast::<u32>().read_unaligned() };
                if key == hash {
                    let ctx_idx = unsafe { entry.add(4).cast::<u16>().read_unaligned() };
                    let scheme = unsafe { entry.add(6).read() };
                    return Some((ctx_idx, scheme));
                }
            } else if ctrl == SWISS_EMPTY {
                saw_empty = true;
            }
        }
        if saw_empty {
            return None;
        }
        group_idx = (group_idx + 1) & mask;
    }
    None
}

fn ptr_ok(at: usize) -> bool {
    at >= 0x1_0000 && (at >> 47) == 0 && (at & 3) == 0
}

fn lookup_action_ctx(base: usize, hash: u32) -> Option<(u16, u8)> {
    // SAFETY: `base + ACTION_HASH_MAP` is inside the validated 1.0.2.1 `.data`.
    unsafe {
        let map = (base + ACTION_HASH_MAP) as *const u8;
        let bucket_count = map.add(0x30).cast::<u32>().read_unaligned();
        let buckets = map.add(0x38).cast::<usize>().read_unaligned();
        if !ptr_ok(buckets) || bucket_count == 0 || bucket_count > 1 << 20 {
            return None;
        }
        swiss_table_find(buckets as *const u8, bucket_count, hash)
    }
}

/// Returns `Some(entry_ptr)` when `(ctx_idx, scheme)` resolves to an initialized `ActionEntry`.
unsafe fn resolve_entry(base: usize, ctx_idx: u16, scheme: u8) -> Option<usize> {
    if ctx_idx == 0 {
        return None;
    }
    // SAFETY: `base + ACTION_CTX_ARRAY` and `base + ACTIVE_SCHEME` are verified 1.0.2.1 globals.
    unsafe {
        let ctx_array = ((base + ACTION_CTX_ARRAY) as *const usize).read_unaligned();
        if !ptr_ok(ctx_array) {
            return None;
        }
        let active_scheme = ((base + ACTIVE_SCHEME) as *const u8).read();
        if scheme != 0 && scheme != active_scheme {
            return None;
        }
        let entry = ctx_array.checked_add(usize::from(ctx_idx).checked_mul(ACTION_ENTRY_STRIDE)?)?;
        let state = ((entry + ACTION_STATE_BITS_OFF) as *const u8).read();
        if (state & 2) == 0 {
            return None;
        }
        Some(entry)
    }
}

/// Mirrors `0x140a04c90` (`ioValue::IsEnabled`).
unsafe fn entry_is_enabled(entry: usize) -> bool {
    // SAFETY: `entry` was validated as an initialized `ActionEntry`.
    unsafe {
        let enabled = ((entry + ACTION_ENABLED_OFF) as *const u8).read();
        let disabled = ((entry + ACTION_DISABLED_OFF) as *const u8).read();
        let flags = ((entry + ACTION_FLAGS_OFF) as *const u32).read_unaligned();
        (disabled == 0 && enabled != 0) || (flags & 8) == 0
    }
}

/// True only when the title explicitly enabled this action (`enabled != 0 && disabled == 0`),
/// preventing false positives on context actions that don't set flag bit 3 (`0x08`).
unsafe fn entry_is_explicitly_enabled(entry: usize) -> bool {
    // SAFETY: `entry` was validated as an initialized `ActionEntry`.
    unsafe {
        let enabled = ((entry + ACTION_ENABLED_OFF) as *const u8).read();
        let disabled = ((entry + ACTION_DISABLED_OFF) as *const u8).read();
        disabled == 0 && enabled != 0
    }
}

fn detect_stick_minigame(base: usize, st: &mut RuntimeState) -> StickMinigame {
    let mut is_on = |hash: u32| -> bool {
        let res = *st
            .resolved
            .entry(hash)
            .or_insert_with(|| lookup_action_ctx(base, hash));
        let Some((idx, scheme)) = res else {
            return false;
        };
        let Some(entry) = (unsafe { resolve_entry(base, idx, scheme) }) else {
            return false;
        };
        unsafe { entry_is_explicitly_enabled(entry) }
    };
    let right = is_on(INPUT_LOCKPICK_RIGHT_LR)
        || is_on(INPUT_LOCKPICK_RIGHT_UD)
        || is_on(INPUT_LOCKPICK_SINGLE_STICK_LR)
        || is_on(INPUT_LOCKPICK_SINGLE_STICK_UD);
    let left = is_on(INPUT_LOCKPICK_LEFT_LR) || is_on(INPUT_LOCKPICK_LEFT_UD);
    match (left, right) {
        (true, true) => StickMinigame::Dual,
        (false, true) => StickMinigame::Right,
        (true, false) => StickMinigame::Left,
        (false, false) => StickMinigame::None,
    }
}

#[derive(Default)]
struct RuntimeState {
    resolved: HashMap<u32, Option<(u16, u8)>>,
    last_bucket_count: u32,
    driven: HashSet<u32>,
    wheel_up_queue: i32,
    wheel_down_queue: i32,
}

static STATE: OnceLock<Mutex<RuntimeState>> = OnceLock::new();

fn state() -> &'static Mutex<RuntimeState> {
    STATE.get_or_init(|| Mutex::new(RuntimeState::default()))
}

struct FrameInputs {
    wheel_up: bool,
    wheel_down: bool,
    mouse_dx: i32,
    mouse_dy: i32,
    captured: bool,
    stick_left: Option<(f32, f32)>,
    stick_right: Option<(f32, f32)>,
}

#[cfg(windows)]
fn vk_down(vk: u8) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    if vk == 0 {
        return false;
    }
    // SAFETY: Win32 polling query.
    unsafe { (GetAsyncKeyState(i32::from(vk)) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
fn vk_down(_vk: u8) -> bool {
    false
}

fn token_value(tok: InputToken, inputs: &FrameInputs) -> bool {
    match tok {
        InputToken::Vk(vk) => {
            if tok.is_mouse() && !inputs.captured {
                return false;
            }
            vk_down(vk)
        }
        InputToken::WheelUp => inputs.captured && inputs.wheel_up,
        InputToken::WheelDown => inputs.captured && inputs.wheel_down,
        InputToken::MouseAxis => false,
    }
}

fn eval_rule(rule: &ActionRule, inputs: &FrameInputs, axis_scale: f32) -> (f32, u32) {
    match &rule.kind {
        RuleKind::Button { tokens } => {
            for &tok in tokens {
                if token_value(tok, inputs) {
                    let src = if tok.is_mouse() { SRC_MOUSE } else { SRC_KEYBOARD };
                    return (1.0, src);
                }
            }
            (0.0, SRC_KEYBOARD)
        }
        RuleKind::Axis { pos, neg, mouse } => {
            let mut val = 0.0f32;
            let mut src = SRC_KEYBOARD;
            if let Some(p) = *pos
                && token_value(p, inputs)
            {
                val += 1.0;
                if p.is_mouse() {
                    src = SRC_MOUSE;
                }
            }
            if let Some(n) = *neg
                && token_value(n, inputs)
            {
                val -= 1.0;
                if n.is_mouse() {
                    src = SRC_MOUSE;
                }
            }
            if *mouse && inputs.captured {
                let is_vert = is_vertical_axis(&rule.action_name, rule.action_hash);
                let sticky = if is_right_stick_axis(rule.action_hash) {
                    inputs.stick_right.map(|(x, y)| if is_vert { -y } else { x })
                } else if is_left_stick_axis(rule.action_hash) {
                    inputs.stick_left.map(|(x, y)| if is_vert { -y } else { x })
                } else {
                    None
                };
                let mv = if let Some(s) = sticky {
                    s.clamp(-1.0, 1.0)
                } else {
                    let raw = if is_vert { inputs.mouse_dy } else { inputs.mouse_dx };
                    if raw != 0 {
                        (raw as f32 / axis_scale).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                };
                if mv.abs() > val.abs() {
                    val = mv;
                    src = SRC_MOUSE;
                }
            }
            (val, src)
        }
    }
}

/// Writes `val` to channel `0` of `entry` via the game's `ioValue::WriteChannel` (`0x043a_25f0`).
unsafe fn write_action_value(base: usize, entry: usize, val: f32, src_id: u32) {
    type WriteChannelFn = unsafe extern "C" fn(usize, u32, f32, u32);
    // SAFETY: `entry` validated as initialized `ActionEntry` and `base + IO_VALUE_WRITE_CHANNEL`
    // is the verified build 1.0.2.1 `ioValue::WriteChannel` entry point.
    unsafe {
        let chan_count = ((entry + ACTION_CHAN_COUNT_OFF) as *const u32).read_unaligned();
        if chan_count == 0 || chan_count > MAX_SANITY_CHANNELS {
            return;
        }
        let func: WriteChannelFn = std::mem::transmute(base + IO_VALUE_WRITE_CHANNEL);
        func(entry + ACTION_IO_VALUE_OFF, 0, val, src_id);
        let state_ptr = (entry + ACTION_STATE_BITS_OFF) as *mut u8;
        let state = state_ptr.read();
        if val != 0.0 {
            state_ptr.write(state | 1);
        }
    }
}

unsafe fn read_chan0_cur(entry: usize) -> Option<f32> {
    // SAFETY: `entry` validated as initialized `ActionEntry`.
    unsafe {
        let chan_count = ((entry + ACTION_CHAN_COUNT_OFF) as *const u32).read_unaligned();
        if chan_count == 0 || chan_count > MAX_SANITY_CHANNELS {
            return None;
        }
        let chan_ptr = ((entry + ACTION_CHAN_PTR_OFF) as *const usize).read_unaligned();
        if !ptr_ok(chan_ptr) {
            return None;
        }
        Some(((chan_ptr + CHAN_CUR_VAL_OFF) as *const f32).read_unaligned())
    }
}

unsafe fn zero_all_channels(base: usize, entry: usize) {
    type WriteChannelFn = unsafe extern "C" fn(usize, u32, f32, u32);
    // SAFETY: `entry` validated as initialized `ActionEntry`; bounds-checked by `MAX_SANITY_CHANNELS`.
    unsafe {
        let chan_count = ((entry + ACTION_CHAN_COUNT_OFF) as *const u32).read_unaligned();
        if chan_count == 0 || chan_count > MAX_SANITY_CHANNELS {
            return;
        }
        let func: WriteChannelFn = std::mem::transmute(base + IO_VALUE_WRITE_CHANNEL);
        for chan in 0..chan_count {
            func(entry + ACTION_IO_VALUE_OFF, chan, 0.0, SRC_KEYBOARD);
        }
        let state_ptr = (entry + ACTION_STATE_BITS_OFF) as *mut u8;
        state_ptr.write(state_ptr.read() & !1);
    }
}

fn should_apply_now() -> bool {
    if !ACTIVE.load(Ordering::Acquire)
        || crate::modules::gameinput::physical_input_locked()
        || crate::settings::is_open()
        || !crate::modules::gameinput::maps_keys()
    {
        return false;
    }
    true
}

fn apply_rules(base: usize) {
    if !should_apply_now() {
        return;
    }
    let cfg = config_snapshot();
    if cfg.rules.is_empty() {
        return;
    }
    let Ok(mut st) = state().try_lock() else {
        return;
    };

    // Invalidate cached hash resolutions if the engine resized the action Swiss table.
    let bucket_count = unsafe {
        ((base + ACTION_HASH_MAP + 0x30) as *const u32).read_unaligned()
    };
    if bucket_count != st.last_bucket_count {
        st.resolved.clear();
        st.last_bucket_count = bucket_count;
    }

    // Drain wheel notches and mouse counts into 1-tick pulses.
    let wheel_raw = WHEEL_ACCUM.swap(0, Ordering::AcqRel);
    let notches = wheel_raw / 120;
    if notches > 0 {
        st.wheel_up_queue = (st.wheel_up_queue + notches).min(MAX_WHEEL_PULSES_PER_TICK);
    } else if notches < 0 {
        st.wheel_down_queue = (st.wheel_down_queue - notches).min(MAX_WHEEL_PULSES_PER_TICK);
    }
    let wheel_up = if st.wheel_up_queue > 0 {
        st.wheel_up_queue -= 1;
        true
    } else {
        false
    };
    let wheel_down = if st.wheel_down_queue > 0 {
        st.wheel_down_queue -= 1;
        true
    } else {
        false
    };
    let (mouse_dx, mouse_dy) = unpack_pair(MOUSE_PAIR.swap(0, Ordering::AcqRel));
    let detected = detect_stick_minigame(base, &mut st);
    let prev_detected = StickMinigame::from_u8(
        ACTIVE_STICK_MINIGAME.swap(detected as u8, Ordering::Relaxed),
    );
    if detected != prev_detected {
        tracing::info!(
            minigame = ?detected,
            "native keys: stick minigame mode changed"
        );
    }
    let (stick_left, stick_right) = mouse::virtual_stick_state();
    let inputs = FrameInputs {
        wheel_up,
        wheel_down,
        mouse_dx,
        mouse_dy,
        captured: mouse::mouse_captured(),
        stick_left,
        stick_right,
    };
    let axis_scale = DEFAULT_AXIS_SCALE / cfg.sensitivity.unwrap_or(1.0).max(0.05);

    let mut resolved_ok = 0usize;
    for rule in &cfg.rules {
        // Resolve (ctx_idx, scheme) for target action.
        let target = *st
            .resolved
            .entry(rule.action_hash)
            .or_insert_with(|| lookup_action_ctx(base, rule.action_hash));
        let Some((ctx_idx, scheme)) = target else {
            continue;
        };
        // SAFETY: `base` is verified build 1.0.2.1; `resolve_entry` validates pointers & state bits.
        let Some(entry) = (unsafe { resolve_entry(base, ctx_idx, scheme) }) else {
            continue;
        };
        resolved_ok += 1;

        // Optional `@ INPUT_CONTEXT` gating.
        if let Some(ctx_hash) = rule.context_hash {
            let ctx_res = *st
                .resolved
                .entry(ctx_hash)
                .or_insert_with(|| lookup_action_ctx(base, ctx_hash));
            let Some((c_idx, c_scheme)) = ctx_res else {
                continue;
            };
            let Some(ctx_entry) = (unsafe { resolve_entry(base, c_idx, c_scheme) }) else {
                continue;
            };
            if !unsafe { entry_is_enabled(ctx_entry) } {
                if st.driven.remove(&rule.action_hash) {
                    unsafe { write_action_value(base, entry, 0.0, SRC_KEYBOARD) };
                }
                continue;
            }
        }

        let (val, src_id) = eval_rule(rule, &inputs, axis_scale);
        if rule.clear_existing {
            unsafe { zero_all_channels(base, entry) };
            if val != 0.0 {
                unsafe { write_action_value(base, entry, val, src_id) };
                st.driven.insert(rule.action_hash);
            } else {
                st.driven.remove(&rule.action_hash);
            }
        } else if val != 0.0 {
            let cur = unsafe { read_chan0_cur(entry) }.unwrap_or(0.0);
            if val.abs() >= cur.abs() {
                unsafe { write_action_value(base, entry, val, src_id) };
            }
            st.driven.insert(rule.action_hash);
        } else if st.driven.remove(&rule.action_hash) {
            unsafe { write_action_value(base, entry, 0.0, SRC_KEYBOARD) };
        }
    }
    if resolved_ok > 0 && !LOGGED_FIRST_TICK.swap(true, Ordering::Relaxed) {
        let active_scheme = unsafe { ((base + ACTIVE_SCHEME) as *const u8).read() };
        tracing::info!(
            rules = cfg.rules.len(),
            resolved = resolved_ok,
            bucket_count,
            active_scheme,
            "native keys: first active input tick applied bindings.ini rules"
        );
    }
}

thread_local! {
    static RETURN_STACK: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn finalize_entered(regs: *mut Regs) {
    // SAFETY: `callhook` provides valid saved volatile registers and return slot.
    let regs = unsafe { &mut *regs };
    let after = AFTER.load(Ordering::Relaxed);
    if after == 0 {
        return;
    }
    RETURN_STACK.with(|s| s.borrow_mut().push(regs.ret));
    regs.ret = after as u64;
}

unsafe extern "C" fn finalize_returned(_rax: u64, slot: *mut u64) {
    let Some(ret) = RETURN_STACK.with(|s| s.borrow_mut().pop()) else {
        std::process::abort();
    };
    // SAFETY: `after_code`'s saved return address slot on stack.
    unsafe { *slot = ret };
    let base = BASE.load(Ordering::Acquire);
    if base == 0 {
        return;
    }
    let _ = std::panic::catch_unwind(|| apply_rules(base));
}

/// Installs the native per-action `bindings.ini` hook on build `1.0.2.1`.
///
/// # Safety
/// `base` is the mapped title image of `size` bytes, and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize, size: usize) {
    let env_choice = parse_enable_env(std::env::var("LARP_NATIVE_KEYS").ok().as_deref());
    if env_choice == Some(false) {
        USER_ENABLED.store(false, Ordering::Release);
        return;
    }
    let cfg = config_snapshot();
    if !blake3_hex.to_ascii_lowercase().starts_with(BUILD_1_0_2_1) {
        if env_choice == Some(true) || cfg.has_action_rules() {
            tracing::warn!(
                "native keys: unsupported build (requires 1.0.2.1); bindings.ini action hook stays off"
            );
        }
        return;
    }
    let needed = ACTIVE_SCHEME + 1;
    if size <= needed || size <= IO_VALUE_WRITE_CHANNEL + 16 {
        tracing::warn!(size, "native keys: mapped image too small; hook skipped");
        return;
    }
    let stub = match callhook::after_stub(finalize_returned) {
        Ok(stub) => stub,
        Err(e) => {
            tracing::warn!(error = %e, "native keys: after_stub failed; hook skipped");
            return;
        }
    };
    AFTER.store(stub, Ordering::Relaxed);
    BASE.store(base, Ordering::Release);
    IMAGE_SIZE.store(size, Ordering::Release);

    // SAFETY: caller guarantees single-threaded init; `redirect_call` verifies the exact 5-byte call.
    match unsafe {
        callhook::redirect_call(
            base + MAPPER_FINALIZE_SITE,
            base + MAPPER_FINALIZE_TARGET,
            finalize_entered,
        )
    } {
        Ok(()) => {
            HOOK_INSTALLED.store(true, Ordering::Release);
            let enable_now = env_choice == Some(true) || cfg.has_action_rules();
            USER_ENABLED.store(enable_now, Ordering::Release);
            ACTIVE.store(enable_now, Ordering::Release);
            tracing::info!(
                active = enable_now,
                path = ?cfg.path,
                scheme = ?cfg.scheme,
                rules = cfg.rules.len(),
                buttons = cfg.buttons.len(),
                aliases = cfg.aliases.len(),
                menu_mouse = cfg.menu_mouse,
                "native keys: per-action bindings.ini hook installed"
            );
        }
        Err(e) => {
            BASE.store(0, Ordering::Release);
            AFTER.store(0, Ordering::Release);
            tracing::warn!(error = %e, "native keys: call redirect refused; hook skipped");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joaat_matches_known_rage_input_hashes() {
        assert_eq!(joaat("INPUT_RELOAD"), 0xe30c_d707);
        assert_eq!(joaat("INPUT_JUMP"), 0xd9d0_e1c0);
        assert_eq!(joaat("INPUT_ATTACK"), 0x07ce_1e61);
        assert_eq!(joaat("INPUT_AIM"), 0xf84f_a74f);
        assert_eq!(joaat("INPUT_VEH_CAR_ACCELERATE"), 0xb9f5_44b0);
        assert_eq!(joaat("INPUT_FRONTEND_ACCEPT"), 0xc7b5_340a);
        assert_eq!(parse_input_hash("INPUT_0xE0C80020"), Some(0xe0c8_0020));
        assert_eq!(parse_input_hash("input_reload"), Some(0xe30c_d707));
    }

    #[test]
    fn parse_bindings_ini_handles_buttons_rules_axes_aliases_and_contexts() {
        let ini = "\
\u{FEFF}# Scheme = rdr2
Sensitivity = 1.25
AimSensitivity = 0.8
InvertY = off
MenuMouse = on
A = Space, Enter
B = Ctrl, Backspace
Y = E
X = F
INPUT_RELOAD = R
INPUT_DIVE = none, Ctrl
INPUT_SELECT_NEXT_WEAPON = WheelDown @ INPUT_JUMP
Axis INPUT_0xBD2044F6 = Right, Left, Mouse
INPUT_0xA14BA1FC = 9 @ INPUT_JUMP
Alias INPUT_SELECT_WEAPON_SNIPER = INPUT_0xA14BA1FC
";
        let cfg = parse_bindings_ini(ini);
        assert_eq!(cfg.scheme.as_deref(), Some("rdr2"));
        assert_eq!(cfg.sensitivity, Some(1.25));
        assert_eq!(cfg.aim_sensitivity, Some(0.8));
        assert_eq!(cfg.invert_y, Some(false));
        assert!(cfg.menu_mouse);
        assert!(cfg.has_action_rules());
        assert_eq!(cfg.rules.len(), 5);

        assert_eq!(cfg.rules[0].action_hash, joaat("INPUT_RELOAD"));
        assert!(!cfg.rules[0].clear_existing);

        assert_eq!(cfg.rules[1].action_hash, joaat("INPUT_DIVE"));
        assert!(cfg.rules[1].clear_existing);

        assert_eq!(cfg.rules[2].action_hash, joaat("INPUT_SELECT_NEXT_WEAPON"));
        assert_eq!(cfg.rules[2].context_hash, Some(joaat("INPUT_JUMP")));
        assert_eq!(
            cfg.rules[2].kind,
            RuleKind::Button {
                tokens: vec![InputToken::WheelDown]
            }
        );

        assert_eq!(cfg.rules[3].action_hash, 0xbd20_44f6);
        assert_eq!(
            cfg.rules[3].kind,
            RuleKind::Axis {
                pos: Some(InputToken::Vk(0x27)),
                neg: Some(InputToken::Vk(0x25)),
                mouse: true,
            }
        );

        assert_eq!(
            cfg.buttons
                .iter()
                .find(|(c, _)| *c == PadControl::Y)
                .map(|(_, k)| k.as_slice()),
            Some(&[b'E'][..])
        );
    }

    #[test]
    fn swiss_table_find_skips_tombstones_and_stops_on_empty() {
        let mut buf = vec![SWISS_EMPTY; 2 * SWISS_GROUP_STRIDE];
        let hash = 0xe30c_d707_u32; // tag = 0x07, group = (hash >> 7) & 1
        let g0 = ((hash >> 7) & 1) as usize;
        let g1 = g0 ^ 1;

        // Fill all 16 slots of group 0 with tombstones (0xfe != 0x80) so probing continues into group 1.
        buf[g0 * SWISS_GROUP_STRIDE..g0 * SWISS_GROUP_STRIDE + 16].fill(0xfe);
        // Put the matching entry in group 1 slot 3.
        let slot = 3usize;
        buf[g1 * SWISS_GROUP_STRIDE + slot] = (hash & 0x7f) as u8;
        let entry = g1 * SWISS_GROUP_STRIDE + 0x10 + slot * 8;
        buf[entry..entry + 4].copy_from_slice(&hash.to_ne_bytes());
        buf[entry + 4..entry + 6].copy_from_slice(&0x0123_u16.to_ne_bytes());
        buf[entry + 6] = 2;

        // SAFETY: `buf` owns 2 full groups.
        let found = unsafe { swiss_table_find(buf.as_ptr(), 2, hash) };
        assert_eq!(found, Some((0x0123, 2)));

        // If group 0 is completely filled with tombstones except an EMPTY byte, we still keep probing?
        // Our implementation checks all 16 slots in the group first, then stops on saw_empty.
        buf[g0 * SWISS_GROUP_STRIDE + 1] = SWISS_EMPTY;
        // Set group 0 slot 1 empty -> stop before group 1 if not found in group 0.
        let missed = unsafe { swiss_table_find(buf.as_ptr(), 2, hash) };
        assert_eq!(missed, None);
    }

    #[test]
    fn parse_enable_env_semantics() {
        assert_eq!(parse_enable_env(None), None);
        assert_eq!(parse_enable_env(Some("auto")), None);
        assert_eq!(parse_enable_env(Some("1")), Some(true));
        assert_eq!(parse_enable_env(Some("on")), Some(true));
        assert_eq!(parse_enable_env(Some("0")), Some(false));
        assert_eq!(parse_enable_env(Some("off")), Some(false));
    }

    #[test]
    fn bundled_rdr2_preset_parses_completely() {
        let ini = include_str!("../../../docs/bindings.rdr2.ini");
        let cfg = parse_bindings_ini(ini);
        assert_eq!(cfg.scheme.as_deref(), Some("rdr2"));
        assert!(cfg.menu_mouse);
        assert!(cfg.native_aim);
        assert_eq!(cfg.buttons.len(), 16);
        assert!(cfg.rules.len() >= 60, "rules={}", cfg.rules.len());
        assert_eq!(
            cfg.aliases.get("INPUT_SELECT_WEAPON_SNIPER").map(String::as_str),
            Some("INPUT_0xA14BA1FC")
        );
    }

    #[test]
    fn axis_orientation_and_persistent_stick_override_velocity() {
        assert!(is_vertical_axis("INPUT_LOCKPICK_RIGHT_UD", INPUT_LOCKPICK_RIGHT_UD));
        assert!(is_vertical_axis("INPUT_0x1AAAE62A", INPUT_LOCKPICK_RIGHT_UD));
        assert!(is_vertical_axis("INPUT_LOCKPICK_SINGLE_STICK_UD", INPUT_LOCKPICK_SINGLE_STICK_UD));
        assert!(is_vertical_axis("INPUT_SCRIPT_RIGHT_AXIS_Y", INPUT_SCRIPT_RIGHT_AXIS_Y));
        assert!(!is_vertical_axis("INPUT_LOCKPICK_RIGHT_LR", INPUT_LOCKPICK_RIGHT_LR));

        let rule_lr = ActionRule {
            action_name: "INPUT_LOCKPICK_RIGHT_LR".to_owned(),
            action_hash: INPUT_LOCKPICK_RIGHT_LR,
            context_hash: None,
            clear_existing: false,
            kind: RuleKind::Axis { pos: None, neg: None, mouse: true },
        };
        let rule_ud = ActionRule {
            action_name: "INPUT_LOCKPICK_RIGHT_UD".to_owned(),
            action_hash: INPUT_LOCKPICK_RIGHT_UD,
            context_hash: None,
            clear_existing: false,
            kind: RuleKind::Axis { pos: None, neg: None, mouse: true },
        };
        let inputs = FrameInputs {
            wheel_up: false,
            wheel_down: false,
            mouse_dx: 0,
            mouse_dy: 0,
            captured: true,
            stick_left: None,
            stick_right: Some((0.75, 0.5)), // stick up (+0.5) => game _UD (-0.5)
        };
        assert_eq!(eval_rule(&rule_lr, &inputs, 24.0), (0.75, SRC_MOUSE));
        assert_eq!(eval_rule(&rule_ud, &inputs, 24.0), (-0.5, SRC_MOUSE));
    }
}
