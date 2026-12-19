use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{
    copy_dir_recursive, encode_base64, hidden_cmd, list_save_backups_inner, resolve_runtime_exe,
    JinxConfig, SaveBackup,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotEntry {
    pub name: String,
    pub path: String,
    pub size_kb: u64,
    pub created: String,
    pub is_hdr: bool,
    pub data_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHealth {
    pub ram_total_gb: f64,
    pub commit_limit_gb: f64,
    pub cache_free_gb: f64,
    pub nv_shader_heap_mb: Option<u32>,
    pub nv_shader_heap_status: String,
    pub game_running: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub device_name: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameSettingsIni {
    pub found: bool,
    pub file_path: String,
    pub motion_blur: String,
    pub motion_blur_scale: String,
    pub taa: String,
    pub texture_detail: String,
    pub hud_placement: String,
    pub hud_scale: String,
    pub exposure: String,
    pub gamma: String,
    pub directional_shadow_quality: String,
    pub local_shadow_quality: String,
    pub global_illumination_quality: String,
    pub lighting_quality: String,
    pub reflection_quality: String,
    pub mirror_quality: String,
    pub particle_quality: String,
    pub subsurface_scatter_quality: String,
    pub language: String,
    pub extra_cvars: BTreeMap<String, String>,
}

impl Default for GameSettingsIni {
    fn default() -> Self {
        Self {
            found: false,
            file_path: String::new(),
            motion_blur: "default".into(),
            motion_blur_scale: "default".into(),
            taa: "default".into(),
            texture_detail: "default".into(),
            hud_placement: "default".into(),
            hud_scale: "default".into(),
            exposure: "default".into(),
            gamma: "default".into(),
            directional_shadow_quality: "default".into(),
            local_shadow_quality: "default".into(),
            global_illumination_quality: "default".into(),
            lighting_quality: "default".into(),
            reflection_quality: "default".into(),
            mirror_quality: "default".into(),
            particle_quality: "default".into(),
            subsurface_scatter_quality: "default".into(),
            language: "default".into(),
            extra_cvars: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ControlsConfig {
    pub exists: bool,
    pub file_path: String,
    pub profile: String,
    pub sensitivity: f32,
    pub ads_sensitivity: f32,
    pub invert_y: bool,
    pub wheel_invert: bool,
    pub vehicle_auto_center: bool,
    pub keyboard_driving: bool,
    pub lmb_melee: bool,
    pub flight_mouse: bool,
    pub bindings: BTreeMap<String, String>,
}

pub fn default_modern_bindings() -> BTreeMap<String, String> {
    let pairs = [
        ("move_up", "W"),
        ("move_down", "S"),
        ("move_left", "A"),
        ("move_right", "D"),
        ("sprint", "SHIFT"),
        ("jump", "SPACE"),
        ("crouch", "CTRL"),
        ("cover", "Q"),
        ("reload", "R"),
        ("interact", "E"),
        ("enter_vehicle", "F"),
        ("weapon_wheel", "TAB"),
        ("look_behind", "C"),
        ("focus", "CAPSLOCK"),
        ("view", "V"),
        ("map", "M"),
        ("pause", "P"),
        ("menu", "ESC"),
        ("confirm", "ENTER"),
        ("cancel", "BACKSPACE"),
        ("aim_key", "Z"),
        ("shoot_key", "X"),
        ("melee", ""),
        ("walk", ""),
        ("horn", ""),
        ("headlights", ""),
        ("dpad_up", "UP"),
        ("dpad_down", "DOWN"),
        ("dpad_left", "LEFT"),
        ("dpad_right", "RIGHT"),
    ];
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .collect()
}

impl Default for ControlsConfig {
    fn default() -> Self {
        Self {
            exists: false,
            file_path: String::new(),
            profile: "modern".into(),
            sensitivity: 1.0,
            ads_sensitivity: 1.0,
            invert_y: false,
            wheel_invert: false,
            vehicle_auto_center: true,
            keyboard_driving: false,
            lmb_melee: false,
            flight_mouse: false,
            bindings: default_modern_bindings(),
        }
    }
}

// ---------------------------------------------------------------------------
// Single-instance guard & log rotation
// ---------------------------------------------------------------------------

pub fn is_game_running() -> bool {
    for img in ["jinx.exe", "larp.exe", "larp-znver5.exe", "larp-alderlake.exe"] {
        if let Ok(out) = hidden_cmd("tasklist")
            .args(["/FI", &format!("IMAGENAME eq {img}"), "/NH"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if text.contains(img) {
                return true;
            }
        }
    }
    false
}

pub fn rotate_play_logs(root_dir: &Path) {
    let logs = root_dir.join("logs");
    let _ = fs::create_dir_all(&logs);
    let play = logs.join("play.log");
    let one = logs.join("play-1.log");
    let two = logs.join("play-2.log");
    if play.is_file() {
        if one.is_file() {
            let _ = fs::remove_file(&two);
            let _ = fs::rename(&one, &two);
        }
        let _ = fs::rename(&play, &one);
    }
}

// ---------------------------------------------------------------------------
// Pack 1: Save Restore, Delete, Import & Screenshots Gallery
// ---------------------------------------------------------------------------

fn validate_backup_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.contains("..")
        || name.contains('\\')
        || name.contains('/')
    {
        return Err("Invalid backup name.".into());
    }
    Ok(())
}

#[tauri::command]
pub fn restore_save_backup(cfg: JinxConfig, name: String) -> Result<Vec<SaveBackup>, String> {
    validate_backup_name(&name)?;
    let root = Path::new(&cfg.runtime_dir);
    let src = root.join("backups").join(&name);
    if !src.is_dir() {
        return Err(format!("Backup '{name}' not found."));
    }
    let data_dir = root.join("data");
    if data_dir.is_dir() {
        let safety_name = Local::now().format("pre-restore-%Y%m%d-%H%M%S").to_string();
        let safety_dst = root.join("backups").join(safety_name);
        copy_dir_recursive(&data_dir, &safety_dst)?;
        fs::remove_dir_all(&data_dir).map_err(|e| format!("clear current data/: {e}"))?;
    }
    copy_dir_recursive(&src, &data_dir)?;
    Ok(list_save_backups_inner(&cfg))
}

#[tauri::command]
pub fn delete_save_backup(cfg: JinxConfig, name: String) -> Result<Vec<SaveBackup>, String> {
    validate_backup_name(&name)?;
    let target = Path::new(&cfg.runtime_dir).join("backups").join(&name);
    if target.is_dir() {
        fs::remove_dir_all(&target).map_err(|e| format!("delete backup: {e}"))?;
    }
    Ok(list_save_backups_inner(&cfg))
}

#[tauri::command]
pub fn import_saves_from_dir(
    cfg: JinxConfig,
    source_dir: String,
) -> Result<(Vec<SaveBackup>, String), String> {
    let picked = PathBuf::from(source_dir.trim());
    if !picked.is_dir() {
        return Err("Selected import folder does not exist.".into());
    }
    // Support picking either a runtime root (with data/) or the data/ folder directly
    let src = if picked.join("data").is_dir() {
        picked.join("data")
    } else {
        picked
    };
    let root = Path::new(&cfg.runtime_dir);
    let data_dir = root.join("data");
    if data_dir.is_dir() {
        let safety = Local::now().format("pre-import-%Y%m%d-%H%M%S").to_string();
        copy_dir_recursive(&data_dir, &root.join("backups").join(safety))?;
    }
    copy_dir_recursive(&src, &data_dir)?;
    Ok((
        list_save_backups_inner(&cfg),
        format!("Imported saves from {} (safety backup created).", src.display()),
    ))
}

#[tauri::command]
pub async fn list_screenshots(cfg: JinxConfig) -> Vec<ScreenshotEntry> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&cfg.runtime_dir);
        let dirs = [root.join("screenshots"), root.join("hdrcalibration")];
        let mut raw_entries: Vec<(std::time::SystemTime, PathBuf, u64)> = Vec::new();
        for dir in dirs {
            let Ok(read) = fs::read_dir(dir) else {
                continue;
            };
            for entry in read.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "jxr" | "bmp") {
                    continue;
                }
                let meta = entry.metadata().ok();
                let size_kb = meta.as_ref().map(|m| m.len() / 1024).unwrap_or(0);
                let modified = meta
                    .and_then(|m| m.modified().ok())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                raw_entries.push((modified, p, size_kb));
            }
        }
        raw_entries.sort_by(|a, b| b.0.cmp(&a.0));
        raw_entries.truncate(24);

        raw_entries
            .into_iter()
            .map(|(modified, p, size_kb)| {
                let name = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_owned();
                let ext = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let is_hdr = ext == "jxr";
                let created = {
                    let dt: chrono::DateTime<Local> = modified.into();
                    dt.format("%Y-%m-%d %H:%M").to_string()
                };
                // Inline preview for PNG/JPG under 6 MB so gallery renders instantaneously
                let data_url = if matches!(ext.as_str(), "png" | "jpg" | "jpeg") && size_kb < 6144 {
                    fs::read(&p).ok().map(|bytes| {
                        let mime = if ext == "png" { "image/png" } else { "image/jpeg" };
                        format!("data:{mime};base64,{}", encode_base64(&bytes))
                    })
                } else {
                    None
                };
                ScreenshotEntry {
                    name,
                    path: p.to_string_lossy().into_owned(),
                    size_kb,
                    created,
                    is_hdr,
                    data_url,
                }
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err("File not found.".into());
    }
    hidden_cmd("cmd")
        .args(["/C", "start", "", &path])
        .spawn()
        .map_err(|e| format!("open file: {e}"))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Pack 2: System Health Check (RAM, Pagefile/Commit, Cache Disk, Live NV Heap)
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_system_health(cfg: JinxConfig) -> SystemHealth {
    tauri::async_runtime::spawn_blocking(move || {
        let mut ram_total_gb = 0.0_f64;
        let mut commit_limit_gb = 0.0_f64;
        let mut cache_free_gb = 0.0_f64;

        let drive_root = Path::new(&cfg.runtime_dir)
            .ancestors()
            .last()
            .map(|p| p.to_string_lossy().replace('\'', "''"))
            .unwrap_or_else(|| "C:\\".into());

        let ps_mem = format!(
            "$os = Get-CimInstance Win32_OperatingSystem; \
             $di = [IO.DriveInfo]::new('{drive_root}'); \
             Write-Output ('{{0:F1}}|{{1:F1}}|{{2:F1}}' -f ($os.TotalVisibleMemorySize/1MB), ($os.TotalVirtualMemorySize/1MB), ($di.AvailableFreeSpace/1GB))"
        );
        if let Ok(out) = hidden_cmd("powershell")
            .args(["-NoProfile", "-Command", &ps_mem])
            .output()
        {
            let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 3 {
                ram_total_gb = parts[0].parse().unwrap_or(0.0);
                commit_limit_gb = parts[1].parse().unwrap_or(0.0);
                cache_free_gb = parts[2].parse().unwrap_or(0.0);
            }
        }

        // Read-only NVIDIA shader heap check (no UAC required!)
        let mut nv_shader_heap_mb: Option<u32> = None;
        let mut nv_shader_heap_status = "Not checked".to_owned();
        if let Some(exe) = resolve_runtime_exe(&cfg) {
            let exe_name = exe
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("jinx.exe")
                .to_ascii_lowercase();
            if let Ok(out) = hidden_cmd(&exe).arg("nv-profile").output() {
                let stdout = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
                let stderr = String::from_utf8_lossy(&out.stderr).to_ascii_lowercase();
                let combined = format!("{stdout}\n{stderr}");
                if combined.contains("no nvidia") || combined.contains("not nvidia") {
                    nv_shader_heap_status = "N/A (Non-NVIDIA)".into();
                } else {
                    // Prefer the line specifically matching the active executable (e.g. "jinx.exe:")
                    let prefix = format!("{exe_name}:");
                    let target_line = stdout
                        .lines()
                        .find(|l| l.trim_start().starts_with(&prefix))
                        .or_else(|| stdout.lines().find(|l| l.contains("mib") || l.contains("mb")))
                        .unwrap_or(&combined);
                    for token_pair in target_line.split_whitespace().collect::<Vec<_>>().windows(2) {
                        if matches!(token_pair[1].trim_matches(|c: char| !c.is_alphanumeric()), "mib" | "mb") {
                            if let Ok(mb) = token_pair[0].trim_matches(|c: char| !c.is_ascii_digit()).parse::<u32>() {
                                nv_shader_heap_mb = Some(mb);
                                break;
                            }
                        }
                    }
                    nv_shader_heap_status = match nv_shader_heap_mb {
                        Some(mb) if mb >= 1024 => format!("{exe_name} · {mb} MiB (Healthy)"),
                        Some(mb) => format!("{exe_name} · {mb} MiB (Below 1024 MiB)"),
                        None => format!("{exe_name} · Driver default (~512 MiB)"),
                    };
                }
            }
        }

        let game_running = is_game_running();
        let mut warnings = Vec::new();
        if commit_limit_gb > 0.0 && commit_limit_gb < 24.0 {
            warnings.push(format!(
                "Windows commit limit (RAM + pagefile) is {:.1} GB — recommend ≥ 24 GB to avoid out-of-memory during shader builds.",
                commit_limit_gb
            ));
        }
        if cache_free_gb > 0.0 && cache_free_gb < 10.0 {
            warnings.push(format!(
                "Only {:.1} GB free on the runtime drive — shader & DirectStorage caches may throttle.",
                cache_free_gb
            ));
        }
        if let Some(mb) = nv_shader_heap_mb {
            if mb < 1024 {
                warnings.push(format!(
                    "NVIDIA shader heap is {mb} MiB (target ≥ 1024 MiB on 6–8 GB cards, 2048 MiB on 12 GB+)."
                ));
            }
        }

        SystemHealth {
            ram_total_gb,
            commit_limit_gb,
            cache_free_gb,
            nv_shader_heap_mb,
            nv_shader_heap_status,
            game_running,
            warnings,
        }
    })
    .await
    .unwrap_or(SystemHealth {
        ram_total_gb: 0.0,
        commit_limit_gb: 0.0,
        cache_free_gb: 0.0,
        nv_shader_heap_mb: None,
        nv_shader_heap_status: "Unavailable".into(),
        game_running: false,
        warnings: vec![],
    })
}

// ---------------------------------------------------------------------------
// Pack 5: Multi-Monitor Enumeration & Resolution Resolution
// ---------------------------------------------------------------------------

pub fn query_monitors_sync() -> Vec<MonitorInfo> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$i = 1
foreach ($s in [System.Windows.Forms.Screen]::AllScreens) {
    $p = if ($s.Primary) { '1' } else { '0' }
    Write-Output ("$($s.DeviceName)|Monitor $i|$($s.Bounds.Width)|$($s.Bounds.Height)|$p")
    $i++
}
"#;
    let mut out = Vec::new();
    if let Ok(res) = hidden_cmd("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
    {
        for line in String::from_utf8_lossy(&res.stdout).lines() {
            let parts: Vec<&str> = line.trim().split('|').collect();
            if parts.len() == 5 {
                let width = parts[2].parse().unwrap_or(0);
                let height = parts[3].parse().unwrap_or(0);
                let primary = parts[4] == "1";
                let suffix = if primary { " · Primary" } else { "" };
                out.push(MonitorInfo {
                    device_name: parts[0].to_owned(),
                    label: format!("{} ({}×{}{})", parts[1], width, height, suffix),
                    width,
                    height,
                    primary,
                });
            }
        }
    }
    out
}

#[tauri::command]
pub async fn list_monitors() -> Vec<MonitorInfo> {
    tauri::async_runtime::spawn_blocking(query_monitors_sync)
        .await
        .unwrap_or_default()
}

pub fn resolve_monitor_resolution(monitor: &str) -> Option<String> {
    let monitors = query_monitors_sync();
    let chosen = if monitor == "primary" || monitor.trim().is_empty() {
        monitors.iter().find(|m| m.primary).or_else(|| monitors.first())
    } else {
        monitors
            .iter()
            .find(|m| m.device_name.eq_ignore_ascii_case(monitor))
            .or_else(|| monitors.iter().find(|m| m.primary))
    };
    chosen
        .filter(|m| m.width > 0 && m.height > 0)
        .map(|m| format!("{}x{}", m.width, m.height))
}

// ---------------------------------------------------------------------------
// Pack 3: In-Game Graphics Settings (data\*\settings.ini comment-preserving sync)
// ---------------------------------------------------------------------------

pub(crate) fn find_game_settings_ini(runtime_dir: &str) -> PathBuf {
    let data = Path::new(runtime_dir).join("data");
    if let Ok(entries) = fs::read_dir(&data) {
        for entry in entries.flatten() {
            let candidate = entry.path().join("settings.ini");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    data.join("7952987A").join("settings.ini")
}

/// Updates specific `(section, key, value)` pairs inside `data\*\settings.ini`
/// while preserving all comments and untouched keys. Used at launch so
/// launcher-configured F10 settings take effect without locking out the
/// in-game F10 menu via `LARP_*` environment variables.
pub fn sync_launch_settings_to_ini(runtime_dir: &str, updates: &[(&str, &str, String)]) {
    if updates.is_empty() || runtime_dir.trim().is_empty() {
        return;
    }
    let path = find_game_settings_ini(runtime_dir);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let existing = fs::read_to_string(&path).unwrap_or_else(|_| "[picture]\n\n[untested]\n".into());
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    let mut seen = std::collections::HashSet::new();

    for line in &mut lines {
        let code_part = line.split(';').next().unwrap_or("").trim();
        if let Some((k, _)) = code_part.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            if let Some((_, _, val)) = updates.iter().find(|(_, uk, _)| *uk == key) {
                *line = format!("{key} = {val}");
                seen.insert(key);
            }
        }
    }

    for (section, key, val) in updates {
        if seen.contains(*key) {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(pos) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case(&header))
        {
            lines.insert(pos + 1, format!("{key} = {val}"));
        } else {
            lines.push(String::new());
            lines.push(header);
            lines.push(format!("{key} = {val}"));
        }
    }

    let _ = fs::write(&path, lines.join("\r\n") + "\r\n");
}

#[tauri::command]
pub fn load_game_settings(cfg: JinxConfig) -> GameSettingsIni {
    let path = find_game_settings_ini(&cfg.runtime_dir);
    let mut gs = GameSettingsIni {
        found: path.is_file(),
        file_path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return gs;
    };
    for line in raw.lines() {
        let trimmed = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().to_owned();
        match key.as_str() {
            "motion_blur" => gs.motion_blur = val,
            "motion_blur_scale" => gs.motion_blur_scale = val,
            "taa" => gs.taa = val,
            "texture_detail" => gs.texture_detail = val,
            "hud_placement" => gs.hud_placement = val,
            "hud_scale" => gs.hud_scale = val,
            "exposure" => gs.exposure = val,
            "gamma" => gs.gamma = val,
            "directional_shadow_quality" => gs.directional_shadow_quality = val,
            "local_shadow_quality" => gs.local_shadow_quality = val,
            "global_illumination_quality" => gs.global_illumination_quality = val,
            "lighting_quality" => gs.lighting_quality = val,
            "reflection_quality" => gs.reflection_quality = val,
            "mirror_quality" => gs.mirror_quality = val,
            "particle_quality" => gs.particle_quality = val,
            "subsurface_scatter_quality" => gs.subsurface_scatter_quality = val,
            "language" => gs.language = val,
            _ => {}
        }
    }
    gs
}

#[tauri::command]
pub fn save_game_settings(
    cfg: JinxConfig,
    settings: GameSettingsIni,
    reset_extra_keys: Option<Vec<String>>,
) -> Result<String, String> {
    let path = find_game_settings_ini(&cfg.runtime_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create settings dir: {e}"))?;
    }
    let updates: Vec<(&str, &str, &str)> = vec![
        ("picture", "motion_blur", &settings.motion_blur),
        ("picture", "motion_blur_scale", &settings.motion_blur_scale),
        ("picture", "taa", &settings.taa),
        ("picture", "texture_detail", &settings.texture_detail),
        ("picture", "hud_placement", &settings.hud_placement),
        ("picture", "hud_scale", &settings.hud_scale),
        ("picture", "exposure", &settings.exposure),
        ("picture", "gamma", &settings.gamma),
        ("untested", "directional_shadow_quality", &settings.directional_shadow_quality),
        ("untested", "local_shadow_quality", &settings.local_shadow_quality),
        ("untested", "global_illumination_quality", &settings.global_illumination_quality),
        ("untested", "lighting_quality", &settings.lighting_quality),
        ("untested", "reflection_quality", &settings.reflection_quality),
        ("untested", "mirror_quality", &settings.mirror_quality),
        ("untested", "particle_quality", &settings.particle_quality),
        ("untested", "subsurface_scatter_quality", &settings.subsurface_scatter_quality),
        ("untested", "language", &settings.language),
    ];

    let existing = fs::read_to_string(&path).unwrap_or_else(|_| "[picture]\n\n[untested]\n".into());
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    let mut seen = std::collections::HashSet::new();

    for line in &mut lines {
        let code_part = line.split(';').next().unwrap_or("").trim();
        if let Some((k, _)) = code_part.split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            if let Some(&(_, _, val)) = updates.iter().find(|&&(_, uk, _)| uk == key) {
                *line = format!("{key} = {val}");
                seen.insert(key);
            }
        }
    }

    // Append any missing keys under their section
    for (section, key, val) in updates {
        if seen.contains(key) || val == "default" {
            continue;
        }
        let header = format!("[{section}]");
        if let Some(pos) = lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&header)) {
            lines.insert(pos + 1, format!("{key} = {val}"));
        } else {
            lines.push(String::new());
            lines.push(header);
            lines.push(format!("{key} = {val}"));
        }
    }

    fs::write(&path, lines.join("\r\n") + "\r\n").map_err(|e| format!("write settings.ini: {e}"))?;
    let resets = reset_extra_keys.unwrap_or_default();
    if !settings.extra_cvars.is_empty() || !resets.is_empty() {
        crate::presets_io::write_extra_cvars_to_ini(&cfg.runtime_dir, &settings.extra_cvars, &resets)?;
    }
    Ok(format!("Saved in-game settings to {}", path.display()))
}

// ---------------------------------------------------------------------------
// Pack 4: Keyboard & Mouse Keybind Remapper (controls.ini)
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn load_controls_ini(cfg: JinxConfig) -> ControlsConfig {
    let path = Path::new(&cfg.runtime_dir).join("controls.ini");
    let mut cc = ControlsConfig {
        exists: path.is_file(),
        file_path: path.to_string_lossy().into_owned(),
        ..Default::default()
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return cc;
    };
    for line in raw.lines() {
        let trimmed = line.split(';').next().unwrap_or("").trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "profile" => cc.profile = val.to_ascii_lowercase(),
            "sensitivity" => {
                if let Ok(f) = val.parse::<f32>() {
                    cc.sensitivity = f;
                }
            }
            "ads_sensitivity" => {
                if let Ok(f) = val.parse::<f32>() {
                    cc.ads_sensitivity = f;
                }
            }
            "invert_y" => cc.invert_y = val == "1" || val.eq_ignore_ascii_case("true"),
            "wheel_invert" => cc.wheel_invert = val == "1" || val.eq_ignore_ascii_case("true"),
            "vehicle_auto_center" => {
                cc.vehicle_auto_center = val == "1" || val.eq_ignore_ascii_case("true")
            }
            "keyboard_driving" => {
                cc.keyboard_driving = val == "1" || val.eq_ignore_ascii_case("true")
            }
            "lmb_melee" => cc.lmb_melee = val == "1" || val.eq_ignore_ascii_case("true"),
            "flight_mouse" => cc.flight_mouse = val == "1" || val.eq_ignore_ascii_case("true"),
            _ => {
                if cc.bindings.contains_key(&key) {
                    cc.bindings.insert(key, val.to_owned());
                }
            }
        }
    }
    cc
}

#[tauri::command]
pub fn save_controls_ini(cfg: JinxConfig, controls: ControlsConfig) -> Result<String, String> {
    let root = Path::new(&cfg.runtime_dir);
    if !root.is_dir() {
        return Err("Runtime Directory does not exist.".into());
    }
    let path = root.join("controls.ini");
    let b = |v: bool| if v { "1" } else { "0" };
    let mut out = String::new();
    out.push_str("; Generated by Jinx Launcher — Mouse & Keyboard controls\r\n");
    out.push_str(&format!("profile = {}\r\n", controls.profile));
    out.push_str(&format!("sensitivity = {:.2}\r\n", controls.sensitivity));
    out.push_str(&format!("ads_sensitivity = {:.2}\r\n", controls.ads_sensitivity));
    out.push_str(&format!("invert_y = {}\r\n", b(controls.invert_y)));
    out.push_str(&format!("wheel_invert = {}\r\n", b(controls.wheel_invert)));
    out.push_str(&format!("vehicle_auto_center = {}\r\n", b(controls.vehicle_auto_center)));
    out.push_str(&format!("keyboard_driving = {}\r\n", b(controls.keyboard_driving)));
    out.push_str(&format!("lmb_melee = {}\r\n", b(controls.lmb_melee)));
    out.push_str(&format!("flight_mouse = {}\r\n\r\n", b(controls.flight_mouse)));

    for (k, v) in &controls.bindings {
        if !v.trim().is_empty() {
            out.push_str(&format!("{k} = {}\r\n", v.trim()));
        }
    }
    fs::write(&path, out).map_err(|e| format!("write controls.ini: {e}"))?;
    Ok(format!("Saved keybinds to {}", path.display()))
}
