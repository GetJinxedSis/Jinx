//! Native DXGI GPU detection, active game session lifecycle (Focus / Stop),
//! incremental `play.log` live streaming, F10 user-preset export, F12 benchmark
//! run loader, and 1-click GPU auto-tuner.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

use crate::{extract_metric, JinxConfig, TelemetrySample};

// ------------------------------------------------------------------ Native DXGI & Registry HW Detection

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DxgiGpuInfo {
    pub name: String,
    pub vendor_id: u32,
    pub vendor_name: String,
    pub dedicated_vram_mb: u64,
    pub local_budget_mb: Option<u64>,
}

static DXGI_GPU_CACHE: OnceLock<Option<DxgiGpuInfo>> = OnceLock::new();

#[cfg(windows)]
pub fn detect_dxgi_gpu() -> Option<&'static DxgiGpuInfo> {
    DXGI_GPU_CACHE
        .get_or_init(|| unsafe { enumerate_best_dxgi_adapter() })
        .as_ref()
}

#[cfg(not(windows))]
pub fn detect_dxgi_gpu() -> Option<&'static DxgiGpuInfo> {
    None
}

#[cfg(windows)]
unsafe fn enumerate_best_dxgi_adapter() -> Option<DxgiGpuInfo> {
    use std::ffi::c_void;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct Luid {
        low: u32,
        high: i32,
    }

    #[repr(C)]
    struct DxgiAdapterDesc1 {
        description: [u16; 128],
        vendor_id: u32,
        device_id: u32,
        sub_sys_id: u32,
        revision: u32,
        dedicated_video_memory: usize,
        dedicated_system_memory: usize,
        shared_system_memory: usize,
        adapter_luid: Luid,
        flags: u32,
    }

    #[repr(C)]
    struct Factory1Vtbl {
        _qi: *const c_void,
        _add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        _set_priv: *const c_void,
        _set_priv_iface: *const c_void,
        _get_priv: *const c_void,
        _get_parent: *const c_void,
        _enum_adapters: *const c_void,
        _make_window_assoc: *const c_void,
        _get_window_assoc: *const c_void,
        _create_swap_chain: *const c_void,
        _create_sw_adapter: *const c_void,
        enum_adapters1: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct Adapter1Vtbl {
        qi: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        _add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        _set_priv: *const c_void,
        _set_priv_iface: *const c_void,
        _get_priv: *const c_void,
        _get_parent: *const c_void,
        _enum_outputs: *const c_void,
        _get_desc: *const c_void,
        _check_iface: *const c_void,
        get_desc1: unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32,
    }

    #[repr(C)]
    struct DxgiQueryVideoMemoryInfo {
        budget: u64,
        current_usage: u64,
        available_for_reservation: u64,
        current_reservation: u64,
    }

    #[repr(C)]
    struct Adapter3Vtbl {
        _qi: *const c_void,
        _add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        _set_priv: *const c_void,
        _set_priv_iface: *const c_void,
        _get_priv: *const c_void,
        _get_parent: *const c_void,
        _enum_outputs: *const c_void,
        _get_desc: *const c_void,
        _check_iface: *const c_void,
        _get_desc1: *const c_void,
        _get_desc2: *const c_void,
        _reg_hcpt: *const c_void,
        _unreg_hcpt: *const c_void,
        query_video_memory_info:
            unsafe extern "system" fn(*mut c_void, u32, u32, *mut DxgiQueryVideoMemoryInfo) -> i32,
    }

    type CreateFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> i32;

    // IID_IDXGIFactory1 = {770aae78-f26f-4dba-a829-253c83d1b387}
    const IID_IDXGIFACTORY1: Guid = Guid {
        data1: 0x770a_ae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };

    // IID_IDXGIAdapter3 = {645967A4-1392-4310-A798-8053CE3E93FD}
    const IID_IDXGIADAPTER3: Guid = Guid {
        data1: 0x6459_67a4,
        data2: 0x1392,
        data3: 0x4310,
        data4: [0xa7, 0x98, 0x80, 0x53, 0xce, 0x3e, 0x93, 0xfd],
    };

    let dll = LoadLibraryA(b"dxgi.dll\0".as_ptr());
    if dll.is_null() {
        return None;
    }
    let sym = GetProcAddress(dll, b"CreateDXGIFactory1\0".as_ptr())?;
    let create_factory: CreateFactory1Fn = std::mem::transmute(sym);

    let mut factory: *mut c_void = std::ptr::null_mut();
    if create_factory(&IID_IDXGIFACTORY1, &mut factory) < 0 || factory.is_null() {
        return None;
    }

    let f_vtbl = &*(*(factory as *const *const Factory1Vtbl));
    let mut best: Option<DxgiGpuInfo> = None;

    for idx in 0..16u32 {
        let mut adapter: *mut c_void = std::ptr::null_mut();
        let hr = (f_vtbl.enum_adapters1)(factory, idx, &mut adapter);
        if hr < 0 || adapter.is_null() {
            break;
        }
        let a_vtbl = &*(*(adapter as *const *const Adapter1Vtbl));
        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
        if (a_vtbl.get_desc1)(adapter, &mut desc) >= 0 {
            // Skip software/WARP adapters (DXGI_ADAPTER_FLAG_SOFTWARE = 2)
            if (desc.flags & 2) == 0 {
                let end = desc
                    .description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(desc.description.len());
                let name = String::from_utf16_lossy(&desc.description[..end])
                    .trim()
                    .to_owned();
                let vram_mb = (desc.dedicated_video_memory as u64) >> 20;
                let vendor_name = match desc.vendor_id {
                    0x10DE => "nvidia",
                    0x1002 => "amd",
                    0x8086 => "intel",
                    _ => "unknown",
                }
                .to_owned();

                let score = |vid: u32, mb: u64| -> u64 {
                    let bonus = match vid {
                        0x10DE | 0x1002 => 10_000,
                        _ => 0,
                    };
                    mb + bonus
                };
                let replace = match &best {
                    None => true,
                    Some(cur) => score(desc.vendor_id, vram_mb) > score(cur.vendor_id, cur.dedicated_vram_mb),
                };
                if replace && !name.is_empty() {
                    let mut local_budget_mb = None;
                    let mut adapter3: *mut c_void = std::ptr::null_mut();
                    if (a_vtbl.qi)(adapter, &IID_IDXGIADAPTER3, &mut adapter3) >= 0
                        && !adapter3.is_null()
                    {
                        let a3_vtbl = &*(*(adapter3 as *const *const Adapter3Vtbl));
                        let mut mem_info: DxgiQueryVideoMemoryInfo = std::mem::zeroed();
                        if (a3_vtbl.query_video_memory_info)(adapter3, 0, 0, &mut mem_info) >= 0
                            && mem_info.budget > 0
                        {
                            local_budget_mb = Some(mem_info.budget >> 20);
                        }
                        (a3_vtbl.release)(adapter3);
                    }
                    best = Some(DxgiGpuInfo {
                        name,
                        vendor_id: desc.vendor_id,
                        vendor_name,
                        dedicated_vram_mb: vram_mb,
                        local_budget_mb,
                    });
                }
            }
        }
        (a_vtbl.release)(adapter);
    }
    (f_vtbl.release)(factory);
    best
}

/// Reads the CPU brand string directly from Windows Registry (zero PowerShell spawn).
#[cfg(windows)]
pub fn detect_cpu_name_registry() -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExA, RegQueryValueExA, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
    };
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let subkey = b"HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0";
        if RegOpenKeyExA(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut buf = [0u8; 256];
        let mut len = buf.len() as u32;
        let mut kind = 0u32;
        let rc = RegQueryValueExA(
            hkey,
            b"ProcessorNameString\0".as_ptr(),
            std::ptr::null(),
            &mut kind,
            buf.as_mut_ptr(),
            &mut len,
        );
        RegCloseKey(hkey);
        if rc != 0 || len == 0 {
            return None;
        }
        let s = String::from_utf8_lossy(&buf[..(len as usize).min(buf.len())])
            .trim_end_matches('\0')
            .trim()
            .to_owned();
        (!s.is_empty()).then_some(s)
    }
}

#[cfg(not(windows))]
pub fn detect_cpu_name_registry() -> Option<String> {
    None
}

// ------------------------------------------------------------------ 1-Click GPU Auto-Tuner

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuRecommendation {
    pub gpu_name: String,
    pub vendor: String,
    pub dedicated_vram_mb: u64,
    pub tier_label: String,
    pub profile_id: String,
    pub settings_patch: BTreeMap<String, serde_json::Value>,
    pub reasons: Vec<String>,
}

#[tauri::command]
pub fn recommend_gpu_settings() -> GpuRecommendation {
    let gpu = detect_dxgi_gpu();
    let (gpu_name, vendor, vram_mb) = match gpu {
        Some(g) => (g.name.clone(), g.vendor_name.clone(), g.dedicated_vram_mb),
        None => {
            let (_, name) = crate::cached_hardware_names();
            let det = crate::features::cached_gpu_details();
            (name.clone(), det.vendor.clone(), (det.vram_gb * 1024.0) as u64)
        }
    };
    let lc = gpu_name.to_ascii_lowercase();
    let is_rtx40_50 = vendor == "nvidia"
        && ["4050", "4060", "4070", "4080", "4090", "5050", "5060", "5070", "5080", "5090"]
            .iter()
            .any(|m| lc.contains(m));

    let mut patch: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut reasons: Vec<String> = Vec::new();

    // Upscaler selection by vendor
    let upscaler = match vendor.as_str() {
        "nvidia" => "dlss",
        "amd" => "fsr",
        "intel" => "xess",
        _ => "fsr",
    };
    patch.insert("upscaler".into(), serde_json::json!(upscaler));
    if vendor == "nvidia" {
        patch.insert("dlssPreset".into(), serde_json::json!("k"));
        patch.insert("reflex".into(), serde_json::json!("on"));
        reasons.push("Selected DLSS Transformer Preset K + NVIDIA Reflex On for lowest input latency.".into());
    } else if vendor == "amd" {
        reasons.push("Selected AMD FSR upscaling tuned for Radeon GPUs.".into());
    } else if vendor == "intel" {
        reasons.push("Selected Intel XeSS upscaling for Arc hardware.".into());
    }

    let (tier_label, profile_id) = if vram_mb > 0 && vram_mb <= 4608 {
        patch.insert("consoleTarget".into(), serde_json::json!("series-s"));
        patch.insert("resolution".into(), serde_json::json!("1920x1080"));
        patch.insert("upscalerMode".into(), serde_json::json!("performance"));
        patch.insert("frameGen".into(), serde_json::json!("off"));
        patch.insert("rtUltra".into(), serde_json::json!("off"));
        patch.insert("rtExperimental".into(), serde_json::json!("off"));
        patch.insert("rtProbes".into(), serde_json::json!(16));
        reasons.push(format!(
            "{vram_mb} MB VRAM detected — targeting Series S + 1080p Performance with FG off to stay under the ~3.4 GB DXGI budget."
        ));
        ("4 GB Ultra-Tight Tier", "low-end-6gb")
    } else if vram_mb > 0 && vram_mb <= 7168 {
        patch.insert("consoleTarget".into(), serde_json::json!("series-x"));
        patch.insert("resolution".into(), serde_json::json!("1920x1080"));
        patch.insert("upscalerMode".into(), serde_json::json!("balanced"));
        patch.insert("mipBias".into(), serde_json::json!("auto-soft"));
        patch.insert("uiHalf".into(), serde_json::json!("on"));
        patch.insert("frameGen".into(), serde_json::json!("off"));
        patch.insert("frameGenerator".into(), serde_json::json!(if is_rtx40_50 { "dlss" } else { "fsr" }));
        patch.insert("rtUltra".into(), serde_json::json!("off"));
        patch.insert("rtExperimental".into(), serde_json::json!("off"));
        patch.insert("rtProbes".into(), serde_json::json!(32));
        reasons.push(format!(
            "{vram_mb} MB VRAM detected — calibrated to Jinx's 6 GB Series X profile (1080p Balanced, UI Half ON, Auto-Soft Mip Bias; steady-state <= 4.7–4.85 GB)."
        ));
        ("6 GB Calibrated Tier", "series-x")
    } else if vram_mb > 0 && vram_mb <= 10240 {
        patch.insert("consoleTarget".into(), serde_json::json!("series-x"));
        patch.insert("resolution".into(), serde_json::json!("monitor"));
        patch.insert("upscalerMode".into(), serde_json::json!("quality"));
        patch.insert("frameGen".into(), serde_json::json!(if is_rtx40_50 { "2x" } else { "off" }));
        patch.insert("frameGenerator".into(), serde_json::json!(if is_rtx40_50 { "dlss" } else { "default" }));
        patch.insert("rtUltra".into(), serde_json::json!("off"));
        reasons.push(format!(
            "{vram_mb} MB VRAM detected — Series X Quality at native monitor resolution{}.",
            if is_rtx40_50 { " with DLSS 2x Frame Gen" } else { "" }
        ));
        ("8 GB Performance Tier", "series-x")
    } else {
        patch.insert("consoleTarget".into(), serde_json::json!("series-x"));
        patch.insert("resolution".into(), serde_json::json!("monitor"));
        patch.insert("upscalerMode".into(), serde_json::json!("quality"));
        patch.insert("frameGen".into(), serde_json::json!(if is_rtx40_50 { "2x" } else { "off" }));
        patch.insert("rtUltra".into(), serde_json::json!("auto"));
        patch.insert("rtProbes".into(), serde_json::json!(32));
        reasons.push(format!(
            "{vram_mb} MB VRAM detected — High-End PC profile with Quality upscaling and RT Ultra Auto."
        ));
        ("12 GB+ Enthusiast Tier", "high-end-pc")
    };

    GpuRecommendation {
        gpu_name,
        vendor,
        dedicated_vram_mb: vram_mb,
        tier_label: tier_label.into(),
        profile_id: profile_id.into(),
        settings_patch: patch,
        reasons,
    }
}

// ------------------------------------------------------------------ Active Game Process Tracking

static ACTIVE_PID: AtomicU32 = AtomicU32::new(0);
static SESSION_START_UNIX: AtomicU64 = AtomicU64::new(0);
static SESSION_SAFE_MODE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionInfo {
    pub running: bool,
    pub pid: Option<u32>,
    pub started_unix: u64,
    pub safe_mode: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTelemetryDelta {
    pub fps_estimate: Option<f64>,
    pub gap_ms: Option<f64>,
    pub submit_span_ms: Option<f64>,
    pub max_submit_ms: Option<f64>,
    pub vram_text: Option<String>,
    pub gpu_busy_pct: Option<f64>,
    pub prep_ms: Option<f64>,
    pub draws_per_frame: Option<u64>,
    pub present_p95_ms: Option<f64>,
    pub vram_used_mb: Option<u64>,
    pub vram_budget_mb: Option<u64>,
    pub new_samples: Vec<TelemetrySample>,
    pub new_lines: Vec<String>,
}

pub fn mark_session_started(app: &tauri::AppHandle, pid: u32, safe_mode: bool) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    ACTIVE_PID.store(pid, Ordering::Release);
    SESSION_START_UNIX.store(now, Ordering::Release);
    SESSION_SAFE_MODE.store(safe_mode, Ordering::Release);
    let _ = app.emit(
        "jinx-game-started",
        ActiveSessionInfo {
            running: true,
            pid: Some(pid),
            started_unix: now,
            safe_mode,
        },
    );
}

pub fn mark_session_exited(app: &tauri::AppHandle, pid: u32, exit_code: i32) {
    if ACTIVE_PID.load(Ordering::Acquire) == pid {
        ACTIVE_PID.store(0, Ordering::Release);
        SESSION_START_UNIX.store(0, Ordering::Release);
        SESSION_SAFE_MODE.store(false, Ordering::Release);
    }
    let _ = app.emit(
        "jinx-game-exited",
        serde_json::json!({ "pid": pid, "exitCode": exit_code }),
    );
}

#[tauri::command]
pub fn get_active_session() -> ActiveSessionInfo {
    let pid = ACTIVE_PID.load(Ordering::Acquire);
    let alive = pid != 0 && is_pid_alive(pid);
    if !alive && pid != 0 {
        ACTIVE_PID.store(0, Ordering::Release);
    }
    ActiveSessionInfo {
        running: alive,
        pid: alive.then_some(pid),
        started_unix: if alive {
            SESSION_START_UNIX.load(Ordering::Acquire)
        } else {
            0
        },
        safe_mode: alive && SESSION_SAFE_MODE.load(Ordering::Acquire),
    }
}

#[cfg(windows)]
fn is_pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code) != 0 && code == STILL_ACTIVE as u32;
        CloseHandle(h);
        ok
    }
}

#[cfg(not(windows))]
fn is_pid_alive(_pid: u32) -> bool {
    false
}

#[cfg(windows)]
#[tauri::command]
pub fn focus_game_window() -> Result<String, String> {
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, ShowWindow,
        SW_RESTORE,
    };

    let pid = ACTIVE_PID.load(Ordering::Acquire);
    if pid == 0 {
        return Err("No active Jinx session is tracked.".into());
    }

    struct Search {
        pid: u32,
        hwnd: HWND,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut Search);
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut win_pid);
        if win_pid == state.pid && IsWindowVisible(hwnd) != 0 {
            state.hwnd = hwnd;
            return 0;
        }
        1
    }

    let mut search = Search {
        pid,
        hwnd: std::ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(cb), &mut search as *mut Search as LPARAM);
        if search.hwnd.is_null() {
            return Err("Game window not visible yet (still booting?).".into());
        }
        ShowWindow(search.hwnd, SW_RESTORE);
        SetForegroundWindow(search.hwnd);
    }
    Ok("Focused Jinx game window".into())
}

#[cfg(not(windows))]
#[tauri::command]
pub fn focus_game_window() -> Result<String, String> {
    Err("Window focus is only supported on Windows.".into())
}

#[cfg(windows)]
#[tauri::command]
pub fn stop_game_process() -> Result<String, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    let pid = ACTIVE_PID.load(Ordering::Acquire);
    if pid == 0 {
        return Err("No active Jinx session to stop.".into());
    }

    unsafe extern "system" fn close_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let target_pid = lparam as u32;
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut win_pid);
        if win_pid == target_pid {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        1
    }

    unsafe {
        EnumWindows(Some(close_cb), pid as LPARAM);
    }
    for _ in 0..20 {
        if !is_pid_alive(pid) {
            return Ok("Closed Jinx cleanly.".into());
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if !h.is_null() {
            let _ = TerminateProcess(h, 0);
            CloseHandle(h);
        }
    }
    Ok(format!("Stopped Jinx process (PID {pid})."))
}

#[cfg(not(windows))]
#[tauri::command]
pub fn stop_game_process() -> Result<String, String> {
    Err("Process control is only supported on Windows.".into())
}

// ------------------------------------------------------------------ Incremental play.log Tailer + Live settings.ini Sync

pub fn spawn_session_monitors(app: tauri::AppHandle, runtime_dir: String, pid: u32) {
    let log_path = Path::new(&runtime_dir).join("logs").join("play.log");
    let ini_path = crate::features::find_game_settings_ini(&runtime_dir);

    std::thread::spawn(move || {
        let mut offset = 0u64;
        let mut sample_idx = 0usize;
        let mut partial = String::new();
        let mut last_ini_mod = fs::metadata(&ini_path).and_then(|m| m.modified()).ok();

        while ACTIVE_PID.load(Ordering::Acquire) == pid {
            std::thread::sleep(Duration::from_millis(1000));

            // 1. Check incremental bytes appended to play.log
            if let Ok(mut f) = File::open(&log_path) {
                let len = f.metadata().map_or(0, |m| m.len());
                if len < offset {
                    offset = 0;
                    partial.clear();
                }
                if len > offset && f.seek(SeekFrom::Start(offset)).is_ok() {
                    let mut buf = Vec::with_capacity((len - offset).min(256 * 1024) as usize);
                    if let Ok(n) = f.take(256 * 1024).read_to_end(&mut buf) {
                        if n > 0 {
                            offset += n as u64;
                            let chunk = String::from_utf8_lossy(&buf);
                            partial.push_str(&chunk);
                            let ends_nl = partial.ends_with('\n');
                            let mut lines: Vec<String> =
                                partial.lines().map(|l| l.trim_end_matches('\r').to_owned()).collect();
                            if !ends_nl && !lines.is_empty() {
                                partial = lines.pop().unwrap_or_default();
                            } else {
                                partial.clear();
                            }

                            let mut new_samples = Vec::new();
                            let mut vram_text = None;
                            let mut gpu_busy_pct = None;
                            let mut prep_ms = None;
                            let mut draws_per_frame = None;
                            let mut present_p95_ms = None;
                            let mut vram_used_mb = None;
                            let mut vram_budget_mb = None;
                            let mut frame_fps = None;
                            let mut frame_ms = None;

                            for raw_line in &lines {
                                let line = crate::telemetry::strip_ansi(raw_line);
                                if let Some(g) = extract_metric(&line, "gap=")
                                    .or_else(|| extract_metric(&line, "gap ="))
                                {
                                    if g > 1.0 && g < 500.0 {
                                        sample_idx += 1;
                                        let sub = extract_metric(&line, "submit_span=")
                                            .or_else(|| extract_metric(&line, "submit_span ="));
                                        let max_s = extract_metric(&line, "max_submit=")
                                            .or_else(|| extract_metric(&line, "max_submit ="));
                                        new_samples.push(TelemetrySample {
                                            index: sample_idx,
                                            fps: 1000.0 / g,
                                            gap_ms: g,
                                            submit_span_ms: sub,
                                            max_submit_ms: max_s,
                                        });
                                    }
                                }
                                if let Some(fm) = crate::telemetry::parse_frame_summary_line(&line) {
                                    frame_fps = Some(fm.fps);
                                    frame_ms = Some(fm.ms);
                                    prep_ms = fm.prep_ms;
                                    draws_per_frame = Some(fm.draws);
                                    if fm.gpu_busy_pct.is_some() {
                                        gpu_busy_pct = fm.gpu_busy_pct;
                                    }
                                    // Native PC Engine omits Classic `gap=` flight lines; synthesize live chart samples from frame summary.
                                    if new_samples.is_empty() && fm.ms > 1.0 && fm.ms < 500.0 {
                                        sample_idx += 1;
                                        new_samples.push(TelemetrySample {
                                            index: sample_idx,
                                            fps: fm.fps,
                                            gap_ms: fm.ms,
                                            submit_span_ms: None,
                                            max_submit_ms: None,
                                        });
                                    }
                                }
                                if let Some(pr) = crate::telemetry::parse_present_intervals_line(&line) {
                                    present_p95_ms = Some(pr.p95_ms);
                                }
                                if let Some((used, budget)) = crate::telemetry::parse_live_vram_pair(&line) {
                                    vram_used_mb = Some(used);
                                    vram_budget_mb = Some(budget);
                                    vram_text = Some(format!("{used} / {budget} MB"));
                                } else if line.contains("VRAM") || line.contains("vram") {
                                    if let Some(mb) = extract_metric(&line, "VRAM=")
                                        .or_else(|| extract_metric(&line, "vram="))
                                    {
                                        vram_text = Some(format!("{mb:.0} MB"));
                                    }
                                }
                            }

                            if !new_samples.is_empty()
                                || vram_text.is_some()
                                || frame_fps.is_some()
                                || gpu_busy_pct.is_some()
                                || !lines.is_empty()
                            {
                                let last = new_samples.last();
                                let tail: Vec<String> = if lines.len() > 25 {
                                    lines[lines.len() - 25..].to_vec()
                                } else {
                                    lines
                                };
                                let _ = app.emit(
                                    "jinx-live-telemetry",
                                    LiveTelemetryDelta {
                                        fps_estimate: last.map(|s| s.fps).or(frame_fps),
                                        gap_ms: last.map(|s| s.gap_ms).or(frame_ms),
                                        submit_span_ms: last.and_then(|s| s.submit_span_ms),
                                        max_submit_ms: last.and_then(|s| s.max_submit_ms),
                                        vram_text,
                                        gpu_busy_pct,
                                        prep_ms,
                                        draws_per_frame,
                                        present_p95_ms,
                                        vram_used_mb,
                                        vram_budget_mb,
                                        new_samples,
                                        new_lines: tail,
                                    },
                                );
                            }
                        }
                    }
                }
            }

            // 2. Watch settings.ini for live in-game F10 edits and push to launcher immediately
            let cur_ini_mod = fs::metadata(&ini_path).and_then(|m| m.modified()).ok();
            if cur_ini_mod.is_some() && cur_ini_mod != last_ini_mod {
                last_ini_mod = cur_ini_mod;
                let _ = app.emit("jinx-settings-ini-changed", ());
            }
        }
    });
}

// ------------------------------------------------------------------ Launcher -> F10 User Presets Export

/// Exports saved Launcher User Presets into `<runtimeDir>\data\jinx-user-presets.ini`
/// so they are directly selectable inside the in-game F10 overlay.
pub fn sync_user_presets_to_data(cfg: &JinxConfig) {
    if cfg.runtime_dir.trim().is_empty() {
        return;
    }
    let data_dir = Path::new(&cfg.runtime_dir).join("data");
    if !data_dir.is_dir() {
        let _ = fs::create_dir_all(&data_dir);
    }
    let out_path = data_dir.join("jinx-user-presets.ini");
    let mut out = String::from("; Auto-generated by Jinx Launcher for live F10 overlay preset switching.\n");
    for p in &cfg.user_presets {
        let clean_name = p.name.replace(['[', ']', '\r', '\n'], "").trim().to_owned();
        if clean_name.is_empty() {
            continue;
        }
        out.push_str(&format!("\n[preset:{clean_name}]\n"));
        out.push_str(&format!("rt_ultra = {}\n", p.visuals.rt_ultra));
        out.push_str(&format!("rt_experimental = {}\n", p.visuals.rt_experimental));
        out.push_str(&format!("rt_gi_ultra = {}\n", if p.visuals.rt_gi_ultra { "1" } else { "0" }));
        out.push_str(&format!(
            "sun_shadows_above_medium = {}\n",
            if p.visuals.sun_shadows_above_medium { "1" } else { "0" }
        ));
        out.push_str(&format!("rt_probes = {}\n", p.visuals.rt_probes));
        out.push_str(&format!("lod_scale_default = {:.2}\n", p.visuals.view_distance));
        out.push_str(&format!("aniso_16 = {}\n", if p.visuals.aniso_16 { "1" } else { "0" }));
        if !p.visuals.aniso_level.is_empty() && p.visuals.aniso_level != "default" {
            out.push_str(&format!("aniso_level = {}\n", p.visuals.aniso_level));
        }
        out.push_str(&format!("hair_shadows = {}\n", if p.visuals.hair_shadows { "1" } else { "0" }));
        out.push_str(&format!(
            "water_disturber_order = {}\n",
            if p.visuals.water_disturber_order { "1" } else { "0" }
        ));
        out.push_str(&format!("rr_rt_blend = {}\n", p.visuals.rr_rt_blend));
        out.push_str(&format!("vignette = {}\n", if p.visuals.dark_edges { "on" } else { "off" }));
        for (k, v) in &p.visuals.game_settings {
            if !k.trim().is_empty() && !v.trim().is_empty() {
                out.push_str(&format!("{k} = {v}\n"));
            }
        }
    }
    let _ = fs::write(out_path, out);
}

// ------------------------------------------------------------------ F12 Benchmark Runs API

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkRun {
    pub id: String,
    pub started_unix: u64,
    pub duration_secs: f64,
    pub frame_count: usize,
    pub badge: String,
    pub avg_fps: f64,
    pub avg_ms: f64,
    pub low1_fps: f64,
    pub low1_ms: f64,
    pub low01_fps: f64,
    pub low01_ms: f64,
    pub median_ms: f64,
    pub max_ms: f64,
    pub hitch_count: u32,
    pub peak_vram_mb: u32,
    pub budget_vram_mb: u32,
    pub avg_temp_c: Option<f64>,
    pub avg_power_w: Option<f64>,
    #[serde(default)]
    pub sparkline_ms: Vec<f64>,
}

fn benchmarks_dir(cfg: &JinxConfig) -> PathBuf {
    Path::new(&cfg.runtime_dir).join("logs").join("benchmarks")
}

#[tauri::command]
pub fn list_benchmark_runs(cfg: JinxConfig) -> Vec<BenchmarkRun> {
    let dir = benchmarks_dir(&cfg);
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut runs = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(raw) = fs::read_to_string(&p) {
            if let Ok(run) = serde_json::from_str::<BenchmarkRun>(&raw) {
                runs.push(run);
            }
        }
    }
    runs.sort_by(|a, b| b.started_unix.cmp(&a.started_unix));
    runs
}

#[tauri::command]
pub fn delete_benchmark_run(cfg: JinxConfig, id: String) -> Result<Vec<BenchmarkRun>, String> {
    if id.contains('/') || id.contains('\\') || id.contains("..") {
        return Err("Invalid benchmark ID.".into());
    }
    let dir = benchmarks_dir(&cfg);
    let _ = fs::remove_file(dir.join(format!("{id}.json")));
    let _ = fs::remove_file(dir.join(format!("{id}.csv")));
    Ok(list_benchmark_runs(cfg))
}
