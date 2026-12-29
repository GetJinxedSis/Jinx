use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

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

#[derive(Debug, Clone)]
pub struct GpuDetails {
    pub vram_gb: f64,
    pub driver_version: String,
    pub vendor: String,
    pub arch: String,
    pub hags_enabled: bool,
}

static GPU_DETAILS_CACHE: OnceLock<GpuDetails> = OnceLock::new();

fn infer_gpu_arch(name: &str) -> (&'static str, &'static str) {
    let lc = name.to_ascii_lowercase();
    if lc.contains("nvidia") || lc.contains("geforce") || lc.contains("rtx") || lc.contains("gtx") {
        let arch = if lc.contains("5090") || lc.contains("5080") || lc.contains("5070") || lc.contains("5060") || lc.contains("5050") {
            "blackwell"
        } else if lc.contains("4090") || lc.contains("4080") || lc.contains("4070") || lc.contains("4060") || lc.contains("4050") {
            "ada"
        } else if lc.contains("3090") || lc.contains("3080") || lc.contains("3070") || lc.contains("3060") || lc.contains("3050") {
            "ampere"
        } else if lc.contains("2080") || lc.contains("2070") || lc.contains("2060") || lc.contains("1660") || lc.contains("1650") {
            "turing"
        } else {
            "nvidia"
        };
        ("nvidia", arch)
    } else if lc.contains("amd") || lc.contains("radeon") {
        let arch = if lc.contains("9070") || lc.contains("9060") {
            "rdna4"
        } else if lc.contains("7900") || lc.contains("7800") || lc.contains("7700") || lc.contains("7600") {
            "rdna3"
        } else {
            "rdna2"
        };
        ("amd", arch)
    } else if lc.contains("intel") || lc.contains("arc") {
        ("intel", "arc")
    } else {
        ("unknown", "unknown")
    }
}

pub fn cached_gpu_details() -> &'static GpuDetails {
    GPU_DETAILS_CACHE.get_or_init(|| {
        let (_, gpu_name) = crate::cached_hardware_names();
        let (vendor, arch) = infer_gpu_arch(gpu_name);
        let script = r#"
$vram = 0
$drv = ''
$regs = Get-ItemProperty 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' -ErrorAction SilentlyContinue
foreach ($r in $regs) {
  $desc = '' + $r.DriverDesc
  if ($desc -match 'NVIDIA|AMD|Radeon|Arc') {
    $q = $r.'HardwareInformation.qwMemorySize'
    if ($q -and [uint64]$q -gt $vram) {
      $vram = [uint64]$q
      if ($r.DriverVersion) { $drv = '' + $r.DriverVersion }
    }
  }
}
if ($vram -eq 0) {
  $vc = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -match 'NVIDIA|AMD|Radeon|Arc' } | Select-Object -First 1
  if ($vc) {
    if ($vc.AdapterRAM) { $vram = [uint64]$vc.AdapterRAM }
    if (-not $drv -and $vc.DriverVersion) { $drv = '' + $vc.DriverVersion }
  }
}
$hags = 0
try {
  $gd = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers' -Name HwSchMode -ErrorAction SilentlyContinue
  if ($gd -and $gd.HwSchMode -eq 2) { $hags = 1 }
} catch {}
Write-Output ("{0:F2}|{1}|{2}" -f ($vram / 1GB), $drv, $hags)
"#;
        let mut vram_gb = crate::live::detect_dxgi_gpu()
            .map(|g| g.dedicated_vram_mb as f64 / 1024.0)
            .unwrap_or(0.0);
        let mut driver_version = "Unknown".to_owned();
        let mut hags_enabled = false;
        if let Ok(out) = hidden_cmd("powershell")
            .args(["-NoProfile", "-Command", script])
            .output()
        {
            let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() == 3 {
                if vram_gb <= 0.1 {
                    vram_gb = parts[0].parse().unwrap_or(0.0);
                }
                let raw_drv = parts[1].trim();
                if !raw_drv.is_empty() {
                    let segs: Vec<&str> = raw_drv.split('.').collect();
                    if vendor == "nvidia" && segs.len() == 4 && segs[3].len() == 4 {
                        let d_tail = segs[2].chars().last().unwrap_or('5');
                        driver_version = format!("{}{}.{}", d_tail, &segs[3][..2], &segs[3][2..]);
                    } else {
                        driver_version = raw_drv.to_owned();
                    }
                }
                hags_enabled = parts[2].trim() == "1";
            }
        }
        GpuDetails {
            vram_gb,
            driver_version,
            vendor: vendor.to_owned(),
            arch: arch.to_owned(),
            hags_enabled,
        }
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemHealth {
    pub ram_total_gb: f64,
    pub commit_limit_gb: f64,
    pub pagefile_growth_gb: f64,
    pub effective_commit_gb: f64,
    pub cache_free_gb: f64,
    pub vram_gb: f64,
    pub vram_dedicated_mb: u64,
    pub vram_budget_mb: Option<u64>,
    pub driver_version: String,
    pub driver_warning: Option<String>,
    pub gpu_vendor: String,
    pub gpu_arch: String,
    pub hags_enabled: bool,
    pub nv_shader_heap_mb: Option<u32>,
    pub nv_shader_heap_target_mb: u32,
    pub nv_shader_heap_status: String,
    pub wddm_vram_mode: String,
    pub wddm_vram_status: String,
    pub wddm_vram_reboot_pending: bool,
    pub wddm_vram_eligible: bool,
    pub vbs_enabled: bool,
    pub hvci_enabled: bool,
    pub power_plan_name: String,
    pub power_saver_active: bool,
    pub large_pages_granted: bool,
    pub large_pages_status: String,
    pub game_running: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFolderInfo {
    pub id: String,
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub size_mb: f64,
    pub file_count: usize,
    pub protected: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInspection {
    pub cache_root: String,
    pub total_size_mb: f64,
    pub folders: Vec<CacheFolderInfo>,
    pub has_created_pipelines: bool,
    pub has_created_shaders: bool,
    pub viccert_path: Option<String>,
    pub viccert_summary: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViseItem {
    pub kind: String,
    pub name: String,
    pub enabled: bool,
    pub size_kb: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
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
    pub enabled: bool,
    pub profile: String,
    pub sensitivity: f32,
    pub ads_sensitivity: f32,
    pub invert_y: bool,
    pub wheel_invert: bool,
    pub vehicle_auto_center: String,
    pub keyboard_driving: bool,
    pub lmb_melee: bool,
    pub flight_mouse: bool,
    pub bindings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingsConfigDto {
    pub exists: bool,
    pub file_path: String,
    pub scheme: String,
    pub sensitivity: f32,
    pub aim_sensitivity: f32,
    pub invert_y: bool,
    pub native_aim: bool,
    pub menu_mouse: bool,
    pub buttons: BTreeMap<String, String>,
    pub action_rules: String,
    pub rule_count: usize,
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
            enabled: true,
            profile: "modern".into(),
            sensitivity: 1.0,
            ads_sensitivity: 1.0,
            invert_y: false,
            wheel_invert: false,
            vehicle_auto_center: "auto".into(),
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

/// Preserves user graphics/overlay settings files inside `data/` across a
/// save-backup restore so restoring an older save snapshot never silently
/// reverts `settings.ini`, `menu_style.ini`, or `jinx-user-presets.ini`.
fn collect_preserved_data_configs(data_dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut kept = Vec::new();
    let presets = data_dir.join("jinx-user-presets.ini");
    if let Ok(bytes) = fs::read(&presets) {
        kept.push((PathBuf::from("jinx-user-presets.ini"), bytes));
    }
    if let Ok(entries) = fs::read_dir(data_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let Some(folder) = p.file_name() else {
                continue;
            };
            for fname in ["settings.ini", "menu_style.ini"] {
                let candidate = p.join(fname);
                if let Ok(bytes) = fs::read(&candidate) {
                    kept.push((PathBuf::from(folder).join(fname), bytes));
                }
            }
        }
    }
    kept
}

fn restore_save_backup_in_dir(root: &Path, name: &str) -> Result<(), String> {
    validate_backup_name(name)?;
    let src = root.join("backups").join(name);
    if !src.is_dir() {
        return Err(format!("Backup '{name}' not found."));
    }
    let data_dir = root.join("data");
    let preserved = if data_dir.is_dir() {
        collect_preserved_data_configs(&data_dir)
    } else {
        Vec::new()
    };
    if data_dir.is_dir() {
        let safety_name = Local::now().format("pre-restore-%Y%m%d-%H%M%S").to_string();
        let safety_dst = root.join("backups").join(safety_name);
        copy_dir_recursive(&data_dir, &safety_dst)?;
        fs::remove_dir_all(&data_dir).map_err(|e| format!("clear current data/: {e}"))?;
    }
    copy_dir_recursive(&src, &data_dir)?;
    for (rel, bytes) in preserved {
        let dst = data_dir.join(&rel);
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(&dst, bytes).map_err(|e| format!("preserve {}: {e}", rel.display()))?;
    }
    Ok(())
}

#[tauri::command]
pub fn restore_save_backup(cfg: JinxConfig, name: String) -> Result<Vec<SaveBackup>, String> {
    let root = Path::new(&cfg.runtime_dir);
    restore_save_backup_in_dir(root, &name)?;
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
    let (user_dir, storage_dir) = crate::saves::resolve_picked_save_folder(&picked)?;
    let label = picked
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("folder")
        .to_owned();
    let res = crate::saves::import_full_save_inner(&cfg, &user_dir, storage_dir.as_deref(), &label)?;
    Ok((res.backups, res.message))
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct WddmVramState {
    mode: String,
    status: String,
    reboot_pending: bool,
    eligible: bool,
}

/// Exact Windows `dxgmms2.sys` local VRAM budget formula:
/// `frag = min(dedicated * frag_pct / 100, max_frag_mb)`
/// `cap  = min(dedicated * cap_pct  / 100, max_cap_mb)`
/// `budget = dedicated - frag - cap`
/// Defaults in `dxgmms2.sys`: 10% / 5% capped at 512 / 256 MiB (32 MiB floor).
fn expected_wddm_local_budget_mb(
    dedicated_mb: u64,
    frag_pct: Option<u32>,
    cap_pct: Option<u32>,
    max_frag_mb: Option<u32>,
    max_cap_mb: Option<u32>,
) -> u64 {
    let fp = u64::from(frag_pct.unwrap_or(10).min(50));
    let cp = u64::from(cap_pct.unwrap_or(5).min(50));
    let mf = u64::from(max_frag_mb.unwrap_or(512).max(32));
    let mc = u64::from(max_cap_mb.unwrap_or(256).max(32));
    let frag = (dedicated_mb.saturating_mul(fp) / 100).min(mf);
    let cap = (dedicated_mb.saturating_mul(cp) / 100).min(mc);
    dedicated_mb.saturating_sub(frag).saturating_sub(cap)
}

fn classify_wddm_vram_state(
    dedicated_mb: u64,
    live_budget_mb: Option<u64>,
    frag_pct: Option<u32>,
    cap_pct: Option<u32>,
    max_frag_mb: Option<u32>,
    max_cap_mb: Option<u32>,
) -> WddmVramState {
    let eligible = dedicated_mb >= 2048;
    let mode = if (frag_pct.is_none()
        && cap_pct.is_none()
        && max_frag_mb.is_none()
        && max_cap_mb.is_none())
        || (frag_pct == Some(10)
            && cap_pct == Some(5)
            && matches!(max_frag_mb, None | Some(512))
            && matches!(max_cap_mb, None | Some(256)))
    {
        "default"
    } else if frag_pct == Some(4)
        && cap_pct == Some(2)
        && matches!(max_frag_mb, None | Some(256))
        && matches!(max_cap_mb, None | Some(128))
    {
        "balanced"
    } else if frag_pct == Some(2)
        && cap_pct == Some(1)
        && matches!(max_frag_mb, None | Some(128))
        && matches!(max_cap_mb, None | Some(64))
    {
        "aggressive"
    } else if frag_pct == Some(1)
        && cap_pct == Some(0)
        && matches!(max_frag_mb, None | Some(64))
        && matches!(max_cap_mb, None | Some(0))
    {
        "ultra"
    } else {
        "custom"
    };

    let label = match mode {
        "default" => "Windows Default (10% / 5%)".to_owned(),
        "balanced" => "Balanced (4% / 2%)".to_owned(),
        "aggressive" => "Aggressive (2% / 1%)".to_owned(),
        "ultra" => "Ultra Experimental (1% / 0%)".to_owned(),
        _ => format!(
            "Custom ({}% / {}%)",
            frag_pct.unwrap_or(10),
            cap_pct.unwrap_or(5)
        ),
    };

    let status = if !eligible {
        "N/A (Requires >= 2 GB dedicated GPU)".to_owned()
    } else if let Some(live) = live_budget_mb {
        format!("{label} \u{00B7} {live} / {dedicated_mb} MiB live")
    } else {
        label
    };

    let reboot_pending = if let (true, Some(live)) = (eligible, live_budget_mb) {
        let default_exp = expected_wddm_local_budget_mb(dedicated_mb, None, None, None, None);
        let cfg_exp = expected_wddm_local_budget_mb(
            dedicated_mb,
            frag_pct,
            cap_pct,
            max_frag_mb,
            max_cap_mb,
        );
        // Registry raises budget above stock, yet live DXGI is still at/below stock default;
        // OR registry lowers/reverts budget below the currently booted live DXGI budget.
        (cfg_exp > default_exp.saturating_add(48) && live <= default_exp.saturating_add(24))
            || (cfg_exp.saturating_add(48) < live)
    } else {
        false
    };

    WddmVramState {
        mode: mode.to_owned(),
        status,
        reboot_pending,
        eligible,
    }
}

/// Computes additional Windows pagefile growth headroom (GB) matching crates/larp-gpu/src/commit_growth.rs.
pub(crate) fn compute_pagefile_growth_gb(
    ram_total_gb: f64,
    commit_limit_gb: f64,
    paging_files_raw: &str,
    sys_vol_total_gb: f64,
    sys_vol_free_gb: f64,
) -> f64 {
    if ram_total_gb <= 0.0 || sys_vol_total_gb <= 0.0 {
        return 0.0;
    }
    let current_pf_gb = (commit_limit_gb - ram_total_gb).max(0.0);
    let mut max_pf_gb = 0.0_f64;
    let mut saw_any = false;

    for entry in paging_files_raw.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        saw_any = true;
        let parts: Vec<&str> = entry.split_whitespace().collect();
        let max_mb = parts.get(2).and_then(|s| s.parse::<u64>().ok()).unwrap_or(0);
        if max_mb > 0 {
            max_pf_gb += max_mb as f64 / 1024.0;
        } else {
            let cap = (ram_total_gb * 3.0).max(4.0).min(sys_vol_total_gb / 8.0);
            max_pf_gb += cap;
        }
    }
    if !saw_any {
        return 0.0;
    }
    let disk_room_gb = (sys_vol_free_gb - 8.0).max(0.0);
    (max_pf_gb - current_pf_gb).max(0.0).min(disk_room_gb)
}

pub(crate) fn evaluate_driver_warning(vendor: &str, driver_version: &str) -> Option<String> {
    if vendor.eq_ignore_ascii_case("nvidia") && driver_version.trim().starts_with("621.") {
        Some(format!(
            "NVIDIA {driver_version} detected — community telemetry shows elevated DLSS Frame Generation driver crashes on 621.xx compared to 617.42. Consider 617.42 if using DLSS FG."
        ))
    } else {
        None
    }
}

pub fn get_system_health_sync(cfg: &JinxConfig) -> SystemHealth {
    let mut ram_total_gb = 0.0_f64;
    let mut commit_limit_gb = 0.0_f64;
    let mut cache_free_gb = 0.0_f64;
    let mut sys_vol_total_gb = 0.0_f64;
    let mut sys_vol_free_gb = 0.0_f64;
    let mut paging_files_raw = String::new();

    let drive_root = Path::new(&cfg.runtime_dir)
        .ancestors()
        .last()
        .map(|p| p.to_string_lossy().replace('\'', "''"))
        .unwrap_or_else(|| "C:\\".into());

    let mut vbs_enabled = false;
    let mut hvci_enabled = false;
    let mut power_plan_name = "Unknown".to_owned();
    let mut power_saver_active = false;
    let mut large_pages_granted = false;
    let mut large_pages_status = "Not checked".to_owned();
    let mut wddm_frag_pct: Option<u32> = None;
    let mut wddm_cap_pct: Option<u32> = None;
    let mut wddm_max_frag_mb: Option<u32> = None;
    let mut wddm_max_cap_mb: Option<u32> = None;

    let ps_mem = format!(
        "$os = Get-CimInstance Win32_OperatingSystem; \
         $di = [IO.DriveInfo]::new('{drive_root}'); \
         $sysDrv = ($env:SystemDrive.TrimEnd('\\') + '\\'); \
         $sysDi = [IO.DriveInfo]::new($sysDrv); \
         $pfRaw = ''; \
         try {{ $pf = (Get-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management' -Name PagingFiles -ErrorAction Stop).PagingFiles; $pfRaw = (@($pf) -join ';') -replace '\\|','/' }} catch {{}}; \
         $vbs = 0; $hvci = 0; \
         try {{ $dg = Get-CimInstance -Namespace root\\Microsoft\\Windows\\DeviceGuard -ClassName Win32_DeviceGuard -ErrorAction Stop; if ($dg.VirtualizationBasedSecurityStatus -eq 2) {{ $vbs = 1 }}; if ($dg.SecurityServicesRunning -contains 2) {{ $hvci = 1 }} }} catch {{}}; \
         if ($hvci -eq 0) {{ try {{ $hKey = Get-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\DeviceGuard\\Scenarios\\HypervisorEnforcedCodeIntegrity' -ErrorAction Stop; if ($hKey.Enabled -eq 1) {{ $hvci = 1 }} }} catch {{}} }}; \
         $schemeLine = (powercfg /getactivescheme 2>$null | Out-String).Trim(); \
         $pName = 'Unknown'; $pSaver = 0; \
         if ($schemeLine -match '\\((.+?)\\)\\s*$') {{ $pName = $Matches[1] }}; \
         if ($schemeLine -match 'a1841308-3541-4fab-bc81-f71556f20b4a' -or $pName -match '(?i)power saver') {{ $pSaver = 1 }}; \
         $privOut = (whoami /priv 2>$null | Out-String); \
         $lp = 0; $lpStat = 'Not granted'; \
         if ($privOut -match 'SeLockMemoryPrivilege') {{ $lp = 1; if ($privOut -match 'SeLockMemoryPrivilege.*Enabled') {{ $lpStat = 'Active' }} else {{ $lpStat = 'Granted (enabled when elevated)' }} }} \
         else {{ $isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); if (-not $isAdmin) {{ $lpStat = 'Not visible (standard token)' }} }}; \
         $mm = $null; try {{ $mm = Get-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\MemoryManager' -ErrorAction Stop }} catch {{}}; \
         $mmF  = if ($mm -and $null -ne $mm.PSObject.Properties['VideoMemoryFragmentationBuffer']) {{ $mm.VideoMemoryFragmentationBuffer }} else {{ '' }}; \
         $mmC  = if ($mm -and $null -ne $mm.PSObject.Properties['ProcessBudgetCapBuffer']) {{ $mm.ProcessBudgetCapBuffer }} else {{ '' }}; \
         $mmMF = if ($mm -and $null -ne $mm.PSObject.Properties['MaxVideoMemoryFragmentationBuffer']) {{ $mm.MaxVideoMemoryFragmentationBuffer }} else {{ '' }}; \
         $mmMC = if ($mm -and $null -ne $mm.PSObject.Properties['MaxProcessBudgetCapBuffer']) {{ $mm.MaxProcessBudgetCapBuffer }} else {{ '' }}; \
         $pNameClean = $pName -replace '\\|','/'; \
         Write-Output ('{{0:F1}}|{{1:F1}}|{{2:F1}}|{{3}}|{{4}}|{{5}}|{{6}}|{{7}}|{{8}}|{{9}}|{{10}}|{{11}}|{{12}}|{{13:F1}}|{{14:F1}}|{{15}}' -f ($os.TotalVisibleMemorySize/1MB), ($os.TotalVirtualMemorySize/1MB), ($di.AvailableFreeSpace/1GB), $vbs, $hvci, $pNameClean, $pSaver, $lp, $lpStat, $mmF, $mmC, $mmMF, $mmMC, ($sysDi.TotalSize/1GB), ($sysDi.AvailableFreeSpace/1GB), $pfRaw)"
    );
    if let Ok(out) = hidden_cmd("powershell")
        .args(["-NoProfile", "-Command", &ps_mem])
        .output()
    {
        let line = String::from_utf8_lossy(&out.stdout).lines().last().unwrap_or("").trim().to_owned();
        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() >= 9 {
            ram_total_gb = parts[0].parse().unwrap_or(0.0);
            commit_limit_gb = parts[1].parse().unwrap_or(0.0);
            cache_free_gb = parts[2].parse().unwrap_or(0.0);
            vbs_enabled = parts[3] == "1";
            hvci_enabled = parts[4] == "1";
            power_plan_name = parts[5].to_owned();
            power_saver_active = parts[6] == "1";
            large_pages_granted = parts[7] == "1";
            large_pages_status = parts[8].to_owned();
            if parts.len() >= 13 {
                wddm_frag_pct = parts[9].trim().parse().ok();
                wddm_cap_pct = parts[10].trim().parse().ok();
                wddm_max_frag_mb = parts[11].trim().parse().ok();
                wddm_max_cap_mb = parts[12].trim().parse().ok();
            }
            if parts.len() >= 16 {
                sys_vol_total_gb = parts[13].trim().parse().unwrap_or(0.0);
                sys_vol_free_gb = parts[14].trim().parse().unwrap_or(0.0);
                paging_files_raw = parts[15].trim().to_owned();
            }
        }
    }

    let pagefile_growth_gb = compute_pagefile_growth_gb(
        ram_total_gb,
        commit_limit_gb,
        &paging_files_raw,
        sys_vol_total_gb,
        sys_vol_free_gb,
    );
    let effective_commit_gb = (commit_limit_gb + pagefile_growth_gb).max(commit_limit_gb);

    let gpu = cached_gpu_details();
    let nv_shader_heap_target_mb: u32 = if gpu.vram_gb > 0.0 && gpu.vram_gb < 9.5 { 1024 } else { 2048 };

    let mut nv_shader_heap_mb: Option<u32> = None;
    let mut nv_shader_heap_status = "Not checked".to_owned();
    if let Some(exe) = resolve_runtime_exe(cfg) {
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
                    Some(mb) if mb >= nv_shader_heap_target_mb => format!("{exe_name}: {mb} MiB (Healthy)"),
                    Some(mb) => format!("{exe_name}: {mb} MiB (Below {nv_shader_heap_target_mb} MiB)"),
                    None => format!("{exe_name}: Driver default (~512 MiB)"),
                };
            }
        }
    }

    let game_running = is_game_running();
    let driver_warning = evaluate_driver_warning(&gpu.vendor, &gpu.driver_version);
    let mut warnings = Vec::new();
    if effective_commit_gb > 0.0 && effective_commit_gb < 24.0 {
        warnings.push(format!(
            "Windows effective commit headroom (RAM + growable pagefile) is {:.1} GB — recommend >= 24 GB to avoid out-of-memory during shader builds.",
            effective_commit_gb
        ));
    }
    if let Some(ref dw) = driver_warning {
        let fg_lc = cfg.settings.frame_gen.trim().to_ascii_lowercase();
        if !fg_lc.is_empty() && fg_lc != "off" && fg_lc != "default" {
            warnings.push(dw.clone());
        }
    }
    if cache_free_gb > 0.0 && cache_free_gb < 10.0 {
        warnings.push(format!(
            "Only {:.1} GB free on the runtime drive — shader & DirectStorage caches may throttle.",
            cache_free_gb
        ));
    }
    if let Some(mb) = nv_shader_heap_mb {
        if mb < nv_shader_heap_target_mb {
            warnings.push(format!(
                "NVIDIA shader heap is {mb} MiB (below {nv_shader_heap_target_mb} MiB target for {:.1} GB VRAM).",
                gpu.vram_gb
            ));
        }
    }
    if gpu.vendor == "nvidia" && !gpu.hags_enabled {
        warnings.push(
            "Hardware-Accelerated GPU Scheduling (HAGS) is OFF — Windows requires HAGS ON for NVIDIA DLSS Frame Generation.".into(),
        );
    }
    if hvci_enabled {
        warnings.push(
            "Memory Integrity (HVCI) is ON — can add measurable CPU overhead during shader compilation and gameplay.".into(),
        );
    } else if vbs_enabled {
        warnings.push(
            "Virtualization-Based Security (VBS) is active — may add slight CPU overhead.".into(),
        );
    }
    if power_saver_active {
        warnings.push(format!(
            "Windows power plan is set to '{power_plan_name}' — switch to Balanced or High Performance to avoid CPU clock throttling."
        ));
    }

    let dxgi = crate::live::detect_dxgi_gpu();
    let vram_dedicated_mb = dxgi
        .map(|g| g.dedicated_vram_mb)
        .filter(|&m| m > 0)
        .unwrap_or_else(|| (gpu.vram_gb * 1024.0).round() as u64);
    let vram_budget_mb = dxgi.and_then(|g| g.local_budget_mb);
    let wddm_vram = classify_wddm_vram_state(
        vram_dedicated_mb,
        vram_budget_mb,
        wddm_frag_pct,
        wddm_cap_pct,
        wddm_max_frag_mb,
        wddm_max_cap_mb,
    );

    SystemHealth {
        ram_total_gb,
        commit_limit_gb,
        pagefile_growth_gb,
        effective_commit_gb,
        cache_free_gb,
        vram_gb: gpu.vram_gb,
        vram_dedicated_mb,
        vram_budget_mb,
        driver_version: gpu.driver_version.clone(),
        driver_warning,
        gpu_vendor: gpu.vendor.clone(),
        gpu_arch: gpu.arch.clone(),
        hags_enabled: gpu.hags_enabled,
        nv_shader_heap_mb,
        nv_shader_heap_target_mb,
        nv_shader_heap_status,
        wddm_vram_mode: wddm_vram.mode,
        wddm_vram_status: wddm_vram.status,
        wddm_vram_reboot_pending: wddm_vram.reboot_pending,
        wddm_vram_eligible: wddm_vram.eligible,
        vbs_enabled,
        hvci_enabled,
        power_plan_name,
        power_saver_active,
        large_pages_granted,
        large_pages_status,
        game_running,
        warnings,
    }
}

#[tauri::command]
pub async fn get_system_health(cfg: JinxConfig) -> SystemHealth {
    tauri::async_runtime::spawn_blocking(move || get_system_health_sync(&cfg))
        .await
        .unwrap_or(SystemHealth {
            ram_total_gb: 0.0,
            commit_limit_gb: 0.0,
            pagefile_growth_gb: 0.0,
            effective_commit_gb: 0.0,
            cache_free_gb: 0.0,
            vram_gb: 0.0,
            vram_dedicated_mb: 0,
            vram_budget_mb: None,
            driver_version: "Unknown".into(),
            driver_warning: None,
            gpu_vendor: "unknown".into(),
            gpu_arch: "unknown".into(),
            hags_enabled: false,
            nv_shader_heap_mb: None,
            nv_shader_heap_target_mb: 2048,
            nv_shader_heap_status: "Unavailable".into(),
            wddm_vram_mode: "default".into(),
            wddm_vram_status: "Unavailable".into(),
            wddm_vram_reboot_pending: false,
            wddm_vram_eligible: false,
            vbs_enabled: false,
            hvci_enabled: false,
            power_plan_name: "Unknown".into(),
            power_saver_active: false,
            large_pages_granted: false,
            large_pages_status: "Unavailable".into(),
            game_running: false,
            warnings: vec![],
        })
}

fn dir_stats(path: &Path) -> (u64, usize) {
    let Ok(entries) = fs::read_dir(path) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut files = 0usize;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            files += 1;
        } else if p.is_dir() {
            let (b, f) = dir_stats(&p);
            bytes += b;
            files += f;
        }
    }
    (bytes, files)
}

/// Strictly read-only inspection of cache/ subdirectories and optional translations.viccert.
#[tauri::command]
pub async fn inspect_cache_state(cfg: JinxConfig) -> CacheInspection {
    tauri::async_runtime::spawn_blocking(move || {
        let root = Path::new(&cfg.runtime_dir);
        let cache_root = root.join("cache");
        let pipelines_dir = cache_root.join("pipelines");
        let has_created_pipelines = pipelines_dir.join("created-pipelines.bin").is_file();
        let has_created_shaders = pipelines_dir.join("created-shaders.bin").is_file();

        let specs = [
            ("shaders", "Shader Translation Cache (VSH4)", false, "Translated DXIL shaders — rebuilds automatically when cleared"),
            ("pipelines", "Compiled D3D12 Pipeline Blobs", has_created_pipelines, "Per-driver PSO blobs (created-pipelines.bin is always preserved)"),
            ("dstorage", "DirectStorage Cache", true, "Protected streaming staging cache ��� never auto-deleted"),
            ("images", "Converted Title Images", true, "Protected converted texture/image cache — never auto-deleted"),
        ];

        let mut folders = Vec::with_capacity(specs.len());
        let mut total_bytes = 0u64;
        for (id, label, protected, note) in specs {
            let dir = cache_root.join(id);
            let exists = dir.is_dir();
            let (bytes, file_count) = if exists { dir_stats(&dir) } else { (0, 0) };
            total_bytes += bytes;
            folders.push(CacheFolderInfo {
                id: id.to_owned(),
                label: label.to_owned(),
                path: dir.to_string_lossy().into_owned(),
                exists,
                size_mb: (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0,
                file_count,
                protected,
                note: note.to_owned(),
            });
        }

        let viccert_candidates = [
            root.join("bin").join("translations.viccert"),
            cache_root.join("translations.viccert"),
            cache_root.join("shaders").join("translations.viccert"),
        ];
        let viccert_path = viccert_candidates.into_iter().find(|p| p.is_file());
        let viccert_summary = match (&viccert_path, resolve_runtime_exe(&cfg)) {
            (Some(cert), Some(exe)) => hidden_cmd(&exe)
                .args(["shader-cert", "inspect"])
                .arg(cert)
                .output()
                .ok()
                .and_then(|o| {
                    let stdout = String::from_utf8_lossy(&o.stdout).trim().to_owned();
                    let stderr = String::from_utf8_lossy(&o.stderr).trim().to_owned();
                    let combined = if !stdout.is_empty() { stdout } else { stderr };
                    combined
                        .lines()
                        .find(|l| l.contains("shader-cert inspect:") || !l.trim().is_empty())
                        .map(|l| l.trim().to_owned())
                }),
            _ => None,
        };

        CacheInspection {
            cache_root: cache_root.to_string_lossy().into_owned(),
            total_size_mb: (total_bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0,
            folders,
            has_created_pipelines,
            has_created_shaders,
            viccert_path: viccert_path.map(|p| p.to_string_lossy().into_owned()),
            viccert_summary,
        }
    })
    .await
    .unwrap_or(CacheInspection {
        cache_root: String::new(),
        total_size_mb: 0.0,
        folders: vec![],
        has_created_pipelines: false,
        has_created_shaders: false,
        viccert_path: None,
        viccert_summary: None,
    })
}

#[tauri::command]
pub async fn add_defender_exclusion(cfg: JinxConfig) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if cfg.runtime_dir.trim().is_empty() {
            return Err("Runtime Directory is not configured.".into());
        }
        let target = Path::new(&cfg.runtime_dir).join("cache").join("pipelines");
        let _ = fs::create_dir_all(&target);
        let target_str = target.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-Command',\"Add-MpPreference -ExclusionPath '{target_str}'\") -Verb RunAs -WindowStyle Hidden -Wait -PassThru; if ($p.ExitCode -ne 0) {{ throw 'Exit ' + $p.ExitCode }}; Write-Output 'Excluded cache\\pipelines from Windows Defender.'"
        );
        let out = hidden_cmd("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to request elevation: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() { "Defender exclusion failed.".into() } else { err });
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn fix_pagefile() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let inner = [
            "$ErrorActionPreference='Stop'",
            "$os = Get-CimInstance Win32_OperatingSystem",
            "$ramMib = [int64]($os.TotalVisibleMemorySize / 1024)",
            "$init = [int][Math]::Min(32768, [Math]::Max(16384, 32768 - $ramMib))",
            "$max  = [int][Math]::Max($init, 32768)",
            "$drv  = $env:SystemDrive.TrimEnd('\\')",
            "$freeMib = [int64]([IO.DriveInfo]::new($drv + '\\').AvailableFreeSpace / 1MB)",
            "$needMib = $max + 8192",
            "if ($freeMib -lt $needMib) { throw \"Not enough free space on $drv ($freeMib MiB free, need $needMib MiB for $init-$max MiB pagefile + 8 GiB margin).\" }",
            "$cs = Get-CimInstance Win32_ComputerSystem",
            "if ($cs.AutomaticManagedPagefile) { Set-CimInstance -InputObject $cs -Property @{ AutomaticManagedPagefile = $false } | Out-Null }",
            "$key = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management'",
            "$existing = @()",
            "try { $existing = @((Get-ItemProperty -Path $key -Name PagingFiles -ErrorAction Stop).PagingFiles) } catch {}",
            "$kept = @($existing | Where-Object { $_ -and ($_ -notmatch ('^(?i)' + [regex]::Escape($drv) + '\\\\')) })",
            "$target = \"$drv\\pagefile.sys $init $max\"",
            "$merged = @($target) + $kept",
            "Set-ItemProperty -Path $key -Name PagingFiles -Type MultiString -Value $merged",
            "\"Pagefile set to $init-$max MiB on $drv — reboot Windows once to apply.\"",
        ]
        .join("\n");
        let tmp = std::env::temp_dir().join(format!(
            "jinx-pf-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let tmp_str = tmp.to_string_lossy().replace('\'', "''");
        let wrapped = format!(
            "try {{ $m = & {{ {inner} }}; Set-Content -Path '{tmp_str}' -Value $m -Encoding UTF8 }} catch {{ Set-Content -Path '{tmp_str}' -Value ('ERR:' + $_.Exception.Message) -Encoding UTF8; exit 1 }}"
        );
        let utf16: Vec<u8> = wrapped.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let enc = encode_base64(&utf16);
        let launch = format!(
            "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-EncodedCommand','{enc}') -Verb RunAs -Wait -PassThru; exit $p.ExitCode"
        );
        let out = hidden_cmd("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &launch])
            .output()
            .map_err(|e| format!("Failed to request elevation: {e}"))?;
        let msg = fs::read_to_string(&tmp).unwrap_or_default().trim().to_owned();
        let _ = fs::remove_file(&tmp);
        if !out.status.success() || msg.starts_with("ERR:") {
            let clean = msg.strip_prefix("ERR:").unwrap_or(&msg).trim().to_owned();
            if !clean.is_empty() {
                return Err(clean);
            }
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() { "Pagefile update failed or was cancelled.".into() } else { err });
        }
        Ok(if msg.is_empty() { "Pagefile updated — reboot Windows once to apply.".into() } else { msg })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn grant_large_pages() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let user_sid = hidden_cmd("powershell")
            .args(["-NoProfile", "-Command", "[Security.Principal.WindowsIdentity]::GetCurrent().User.Value"])
            .output()
            .map_err(|e| format!("Failed to read user SID: {e}"))?;
        let sid = String::from_utf8_lossy(&user_sid.stdout).trim().to_owned();
        if sid.is_empty() || !sid.starts_with("S-1-") {
            return Err("Could not resolve current Windows user SID.".into());
        }
        let sid_esc = sid.replace('\'', "''");
        let tmp = std::env::temp_dir().join(format!(
            "jinx-lp-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let tmp_str = tmp.to_string_lossy().replace('\'', "''");
        let cs = [
            "using System;",
            "using System.Runtime.InteropServices;",
            "using System.Security.Principal;",
            "public static class LsaGrant {",
            "    [StructLayout(LayoutKind.Sequential)]",
            "    struct LSA_UNICODE_STRING { public ushort Length; public ushort MaximumLength; public IntPtr Buffer; }",
            "    [StructLayout(LayoutKind.Sequential)]",
            "    struct LSA_OBJECT_ATTRIBUTES { public uint Length; public IntPtr RootDirectory; public IntPtr ObjectName; public uint Attributes; public IntPtr SecurityDescriptor; public IntPtr SecurityQualityOfService; }",
            "    [DllImport(\"advapi32.dll\")] static extern uint LsaOpenPolicy(IntPtr sys, ref LSA_OBJECT_ATTRIBUTES oa, uint access, out IntPtr handle);",
            "    [DllImport(\"advapi32.dll\")] static extern uint LsaAddAccountRights(IntPtr handle, IntPtr sid, ref LSA_UNICODE_STRING right, uint count);",
            "    [DllImport(\"advapi32.dll\")] static extern uint LsaClose(IntPtr handle);",
            "    [DllImport(\"advapi32.dll\")] static extern uint LsaNtStatusToWinError(uint status);",
            "    public static void Grant(string sidStr, string priv) {",
            "        var oa = new LSA_OBJECT_ATTRIBUTES(); oa.Length = (uint)Marshal.SizeOf(oa);",
            "        IntPtr pol; uint st = LsaOpenPolicy(IntPtr.Zero, ref oa, 0x00000800 | 0x00000010, out pol);",
            "        if (st != 0) throw new Exception(\"LsaOpenPolicy failed: Win32 \" + LsaNtStatusToWinError(st));",
            "        IntPtr sidPtr = IntPtr.Zero; IntPtr privBuf = IntPtr.Zero;",
            "        try {",
            "            var sidObj = new SecurityIdentifier(sidStr);",
            "            byte[] bytes = new byte[sidObj.BinaryLength]; sidObj.GetBinaryForm(bytes, 0);",
            "            sidPtr = Marshal.AllocHGlobal(bytes.Length); Marshal.Copy(bytes, 0, sidPtr, bytes.Length);",
            "            privBuf = Marshal.StringToHGlobalUni(priv);",
            "            var u = new LSA_UNICODE_STRING { Length = (ushort)(priv.Length * 2), MaximumLength = (ushort)((priv.Length + 1) * 2), Buffer = privBuf };",
            "            st = LsaAddAccountRights(pol, sidPtr, ref u, 1);",
            "            if (st != 0) throw new Exception(\"LsaAddAccountRights failed: Win32 \" + LsaNtStatusToWinError(st));",
            "        } finally {",
            "            if (privBuf != IntPtr.Zero) Marshal.FreeHGlobal(privBuf);",
            "            if (sidPtr != IntPtr.Zero) Marshal.FreeHGlobal(sidPtr);",
            "            LsaClose(pol);",
            "        }",
            "    }",
            "}",
        ]
        .join("\n");
        let cs_b64 = encode_base64(cs.as_bytes());
        let wrapped = format!(
            "try {{ $src = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{cs_b64}')); Add-Type -TypeDefinition $src; [LsaGrant]::Grant('{sid_esc}', 'SeLockMemoryPrivilege'); Set-Content -Path '{tmp_str}' -Value 'Granted SeLockMemoryPrivilege (2 MiB Large Pages) — sign out/in or reboot once to activate.' -Encoding UTF8 }} catch {{ Set-Content -Path '{tmp_str}' -Value ('ERR:' + $_.Exception.Message) -Encoding UTF8; exit 1 }}"
        );
        let utf16: Vec<u8> = wrapped.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let enc = encode_base64(&utf16);
        let launch = format!(
            "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-EncodedCommand','{enc}') -Verb RunAs -Wait -PassThru; exit $p.ExitCode"
        );
        let out = hidden_cmd("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &launch])
            .output()
            .map_err(|e| format!("Failed to request elevation: {e}"))?;
        let msg = fs::read_to_string(&tmp).unwrap_or_default().trim().to_owned();
        let _ = fs::remove_file(&tmp);
        if !out.status.success() || msg.starts_with("ERR:") {
            let clean = msg.strip_prefix("ERR:").unwrap_or(&msg).trim().to_owned();
            if !clean.is_empty() {
                return Err(clean);
            }
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() { "Large Pages grant failed or was cancelled.".into() } else { err });
        }
        Ok(if msg.is_empty() { "Granted SeLockMemoryPrivilege — sign out/in or reboot once to activate.".into() } else { msg })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_wddm_vram_budget(mode: String) -> Result<String, String> {
    let normalized = mode.trim().to_ascii_lowercase();
    let inner = match normalized.as_str() {
        "balanced" => [
            "$ErrorActionPreference='Stop'",
            "$key = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\MemoryManager'",
            "New-Item -Path $key -Force | Out-Null",
            "Set-ItemProperty -Path $key -Name 'VideoMemoryFragmentationBuffer' -Type DWord -Value 4",
            "Set-ItemProperty -Path $key -Name 'ProcessBudgetCapBuffer' -Type DWord -Value 2",
            "Set-ItemProperty -Path $key -Name 'MaxVideoMemoryFragmentationBuffer' -Type DWord -Value 256",
            "Set-ItemProperty -Path $key -Name 'MaxProcessBudgetCapBuffer' -Type DWord -Value 128",
            "'WDDM VRAM budget set to Balanced (4% / 2%, max 256 / 128 MiB) \u{2014} reboot Windows once to apply.'",
        ]
        .join("\n"),
        "aggressive" => [
            "$ErrorActionPreference='Stop'",
            "$key = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\MemoryManager'",
            "New-Item -Path $key -Force | Out-Null",
            "Set-ItemProperty -Path $key -Name 'VideoMemoryFragmentationBuffer' -Type DWord -Value 2",
            "Set-ItemProperty -Path $key -Name 'ProcessBudgetCapBuffer' -Type DWord -Value 1",
            "Set-ItemProperty -Path $key -Name 'MaxVideoMemoryFragmentationBuffer' -Type DWord -Value 128",
            "Set-ItemProperty -Path $key -Name 'MaxProcessBudgetCapBuffer' -Type DWord -Value 64",
            "'WDDM VRAM budget set to Aggressive (2% / 1%, max 128 / 64 MiB) \u{2014} reboot Windows once to apply.'",
        ]
        .join("\n"),
        "ultra" => [
            "$ErrorActionPreference='Stop'",
            "$key = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\MemoryManager'",
            "New-Item -Path $key -Force | Out-Null",
            "Set-ItemProperty -Path $key -Name 'VideoMemoryFragmentationBuffer' -Type DWord -Value 1",
            "Set-ItemProperty -Path $key -Name 'ProcessBudgetCapBuffer' -Type DWord -Value 0",
            "Set-ItemProperty -Path $key -Name 'MaxVideoMemoryFragmentationBuffer' -Type DWord -Value 64",
            "Set-ItemProperty -Path $key -Name 'MaxProcessBudgetCapBuffer' -Type DWord -Value 0",
            "'WDDM VRAM budget set to Ultra Experimental (1% / 0%, max 64 / 0 MiB) \u{2014} reboot Windows once to apply and verify live budget.'",
        ]
        .join("\n"),
        "default" | "revert" => [
            "$ErrorActionPreference='Stop'",
            "$key = 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\MemoryManager'",
            "if (Test-Path $key) { foreach ($n in @('VideoMemoryFragmentationBuffer','ProcessBudgetCapBuffer','MaxVideoMemoryFragmentationBuffer','MaxProcessBudgetCapBuffer')) { Remove-ItemProperty -Path $key -Name $n -ErrorAction SilentlyContinue } }",
            "'WDDM VRAM reservation reverted to Windows Default (10% / 5%) \u{2014} reboot Windows once to restore.'",
        ]
        .join("\n"),
        other => {
            return Err(format!(
                "Unsupported WDDM VRAM budget preset '{other}' (expected 'balanced', 'aggressive', 'ultra', or 'default')."
            ));
        }
    };

    tauri::async_runtime::spawn_blocking(move || {
        let tmp = std::env::temp_dir().join(format!(
            "jinx-wddm-{}.txt",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let tmp_str = tmp.to_string_lossy().replace('\'', "''");
        let wrapped = format!(
            "try {{ $m = & {{ {inner} }}; Set-Content -Path '{tmp_str}' -Value $m -Encoding UTF8 }} catch {{ Set-Content -Path '{tmp_str}' -Value ('ERR:' + $_.Exception.Message) -Encoding UTF8; exit 1 }}"
        );
        let utf16: Vec<u8> = wrapped.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        let enc = encode_base64(&utf16);
        let launch = format!(
            "$ErrorActionPreference='Stop'; $p = Start-Process -FilePath 'powershell.exe' -ArgumentList @('-NoProfile','-WindowStyle','Hidden','-EncodedCommand','{enc}') -Verb RunAs -Wait -PassThru; exit $p.ExitCode"
        );
        let out = hidden_cmd("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &launch])
            .output()
            .map_err(|e| format!("Failed to request elevation: {e}"))?;
        let msg = fs::read_to_string(&tmp).unwrap_or_default().trim().to_owned();
        let _ = fs::remove_file(&tmp);
        if !out.status.success() || msg.starts_with("ERR:") {
            let clean = msg.strip_prefix("ERR:").unwrap_or(&msg).trim().to_owned();
            if !clean.is_empty() {
                return Err(clean);
            }
            let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            return Err(if err.is_empty() {
                "WDDM VRAM budget update failed or was cancelled.".into()
            } else {
                err
            });
        }
        Ok(if msg.is_empty() {
            "WDDM VRAM budget updated \u{2014} reboot Windows once to apply.".into()
        } else {
            msg
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn create_desktop_shortcut() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| format!("locate launcher exe: {e}"))?;
    let exe_str = exe.to_string_lossy().replace('\'', "''");
    let work_str = exe.parent().map(|p| p.to_string_lossy().replace('\'', "''")).unwrap_or_default();
    let script = format!(
        "$ErrorActionPreference='Stop'; $desk=[Environment]::GetFolderPath('Desktop'); $lnk=Join-Path $desk 'Jinx Launcher.lnk'; $sh=New-Object -ComObject WScript.Shell; $sc=$sh.CreateShortcut($lnk); $sc.TargetPath='{exe_str}'; $sc.WorkingDirectory='{work_str}'; $sc.Description='Launch Jinx Runtime'; $sc.Save(); Write-Output ('Created Desktop shortcut: ' + $lnk)"
    );
    let out = hidden_cmd("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .output()
        .map_err(|e| format!("shortcut error: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

fn dir_size_bytes(path: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(path) else { return 0 };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            total += entry.metadata().map(|m| m.len()).unwrap_or(0);
        } else if p.is_dir() {
            total += dir_size_bytes(&p);
        }
    }
    total
}

fn read_vise_pkg_meta(manifest: &Path) -> (Option<String>, Option<String>) {
    let Ok(raw) = fs::read_to_string(manifest) else { return (None, None) };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else { return (None, None) };
    let display_name = val.get("name").and_then(|v| v.as_str()).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let version = val.get("version").and_then(|v| v.as_str()).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    (display_name, version)
}

const VISE_PACKAGE_ROOTS: &[&str] = &["plugins", "mods", "packages"];

#[tauri::command]
pub fn list_vise_items(cfg: JinxConfig) -> Vec<ViseItem> {
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    let mut items = Vec::new();
    for (kind, sub, exts) in [
        ("plugin", "plugins", &["asi", "dll"][..]),
        ("script", "scripts", &["luau", "lua"][..]),
    ] {
        let dir = vise_root.join(sub);
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() { continue; }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let stripped = name.strip_suffix(".disabled").unwrap_or(name);
            let ext = Path::new(stripped).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !exts.contains(&ext.as_str()) { continue; }
            let size_kb = entry.metadata().map(|m| m.len() / 1024).unwrap_or(0);
            items.push(ViseItem {
                kind: kind.to_owned(),
                name: name.to_owned(),
                enabled: !name.ends_with(".disabled"),
                size_kb,
                display_name: None,
                version: None,
            });
        }
    }
    let mut seen_pkgs = std::collections::HashSet::new();
    for sub in VISE_PACKAGE_ROOTS {
        let dir = vise_root.join(sub);
        let Ok(entries) = fs::read_dir(dir) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() { continue; }
            let Some(folder) = p.file_name().and_then(|n| n.to_str()) else { continue };
            let en = p.join("vise.mod.json");
            let dis = p.join("vise.mod.json.disabled");
            let (manifest, enabled) = if en.is_file() {
                (en, true)
            } else if dis.is_file() {
                (dis, false)
            } else {
                continue;
            };
            if !seen_pkgs.insert(folder.to_ascii_lowercase()) {
                continue;
            }
            let (display_name, version) = read_vise_pkg_meta(&manifest);
            let size_kb = dir_size_bytes(&p) / 1024;
            items.push(ViseItem {
                kind: "package".to_owned(),
                name: folder.to_owned(),
                enabled,
                size_kb,
                display_name,
                version,
            });
        }
    }
    items.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
    items
}

#[tauri::command]
pub fn toggle_vise_item(cfg: JinxConfig, kind: String, name: String) -> Result<Vec<ViseItem>, String> {
    if name.contains("..") || name.contains('\\') || name.contains('/') {
        return Err("Invalid VISE item name.".into());
    }
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    if kind == "package" {
        for sub in VISE_PACKAGE_ROOTS {
            let pkg_dir = vise_root.join(sub).join(&name);
            let en = pkg_dir.join("vise.mod.json");
            let dis = pkg_dir.join("vise.mod.json.disabled");
            if en.is_file() {
                fs::rename(&en, &dis).map_err(|e| format!("disable VISE package: {e}"))?;
                return Ok(list_vise_items(cfg));
            } else if dis.is_file() {
                fs::rename(&dis, &en).map_err(|e| format!("enable VISE package: {e}"))?;
                return Ok(list_vise_items(cfg));
            }
        }
        return Err(format!("VISE package '{name}' not found."));
    }
    let sub = match kind.as_str() {
        "plugin" => "plugins",
        "script" => "scripts",
        _ => return Err(format!("Unknown VISE kind: {kind}")),
    };
    let dir = vise_root.join(sub);
    let from = dir.join(&name);
    let to_name = if let Some(stripped) = name.strip_suffix(".disabled") { stripped.to_owned() } else { format!("{name}.disabled") };
    fs::rename(&from, dir.join(&to_name)).map_err(|e| format!("toggle VISE item: {e}"))?;
    Ok(list_vise_items(cfg))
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
        enabled: true,
        vehicle_auto_center: "auto".into(),
        ..Default::default()
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return cc;
    };
    for line in raw.lines() {
        let trimmed = line.split([';', '#']).next().unwrap_or("").trim();
        let Some((k, v)) = trimmed.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "enabled" => cc.enabled = !(val == "0" || val.eq_ignore_ascii_case("false") || val.eq_ignore_ascii_case("off")),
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
                cc.vehicle_auto_center = match val.to_ascii_lowercase().as_str() {
                    "auto" | "delay" | "pc" => "auto".into(),
                    "0" | "off" | "false" | "no" => "0".into(),
                    _ => "1".into(),
                };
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
    out.push_str(&format!("enabled = {}\r\n", b(controls.enabled)));
    out.push_str(&format!("profile = {}\r\n", controls.profile));
    out.push_str(&format!("sensitivity = {:.2}\r\n", controls.sensitivity));
    out.push_str(&format!("ads_sensitivity = {:.2}\r\n", controls.ads_sensitivity));
    out.push_str(&format!("invert_y = {}\r\n", b(controls.invert_y)));
    out.push_str(&format!("wheel_invert = {}\r\n", b(controls.wheel_invert)));
    out.push_str(&format!("vehicle_auto_center = {}\r\n", controls.vehicle_auto_center));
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

// ---------------------------------------------------------------------------
// Native Per-Action Bindings (bindings.ini / larp-hle::native_keys)
// ---------------------------------------------------------------------------

const BINDINGS_RDR2_PRESET: &str = include_str!("../../../docs/bindings.rdr2.ini");
const BINDINGS_DEFAULT_PRESET: &str =
    include_str!("../../../packaging/frontier-launcher/bin/presets/default.ini");
const BINDINGS_CLASSIC_PRESET: &str =
    include_str!("../../../packaging/frontier-launcher/bin/presets/classic.ini");

const BINDINGS_BUTTON_KEYS: &[&str] = &[
    "MoveUp", "MoveDown", "MoveLeft", "MoveRight",
    "RT", "LT", "RB", "LB",
    "A", "B", "X", "Y",
    "LS", "RS", "View", "Menu",
    "DpadUp", "DpadDown", "DpadLeft", "DpadRight",
];

fn parse_bindings_dto(path: &Path, raw: &str, exists: bool) -> BindingsConfigDto {
    let mut dto = BindingsConfigDto {
        exists,
        file_path: path.to_string_lossy().into_owned(),
        scheme: "custom".into(),
        sensitivity: 1.0,
        aim_sensitivity: 0.85,
        invert_y: false,
        native_aim: true,
        menu_mouse: true,
        buttons: BINDINGS_BUTTON_KEYS
            .iter()
            .map(|&k| (k.to_owned(), String::new()))
            .collect(),
        action_rules: String::new(),
        rule_count: 0,
    };
    let mut rules_lines = Vec::new();
    let on_off = |v: &str| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes");

    for line in raw.trim_start_matches('\u{FEFF}').lines() {
        let trimmed = line.trim();
        if let Some(c) = trimmed.strip_prefix('#').or_else(|| trimmed.strip_prefix(';')) {
            if let Some((k, v)) = c.split_once('=') {
                if k.trim().eq_ignore_ascii_case("scheme") && !v.trim().is_empty() {
                    dto.scheme = v.trim().to_ascii_lowercase();
                }
            }
            continue;
        }
        let code = line.split(['#', ';']).next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        if code.starts_with("Axis ")
            || code.starts_with("axis ")
            || code.starts_with("Alias ")
            || code.starts_with("alias ")
        {
            if code.starts_with("Axis ") || code.starts_with("axis ") {
                dto.rule_count += 1;
            }
            rules_lines.push(code.to_owned());
            continue;
        }
        let Some((lhs, rhs)) = code.split_once('=') else {
            continue;
        };
        let lhs = lhs.trim();
        let rhs = rhs.trim();
        if lhs.len() > 6 && lhs[..6].eq_ignore_ascii_case("INPUT_") {
            dto.rule_count += 1;
            rules_lines.push(code.to_owned());
            continue;
        }
        match lhs.to_ascii_lowercase().as_str() {
            "scheme" if !rhs.is_empty() => dto.scheme = rhs.to_ascii_lowercase(),
            "sensitivity" => {
                if let Ok(f) = rhs.parse::<f32>() {
                    if f.is_finite() {
                        dto.sensitivity = f;
                    }
                }
            }
            "aimsensitivity" | "aim_sensitivity" | "ads_sensitivity" => {
                if let Ok(f) = rhs.parse::<f32>() {
                    if f.is_finite() {
                        dto.aim_sensitivity = f;
                    }
                }
            }
            "inverty" | "invert_y" => dto.invert_y = on_off(rhs),
            "nativeaim" | "native_aim" => dto.native_aim = on_off(rhs),
            "menumouse" | "menu_mouse" => dto.menu_mouse = on_off(rhs),
            _ => {
                if let Some(&canonical) = BINDINGS_BUTTON_KEYS
                    .iter()
                    .find(|&&bk| bk.eq_ignore_ascii_case(lhs))
                {
                    dto.buttons.insert(canonical.to_owned(), rhs.to_owned());
                }
            }
        }
    }
    dto.action_rules = rules_lines.join("\n");
    dto
}

#[tauri::command]
pub fn load_bindings_ini(cfg: JinxConfig) -> BindingsConfigDto {
    let path = Path::new(&cfg.runtime_dir).join("bindings.ini");
    match fs::read_to_string(&path) {
        Ok(raw) => parse_bindings_dto(&path, &raw, true),
        Err(_) => parse_bindings_dto(&path, BINDINGS_RDR2_PRESET, false),
    }
}

#[tauri::command]
pub fn save_bindings_ini(cfg: JinxConfig, bindings: BindingsConfigDto) -> Result<String, String> {
    let root = Path::new(&cfg.runtime_dir);
    if !root.is_dir() {
        return Err("Runtime Directory does not exist.".into());
    }
    let path = root.join("bindings.ini");
    let flag = |v: bool| if v { "on" } else { "off" };
    let mut out = String::new();
    out.push_str(&format!("# Scheme = {}\r\n", bindings.scheme.trim()));
    out.push_str("# Native per-action mouse & keyboard bindings (Jinx Launcher / larp-hle::native_keys)\r\n");
    out.push_str(&format!("Sensitivity = {:.3}\r\n", bindings.sensitivity));
    out.push_str(&format!("AimSensitivity = {:.3}\r\n", bindings.aim_sensitivity));
    out.push_str(&format!("InvertY = {}\r\n", flag(bindings.invert_y)));
    out.push_str(&format!("NativeAim = {}\r\n", flag(bindings.native_aim)));
    out.push_str(&format!("MenuMouse = {}\r\n\r\n", flag(bindings.menu_mouse)));
    for &key in BINDINGS_BUTTON_KEYS {
        if let Some(val) = bindings.buttons.get(key) {
            if !val.trim().is_empty() {
                out.push_str(&format!("{key} = {}\r\n", val.trim()));
            }
        }
    }
    if !bindings.action_rules.trim().is_empty() {
        out.push_str("\r\n# Per-action rules (INPUT_*, Axis, Alias)\r\n");
        for line in bindings.action_rules.lines() {
            let t = line.trim();
            if !t.is_empty() {
                out.push_str(t);
                out.push_str("\r\n");
            }
        }
    }
    fs::write(&path, out).map_err(|e| format!("write bindings.ini: {e}"))?;
    Ok(format!("Saved native bindings to {}", path.display()))
}

#[tauri::command]
pub fn apply_bindings_preset(cfg: JinxConfig, preset: String) -> Result<BindingsConfigDto, String> {
    let root = Path::new(&cfg.runtime_dir);
    if !root.is_dir() {
        return Err("Runtime Directory does not exist.".into());
    }
    let text = match preset.trim().to_ascii_lowercase().as_str() {
        "rdr2" => BINDINGS_RDR2_PRESET,
        "default" | "modern" => BINDINGS_DEFAULT_PRESET,
        "classic" => BINDINGS_CLASSIC_PRESET,
        other => return Err(format!("Unknown bindings preset: {other}")),
    };
    let path = root.join("bindings.ini");
    fs::write(&path, text).map_err(|e| format!("write bindings.ini: {e}"))?;
    Ok(parse_bindings_dto(&path, text, true))
}

#[cfg(test)]
mod wddm_vram_tests {
    use super::{classify_wddm_vram_state, expected_wddm_local_budget_mb};

    #[test]
    fn matches_dxgmms2_formula_across_gpu_tiers() {
        // 6 GB RTX 4050 (5,920 MiB dedicated)
        assert_eq!(expected_wddm_local_budget_mb(5920, None, None, None, None), 5152);
        assert_eq!(expected_wddm_local_budget_mb(5920, Some(4), Some(2), Some(256), Some(128)), 5566);
        assert_eq!(expected_wddm_local_budget_mb(5920, Some(2), Some(1), Some(128), Some(64)), 5743);
        // 4 GB RTX 3050 (3,962 MiB dedicated)
        assert_eq!(expected_wddm_local_budget_mb(3962, None, None, None, None), 3368);
        assert_eq!(expected_wddm_local_budget_mb(3962, Some(4), Some(2), Some(256), Some(128)), 3725);
        // 16 GB card (16,048 MiB dedicated): Max* caps actually bite on 12-16+ GB cards
        assert_eq!(expected_wddm_local_budget_mb(16048, None, None, None, None), 15280);
        assert_eq!(expected_wddm_local_budget_mb(16048, Some(4), Some(2), Some(256), Some(128)), 15664);
        assert_eq!(expected_wddm_local_budget_mb(16048, Some(2), Some(1), Some(128), Some(64)), 15856);
    }

    #[test]
    fn classifies_presets_eligibility_and_reboot_pending() {
        // Active Aggressive (with or without explicit Max* caps) on RTX 4050
        let active_agg = classify_wddm_vram_state(5920, Some(5742), Some(2), Some(1), None, None);
        assert_eq!(active_agg.mode, "aggressive");
        assert!(active_agg.eligible);
        assert!(!active_agg.reboot_pending);

        // User just applied Balanced on a stock-booted PC -> reboot pending
        let pending_bal = classify_wddm_vram_state(5920, Some(5152), Some(4), Some(2), Some(256), Some(128));
        assert_eq!(pending_bal.mode, "balanced");
        assert!(pending_bal.reboot_pending);

        // User reverted to Default while still booted on Aggressive -> reboot pending
        let pending_rev = classify_wddm_vram_state(5920, Some(5742), None, None, None, None);
        assert_eq!(pending_rev.mode, "default");
        assert!(pending_rev.reboot_pending);

        // Single-GPU desktop on Balanced with browser eating 250 MiB -> NOT falsely reboot-pending
        let single_gpu_bal = classify_wddm_vram_state(5920, Some(5310), Some(4), Some(2), Some(256), Some(128));
        assert_eq!(single_gpu_bal.mode, "balanced");
        assert!(!single_gpu_bal.reboot_pending);

        // Integrated GPU (< 2 GiB dedicated) is ineligible
        let igpu = classify_wddm_vram_state(128, Some(7350), None, None, None, None);
        assert!(!igpu.eligible);
        assert!(!igpu.reboot_pending);
    }

    #[test]
    fn computes_pagefile_growth_and_driver_warnings() {
        use super::{compute_pagefile_growth_gb, evaluate_driver_warning};

        let g = compute_pagefile_growth_gb(16.0, 20.0, r"?:\pagefile.sys", 512.0, 80.0);
        assert!((g - 44.0).abs() < 0.01);

        let g2 = compute_pagefile_growth_gb(16.0, 32.0, r"C:\pagefile.sys 16384 32768", 512.0, 60.0);
        assert!((g2 - 16.0).abs() < 0.01);

        assert!(evaluate_driver_warning("nvidia", "621.15").is_some());
        assert!(evaluate_driver_warning("nvidia", "617.42").is_none());
        assert!(evaluate_driver_warning("amd", "621.00").is_none());
    }

    #[test]
    fn restore_save_backup_preserves_settings_and_presets() {
        use super::restore_save_backup_in_dir;
        let root = std::env::temp_dir().join(format!("jinx_restore_preserve_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let cur_title = root.join("data").join("7952987A");
        let cur_saves = cur_title.join("saves");
        let bak_title = root.join("backups").join("save-test").join("7952987A");
        let bak_saves = bak_title.join("saves");
        std::fs::create_dir_all(&cur_saves).unwrap();
        std::fs::create_dir_all(&bak_saves).unwrap();

        std::fs::write(cur_saves.join("slot0.sav"), b"current-save").unwrap();
        std::fs::write(cur_title.join("settings.ini"), b"vrs_enabled = on
").unwrap();
        std::fs::write(cur_title.join("menu_style.ini"), b"theme = noir
").unwrap();
        std::fs::write(root.join("data").join("jinx-user-presets.ini"), b"[MyPreset]
").unwrap();

        std::fs::write(bak_saves.join("slot0.sav"), b"backup-save").unwrap();
        std::fs::write(bak_title.join("settings.ini"), b"vrs_enabled = default
").unwrap();
        std::fs::write(root.join("backups").join("save-test").join("jinx-user-presets.ini"), b"[OldPreset]
").unwrap();

        restore_save_backup_in_dir(&root, "save-test").unwrap();

        assert_eq!(std::fs::read(cur_saves.join("slot0.sav")).unwrap(), b"backup-save");
        assert_eq!(std::fs::read(cur_title.join("settings.ini")).unwrap(), b"vrs_enabled = on
");
        assert_eq!(std::fs::read(cur_title.join("menu_style.ini")).unwrap(), b"theme = noir
");
        assert_eq!(std::fs::read(root.join("data").join("jinx-user-presets.ini")).unwrap(), b"[MyPreset]
");

        let _ = std::fs::remove_dir_all(&root);
    }
}
