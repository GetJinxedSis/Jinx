//! Remote-ready Crash Bundle reader, out-of-process hard-crash watchdog synthesizer
//! (reads `flight.mmap`), toggleable `.dmp` ZIP exporter, and pluggable upload transport.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::diagnostics::redact_text;
use crate::{hidden_cmd, JinxConfig};

/// Exit code returned by `jinx.exe` when the user clicks "Apply & Relaunch" in the F10 drawer.
pub const EXIT_RELAUNCH: i32 = 42;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashBundleInfo {
    pub id: String,
    pub dir_path: String,
    pub unix_time: u64,
    pub reason: String,
    pub exception_code: String,
    pub fault_site: String,
    pub detail: String,
    pub flight_summary: String,
    pub has_minidump: bool,
    pub minidump_bytes: u64,
    pub report_md: String,
    pub bundle_files: Vec<String>,
}

/// Pluggable transport interface for future remote crash uploads (Option B: Discord webhook,
/// Cloudflare Worker, Sentry, or custom HTTPS collector).
pub trait CrashUploadTransport: Send + Sync {
    fn upload(&self, zip_path: &Path, info: &CrashBundleInfo) -> Result<String, String>;
}

/// Default offline transport when no remote upload endpoint is configured.
pub struct OfflineTransport;

impl CrashUploadTransport for OfflineTransport {
    fn upload(&self, zip_path: &Path, _info: &CrashBundleInfo) -> Result<String, String> {
        Err(format!(
            "Remote upload endpoint is not configured. Share the local zip instead: {}",
            zip_path.display()
        ))
    }
}

fn find_title_data_dirs(runtime_dir: &str) -> Vec<PathBuf> {
    let data = Path::new(runtime_dir).join("data");
    let mut dirs = Vec::new();
    if let Ok(entries) = fs::read_dir(&data) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                dirs.push(p);
            }
        }
    }
    if dirs.is_empty() {
        dirs.push(data.join("7952987A"));
    }
    dirs
}

fn load_bundle_dir(dir: &Path) -> Option<CrashBundleInfo> {
    let id = dir.file_name()?.to_string_lossy().into_owned();
    let json_path = dir.join("crash.json");
    let md_path = dir.join("crash-report.md");
    let dmp_path = dir.join("crash.dmp");

    let json_val: serde_json::Value = fs::read_to_string(&json_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let report_md = fs::read_to_string(&md_path)
        .map(|s| redact_text(&s))
        .unwrap_or_default();

    let minidump_bytes = fs::metadata(&dmp_path).map(|m| m.len()).unwrap_or(0);
    let has_minidump = minidump_bytes > 0;

    let mut bundle_files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.path().is_file() {
                bundle_files.push(e.file_name().to_string_lossy().into_owned());
            }
        }
    }
    bundle_files.sort();

    Some(CrashBundleInfo {
        id,
        dir_path: dir.to_string_lossy().into_owned(),
        unix_time: json_val.get("unixTime").and_then(|v| v.as_u64()).unwrap_or(0),
        reason: json_val
            .get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or("Unexpected crash")
            .to_owned(),
        exception_code: json_val
            .get("exceptionCode")
            .and_then(|v| v.as_str())
            .unwrap_or("UNKNOWN")
            .to_owned(),
        fault_site: json_val
            .get("faultSite")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_owned(),
        detail: json_val
            .get("detail")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        flight_summary: json_val
            .get("flightSummary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned(),
        has_minidump,
        minidump_bytes,
        report_md,
        bundle_files,
    })
}

pub fn list_bundles_inner(runtime_dir: &str) -> Vec<CrashBundleInfo> {
    let mut out = Vec::new();
    for data_dir in find_title_data_dirs(runtime_dir) {
        let crashes = data_dir.join("crashes");
        if let Ok(entries) = fs::read_dir(&crashes) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if let Some(info) = load_bundle_dir(&p) {
                        out.push(info);
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.unix_time.cmp(&a.unix_time).then_with(|| b.id.cmp(&a.id)));
    out
}

/// Reads the 256 KB `flight.mmap` ring buffer left behind after a hard crash.
fn read_flight_mmap(path: &Path) -> Option<(String, Vec<String>)> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < 264 || &bytes[0..8] != b"JNXFLGT1" {
        return None;
    }
    let u32_at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap_or([0; 4]));
    let u64_at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap_or([0; 8]));
    let str_at = |o: usize, len: usize| -> String {
        let slice = &bytes[o..(o + len).min(bytes.len())];
        let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
        String::from_utf8_lossy(&slice[..end]).into_owned()
    };

    let pid = u32_at(12);
    let vram_used = u32_at(32);
    let vram_budget = u32_at(36);
    let title_idx = u64_at(40);
    let upscaler = str_at(56, 64);
    let fg = str_at(120, 64);
    let phase = str_at(184, 64);

    let summary = format!(
        "pid={pid} vram={vram_used} / {vram_budget} MB upscaler=\"{upscaler}\" fg=\"{fg}\" phase=\"{phase}\""
    );
    let title_base = 248;
    let total = title_idx.min(64) as usize;
    let start = title_idx.saturating_sub(total as u64);
    let mut lines = Vec::new();
    for i in 0..total {
        let slot = ((start + i as u64) as usize) % 64;
        let off = title_base + slot * 256;
        if off + 256 <= bytes.len() {
            let line = str_at(off, 256);
            if !line.is_empty() {
                lines.push(redact_text(&line));
            }
        }
    }
    Some((summary, lines))
}

/// Out-of-process hard-crash watchdog synthesizer: if the child process exited abnormally
/// without writing an in-process bundle (e.g., `0xC0000409` fast-fail, OOM kill, or TerminateProcess),
/// create a crash bundle directly from `flight.mmap` + `play.log` + exit code.
pub fn synthesize_hard_crash_bundle(runtime_dir: &str, exit_code: i32, since_unix: u64) -> Option<CrashBundleInfo> {
    let existing = list_bundles_inner(runtime_dir);
    if let Some(latest) = existing.first() {
        if latest.unix_time >= since_unix {
            return Some(latest.clone());
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let data_dir = find_title_data_dirs(runtime_dir).into_iter().next()?;
    let bundle_dir = data_dir.join("crashes").join(format!("crash-watchdog-{now}"));
    fs::create_dir_all(&bundle_dir).ok()?;

    let flight_path = data_dir.join("flight.mmap");
    let (flight_summary, title_lines) = read_flight_mmap(&flight_path)
        .unwrap_or_else(|| ("flight.mmap unavailable".into(), Vec::new()));

    let play_log = Path::new(runtime_dir).join("logs").join("play.log");
    let play_tail = fs::read_to_string(&play_log)
        .ok()
        .map(|raw| {
            raw.lines()
                .rev()
                .take(400)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(redact_text)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    if !play_tail.is_empty() {
        let _ = fs::write(bundle_dir.join("play-tail.log"), &play_tail);
    }

    let code_u32 = exit_code as u32;
    let code_hex = format!("0x{code_u32:08X}");
    let reason = match code_u32 {
        0xC000_0409 => "Hard crash: STATUS_STACK_BUFFER_OVERRUN / fast-fail (bypassed VEH)",
        0xC000_00FD => "Hard crash: STATUS_STACK_OVERFLOW",
        0xC000_0005 => "Hard crash: STATUS_ACCESS_VIOLATION",
        0xC000_013A => "Process interrupted (CTRL+C / console close)",
        _ => "Abnormal process termination (synthesized by Launcher watchdog)",
    };
    let event_site = query_windows_event_log_fault_site();
    let fault_site = event_site
        .as_deref()
        .map(redact_text)
        .unwrap_or_else(|| "watchdog-exit".to_owned());

    let mut md = String::new();
    md.push_str("# Jinx Crash Report (Launcher Watchdog)\n\n");
    md.push_str(&format!("- **Reason**: {reason}\n"));
    md.push_str(&format!("- **Exit Code**: `{code_hex}`\n"));
    if event_site.is_some() {
        md.push_str(&format!("- **Fault Site (Windows Event Log)**: `{fault_site}`\n"));
    }
    md.push_str(&format!("- **Flight Telemetry**: `{}`\n", redact_text(&flight_summary)));
    md.push_str("- **Minidump**: `unavailable (hard exit bypassed in-process handler)`\n\n");
    if !title_lines.is_empty() {
        md.push_str("## Last Title Output (from flight.mmap)\n```text\n");
        for l in &title_lines {
            md.push_str(l);
            md.push('\n');
        }
        md.push_str("```\n\n");
    }
    let _ = fs::write(bundle_dir.join("crash-report.md"), &md);

    let json = serde_json::json!({
        "schema": 1,
        "unixTime": now,
        "reason": reason,
        "exceptionCode": code_hex,
        "faultSite": fault_site,
        "detail": if event_site.is_some() {
            "Process terminated without completing in-process crash handler; faulting module extracted from Windows Application Event Log (Event ID 1000)."
        } else {
            "Process terminated without completing in-process crash handler."
        },
        "flightSummary": redact_text(&flight_summary),
        "hasMinidump": false,
    });
    let _ = fs::write(bundle_dir.join("crash.json"), serde_json::to_string_pretty(&json).unwrap_or_default());

    load_bundle_dir(&bundle_dir)
}

/// Queries Windows Application Event Log (Event ID 1000) for a recent `jinx.exe`
/// crash (within 120 s) and returns `<module>+<offset>` when found. Useful for
/// hard fast-fail exits (`0xC0000409`) that bypass VEH.
fn query_windows_event_log_fault_site() -> Option<String> {
    let script = r#"
$cutoff = (Get-Date).AddSeconds(-120)
$ev = Get-WinEvent -FilterHashtable @{ LogName='Application'; Id=1000; StartTime=$cutoff } -MaxEvents 10 -ErrorAction SilentlyContinue |
  Where-Object { $_.Message -match 'jinx\.exe|larp\.exe' } | Select-Object -First 1
if ($ev -and $ev.Properties.Count -ge 8) {
  $mod = '' + $ev.Properties[3].Value
  $off = '' + $ev.Properties[7].Value
  if ($mod) {
    if ($off -and $off -notmatch '^0x') { $off = '0x' + $off }
    if ($off) { Write-Output ($mod + '+' + $off) } else { Write-Output $mod }
  }
}
"#;
    let out = hidden_cmd("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (!line.is_empty()).then_some(line)
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_store_zip(dest: &Path, entries: &[(String, Vec<u8>)]) -> Result<(), String> {
    let mut f = File::create(dest).map_err(|e| format!("create zip: {e}"))?;
    let mut central = Vec::new();
    let mut offset = 0u32;

    for (name, data) in entries {
        let nb = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;
        let mut local = Vec::with_capacity(30 + nb.len());
        local.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&(1u16 << 11).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(nb);
        f.write_all(&local).map_err(|e| e.to_string())?;
        f.write_all(data).map_err(|e| e.to_string())?;

        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&(1u16 << 11).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(nb.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(nb);

        offset = offset.wrapping_add((local.len() + data.len()) as u32);
    }

    let csize = central.len() as u32;
    let count = entries.len() as u16;
    f.write_all(&central).map_err(|e| e.to_string())?;
    let mut eocd = Vec::with_capacity(22);
    eocd.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
    eocd.extend_from_slice(&0u16.to_le_bytes());
    eocd.extend_from_slice(&0u16.to_le_bytes());
    eocd.extend_from_slice(&count.to_le_bytes());
    eocd.extend_from_slice(&count.to_le_bytes());
    eocd.extend_from_slice(&csize.to_le_bytes());
    eocd.extend_from_slice(&offset.to_le_bytes());
    eocd.extend_from_slice(&0u16.to_le_bytes());
    f.write_all(&eocd).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn list_crash_bundles(cfg: JinxConfig) -> Vec<CrashBundleInfo> {
    list_bundles_inner(&cfg.runtime_dir)
}

#[tauri::command]
pub fn get_latest_crash_bundle(cfg: JinxConfig) -> Option<CrashBundleInfo> {
    list_bundles_inner(&cfg.runtime_dir).into_iter().next()
}

#[tauri::command]
pub async fn export_crash_bundle_zip(
    cfg: JinxConfig,
    bundle_dir: String,
    include_minidump: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = PathBuf::from(&bundle_dir);
        if !dir.is_dir() {
            return Err("Crash bundle folder not found.".into());
        }
        let mut entries = Vec::new();
        for e in fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("crash.dmp") && !include_minidump {
                continue;
            }
            let bytes = fs::read(&p).map_err(|err| format!("read {name}: {err}"))?;
            let data = if matches!(
                p.extension().and_then(|s| s.to_str()).unwrap_or(""),
                "md" | "json" | "log" | "ini" | "txt"
            ) {
                redact_text(&String::from_utf8_lossy(&bytes)).into_bytes()
            } else {
                bytes
            };
            entries.push((name, data));
        }
        let slug = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("jinx-crash");
        let out_dir = Path::new(&cfg.runtime_dir).join("logs");
        let _ = fs::create_dir_all(&out_dir);
        let zip_path = out_dir.join(format!("{slug}.zip"));
        write_store_zip(&zip_path, &entries)?;
        Ok(zip_path.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn submit_crash_bundle(
    cfg: JinxConfig,
    bundle_dir: String,
    include_minidump: bool,
) -> Result<String, String> {
    let zip = export_crash_bundle_zip(cfg, bundle_dir.clone(), include_minidump).await?;
    let info = load_bundle_dir(Path::new(&bundle_dir))
        .ok_or_else(|| "Crash bundle metadata missing.".to_owned())?;
    let transport = OfflineTransport;
    transport.upload(Path::new(&zip), &info)
}

#[tauri::command]
pub fn open_crash_folder(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err("Folder does not exist.".into());
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(p).spawn();
    }
    Ok(())
}
