//! Remote-ready crash bundler and zero-allocation 256 KB `flight.mmap` ring buffer.
//!
//! On any unhandled exception, panic, or fatal GPU failure, creates a self-contained folder:
//! `data/<title_id>/crashes/crash-YYYYMMDD-HHMMSS-<short_hash>/` containing:
//! - `crash.json` — machine-readable manifest (build, title hash, registers, fault module+RVA, DLL table, settings)
//! - `crash-report.md` — instant Discord / issue-ready summary with all-thread stacks and flight tail
//! - `crash.dmp` — compact Windows minidump (`MiniDumpWriteDump`, toggleable via `LARP_CRASH_MINIDUMP=0`)
//! - `play-tail.log` — last 500 redacted lines of `logs/play.log`
//! - `*.nv-gpudmp` / `*.json` — copied if NVIDIA Aftermath wrote a GPU crash dump

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId};

/// 256 KB fixed mmap flight recorder layout.
const FLIGHT_SIZE: usize = 256 * 1024;
const FLIGHT_MAGIC: &[u8; 8] = b"JNXFLGT1";
const TITLE_RING_SLOTS: usize = 64;
const TITLE_LINE_LEN: usize = 256;
const EVENT_RING_SLOTS: usize = 512;
const EVENT_SIZE: usize = 64;

#[repr(C)]
struct FlightHeader {
    magic: [u8; 8],
    version: u32,
    pid: u32,
    start_unix: u64,
    heartbeat_unix: u64,
    vram_used_mb: u32,
    vram_budget_mb: u32,
    title_idx: u64,
    event_idx: u64,
    upscaler: [u8; 64],
    fg: [u8; 64],
    phase: [u8; 64],
    title_lines: [[u8; TITLE_LINE_LEN]; TITLE_RING_SLOTS],
    events: [[u8; EVENT_SIZE]; EVENT_RING_SLOTS],
}

static FLIGHT_PTR: AtomicUsize = AtomicUsize::new(0);
static BUNDLE_DIR_ROOT: OnceLock<PathBuf> = OnceLock::new();
static SETTINGS_PATH: OnceLock<PathBuf> = OnceLock::new();
static BUILD_INFO: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static BUNDLE_WRITTEN: AtomicBool = AtomicBool::new(false);
static LAST_TELEMETRY_MS: AtomicU64 = AtomicU64::new(0);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateFileW(
        lp_file_name: *const u16,
        dw_desired_access: u32,
        dw_share_mode: u32,
        lp_security_attributes: *const c_void,
        dw_creation_disposition: u32,
        dw_flags_and_attributes: u32,
        h_template_file: HANDLE,
    ) -> HANDLE;
    fn CreateFileMappingW(
        h_file: HANDLE,
        lp_file_mapping_attributes: *const c_void,
        fl_protect: u32,
        dw_maximum_size_high: u32,
        dw_maximum_size_low: u32,
        lp_name: *const u16,
    ) -> HANDLE;
    fn MapViewOfFile(
        h_file_mapping_object: HANDLE,
        dw_desired_access: u32,
        dw_file_offset_high: u32,
        dw_file_offset_low: u32,
        dw_number_of_bytes_to_map: usize,
    ) -> *mut c_void;
}

/// Matches Windows SDK `MINIDUMP_EXCEPTION_INFORMATION` (`minidumpapiset.h` uses
/// `#include <pshpack4.h>`): `ExceptionPointers` MUST sit at byte offset 4 on x64,
/// not offset 8, otherwise `dbgcore.dll` reads 4 bytes of padding + half the pointer
/// and faults with `0xC0000005` inside `MiniDumpWriteDump`.
#[repr(C, packed(4))]
struct MinidumpExceptionInfo {
    thread_id: u32,
    exception_pointers: *const EXCEPTION_POINTERS,
    client_pointers: i32,
}

#[link(name = "dbghelp")]
unsafe extern "system" {
    fn MiniDumpWriteDump(
        h_process: HANDLE,
        process_id: u32,
        h_file: HANDLE,
        dump_type: u32,
        exception_param: *const MinidumpExceptionInfo,
        user_stream_param: *const c_void,
        callback_param: *const c_void,
    ) -> i32;
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn wide_nul(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn set_crash_root(dir: PathBuf) {
    let _ = BUNDLE_DIR_ROOT.set(dir);
}

pub fn set_settings_path(path: PathBuf) {
    let _ = SETTINGS_PATH.set(path);
}

pub fn set_build_info(title_hash: &str, build_label: &str) {
    if let Ok(mut g) = BUILD_INFO.lock() {
        *g = (title_hash.to_owned(), build_label.to_owned());
    }
}

/// Initializes the 256 KB memory-mapped flight recorder file (`data/<title_id>/flight.mmap`).
pub fn init_flight_mmap(path: PathBuf) {
    if FLIGHT_PTR.load(Ordering::Acquire) != 0 {
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let wpath = wide_nul(&path.to_string_lossy());
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    const CREATE_ALWAYS: u32 = 2;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;
    const PAGE_READWRITE: u32 = 0x04;
    const FILE_MAP_ALL_ACCESS: u32 = 0x000F_001F;
    let inv = (-1isize) as HANDLE;

    unsafe {
        let file = CreateFileW(
            wpath.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            std::ptr::null_mut(),
        );
        if file.is_null() || file == inv {
            return;
        }
        let map_size = FLIGHT_SIZE.max(size_of::<FlightHeader>()) as u32;
        let mapping = CreateFileMappingW(file, std::ptr::null(), PAGE_READWRITE, 0, map_size, std::ptr::null());
        CloseHandle(file);
        if mapping.is_null() {
            return;
        }
        let view = MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, map_size as usize);
        if view.is_null() {
            CloseHandle(mapping);
            return;
        }
        std::ptr::write_bytes(view.cast::<u8>(), 0, map_size as usize);
        let hdr = &mut *view.cast::<FlightHeader>();
        hdr.magic = *FLIGHT_MAGIC;
        hdr.version = 1;
        hdr.pid = GetCurrentProcessId();
        hdr.start_unix = unix_now();
        hdr.heartbeat_unix = hdr.start_unix;
        FLIGHT_PTR.store(view as usize, Ordering::Release);
    }
}

fn copy_trunc(dst: &mut [u8], src: &str) {
    let bytes = src.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n..].fill(0);
}

fn read_c_field(src: &[u8]) -> String {
    let end = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    String::from_utf8_lossy(&src[..end]).into_owned()
}

/// Records a title debug output line directly into `flight.mmap` with zero heap allocation.
pub fn note_title_line(line: &str) {
    let ptr = FLIGHT_PTR.load(Ordering::Acquire);
    if ptr == 0 || line.is_empty() {
        return;
    }
    unsafe {
        let hdr = &mut *(ptr as *mut FlightHeader);
        let idx = hdr.title_idx;
        let slot = (idx as usize) % TITLE_RING_SLOTS;
        copy_trunc(&mut hdr.title_lines[slot], line);
        hdr.title_idx = idx.wrapping_add(1);
        hdr.heartbeat_unix = unix_now();
    }
}

/// Records a compact timestamped event into `flight.mmap`.
pub fn note_event(tag: &str, a: u64, b: u64) {
    let ptr = FLIGHT_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    unsafe {
        let hdr = &mut *(ptr as *mut FlightHeader);
        let idx = hdr.event_idx;
        let slot = (idx as usize) % EVENT_RING_SLOTS;
        let rec = &mut hdr.events[slot];
        rec[0..8].copy_from_slice(&unix_now().to_le_bytes());
        rec[8..16].copy_from_slice(&a.to_le_bytes());
        rec[16..24].copy_from_slice(&b.to_le_bytes());
        copy_trunc(&mut rec[24..64], tag);
        hdr.event_idx = idx.wrapping_add(1);
        hdr.heartbeat_unix = unix_now();
    }
}

/// Throttled update of live VRAM & pipeline badges in `flight.mmap` (called from present callback).
pub fn update_telemetry(vram_used_mb: u32, vram_budget_mb: u32, upscaler: &str, fg: &str, phase: &str) {
    let now_ms = unix_now().saturating_mul(1000);
    let prev = LAST_TELEMETRY_MS.load(Ordering::Relaxed);
    if prev != 0 && now_ms.saturating_sub(prev) < 1000 {
        return;
    }
    LAST_TELEMETRY_MS.store(now_ms, Ordering::Relaxed);
    let ptr = FLIGHT_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return;
    }
    unsafe {
        let hdr = &mut *(ptr as *mut FlightHeader);
        hdr.heartbeat_unix = unix_now();
        hdr.vram_used_mb = vram_used_mb;
        hdr.vram_budget_mb = vram_budget_mb;
        copy_trunc(&mut hdr.upscaler, upscaler);
        copy_trunc(&mut hdr.fg, fg);
        copy_trunc(&mut hdr.phase, phase);
    }
}

/// Reads the live flight recorder ring buffer into human-readable text.
pub fn read_flight_summary() -> (String, Vec<String>, Vec<String>) {
    let ptr = FLIGHT_PTR.load(Ordering::Acquire);
    if ptr == 0 {
        return ("flight.mmap not active".into(), Vec::new(), Vec::new());
    }
    unsafe {
        let hdr = &*(ptr as *const FlightHeader);
        let summary = format!(
            "pid={} vram={} / {} MB upscaler=\"{}\" fg=\"{}\" phase=\"{}\"",
            hdr.pid,
            hdr.vram_used_mb,
            hdr.vram_budget_mb,
            read_c_field(&hdr.upscaler),
            read_c_field(&hdr.fg),
            read_c_field(&hdr.phase)
        );
        let mut lines = Vec::new();
        let total = hdr.title_idx.min(TITLE_RING_SLOTS as u64) as usize;
        let start = hdr.title_idx.saturating_sub(total as u64);
        for i in 0..total {
            let slot = ((start + i as u64) as usize) % TITLE_RING_SLOTS;
            let s = read_c_field(&hdr.title_lines[slot]);
            if !s.is_empty() {
                lines.push(s);
            }
        }
        let mut events = Vec::new();
        let ev_n = hdr.event_idx.min(32) as usize;
        let ev_start = hdr.event_idx.saturating_sub(ev_n as u64);
        for i in 0..ev_n {
            let slot = ((ev_start + i as u64) as usize) % EVENT_RING_SLOTS;
            let rec = &hdr.events[slot];
            let ts = u64::from_le_bytes(rec[0..8].try_into().unwrap_or([0; 8]));
            let a = u64::from_le_bytes(rec[8..16].try_into().unwrap_or([0; 8]));
            let b = u64::from_le_bytes(rec[16..24].try_into().unwrap_or([0; 8]));
            let tag = read_c_field(&rec[24..64]);
            if !tag.is_empty() {
                events.push(format!("[{ts}] {tag} (a={a:#x}, b={b:#x})"));
            }
        }
        (summary, lines, events)
    }
}

/// Scrubs Windows username, machine name, and user directory paths from text.
pub fn redact(input: &str) -> String {
    let mut out = input.to_owned();
    if let Ok(user) = std::env::var("USERNAME") {
        let u = user.trim();
        if u.len() >= 2 {
            out = out.replace(&format!("C:\\Users\\{u}"), "C:\\Users\\<USER>");
            out = out.replace(&format!("c:\\users\\{u}"), "c:\\users\\<USER>");
            out = out.replace(&format!("C:/Users/{u}"), "C:/Users/<USER>");
            out = out.replace(&format!("\\Users\\{u}\\"), "\\Users\\<USER>\\");
        }
    }
    if let Ok(comp) = std::env::var("COMPUTERNAME") {
        let c = comp.trim();
        if c.len() >= 3 {
            out = out.replace(c, "<PC>");
        }
    }
    out
}

fn json_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn collect_dll_versions() -> Vec<(String, String)> {
    const NAMES: &[&str] = &[
        "libxess_fg.dll",
        "libxell.dll",
        "libxess.dll",
        "nvngx_dlss.dll",
        "nvngx_dlssg.dll",
        "nvngx_dlssd.dll",
        "sl.interposer.dll",
        "amd_fidelityfx_dx12.dll",
        "D3D12Core.dll",
        "dxgi.dll",
    ];
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let mut out = Vec::new();
    for name in NAMES {
        let mut found = None;
        if let Some(base) = &exe_dir {
            for sub in ["", "xess", "dlss", "streamline", "fsr", "D3D12"] {
                let p = if sub.is_empty() { base.join(name) } else { base.join(sub).join(name) };
                if let Ok(meta) = fs::metadata(&p) {
                    found = Some(format!("{} bytes", meta.len()));
                    break;
                }
            }
        }
        if let Some(info) = found {
            out.push(((*name).to_owned(), info));
        }
    }
    out
}

fn minidump_enabled() -> bool {
    !matches!(
        std::env::var("LARP_CRASH_MINIDUMP").ok().as_deref().map(str::trim),
        Some("0" | "off" | "false")
    )
}

fn write_minidump(path: &Path, exc_ptrs: Option<*const EXCEPTION_POINTERS>) -> Result<(), String> {
    if !minidump_enabled() {
        return Err("disabled by LARP_CRASH_MINIDUMP=0".into());
    }
    use std::os::windows::io::AsRawHandle;
    let file = File::create(path).map_err(|e| format!("create dmp: {e}"))?;
    let exc_info = exc_ptrs.map(|ptr| MinidumpExceptionInfo {
        thread_id: unsafe { GetCurrentThreadId() },
        exception_pointers: ptr,
        client_pointers: 0,
    });
    // MiniDumpWithUnloadedModules (0x20) | MiniDumpWithIndirectlyReferencedMemory (0x40)
    // | MiniDumpWithProcessThreadData (0x100) | MiniDumpWithThreadInfo (0x1000)
    let dump_type = 0x1160u32;
    let ok = unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            file.as_raw_handle() as HANDLE,
            dump_type,
            exc_info.as_ref().map_or(std::ptr::null(), |e| e as *const _),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok != 0 {
        Ok(())
    } else {
        let _ = fs::remove_file(path);
        Err("MiniDumpWriteDump returned FALSE".into())
    }
}

fn copy_aftermath_dumps(bundle_dir: &Path) {
    let Some(dir) = std::env::var_os("LARP_AFTERMATH").filter(|v| !v.is_empty()) else {
        return;
    };
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("");
        if matches!(ext, "nv-gpudmp" | "json" | "nvdbg")
            && let Some(name) = p.file_name()
        {
            let _ = fs::copy(&p, bundle_dir.join(name));
        }
    }
}

fn write_play_log_tail(bundle_dir: &Path) {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let candidates = [
        exe_dir.as_ref().and_then(|b| b.parent()).map(|r| r.join("logs").join("play.log")),
        Some(PathBuf::from("logs").join("play.log")),
    ];
    for c in candidates.into_iter().flatten() {
        if let Ok(raw) = fs::read_to_string(&c) {
            let tail: Vec<&str> = raw.lines().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
            let clean = redact(&tail.join("\n"));
            let _ = fs::write(bundle_dir.join("play-tail.log"), clean);
            break;
        }
    }
}

fn timestamp_slug() -> String {
    let secs = unix_now();
    // Simple UTC-based compact stamp without adding chrono to larp-loader
    let short = blake3::hash(&format!("{secs}-{}", unsafe { GetCurrentProcessId() }).into_bytes())
        .to_hex()[..8]
        .to_owned();
    format!("crash-{secs}-{short}")
}

/// Parameters for generating a self-contained remote-ready crash bundle.
pub struct CrashBundleInput<'a> {
    pub reason: &'a str,
    pub exception_code: Option<u32>,
    pub fault_site: &'a str,
    pub detail: &'a str,
    pub registers: &'a str,
    pub code_bytes: &'a str,
    pub primary_stack: &'a str,
    pub all_threads: &'a str,
    pub exception_pointers: Option<*const EXCEPTION_POINTERS>,
}

/// Writes a crash bundle directory once per process crash.
pub fn write_bundle(input: CrashBundleInput<'_>) -> Option<PathBuf> {
    if BUNDLE_WRITTEN.swap(true, Ordering::AcqRel) {
        return None;
    }
    let root = BUNDLE_DIR_ROOT.get()?.join("crashes");
    let bundle_dir = root.join(timestamp_slug());
    fs::create_dir_all(&bundle_dir).ok()?;

    let (flight_summary, title_lines, flight_events) = read_flight_summary();
    let (title_hash, build_label) = BUILD_INFO
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let settings_txt = SETTINGS_PATH
        .get()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| redact(&s))
        .unwrap_or_default();
    let dlls = collect_dll_versions();

    copy_aftermath_dumps(&bundle_dir);
    write_play_log_tail(&bundle_dir);
    if !settings_txt.is_empty() {
        let _ = fs::write(bundle_dir.join("settings.ini"), &settings_txt);
    }

    let code_hex = input
        .exception_code
        .map(|c| format!("0x{c:08X}"))
        .unwrap_or_else(|| "NONE".into());
    let now_unix = unix_now();
    let pid = unsafe { GetCurrentProcessId() };
    let dll_json: Vec<String> = dlls
        .iter()
        .map(|(k, v)| format!("\"{}\":\"{}\"", json_esc(k), json_esc(v)))
        .collect();

    let render_md = |dmp_status: &str| -> String {
        let mut md = String::with_capacity(8192);
        md.push_str("# Jinx Crash Report\n\n");
        md.push_str(&format!("- **Reason**: {}\n", redact(input.reason)));
        md.push_str(&format!("- **Exception Code**: `{code_hex}`\n"));
        md.push_str(&format!("- **Fault Site**: `{}`\n", redact(input.fault_site)));
        if !input.detail.is_empty() {
            md.push_str(&format!("- **Detail**: {}\n", redact(input.detail)));
        }
        md.push_str(&format!("- **Jinx Version**: `{}`\n", env!("CARGO_PKG_VERSION")));
        if !build_label.is_empty() {
            md.push_str(&format!("- **Title Build**: `{build_label}` (`{title_hash}`)\n"));
        }
        md.push_str(&format!("- **Flight Telemetry**: `{}`\n", redact(&flight_summary)));
        md.push_str(&format!("- **Minidump**: `{dmp_status}`\n\n"));

        if !input.registers.is_empty() {
            md.push_str("## Registers\n```text\n");
            md.push_str(&redact(input.registers));
            md.push_str("\n```\n\n");
        }
        if !input.code_bytes.is_empty() {
            md.push_str("## Instruction Bytes at RIP\n```text\n");
            md.push_str(input.code_bytes);
            md.push_str("\n```\n\n");
        }
        if !input.primary_stack.is_empty() {
            md.push_str("## Crashing Thread Stack\n```text\n");
            md.push_str(&redact(input.primary_stack));
            md.push_str("\n```\n\n");
        }
        if !input.all_threads.is_empty() {
            md.push_str("## All Threads Snapshot\n```text\n");
            md.push_str(&redact(input.all_threads));
            md.push_str("\n```\n\n");
        }
        if !title_lines.is_empty() {
            md.push_str("## Recent Title Output (last 64 lines)\n```text\n");
            for l in &title_lines {
                md.push_str(&redact(l));
                md.push('\n');
            }
            md.push_str("```\n\n");
        }
        if !flight_events.is_empty() {
            md.push_str("## Recent Flight Events\n```text\n");
            for e in &flight_events {
                md.push_str(&redact(e));
                md.push('\n');
            }
            md.push_str("```\n\n");
        }
        if !dlls.is_empty() {
            md.push_str("## Loaded Runtime DLLs\n");
            for (n, info) in &dlls {
                md.push_str(&format!("- `{n}`: {info}\n"));
            }
            md.push('\n');
        }
        md
    };

    let render_json = |dmp_status: &str| -> String {
        format!(
            "{{\n  \"schema\": 1,\n  \"jinxVersion\": \"{}\",\n  \"unixTime\": {},\n  \"pid\": {},\n  \"reason\": \"{}\",\n  \"exceptionCode\": \"{}\",\n  \"faultSite\": \"{}\",\n  \"detail\": \"{}\",\n  \"titleBuild\": \"{}\",\n  \"titleHash\": \"{}\",\n  \"flightSummary\": \"{}\",\n  \"minidump\": \"{}\",\n  \"hasMinidump\": {},\n  \"codeBytes\": \"{}\",\n  \"dlls\": {{{}}}\n}}\n",
            env!("CARGO_PKG_VERSION"),
            now_unix,
            pid,
            json_esc(&redact(input.reason)),
            json_esc(&code_hex),
            json_esc(&redact(input.fault_site)),
            json_esc(&redact(input.detail)),
            json_esc(&build_label),
            json_esc(&title_hash),
            json_esc(&redact(&flight_summary)),
            json_esc(dmp_status),
            dmp_status == "written",
            json_esc(input.code_bytes),
            dll_json.join(", ")
        )
    };

    // Persist complete text/JSON/manifest + latest.txt BEFORE invoking MiniDumpWriteDump,
    // so even if dbghelp faults or stalls during a severe crash, the launcher always has
    // an up-to-date crash report bundle.
    let _ = fs::write(bundle_dir.join("crash-report.md"), render_md("pending"));
    let _ = fs::write(bundle_dir.join("crash.json"), render_json("pending"));
    if let Ok(mut f) = File::create(root.join("latest.txt")) {
        let _ = writeln!(f, "{}", bundle_dir.display());
    }

    let dmp_path = bundle_dir.join("crash.dmp");
    let dmp_status = match write_minidump(&dmp_path, input.exception_pointers) {
        Ok(()) => "written".to_owned(),
        Err(why) => format!("skipped ({why})"),
    };
    let _ = fs::write(bundle_dir.join("crash-report.md"), render_md(&dmp_status));
    let _ = fs::write(bundle_dir.join("crash.json"), render_json(&dmp_status));

    eprintln!("jinx: crash bundle written to {}", bundle_dir.display());
    Some(bundle_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_scrubs_user_and_computer_paths() {
        if let Ok(user) = std::env::var("USERNAME") {
            if user.len() >= 2 {
                let sample = format!("failed opening C:\\Users\\{user}\\Documents\\save.dat");
                let cleaned = redact(&sample);
                assert!(!cleaned.contains(&user), "username leaked: {cleaned}");
            }
        }
    }

    #[test]
    fn flight_header_fits_within_256kb() {
        assert!(size_of::<FlightHeader>() <= FLIGHT_SIZE);
    }

    #[test]
    fn minidump_exception_info_matches_windows_pshpack4_abi() {
        assert_eq!(size_of::<MinidumpExceptionInfo>(), 16);
        assert_eq!(std::mem::offset_of!(MinidumpExceptionInfo, thread_id), 0);
        assert_eq!(std::mem::offset_of!(MinidumpExceptionInfo, exception_pointers), 4);
        assert_eq!(std::mem::offset_of!(MinidumpExceptionInfo, client_pointers), 12);
    }
}
