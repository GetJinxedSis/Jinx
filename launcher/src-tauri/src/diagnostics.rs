//! Session crash classifier (ported from VODKA's 20-rule diagnostic engine)
//! and PII-redacted diagnostics report builder for bug reports.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::{resolve_runtime_exe, JinxConfig};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashDiagnosis {
    pub detected: bool,
    pub id: String,
    pub title: String,
    pub confidence: String, // "likely" | "unknown"
    pub exit_code_hex: Option<String>,
    pub faulting_module: Option<String>,
    pub faulting_offset: Option<String>,
    pub likely_cause: String,
    pub next_steps: Vec<String>,
    pub log_excerpt: Vec<String>,
}

fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for nc in chars.by_ref() {
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn redact_text(input: &str) -> String {
    let mut out = input.to_owned();
    if let Ok(user) = std::env::var("USERNAME") {
        let u = user.trim();
        if u.len() >= 2 {
            out = out.replace(&format!("\\Users\\{u}\\"), "\\Users\\<USER>\\");
            out = out.replace(&format!("/Users/{u}/"), "/Users/<USER>/");
            out = out.replace(&format!("\\users\\{u}\\"), "\\Users\\<USER>\\");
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

fn find_exception_info(lines: &[String]) -> (Option<u32>, Option<String>, Option<String>) {
    for line in lines.iter().rev() {
        let lc = line.to_ascii_lowercase();
        if let Some(pos) = lc.find("unhandled exception 0x") {
            let rest = &line[pos + "unhandled exception 0x".len()..];
            let hex_str: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
            let code = u32::from_str_radix(&hex_str, 16).ok();
            let mut module = None;
            let mut offset = None;
            if let Some(at_pos) = rest.find(" at ") {
                let target = rest[at_pos + 4..].split_whitespace().next().unwrap_or("");
                if let Some((m, o)) = target.split_once('+') {
                    module = Some(m.to_owned());
                    offset = Some(o.to_owned());
                } else if !target.is_empty() {
                    module = Some(target.to_owned());
                }
            }
            return (code, module, offset);
        }
    }
    (None, None, None)
}

fn detect_exit_code(lines: &[String]) -> Option<u32> {
    for line in lines.iter().rev().take(80) {
        let lc = line.to_ascii_lowercase();
        for marker in ["exit code ", "exited with ", "hresult(0x", "0x887a"] {
            if let Some(idx) = lc.find(marker) {
                let slice = &lc[idx..];
                if let Some(x) = slice.find("0x") {
                    let hex: String = slice[x + 2..]
                        .chars()
                        .take_while(|c| c.is_ascii_hexdigit())
                        .collect();
                    if hex.len() >= 6 {
                        if let Ok(v) = u32::from_str_radix(&hex[..8.min(hex.len())], 16) {
                            return Some(v);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn analyze_last_session(runtime_dir: &str) -> CrashDiagnosis {
    let empty = CrashDiagnosis {
        detected: false,
        id: "none".into(),
        title: "No crash detected".into(),
        confidence: "likely".into(),
        exit_code_hex: None,
        faulting_module: None,
        faulting_offset: None,
        likely_cause: String::new(),
        next_steps: vec![],
        log_excerpt: vec![],
    };
    if runtime_dir.trim().is_empty() {
        return empty;
    }

    let play_log = Path::new(runtime_dir).join("logs").join("play.log");
    let raw = match fs::read_to_string(&play_log) {
        Ok(r) if !r.trim().is_empty() => r,
        _ => return empty,
    };

    let clean_lines: Vec<String> = raw.lines().map(strip_ansi).collect();
    let tail_start = clean_lines.len().saturating_sub(250);
    let tail = &clean_lines[tail_start..];
    let joined_lc = tail.join("\n").to_ascii_lowercase();

    let (exc_code, module, offset) = find_exception_info(tail);
    let exit_code = exc_code.or_else(|| detect_exit_code(tail));
    let hex = exit_code.unwrap_or(0);
    let mod_lc = module.as_deref().unwrap_or("").to_ascii_lowercase();

    let has_panic = joined_lc.contains("panicked at ") || joined_lc.contains("thread '");
    let has_gpu_fail = matches!(hex, 0x887a_0005..=0x887a_0007)
        || joined_lc.contains("host gpu failure:")
        || joined_lc.contains("device_removed")
        || joined_lc.contains("device hung");
    let has_commit = joined_lc.contains("windows commit limit reached")
        || joined_lc.contains("host refused to commit pages");
    let has_llvm_oom = joined_lc.contains("llvm error: out of memory");
    let has_agility = joined_lc.contains("agility") && joined_lc.contains("error");
    let has_enhanced = joined_lc.contains("enhanced barriers") && joined_lc.contains("error");
    let has_no_replace = joined_lc.contains("no replacement shaders");
    let has_ttdb = offset.as_deref().is_some_and(|o| o.eq_ignore_ascii_case("0x3e42541"));
    let has_watchdog = offset.as_deref().is_some_and(|o| {
        o.eq_ignore_ascii_case("0x23cf683") || o.eq_ignore_ascii_case("0x2215c35")
    }) || joined_lc.contains("watchdog");
    let has_archive = joined_lc.contains("archive read failed")
        || joined_lc.contains("failed to read an archive")
        || offset.as_deref().is_some_and(|o| {
            o.eq_ignore_ascii_case("0x1ce6e13")
                || o.eq_ignore_ascii_case("0x29defb1")
                || o.eq_ignore_ascii_case("0x2237178")
        });
    let has_unimpl_import = joined_lc.contains("unimplemented import");
    let has_d3d_err = joined_lc.contains("watertarget: no host copy");

    let has_any_crash = exc_code.is_some()
        || has_gpu_fail
        || has_commit
        || has_llvm_oom
        || has_no_replace
        || has_d3d_err
        || has_unimpl_import
        || (has_panic && joined_lc.contains("panicked at "));

    if !has_any_crash {
        return empty;
    }

    let (id, title, confidence, cause, steps): (&str, &str, &str, &str, Vec<&str>) = if has_gpu_fail {
        (
            "gpu-device-removed",
            "GPU Device Removed (DXGI)",
            "likely",
            "The graphics device stopped responding or ran out of shader heap / VRAM.",
            vec![
                "Apply NVIDIA Shader Heap 1024 MB (6–8 GB) or 2048 MB (12 GB+) in Settings → System Health.",
                "Verify VRAM Fit under Configure; try Series S or disable DLSS-RR + FG 2x together on 6 GB cards.",
                "Enable GPU DRED Debug in Configure → Memory to pinpoint the faulting command list.",
            ],
        )
    } else if has_commit {
        (
            "commit-limit",
            "Windows Virtual Memory Exhausted",
            "likely",
            "Windows hit its RAM + pagefile commit limit during gameplay or shader compilation.",
            vec![
                "Close memory-heavy background apps (browsers, IDEs) before launching.",
                "Ensure Windows has a System Managed or >= 24 GB pagefile on an SSD.",
            ],
        )
    } else if has_llvm_oom {
        (
            "llvm-oom",
            "Shader Compiler Out of Memory",
            "likely",
            "Background shader compilation ran out of system memory.",
            vec![
                "Lower Shader Compile Threads under Configure → Memory & Perf (e.g. Low or 4).",
                "Close other apps and relaunch — already compiled blobs are preserved in cache.",
            ],
        )
    } else if has_ttdb {
        (
            "missing-ttdb",
            "Missing Game Texture Database (ttdb_graphics.ttpf)",
            "likely",
            "Offset +0x3e42541 indicates <game_dir>\\data\\ttdb\\graphics\\ttdb_graphics.ttpf is missing or truncated.",
            vec![
                "Verify your unpacked game directory contains data\\ttdb\\graphics\\ttdb_graphics.ttpf (34,411,776 bytes).",
            ],
        )
    } else if has_watchdog {
        (
            "watchdog",
            "Title 30-Second Hang Watchdog",
            "likely",
            "The title's 30 s watchdog terminated the process after a prolonged stall or first-run shader compile.",
            vec![
                "Relaunch — completed shaders stay cached so the next startup is much faster.",
                "Check that cache\\pipelines is excluded from Windows Defender in Settings → System Health.",
            ],
        )
    } else if has_archive {
        (
            "archive-corrupt",
            "Corrupt or Incomplete Game Archive (.rpf)",
            "likely",
            "The title failed to mount or read a .rpf archive (often from an interrupted copy/extraction).",
            vec![
                "Verify game_scarlett_master.exe sits next to appdata0.rpf and all .rpf archives.",
                "Re-verify or re-copy your game dump from your original backup.",
            ],
        )
    } else if has_no_replace {
        (
            "missing-shader-replace",
            "Missing Replacement Shaders Folder",
            "likely",
            "jinx.exe could not find bin\\shader-replace\\ beside the runtime binary.",
            vec![
                "Check Runtime Directory in Settings → Paths & Build.",
                "Check Settings → Updates to reinstall or repair the runtime package.",
            ],
        )
    } else if has_d3d_err {
        (
            "water-target-igpu",
            "D3D12 Adapter / WaterTarget Allocation Failed",
            "likely",
            "Windows likely routed jinx.exe to an integrated GPU or ran out of commit memory.",
            vec![
                "In Windows Settings → System → Display → Graphics, force bin\\jinx.exe to High Performance (dGPU).",
                "Verify Windows pagefile / commit limit is >= 24 GB.",
            ],
        )
    } else if has_agility || has_enhanced {
        (
            "agility-sdk",
            "D3D12 Agility SDK Configuration Error",
            "likely",
            "Direct3D 12 could not initialize Enhanced Barriers with the installed Agility SDK.",
            vec![
                "Install or repair Direct3D 12 Agility SDK 1.620.2 in Settings → Runtime DLLs.",
                "Update your GPU driver to a current D3D12 Ultimate driver.",
            ],
        )
    } else if mod_lc.contains("amdxc64") {
        (
            "amd-compiler",
            "AMD Shader Compiler Crash (amdxc64.dll)",
            "likely",
            "The crash occurred inside AMD's DXIL shader compiler.",
            vec![
                "Clear the shader cache in Telemetry → Clear Cache and relaunch.",
                "Check for a newer Jinx release or AMD driver update.",
            ],
        )
    } else if mod_lc.contains("nvgpucomp64") {
        (
            "nvidia-compiler",
            "NVIDIA Shader Compiler Crash (nvgpucomp64.dll)",
            "likely",
            "The crash occurred inside NVIDIA's runtime DXIL shader compiler (nvgpucomp64.dll).",
            vec![
                "Clear the shader cache in Telemetry → Clear Cache and relaunch.",
                "If on an NVIDIA 621.xx driver with DLSS Frame Generation, test driver 617.42 or disable DLSS FG.",
            ],
        )
    } else if matches!(
        mod_lc.as_str(),
        "nvwgf2umx.dll" | "sl.interposer.dll" | "sl.dlss_g.dll" | "mfgunlocker.dll" | "version.dll"
    ) {
        let drv = crate::features::cached_gpu_details().driver_version.as_str();
        let is_621 = drv.starts_with("621.");
        (
            "driver-or-fg",
            if is_621 {
                "Graphics Driver / Frame Generation Crash (NVIDIA 621.xx Warning)"
            } else {
                "Graphics Driver / Frame Generation Crash"
            },
            "likely",
            if is_621 {
                "The crash occurred inside the NVIDIA 621.xx driver or Streamline FG DLL. Community telemetry shows significantly higher DLSS Frame Generation driver crashes on 621.xx than on 617.42."
            } else {
                "The crash occurred inside the NVIDIA driver, Streamline, or MFG Unlocker DLL."
            },
            if is_621 {
                vec![
                    "Consider rolling back from NVIDIA 621.xx to 617.42 when using DLSS Frame Generation.",
                    "Verify NVIDIA Streamline & DLSS DLL SHA-256 digests in Settings → Runtime DLLs.",
                    "Try one run with Frame Generation disabled to confirm the driver fault.",
                ]
            } else {
                vec![
                    "Verify NVIDIA Streamline & DLSS DLL SHA-256 digests in Settings → Runtime DLLs.",
                    "Try one run with Frame Generation and MFG Unlocker disabled to isolate the fault.",
                ]
            },
        )
    } else if has_unimpl_import {
        (
            "unimplemented-import",
            "Unimplemented Game Import",
            "likely",
            "The title invoked a platform function not yet implemented in this runtime build.",
            vec![
                "Check Settings → Updates for a newer Jinx release.",
                "Copy redacted diagnostics and open an issue with the log.",
            ],
        )
    } else if has_panic {
        (
            "runtime-panic",
            "Internal Jinx Runtime Panic",
            "likely",
            "jinx.exe stopped on an internal assertion or Rust panic.",
            vec![
                "Check Settings → Updates for a newer release.",
                "Click Copy Diagnostics below and share it in a bug report.",
            ],
        )
    } else if hex == 0xC000_0005 {
        (
            "access-violation",
            "Memory Access Violation (0xC0000005)",
            "unknown",
            "The game attempted to read or write an invalid memory address.",
            vec![
                "Disable third-party mods in Library → Mods to rule out mod conflicts.",
                "Try one session on the Series S preset and review Settings → System Health.",
            ],
        )
    } else {
        (
            "unknown-crash",
            "Unexpected Session Exit",
            "unknown",
            "The last session ended with an exception or error in play.log.",
            vec![
                "Inspect the log excerpt below or open the full logs folder in Telemetry.",
                "Copy redacted diagnostics if the issue repeats.",
            ],
        )
    };

    let excerpt: Vec<String> = tail
        .iter()
        .filter(|l| {
            let lc = l.to_ascii_lowercase();
            lc.contains("error")
                || lc.contains("panic")
                || lc.contains("exception")
                || lc.contains("failed")
                || lc.contains("device")
                || lc.contains("commit")
                || lc.contains("0x887a")
        })
        .rev()
        .take(12)
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|l| redact_text(&l))
        .collect();

    CrashDiagnosis {
        detected: true,
        id: id.to_owned(),
        title: title.to_owned(),
        confidence: confidence.to_owned(),
        exit_code_hex: exit_code.map(|c| format!("0x{c:08X}")),
        faulting_module: module,
        faulting_offset: offset,
        likely_cause: cause.to_owned(),
        next_steps: steps.into_iter().map(str::to_owned).collect(),
        log_excerpt: excerpt,
    }
}

#[tauri::command]
pub fn get_crash_diagnosis(cfg: JinxConfig) -> CrashDiagnosis {
    analyze_last_session(&cfg.runtime_dir)
}

#[tauri::command]
pub async fn build_redacted_diagnostics(cfg: JinxConfig) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (cpu, gpu) = crate::cached_hardware_names().clone();
        let health = crate::features::get_system_health_sync(&cfg);
        let runtimes = crate::runtimes::inspect_all_sync(&cfg);
        let crash = analyze_last_session(&cfg.runtime_dir);
        let rt_ver = crate::updater::read_installed_runtime_version(&cfg.runtime_dir)
            .unwrap_or_else(|| "unknown".into());
        let rt_exe = resolve_runtime_exe(&cfg);
        let rt_sha = rt_exe
            .as_ref()
            .and_then(|p| fs::metadata(p).ok().map(|m| crate::cached_sha256_short(p, m.len())))
            .unwrap_or_else(|| "—".into());

        let mut report = String::new();
        report.push_str("## Jinx Diagnostics (Redacted)\n\n");
        report.push_str(&format!(
            "- **Launcher**: v{}\n- **Runtime**: {} (SHA #{})\n- **CPU**: {}\n- **GPU**: {} ({:.1} GB VRAM, Driver {})\n- **RAM / Commit**: {:.1} GB RAM / {:.1} GB Commit | **HAGS**: {} | **NV Heap**: {}\n",
            crate::updater::CURRENT_VERSION,
            rt_ver,
            rt_sha,
            cpu,
            gpu,
            health.vram_gb,
            health.driver_version,
            health.ram_total_gb,
            health.commit_limit_gb,
            if health.hags_enabled { "On" } else { "Off/Unknown" },
            health.nv_shader_heap_status,
        ));
        let s = &cfg.settings;
        report.push_str(&format!(
            "- **Preset / Profile**: {} (console={}, res={}, upscaler={}/{}, fg={}/{}, reflex={}, frame_warp={}/{})\n\n",
            cfg.active_profile,
            s.console_target,
            s.resolution,
            s.upscaler,
            s.upscaler_mode,
            s.frame_gen,
            s.frame_generator,
            s.reflex,
            s.frame_warp,
            s.frame_warp_backend,
        ));

        report.push_str("### Runtime DLLs\n");
        for c in runtimes {
            report.push_str(&format!("- `{}` ({}): **{}**\n", c.id, c.name, c.status));
        }

        if crash.detected {
            report.push_str(&format!(
                "\n### Last Session Crash Classification\n- **Rule**: `{}` ({})\n- **Cause**: {}\n",
                crash.id, crash.confidence, crash.likely_cause
            ));
            if let Some(code) = &crash.exit_code_hex {
                report.push_str(&format!("- **Code**: `{code}`\n"));
            }
            if let Some(m) = &crash.faulting_module {
                report.push_str(&format!(
                    "- **Fault Site**: `{}{}`\n",
                    m,
                    crash
                        .faulting_offset
                        .as_deref()
                        .map(|o| format!("+{o}"))
                        .unwrap_or_default()
                ));
            }
        }

        let play_log = Path::new(&cfg.runtime_dir).join("logs").join("play.log");
        if let Ok(raw) = fs::read_to_string(&play_log) {
            let tail: Vec<String> = raw
                .lines()
                .rev()
                .take(45)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .map(|l| redact_text(&strip_ansi(l)))
                .collect();
            if !tail.is_empty() {
                report.push_str("\n### play.log Tail (last 45 lines)\n```text\n");
                for l in tail {
                    report.push_str(&l);
                    report.push('\n');
                }
                report.push_str("```\n");
            }
        }

        Ok(redact_text(&report))
    })
    .await
    .map_err(|e| e.to_string())?
}
