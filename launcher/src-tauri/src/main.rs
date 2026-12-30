#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{Emitter, Manager};

mod crash_bundle;
mod diagnostics;
mod features;
mod live;
mod mods;
mod native_engine;
mod presets_io;
mod runtimes;
mod saves;
mod telemetry;
mod updater;
mod vram_budget;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub(crate) fn hidden_cmd(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LauncherCache {
    cpu_name: String,
    gpu_name: String,
    runtime_exe_path: String,
    runtime_size_bytes: u64,
    runtime_sha256_short: String,
    cache_size_mb: f64,
    window_width: Option<u32>,
    window_height: Option<u32>,
    window_x: Option<i32>,
    window_y: Option<i32>,
    window_maximized: bool,
}

fn launcher_cache_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("jinx-cache.json");
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("Jinx").join("jinx-cache.json");
    }
    PathBuf::from("jinx-cache.json")
}

fn load_disk_cache() -> LauncherCache {
    let primary = launcher_cache_path();
    if let Ok(raw) = fs::read_to_string(&primary) {
        if let Ok(c) = serde_json::from_str::<LauncherCache>(&raw) {
            return c;
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let fallback = PathBuf::from(appdata).join("Jinx").join("jinx-cache.json");
        if fallback != primary {
            if let Ok(raw) = fs::read_to_string(&fallback) {
                if let Ok(c) = serde_json::from_str::<LauncherCache>(&raw) {
                    return c;
                }
            }
        }
    }
    LauncherCache::default()
}

fn save_disk_cache(cache: &LauncherCache) {
    let Ok(json) = serde_json::to_string_pretty(cache) else {
        return;
    };
    let primary = launcher_cache_path();
    if fs::write(&primary, &json).is_ok() {
        return;
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let dir = PathBuf::from(appdata).join("Jinx");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join("jinx-cache.json"), json);
    }
}

static CACHE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn update_disk_cache<F: FnOnce(&mut LauncherCache)>(f: F) {
    let lock = CACHE_LOCK.get_or_init(|| Mutex::new(()));
    let _guard = lock.lock().ok();
    let mut cache = load_disk_cache();
    f(&mut cache);
    save_disk_cache(&cache);
}

#[derive(Debug, Default)]
struct WindowGeomTracker {
    normal_width: Option<u32>,
    normal_height: Option<u32>,
    normal_x: Option<i32>,
    normal_y: Option<i32>,
    maximized: bool,
    dirty: bool,
    last_flush: Option<std::time::Instant>,
}

static WIN_GEOM: OnceLock<Mutex<WindowGeomTracker>> = OnceLock::new();
static WIN_RESTORING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn flush_window_geom_to_disk(force: bool) {
    let tracker_lock = WIN_GEOM.get_or_init(|| Mutex::new(WindowGeomTracker::default()));
    let snapshot = {
        let Ok(mut t) = tracker_lock.lock() else {
            return;
        };
        if !force {
            if !t.dirty {
                return;
            }
            if let Some(last) = t.last_flush {
                if last.elapsed() < std::time::Duration::from_millis(600) {
                    return;
                }
            }
        }
        t.dirty = false;
        t.last_flush = Some(std::time::Instant::now());
        (t.normal_width, t.normal_height, t.normal_x, t.normal_y, t.maximized)
    };
    let (w, h, x, y, maximized) = snapshot;
    update_disk_cache(|c| {
        c.window_width = w;
        c.window_height = h;
        c.window_x = x;
        c.window_y = y;
        c.window_maximized = maximized;
    });
}

fn capture_window_geom(win: &tauri::WebviewWindow) {
    if WIN_RESTORING.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if win.is_minimized().unwrap_or(false) {
        return;
    }
    let is_max = win.is_maximized().unwrap_or(false);
    let mut valid_size: Option<(u32, u32)> = None;
    let mut valid_pos: Option<(i32, i32)> = None;
    if !is_max {
        let sf = win.scale_factor().unwrap_or(1.0).max(0.5);
        if let Ok(sz) = win.inner_size() {
            let w = (sz.width as f64 / sf).round() as u32;
            let h = (sz.height as f64 / sf).round() as u32;
            if (960..=7680).contains(&w) && (620..=4320).contains(&h) {
                valid_size = Some((w, h));
            }
        }
        if let Ok(pos) = win.outer_position() {
            if pos.x > -16000 && pos.y > -16000 {
                valid_pos = Some((pos.x, pos.y));
            }
        }
    }
    let tracker_lock = WIN_GEOM.get_or_init(|| Mutex::new(WindowGeomTracker::default()));
    {
        let Ok(mut t) = tracker_lock.lock() else {
            return;
        };
        if !is_max {
            if let Some((w, h)) = valid_size {
                t.normal_width = Some(w);
                t.normal_height = Some(h);
            }
            if let Some((x, y)) = valid_pos {
                t.normal_x = Some(x);
                t.normal_y = Some(y);
            }
        }
        t.maximized = is_max;
        t.dirty = true;
    }
    flush_window_geom_to_disk(false);
}

static HW_CACHE: OnceLock<(String, String)> = OnceLock::new();
static SHA_CACHE: OnceLock<Mutex<Option<(PathBuf, u64, String)>>> = OnceLock::new();

pub(crate) fn cached_hardware_names() -> &'static (String, String) {
    HW_CACHE.get_or_init(|| {
        let native_cpu = live::detect_cpu_name_registry();
        let native_gpu = live::detect_dxgi_gpu().map(|g| g.name.clone());
        if let (Some(c), Some(g)) = (native_cpu.clone(), native_gpu.clone()) {
            return (c, g);
        }
        let disk = load_disk_cache();
        let cpu = native_cpu.or_else(|| (!disk.cpu_name.is_empty()).then_some(disk.cpu_name));
        let gpu = native_gpu.or_else(|| (!disk.gpu_name.is_empty()).then_some(disk.gpu_name));
        if let (Some(c), Some(g)) = (cpu.clone(), gpu.clone()) {
            return (c, g);
        }
        let out = hidden_cmd("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "$c=(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name); $g=(Get-CimInstance Win32_VideoController | Where-Object { $_.Name -match 'NVIDIA|AMD|Radeon|Arc' } | Select-Object -First 1 -ExpandProperty Name); Write-Output ($c.Trim() + '|' + $g.Trim())",
            ])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
            .unwrap_or_default();
        let mut parts = out.splitn(2, '|');
        let cpu_final = cpu.unwrap_or_else(|| {
            parts.next().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Windows x64 CPU").to_owned()
        });
        let gpu_final = gpu.unwrap_or_else(|| {
            parts.next().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Direct3D 12 GPU").to_owned()
        });
        (cpu_final, gpu_final)
    })
}

pub(crate) fn cached_sha256_short(path: &Path, size: u64) -> String {
    let lock = SHA_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = lock.lock() {
        if let Some((ref p, s, ref h)) = *guard {
            if p == path && s == size {
                return h.clone();
            }
        }
    }
    let path_str = path.to_string_lossy();
    let disk = load_disk_cache();
    if disk.runtime_exe_path == path_str
        && disk.runtime_size_bytes == size
        && !disk.runtime_sha256_short.is_empty()
        && disk.runtime_sha256_short != "—"
    {
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((path.to_path_buf(), size, disk.runtime_sha256_short.clone()));
        }
        return disk.runtime_sha256_short;
    }
    let sha = fs::read(path)
        .map(|bytes| {
            let digest = Sha256::digest(&bytes);
            format!("{:x}", digest)[..12].to_uppercase()
        })
        .unwrap_or_else(|_| "—".into());
    if let Ok(mut guard) = lock.lock() {
        *guard = Some((path.to_path_buf(), size, sha.clone()));
    }
    sha
}

fn de_vsync<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(true) => "on".into(),
        serde_json::Value::Bool(false) => "default".into(),
        serde_json::Value::String(s) => s,
        _ => "default".into(),
    })
}

fn de_frame_gen<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(true) => "2x".into(),
        serde_json::Value::Bool(false) => "off".into(),
        serde_json::Value::String(s) => s,
        _ => "off".into(),
    })
}

fn de_rt_ultra<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(true) => "auto".into(),
        serde_json::Value::Bool(false) => "off".into(),
        serde_json::Value::String(s) => s,
        _ => "off".into(),
    })
}

fn de_rt_experimental<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(true) => "on".into(),
        serde_json::Value::Bool(false) => "off".into(),
        serde_json::Value::String(s) => s,
        _ => "off".into(),
    })
}

fn default_engine_mode() -> String {
    "classic".into()
}

fn default_vram_mode() -> String {
    "auto".into()
}

pub fn normalize_vram_mode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "balanced" => "balanced",
        "tight" => "tight",
        "relaxed" => "relaxed",
        _ => "auto",
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RuntimeSettings {
    // Engine Mode (PC / Rig; never overwritten by visual presets)
    #[serde(default = "default_engine_mode")]
    pub engine_mode: String,
    #[serde(default = "default_true")]
    pub native_no_mods: bool,
    // Console Target (Preset-scoped)
    pub console_target: String,
    // Startup, Movies & DLC
    pub skip_to_iis: bool,
    pub movies: String,
    pub dlc_ultimate_edition: bool,
    pub dlc_vice_city_pack: bool,
    pub owned_addons: String,
    pub screen_overlay: bool,
    pub vise: bool,
    pub keep_awake: bool,
    pub first_person: bool,
    pub first_person_fov: String,
    // Display & Upscaling
    pub resolution: String,
    pub monitor: String,
    pub display_mode: String,
    pub fps_cap: String,
    #[serde(deserialize_with = "de_vsync")]
    pub vsync: String,
    pub no_tearing: String,
    pub background_fps: String,
    pub borderless: bool,
    pub no_letterbox: bool,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub upscaler_sharpening: String,
    pub sharpen_mode: String,
    pub texture_bias: String,
    pub mip_bias: String,
    pub dlss_preset: String,
    pub rr_mode: String,
    pub rr_preset: String,
    pub rr_rt_blend: String,
    pub dlss_rr_mask: String,
    pub rr_sanitize_color: bool,
    pub beer_rr: String,
    pub sun_rr: bool,
    pub streamline: bool,
    #[serde(deserialize_with = "de_frame_gen")]
    pub frame_gen: String,
    pub frame_generator: String,
    pub fg_camera: String,
    pub fg_hudless: String,
    pub fg_target: String,
    pub fg_min_fps: String,
    pub movie_gate: bool,
    pub pause_idle_secs: String,
    pub pause_idle_fps: String,
    pub mfg_unlocker: bool,
    pub reflex: String,
    pub frame_warp: bool,
    pub frame_warp_backend: String,
    pub frame_warp_max_deg: f32,
    pub reflex2: String,
    pub hdr: bool,
    pub hdr_auto: bool,
    pub hdr_paper_white: u32,
    pub hdr_max_nits: String,
    pub hdr_tonemap: String,
    pub hdr_brightness: f32,
    // RT & Visuals
    #[serde(deserialize_with = "de_rt_ultra")]
    pub rt_ultra: String,
    #[serde(deserialize_with = "de_rt_experimental")]
    pub rt_experimental: String,
    pub rt_gi_ultra: bool,
    pub sun_shadows_above_medium: bool,
    pub rt_probes: u32,
    pub view_distance: f32,
    pub aniso_16: bool,
    pub aniso_level: String,
    pub hair_shadows: bool,
    pub water_disturber_order: bool,
    pub vrs_mode: String,
    pub ui_half: String,
    pub weather_fix: bool,
    pub weather_mode: String,
    pub weather_variance: String,
    pub rain_fix: bool,
    pub depth_of_field: bool,
    pub dark_edges: bool,
    pub aim_vignette: bool,
    // Input, Audio & DualSense
    pub prompts: String,
    pub mixed_input: bool,
    pub ds_touchpad_map: bool,
    pub darner_mouse: bool,
    pub mouse_confine: bool,
    pub ds_triggers: bool,
    pub ds_haptics: bool,
    pub ds_haptics_gain: u32,
    pub ds_lightbar: String,
    pub ds_trigger_strength: String,
    pub ds_trigger_rumble: String,
    pub ds_ps5_feel: String,
    pub audio_buffer: String,
    pub audio_priority: bool,
    pub audio_reverb: bool,
    pub stereo_audio: bool,
    // Performance, Shader Compile, Budgets & Env
    pub compile_threads: String,
    pub cpu_cores: String,
    pub pipeline_wait: String,
    pub card_awake: String,
    pub dstorage_low_io_prio: bool,
    pub tight_copies: bool,
    pub vram_limit: String,
    #[serde(default = "default_vram_mode")]
    pub vram_mode: String,
    pub nvapi_cvv: bool,
    pub gpu_debug: bool,
    pub stream_budget_mb: Option<u32>,
    pub card_budget_mb: Option<u32>,
    pub extra_env: BTreeMap<String, String>,
    #[serde(default)]
    pub disabled_extra_env: BTreeMap<String, String>,
}

impl Default for RuntimeSettings {
    fn default() -> Self {
        Self {
            engine_mode: default_engine_mode(),
            native_no_mods: true,
            console_target: "series-x".into(),
            skip_to_iis: true,
            movies: "intro".into(),
            dlc_ultimate_edition: false,
            dlc_vice_city_pack: false,
            owned_addons: String::new(),
            screen_overlay: true,
            vise: true,
            keep_awake: true,
            first_person: false,
            first_person_fov: "default".into(),
            resolution: "default".into(),
            monitor: "primary".into(),
            display_mode: "borderless".into(),
            fps_cap: "menu".into(),
            vsync: "default".into(),
            no_tearing: "default".into(),
            background_fps: "default".into(),
            borderless: true,
            no_letterbox: false,
            upscaler: "default".into(),
            upscaler_mode: "default".into(),
            upscaler_sharpening: "default".into(),
            sharpen_mode: "cas".into(),
            texture_bias: "auto".into(),
            mip_bias: "off".into(),
            dlss_preset: "default".into(),
            rr_mode: "default".into(),
            rr_preset: "default".into(),
            rr_rt_blend: "auto".into(),
            dlss_rr_mask: "bias".into(),
            rr_sanitize_color: true,
            beer_rr: "off".into(),
            sun_rr: true,
            streamline: true,
            frame_gen: "off".into(),
            frame_generator: "default".into(),
            fg_camera: "projection".into(),
            fg_hudless: "auto".into(),
            fg_target: "off".into(),
            fg_min_fps: "off".into(),
            movie_gate: false,
            pause_idle_secs: "off".into(),
            pause_idle_fps: "5".into(),
            mfg_unlocker: false,
            reflex: "default".into(),
            frame_warp: false,
            frame_warp_backend: "auto".into(),
            frame_warp_max_deg: 1.9,
            reflex2: "off".into(),
            hdr: false,
            hdr_auto: true,
            hdr_paper_white: 150,
            hdr_max_nits: "display".into(),
            hdr_tonemap: "renodrt".into(),
            hdr_brightness: 1.0,
            rt_ultra: "off".into(),
            rt_experimental: "off".into(),
            rt_gi_ultra: false,
            sun_shadows_above_medium: false,
            rt_probes: 32,
            view_distance: 1.0,
            aniso_16: true,
            aniso_level: "default".into(),
            hair_shadows: true,
            water_disturber_order: true,
            vrs_mode: "safe".into(),
            ui_half: "default".into(),
            weather_fix: true,
            weather_mode: "fix".into(),
            weather_variance: "high".into(),
            rain_fix: true,
            depth_of_field: true,
            dark_edges: true,
            aim_vignette: true,
            prompts: "auto".into(),
            mixed_input: true,
            ds_touchpad_map: true,
            darner_mouse: false,
            mouse_confine: true,
            ds_triggers: true,
            ds_haptics: true,
            ds_haptics_gain: 20,
            ds_lightbar: "game".into(),
            ds_trigger_strength: "strong".into(),
            ds_trigger_rumble: "vibration".into(),
            ds_ps5_feel: "auto".into(),
            audio_buffer: "default".into(),
            audio_priority: true,
            audio_reverb: true,
            stereo_audio: false,
            compile_threads: "default".into(),
            cpu_cores: "fast".into(),
            pipeline_wait: "full".into(),
            card_awake: "default".into(),
            dstorage_low_io_prio: false,
            tight_copies: false,
            vram_limit: "menu".into(),
            vram_mode: default_vram_mode(),
            nvapi_cvv: false,
            gpu_debug: false,
            stream_budget_mb: None,
            card_budget_mb: None,
            extra_env: BTreeMap::new(),
            disabled_extra_env: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PresetVisualPayload {
    pub console_target: String,
    pub rt_ultra: String,
    pub rt_experimental: String,
    pub rt_gi_ultra: bool,
    pub sun_shadows_above_medium: bool,
    pub rt_probes: u32,
    pub view_distance: f32,
    pub aniso_16: bool,
    pub aniso_level: String,
    pub hair_shadows: bool,
    pub water_disturber_order: bool,
    pub weather_fix: bool,
    pub depth_of_field: bool,
    pub dark_edges: bool,
    pub rr_rt_blend: String,
    pub game_settings: BTreeMap<String, String>,
}

impl Default for PresetVisualPayload {
    fn default() -> Self {
        Self {
            console_target: "series-x".into(),
            rt_ultra: "off".into(),
            rt_experimental: "off".into(),
            rt_gi_ultra: false,
            sun_shadows_above_medium: false,
            rt_probes: 32,
            view_distance: 1.0,
            aniso_16: true,
            aniso_level: "default".into(),
            hair_shadows: true,
            water_disturber_order: true,
            weather_fix: true,
            depth_of_field: true,
            dark_edges: true,
            rr_rt_blend: "auto".into(),
            game_settings: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserPreset {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub summary: String,
    pub vram: String,
    pub visuals: PresetVisualPayload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<RuntimeSettings>,
}

impl Default for UserPreset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: "Custom Preset".into(),
            tag: "USER".into(),
            summary: "Custom visual & console preset.".into(),
            vram: "Custom".into(),
            visuals: PresetVisualPayload::default(),
            active_profile: None,
            settings: None,
        }
    }
}

fn default_ui_theme() -> String {
    "obsidian-ice".into()
}

pub fn normalize_ui_theme(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "vice-crimson" => "vice-crimson",
        "tactical-amber" => "tactical-amber",
        _ => "obsidian-ice",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JinxConfig {
    pub game_dir: String,
    pub runtime_dir: String,
    pub active_profile: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_base_profile: Option<String>,
    pub auto_exit_on_launch: bool,
    pub hero_image_path: String,
    #[serde(default = "default_ui_theme")]
    pub ui_theme: String,
    pub settings: RuntimeSettings,
    pub user_presets: Vec<UserPreset>,
    pub preset_overrides: BTreeMap<String, PresetVisualPayload>,
    pub preset_order: Vec<String>,
    pub preset_renames: BTreeMap<String, String>,
}

impl Default for JinxConfig {
    fn default() -> Self {
        Self {
            game_dir: detect_default_game_dir().unwrap_or_default(),
            runtime_dir: detect_default_runtime_dir().unwrap_or_default(),
            active_profile: "series-x".into(),
            custom_base_profile: None,
            auto_exit_on_launch: true,
            hero_image_path: String::new(),
            ui_theme: default_ui_theme(),
            settings: RuntimeSettings::default(),
            user_presets: Vec::new(),
            preset_overrides: BTreeMap::new(),
            preset_order: Vec::new(),
            preset_renames: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SystemStatus {
    game_ready: bool,
    runtime_ready: bool,
    runtime_exe_name: String,
    runtime_size_bytes: u64,
    runtime_sha256_short: String,
    cache_size_mb: f64,
    config_path: String,
    cpu_name: String,
    gpu_name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetrySample {
    index: usize,
    fps: f64,
    gap_ms: f64,
    submit_span_ms: Option<f64>,
    max_submit_ms: Option<f64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct TelemetrySummary {
    found: bool,
    log_path: String,
    fps_estimate: Option<f64>,
    gap_ms: Option<f64>,
    submit_span_ms: Option<f64>,
    max_submit_ms: Option<f64>,
    vram_text: Option<String>,
    samples: Vec<TelemetrySample>,
    tail_lines: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ModEntry {
    name: String,
    enabled: bool,
    size_kb: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackup {
    pub name: String,
    pub created: String,
    pub size_mb: f64,
}

fn config_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("jinx.json");
            if local.exists() {
                return local;
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("Jinx").join("jinx.json");
    }
    PathBuf::from("jinx.json")
}

fn detect_default_runtime_dir() -> Option<String> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if dir.join("bin").join("jinx.exe").is_file() || dir.join("bin").join("larp.exe").is_file() {
        return Some(dir.to_string_lossy().into_owned());
    }
    None
}

fn detect_default_game_dir() -> Option<String> {
    let hint = std::env::current_exe().ok()?.parent()?.join("game-dir.txt");
    if let Ok(text) = fs::read_to_string(&hint) {
        let trimmed = text.trim_start_matches('\u{feff}').trim();
        if !trimmed.is_empty() && Path::new(trimmed).join("game_scarlett_master.exe").is_file() {
            return Some(trimmed.to_owned());
        }
    }
    None
}

fn resolve_game_exe(cfg: &JinxConfig) -> Option<PathBuf> {
    if cfg.game_dir.trim().is_empty() {
        return None;
    }
    let p = Path::new(&cfg.game_dir).join("game_scarlett_master.exe");
    p.is_file().then_some(p)
}

pub(crate) fn resolve_runtime_exe(cfg: &JinxConfig) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if !cfg.runtime_dir.trim().is_empty() {
        let root = Path::new(&cfg.runtime_dir);
        candidates.push(root.join("bin").join("jinx.exe"));
        candidates.push(root.join("bin").join("larp.exe"));
        candidates.push(root.join("jinx.exe"));
        candidates.push(root.join("larp.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn dir_size_bytes(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size_bytes(&p);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

pub(crate) fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    for entry in fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let to = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to).map_err(|e| format!("copy {}: {e}", to.display()))?;
        }
    }
    Ok(())
}

#[tauri::command]
fn load_config() -> JinxConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<JinxConfig>(&raw) {
            if cfg.game_dir.trim().is_empty() {
                if let Some(d) = detect_default_game_dir() {
                    cfg.game_dir = d;
                }
            }
            if cfg.runtime_dir.trim().is_empty() {
                if let Some(d) = detect_default_runtime_dir() {
                    cfg.runtime_dir = d;
                }
            }
            return cfg;
        }
    }
    let cfg = JinxConfig::default();
    let _ = save_config(cfg.clone());
    cfg
}

/// Collects all F10-live `[picture]` and unified `[jinx]` INI pairs from `JinxConfig`
/// so both `save_config` (Apply) and `launch_game` (Play) keep `data\*\settings.ini`
/// strictly in sync with `jinx.json`.
fn collect_f10_ini_updates(cfg: &JinxConfig) -> Vec<(&'static str, &'static str, String)> {
    let s = &cfg.settings;
    let console_arg = match s.console_target.as_str() {
        "series-s" | "s" => "series-s",
        _ => "series-x",
    };
    let mut f10_ini: Vec<(&'static str, &'static str, String)> = Vec::new();
    f10_ini.push((
        "picture",
        "first_person",
        if s.first_person { "on".into() } else { "off".into() },
    ));
    if !s.first_person_fov.is_empty() {
        f10_ini.push(("picture", "first_person_fov", s.first_person_fov.clone()));
    }
    if s.resolution == "monitor" {
        if let Some(native_res) = features::resolve_monitor_resolution(&s.monitor) {
            f10_ini.push(("picture", "resolution", native_res));
        }
    } else if !s.resolution.is_empty() {
        f10_ini.push(("picture", "resolution", s.resolution.clone()));
    }
    if s.fps_cap == "menu" {
        f10_ini.push(("picture", "frame_rate", "default".into()));
    } else if !s.fps_cap.is_empty() {
        let val = if s.fps_cap == "0" { "unlimited" } else { s.fps_cap.as_str() };
        f10_ini.push(("picture", "frame_rate", val.to_owned()));
    }

    let upscaler_lc = s.upscaler.to_ascii_lowercase();
    if !upscaler_lc.is_empty() {
        let mapped = if upscaler_lc == "native" { "off" } else { upscaler_lc.as_str() };
        f10_ini.push(("picture", "upscaler", mapped.to_owned()));
    }
    if !s.upscaler_mode.is_empty() {
        f10_ini.push(("picture", "upscaler_mode", s.upscaler_mode.clone()));
    }
    if !s.upscaler_sharpening.is_empty() {
        f10_ini.push(("picture", "upscaler_sharpening", s.upscaler_sharpening.clone()));
    }
    if !s.sharpen_mode.is_empty() {
        f10_ini.push(("picture", "sharpen_mode", s.sharpen_mode.to_ascii_lowercase()));
    }
    if !s.texture_bias.is_empty() {
        f10_ini.push(("picture", "texture_bias", s.texture_bias.clone()));
    }
    if !s.dlss_preset.is_empty() {
        f10_ini.push(("picture", "dlss_preset", s.dlss_preset.to_ascii_lowercase()));
    }
    if upscaler_lc == "dlss-rr" {
        f10_ini.push(("picture", "rr_mode", s.rr_mode.clone()));
        f10_ini.push(("picture", "rr_preset", s.rr_preset.to_ascii_lowercase()));
    }
    if !s.frame_gen.is_empty() {
        f10_ini.push(("picture", "frame_generation", s.frame_gen.clone()));
    }

    let warp_active = s.frame_warp || (s.reflex2 != "off" && !s.reflex2.is_empty());
    let fg_gen_lc = s.frame_generator.to_ascii_lowercase();
    if !s.frame_generator.is_empty() {
        let fg = if warp_active && matches!(fg_gen_lc.as_str(), "skodar" | "xess") {
            "dlss"
        } else {
            s.frame_generator.as_str()
        };
        f10_ini.push(("picture", "frame_generator", fg.to_owned()));
    }
    if !s.reflex.is_empty() {
        f10_ini.push(("picture", "reflex", s.reflex.clone()));
    }
    if s.hdr && !s.hdr_tonemap.is_empty() {
        f10_ini.push(("picture", "hdr_tonemap", s.hdr_tonemap.clone()));
    }
    if s.hdr {
        f10_ini.push(("picture", "hdr_brightness", format!("{:.2}", s.hdr_brightness.clamp(0.5, 2.0))));
    }
    f10_ini.push(("picture", "vignette", if s.dark_edges { "on".into() } else { "off".into() }));
    f10_ini.push(("picture", "rain_fix", if s.rain_fix { "on".into() } else { "off".into() }));
    if s.vram_limit == "menu" {
        f10_ini.push(("picture", "vram_limit", "default".into()));
    } else if !s.vram_limit.is_empty() {
        let vl = if s.vram_limit == "off" || s.vram_limit == "default" || s.vram_limit.ends_with('%') {
            s.vram_limit.clone()
        } else {
            format!("{}%", s.vram_limit)
        };
        f10_ini.push(("picture", "vram_limit", vl));
    }
    f10_ini.push((
        "picture",
        "nvapi_cvv",
        if s.nvapi_cvv { "on".into() } else { "off".into() },
    ));

    // Unified [jinx] section keys so F10 overlay and launcher share one source of truth.
    let use_streamline =
        !warp_active && s.streamline && matches!(fg_gen_lc.as_str(), "" | "default" | "dlss");
    f10_ini.push((
        "jinx",
        "fg_backend",
        if use_streamline { "streamline".into() } else { "native".into() },
    ));
    f10_ini.push(("jinx", "fg_camera", s.fg_camera.clone()));
    f10_ini.push(("jinx", "fg_hudless", s.fg_hudless.clone()));
    f10_ini.push(("jinx", "dlss_rr_mask", s.dlss_rr_mask.clone()));
    f10_ini.push(("jinx", "rr_sanitize_color", if s.rr_sanitize_color { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "beer_rr", s.beer_rr.clone()));
    f10_ini.push(("jinx", "sun_rr", if s.sun_rr { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "fg_target", s.fg_target.clone()));
    f10_ini.push(("jinx", "fg_min_fps", s.fg_min_fps.clone()));
    f10_ini.push(("jinx", "frame_warp", if warp_active { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "hdr", if s.hdr { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "hdr_paper_white", s.hdr_paper_white.to_string()));
    f10_ini.push(("jinx", "hdr_max_nits", s.hdr_max_nits.clone()));
    f10_ini.push(("jinx", "rt_ultra", s.rt_ultra.clone()));
    f10_ini.push(("jinx", "rt_experimental", s.rt_experimental.clone()));
    f10_ini.push(("jinx", "rt_gi_ultra", if s.rt_gi_ultra { "1".into() } else { "0".into() }));
    f10_ini.push((
        "jinx",
        "sun_shadows_above_medium",
        if s.sun_shadows_above_medium { "1".into() } else { "0".into() },
    ));
    f10_ini.push(("jinx", "rt_probes", s.rt_probes.to_string()));
    f10_ini.push(("jinx", "aniso_16", if s.aniso_16 { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "hair_shadows", if s.hair_shadows { "1".into() } else { "0".into() }));
    f10_ini.push((
        "jinx",
        "water_disturber_order",
        if s.water_disturber_order { "1".into() } else { "0".into() },
    ));
    let vrs_norm = match s.vrs_mode.trim().to_ascii_lowercase().as_str() {
        "off" | "0" | "false" | "no" => "off",
        "2x1" | "steady" => "2x1",
        "full" | "raw" | "all" => "full",
        _ => "safe",
    };
    f10_ini.push(("jinx", "vrs_mode", vrs_norm.to_owned()));
    f10_ini.push(("jinx", "vram_mode", normalize_vram_mode(&s.vram_mode).to_owned()));
    f10_ini.push((
        "untested",
        "vrs_enabled",
        if vrs_norm == "off" { "off".into() } else { "on".into() },
    ));
    if matches!(s.ui_half.as_str(), "on" | "off" | "1" | "0") {
        let on = matches!(s.ui_half.as_str(), "on" | "1");
        f10_ini.push(("jinx", "ui_half", if on { "1".into() } else { "0".into() }));
    }
    f10_ini.push(("jinx", "weather_fix", if s.weather_fix { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "weather_mode", s.weather_mode.clone()));
    f10_ini.push(("jinx", "weather_variance", s.weather_variance.clone()));
    f10_ini.push(("jinx", "mixed_input", if s.mixed_input { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "ds_touchpad_map", if s.ds_touchpad_map { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "no_letterbox", if s.no_letterbox { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "aim_vignette", if s.aim_vignette { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "ds_ps5_feel", s.ds_ps5_feel.clone()));
    f10_ini.push(("jinx", "crash_dred", if s.gpu_debug { "1".into() } else { "0".into() }));
    f10_ini.push(("jinx", "ui_theme", normalize_ui_theme(&cfg.ui_theme).to_owned()));
    f10_ini.push(("jinx", "console", console_arg.to_owned()));
    let engine_arg = if s.engine_mode.trim().eq_ignore_ascii_case("native") {
        "native"
    } else {
        "classic"
    };
    f10_ini.push(("jinx", "engine", engine_arg.to_owned()));
    f10_ini
}

#[tauri::command]
fn save_config(cfg: JinxConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
        }
    }
    let json = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("write {}: {e}", path.display()))?;
    // Persist F10-live and [jinx] settings to data\*\settings.ini immediately on Apply
    // so quitting without clicking Play never reverts them on next startup or focus sync.
    if !cfg.runtime_dir.trim().is_empty() {
        let updates = collect_f10_ini_updates(&cfg);
        features::sync_launch_settings_to_ini(&cfg.runtime_dir, &updates);
        live::sync_user_presets_to_data(&cfg);
    }
    Ok(())
}

#[tauri::command]
fn get_quick_status(cfg: JinxConfig) -> SystemStatus {
    let game_ready = resolve_game_exe(&cfg).is_some();
    let runtime_exe = resolve_runtime_exe(&cfg);
    let runtime_ready = runtime_exe.is_some();
    let disk = load_disk_cache();

    let (runtime_exe_name, runtime_size_bytes, runtime_sha256_short) =
        if let Some(ref exe) = runtime_exe {
            let name = exe
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("jinx.exe")
                .to_owned();
            let size = fs::metadata(exe).map(|m| m.len()).unwrap_or(0);
            let sha = if disk.runtime_exe_path == exe.to_string_lossy()
                && disk.runtime_size_bytes == size
                && !disk.runtime_sha256_short.is_empty()
            {
                disk.runtime_sha256_short.clone()
            } else {
                "…".into()
            };
            (name, size, sha)
        } else {
            ("Not found".into(), 0, "—".into())
        };

    let (cpu_name, gpu_name) = HW_CACHE.get().cloned().unwrap_or_else(|| {
        if !disk.cpu_name.is_empty() && !disk.gpu_name.is_empty() {
            (disk.cpu_name.clone(), disk.gpu_name.clone())
        } else {
            ("Detecting CPU...".into(), "Detecting GPU...".into())
        }
    });

    SystemStatus {
        game_ready,
        runtime_ready,
        runtime_exe_name,
        runtime_size_bytes,
        runtime_sha256_short,
        cache_size_mb: disk.cache_size_mb,
        config_path: config_path().to_string_lossy().into_owned(),
        cpu_name,
        gpu_name,
    }
}

#[tauri::command]
async fn get_status(cfg: JinxConfig) -> SystemStatus {
    tauri::async_runtime::spawn_blocking(move || {
        let game_ready = resolve_game_exe(&cfg).is_some();
        let runtime_exe = resolve_runtime_exe(&cfg);
        let runtime_ready = runtime_exe.is_some();

        let (runtime_exe_name, runtime_size_bytes, runtime_sha256_short) =
            if let Some(ref exe) = runtime_exe {
                let name = exe
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("jinx.exe")
                    .to_owned();
                let size = fs::metadata(exe).map(|m| m.len()).unwrap_or(0);
                let sha = cached_sha256_short(exe, size);
                (name, size, sha)
            } else {
                ("Not found".into(), 0, "—".into())
            };

        let cache_dir = Path::new(&cfg.runtime_dir).join("cache");
        let cache_size_mb = if cache_dir.is_dir() {
            dir_size_bytes(&cache_dir) as f64 / (1024.0 * 1024.0)
        } else {
            0.0
        };

        let (cpu_name, gpu_name) = cached_hardware_names().clone();

        // Persist fast-startup cache beside jinx-launcher.exe (preserving window geometry)
        update_disk_cache(|c| {
            c.cpu_name = cpu_name.clone();
            c.gpu_name = gpu_name.clone();
            c.runtime_exe_path = runtime_exe
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            c.runtime_size_bytes = runtime_size_bytes;
            c.runtime_sha256_short = runtime_sha256_short.clone();
            c.cache_size_mb = cache_size_mb;
        });

        SystemStatus {
            game_ready,
            runtime_ready,
            runtime_exe_name,
            runtime_size_bytes,
            runtime_sha256_short,
            cache_size_mb,
            config_path: config_path().to_string_lossy().into_owned(),
            cpu_name,
            gpu_name,
        }
    })
    .await
    .unwrap_or(SystemStatus {
        game_ready: false,
        runtime_ready: false,
        runtime_exe_name: "Error".into(),
        runtime_size_bytes: 0,
        runtime_sha256_short: "—".into(),
        cache_size_mb: 0.0,
        config_path: config_path().to_string_lossy().into_owned(),
        cpu_name: "Windows x64 CPU".into(),
        gpu_name: "Direct3D 12 GPU".into(),
    })
}

#[tauri::command]
fn pick_folder(title: String) -> Option<String> {
    rfd::FileDialog::new()
        .set_title(&title)
        .pick_folder()
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn pick_hero_image() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Choose Hero Wallpaper (PNG / JPG / WebP)")
        .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

pub(crate) fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 63) as usize] as char);
        out.push(TABLE[((triple >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

#[tauri::command]
fn read_hero_data_url(path: String) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    let p = Path::new(&path);
    let bytes = fs::read(p).ok()?;
    if bytes.len() > 15 * 1024 * 1024 {
        return None;
    }
    let mime = match p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", encode_base64(&bytes)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchEnvEntry {
    pub key: String,
    pub value: String,
    pub layer: String, // "core" | "setting" | "custom"
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchIniEntry {
    pub section: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub runtime_exe: String,
    pub working_dir: String,
    pub args: Vec<String>,
    pub env: Vec<LaunchEnvEntry>,
    pub ini_updates: Vec<LaunchIniEntry>,
    pub powershell_snippet: String,
    pub safe_mode: bool,
}

fn apply_safe_mode_overrides(cfg: &mut JinxConfig) {
    cfg.settings.rt_ultra = "off".into();
    cfg.settings.rt_experimental = "off".into();
    cfg.settings.rt_gi_ultra = false;
    cfg.settings.frame_gen = "off".into();
    cfg.settings.frame_warp = false;
    cfg.settings.vise = false;
    cfg.settings.gpu_debug = true;
    let base_mb = cfg.settings.card_budget_mb.unwrap_or_else(|| {
        live::detect_dxgi_gpu()
            .map(|g| (g.dedicated_vram_mb as u32).saturating_mul(84) / 100)
            .filter(|&v| v > 1536)
            .unwrap_or(5120)
    });
    cfg.settings.card_budget_mb = Some(base_mb.saturating_sub(512).max(2048));
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn build_native_launch_plan(cfg: &JinxConfig, safe_mode: bool, require_paths: bool) -> Result<LaunchPlan, String> {
    let runtime_root = if cfg.runtime_dir.trim().is_empty() {
        PathBuf::from(".")
    } else {
        PathBuf::from(&cfg.runtime_dir)
    };
    let native_dir = runtime_root.join("native");
    let runtime_exe = native_dir.join("jinx.exe");

    if require_paths {
        let mut missing = Vec::new();
        if !runtime_exe.is_file() {
            missing.push("jinx.exe");
        }
        if !native_dir.join("jinx_native.dll").is_file() {
            missing.push("jinx_native.dll");
        }
        if !native_engine::has_hustler2_magic(&native_dir.join("render.pack")) {
            missing.push("render.pack");
        }
        if !missing.is_empty() {
            return Err(format!(
                "Native runtime is not ready (missing {}). Click Build Native Pack first.",
                missing.join(", ")
            ));
        }
        if resolve_game_exe(cfg).is_none() {
            return Err("game_scarlett_master.exe not found in Game Directory.".to_owned());
        }
    }

    let console_arg = match cfg.settings.console_target.as_str() {
        "series-s" | "s" => "series-s",
        _ => "series-x",
    };

    let mut env_map: Vec<LaunchEnvEntry> = Vec::new();
    let mut set_env = |key: &str, value: String, layer: &str| {
        if let Some(pos) = env_map.iter().position(|e| e.key.eq_ignore_ascii_case(key)) {
            env_map[pos] = LaunchEnvEntry {
                key: key.to_owned(),
                value,
                layer: layer.to_owned(),
            };
        } else {
            env_map.push(LaunchEnvEntry {
                key: key.to_owned(),
                value,
                layer: layer.to_owned(),
            });
        }
    };

    if !cfg.game_dir.trim().is_empty() {
        set_env("JINX_NATIVE_GAME_DIR", cfg.game_dir.clone(), "core");
        set_env("DARNER_GAME_DIR", cfg.game_dir.clone(), "core");
    }

    let data_dir = runtime_root.join("data").to_string_lossy().into_owned();
    let cache_dir = runtime_root.join("cache").to_string_lossy().into_owned();
    let log_path = runtime_root.join("logs").join("native.log").to_string_lossy().into_owned();

    set_env("JINX_NATIVE_DATA_DIR", data_dir.clone(), "core");
    set_env("DARNER_DATA_DIR", data_dir, "core");
    set_env("JINX_NATIVE_CACHE_DIR", cache_dir.clone(), "core");
    set_env("DARNER_CACHE_DIR", cache_dir, "core");
    set_env("JINX_NATIVE_LOG_FILE", log_path.clone(), "core");
    set_env("DARNER_LOG_FILE", log_path, "core");

    set_env("JINX_NATIVE_CONSOLE", console_arg.to_owned(), "setting");
    set_env("DARNER_CONSOLE", console_arg.to_owned(), "setting");

    let vrs_val = cfg.settings.vrs_mode.trim();
    if !vrs_val.is_empty() {
        set_env("JINX_NATIVE_VRS", vrs_val.to_owned(), "setting");
    }
    set_env(
        "JINX_NATIVE_VRAM_MODE",
        normalize_vram_mode(&cfg.settings.vram_mode).to_owned(),
        "setting",
    );
    let theme_val = normalize_ui_theme(&cfg.ui_theme);
    set_env("JINX_NATIVE_UI_THEME", theme_val.to_owned(), "setting");

    if safe_mode || cfg.settings.native_no_mods {
        set_env("JINX_NATIVE_NO_MODS", "1".into(), "setting");
        set_env("DARNER_NO_MODS", "1".into(), "setting");
    }

    for (k, v) in &cfg.settings.extra_env {
        if !k.trim().is_empty() {
            set_env(k.trim(), v.trim().to_owned(), "custom");
        }
    }

    let ini_updates: Vec<LaunchIniEntry> = collect_f10_ini_updates(cfg)
        .into_iter()
        .map(|(sec, key, value)| LaunchIniEntry {
            section: sec.to_owned(),
            key: key.to_owned(),
            value,
        })
        .collect();

    let working_dir = native_dir.to_string_lossy().into_owned();
    let runtime_exe_str = runtime_exe.to_string_lossy().into_owned();
    let mut ps_lines: Vec<String> = Vec::with_capacity(env_map.len() + 2);
    if !working_dir.is_empty() {
        ps_lines.push(format!("Set-Location -LiteralPath {}", ps_quote(&working_dir)));
    }
    for e in &env_map {
        ps_lines.push(format!("$env:{} = {}", e.key, ps_quote(&e.value)));
    }
    ps_lines.push(format!("& {}", ps_quote(&runtime_exe_str)));

    Ok(LaunchPlan {
        runtime_exe: runtime_exe_str,
        working_dir,
        args: Vec::new(),
        env: env_map,
        ini_updates,
        powershell_snippet: ps_lines.join("\n"),
        safe_mode,
    })
}

fn build_launch_plan(cfg: &JinxConfig, safe_mode: bool, require_paths: bool) -> Result<LaunchPlan, String> {
    if cfg.settings.engine_mode.trim().eq_ignore_ascii_case("native") {
        return build_native_launch_plan(cfg, safe_mode, require_paths);
    }

    let runtime_exe = match resolve_runtime_exe(cfg) {
        Some(p) => p,
        None if require_paths => {
            return Err("Runtime executable (jinx.exe / larp.exe) not found.".to_owned());
        }
        None => {
            let root = if cfg.runtime_dir.trim().is_empty() {
                PathBuf::from(".")
            } else {
                PathBuf::from(&cfg.runtime_dir)
            };
            root.join("bin").join("jinx.exe")
        }
    };
    let game_exe = match resolve_game_exe(cfg) {
        Some(p) => p,
        None if require_paths => {
            return Err("game_scarlett_master.exe not found in Game Directory.".to_owned());
        }
        None => {
            let root = if cfg.game_dir.trim().is_empty() {
                PathBuf::from("<game_dir>")
            } else {
                PathBuf::from(&cfg.game_dir)
            };
            root.join("game_scarlett_master.exe")
        }
    };

    let console_arg = match cfg.settings.console_target.as_str() {
        "series-s" | "s" => "series-s",
        _ => "series-x",
    };

    let mut args: Vec<String> = vec![
        "run".into(),
        "--execute".into(),
        "--console".into(),
        console_arg.into(),
    ];
    if let Some(mb) = cfg.settings.stream_budget_mb {
        args.push("--stream-budget".into());
        args.push(mb.to_string());
    }
    if let Some(mb) = cfg.settings.card_budget_mb {
        args.push("--card-budget".into());
        args.push(mb.to_string());
    }
    args.push(game_exe.to_string_lossy().into_owned());
    if cfg.settings.skip_to_iis {
        args.push("--".into());
        args.push("-skipToIIS".into());
    }

    let mut env_map: Vec<LaunchEnvEntry> = Vec::new();
    let mut set_env = |key: &str, value: String, layer: &str| {
        if let Some(pos) = env_map.iter().position(|e| e.key.eq_ignore_ascii_case(key)) {
            env_map[pos] = LaunchEnvEntry {
                key: key.to_owned(),
                value,
                layer: layer.to_owned(),
            };
        } else {
            env_map.push(LaunchEnvEntry {
                key: key.to_owned(),
                value,
                layer: layer.to_owned(),
            });
        }
    };

    let working_dir = if let Some(bin_dir) = runtime_exe.parent() {
        let root_dir = bin_dir.parent().unwrap_or(bin_dir);
        for (key, sub) in [
            ("LARP_DLSS_PATH", "dlss"),
            ("LARP_FSR_PATH", "fsr"),
            ("LARP_SHADER_REPLACE", "shader-replace"),
            ("LARP_STREAMLINE_DIR", "streamline"),
            ("LARP_XESS_PATH", "xess"),
        ] {
            let d = bin_dir.join(sub);
            if d.is_dir() {
                set_env(key, d.to_string_lossy().into_owned(), "core");
            }
        }
        set_env("LARP_SDL_PATH", bin_dir.to_string_lossy().into_owned(), "core");
        let tune = bin_dir.join("shader_tune_table.json");
        if tune.is_file() {
            set_env("LARP_SHADER_TUNE_JSON", tune.to_string_lossy().into_owned(), "core");
        }
        set_env("LARP_DATA_DIR", root_dir.join("data").to_string_lossy().into_owned(), "core");
        set_env("LARP_CACHE_DIR", root_dir.join("cache").to_string_lossy().into_owned(), "core");
        set_env("LARP_SCREENSHOTS", root_dir.join("screenshots").to_string_lossy().into_owned(), "core");
        if cfg.settings.hdr {
            set_env("LARP_HDR_SHOTS", root_dir.join("hdrcalibration").to_string_lossy().into_owned(), "core");
        }
        root_dir.to_string_lossy().into_owned()
    } else {
        cfg.runtime_dir.clone()
    };

    if !cfg.game_dir.trim().is_empty() {
        set_env("LARP_GAME_DIR", cfg.game_dir.clone(), "core");
    }

    for (k, v) in [
        ("LARP_DXCACHE_WS_TRIM", "once"),
        ("LARP_DXCACHE_MAX_AGE_S", "95"),
        ("LARP_REPLACE_SIG_GUARD", "1"),
        ("LARP_CS_S23_SINGLE_BANK", "1"),
        ("LARP_CS_SINGLE_ROOT", "1"),
        ("LARP_PROMO_FAST_USE_AT", "1"),
        ("LARP_DESC_READ_YIELD", "1"),
        ("LARP_TTAS_SPIN_CAP", "1024"),
        ("LARP_FLM3", "1"),
        ("LARP_SHADER_D2", "1"),
        ("LARP_W32_PRESSURE_HOIST", "1"),
        ("LARP_SWAPCHAIN_BUFFERS", "3"),
        ("LARP_HELD_LATELY_64", "1"),
        ("LARP_SINGLE_READ_STAND", "1"),
        ("LARP_XMA_SIMD", "1"),
    ] {
        set_env(k, v.to_owned(), "core");
    }

    let s = &cfg.settings;

    // Startup movies & Bink skip
    match s.movies.as_str() {
        "intro" => set_env("LARP_SKIP_INTRO", "1".into(), "setting"),
        "once" => set_env("LARP_SKIP_BINK", "1".into(), "setting"),
        "all" => set_env("LARP_SKIP_BINK", "all".into(), "setting"),
        _ => {}
    }

    // Owned add-ons / DLC (opt-in; only activates content already in user's game files)
    {
        let mut ids: Vec<String> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let mut push_id = |raw: &str| {
            let norm = raw.trim().to_ascii_uppercase();
            if !norm.is_empty() && norm != "NONE" && seen.insert(norm.clone()) {
                ids.push(norm);
            }
        };
        if s.dlc_ultimate_edition {
            push_id("9PN4LLBR8RCH");
        }
        if s.dlc_vice_city_pack {
            push_id("9PLVSSH8849X");
        }
        for part in s.owned_addons.split(',') {
            push_id(part);
        }
        if !ids.is_empty() {
            set_env("LARP_OWNED", ids.join(","), "setting");
        }
    }

    // Overlay, VISE & Keep-Awake
    if !s.screen_overlay {
        set_env("LARP_SCREEN_OVERLAY", "0".into(), "setting");
    }
    set_env("LARP_VISE", if s.vise { "1".into() } else { "0".into() }, "setting");
    if !s.keep_awake {
        set_env("LARP_KEEP_AWAKE", "0".into(), "setting");
    }

    // Display & Windowing
    if s.display_mode != "default" {
        set_env("LARP_DISPLAY_MODE", s.display_mode.clone(), "setting");
    } else if s.borderless {
        set_env("LARP_DISPLAY_MODE", "borderless".into(), "setting");
    }
    if s.monitor != "primary" && !s.monitor.trim().is_empty() {
        set_env("LARP_MONITOR", s.monitor.trim().to_owned(), "setting");
    }
    match s.vsync.as_str() {
        "on" => set_env("LARP_VSYNC", "1".into(), "setting"),
        "off" => set_env("LARP_VSYNC", "0".into(), "setting"),
        _ => {}
    }
    match s.no_tearing.as_str() {
        "on" => set_env("LARP_NO_TEARING", "1".into(), "setting"),
        "off" => set_env("LARP_NO_TEARING", "0".into(), "setting"),
        _ => {}
    }
    match s.background_fps.as_str() {
        "default" | "" => {}
        "off" | "0" => set_env("LARP_UNFOCUSED_FPS", "0".into(), "setting"),
        v => set_env("LARP_UNFOCUSED_FPS", v.to_owned(), "setting"),
    }

    // Upscaling, Texture Mip Bias, Ray Reconstruction, Frame Generation & Power Saving
    let mip_bias_trimmed = s.mip_bias.trim();
    if !mip_bias_trimmed.is_empty() && !mip_bias_trimmed.eq_ignore_ascii_case("off") {
        set_env("LARP_MIP_BIAS", mip_bias_trimmed.to_owned(), "setting");
    }
    let upscaler_lc = s.upscaler.to_ascii_lowercase();
    if upscaler_lc == "dlss-rr" {
        set_env("LARP_RR_HIT_DISTANCE", "1".into(), "setting");
        if s.rr_rt_blend != "auto" && s.rr_rt_blend != "off" {
            set_env("LARP_RR_RT_BLEND", s.rr_rt_blend.clone(), "setting");
        }
        if !s.dlss_rr_mask.is_empty() && s.dlss_rr_mask != "bias" {
            set_env("LARP_DLSS_RR_MASK", s.dlss_rr_mask.clone(), "setting");
        }
        if !s.rr_sanitize_color {
            set_env("LARP_RR_SANITIZE_COLOR", "0".into(), "setting");
        }
        match s.beer_rr.trim().to_ascii_lowercase().as_str() {
            "arm" => set_env("LARP_RR_RAW", "arm".into(), "setting"),
            "1" | "on" => set_env("LARP_RR_RAW", "1".into(), "setting"),
            _ => {}
        }
        if !s.sun_rr {
            set_env("LARP_SUN_RR", "0".into(), "setting");
        }
    }
    if s.fg_camera == "real" {
        set_env("LARP_FG_CAMERA", "real".into(), "setting");
    }
    let warp_active = s.frame_warp || (s.reflex2 != "off" && !s.reflex2.is_empty());
    let fg_gen_lc = s.frame_generator.to_ascii_lowercase();
    match s.fg_hudless.as_str() {
        "on" => set_env("LARP_FG_HUDLESS", "1".into(), "setting"),
        "off" if !warp_active => set_env("LARP_FG_HUDLESS", "0".into(), "setting"),
        _ => {}
    }
    if s.fg_target != "off" && !s.fg_target.is_empty() {
        set_env("LARP_FG_TARGET", s.fg_target.clone(), "setting");
    }
    if s.fg_min_fps != "off" && !s.fg_min_fps.is_empty() {
        set_env("LARP_FG_MIN_FPS", s.fg_min_fps.clone(), "setting");
    }
    if s.movie_gate {
        set_env("LARP_MOVIE_GATE", "1".into(), "setting");
    }
    if let Ok(secs) = s.pause_idle_secs.trim().parse::<u64>() {
        if secs > 0 {
            set_env("LARP_PAUSE_IDLE_SECS", secs.to_string(), "setting");
            if let Ok(fps) = s.pause_idle_fps.trim().parse::<u32>() {
                if (1..=30).contains(&fps) {
                    set_env("LARP_PAUSE_IDLE_FPS", fps.to_string(), "setting");
                }
            }
        }
    }
    if s.mfg_unlocker {
        set_env("LARP_MFG_UNLOCKER", "1".into(), "setting");
    }
    if warp_active {
        let backend = match s.frame_warp_backend.trim().to_ascii_lowercase().as_str() {
            "native" => "native",
            "ngx" => "ngx",
            _ => "auto",
        };
        set_env("LARP_FRAME_WARP", "on".into(), "setting");
        set_env("LARP_FRAME_WARP_BACKEND", backend.into(), "setting");
        let deg = s.frame_warp_max_deg.clamp(0.5, 4.0);
        set_env("LARP_FRAME_WARP_MAX_DEG", format!("{deg:.1}"), "setting");
        set_env("LARP_FG_BACKEND", "native".into(), "setting");
    } else if matches!(fg_gen_lc.as_str(), "" | "default" | "dlss") {
        set_env("LARP_FG_BACKEND", if s.streamline { "streamline".into() } else { "native".into() }, "setting");
    }

    // Native HDR
    if s.hdr {
        set_env("LARP_HDR", "1".into(), "setting");
        if !s.hdr_auto {
            set_env("LARP_HDR_AUTO", "0".into(), "setting");
        }
        set_env("LARP_HDR_PAPER_WHITE", s.hdr_paper_white.to_string(), "setting");
        if s.hdr_max_nits != "display" && !s.hdr_max_nits.trim().is_empty() {
            set_env("LARP_HDR_MAX_NITS", s.hdr_max_nits.trim().to_owned(), "setting");
        }
        if (s.hdr_brightness - 1.0).abs() > 0.005 {
            set_env("LARP_HDR_BRIGHTNESS", format!("{:.2}", s.hdr_brightness.clamp(0.5, 2.0)), "setting");
        }
    }
    if s.no_letterbox {
        set_env("LARP_NO_LETTERBOX", "1".into(), "setting");
    }

    // RT & Visuals
    set_env("LARP_RT_ULTRA", s.rt_ultra.clone(), "setting");
    set_env("LARP_RT_EXPERIMENTAL", s.rt_experimental.clone(), "setting");
    if s.rt_gi_ultra {
        set_env("LARP_RT_GI_ULTRA", "1".into(), "setting");
    }
    if s.sun_shadows_above_medium {
        set_env("LARP_SUN_SHADOWS_ABOVE_MEDIUM", "1".into(), "setting");
    }
    set_env("LARP_RT_Q3_PROBES", s.rt_probes.to_string(), "setting");
    set_env("LARP_LOD_SCALE_DEFAULT", format!("{:.2}", s.view_distance), "setting");
    match s.aniso_level.trim().to_ascii_lowercase().as_str() {
        "2" | "4" | "8" | "16" => {
            let lvl = s.aniso_level.trim();
            set_env("LARP_ANISO", lvl.to_owned(), "setting");
            if lvl == "16" {
                set_env("LARP_ANISO_16", "1".into(), "setting");
            }
        }
        "off" | "0" => {
            set_env("LARP_ANISO", "0".into(), "setting");
            set_env("LARP_ANISO_16", "0".into(), "setting");
        }
        _ => {
            set_env("LARP_ANISO_16", if s.aniso_16 { "1".into() } else { "0".into() }, "setting");
        }
    }
    set_env("LARP_HAIR_TILE_SHADOWS", if s.hair_shadows { "1".into() } else { "0".into() }, "setting");
    if !s.water_disturber_order {
        set_env("LARP_WATER_DISTURBER_ORDER", "0".into(), "setting");
    }
    match s.vrs_mode.trim().to_ascii_lowercase().as_str() {
        "off" | "0" | "false" | "no" => set_env("LARP_VRS", "0".into(), "setting"),
        "2x1" | "steady" => set_env("LARP_VRS", "2x1".into(), "setting"),
        "full" | "raw" | "all" => set_env("LARP_VRS", "full".into(), "setting"),
        _ => set_env("LARP_VRS", "safe".into(), "setting"),
    }
    match s.ui_half.trim().to_ascii_lowercase().as_str() {
        "on" | "1" => set_env("LARP_UI_HALF", "1".into(), "setting"),
        "off" | "0" => set_env("LARP_UI_HALF", "0".into(), "setting"),
        _ => {}
    }
    match s.weather_mode.trim().to_ascii_lowercase().as_str() {
        "varied" => {
            set_env("LARP_WEATHER", "varied".into(), "setting");
            if !s.weather_variance.trim().is_empty() && s.weather_variance != "high" {
                set_env("LARP_WEATHER_VARIANCE", s.weather_variance.trim().to_owned(), "setting");
            }
        }
        "off" => {
            set_env("LARP_WEATHER", "off".into(), "setting");
            set_env("LARP_WEATHER_FIX", "0".into(), "setting");
        }
        _ => {
            let on = s.weather_fix;
            set_env("LARP_WEATHER", if on { "fix".into() } else { "off".into() }, "setting");
            set_env("LARP_WEATHER_FIX", if on { "1".into() } else { "0".into() }, "setting");
        }
    }
    if !s.depth_of_field {
        set_env("LARP_SKIP_PIPELINES", "456f02b52910aabc,03c01507703d7449".into(), "setting");
    }
    if !s.dark_edges {
        set_env("LARP_VIGNETTE", "0".into(), "setting");
        set_env("LARP_HDR_VIGNETTE", "0".into(), "setting");
    }
    if !s.aim_vignette {
        set_env("LARP_AIM_VIGNETTE", "0".into(), "setting");
    }
    if !s.rain_fix {
        set_env("LARP_RAIN_FIX", "0".into(), "setting");
    }
    if s.first_person_fov != "default" && !s.first_person_fov.trim().is_empty() {
        set_env("LARP_FP_FOV", s.first_person_fov.trim().to_owned(), "setting");
    }

    // Input, DualSense & Audio
    if s.prompts != "auto" {
        let p = if s.prompts == "kbm" { "keys" } else { s.prompts.as_str() };
        set_env("LARP_PROMPTS", p.to_owned(), "setting");
    }
    if s.darner_mouse {
        set_env("LARP_CONTROLS", "mnk".into(), "setting");
    }
    if !s.mouse_confine {
        set_env("LARP_MOUSE_CONFINE", "0".into(), "setting");
    }
    if !s.ds_triggers {
        set_env("LARP_DS_TRIGGERS", "0".into(), "setting");
    }
    if !s.ds_haptics {
        set_env("LARP_DS_HAPTICS", "0".into(), "setting");
    }
    set_env("LARP_HAPTICS_GAIN_DB", s.ds_haptics_gain.to_string(), "setting");
    set_env("LARP_DS_TRIGGER_STRENGTH", s.ds_trigger_strength.clone(), "setting");
    if s.ds_trigger_rumble == "wall" {
        set_env("LARP_DS_TRIGGER_RUMBLE", "wall".into(), "setting");
    }
    if s.ds_lightbar != "game" {
        set_env("LARP_DS_LIGHTBAR", s.ds_lightbar.clone(), "setting");
    }
    if !s.mixed_input {
        set_env("LARP_MIXED_INPUT", "0".into(), "setting");
    }
    if !s.ds_touchpad_map {
        set_env("LARP_DS_TOUCHPAD_MAP", "0".into(), "setting");
    }
    if !s.ds_ps5_feel.is_empty() && s.ds_ps5_feel != "auto" {
        set_env("LARP_DS_PS5_FEEL", s.ds_ps5_feel.clone(), "setting");
    }
    match s.audio_buffer.as_str() {
        "low" => set_env("LARP_AUDIO_DEVICE_MS", "40".into(), "setting"),
        "medium" => set_env("LARP_AUDIO_DEVICE_MS", "80".into(), "setting"),
        "high" => set_env("LARP_AUDIO_DEVICE_MS", "120".into(), "setting"),
        "40" | "80" | "120" => set_env("LARP_AUDIO_DEVICE_MS", s.audio_buffer.clone(), "setting"),
        _ => {}
    }
    if !s.audio_priority {
        set_env("LARP_AUDIO_PRIORITY", "0".into(), "setting");
    }
    if !s.audio_reverb {
        set_env("LARP_AUDIO_REVERB", "0".into(), "setting");
    }
    if s.stereo_audio {
        set_env("LARP_STEREO_AUDIO", "1".into(), "setting");
    }

    // Shader compilation, CPU, Storage & Memory tuning
    if s.compile_threads != "default" {
        set_env("LARP_PRELOAD_THREADS", s.compile_threads.clone(), "setting");
    }
    if s.cpu_cores != "fast" {
        set_env("LARP_CORES", s.cpu_cores.clone(), "setting");
    }
    if s.pipeline_wait != "full" {
        set_env("LARP_PIPELINE_WAIT_MS", s.pipeline_wait.clone(), "setting");
    }
    match s.card_awake.trim().to_ascii_lowercase().as_str() {
        "boost" => set_env("LARP_CARD_AWAKE", "boost".into(), "setting"),
        "load" => set_env("LARP_CARD_AWAKE", "load".into(), "setting"),
        "off" | "0" => set_env("LARP_CARD_AWAKE", "0".into(), "setting"),
        _ => {}
    }
    if s.dstorage_low_io_prio {
        set_env("LARP_DSTORAGE_LOW_IO_PRIO", "1".into(), "setting");
    }
    if s.tight_copies {
        set_env("LARP_TIGHT_COPIES", "1".into(), "setting");
    }
    if s.gpu_debug {
        set_env("LARP_D3D12_DRED", "1".into(), "setting");
    }

    // Custom LARP_* overrides always win last
    for (k, v) in &s.extra_env {
        if !k.trim().is_empty() {
            set_env(k.trim(), v.trim().to_owned(), "custom");
        }
    }

    let ini_updates: Vec<LaunchIniEntry> = collect_f10_ini_updates(cfg)
        .into_iter()
        .map(|(sec, key, value)| LaunchIniEntry {
            section: sec.to_owned(),
            key: key.to_owned(),
            value,
        })
        .collect();

    let runtime_exe_str = runtime_exe.to_string_lossy().into_owned();
    let mut ps_lines: Vec<String> = Vec::with_capacity(env_map.len() + 2);
    if !working_dir.is_empty() {
        ps_lines.push(format!("Set-Location -LiteralPath {}", ps_quote(&working_dir)));
    }
    for e in &env_map {
        ps_lines.push(format!("$env:{} = {}", e.key, ps_quote(&e.value)));
    }
    let arg_str = args
        .iter()
        .map(|a| if a.contains(' ') || a.contains('\\') { ps_quote(a) } else { a.clone() })
        .collect::<Vec<_>>()
        .join(" ");
    ps_lines.push(format!("& {} {}", ps_quote(&runtime_exe_str), arg_str));

    Ok(LaunchPlan {
        runtime_exe: runtime_exe_str,
        working_dir,
        args,
        env: env_map,
        ini_updates,
        powershell_snippet: ps_lines.join("\n"),
        safe_mode,
    })
}

#[tauri::command]
fn preview_launch_plan(mut cfg: JinxConfig, safe_mode: Option<bool>) -> Result<LaunchPlan, String> {
    let safe = safe_mode.unwrap_or(false);
    if safe {
        apply_safe_mode_overrides(&mut cfg);
    }
    build_launch_plan(&cfg, safe, false)
}

#[tauri::command]
fn launch_game(app: tauri::AppHandle, cfg: JinxConfig) -> Result<String, String> {
    launch_game_inner(app, cfg, false)
}

#[tauri::command]
fn launch_game_safe_mode(app: tauri::AppHandle, mut cfg: JinxConfig) -> Result<String, String> {
    apply_safe_mode_overrides(&mut cfg);
    launch_game_inner(app, cfg, true)
}

fn launch_game_inner(app: tauri::AppHandle, cfg: JinxConfig, safe_mode: bool) -> Result<String, String> {
    if features::is_game_running() {
        return Err("Jinx / Larp is already running. Close the existing game window first.".into());
    }
    let plan = build_launch_plan(&cfg, safe_mode, true)?;

    if !plan.working_dir.is_empty() {
        features::rotate_play_logs(Path::new(&plan.working_dir));
    }

    let mut cmd = Command::new(&plan.runtime_exe);
    cmd.args(&plan.args);
    if !plan.working_dir.is_empty() {
        cmd.current_dir(&plan.working_dir);
    }
    for entry in &plan.env {
        cmd.env(&entry.key, &entry.value);
    }

    // Write F10-live settings into data\*\settings.ini before launch so they apply
    // immediately while staying editable live via the in-game F10 menu.
    let f10_ini = collect_f10_ini_updates(&cfg);
    features::sync_launch_settings_to_ini(&cfg.runtime_dir, &f10_ini);
    live::sync_user_presets_to_data(&cfg);

    // Redirect runtime stdout/stderr to <runtimeDir>\logs\play.log so the Telemetry
    // tab and VRAM diagnostics always capture every session.
    let logs_dir = Path::new(&cfg.runtime_dir).join("logs");
    let _ = fs::create_dir_all(&logs_dir);
    let log_path = logs_dir.join("play.log");
    if let Ok(out_file) = fs::File::create(&log_path) {
        if let Ok(err_file) = out_file.try_clone() {
            cmd.stdout(std::process::Stdio::from(out_file));
            cmd.stderr(std::process::Stdio::from(err_file));
        }
    }

    cmd.env("JINX_LAUNCHER_WATCH", "1");
    let launch_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn runtime: {e}"))?;
    let pid = child.id();
    live::mark_session_started(&app, pid, safe_mode);

    if cfg.auto_exit_on_launch {
        let app_clone = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(450));
            flush_window_geom_to_disk(true);
            app_clone.exit(0);
        });
    } else {
        live::spawn_session_monitors(app.clone(), cfg.runtime_dir.clone(), pid);
        let app_watch = app.clone();
        let rt_dir = cfg.runtime_dir.clone();
        std::thread::spawn(move || {
            let status = match child.wait() {
                Ok(s) => s,
                Err(_) => {
                    live::mark_session_exited(&app_watch, pid, -1);
                    return;
                }
            };
            let code = status.code().unwrap_or(-1);
            live::mark_session_exited(&app_watch, pid, code);
            if code == crash_bundle::EXIT_RELAUNCH {
                let _ = app_watch.emit("jinx-relaunch-requested", ());
            } else if code != 0 {
                if let Some(bundle) = crash_bundle::synthesize_hard_crash_bundle(&rt_dir, code, launch_unix) {
                    let _ = app_watch.emit("jinx-crash-detected", bundle);
                }
            }
        });
    }

    Ok(if safe_mode {
        format!("Launched Safe Mode (PID {pid})")
    } else {
        format!("Launched runtime (PID {pid})")
    })
}

#[tauri::command]
async fn run_nv_profile(cfg: JinxConfig, mb: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let exe = resolve_runtime_exe(&cfg).ok_or("Runtime executable not found.")?;
        let exe_name = exe
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("jinx.exe")
            .replace('\'', "''");
        let exe_str = exe.to_string_lossy().replace('\'', "''");
        let script = format!(
            r#"$ErrorActionPreference='Stop'
$tmp = Join-Path $env:TEMP ('jinx-nv-' + [guid]::NewGuid().ToString('N') + '.txt')
$inner = "& '{exe_str}' nv-profile --mb {mb} --exe '{exe_name}' *> '$tmp'; exit `$LASTEXITCODE"
$enc = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($inner))
try {{
  $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-EncodedCommand',$enc) -Verb RunAs -WindowStyle Hidden -Wait -PassThru
  $text = if (Test-Path $tmp) {{ (Get-Content $tmp -Raw).Trim() }} else {{ '' }}
  if ($p.ExitCode -ne 0) {{ throw ("Exit code " + $p.ExitCode + "`n" + $text) }}
  if (-not $text) {{ $text = "NVIDIA shader heap updated to {mb} MB (elevated)." }}
  Write-Output $text
}} catch [System.ComponentModel.Win32Exception] {{
  if ($_.Exception.NativeErrorCode -eq 1223) {{ throw 'Administrator prompt (UAC) was cancelled.' }}
  throw
}} finally {{
  Remove-Item $tmp -Force -ErrorAction SilentlyContinue
}}"#
        );

        let out = hidden_cmd("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to request elevation: {e}"))?;

        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "NVIDIA shader heap update failed.".into()
            } else {
                err
            });
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn run_zip_logs(cfg: JinxConfig) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let exe = resolve_runtime_exe(&cfg).ok_or("Runtime executable not found.")?;
        let root = Path::new(&cfg.runtime_dir);
        let out = hidden_cmd(&exe)
            .arg("zip-logs")
            .current_dir(root)
            .output()
            .map_err(|e| format!("Failed to run zip-logs: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        Ok(format!("{stdout}\n{stderr}").trim().to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn clear_shader_cache(cfg: JinxConfig) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cache_dir = Path::new(&cfg.runtime_dir).join("cache");
        if !cache_dir.is_dir() {
            return Ok("Cache folder is already empty.".into());
        }
        let mut freed_bytes = 0u64;
        // Only clear compiled shader blobs & driver PSO blobs; ALWAYS preserve
        // dstorage/, images/, translations.viccert, created-pipelines.bin, and created-shaders.bin.
        let shaders_dir = cache_dir.join("shaders");
        if shaders_dir.is_dir() {
            for entry in fs::read_dir(&shaders_dir).map_err(|e| e.to_string())?.flatten() {
                let p = entry.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.eq_ignore_ascii_case("translations.viccert") {
                    continue;
                }
                if p.is_dir() {
                    freed_bytes += dir_size_bytes(&p);
                    fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
                } else {
                    freed_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                    fs::remove_file(&p).map_err(|e| e.to_string())?;
                }
            }
        }
        let pipelines_dir = cache_dir.join("pipelines");
        if pipelines_dir.is_dir() {
            for entry in fs::read_dir(&pipelines_dir).map_err(|e| e.to_string())?.flatten() {
                let p = entry.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name.eq_ignore_ascii_case("created-pipelines.bin")
                    || name.eq_ignore_ascii_case("created-shaders.bin")
                {
                    continue;
                }
                if p.is_dir() {
                    freed_bytes += dir_size_bytes(&p);
                    fs::remove_dir_all(&p).map_err(|e| e.to_string())?;
                } else {
                    freed_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
                    fs::remove_file(&p).map_err(|e| e.to_string())?;
                }
            }
        }
        let freed_mb = freed_bytes as f64 / (1024.0 * 1024.0);
        Ok(format!(
            "Cleared {freed_mb:.1} MB of compiled shaders/PSOs (preserved created-pipelines.bin, dstorage/, images/)."
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn extract_metric(line: &str, key: &str) -> Option<f64> {
    let idx = line.find(key)?;
    let rest = &line[idx + key.len()..];
    let num: String = rest
        .chars()
        .skip_while(|c| *c == ' ' || *c == '=')
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    num.parse::<f64>().ok()
}

#[tauri::command]
fn get_play_log_summary(cfg: JinxConfig) -> TelemetrySummary {
    let candidates = [
        Path::new(&cfg.runtime_dir).join("logs").join("play.log"),
        Path::new(&cfg.runtime_dir).join("play.log"),
    ];
    let Some(path) = candidates.into_iter().find(|p| p.is_file()) else {
        return TelemetrySummary {
            found: false,
            log_path: String::new(),
            fps_estimate: None,
            gap_ms: None,
            submit_span_ms: None,
            max_submit_ms: None,
            vram_text: None,
            samples: vec![],
            tail_lines: vec![],
        };
    };

    let content = fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = content.lines().collect();

    let mut samples = Vec::new();
    let mut vram_text = None;

    for line in &lines {
        if let Some(g) = extract_metric(line, "gap=").or_else(|| extract_metric(line, "gap =")) {
            if g > 1.0 && g < 500.0 {
                let sub = extract_metric(line, "submit_span=")
                    .or_else(|| extract_metric(line, "submit_span ="));
                let max_s = extract_metric(line, "max_submit=")
                    .or_else(|| extract_metric(line, "max_submit ="));
                samples.push(TelemetrySample {
                    index: samples.len() + 1,
                    fps: 1000.0 / g,
                    gap_ms: g,
                    submit_span_ms: sub,
                    max_submit_ms: max_s,
                });
            }
        }
        if line.contains("VRAM") || line.contains("vram") {
            if let Some(mb) =
                extract_metric(line, "VRAM=").or_else(|| extract_metric(line, "vram="))
            {
                vram_text = Some(format!("{mb:.0} MB"));
            }
        }
    }

    // Keep the most recent 60 windows for smooth sparkline charts
    if samples.len() > 60 {
        let drop_n = samples.len() - 60;
        samples.drain(0..drop_n);
        for (i, s) in samples.iter_mut().enumerate() {
            s.index = i + 1;
        }
    }

    let last = samples.last();
    let gap_ms = last.map(|s| s.gap_ms);
    let fps_estimate = last.map(|s| s.fps);
    let submit_span_ms = last.and_then(|s| s.submit_span_ms);
    let max_submit_ms = last.and_then(|s| s.max_submit_ms);

    let tail_lines = lines
        .iter()
        .rev()
        .take(30)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(str::to_owned)
        .collect();

    TelemetrySummary {
        found: true,
        log_path: path.to_string_lossy().into_owned(),
        fps_estimate,
        gap_ms,
        submit_span_ms,
        max_submit_ms,
        vram_text,
        samples,
        tail_lines,
    }
}

#[tauri::command]
fn list_mods(cfg: JinxConfig) -> Vec<ModEntry> {
    let dir = Path::new(&cfg.runtime_dir).join("bin").join("mods");
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut mods = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let enabled = !name.ends_with(".disabled");
        let size_kb = entry.metadata().map(|m| m.len() / 1024).unwrap_or(0);
        mods.push(ModEntry {
            name: name.to_owned(),
            enabled,
            size_kb,
        });
    }
    mods.sort_by(|a, b| a.name.cmp(&b.name));
    mods
}

#[tauri::command]
fn toggle_mod(cfg: JinxConfig, name: String) -> Result<Vec<ModEntry>, String> {
    if name.contains("..") || name.contains('\\') || name.contains('/') {
        return Err("Invalid mod filename.".into());
    }
    let dir = Path::new(&cfg.runtime_dir).join("bin").join("mods");
    let from = dir.join(&name);
    let to_name = if let Some(stripped) = name.strip_suffix(".disabled") {
        stripped.to_owned()
    } else {
        format!("{name}.disabled")
    };
    let to = dir.join(&to_name);
    fs::rename(&from, &to).map_err(|e| format!("rename failed: {e}"))?;
    Ok(list_mods(cfg))
}

pub(crate) fn list_save_backups_inner(cfg: &JinxConfig) -> Vec<SaveBackup> {
    let dir = Path::new(&cfg.runtime_dir).join("backups");
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        let size_mb = dir_size_bytes(&p) as f64 / (1024.0 * 1024.0);
        let created = entry
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| {
                let dt: chrono::DateTime<Local> = t.into();
                dt.format("%Y-%m-%d %H:%M").to_string()
            })
            .unwrap_or_else(|_| "—".into());
        out.push(SaveBackup {
            name,
            created,
            size_mb,
        });
    }
    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

#[tauri::command]
fn list_save_backups(cfg: JinxConfig) -> Vec<SaveBackup> {
    list_save_backups_inner(&cfg)
}

#[tauri::command]
fn create_save_backup(cfg: JinxConfig) -> Result<Vec<SaveBackup>, String> {
    let src = Path::new(&cfg.runtime_dir).join("data");
    if !src.is_dir() {
        return Err("No data/ folder found in Runtime Directory.".into());
    }
    let stamp = Local::now().format("save-%Y%m%d-%H%M%S").to_string();
    let dst = Path::new(&cfg.runtime_dir).join("backups").join(stamp);
    copy_dir_recursive(&src, &dst)?;
    Ok(list_save_backups(cfg))
}

#[tauri::command]
fn open_folder(cfg: JinxConfig, kind: String) -> Result<(), String> {
    let target = match kind.as_str() {
        "game" => PathBuf::from(&cfg.game_dir),
        "runtime" => PathBuf::from(&cfg.runtime_dir),
        "logs" => Path::new(&cfg.runtime_dir).join("logs"),
        "backups" => Path::new(&cfg.runtime_dir).join("backups"),
        "screenshots" => Path::new(&cfg.runtime_dir).join("screenshots"),
        "config" => config_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from(".")),
        _ => PathBuf::from(&cfg.runtime_dir),
    };
    if !target.exists() {
        let _ = fs::create_dir_all(&target);
    }
    Command::new("explorer")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("explorer: {e}"))?;
    Ok(())
}

pub(crate) fn runtime_bin_dir(cfg: &JinxConfig) -> Result<PathBuf, String> {
    if cfg.runtime_dir.trim().is_empty() {
        return Err("Runtime Directory is not configured.".into());
    }
    let bin = Path::new(&cfg.runtime_dir).join("bin");
    fs::create_dir_all(&bin).map_err(|e| format!("create bin dir: {e}"))?;
    Ok(bin)
}

#[cfg(windows)]
fn apply_win11_corners(hwnd: isize) {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return;
    }
    let dark: i32 = 1;
    let round: i32 = 2;
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast::<c_void>(), 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, (&round as *const i32).cast::<c_void>(), 4);
    }
}

fn main() {
    updater::cleanup_old_launcher();
    tauri::Builder::default()
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return;
            }
            match event {
                tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
                    if let Some(win) = window.app_handle().get_webview_window("main") {
                        capture_window_geom(&win);
                    }
                }
                tauri::WindowEvent::CloseRequested { .. } => {
                    if let Some(win) = window.app_handle().get_webview_window("main") {
                        capture_window_geom(&win);
                    }
                    flush_window_geom_to_disk(true);
                }
                tauri::WindowEvent::Destroyed => {
                    flush_window_geom_to_disk(true);
                }
                _ => {}
            }
        })
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                WIN_RESTORING.store(true, std::sync::atomic::Ordering::SeqCst);
                let cache = load_disk_cache();
                {
                    let tracker_lock =
                        WIN_GEOM.get_or_init(|| Mutex::new(WindowGeomTracker::default()));
                    if let Ok(mut t) = tracker_lock.lock() {
                        t.normal_width = cache.window_width;
                        t.normal_height = cache.window_height;
                        t.normal_x = cache.window_x;
                        t.normal_y = cache.window_y;
                        t.maximized = cache.window_maximized;
                        t.dirty = false;
                    }
                }

                let mut w = cache.window_width.unwrap_or(1200).clamp(960, 3840);
                let mut h = cache.window_height.unwrap_or(740).clamp(620, 2160);
                let monitors = win.available_monitors().unwrap_or_default();
                let target_monitor = if let (Some(x), Some(y)) = (cache.window_x, cache.window_y) {
                    monitors
                        .iter()
                        .find(|m| {
                            let mp = m.position();
                            let ms = m.size();
                            mp.x <= x
                                && x < mp.x.saturating_add(ms.width as i32)
                                && mp.y <= y
                                && y < mp.y.saturating_add(ms.height as i32)
                        })
                        .cloned()
                } else {
                    None
                }
                .or_else(|| win.current_monitor().ok().flatten())
                .or_else(|| win.primary_monitor().ok().flatten());

                if let Some(m) = target_monitor {
                    let sf = m.scale_factor().max(0.5);
                    let mw = (m.size().width as f64 / sf).round() as u32;
                    let mh = (m.size().height as f64 / sf).round() as u32;
                    w = w.min(mw.max(960));
                    h = h.min(mh.max(620));
                }

                let _ = win.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
                    w as f64, h as f64,
                )));

                if let (Some(x), Some(y)) = (cache.window_x, cache.window_y) {
                    let px = x.saturating_add(120);
                    let py = y.saturating_add(24);
                    let on_screen = monitors.iter().any(|m| {
                        let mp = m.position();
                        let ms = m.size();
                        mp.x <= px
                            && px < mp.x.saturating_add(ms.width as i32)
                            && mp.y <= py
                            && py < mp.y.saturating_add(ms.height as i32)
                    });
                    if on_screen {
                        let _ = win.set_position(tauri::Position::Physical(
                            tauri::PhysicalPosition::new(x, y),
                        ));
                    } else {
                        let _ = win.center();
                    }
                } else {
                    let _ = win.center();
                }

                #[cfg(windows)]
                if let Ok(hwnd) = win.hwnd() {
                    apply_win11_corners(hwnd.0 as isize);
                }

                if cache.window_maximized {
                    let _ = win.maximize();
                }

                let _ = win.show();
                let _ = win.set_focus();
                WIN_RESTORING.store(false, std::sync::atomic::Ordering::SeqCst);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_config,
            save_config,
            get_quick_status,
            get_status,
            pick_folder,
            pick_hero_image,
            read_hero_data_url,
            preview_launch_plan,
            launch_game,
            launch_game_safe_mode,
            native_engine::get_native_status,
            native_engine::prepare_native_runtime,
            live::recommend_gpu_settings,
            live::get_active_session,
            live::focus_game_window,
            live::stop_game_process,
            live::list_benchmark_runs,
            live::delete_benchmark_run,
            run_nv_profile,
            run_zip_logs,
            clear_shader_cache,
            get_play_log_summary,
            list_mods,
            toggle_mod,
            list_save_backups,
            create_save_backup,
            features::restore_save_backup,
            features::delete_save_backup,
            features::import_saves_from_dir,
            saves::get_active_save_summary,
            saves::scan_discovered_saves,
            saves::import_discovered_save,
            saves::import_save_slots,
            saves::open_save_path,
            features::list_screenshots,
            features::open_file,
            features::get_system_health,
            features::inspect_cache_state,
            features::list_monitors,
            features::load_game_settings,
            features::save_game_settings,
            presets_io::sync_from_settings_ini,
            presets_io::pick_preset_ini_file,
            presets_io::parse_preset_ini,
            presets_io::export_preset_ini,
            features::load_controls_ini,
            features::save_controls_ini,
            features::load_bindings_ini,
            features::save_bindings_ini,
            features::apply_bindings_preset,
            open_folder,
            runtimes::get_runtime_components,
            runtimes::download_component,
            runtimes::install_recommended_components,
            runtimes::import_components_from_dir,
            updater::check_for_update,
            updater::list_releases,
            updater::install_update,
            diagnostics::get_crash_diagnosis,
            diagnostics::build_redacted_diagnostics,
            crash_bundle::list_crash_bundles,
            crash_bundle::get_latest_crash_bundle,
            crash_bundle::export_crash_bundle_zip,
            crash_bundle::submit_crash_bundle,
            crash_bundle::open_crash_folder,
            vram_budget::estimate_vram_fit,
            features::add_defender_exclusion,
            features::fix_pagefile,
            features::grant_large_pages,
            features::set_wddm_vram_budget,
            features::create_desktop_shortcut,
            features::list_vise_items,
            features::toggle_vise_item,
            mods::inspect_vise,
            mods::check_vise_update,
            mods::update_vise,
            mods::rollback_vise,
            mods::pick_mod_zip,
            mods::preview_mod_zip,
            mods::install_mod_zip,
            mods::list_installed_mods,
            mods::toggle_installed_mod,
            mods::uninstall_mod,
            telemetry::get_telemetry_runs,
            telemetry::get_telemetry_log_tail,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Jinx Launcher");
}

#[cfg(test)]
mod launch_plan_tests {
    use super::{build_launch_plan, JinxConfig};

    #[test]
    fn emits_batch1_to_9_env_flags_and_custom_overrides_win() {
        let mut cfg = JinxConfig {
            game_dir: "C:\\Games\\Title".into(),
            runtime_dir: "C:\\Games\\Jinx\\runtime".into(),
            ..Default::default()
        };
        cfg.settings.aniso_level = "8".into();
        cfg.settings.mip_bias = "auto-soft".into();
        cfg.settings.movie_gate = true;
        cfg.settings.pause_idle_secs = "60".into();
        cfg.settings.pause_idle_fps = "10".into();
        cfg.settings.stereo_audio = true;
        cfg.settings.card_awake = "boost".into();
        cfg.settings.dstorage_low_io_prio = true;
        cfg.settings.tight_copies = true;
        cfg.settings.keep_awake = false;
        cfg.settings.extra_env.insert("LARP_MIP_BIAS".into(), "-1.25".into());

        let plan = build_launch_plan(&cfg, false, false).expect("launch plan");
        let get = |k: &str| plan.env.iter().find(|e| e.key == k);

        assert_eq!(get("LARP_ANISO").map(|e| e.value.as_str()), Some("8"));
        assert!(get("LARP_ANISO_16").is_none());
        assert_eq!(get("LARP_MIP_BIAS").map(|e| (e.value.as_str(), e.layer.as_str())), Some(("-1.25", "custom")));
        assert_eq!(get("LARP_MOVIE_GATE").map(|e| e.value.as_str()), Some("1"));
        assert_eq!(get("LARP_PAUSE_IDLE_SECS").map(|e| e.value.as_str()), Some("60"));
        assert_eq!(get("LARP_PAUSE_IDLE_FPS").map(|e| e.value.as_str()), Some("10"));
        assert_eq!(get("LARP_STEREO_AUDIO").map(|e| e.value.as_str()), Some("1"));
        assert_eq!(get("LARP_CARD_AWAKE").map(|e| e.value.as_str()), Some("boost"));
        assert_eq!(get("LARP_DSTORAGE_LOW_IO_PRIO").map(|e| e.value.as_str()), Some("1"));
        assert_eq!(get("LARP_TIGHT_COPIES").map(|e| e.value.as_str()), Some("1"));
        assert_eq!(get("LARP_KEEP_AWAKE").map(|e| e.value.as_str()), Some("0"));
    }

    #[test]
    fn preserves_legacy_aniso16_when_aniso_level_is_default() {
        let mut cfg = JinxConfig::default();
        cfg.settings.aniso_level = "default".into();
        cfg.settings.aniso_16 = true;
        let plan = build_launch_plan(&cfg, false, false).expect("launch plan");
        assert!(plan.env.iter().any(|e| e.key == "LARP_ANISO_16" && e.value == "1"));
        assert!(!plan.env.iter().any(|e| e.key == "LARP_ANISO"));
    }

    #[test]
    fn vrs_mode_defaults_to_safe_and_syncs_env_and_ini() {
        let mut cfg = JinxConfig::default();
        let plan_default = build_launch_plan(&cfg, false, false).expect("default plan");
        assert!(plan_default.env.iter().any(|e| e.key == "LARP_VRS" && e.value == "safe"));
        let ini_default = super::collect_f10_ini_updates(&cfg);
        assert!(ini_default.iter().any(|(s, k, v)| *s == "jinx" && *k == "vrs_mode" && v == "safe"));
        assert!(ini_default.iter().any(|(s, k, v)| *s == "untested" && *k == "vrs_enabled" && v == "on"));

        cfg.settings.vrs_mode = "off".into();
        let plan_off = build_launch_plan(&cfg, false, false).expect("off plan");
        assert!(plan_off.env.iter().any(|e| e.key == "LARP_VRS" && e.value == "0"));
        let ini_off = super::collect_f10_ini_updates(&cfg);
        assert!(ini_off.iter().any(|(s, k, v)| *s == "jinx" && *k == "vrs_mode" && v == "off"));
        assert!(ini_off.iter().any(|(s, k, v)| *s == "untested" && *k == "vrs_enabled" && v == "off"));

        cfg.settings.vrs_mode = "2x1".into();
        let plan_2x1 = build_launch_plan(&cfg, false, false).expect("2x1 plan");
        assert!(plan_2x1.env.iter().any(|e| e.key == "LARP_VRS" && e.value == "2x1"));
    }

    #[test]
    fn vram_mode_defaults_to_auto_and_syncs_env_and_ini() {
        let mut cfg = JinxConfig {
            game_dir: "C:\\Games\\Title".into(),
            runtime_dir: "C:\\Games\\Jinx\\runtime".into(),
            ..Default::default()
        };
        assert_eq!(cfg.settings.vram_mode, "auto");

        // Classic plan stays valid and keeps [jinx] vram_mode in sync.
        let classic = build_launch_plan(&cfg, false, false).expect("classic default plan");
        assert!(classic
            .ini_updates
            .iter()
            .any(|i| i.section == "jinx" && i.key == "vram_mode" && i.value == "auto"));

        cfg.settings.engine_mode = "native".into();
        for (raw, expected) in [
            ("auto", "auto"),
            ("balanced", "balanced"),
            ("tight", "tight"),
            ("relaxed", "relaxed"),
            ("TIGHT", "tight"),
            ("invalid", "auto"),
        ] {
            cfg.settings.vram_mode = raw.into();
            let ini = super::collect_f10_ini_updates(&cfg);
            assert!(
                ini.iter().any(|(s, k, v)| *s == "jinx" && *k == "vram_mode" && v == expected),
                "expected [jinx] vram_mode={expected} for raw={raw}"
            );
            let plan = build_launch_plan(&cfg, false, false).expect("native plan");
            let env_val = plan
                .env
                .iter()
                .find(|e| e.key == "JINX_NATIVE_VRAM_MODE")
                .map(|e| e.value.as_str());
            assert_eq!(env_val, Some(expected), "expected JINX_NATIVE_VRAM_MODE={expected} for raw={raw}");
        }
    }

    #[test]
    fn classic_mode_targets_bin_jinx_with_run_args() {
        let cfg = JinxConfig {
            game_dir: "C:\\Games\\Title".into(),
            runtime_dir: "C:\\Games\\Jinx\\runtime".into(),
            ..Default::default()
        };
        let plan = build_launch_plan(&cfg, false, false).expect("classic plan");
        assert!(plan.runtime_exe.ends_with("bin\\jinx.exe") || plan.runtime_exe.ends_with("bin/jinx.exe"));
        assert_eq!(plan.args.first().map(String::as_str), Some("run"));
        assert!(plan.args.iter().any(|a| a == "--execute"));
        assert!(plan.env.iter().any(|e| e.key == "LARP_GAME_DIR" && e.value == "C:\\Games\\Title"));
    }

    #[test]
    fn native_mode_targets_native_jinx_with_empty_args_and_native_env() {
        let mut cfg = JinxConfig {
            game_dir: "C:\\Games\\Title".into(),
            runtime_dir: "C:\\Games\\Jinx\\runtime".into(),
            ..Default::default()
        };
        cfg.settings.engine_mode = "native".into();
        cfg.settings.native_no_mods = true;
        cfg.settings.console_target = "series-s".into();

        let plan = build_launch_plan(&cfg, false, false).expect("native plan");
        let get = |k: &str| plan.env.iter().find(|e| e.key == k).map(|e| e.value.as_str());

        assert!(plan.runtime_exe.ends_with("native\\jinx.exe") || plan.runtime_exe.ends_with("native/jinx.exe"));
        assert!(plan.working_dir.ends_with("native"));
        assert!(plan.args.is_empty());
        assert_eq!(get("JINX_NATIVE_GAME_DIR"), Some("C:\\Games\\Title"));
        assert_eq!(get("DARNER_GAME_DIR"), Some("C:\\Games\\Title"));
        assert_eq!(get("JINX_NATIVE_DATA_DIR"), Some("C:\\Games\\Jinx\\runtime\\data"));
        assert_eq!(get("DARNER_DATA_DIR"), Some("C:\\Games\\Jinx\\runtime\\data"));
        assert_eq!(get("JINX_NATIVE_CACHE_DIR"), Some("C:\\Games\\Jinx\\runtime\\cache"));
        assert_eq!(get("DARNER_CACHE_DIR"), Some("C:\\Games\\Jinx\\runtime\\cache"));
        assert_eq!(get("JINX_NATIVE_LOG_FILE"), Some("C:\\Games\\Jinx\\runtime\\logs\\native.log"));
        assert_eq!(get("DARNER_LOG_FILE"), Some("C:\\Games\\Jinx\\runtime\\logs\\native.log"));
        assert_eq!(get("JINX_NATIVE_LOG"), None);
        assert_eq!(get("JINX_NATIVE_CONSOLE"), Some("series-s"));
        assert_eq!(get("DARNER_CONSOLE"), Some("series-s"));
        assert_eq!(get("JINX_NATIVE_VRS"), Some("safe"));
        assert_eq!(get("JINX_NATIVE_VRAM_MODE"), Some("auto"));
        assert_eq!(get("JINX_NATIVE_UI_THEME"), Some("obsidian-ice"));
        assert_eq!(get("JINX_NATIVE_NO_MODS"), Some("1"));
        assert_eq!(get("DARNER_NO_MODS"), Some("1"));
        assert!(plan.ini_updates.iter().any(|i| i.section == "jinx" && i.key == "engine" && i.value == "native"));
        assert!(!plan.powershell_snippet.ends_with(' '));
    }

    #[test]
    fn native_mode_omits_no_mods_when_disabled_unless_safe_mode() {
        let mut cfg = JinxConfig {
            game_dir: "C:\\Games\\Title".into(),
            runtime_dir: "C:\\Games\\Jinx\\runtime".into(),
            ..Default::default()
        };
        cfg.settings.engine_mode = "native".into();
        cfg.settings.native_no_mods = false;

        let normal = build_launch_plan(&cfg, false, false).expect("native normal");
        assert!(!normal.env.iter().any(|e| e.key == "JINX_NATIVE_NO_MODS"));

        let safe = build_launch_plan(&cfg, true, false).expect("native safe");
        assert!(safe.env.iter().any(|e| e.key == "JINX_NATIVE_NO_MODS" && e.value == "1"));
        assert!(safe.env.iter().any(|e| e.key == "DARNER_NO_MODS" && e.value == "1"));
    }
}
