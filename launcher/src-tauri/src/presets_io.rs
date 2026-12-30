use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

use crate::features::{find_game_settings_ini, resolve_monitor_resolution, GameSettingsIni};
use crate::{JinxConfig, PresetVisualPayload};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFromIniResult {
    pub found: bool,
    pub file_path: String,
    pub runtime_patch: BTreeMap<String, serde_json::Value>,
    pub game_settings: GameSettingsIni,
    #[serde(default)]
    pub ui_theme: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedIniPreset {
    pub suggested_name: String,
    pub file_path: String,
    pub visuals: PresetVisualPayload,
    pub rig_settings: BTreeMap<String, serde_json::Value>,
    pub bindings: BTreeMap<String, String>,
    pub visual_cvar_count: usize,
    pub rig_setting_count: usize,
    pub binding_count: usize,
    pub unsupported_keys: Vec<String>,
}

fn parse_bool_str(val: &str) -> Option<bool> {
    match val.trim().to_ascii_lowercase().as_str() {
        "on" | "1" | "true" | "yes" => Some(true),
        "off" | "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// Keys in `settings.ini` that belong to global PC/Rig preferences (never part of visual presets).
fn is_rig_game_key(key: &str) -> bool {
    matches!(
        key,
        "resolution"
            | "frame_rate"
            | "desired_fps"
            | "upscaler"
            | "upscaler_mode"
            | "dlss_preset"
            | "upscaler_sharpening"
            | "sharpen_mode"
            | "texture_bias"
            | "frame_generation"
            | "frame_generator"
            | "fg_backend"
            | "fg_camera"
            | "dlss_rr_mask"
            | "rr_sanitize_color"
            | "beer_rr"
            | "sun_rr"
            | "mixed_input"
            | "ds_touchpad_map"
            | "weather_mode"
            | "weather_variance"
            | "rr_mode"
            | "rr_preset"
            | "reflex"
            | "vram_limit"
            | "nvapi_cvv"
            | "first_person"
            | "first_person_fov"
            | "no_letterbox"
            | "vignette"
            | "aim_vignette"
            | "rain_fix"
            | "ds_ps5_feel"
            | "hud_placement"
            | "hud_scale"
            | "exposure"
            | "gamma"
            | "language"
            | "borderless"
            | "overlay_style"
            | "sync_interval"
            | "scaling_mode"
            | "vehicle_camera"
            | "rt_gi_ultra"
            | "sun_shadows_above_medium"
            | "water_disturber_order"
            | "vrs_mode"
            | "vram_mode"
            | "vrs_enabled"
            | "ui_half"
            | "mip_bias"
            | "movie_gate"
            | "pause_idle_secs"
            | "pause_idle_fps"
            | "stereo_audio"
            | "card_awake"
            | "dstorage_low_io_prio"
            | "tight_copies"
            | "keep_awake"
            | "ui_theme"
            | "engine"
    ) || key.starts_with("hdr_")
}

/// Keys explicitly tracked as named fields on `GameSettingsIni` (the rest go into `extra_cvars`).
fn is_named_game_settings_key(key: &str) -> bool {
    matches!(
        key,
        "motion_blur"
            | "motion_blur_scale"
            | "taa"
            | "texture_detail"
            | "hud_placement"
            | "hud_scale"
            | "exposure"
            | "gamma"
            | "directional_shadow_quality"
            | "local_shadow_quality"
            | "global_illumination_quality"
            | "lighting_quality"
            | "reflection_quality"
            | "mirror_quality"
            | "particle_quality"
            | "subsurface_scatter_quality"
            | "language"
    )
}

#[tauri::command]
pub fn sync_from_settings_ini(cfg: JinxConfig) -> SyncFromIniResult {
    let path = find_game_settings_ini(&cfg.runtime_dir);
    let mut gs = GameSettingsIni {
        found: path.is_file(),
        file_path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let mut runtime_patch: BTreeMap<String, serde_json::Value> = BTreeMap::new();

    let Ok(raw) = fs::read_to_string(&path) else {
        return SyncFromIniResult {
            found: false,
            file_path: path.to_string_lossy().into_owned(),
            runtime_patch,
            game_settings: gs,
            ui_theme: None,
        };
    };

    let mut ui_theme: Option<String> = None;
    let mut fg_backend_seen: Option<String> = None;
    for line in raw.lines() {
        let trimmed = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_owned();
        if val.is_empty() {
            continue;
        }
        let val_lc = val.to_ascii_lowercase();

        // 1. Named GameSettingsIni fields
        match key.as_str() {
            "motion_blur" => {
                gs.motion_blur = val;
                continue;
            }
            "motion_blur_scale" => {
                gs.motion_blur_scale = val;
                continue;
            }
            "taa" => {
                gs.taa = val;
                continue;
            }
            "texture_detail" => {
                gs.texture_detail = val;
                continue;
            }
            "hud_placement" => {
                gs.hud_placement = val;
                continue;
            }
            "hud_scale" => {
                gs.hud_scale = val;
                continue;
            }
            "exposure" => {
                gs.exposure = val;
                continue;
            }
            "gamma" => {
                gs.gamma = val;
                continue;
            }
            "directional_shadow_quality" => {
                gs.directional_shadow_quality = val;
                continue;
            }
            "local_shadow_quality" => {
                gs.local_shadow_quality = val;
                continue;
            }
            "global_illumination_quality" => {
                gs.global_illumination_quality = val;
                continue;
            }
            "lighting_quality" => {
                gs.lighting_quality = val;
                continue;
            }
            "reflection_quality" => {
                gs.reflection_quality = val;
                continue;
            }
            "mirror_quality" => {
                gs.mirror_quality = val;
                continue;
            }
            "particle_quality" => {
                gs.particle_quality = val;
                continue;
            }
            "subsurface_scatter_quality" => {
                gs.subsurface_scatter_quality = val;
                continue;
            }
            "language" => {
                gs.language = val;
                continue;
            }
            _ => {}
        }

        // 2. Two-way F10-live RuntimeSettings sync
        match key.as_str() {
            "resolution" => {
                // Preserve "monitor" if settings.ini matches the monitor's native resolution
                let keep_monitor = cfg.settings.resolution == "monitor"
                    && resolve_monitor_resolution(&cfg.settings.monitor)
                        .map(|r| r.eq_ignore_ascii_case(&val))
                        .unwrap_or(false);
                if !keep_monitor {
                    runtime_patch.insert("resolution".into(), serde_json::Value::String(val_lc));
                }
            }
            "frame_rate" => {
                let mapped = if val_lc == "0" || val_lc == "unlimited" {
                    "unlimited".to_owned()
                } else if val_lc == "default" {
                    "menu".to_owned()
                } else {
                    val_lc
                };
                runtime_patch.insert("fpsCap".into(), serde_json::Value::String(mapped));
            }
            "upscaler" => {
                runtime_patch.insert("upscaler".into(), serde_json::Value::String(val_lc));
            }
            "upscaler_mode" => {
                runtime_patch.insert("upscalerMode".into(), serde_json::Value::String(val_lc));
            }
            "upscaler_sharpening" => {
                runtime_patch.insert(
                    "upscalerSharpening".into(),
                    serde_json::Value::String(val_lc),
                );
            }
            "sharpen_mode" => {
                runtime_patch.insert("sharpenMode".into(), serde_json::Value::String(val_lc));
            }
            "texture_bias" => {
                runtime_patch.insert("textureBias".into(), serde_json::Value::String(val_lc));
            }
            "rr_mode" => {
                runtime_patch.insert("rrMode".into(), serde_json::Value::String(val_lc));
            }
            "dlss_preset" => {
                runtime_patch.insert("dlssPreset".into(), serde_json::Value::String(val_lc));
            }
            "rr_preset" => {
                runtime_patch.insert("rrPreset".into(), serde_json::Value::String(val_lc));
            }
            "frame_generation" => {
                runtime_patch.insert("frameGen".into(), serde_json::Value::String(val_lc));
            }
            "frame_generator" => {
                runtime_patch.insert("frameGenerator".into(), serde_json::Value::String(val_lc));
            }
            "hdr" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("hdr".into(), serde_json::Value::Bool(b));
                }
            }
            "hdr_paper_white" => {
                if let Ok(n) = val_lc.parse::<u32>() {
                    runtime_patch.insert("hdrPaperWhite".into(), serde_json::Value::Number(n.into()));
                }
            }
            "hdr_max_nits" => {
                runtime_patch.insert("hdrMaxNits".into(), serde_json::Value::String(val_lc));
            }
            "fg_backend" => {
                fg_backend_seen = Some(val_lc);
            }
            "fg_camera" => {
                runtime_patch.insert("fgCamera".into(), serde_json::Value::String(val_lc));
            }
            "fg_hudless" => {
                runtime_patch.insert("fgHudless".into(), serde_json::Value::String(val_lc));
            }
            "dlss_rr_mask" => {
                runtime_patch.insert("dlssRrMask".into(), serde_json::Value::String(val_lc));
            }
            "rr_sanitize_color" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("rrSanitizeColor".into(), serde_json::Value::Bool(b));
                }
            }
            "beer_rr" => {
                runtime_patch.insert("beerRr".into(), serde_json::Value::String(val_lc));
            }
            "sun_rr" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("sunRr".into(), serde_json::Value::Bool(b));
                }
            }
            "mixed_input" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("mixedInput".into(), serde_json::Value::Bool(b));
                }
            }
            "ds_touchpad_map" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("dsTouchpadMap".into(), serde_json::Value::Bool(b));
                }
            }
            "weather_mode" => {
                runtime_patch.insert("weatherMode".into(), serde_json::Value::String(val_lc));
            }
            "weather_variance" => {
                runtime_patch.insert("weatherVariance".into(), serde_json::Value::String(val_lc));
            }
            "fg_target" => {
                runtime_patch.insert("fgTarget".into(), serde_json::Value::String(val_lc));
            }
            "fg_min_fps" => {
                runtime_patch.insert("fgMinFps".into(), serde_json::Value::String(val_lc));
            }
            "frame_warp" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("frameWarp".into(), serde_json::Value::Bool(b));
                }
            }
            "rt_ultra" => {
                runtime_patch.insert("rtUltra".into(), serde_json::Value::String(val_lc));
            }
            "rt_experimental" => {
                runtime_patch.insert("rtExperimental".into(), serde_json::Value::String(val_lc));
            }
            "rt_gi_ultra" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("rtGiUltra".into(), serde_json::Value::Bool(b));
                }
            }
            "sun_shadows_above_medium" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("sunShadowsAboveMedium".into(), serde_json::Value::Bool(b));
                }
            }
            "rt_probes" => {
                if let Ok(n) = val_lc.parse::<u32>() {
                    runtime_patch.insert("rtProbes".into(), serde_json::Value::Number(n.into()));
                }
            }
            "aniso_16" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("aniso16".into(), serde_json::Value::Bool(b));
                }
            }
            "hair_shadows" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("hairShadows".into(), serde_json::Value::Bool(b));
                }
            }
            "water_disturber_order" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("waterDisturberOrder".into(), serde_json::Value::Bool(b));
                }
            }
            "vrs_mode" => {
                let mapped = match val_lc.as_str() {
                    "0" | "off" | "false" | "no" => "off",
                    "2x1" | "steady" => "2x1",
                    "full" | "raw" | "all" => "full",
                    _ => "safe",
                };
                runtime_patch.insert("vrsMode".into(), serde_json::Value::String(mapped.into()));
            }
            "vram_mode" => {
                let mapped = crate::normalize_vram_mode(&val_lc);
                runtime_patch.insert("vramMode".into(), serde_json::Value::String(mapped.into()));
            }
            "vrs_enabled" => {
                if !runtime_patch.contains_key("vrsMode") && matches!(val_lc.as_str(), "0" | "off" | "false") {
                    runtime_patch.insert("vrsMode".into(), serde_json::Value::String("off".into()));
                }
            }
            "ui_half" => {
                let mapped = match val_lc.as_str() {
                    "1" | "on" | "true" => "on",
                    "0" | "off" | "false" => "off",
                    _ => "default",
                };
                runtime_patch.insert("uiHalf".into(), serde_json::Value::String(mapped.into()));
            }
            "weather_fix" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("weatherFix".into(), serde_json::Value::Bool(b));
                }
            }
            "crash_dred" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("gpuDebug".into(), serde_json::Value::Bool(b));
                }
            }
            "ui_theme" => {
                if matches!(val_lc.as_str(), "obsidian-ice" | "vice-crimson" | "tactical-amber") {
                    ui_theme = Some(val_lc);
                }
            }
            "engine" => {
                if matches!(val_lc.as_str(), "classic" | "native") {
                    runtime_patch.insert("engineMode".into(), serde_json::Value::String(val_lc));
                }
            }
            "reflex" => {
                runtime_patch.insert("reflex".into(), serde_json::Value::String(val_lc));
            }
            "hdr_tonemap" => {
                runtime_patch.insert("hdrTonemap".into(), serde_json::Value::String(val_lc));
            }
            "hdr_brightness" => {
                if let Ok(n) = val_lc.parse::<f64>() {
                    if let Some(num) = serde_json::Number::from_f64(n.clamp(0.5, 2.0)) {
                        runtime_patch.insert("hdrBrightness".into(), serde_json::Value::Number(num));
                    }
                }
            }
            "vignette" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("darkEdges".into(), serde_json::Value::Bool(b));
                }
            }
            "aim_vignette" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("aimVignette".into(), serde_json::Value::Bool(b));
                }
            }
            "rain_fix" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("rainFix".into(), serde_json::Value::Bool(b));
                }
            }
            "no_letterbox" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("noLetterbox".into(), serde_json::Value::Bool(b));
                }
            }
            "ds_ps5_feel" => {
                runtime_patch.insert("dsPs5Feel".into(), serde_json::Value::String(val_lc));
            }
            "vram_limit" => {
                let stripped = val_lc.trim_end_matches('%').to_owned();
                let mapped = if stripped == "default" {
                    "menu".to_owned()
                } else {
                    stripped
                };
                runtime_patch.insert("vramLimit".into(), serde_json::Value::String(mapped));
            }
            "nvapi_cvv" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("nvapiCvv".into(), serde_json::Value::Bool(b));
                }
            }
            "first_person" => {
                if let Some(b) = parse_bool_str(&val_lc) {
                    runtime_patch.insert("firstPerson".into(), serde_json::Value::Bool(b));
                }
            }
            "first_person_fov" => {
                runtime_patch.insert("firstPersonFov".into(), serde_json::Value::String(val_lc));
            }
            _ => {
                // 3. Any other non-rig, non-default visual cvar (from community .ini presets)
                if !is_rig_game_key(&key) && !is_named_game_settings_key(&key) && val_lc != "default" {
                    gs.extra_cvars.insert(key, val);
                }
            }
        }
    }

    // Apply `fg_backend` only after scanning the whole file so line order never matters,
    // and never overwrite the user's Streamline preference when a non-DLSS generator or
    // Reflex 2 Frame Warp forced `fg_backend = native`.
    if let Some(backend) = fg_backend_seen {
        let effective_gen = runtime_patch
            .get("frameGenerator")
            .and_then(|v| v.as_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| cfg.settings.frame_generator.to_ascii_lowercase());
        let effective_warp = runtime_patch
            .get("frameWarp")
            .and_then(|v| v.as_bool())
            .unwrap_or(cfg.settings.frame_warp)
            || (cfg.settings.reflex2 != "off" && !cfg.settings.reflex2.is_empty());
        if !effective_warp && matches!(effective_gen.as_str(), "" | "default" | "dlss") {
            let sl = match backend.as_str() {
                "streamline" | "sl" => Some(true),
                "native" | "ngx" => Some(false),
                _ => None,
            };
            if let Some(on) = sl {
                runtime_patch.insert("streamline".into(), serde_json::Value::Bool(on));
            }
        }
    }

    SyncFromIniResult {
        found: true,
        file_path: path.to_string_lossy().into_owned(),
        runtime_patch,
        game_settings: gs,
        ui_theme,
    }
}

#[tauri::command]
pub fn pick_preset_ini_file() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Import Preset (.ini, .toml, .txt)")
        .add_filter("Preset Files", &["ini", "toml", "txt"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

fn strip_inline_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut quote_char = '\0';
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_quotes {
            if ch == '\\' {
                escaped = true;
            } else if ch == quote_char {
                in_quotes = false;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
        } else if ch == ';' || ch == '#' {
            return line[..i].trim();
        }
    }
    line.trim()
}

fn unquote_value(v: &str) -> String {
    let trimmed = v.trim();
    if trimmed.len() >= 2 {
        let bytes = trimmed.as_bytes();
        if (bytes[0] == b'"' && bytes[trimmed.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[trimmed.len() - 1] == b'\'')
        {
            return trimmed[1..trimmed.len() - 1].to_owned();
        }
    }
    trimmed.to_owned()
}

fn normalize_cvar_value(v: &str) -> String {
    let lc = v.trim().to_ascii_lowercase();
    match lc.as_str() {
        "true" => "on".into(),
        "false" => "off".into(),
        _ => {
            if let Ok(n) = lc.parse::<f64>() {
                if n.is_finite() && (n - n.trunc()).abs() < 1e-6 && lc.contains('.') {
                    return format!("{}", n.trunc() as i64);
                }
            }
            v.trim().to_owned()
        }
    }
}

fn is_toml_section_preset(raw: &str) -> bool {
    raw.lines().any(|line| {
        let s = line.trim();
        matches!(
            s.to_ascii_lowercase().as_str(),
            "[meta]" | "[display]" | "[graphics]" | "[controls]" | "[ui]" | "[achievements]" | "[raw_block]"
        )
    })
}

fn parse_toml_preset_str(raw: &str, file_path: &str, fallback_name: String) -> ParsedIniPreset {
    let mut suggested_name = fallback_name;
    let mut visuals = PresetVisualPayload::default();
    let mut rig_settings: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let bindings: BTreeMap<String, String> = BTreeMap::new();
    let mut unsupported_keys: Vec<String> = Vec::new();
    let mut section = String::new();
    let mut upscaler_base: Option<String> = None;
    let mut ray_reconstruction: Option<bool> = None;

    for line in raw.lines() {
        let code = strip_inline_comment(line);
        if code.is_empty() {
            continue;
        }
        if code.starts_with('[') && code.ends_with(']') {
            section = code[1..code.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((raw_k, raw_v)) = code.split_once('=') else {
            continue;
        };
        let k_lc = raw_k.trim().to_ascii_lowercase();
        let v = unquote_value(raw_v);
        let v_lc = v.to_ascii_lowercase();

        match section.as_str() {
            "meta" => match k_lc.as_str() {
                "console" => {
                    visuals.console_target = match v_lc.as_str() {
                        "s" | "series-s" => "series-s".into(),
                        _ => "series-x".into(),
                    };
                }
                "name" => {
                    if !v.trim().is_empty() && !v.eq_ignore_ascii_case("custom") {
                        suggested_name = v.trim().to_owned();
                    }
                }
                _ => unsupported_keys.push(format!("meta.{k_lc}")),
            },
            "display" => match k_lc.as_str() {
                "resolution" => {
                    if v_lc != "default" && !v_lc.is_empty() {
                        rig_settings.insert("resolution".into(), serde_json::Value::String(v_lc));
                    }
                }
                "frame_rate" => {
                    let mapped = if v_lc == "0" || v_lc == "unlimited" {
                        "unlimited".to_owned()
                    } else if v_lc == "default" {
                        "menu".to_owned()
                    } else {
                        v_lc
                    };
                    rig_settings.insert("fpsCap".into(), serde_json::Value::String(mapped));
                }
                "background_fps" => {
                    rig_settings.insert("backgroundFps".into(), serde_json::Value::String(v_lc));
                }
                "vsync" => {
                    let mapped = match parse_bool_str(&v_lc) {
                        Some(true) => "on",
                        Some(false) => "off",
                        None => v_lc.as_str(),
                    };
                    rig_settings.insert("vsync".into(), serde_json::Value::String(mapped.into()));
                }
                "no_tearing" => {
                    let mapped = match parse_bool_str(&v_lc) {
                        Some(true) => "on",
                        Some(false) => "off",
                        None => v_lc.as_str(),
                    };
                    rig_settings.insert("noTearing".into(), serde_json::Value::String(mapped.into()));
                }
                "window_mode" => {
                    rig_settings.insert("displayMode".into(), serde_json::Value::String(v_lc.clone()));
                    rig_settings.insert(
                        "borderless".into(),
                        serde_json::Value::Bool(v_lc == "borderless"),
                    );
                }
                "hdr" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("hdr".into(), serde_json::Value::Bool(b));
                    }
                }
                "hdr_auto" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("hdrAuto".into(), serde_json::Value::Bool(b));
                    }
                }
                "hdr_brightness" => {
                    if let Ok(n) = v_lc.parse::<f64>() {
                        if let Some(num) = serde_json::Number::from_f64(n.clamp(0.5, 2.0)) {
                            rig_settings.insert("hdrBrightness".into(), serde_json::Value::Number(num));
                        }
                    }
                }
                "hdr_paper_white" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        rig_settings.insert("hdrPaperWhite".into(), serde_json::json!(n));
                    }
                }
                "hdr_peak_nits" | "hdr_max_nits" => {
                    let mapped = if v_lc == "0" || v_lc.is_empty() {
                        "display".to_owned()
                    } else {
                        v_lc
                    };
                    rig_settings.insert("hdrMaxNits".into(), serde_json::Value::String(mapped));
                }
                "hdr_tonemap" => {
                    rig_settings.insert("hdrTonemap".into(), serde_json::Value::String(v_lc));
                }
                "gamma" => {
                    // Display gamma is stored in settings.ini [picture], skip adding as extra_cvar
                }
                _ => unsupported_keys.push(format!("display.{k_lc}")),
            },
            "graphics" => match k_lc.as_str() {
                // Preset-scoped visual & RT toggles
                "rt_ultra" => visuals.rt_ultra = v_lc,
                "rt_experimental" => visuals.rt_experimental = v_lc,
                "rt_gi_ultra" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.rt_gi_ultra = b;
                    }
                }
                "sun_shadows_above_medium" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.sun_shadows_above_medium = b;
                    }
                }
                "rt_q3_probes" | "rt_probes" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        visuals.rt_probes = n;
                    }
                }
                "view_distance" => {
                    if let Ok(f) = v_lc.parse::<f32>() {
                        visuals.view_distance = f;
                    }
                }
                "aniso_16" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.aniso_16 = b;
                    }
                }
                "hair_tile_shadows" | "hair_shadows" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.hair_shadows = b;
                    }
                }
                "weather_fix" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.weather_fix = b;
                    }
                }
                "water_disturber_order" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.water_disturber_order = b;
                    }
                }
                "depth_of_field" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.depth_of_field = b;
                    }
                }
                "vignette" | "dark_edges" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.dark_edges = b;
                    }
                }
                "rr_rt_blend" => visuals.rr_rt_blend = v_lc,

                // Preset-scoped game/engine cvars
                "soft_shadows" => {
                    if v_lc != "default" {
                        visuals.game_settings.insert("shadow_soft_shadows".into(), normalize_cvar_value(&v));
                    }
                }
                "tree_tessellation" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals
                            .game_settings
                            .insert("tree_tessellation_enabled".into(), if b { "on" } else { "off" }.into());
                    }
                }
                "motion_blur"
                | "motion_blur_limit"
                | "motion_blur_scale"
                | "directional_shadow_quality"
                | "local_shadow_quality"
                | "reflection_quality"
                | "lod_scale"
                | "taa"
                | "texture_detail"
                | "volumetrics_quality"
                | "water_quality" => {
                    if v_lc != "default" && !v.is_empty() {
                        visuals.game_settings.insert(k_lc, normalize_cvar_value(&v));
                    }
                }

                // PC / Rig upscaling, FG, RR, latency & shader knobs
                "upscaler" => upscaler_base = Some(v_lc),
                "ray_reconstruction" => ray_reconstruction = parse_bool_str(&v_lc),
                "upscaler_mode" => {
                    rig_settings.insert("upscalerMode".into(), serde_json::Value::String(v_lc));
                }
                "dlss_preset" => {
                    rig_settings.insert("dlssPreset".into(), serde_json::Value::String(v_lc));
                }
                "sharpen_mode" => {
                    rig_settings.insert("sharpenMode".into(), serde_json::Value::String(v_lc));
                }
                "sharpening" | "upscaler_sharpening" => {
                    rig_settings.insert("upscalerSharpening".into(), serde_json::Value::String(v_lc));
                }
                "texture_bias" => {
                    rig_settings.insert("textureBias".into(), serde_json::Value::String(v_lc));
                }
                "fg_backend" => match v_lc.as_str() {
                    "streamline" | "sl" => {
                        rig_settings.insert("streamline".into(), serde_json::Value::Bool(true));
                    }
                    "dlss_ngx" | "native" | "ngx" => {
                        rig_settings.insert("streamline".into(), serde_json::Value::Bool(false));
                    }
                    _ => {}
                },
                "fg_camera" => {
                    rig_settings.insert("fgCamera".into(), serde_json::Value::String(v_lc));
                }
                "fg_multiplier" | "frame_generation" => {
                    rig_settings.insert("frameGen".into(), serde_json::Value::String(v_lc));
                }
                "frame_warp_with_fg" | "frame_warp" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("frameWarp".into(), serde_json::Value::Bool(b));
                    }
                }
                "mfg_unlocker" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("mfgUnlocker".into(), serde_json::Value::Bool(b));
                    }
                }
                "latency_mode" | "reflex" => {
                    let mapped = match v_lc.as_str() {
                        "reflex_boost" | "boost" => "boost",
                        "reflex_on" | "on" => "on",
                        "off" => "off",
                        _ => v_lc.as_str(),
                    };
                    rig_settings.insert("reflex".into(), serde_json::Value::String(mapped.into()));
                }
                "rr_mode" => {
                    rig_settings.insert("rrMode".into(), serde_json::Value::String(v_lc));
                }
                "rr_raw" => {
                    let mapped = match parse_bool_str(&v_lc) {
                        Some(true) => "1",
                        Some(false) => "off",
                        None => v_lc.as_str(),
                    };
                    rig_settings.insert("beerRr".into(), serde_json::Value::String(mapped.into()));
                }
                "aim_vignette" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("aimVignette".into(), serde_json::Value::Bool(b));
                    }
                }
                "rain_fix" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("rainFix".into(), serde_json::Value::Bool(b));
                    }
                }
                "vrs_mode" => {
                    let mapped = match v_lc.as_str() {
                        "0" | "off" | "false" | "no" => "off",
                        "2x1" | "steady" => "2x1",
                        "full" | "raw" | "all" => "full",
                        _ => "safe",
                    };
                    rig_settings.insert("vrsMode".into(), serde_json::Value::String(mapped.into()));
                }
                "vram_mode" => {
                    let mapped = crate::normalize_vram_mode(&v_lc);
                    rig_settings.insert("vramMode".into(), serde_json::Value::String(mapped.into()));
                }
                "ui_half" => {
                    let mapped = match v_lc.as_str() {
                        "1" | "on" | "true" => "on",
                        "0" | "off" | "false" => "off",
                        _ => "default",
                    };
                    rig_settings.insert("uiHalf".into(), serde_json::Value::String(mapped.into()));
                }
                "vram_limit" => {
                    let mapped = if v_lc == "default" { "menu".to_owned() } else { v_lc };
                    rig_settings.insert("vramLimit".into(), serde_json::Value::String(mapped));
                }
                "stream_budget" => {
                    if let Ok(mb) = v_lc.parse::<u32>() {
                        if mb > 0 {
                            rig_settings.insert("streamBudgetMb".into(), serde_json::json!(mb));
                        }
                    }
                }
                "scaling_mode" => {
                    if v_lc != "default" && !v.is_empty() {
                        visuals.game_settings.insert("scaling_mode".into(), v);
                    }
                }
                _ => unsupported_keys.push(format!("graphics.{k_lc}")),
            },
            "controls" => match k_lc.as_str() {
                "ds_haptics" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("dsHaptics".into(), serde_json::Value::Bool(b));
                    }
                }
                "ds_haptics_gain" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        rig_settings.insert("dsHapticsGain".into(), serde_json::json!(n));
                    }
                }
                "ds_lightbar" => {
                    let mapped = match parse_bool_str(&v_lc) {
                        Some(true) => "game",
                        Some(false) => "off",
                        None => v_lc.as_str(),
                    };
                    rig_settings.insert("dsLightbar".into(), serde_json::Value::String(mapped.into()));
                }
                "ds_ps5_feel" => {
                    rig_settings.insert("dsPs5Feel".into(), serde_json::Value::String(v_lc));
                }
                "ds_touchpad_map" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("dsTouchpadMap".into(), serde_json::Value::Bool(b));
                    }
                }
                "ds_trigger_rumble" => {
                    let mapped = match parse_bool_str(&v_lc) {
                        Some(true) => "vibration",
                        Some(false) => "off",
                        None => v_lc.as_str(),
                    };
                    rig_settings.insert("dsTriggerRumble".into(), serde_json::Value::String(mapped.into()));
                }
                "ds_trigger_strength" => {
                    rig_settings.insert("dsTriggerStrength".into(), serde_json::Value::String(v_lc));
                }
                "ds_triggers" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("dsTriggers".into(), serde_json::Value::Bool(b));
                    }
                }
                "first_person" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("firstPerson".into(), serde_json::Value::Bool(b));
                    }
                }
                "first_person_fov" => {
                    rig_settings.insert("firstPersonFov".into(), serde_json::Value::String(v_lc));
                }
                "mixed_input" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("mixedInput".into(), serde_json::Value::Bool(b));
                    }
                }
                "prompts" => {
                    rig_settings.insert("prompts".into(), serde_json::Value::String(v_lc));
                }
                _ => unsupported_keys.push(format!("controls.{k_lc}")),
            },
            "raw_block" => {
                // Skip keys with no title reader or unsupported by Jinx's settings table
                if matches!(k_lc.as_str(), "ambient_lighting_quality" | "particle_lighting_quality") {
                    unsupported_keys.push(format!("raw_block.{k_lc}"));
                } else if k_lc == "desired_fps" {
                    // Tracked as rig key / no reader found in title
                } else if !is_rig_game_key(&k_lc) && v_lc != "default" && !v.is_empty() {
                    visuals.game_settings.insert(k_lc, normalize_cvar_value(&v));
                }
            }
            "ui" | "achievements" => {
                unsupported_keys.push(format!("{section}.{k_lc}"));
            }
            _ => {}
        }
    }

    if let Some(base) = upscaler_base {
        let effective = if base == "dlss" && ray_reconstruction == Some(true) {
            "dlss-rr".to_owned()
        } else {
            base
        };
        rig_settings.insert("upscaler".into(), serde_json::Value::String(effective));
    } else if ray_reconstruction == Some(true) {
        rig_settings.insert("upscaler".into(), serde_json::Value::String("dlss-rr".into()));
    }

    let visual_cvar_count = visuals.game_settings.len();
    let rig_setting_count = rig_settings.len();
    let binding_count = bindings.len();

    ParsedIniPreset {
        suggested_name,
        file_path: file_path.to_owned(),
        visuals,
        rig_settings,
        bindings,
        visual_cvar_count,
        rig_setting_count,
        binding_count,
        unsupported_keys,
    }
}

#[tauri::command]
pub fn parse_preset_ini(path: String) -> Result<ParsedIniPreset, String> {
    let p = PathBuf::from(&path);
    let raw = fs::read_to_string(&p).map_err(|e| format!("Failed to read {}: {e}", p.display()))?;

    let mut suggested_name = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported Preset")
        .trim()
        .to_owned();

    if is_toml_section_preset(&raw) {
        return Ok(parse_toml_preset_str(&raw, &path, suggested_name));
    }

    let mut visuals = PresetVisualPayload::default();
    let mut rig_settings: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut bindings: BTreeMap<String, String> = BTreeMap::new();

    for (idx, line) in raw.lines().enumerate() {
        let trimmed_raw = line.trim();
        if idx == 0 && trimmed_raw.starts_with(';') && suggested_name.is_empty() {
            if let Some(start) = trimmed_raw.find('\'') {
                if let Some(end) = trimmed_raw[start + 1..].find('\'') {
                    let candidate = trimmed_raw[start + 1..start + 1 + end].trim();
                    if !candidate.is_empty() {
                        suggested_name = candidate.to_owned();
                    }
                }
            }
        }

        let code = line.split(';').next().unwrap_or("").trim();
        if code.is_empty() || code.starts_with('[') {
            continue;
        }
        let Some((raw_k, raw_v)) = code.split_once('=') else {
            continue;
        };
        let k = raw_k.trim();
        let v = raw_v.trim();
        let k_lc = k.to_ascii_lowercase();
        let v_lc = v.to_ascii_lowercase();

        if k_lc == "launcher.*" || k_lc == "game.*" {
            continue;
        }

        if let Some(bind_key) = k.strip_prefix("bindings.") {
            if !v.is_empty() && !bind_key.starts_with('_') {
                bindings.insert(bind_key.to_owned(), v.to_owned());
            }
            continue;
        }

        if let Some(lk) = k_lc.strip_prefix("launcher.") {
            match lk {
                // Visual & Console Target keys (Preset-scoped)
                "_console" => {
                    visuals.console_target = match v_lc.as_str() {
                        "s" | "series-s" => "series-s".into(),
                        _ => "series-x".into(),
                    };
                }
                "rt_ultra" => visuals.rt_ultra = v_lc,
                "rt_experimental" => visuals.rt_experimental = v_lc,
                "rt_gi_ultra" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.rt_gi_ultra = b;
                    }
                }
                "sun_shadows_above_medium" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.sun_shadows_above_medium = b;
                    }
                }
                "rt_q3_probes" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        visuals.rt_probes = n;
                    }
                }
                "view_distance" => {
                    if let Ok(f) = v_lc.parse::<f32>() {
                        visuals.view_distance = f;
                    }
                }
                "aniso_16" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.aniso_16 = b;
                    }
                }
                "hair_tile_shadows" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.hair_shadows = b;
                    }
                }
                "water_disturber_order" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.water_disturber_order = b;
                    }
                }
                "weather_fix" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.weather_fix = b;
                    }
                }
                "depth_of_field" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.depth_of_field = b;
                    }
                }
                "dark_edges" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        visuals.dark_edges = b;
                    }
                }
                "rr_rt_blend" => visuals.rr_rt_blend = v_lc,

                // Optional PC / Rig keys (only applied if user opts in via import checkbox)
                "movies" => {
                    rig_settings.insert("movies".into(), serde_json::Value::String(v_lc));
                }
                "screen_overlay" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("screenOverlay".into(), serde_json::Value::Bool(b));
                    }
                }
                "owned_addons" => {
                    if v_lc != "none" && !v.is_empty() {
                        rig_settings.insert(
                            "ownedAddons".into(),
                            serde_json::Value::String(v.to_ascii_uppercase()),
                        );
                    }
                }
                "monitor" => {
                    rig_settings.insert("monitor".into(), serde_json::Value::String(v.to_owned()));
                }
                "resolution" => {
                    rig_settings.insert("resolution".into(), serde_json::Value::String(v_lc));
                }
                "vsync" => {
                    rig_settings.insert("vsync".into(), serde_json::Value::String(v_lc));
                }
                "no_tearing" => {
                    rig_settings.insert("noTearing".into(), serde_json::Value::String(v_lc));
                }
                "background_fps" => {
                    rig_settings.insert("backgroundFps".into(), serde_json::Value::String(v_lc));
                }
                "hdr" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("hdr".into(), serde_json::Value::Bool(b));
                    }
                }
                "hdr_auto" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("hdrAuto".into(), serde_json::Value::Bool(b));
                    }
                }
                "hdr_paper_white" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        rig_settings.insert("hdrPaperWhite".into(), serde_json::json!(n));
                    }
                }
                "hdr_tonemap" => {
                    rig_settings.insert("hdrTonemap".into(), serde_json::Value::String(v_lc));
                }
                "hdr_max_nits" => {
                    rig_settings.insert("hdrMaxNits".into(), serde_json::Value::String(v_lc));
                }
                "dlss_preset" => {
                    rig_settings.insert("dlssPreset".into(), serde_json::Value::String(v_lc));
                }
                "streamline" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("streamline".into(), serde_json::Value::Bool(b));
                    }
                }
                "frame_warp" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("frameWarp".into(), serde_json::Value::Bool(b));
                    }
                }
                "frame_warp_backend" => {
                    rig_settings.insert("frameWarpBackend".into(), serde_json::Value::String(v_lc));
                }
                "frame_warp_max_deg" => {
                    if let Ok(f) = v_lc.parse::<f32>() {
                        rig_settings.insert("frameWarpMaxDeg".into(), serde_json::json!(f));
                    }
                }
                "mfg_unlocker" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("mfgUnlocker".into(), serde_json::Value::Bool(b));
                    }
                }
                "fg_target" => {
                    rig_settings.insert("fgTarget".into(), serde_json::Value::String(v_lc));
                }
                "fg_min_fps" => {
                    rig_settings.insert("fgMinFps".into(), serde_json::Value::String(v_lc));
                }
                "fg_backend" => match v_lc.as_str() {
                    "streamline" | "sl" => {
                        rig_settings.insert("streamline".into(), serde_json::Value::Bool(true));
                    }
                    "native" | "ngx" => {
                        rig_settings.insert("streamline".into(), serde_json::Value::Bool(false));
                    }
                    _ => {}
                },
                "fg_hudless" => {
                    rig_settings.insert("fgHudless".into(), serde_json::Value::String(v_lc));
                }
                "prompts" => {
                    rig_settings.insert("prompts".into(), serde_json::Value::String(v_lc));
                }
                "mouse_confine" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("mouseConfine".into(), serde_json::Value::Bool(b));
                    }
                }
                "ds_haptics_gain" => {
                    if let Ok(n) = v_lc.parse::<u32>() {
                        rig_settings.insert("dsHapticsGain".into(), serde_json::json!(n));
                    }
                }
                "ds_lightbar" => {
                    rig_settings.insert("dsLightbar".into(), serde_json::Value::String(v_lc));
                }
                "ds_trigger_strength" => {
                    rig_settings.insert("dsTriggerStrength".into(), serde_json::Value::String(v_lc));
                }
                "ds_trigger_rumble" => {
                    rig_settings.insert("dsTriggerRumble".into(), serde_json::Value::String(v_lc));
                }
                "audio_buffer" => {
                    rig_settings.insert("audioBuffer".into(), serde_json::Value::String(v_lc));
                }
                "audio_priority" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("audioPriority".into(), serde_json::Value::Bool(b));
                    }
                }
                "audio_reverb" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("audioReverb".into(), serde_json::Value::Bool(b));
                    }
                }
                "compile_threads" => {
                    rig_settings.insert("compileThreads".into(), serde_json::Value::String(v_lc));
                }
                "cpu_cores" => {
                    rig_settings.insert("cpuCores".into(), serde_json::Value::String(v_lc));
                }
                "pipeline_wait" => {
                    rig_settings.insert("pipelineWait".into(), serde_json::Value::String(v_lc));
                }
                "nvapi_cvv" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("nvapiCvv".into(), serde_json::Value::Bool(b));
                    }
                }
                "gpu_debug" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("gpuDebug".into(), serde_json::Value::Bool(b));
                    }
                }
                _ => {}
            }
            continue;
        }

        // Bare game.* keys
        if is_rig_game_key(&k_lc) {
            if v_lc == "default" {
                continue;
            }
            match k_lc.as_str() {
                "resolution" => {
                    rig_settings.insert("resolution".into(), serde_json::Value::String(v_lc));
                }
                "frame_rate" => {
                    let mapped = if v_lc == "0" || v_lc == "unlimited" {
                        "unlimited".to_owned()
                    } else {
                        v_lc
                    };
                    rig_settings.insert("fpsCap".into(), serde_json::Value::String(mapped));
                }
                "upscaler" => {
                    rig_settings.insert("upscaler".into(), serde_json::Value::String(v_lc));
                }
                "upscaler_mode" => {
                    rig_settings.insert("upscalerMode".into(), serde_json::Value::String(v_lc));
                }
                "upscaler_sharpening" => {
                    rig_settings.insert(
                        "upscalerSharpening".into(),
                        serde_json::Value::String(v_lc),
                    );
                }
                "texture_bias" => {
                    rig_settings.insert("textureBias".into(), serde_json::Value::String(v_lc));
                }
                "frame_generation" => {
                    rig_settings.insert("frameGen".into(), serde_json::Value::String(v_lc));
                }
                "frame_generator" => {
                    rig_settings.insert("frameGenerator".into(), serde_json::Value::String(v_lc));
                }
                "rr_mode" => {
                    rig_settings.insert("rrMode".into(), serde_json::Value::String(v_lc));
                }
                "rr_preset" => {
                    rig_settings.insert("rrPreset".into(), serde_json::Value::String(v_lc));
                }
                "reflex" => {
                    rig_settings.insert("reflex".into(), serde_json::Value::String(v_lc));
                }
                "first_person" => {
                    if let Some(b) = parse_bool_str(&v_lc) {
                        rig_settings.insert("firstPerson".into(), serde_json::Value::Bool(b));
                    }
                }
                _ => {}
            }
        } else if v_lc != "default" && !v.is_empty() {
            visuals.game_settings.insert(k_lc, v.to_owned());
        }
    }

    let visual_cvar_count = visuals.game_settings.len();
    let rig_setting_count = rig_settings.len();
    let binding_count = bindings.len();

    Ok(ParsedIniPreset {
        suggested_name,
        file_path: path,
        visuals,
        rig_settings,
        bindings,
        visual_cvar_count,
        rig_setting_count,
        binding_count,
        unsupported_keys: Vec::new(),
    })
}

#[tauri::command]
pub fn export_preset_ini(
    cfg: JinxConfig,
    preset_name: String,
    visuals: PresetVisualPayload,
    include_visuals: bool,
    include_rig: bool,
    include_bindings: bool,
) -> Result<String, String> {
    let safe_name: String = preset_name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let default_file = format!("{}.ini", safe_name.trim());

    let Some(dest) = rfd::FileDialog::new()
        .set_title("Export Jinx Preset (.ini)")
        .set_file_name(&default_file)
        .add_filter("Preset INI", &["ini"])
        .save_file()
    else {
        return Ok("Export cancelled.".into());
    };

    let b = |v: bool| if v { "on" } else { "off" };
    let now = Local::now().format("%Y-%m-%d %H:%M").to_string();
    let mut parts = Vec::new();
    if include_visuals { parts.push("visuals"); }
    if include_rig { parts.push("rig"); }
    if include_bindings { parts.push("bindings"); }
    let mut out = String::new();
    out.push_str(&format!(
        "; jinx preset '{}', {} ({})\r\n",
        preset_name,
        now,
        if parts.is_empty() { "custom".to_owned() } else { parts.join(" + ") }
    ));
    if include_visuals || include_rig {
        out.push_str("launcher.* = default\r\n");
    }
    if include_visuals {
        out.push_str(&format!(
            "launcher._console = {}\r\n",
            if visuals.console_target == "series-s" { "s" } else { "x" }
        ));
        out.push_str(&format!("launcher.rt_ultra = {}\r\n", visuals.rt_ultra));
        out.push_str(&format!("launcher.rt_experimental = {}\r\n", visuals.rt_experimental));
        out.push_str(&format!("launcher.rt_gi_ultra = {}\r\n", b(visuals.rt_gi_ultra)));
        out.push_str(&format!(
            "launcher.sun_shadows_above_medium = {}\r\n",
            b(visuals.sun_shadows_above_medium)
        ));
        out.push_str(&format!("launcher.rt_q3_probes = {}\r\n", visuals.rt_probes));
        out.push_str(&format!("launcher.view_distance = {:.2}\r\n", visuals.view_distance));
        out.push_str(&format!("launcher.aniso_16 = {}\r\n", b(visuals.aniso_16)));
        out.push_str(&format!("launcher.hair_tile_shadows = {}\r\n", b(visuals.hair_shadows)));
        out.push_str(&format!("launcher.water_disturber_order = {}\r\n", b(visuals.water_disturber_order)));
        out.push_str(&format!("launcher.weather_fix = {}\r\n", b(visuals.weather_fix)));
        out.push_str(&format!("launcher.depth_of_field = {}\r\n", b(visuals.depth_of_field)));
        out.push_str(&format!("launcher.dark_edges = {}\r\n", b(visuals.dark_edges)));
        out.push_str(&format!("launcher.rr_rt_blend = {}\r\n", visuals.rr_rt_blend));
    }

    if include_rig {
        let s = &cfg.settings;
        out.push_str(&format!("launcher.movies = {}\r\n", s.movies));
        out.push_str(&format!("launcher.screen_overlay = {}\r\n", b(s.screen_overlay)));
        out.push_str(&format!("launcher.monitor = {}\r\n", s.monitor));
        out.push_str(&format!("launcher.resolution = {}\r\n", s.resolution));
        out.push_str(&format!("launcher.vsync = {}\r\n", s.vsync));
        out.push_str(&format!("launcher.no_tearing = {}\r\n", s.no_tearing));
        out.push_str(&format!("launcher.background_fps = {}\r\n", s.background_fps));
        out.push_str(&format!("launcher.hdr = {}\r\n", b(s.hdr)));
        out.push_str(&format!("launcher.hdr_auto = {}\r\n", b(s.hdr_auto)));
        out.push_str(&format!("launcher.hdr_paper_white = {}\r\n", s.hdr_paper_white));
        out.push_str(&format!("launcher.hdr_tonemap = {}\r\n", s.hdr_tonemap));
        out.push_str(&format!("launcher.hdr_max_nits = {}\r\n", s.hdr_max_nits));
        out.push_str(&format!("launcher.dlss_preset = {}\r\n", s.dlss_preset));
        out.push_str(&format!("launcher.streamline = {}\r\n", b(s.streamline)));
        out.push_str(&format!("launcher.frame_warp = {}\r\n", b(s.frame_warp)));
        out.push_str(&format!("launcher.frame_warp_backend = {}\r\n", s.frame_warp_backend));
        out.push_str(&format!("launcher.frame_warp_max_deg = {:.1}\r\n", s.frame_warp_max_deg));
        out.push_str(&format!("launcher.mfg_unlocker = {}\r\n", b(s.mfg_unlocker)));
        out.push_str(&format!("launcher.fg_target = {}\r\n", s.fg_target));
        out.push_str(&format!("launcher.fg_min_fps = {}\r\n", s.fg_min_fps));
        out.push_str(&format!("launcher.fg_hudless = {}\r\n", s.fg_hudless));
        out.push_str(&format!("launcher.compile_threads = {}\r\n", s.compile_threads));
        out.push_str(&format!("launcher.cpu_cores = {}\r\n", s.cpu_cores));
        out.push_str(&format!("launcher.pipeline_wait = {}\r\n", s.pipeline_wait));
    }

    if include_visuals || include_rig {
        out.push_str("game.* = default\r\n");
    }
    if include_visuals {
        for (k, v) in &visuals.game_settings {
            if !k.trim().is_empty() && !v.trim().is_empty() {
                out.push_str(&format!("{} = {}\r\n", k.trim(), v.trim()));
            }
        }
    }

    if include_rig {
        let s = &cfg.settings;
        out.push_str(&format!("upscaler = {}\r\n", s.upscaler));
        out.push_str(&format!("upscaler_mode = {}\r\n", s.upscaler_mode));
        out.push_str(&format!("upscaler_sharpening = {}\r\n", s.upscaler_sharpening));
        out.push_str(&format!("texture_bias = {}\r\n", s.texture_bias));
        out.push_str(&format!("frame_generation = {}\r\n", s.frame_gen));
        out.push_str(&format!("frame_generator = {}\r\n", s.frame_generator));
        out.push_str(&format!("rr_mode = {}\r\n", s.rr_mode));
        out.push_str(&format!("rr_preset = {}\r\n", s.rr_preset));
        out.push_str(&format!("reflex = {}\r\n", s.reflex));
        out.push_str(&format!("frame_rate = {}\r\n", s.fps_cap));
    }

    if include_bindings {
        let ctrl = crate::features::load_controls_ini(cfg.clone());
        out.push_str(&format!("bindings._scheme = {}\r\n", ctrl.profile));
        out.push_str(&format!("bindings.Sensitivity = {:.2}\r\n", ctrl.sensitivity));
        out.push_str(&format!("bindings.InvertY = {}\r\n", b(ctrl.invert_y)));
        for (k, v) in &ctrl.bindings {
            if !v.trim().is_empty() {
                out.push_str(&format!("bindings.{} = {}\r\n", k, v.trim()));
            }
        }
    }

    fs::write(&dest, out).map_err(|e| format!("Failed to write {}: {e}", dest.display()))?;
    Ok(format!("Exported preset to {}", dest.display()))
}

/// Writes `extra_cvars` and resets any stale keys from a previous preset back to `default`.
pub fn write_extra_cvars_to_ini(
    runtime_dir: &str,
    extra_cvars: &BTreeMap<String, String>,
    reset_keys: &[String],
) -> Result<(), String> {
    if runtime_dir.trim().is_empty() {
        return Ok(());
    }
    let path = find_game_settings_ini(runtime_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
    }
    let existing = fs::read_to_string(&path).unwrap_or_else(|_| "[picture]\n\n[untested]\n".into());
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    let mut seen: HashSet<String> = HashSet::new();

    let mut desired: BTreeMap<String, String> = BTreeMap::new();
    for rk in reset_keys {
        let k = rk.trim().to_ascii_lowercase();
        if !k.is_empty() && !is_rig_game_key(&k) && !is_named_game_settings_key(&k) {
            desired.insert(k, "default".into());
        }
    }
    for (k, v) in extra_cvars {
        let klc = k.trim().to_ascii_lowercase();
        if !klc.is_empty() && !is_rig_game_key(&klc) && !is_named_game_settings_key(&klc) {
            desired.insert(klc, v.trim().to_owned());
        }
    }

    for line in &mut lines {
        let code_part = line.split(';').next().unwrap_or("").trim();
        if let Some((k, _)) = code_part.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            if let Some(val) = desired.get(&key) {
                *line = format!("{key} = {val}");
                seen.insert(key);
            }
        }
    }

    for (key, val) in &desired {
        if seen.contains(key) || val.eq_ignore_ascii_case("default") {
            continue;
        }
        let header = "[untested]";
        if let Some(pos) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case(header))
        {
            lines.insert(pos + 1, format!("{key} = {val}"));
        } else {
            lines.push(String::new());
            lines.push(header.into());
            lines.push(format!("{key} = {val}"));
        }
    }

    fs::write(&path, lines.join("\r\n") + "\r\n").map_err(|e| format!("write settings.ini: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_toml_ps5_pro_preset_maps_supported_and_reports_unsupported() {
        let sample = r#"
[meta]
console = "series-x"
name = "Custom"

[display]
frame_pacing = "manual"
frame_rate = 60
hdr_peak_nits = 0
resolution = "3840x2160"
window_mode = "borderless"

[graphics]
dlss_nr = false
fg_backend = "dlss_ngx"
fg_multiplier = "off"
heatwave = false
latency_mode = "reflex_boost"
motion_blur = false
motion_blur_limit = 4.0
motion_blur_scale = 0.25
ray_reconstruction = true
reflection_quality = "low"
rr_raw = true
rt_gi_ultra = true
rt_ultra = "crisp"
sharpening = 0.2
soft_shadows = "low"
tree_tessellation = false
ui_half = "default"
upscaler = "dlss"
water_disturber_order = true

[controls]
ds_police_radio = true
mixed_input = true

[ui]
boot_hint = true

[achievements]
enabled = true

[raw_block]
ambient_lighting_quality = "medium"
bvh_quality = "ultra"
desired_fps = "60"
global_illumination_quality = "high"
particle_lighting_quality = "high"
rt_lod_light_shadows = true
shadow_alpha_tinted_shadows = true
water_reflection_ssr = true
"#;
        let parsed = parse_toml_preset_str(sample, "PS5 PRO PRESET NEW.txt", "PS5 PRO PRESET NEW".into());
        assert_eq!(parsed.suggested_name, "PS5 PRO PRESET NEW");
        assert_eq!(parsed.visuals.console_target, "series-x");
        assert_eq!(parsed.visuals.rt_ultra, "crisp");
        assert!(parsed.visuals.rt_gi_ultra);
        assert!(parsed.visuals.water_disturber_order);
        assert_eq!(parsed.visuals.game_settings.get("motion_blur").map(String::as_str), Some("off"));
        assert_eq!(parsed.visuals.game_settings.get("motion_blur_limit").map(String::as_str), Some("4"));
        assert_eq!(parsed.visuals.game_settings.get("motion_blur_scale").map(String::as_str), Some("0.25"));
        assert_eq!(parsed.visuals.game_settings.get("shadow_soft_shadows").map(String::as_str), Some("low"));
        assert_eq!(parsed.visuals.game_settings.get("tree_tessellation_enabled").map(String::as_str), Some("off"));
        assert_eq!(parsed.visuals.game_settings.get("bvh_quality").map(String::as_str), Some("ultra"));
        assert_eq!(parsed.visuals.game_settings.get("rt_lod_light_shadows").map(String::as_str), Some("on"));
        assert_eq!(parsed.visuals.game_settings.get("shadow_alpha_tinted_shadows").map(String::as_str), Some("on"));
        assert_eq!(parsed.visuals.game_settings.get("water_reflection_ssr").map(String::as_str), Some("on"));
        assert!(!parsed.visuals.game_settings.contains_key("ambient_lighting_quality"));
        assert!(!parsed.visuals.game_settings.contains_key("particle_lighting_quality"));
        assert_eq!(parsed.rig_settings.get("upscaler").and_then(|v| v.as_str()), Some("dlss-rr"));
        assert_eq!(parsed.rig_settings.get("streamline").and_then(|v| v.as_bool()), Some(false));
        assert_eq!(parsed.rig_settings.get("reflex").and_then(|v| v.as_str()), Some("boost"));
        assert_eq!(parsed.rig_settings.get("beerRr").and_then(|v| v.as_str()), Some("1"));
        assert_eq!(parsed.rig_settings.get("hdrMaxNits").and_then(|v| v.as_str()), Some("display"));
        assert!(parsed.unsupported_keys.contains(&"graphics.dlss_nr".into()));
        assert!(parsed.unsupported_keys.contains(&"graphics.heatwave".into()));
        assert!(parsed.unsupported_keys.contains(&"raw_block.ambient_lighting_quality".into()));
        assert!(parsed.unsupported_keys.contains(&"raw_block.particle_lighting_quality".into()));
    }

    #[test]
    fn settings_ini_round_trip_preserves_engine_without_mutating_visuals() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "jinx-launcher-engine-ini-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        for mode in ["classic", "native"] {
            let mut cfg = JinxConfig {
                runtime_dir: dir.to_string_lossy().into_owned(),
                ..Default::default()
            };
            cfg.settings.engine_mode = mode.into();
            let updates = crate::collect_f10_ini_updates(&cfg);
            crate::features::sync_launch_settings_to_ini(&cfg.runtime_dir, &updates);

            let synced = sync_from_settings_ini(cfg);
            assert!(synced.found);
            assert_eq!(
                synced.runtime_patch.get("engineMode").and_then(|v| v.as_str()),
                Some(mode)
            );
            assert!(is_rig_game_key("engine"));
            assert!(!synced.game_settings.extra_cvars.contains_key("engine"));
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_ini_round_trip_preserves_vram_mode_as_rig_key() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "jinx-launcher-vram-mode-ini-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        for (raw, expected) in [
            ("auto", "auto"),
            ("balanced", "balanced"),
            ("tight", "tight"),
            ("relaxed", "relaxed"),
            ("bogus", "auto"),
        ] {
            let mut cfg = JinxConfig {
                runtime_dir: dir.to_string_lossy().into_owned(),
                ..Default::default()
            };
            cfg.settings.vram_mode = raw.into();
            let updates = crate::collect_f10_ini_updates(&cfg);
            crate::features::sync_launch_settings_to_ini(&cfg.runtime_dir, &updates);

            let synced = sync_from_settings_ini(cfg);
            assert!(synced.found);
            assert_eq!(
                synced.runtime_patch.get("vramMode").and_then(|v| v.as_str()),
                Some(expected)
            );
            assert!(is_rig_game_key("vram_mode"));
            assert!(!synced.game_settings.extra_cvars.contains_key("vram_mode"));
        }

        let _ = fs::remove_dir_all(&dir);
    }
}
