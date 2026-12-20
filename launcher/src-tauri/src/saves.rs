use chrono::{DateTime, Local, TimeZone};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::{copy_dir_recursive, features, list_save_backups_inner, JinxConfig, SaveBackup};

pub const SAVE_TITLE: &str = "7952987A";
pub const SAVE_USER: &str = "0009000000000001";
pub const SAVE_SCID: &str = "00000000-0000-0000-0000-00007952987a";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSlotInfo {
    pub slot: i32,
    pub container_name: String,
    pub container_path: String,
    pub scid: String,
    pub version: u64,
    pub mission: String,
    pub display_mission: String,
    pub is_autosave: bool,
    pub completion_pct: u8,
    pub progress_counter: u16,
    pub saved_unix: i64,
    pub saved_formatted: String,
    pub payload_kb: u64,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredSaveSource {
    pub id: String,
    pub root_path: String,
    pub saves_user_dir: String,
    pub storage_dir: Option<String>,
    pub source_label: String,
    pub source_detail: String,
    pub category: String, // "active" | "launcher" | "manager" | "backup" | "folder"
    pub is_active: bool,
    pub matches_active: bool,
    pub is_recommended: bool,
    pub is_better_than_active: bool,
    pub has_storage: bool,
    pub slot_count: usize,
    pub player_version: u64,
    pub max_completion_pct: u8,
    pub max_progress_counter: u16,
    pub latest_unix: i64,
    pub latest_formatted: String,
    pub total_size_kb: u64,
    pub fingerprint: String,
    pub best_slot: Option<SaveSlotInfo>,
    pub latest_slot: Option<SaveSlotInfo>,
    pub slots: Vec<SaveSlotInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSaveSummary {
    pub has_saves: bool,
    pub saves_root: String,
    pub slot_count: usize,
    pub max_completion_pct: u8,
    pub max_progress_counter: u16,
    pub latest_unix: i64,
    pub latest_formatted: String,
    pub best_mission: String,
    pub best_is_autosave: bool,
    pub fingerprint: String,
    pub slots: Vec<SaveSlotInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveScanResult {
    pub active: ActiveSaveSummary,
    pub sources: Vec<DiscoveredSaveSource>,
    pub recommended_id: Option<String>,
    pub has_better_external: bool,
    pub scanned_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveImportResult {
    pub scan: SaveScanResult,
    pub backups: Vec<SaveBackup>,
    pub message: String,
}

fn is_save_container_name(name: &str) -> bool {
    let Some((prefix, hash)) = name.rsplit_once('~') else {
        return false;
    };
    !prefix.is_empty()
        && hash.len() == 16
        && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_settings_container_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("settingsprofilesettings~") || lower == "settingsprofilesettings"
}

fn parse_sarc_slot(name: &str) -> Option<i32> {
    let (prefix, _) = name.rsplit_once('~')?;
    let upper = prefix.to_ascii_uppercase();
    let digits = upper.strip_prefix("SARC")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i32>().ok()
}

fn version_number(name: &str) -> Option<u64> {
    let digits = name.strip_prefix('v')?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn parse_manifest_blob_count(bytes: &[u8]) -> Option<usize> {
    let mut count = 0usize;
    let mut rest = bytes;
    while !rest.is_empty() {
        if rest.len() < 4 {
            return None;
        }
        let len = u32::from_le_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        rest = &rest[4..];
        if rest.len() < len {
            return None;
        }
        // Validate UTF-8 per xgamesave.rs
        std::str::from_utf8(&rest[..len]).ok()?;
        rest = &rest[len..];
        count += 1;
    }
    if count >= 2 {
        Some(count - 2)
    } else {
        None
    }
}

/// Finds the highest complete committed version `v<N>` inside a container folder.
fn latest_committed_version(container_dir: &Path) -> Option<(u64, PathBuf)> {
    let entries = fs::read_dir(container_dir).ok()?;
    let mut versions: Vec<(u64, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(n) = version_number(&name) {
            versions.push((n, p));
        }
    }
    versions.sort_unstable_by(|a, b| b.0.cmp(&a.0));

    // Prefer a version with a valid manifest and all listed blob files intact.
    for (n, vdir) in &versions {
        if let Ok(mbytes) = fs::read(vdir.join("manifest")) {
            if let Some(blob_count) = parse_manifest_blob_count(&mbytes) {
                let complete = (0..blob_count).all(|i| vdir.join(i.to_string()).is_file());
                if complete {
                    return Some((*n, vdir.clone()));
                }
            }
        }
    }

    // Fallback for community packs without manifest: highest version with header blob `1` or blob `0`.
    for (n, vdir) in versions {
        if vdir.join("1").is_file() || vdir.join("0").is_file() {
            return Some((n, vdir));
        }
    }
    None
}

fn format_unix_local(unix: i64) -> String {
    if unix <= 0 {
        return "Unknown".into();
    }
    match Local.timestamp_opt(unix, 0).single() {
        Some(dt) => dt.format("%Y-%m-%d %H:%M").to_string(),
        None => "Unknown".into(),
    }
}

fn file_modified_unix(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .map(|t| {
            let dt: DateTime<Local> = t.into();
            dt.timestamp()
        })
        .unwrap_or(0)
}

fn decode_utf16le_nul(bytes: &[u8]) -> String {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let u = u16::from_le_bytes([chunk[0], chunk[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16_lossy(&units).trim().to_owned()
}

fn short_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!("{:x}", digest)[..16].to_owned()
}

/// Parses blob `1` (296-byte save header) of a SARC slot.
///
/// Observed RAGE VI save header layout (verified across real saves):
/// - `0..4`   (`u32` LE): header version (typically 6)
/// - `4..8`   (`u32` LE): compressed/payload size
/// - `8..16`  (`u64` LE): hash
/// - `16..20` (`u32` LE): Unix timestamp when saved
/// - `24..28` (`u32` LE): packed progress word
///     - `u24 >> 25`        -> story completion percentage (`0..=100`)
///     - `(u24 >> 18) & 127`-> monotonic mission progress counter
/// - `36..292` (UTF-16LE): NUL-terminated mission title (`"(Autosave) ..."` for autosaves)
fn parse_sarc_slot_dir(scid: &str, container_dir: &Path) -> Option<SaveSlotInfo> {
    let container_name = container_dir.file_name()?.to_string_lossy().into_owned();
    let slot = parse_sarc_slot(&container_name)?;
    let (version, vdir) = latest_committed_version(container_dir)?;

    let blob0 = vdir.join("0");
    let blob1 = vdir.join("1");
    let payload_kb = fs::metadata(&blob0).map(|m| m.len() / 1024).unwrap_or(0);

    let mut saved_unix = 0i64;
    let mut completion_pct = 0u8;
    let mut progress_counter = 0u16;
    let mut mission = String::new();
    let mut fingerprint = String::new();

    if let Ok(bytes) = fs::read(&blob1) {
        fingerprint = short_sha256(&bytes);
        if bytes.len() >= 38 {
            let hdr_ver = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let ts = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]) as i64;
            if ts > 1_500_000_000 && ts < 4_102_444_800 {
                saved_unix = ts;
            }
            if (1..=32).contains(&hdr_ver) {
                let pword = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
                let pct = (pword >> 25) as u8;
                let counter = ((pword >> 18) & 0x7F) as u16;
                if pct <= 100 {
                    completion_pct = pct;
                    progress_counter = counter;
                }
            }
            let title_end = bytes.len().min(292);
            mission = decode_utf16le_nul(&bytes[36..title_end]);
        }
    }

    if saved_unix == 0 {
        saved_unix = file_modified_unix(&blob1).max(file_modified_unix(&blob0));
    }
    if fingerprint.is_empty() {
        fingerprint = format!("{slot}-{version}-{saved_unix}-{payload_kb}");
    }
    if mission.is_empty() {
        mission = format!("Slot {slot:02}");
    }

    let is_autosave = mission.to_ascii_lowercase().starts_with("(autosave)") || slot == 15;
    let display_mission = mission
        .strip_prefix("(Autosave)")
        .or_else(|| mission.strip_prefix("(autosave)"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&mission)
        .to_owned();

    Some(SaveSlotInfo {
        slot,
        container_name,
        container_path: container_dir.to_string_lossy().into_owned(),
        scid: scid.to_owned(),
        version,
        mission,
        display_mission,
        is_autosave,
        completion_pct,
        progress_counter,
        saved_unix,
        saved_formatted: format_unix_local(saved_unix),
        payload_kb,
        fingerprint,
    })
}

fn dir_size_kb(path: &Path) -> u64 {
    fn walk(p: &Path, depth: usize) -> u64 {
        if depth > 6 {
            return 0;
        }
        let mut total = 0u64;
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                let ep = e.path();
                if ep.is_dir() {
                    total += walk(&ep, depth + 1);
                } else if let Ok(m) = e.metadata() {
                    total += m.len();
                }
            }
        }
        total
    }
    walk(path, 0) / 1024
}

fn canonical_key(p: &Path) -> String {
    let norm = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = norm.to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s);
    trimmed.trim_end_matches(['\\', '/']).to_ascii_lowercase()
}

struct ParsedUserSaves {
    slots: Vec<SaveSlotInfo>,
    player_version: u64,
    player_unix: i64,
    fingerprint: String,
    total_size_kb: u64,
}

/// Inspects a `0009000000000001` directory (containing one or more SCID subdirectories)
/// OR a directory that directly holds `SARC*~<hex>` containers.
fn inspect_saves_user_dir(saves_user_dir: &Path) -> Option<ParsedUserSaves> {
    if !saves_user_dir.is_dir() {
        return None;
    }

    let mut slots: Vec<SaveSlotInfo> = Vec::new();
    let mut player_version = 0u64;
    let mut player_unix = 0i64;
    let mut direct_containers = false;

    let entries = fs::read_dir(saves_user_dir).ok()?;
    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();

    // Check if this directory directly holds save containers (flat layout)
    for p in &subdirs {
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if is_save_container_name(name) {
                direct_containers = true;
                break;
            }
        }
    }

    let mut scan_container = |scid: &str, cdir: &Path| {
        let Some(name) = cdir.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        if !is_save_container_name(name) || is_settings_container_name(name) {
            return;
        }
        if name.to_ascii_lowercase().starts_with("player~") {
            if let Some((ver, vdir)) = latest_committed_version(cdir) {
                player_version = player_version.max(ver);
                if let Ok(bytes) = fs::read(vdir.join("1")) {
                    if bytes.len() >= 20 {
                        let ts = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]])
                            as i64;
                        if ts > 1_500_000_000 && ts < 4_102_444_800 {
                            player_unix = player_unix.max(ts);
                        }
                    }
                }
            }
            return;
        }
        if let Some(slot) = parse_sarc_slot_dir(scid, cdir) {
            slots.push(slot);
        }
    };

    if direct_containers {
        for cdir in &subdirs {
            scan_container(SAVE_SCID, cdir);
        }
    } else {
        subdirs.sort();
        for scid_dir in &subdirs {
            let scid_name = scid_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(SAVE_SCID);
            if let Ok(c_entries) = fs::read_dir(scid_dir) {
                for ce in c_entries.flatten() {
                    let cdir = ce.path();
                    if cdir.is_dir() {
                        scan_container(scid_name, &cdir);
                    }
                }
            }
        }
    }

    if slots.is_empty() {
        return None;
    }

    // Sort slots: most progressed first, then newest timestamp, then slot number
    slots.sort_by(|a, b| {
        b.progress_counter
            .cmp(&a.progress_counter)
            .then_with(|| b.completion_pct.cmp(&a.completion_pct))
            .then_with(|| b.saved_unix.cmp(&a.saved_unix))
            .then_with(|| a.slot.cmp(&b.slot))
    });

    // Build deterministic set fingerprint from sorted (slot, fingerprint) pairs
    let mut fp_parts: Vec<String> = slots
        .iter()
        .map(|s| format!("{}:{}", s.slot, s.fingerprint))
        .collect();
    fp_parts.sort();
    let fingerprint = short_sha256(fp_parts.join("|").as_bytes());
    let total_size_kb = dir_size_kb(saves_user_dir);

    Some(ParsedUserSaves {
        slots,
        player_version,
        player_unix,
        fingerprint,
        total_size_kb,
    })
}

fn friendly_launcher_name(folder_name: &str) -> String {
    match folder_name.to_ascii_lowercase().as_str() {
        "app.skuza.vodka" | "vodka" => "Vodka".into(),
        "gimzzylarp" => "GimzzyLarp".into(),
        "larp" => "larp (Default)".into(),
        "darner" => "Darner".into(),
        "mandyhub" => "Mandyhub".into(),
        "americaslauncher" => "AmericasLauncher".into(),
        "dev.jinx.launcher" | "jinx" => "Jinx".into(),
        _ => folder_name.to_owned(),
    }
}

fn active_title_dir(cfg: &JinxConfig) -> PathBuf {
    Path::new(&cfg.runtime_dir).join("data").join(SAVE_TITLE)
}

fn build_active_summary(cfg: &JinxConfig) -> ActiveSaveSummary {
    let title_dir = active_title_dir(cfg);
    let user_dir = title_dir.join("saves").join(SAVE_USER);
    if let Some(parsed) = inspect_saves_user_dir(&user_dir) {
        let best = parsed.slots.first().cloned();
        let max_completion_pct = parsed
            .slots
            .iter()
            .map(|s| s.completion_pct)
            .max()
            .unwrap_or(0);
        let max_progress_counter = parsed
            .slots
            .iter()
            .map(|s| s.progress_counter)
            .max()
            .unwrap_or(0);
        let latest_unix = parsed
            .slots
            .iter()
            .map(|s| s.saved_unix)
            .max()
            .unwrap_or(parsed.player_unix);
        let best_mission = best
            .as_ref()
            .map(|s| s.display_mission.clone())
            .unwrap_or_default();
        let best_is_autosave = best.as_ref().map(|s| s.is_autosave).unwrap_or(false);

        ActiveSaveSummary {
            has_saves: true,
            saves_root: title_dir.to_string_lossy().into_owned(),
            slot_count: parsed.slots.len(),
            max_completion_pct,
            max_progress_counter,
            latest_unix,
            latest_formatted: format_unix_local(latest_unix),
            best_mission,
            best_is_autosave,
            fingerprint: parsed.fingerprint,
            slots: parsed.slots,
        }
    } else {
        ActiveSaveSummary {
            has_saves: false,
            saves_root: title_dir.to_string_lossy().into_owned(),
            slot_count: 0,
            max_completion_pct: 0,
            max_progress_counter: 0,
            latest_unix: 0,
            latest_formatted: String::new(),
            best_mission: String::new(),
            best_is_autosave: false,
            fingerprint: String::new(),
            slots: vec![],
        }
    }
}

struct CandidateSpec {
    root_path: PathBuf,
    saves_user_dir: PathBuf,
    storage_dir: Option<PathBuf>,
    source_label: String,
    source_detail: String,
    category: String,
    is_active: bool,
}

fn should_skip_walk_dir(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        ".git"
            | "node_modules"
            | "target"
            | "cache"
            | "shaders"
            | "dstorage"
            | "pipelines"
            | "logs"
            | "screenshots"
            | "hdrcalibration"
            | "windows"
            | "program files"
            | "program files (x86)"
            | "$recycle.bin"
            | "system volume information"
            | "bin"
            | "third-party"
            | "crates"
            | "temp"
            | "cloudcache"
    )
}

fn is_strictly_better_than_active(src: &DiscoveredSaveSource, active: &ActiveSaveSummary) -> bool {
    if src.is_active || src.matches_active {
        return false;
    }
    if !active.has_saves {
        return src.slot_count > 0;
    }
    if src.max_progress_counter > active.max_progress_counter {
        return true;
    }
    if src.max_progress_counter == active.max_progress_counter {
        if src.max_completion_pct > active.max_completion_pct {
            return true;
        }
        if src.max_completion_pct == active.max_completion_pct
            && src.latest_unix > active.latest_unix + 5
        {
            return true;
        }
    }
    false
}

fn scan_saves_blocking(cfg: &JinxConfig) -> SaveScanResult {
    let started = std::time::Instant::now();
    let active = build_active_summary(cfg);
    let active_title = active_title_dir(cfg);
    let active_user_key = canonical_key(&active_title.join("saves").join(SAVE_USER));

    let mut seen_user_dirs: HashSet<String> = HashSet::new();
    let mut candidates: Vec<CandidateSpec> = Vec::new();

    let mut push_candidate = |spec: CandidateSpec| {
        if !spec.saves_user_dir.is_dir() {
            return;
        }
        let key = canonical_key(&spec.saves_user_dir);
        if key == active_user_key && !spec.is_active {
            return;
        }
        if seen_user_dirs.insert(key) {
            candidates.push(spec);
        }
    };

    // 1. Active install (marked is_active = true)
    if active.has_saves {
        let storage = active_title.join("storage");
        push_candidate(CandidateSpec {
            root_path: active_title.clone(),
            saves_user_dir: active_title.join("saves").join(SAVE_USER),
            storage_dir: storage.is_dir().then_some(storage),
            source_label: "Jinx (Active)".into(),
            source_detail: "Current runtime data folder".into(),
            category: "active".into(),
            is_active: true,
        });
    }

    // Helper for scanning <title_dir> that has saves/0009000000000001
    let make_title_candidate =
        |title_dir: PathBuf, label: String, detail: String, category: &str| -> CandidateSpec {
            let storage = title_dir.join("storage");
            CandidateSpec {
                saves_user_dir: title_dir.join("saves").join(SAVE_USER),
                storage_dir: storage.is_dir().then_some(storage),
                root_path: title_dir,
                source_label: label,
                source_detail: detail,
                category: category.into(),
                is_active: false,
            }
        };

    // 2. %LOCALAPPDATA% launchers, forks & VISaveManager
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        // Explicit known locations first for crisp labels
        push_candidate(make_title_candidate(
            local.join("larp").join("data").join(SAVE_TITLE),
            "larp (Default)".into(),
            "LocalAppData · larp / LarpCity / larp-amd".into(),
            "launcher",
        ));
        push_candidate(make_title_candidate(
            local.join("darner").join("data").join(SAVE_TITLE),
            "Darner".into(),
            "LocalAppData · Darner".into(),
            "launcher",
        ));

        // VISaveManager named packs: %LOCALAPPDATA%\VISaveManager\saves\<pack>\0009000000000001
        let vism = local.join("VISaveManager").join("saves");
        if let Ok(packs) = fs::read_dir(&vism) {
            for pack in packs.flatten() {
                let p = pack.path();
                if !p.is_dir() {
                    continue;
                }
                let pack_name = pack.file_name().to_string_lossy().into_owned();
                let about = fs::read_to_string(p.join("about.txt"))
                    .ok()
                    .map(|s| s.lines().next().unwrap_or("").trim().to_owned())
                    .filter(|s| !s.is_empty());
                let detail = about
                    .map(|a| format!("VISaveManager · {a}"))
                    .unwrap_or_else(|| "VISaveManager pack".into());

                let direct_user = p.join(SAVE_USER);
                let nested_user = p.join("saves").join(SAVE_USER);
                let storage = p.join("storage");
                if direct_user.is_dir() {
                    push_candidate(CandidateSpec {
                        root_path: p.clone(),
                        saves_user_dir: direct_user,
                        storage_dir: storage.is_dir().then_some(storage),
                        source_label: format!("VISaveManager · {pack_name}"),
                        source_detail: detail,
                        category: "manager".into(),
                        is_active: false,
                    });
                } else if nested_user.is_dir() {
                    push_candidate(CandidateSpec {
                        root_path: p.clone(),
                        saves_user_dir: nested_user,
                        storage_dir: storage.is_dir().then_some(storage),
                        source_label: format!("VISaveManager · {pack_name}"),
                        source_detail: detail,
                        category: "manager".into(),
                        is_active: false,
                    });
                }
            }
        }

        // Generic scan of %LOCALAPPDATA%\<app>\data\7952987A or <app>\7952987A
        if let Ok(entries) = fs::read_dir(&local) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let friendly = friendly_launcher_name(&name);
                let d1 = p.join("data").join(SAVE_TITLE);
                if d1.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        d1,
                        friendly.clone(),
                        format!("LocalAppData · {name}"),
                        "launcher",
                    ));
                }
                let d2 = p.join(SAVE_TITLE);
                if d2.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        d2,
                        friendly,
                        format!("LocalAppData · {name}"),
                        "launcher",
                    ));
                }
            }
        }
    }

    // 3. %APPDATA% (Roaming) launchers (Vodka, GimzzyLarp, Mandyhub, forks)
    if let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) {
        if let Ok(entries) = fs::read_dir(&roaming) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let friendly = friendly_launcher_name(&name);
                let d1 = p.join("data").join(SAVE_TITLE);
                if d1.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        d1,
                        friendly.clone(),
                        format!("Roaming AppData · {name}"),
                        "launcher",
                    ));
                }
                let d2 = p.join(SAVE_TITLE);
                if d2.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        d2,
                        friendly.clone(),
                        format!("Roaming AppData · {name}"),
                        "launcher",
                    ));
                }
                let d3 = p.join("saves").join(SAVE_USER);
                if d3.is_dir() {
                    let storage = p.join("storage");
                    push_candidate(CandidateSpec {
                        root_path: p.clone(),
                        saves_user_dir: d3,
                        storage_dir: storage.is_dir().then_some(storage),
                        source_label: friendly,
                        source_detail: format!("Roaming AppData · {name}"),
                        category: "launcher".into(),
                        is_active: false,
                    });
                }
            }
        }
    }

    // 4. %USERPROFILE%\AppData\LocalLow (Darner & forks)
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        let local_low = profile.join("AppData").join("LocalLow");
        if let Ok(entries) = fs::read_dir(&local_low) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                let d = p.join("data").join(SAVE_TITLE);
                if d.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        d,
                        friendly_launcher_name(&name),
                        format!("LocalLow · {name}"),
                        "launcher",
                    ));
                }
            }
        }
    }

    // 5. Portable installs & extracted save folders near runtimeDir, gameDir, Desktop, Documents, Downloads
    let mut nearby_roots: Vec<(PathBuf, usize)> = Vec::new();
    let runtime_root = PathBuf::from(&cfg.runtime_dir);
    if !cfg.runtime_dir.trim().is_empty() {
        if let Some(p1) = runtime_root.parent() {
            nearby_roots.push((p1.to_path_buf(), 2));
            if let Some(p2) = p1.parent() {
                // Only walk parent-of-parent if it's not a drive root like C:\
                if p2.parent().is_some() {
                    nearby_roots.push((p2.to_path_buf(), 2));
                }
            }
        }
    }
    if !cfg.game_dir.trim().is_empty() {
        let gd = PathBuf::from(&cfg.game_dir);
        nearby_roots.push((gd.clone(), 2));
        if let Some(gp) = gd.parent() {
            if gp.parent().is_some() {
                nearby_roots.push((gp.to_path_buf(), 2));
            }
        }
    }
    if let Some(profile) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        nearby_roots.push((profile.join("Desktop"), 2));
        nearby_roots.push((profile.join("Documents"), 2));
        nearby_roots.push((profile.join("Downloads"), 2));
    }

    let mut visited_walk: HashSet<String> = HashSet::new();
    let mut queue: Vec<(PathBuf, usize)> = Vec::new();
    for (root, depth) in nearby_roots {
        if root.is_dir() && visited_walk.insert(canonical_key(&root)) {
            queue.push((root, depth));
        }
    }

    while let Some((dir, rem_depth)) = queue.pop() {
        let dir_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Folder")
            .to_owned();

        // Check for portable package layout: <dir>\data\7952987A\saves\0009000000000001
        let portable_title = dir.join("data").join(SAVE_TITLE);
        if portable_title.join("saves").join(SAVE_USER).is_dir() {
            let is_frontier = dir.join("bin").join("launcher.ps1").is_file();
            let detail = if is_frontier {
                format!("Frontier package · {}", dir.display())
            } else {
                format!("Portable install · {}", dir.display())
            };
            push_candidate(make_title_candidate(
                portable_title,
                friendly_launcher_name(&dir_name),
                detail,
                "launcher",
            ));
        } else if !dir_name.eq_ignore_ascii_case(SAVE_TITLE)
            && dir.join("saves").join(SAVE_USER).is_dir()
        {
            // Extracted community save pack: <dir>\saves\0009000000000001
            push_candidate(make_title_candidate(
                dir.clone(),
                format!("Save Pack · {dir_name}"),
                dir.to_string_lossy().into_owned(),
                "folder",
            ));
        } else if !dir_name.eq_ignore_ascii_case("saves") && dir.join(SAVE_USER).is_dir() {
            // Extracted save pack starting at saves level: <dir>\0009000000000001
            let storage = dir.join("storage");
            push_candidate(CandidateSpec {
                root_path: dir.clone(),
                saves_user_dir: dir.join(SAVE_USER),
                storage_dir: storage.is_dir().then_some(storage),
                source_label: format!("Save Folder · {dir_name}"),
                source_detail: dir.to_string_lossy().into_owned(),
                category: "folder".into(),
                is_active: false,
            });
        }

        if rem_depth == 0 {
            continue;
        }
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().into_owned();
                if should_skip_walk_dir(&name) {
                    continue;
                }
                // Don't descend into runtime_dir itself here (backups are handled explicitly in step 6)
                if !cfg.runtime_dir.trim().is_empty()
                    && canonical_key(&p) == canonical_key(&runtime_root)
                {
                    continue;
                }
                if visited_walk.insert(canonical_key(&p)) {
                    queue.push((p, rem_depth - 1));
                }
            }
        }
    }

    // 6. Existing Jinx & frontier save backups (categorized as "backup")
    if !cfg.runtime_dir.trim().is_empty() {
        // data\7952987A\save-backups\<timestamp>
        let sb_dir = active_title.join("save-backups");
        if let Ok(rd) = fs::read_dir(&sb_dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() && p.join("saves").join(SAVE_USER).is_dir() {
                    let bname = e.file_name().to_string_lossy().into_owned();
                    push_candidate(make_title_candidate(
                        p,
                        format!("Save Backup · {bname}"),
                        "Previous import snapshot (data/7952987A/save-backups)".into(),
                        "backup",
                    ));
                }
            }
        }
        // data\7952987A\saves.before-import-*
        if let Ok(rd) = fs::read_dir(&active_title) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let bname = e.file_name().to_string_lossy().into_owned();
                if bname.starts_with("saves.before-import-") && p.join(SAVE_USER).is_dir() {
                    push_candidate(CandidateSpec {
                        root_path: p.clone(),
                        saves_user_dir: p.join(SAVE_USER),
                        storage_dir: None,
                        source_label: format!("Pre-Import Backup · {bname}"),
                        source_detail: "Legacy pre-import backup in data/7952987A".into(),
                        category: "backup".into(),
                        is_active: false,
                    });
                }
            }
        }
        // backups\<name>\7952987A\saves\0009000000000001
        let jinx_backups = runtime_root.join("backups");
        if let Ok(rd) = fs::read_dir(&jinx_backups) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let bname = e.file_name().to_string_lossy().into_owned();
                let t = p.join(SAVE_TITLE);
                if t.join("saves").join(SAVE_USER).is_dir() {
                    push_candidate(make_title_candidate(
                        t,
                        format!("Jinx Backup · {bname}"),
                        "Jinx Launcher backup snapshot".into(),
                        "backup",
                    ));
                }
            }
        }
    }

    // Parse every candidate
    let mut sources: Vec<DiscoveredSaveSource> = Vec::new();
    for spec in candidates {
        let Some(parsed) = inspect_saves_user_dir(&spec.saves_user_dir) else {
            continue;
        };
        let best_slot = parsed.slots.first().cloned();
        let latest_slot = parsed
            .slots
            .iter()
            .max_by_key(|s| (s.saved_unix, s.progress_counter))
            .cloned();
        let max_completion_pct = parsed
            .slots
            .iter()
            .map(|s| s.completion_pct)
            .max()
            .unwrap_or(0);
        let max_progress_counter = parsed
            .slots
            .iter()
            .map(|s| s.progress_counter)
            .max()
            .unwrap_or(0);
        let latest_unix = parsed
            .slots
            .iter()
            .map(|s| s.saved_unix)
            .max()
            .unwrap_or(parsed.player_unix);
        let matches_active =
            !spec.is_active && active.has_saves && !active.fingerprint.is_empty()
                && parsed.fingerprint == active.fingerprint;

        let mut src = DiscoveredSaveSource {
            id: canonical_key(&spec.saves_user_dir),
            root_path: spec.root_path.to_string_lossy().into_owned(),
            saves_user_dir: spec.saves_user_dir.to_string_lossy().into_owned(),
            storage_dir: spec.storage_dir.map(|d| d.to_string_lossy().into_owned()),
            source_label: spec.source_label,
            source_detail: spec.source_detail,
            category: spec.category,
            is_active: spec.is_active,
            matches_active,
            is_recommended: false,
            is_better_than_active: false,
            has_storage: false,
            slot_count: parsed.slots.len(),
            player_version: parsed.player_version,
            max_completion_pct,
            max_progress_counter,
            latest_unix,
            latest_formatted: format_unix_local(latest_unix),
            total_size_kb: parsed.total_size_kb,
            fingerprint: parsed.fingerprint,
            best_slot,
            latest_slot,
            slots: parsed.slots,
        };
        src.has_storage = src.storage_dir.is_some();
        src.is_better_than_active = is_strictly_better_than_active(&src, &active);
        sources.push(src);
    }

    // Rank external sources (exclude active from external list since active has its own dedicated banner)
    sources.retain(|s| !s.is_active);
    sources.sort_by(|a, b| {
        let a_backup = a.category == "backup";
        let b_backup = b.category == "backup";
        // Primary: most progressed story counter, then completion %, then newest timestamp,
        // then non-backup preference, then slot count, then player version.
        b.max_progress_counter
            .cmp(&a.max_progress_counter)
            .then_with(|| b.max_completion_pct.cmp(&a.max_completion_pct))
            .then_with(|| b.latest_unix.cmp(&a.latest_unix))
            .then_with(|| a_backup.cmp(&b_backup))
            .then_with(|| b.slot_count.cmp(&a.slot_count))
            .then_with(|| b.player_version.cmp(&a.player_version))
    });

    // Pick top recommended source: prefer non-backup best match, fallback to backup if only backups exist.
    let rec_idx = sources
        .iter()
        .position(|s| s.category != "backup")
        .or_else(|| (!sources.is_empty()).then_some(0));

    let mut recommended_id = None;
    if let Some(idx) = rec_idx {
        sources[idx].is_recommended = true;
        recommended_id = Some(sources[idx].id.clone());
    }

    let has_better_external = sources
        .iter()
        .any(|s| s.category != "backup" && s.is_better_than_active);

    SaveScanResult {
        active,
        sources,
        recommended_id,
        has_better_external,
        scanned_ms: started.elapsed().as_millis() as u64,
    }
}

/// Resolves any user-picked folder into `(saves_user_dir, optional storage_dir, is_flat_scid)`.
/// Handles:
/// - `<runtime>\data\7952987A\saves\0009000000000001`
/// - `<data>\7952987A\saves\0009000000000001`
/// - `<title>\saves\0009000000000001`
/// - `<saves>\0009000000000001`
/// - `0009000000000001` itself
/// - `<scid>` or a folder directly containing `<name>~<16hex>` containers
pub(crate) fn resolve_picked_save_folder(picked: &Path) -> Result<(PathBuf, Option<PathBuf>), String> {
    if !picked.is_dir() {
        return Err("Selected folder does not exist.".into());
    }

    // BFS up to depth 5 looking for `0009000000000001` or container dirs
    let mut queue: Vec<(PathBuf, usize)> = vec![(picked.to_path_buf(), 0)];
    let mut flat_fallback: Option<PathBuf> = None;

    while !queue.is_empty() {
        let (dir, depth) = queue.remove(0);

        // Direct match: this dir IS 0009000000000001
        if dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(SAVE_USER))
        {
            if inspect_saves_user_dir(&dir).is_some() {
                let storage = dir
                    .parent()
                    .and_then(|s| s.parent())
                    .map(|t| t.join("storage"))
                    .filter(|p| p.is_dir());
                return Ok((dir, storage));
            }
        }

        // Check `<dir>\saves\0009000000000001`
        let sub_saves_user = dir.join("saves").join(SAVE_USER);
        if sub_saves_user.is_dir() && inspect_saves_user_dir(&sub_saves_user).is_some() {
            let storage = dir.join("storage");
            return Ok((sub_saves_user, storage.is_dir().then_some(storage)));
        }

        // Check `<dir>\0009000000000001`
        let sub_user = dir.join(SAVE_USER);
        if sub_user.is_dir() && inspect_saves_user_dir(&sub_user).is_some() {
            let storage = dir
                .parent()
                .map(|p| p.join("storage"))
                .filter(|p| p.is_dir())
                .or_else(|| {
                    let s = dir.join("storage");
                    s.is_dir().then_some(s)
                });
            return Ok((sub_user, storage));
        }

        // Record flat container folder as fallback
        if flat_fallback.is_none() {
            if let Ok(rd) = fs::read_dir(&dir) {
                let has_container = rd.flatten().any(|e| {
                    e.path().is_dir()
                        && e.file_name()
                            .to_str()
                            .is_some_and(|n| is_save_container_name(n) && parse_sarc_slot(n).is_some())
                });
                if has_container {
                    flat_fallback = Some(dir.clone());
                }
            }
        }

        if depth < 5 {
            if let Ok(rd) = fs::read_dir(&dir) {
                let mut children: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                children.sort();
                for c in children {
                    queue.push((c, depth + 1));
                }
            }
        }
    }

    if let Some(flat) = flat_fallback {
        return Ok((flat, None));
    }

    Err(format!(
        "No valid GTA VI / Jinx saves found in '{}' (expected saves\\{SAVE_USER} or SARC* save containers).",
        picked.display()
    ))
}

fn create_safety_backup_if_needed(cfg: &JinxConfig) -> Result<Option<String>, String> {
    let root = Path::new(&cfg.runtime_dir);
    let data_dir = root.join("data");
    if !data_dir.is_dir() {
        return Ok(None);
    }
    let safety_name = Local::now().format("pre-import-%Y%m%d-%H%M%S").to_string();
    let safety_dst = root.join("backups").join(&safety_name);
    copy_dir_recursive(&data_dir, &safety_dst)?;
    Ok(Some(safety_name))
}

/// Collects existing `SettingsProfileSettings~*` containers from our active saves so
/// importing another save never overwrites the player's in-game graphics/controls/audio settings.
fn stash_settings_containers(active_user_dir: &Path, stage_dir: &Path) -> Vec<(String, String)> {
    let mut preserved = Vec::new();
    let Ok(scids) = fs::read_dir(active_user_dir) else {
        return preserved;
    };
    for scid_entry in scids.flatten() {
        let scid_path = scid_entry.path();
        if !scid_path.is_dir() {
            continue;
        }
        let scid_name = scid_entry.file_name().to_string_lossy().into_owned();
        let Ok(containers) = fs::read_dir(&scid_path) else {
            continue;
        };
        for c_entry in containers.flatten() {
            let c_path = c_entry.path();
            if !c_path.is_dir() {
                continue;
            }
            let cname = c_entry.file_name().to_string_lossy().into_owned();
            if is_settings_container_name(&cname) {
                let dst = stage_dir.join(&scid_name).join(&cname);
                if copy_dir_recursive(&c_path, &dst).is_ok() {
                    preserved.push((scid_name.clone(), cname));
                }
            }
        }
    }
    preserved
}

fn copy_user_saves_excluding_settings(src_user_dir: &Path, dst_user_dir: &Path) -> Result<usize, String> {
    fs::create_dir_all(dst_user_dir)
        .map_err(|e| format!("create {}: {e}", dst_user_dir.display()))?;

    // Check if src_user_dir directly contains save containers (flat layout)
    let mut is_flat = false;
    for e in fs::read_dir(src_user_dir)
        .map_err(|e| format!("read {}: {e}", src_user_dir.display()))?
        .flatten()
    {
        if e.path().is_dir()
            && e.file_name()
                .to_str()
                .is_some_and(is_save_container_name)
        {
            is_flat = true;
            break;
        }
    }

    let mut copied_slots = 0usize;

    if is_flat {
        let dst_scid = dst_user_dir.join(SAVE_SCID);
        fs::create_dir_all(&dst_scid).map_err(|e| e.to_string())?;
        for e in fs::read_dir(src_user_dir)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let cname = e.file_name().to_string_lossy().into_owned();
            if !is_save_container_name(&cname) || is_settings_container_name(&cname) {
                continue;
            }
            copy_dir_recursive(&p, &dst_scid.join(&cname))?;
            if parse_sarc_slot(&cname).is_some() {
                copied_slots += 1;
            }
        }
    } else {
        for scid_entry in fs::read_dir(src_user_dir)
            .map_err(|e| e.to_string())?
            .flatten()
        {
            let scid_path = scid_entry.path();
            if !scid_path.is_dir() {
                continue;
            }
            let scid_name = scid_entry.file_name().to_string_lossy().into_owned();
            let dst_scid = dst_user_dir.join(&scid_name);
            fs::create_dir_all(&dst_scid).map_err(|e| e.to_string())?;
            for c_entry in fs::read_dir(&scid_path)
                .map_err(|e| e.to_string())?
                .flatten()
            {
                let c_path = c_entry.path();
                if !c_path.is_dir() {
                    continue;
                }
                let cname = c_entry.file_name().to_string_lossy().into_owned();
                if is_settings_container_name(&cname) {
                    continue;
                }
                copy_dir_recursive(&c_path, &dst_scid.join(&cname))?;
                if parse_sarc_slot(&cname).is_some() {
                    copied_slots += 1;
                }
            }
        }
    }

    Ok(copied_slots)
}

pub(crate) fn import_full_save_inner(
    cfg: &JinxConfig,
    src_user_dir: &Path,
    storage_dir: Option<&Path>,
    source_label: &str,
) -> Result<SaveImportResult, String> {
    if features::is_game_running() {
        return Err("Close the game before importing saves.".into());
    }
    if cfg.runtime_dir.trim().is_empty() {
        return Err("Runtime Directory is not configured.".into());
    }
    if inspect_saves_user_dir(src_user_dir).is_none() {
        return Err(format!("No valid save slots found in {}.", src_user_dir.display()));
    }

    let title_dir = active_title_dir(cfg);
    let active_user_dir = title_dir.join("saves").join(SAVE_USER);
    if canonical_key(src_user_dir) == canonical_key(&active_user_dir) {
        return Err("Selected save folder is already your active save.".into());
    }

    let backup_name = create_safety_backup_if_needed(cfg)?;

    // Preserve our SettingsProfileSettings~* containers in a temporary stage dir
    let stage_dir = std::env::temp_dir().join(format!(
        "jinx-settings-preserve-{}",
        Local::now().format("%Y%m%d%H%M%S%3f")
    ));
    let preserved = stash_settings_containers(&active_user_dir, &stage_dir);

    // Replace active saves\0009000000000001
    if active_user_dir.is_dir() {
        fs::remove_dir_all(&active_user_dir)
            .map_err(|e| format!("clear active saves: {e}"))?;
    }
    let copied_slots = copy_user_saves_excluding_settings(src_user_dir, &active_user_dir)?;

    // Restore our preserved in-game settings containers
    for (scid, cname) in &preserved {
        let src_s = stage_dir.join(scid).join(cname);
        let dst_s = active_user_dir.join(scid).join(cname);
        if src_s.is_dir() {
            let _ = copy_dir_recursive(&src_s, &dst_s);
        }
    }
    let _ = fs::remove_dir_all(&stage_dir);

    // Optionally import sibling storage/ (excluding settings.ini which lives in title_dir)
    let mut imported_storage = false;
    if let Some(st) = storage_dir {
        if st.is_dir() {
            let dst_storage = title_dir.join("storage");
            if dst_storage.is_dir() {
                let _ = fs::remove_dir_all(&dst_storage);
            }
            copy_dir_recursive(st, &dst_storage)?;
            imported_storage = true;
        }
    }

    let scan = scan_saves_blocking(cfg);
    let backups = list_save_backups_inner(cfg);
    let mut notes = Vec::new();
    if imported_storage {
        notes.push("with local storage");
    }
    if !preserved.is_empty() {
        notes.push("in-game settings kept");
    }
    if backup_name.is_some() {
        notes.push("safety backup created");
    }
    let suffix = if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join(" · "))
    };
    let message = format!(
        "Imported {copied_slots} save slot{} from {source_label}{suffix}.",
        if copied_slots == 1 { "" } else { "s" }
    );

    Ok(SaveImportResult {
        scan,
        backups,
        message,
    })
}

// ---------------------------------------------------------------------------
// Tauri Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_active_save_summary(cfg: JinxConfig) -> ActiveSaveSummary {
    build_active_summary(&cfg)
}

#[tauri::command]
pub async fn scan_discovered_saves(cfg: JinxConfig) -> SaveScanResult {
    tauri::async_runtime::spawn_blocking(move || scan_saves_blocking(&cfg))
        .await
        .unwrap_or_else(|_| SaveScanResult {
            active: ActiveSaveSummary {
                has_saves: false,
                saves_root: String::new(),
                slot_count: 0,
                max_completion_pct: 0,
                max_progress_counter: 0,
                latest_unix: 0,
                latest_formatted: String::new(),
                best_mission: String::new(),
                best_is_autosave: false,
                fingerprint: String::new(),
                slots: vec![],
            },
            sources: vec![],
            recommended_id: None,
            has_better_external: false,
            scanned_ms: 0,
        })
}

#[tauri::command]
pub async fn import_discovered_save(
    cfg: JinxConfig,
    saves_user_dir: String,
    storage_dir: Option<String>,
    source_label: String,
    include_storage: bool,
) -> Result<SaveImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let src = PathBuf::from(saves_user_dir.trim());
        let st = if include_storage {
            storage_dir
                .map(|s| PathBuf::from(s.trim()))
                .filter(|p| p.is_dir())
        } else {
            None
        };
        import_full_save_inner(&cfg, &src, st.as_deref(), &source_label)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn import_save_slots(
    cfg: JinxConfig,
    container_paths: Vec<String>,
    source_label: String,
) -> Result<SaveImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if features::is_game_running() {
            return Err("Close the game before importing saves.".into());
        }
        if cfg.runtime_dir.trim().is_empty() {
            return Err("Runtime Directory is not configured.".into());
        }
        if container_paths.is_empty() {
            return Err("Select at least one save slot to import.".into());
        }

        let backup_name = create_safety_backup_if_needed(&cfg)?;
        let active_user_dir = active_title_dir(&cfg).join("saves").join(SAVE_USER);

        // Group validated container paths by SCID
        let mut by_scid: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for raw in &container_paths {
            let p = PathBuf::from(raw.trim());
            if !p.is_dir() {
                continue;
            }
            let Some(cname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !is_save_container_name(cname) || is_settings_container_name(cname) {
                continue;
            }
            let scid = p
                .parent()
                .and_then(|par| par.file_name())
                .and_then(|n| n.to_str())
                .filter(|n| n.len() == 36 && n.contains('-'))
                .unwrap_or(SAVE_SCID)
                .to_owned();
            by_scid.entry(scid).or_default().push(p);
        }

        let mut copied = 0usize;
        for (scid, dirs) in by_scid {
            let dst_scid = active_user_dir.join(&scid);
            fs::create_dir_all(&dst_scid).map_err(|e| e.to_string())?;
            for src_container in dirs {
                let cname = src_container
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_owned();
                let prefix = cname.split('~').next().unwrap_or(&cname);
                // Remove any existing container for the same slot prefix before copying
                if let Ok(existing) = fs::read_dir(&dst_scid) {
                    for ex in existing.flatten() {
                        let ep = ex.path();
                        if !ep.is_dir() {
                            continue;
                        }
                        let ename = ex.file_name().to_string_lossy().into_owned();
                        let eprefix = ename.split('~').next().unwrap_or(&ename);
                        if eprefix.eq_ignore_ascii_case(prefix) {
                            let _ = fs::remove_dir_all(&ep);
                        }
                    }
                }
                copy_dir_recursive(&src_container, &dst_scid.join(&cname))?;
                copied += 1;
            }
        }

        if copied == 0 {
            return Err("None of the selected slots were valid save containers.".into());
        }

        let scan = scan_saves_blocking(&cfg);
        let backups = list_save_backups_inner(&cfg);
        let suffix = if backup_name.is_some() {
            " (other slots & settings kept · safety backup created)"
        } else {
            " (other slots & settings kept)"
        };
        let message = format!(
            "Merged {copied} save slot{} from {source_label}{suffix}.",
            if copied == 1 { "" } else { "s" }
        );
        Ok(SaveImportResult {
            scan,
            backups,
            message,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn open_save_path(path: String) -> Result<(), String> {
    let target = PathBuf::from(path.trim());
    if !target.exists() {
        return Err("Folder does not exist.".into());
    }
    std::process::Command::new("explorer")
        .arg(&target)
        .spawn()
        .map_err(|e| format!("explorer: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_header(ts: u32, pct: u8, counter: u16, mission: &str) -> Vec<u8> {
        let mut buf = vec![0u8; 296];
        buf[0..4].copy_from_slice(&6u32.to_le_bytes());
        buf[16..20].copy_from_slice(&ts.to_le_bytes());
        let pword = ((pct as u32) << 25) | (((counter as u32) & 0x7F) << 18);
        buf[24..28].copy_from_slice(&pword.to_le_bytes());
        let utf16: Vec<u16> = mission.encode_utf16().collect();
        for (i, u) in utf16.iter().enumerate() {
            let off = 36 + i * 2;
            if off + 2 <= 292 {
                buf[off..off + 2].copy_from_slice(&u.to_le_bytes());
            }
        }
        buf
    }

    #[test]
    fn parses_real_header_progress_and_mission() {
        let tmp = std::env::temp_dir().join("jinx-saves-unit-header");
        let _ = fs::remove_dir_all(&tmp);
        let cdir = tmp.join("SARC0015~f3ad35e1a05a7da0");
        let vdir = cdir.join("v12");
        fs::create_dir_all(&vdir).unwrap();
        let hdr = make_header(1_797_667_382, 17, 29, "(Autosave) Home Sweet Home");
        fs::write(vdir.join("0"), vec![1u8; 4096]).unwrap();
        fs::write(vdir.join("1"), &hdr).unwrap();

        let slot = parse_sarc_slot_dir(SAVE_SCID, &cdir).expect("slot parsed");
        assert_eq!(slot.slot, 15);
        assert_eq!(slot.version, 12);
        assert_eq!(slot.completion_pct, 17);
        assert_eq!(slot.progress_counter, 29);
        assert_eq!(slot.saved_unix, 1_797_667_382);
        assert!(slot.is_autosave);
        assert_eq!(slot.display_mission, "Home Sweet Home");
        assert_eq!(slot.payload_kb, 4);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn full_import_preserves_settings_container() {
        let base = std::env::temp_dir().join("jinx-saves-unit-import");
        let _ = fs::remove_dir_all(&base);
        let runtime = base.join("runtime");
        let ext = base.join("vodka");

        let active_scid = runtime
            .join("data")
            .join(SAVE_TITLE)
            .join("saves")
            .join(SAVE_USER)
            .join(SAVE_SCID);
        let my_settings = active_scid.join("SettingsProfileSettings~0b4e25fca06268d0").join("v2");
        fs::create_dir_all(&my_settings).unwrap();
        fs::write(my_settings.join("0"), b"MY-SETTINGS").unwrap();

        let ext_scid = ext.join(SAVE_USER).join(SAVE_SCID);
        let ext_settings = ext_scid.join("SettingsProfileSettings~0b4e25fca06268d0").join("v9");
        fs::create_dir_all(&ext_settings).unwrap();
        fs::write(ext_settings.join("0"), b"THEIR-SETTINGS").unwrap();

        let ext_slot = ext_scid.join("SARC0000~f3a9b4e1a0576c96").join("v3");
        fs::create_dir_all(&ext_slot).unwrap();
        fs::write(ext_slot.join("0"), vec![7u8; 2048]).unwrap();
        fs::write(ext_slot.join("1"), make_header(1_797_667_382, 16, 26, "Recalibration")).unwrap();

        let mut cfg = JinxConfig::default();
        cfg.runtime_dir = runtime.to_string_lossy().into_owned();

        let res = import_full_save_inner(&cfg, &ext.join(SAVE_USER), None, "Vodka")
            .expect("import succeeded");
        assert!(res.scan.active.has_saves);
        assert_eq!(res.scan.active.max_completion_pct, 16);
        assert_eq!(res.scan.active.best_mission, "Recalibration");

        let kept = fs::read(my_settings.join("0")).unwrap();
        assert_eq!(kept, b"MY-SETTINGS");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn ranks_by_progress_then_recency() {
        let active = ActiveSaveSummary {
            has_saves: true,
            saves_root: String::new(),
            slot_count: 1,
            max_completion_pct: 14,
            max_progress_counter: 23,
            latest_unix: 1_797_600_000,
            latest_formatted: String::new(),
            best_mission: "Day Release".into(),
            best_is_autosave: false,
            fingerprint: "aaa".into(),
            slots: vec![],
        };
        let make_src = |pct: u8, cnt: u16, ts: i64, fp: &str| DiscoveredSaveSource {
            id: fp.into(),
            root_path: String::new(),
            saves_user_dir: String::new(),
            storage_dir: None,
            source_label: fp.into(),
            source_detail: String::new(),
            category: "launcher".into(),
            is_active: false,
            matches_active: fp == "aaa",
            is_recommended: false,
            is_better_than_active: false,
            has_storage: false,
            slot_count: 1,
            player_version: 1,
            max_completion_pct: pct,
            max_progress_counter: cnt,
            latest_unix: ts,
            latest_formatted: String::new(),
            total_size_kb: 10,
            fingerprint: fp.into(),
            best_slot: None,
            latest_slot: None,
            slots: vec![],
        };
        assert!(is_strictly_better_than_active(&make_src(17, 29, 1_797_500_000, "b"), &active));
        assert!(is_strictly_better_than_active(&make_src(14, 23, 1_797_600_100, "c"), &active));
        assert!(!is_strictly_better_than_active(&make_src(14, 23, 1_797_600_000, "aaa"), &active));
        assert!(!is_strictly_better_than_active(&make_src(4, 8, 1_797_900_000, "d"), &active));
    }
}
