//! VISE mod-loader updater, rollback, and safe mod-zip installer for Jinx Launcher.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use chrono::Local;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use crate::{updater, JinxConfig};

const VISE_RELEASES_API: &str = "https://api.github.com/repos/letilav0/VISE/releases?per_page=10";
const VISE_RELEASES_PAGE: &str = "https://github.com/letilav0/VISE/releases";
const MAX_VISE_ZIP: u64 = 128 * 1024 * 1024;
const MAX_VISE_MEMBER: u64 = 128 * 1024 * 1024;
const MAX_MOD_ZIP_MEMBER: u64 = 256 * 1024 * 1024;
const MAX_NOTE_BYTES: u64 = 256 * 1024;

const DEFAULT_PRESERVED_FILES: &[&str] = &[
    "vise.ini",
    "plugins/vise-menu-settings.json",
    "plugins/vise-mnk.ini",
];

const PROTECTED_DLLS: &[&str] = &[
    "xinput1_4.dll",
    "version.dll",
    "vicehook.dll",
    "dinput8.dll",
    "vise_core.dll",
    "vise_loader.dll",
    "jinx.exe",
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViseStatus {
    pub installed: bool,
    pub version: Option<String>,
    pub abi: Option<String>,
    pub target_build: Option<String>,
    pub vise_loader_present: bool,
    pub vise_loader_enabled: bool,
    pub stray_proxies: Vec<String>,
    pub latest_backup: Option<String>,
    pub backup_count: usize,
    pub vise_root: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViseUpdateInfo {
    pub installed_version: Option<String>,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_url: String,
    pub published_at: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub checksums_url: Option<String>,
    pub required_abi_hint: Option<String>,
    pub target_build_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViseUpdateResult {
    pub status: ViseStatus,
    pub previous_version: Option<String>,
    pub installed_version: Option<String>,
    pub backup_name: Option<String>,
    pub sha256_verified: bool,
    pub skipped_files: Vec<String>,
    pub preserved_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModZipRouteSummary {
    pub target: String,
    pub count: usize,
    pub total_mb: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModZipPreview {
    pub zip_path: String,
    pub mod_id: String,
    pub mod_name: String,
    pub total_files: usize,
    pub total_mb: f64,
    pub stripped_wrapper: Option<String>,
    pub routes: Vec<ModZipRouteSummary>,
    pub duplicate_files: Vec<String>,
    pub blocked_files: Vec<String>,
    pub required_vise: Option<String>,
    pub required_abi: Option<String>,
    pub installed_vise: Option<String>,
    pub installed_abi: Option<String>,
    pub abi_mismatch: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallResult {
    pub mod_id: String,
    pub installed_count: usize,
    pub skipped_duplicates: usize,
    pub blocked_files: Vec<String>,
    pub installed_disabled: bool,
    pub manifest_path: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ReleaseDto {
    tag_name: String,
    name: Option<String>,
    html_url: Option<String>,
    published_at: Option<String>,
    body: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Debug, Deserialize)]
struct AssetDto {
    name: String,
    #[serde(default)]
    size: u64,
    browser_download_url: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ModManifest {
    schema: String,
    mod_id: String,
    source_zip: String,
    installed_at: String,
    required_vise: Option<String>,
    required_abi: Option<String>,
    installed_disabled: bool,
    files: Vec<String>,
}

fn read_bundle_json(vise_root: &Path) -> Option<serde_json::Value> {
    let raw = fs::read_to_string(vise_root.join("vise-bundle.json")).ok()?;
    serde_json::from_str(&raw).ok()
}

fn list_vise_backups(cfg: &JinxConfig) -> Vec<String> {
    let dir = Path::new(&cfg.runtime_dir).join("backups");
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with("vise-") {
            out.push(name.to_owned());
        }
    }
    out.sort_by(|a, b| b.cmp(a));
    out
}

pub(crate) fn inspect_vise_sync(cfg: &JinxConfig) -> ViseStatus {
    let bin = Path::new(&cfg.runtime_dir).join("bin");
    let vise_root = bin.join("vise");
    let bundle = read_bundle_json(&vise_root);
    let version = bundle
        .as_ref()
        .and_then(|v| v.get("version"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_owned());
    let abi = bundle
        .as_ref()
        .and_then(|v| v.get("abi"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_owned());
    let target_build = bundle
        .as_ref()
        .and_then(|v| v.get("target_build"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_owned());

    let mods_dir = bin.join("mods");
    let loader_enabled = mods_dir.join("vise_loader.dll").is_file();
    let loader_disabled = mods_dir.join("vise_loader.dll.disabled").is_file();

    let mut stray_proxies = Vec::new();
    for candidate in ["xinput1_4.dll", "ViceHook.dll", "version.dll", "dinput8.dll"] {
        if bin.join(candidate).is_file() {
            stray_proxies.push(candidate.to_owned());
        }
    }

    let backups = list_vise_backups(cfg);
    ViseStatus {
        installed: vise_root.join("vise_core.dll").is_file() || bundle.is_some(),
        version,
        abi,
        target_build,
        vise_loader_present: loader_enabled || loader_disabled,
        vise_loader_enabled: loader_enabled,
        stray_proxies,
        latest_backup: backups.first().cloned(),
        backup_count: backups.len(),
        vise_root: vise_root.to_string_lossy().into_owned(),
    }
}

#[tauri::command]
pub fn inspect_vise(cfg: JinxConfig) -> ViseStatus {
    inspect_vise_sync(&cfg)
}

fn pick_vise_windows_asset(assets: &[AssetDto]) -> Option<&AssetDto> {
    assets.iter().find(|a| {
        let lc = a.name.to_ascii_lowercase();
        lc.starts_with("vise-runner-bundle-")
            && lc.contains("windows-x64")
            && lc.ends_with(".zip")
            && !lc.contains("sdk")
            && !lc.contains("kelvaroq")
            && !lc.contains("linux")
    })
}

fn extract_token_after(text: &str, keyword: &str) -> Option<String> {
    let lc = text.to_ascii_lowercase();
    let kw = keyword.to_ascii_lowercase();
    let mut start = 0;
    while let Some(pos) = lc[start..].find(&kw) {
        let after_idx = start + pos + kw.len();
        let slice = &text[after_idx..];
        let trimmed = slice.trim_start_matches(|c: char| {
            c.is_whitespace() || c == ':' || c == '=' || c == 'v' || c == 'V'
        });
        let tok: String = trimmed
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let tok = tok.trim_end_matches('.');
        if tok.contains('.') && tok.len() >= 3 {
            return Some(tok.to_owned());
        }
        start = after_idx;
    }
    None
}

#[tauri::command]
pub fn check_vise_update(cfg: JinxConfig) -> Result<ViseUpdateInfo, String> {
    let status = inspect_vise_sync(&cfg);
    let client = updater::http_client(Duration::from_secs(20))?;
    let resp = client
        .get(VISE_RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("GitHub unreachable: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status()));
    }
    let releases: Vec<ReleaseDto> = resp
        .json()
        .map_err(|e| format!("Invalid VISE release JSON: {e}"))?;
    let rel = releases
        .into_iter()
        .find(|r| !r.draft && !r.prerelease && pick_vise_windows_asset(&r.assets).is_some())
        .ok_or_else(|| {
            "No compatible Windows x64 VISE runner bundle found in GitHub releases.".to_owned()
        })?;

    let asset = pick_vise_windows_asset(&rel.assets);
    let checksums = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"));
    let latest_version = rel.tag_name.trim().to_owned();
    let update_available = match status.version.as_deref() {
        Some(cur) => updater::is_newer(cur, &latest_version),
        None => true,
    };
    let notes = rel.body.unwrap_or_default();
    let required_abi_hint = extract_token_after(&notes, "ABI");
    let target_build_hint = if notes.contains("1.0.2.1") {
        Some("1.0.2.1".to_owned())
    } else {
        None
    };

    Ok(ViseUpdateInfo {
        installed_version: status.version,
        latest_version: latest_version.clone(),
        update_available,
        release_name: rel
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(latest_version),
        release_url: rel
            .html_url
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| VISE_RELEASES_PAGE.to_owned()),
        published_at: rel.published_at.unwrap_or_default(),
        notes,
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
        asset_size: asset.map(|a| a.size),
        checksums_url: checksums.map(|c| c.browser_download_url.clone()),
        required_abi_hint,
        target_build_hint,
    })
}

fn detect_single_wrapper_in_zip<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
) -> Option<String> {
    let mut first_root: Option<String> = None;
    let mut has_files = false;
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let Some(rel) = updater::sanitize_zip_rel(entry.name()) else {
            continue;
        };
        let mut comps = rel.components();
        let Some(Component::Normal(top)) = comps.next() else {
            return None;
        };
        if comps.next().is_none() {
            return None;
        }
        has_files = true;
        let top_str = top.to_string_lossy().into_owned();
        match &first_root {
            None => first_root = Some(top_str),
            Some(prev) if prev.eq_ignore_ascii_case(&top_str) => {}
            Some(_) => return None,
        }
    }
    if has_files {
        first_root
    } else {
        None
    }
}

fn strip_wrapper_prefix(rel: &Path, wrapper: Option<&str>) -> Option<PathBuf> {
    let Some(w) = wrapper else {
        return Some(rel.to_path_buf());
    };
    let mut comps = rel.components();
    match comps.next() {
        Some(Component::Normal(first)) if first.to_string_lossy().eq_ignore_ascii_case(w) => {
            let rest: PathBuf = comps.collect();
            if rest.as_os_str().is_empty() {
                None
            } else {
                Some(rest)
            }
        }
        _ => Some(rel.to_path_buf()),
    }
}

fn collect_bundle_rel_paths(root: &Path, base: &Path, out: &mut HashSet<String>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_bundle_rel_paths(&p, base, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                out.insert(rel.to_string_lossy().replace('\\', "/").to_ascii_lowercase());
            }
        }
    }
}

fn copy_user_extras_forward(
    old_root: &Path,
    new_root: &Path,
    bundle_files: &HashSet<String>,
    preserved_out: &mut Vec<String>,
) {
    fn walk(
        cur: &Path,
        old_root: &Path,
        new_root: &Path,
        bundle_files: &HashSet<String>,
        preserved_out: &mut Vec<String>,
    ) {
        let Ok(entries) = fs::read_dir(cur) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                walk(&p, old_root, new_root, bundle_files, preserved_out);
            } else if p.is_file() {
                let Ok(rel) = p.strip_prefix(old_root) else {
                    continue;
                };
                let rel_norm = rel.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
                if rel_norm == "vise.log" {
                    continue;
                }
                if !bundle_files.contains(&rel_norm) {
                    let dst = new_root.join(rel);
                    if !dst.exists() {
                        if let Some(parent) = dst.parent() {
                            let _ = fs::create_dir_all(parent);
                        }
                        if fs::copy(&p, &dst).is_ok() {
                            preserved_out.push(rel.to_string_lossy().replace('\\', "/"));
                        }
                    }
                }
            }
        }
    }
    walk(old_root, old_root, new_root, bundle_files, preserved_out);
}

#[tauri::command]
pub fn update_vise(
    cfg: JinxConfig,
    download_url: String,
    asset_name: String,
    checksums_url: Option<String>,
    expected_version: String,
) -> Result<ViseUpdateResult, String> {
    let parsed_url = Url::parse(&download_url).map_err(|e| format!("Invalid download URL: {e}"))?;
    if !updater::allowed_host(&parsed_url) {
        return Err("Blocked download URL from untrusted host.".to_owned());
    }
    if asset_name.contains("..") || asset_name.contains('/') || asset_name.contains('\\') {
        return Err("Invalid asset filename.".to_owned());
    }

    let before = inspect_vise_sync(&cfg);
    let runtime = Path::new(&cfg.runtime_dir);
    let bin = runtime.join("bin");
    let vise_root = bin.join("vise");
    let tmp_dl_dir = runtime.join("tmp").join("vise-update");
    let tmp_stage_dir = runtime.join("tmp").join("vise-stage");
    let _ = fs::remove_dir_all(&tmp_dl_dir);
    let _ = fs::remove_dir_all(&tmp_stage_dir);
    fs::create_dir_all(&tmp_dl_dir).map_err(|e| format!("create tmp download dir: {e}"))?;
    fs::create_dir_all(&tmp_stage_dir).map_err(|e| format!("create tmp stage dir: {e}"))?;

    let client = updater::http_client(Duration::from_secs(180))?;

    let mut expected_sha: Option<String> = None;
    if let Some(cs_url) = checksums_url.as_deref() {
        let cs_parsed = Url::parse(cs_url).map_err(|e| format!("Invalid checksums URL: {e}"))?;
        if !updater::allowed_host(&cs_parsed) {
            return Err("Blocked checksums URL from untrusted host.".to_owned());
        }
        let cs_text = client
            .get(cs_parsed)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("fetch SHA256SUMS.txt failed: {e}"))?
            .text()
            .map_err(|e| format!("read SHA256SUMS.txt failed: {e}"))?;
        expected_sha = updater::parse_checksum(&cs_text, &asset_name);
    }

    let zip_path = tmp_dl_dir.join(&asset_name);
    let mut resp = client
        .get(parsed_url)
        .send()
        .map_err(|e| format!("download VISE failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("download VISE HTTP {}", resp.status()));
    }
    let mut out = File::create(&zip_path).map_err(|e| format!("create zip temp file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut total: u64 = 0;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("read download stream: {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_VISE_ZIP {
            let _ = fs::remove_dir_all(&tmp_dl_dir);
            return Err("VISE archive exceeds maximum allowed size (128 MB).".to_owned());
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])
            .map_err(|e| format!("write zip temp file: {e}"))?;
    }
    out.flush().ok();
    drop(out);

    let actual_sha = format!("{:x}", hasher.finalize());
    let sha256_verified = if let Some(exp) = expected_sha.as_deref() {
        if !actual_sha.eq_ignore_ascii_case(exp) {
            let _ = fs::remove_dir_all(&tmp_dl_dir);
            let _ = fs::remove_dir_all(&tmp_stage_dir);
            return Err(format!(
                "SHA-256 mismatch for {asset_name}: expected {exp}, got {actual_sha}"
            ));
        }
        true
    } else {
        false
    };

    let zip_file = File::open(&zip_path).map_err(|e| format!("open downloaded zip: {e}"))?;
    let mut archive = ZipArchive::new(zip_file).map_err(|e| format!("invalid zip archive: {e}"))?;
    let wrapper = detect_single_wrapper_in_zip(&mut archive);
    let mut skipped_files = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry {i}: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        if entry.size() > MAX_VISE_MEMBER {
            let _ = fs::remove_dir_all(&tmp_dl_dir);
            let _ = fs::remove_dir_all(&tmp_stage_dir);
            return Err(format!("Zip member {} exceeds size limit.", entry.name()));
        }
        let Some(clean) = updater::sanitize_zip_rel(entry.name()) else {
            continue;
        };
        let Some(rel) = strip_wrapper_prefix(&clean, wrapper.as_deref()) else {
            continue;
        };
        let file_name_lc = rel
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if before.vise_loader_enabled && file_name_lc == "xinput1_4.dll" {
            skipped_files.push(rel.to_string_lossy().replace('\\', "/"));
            continue;
        }
        let dst = tmp_stage_dir.join(&rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create stage dir: {e}"))?;
        }
        let mut dst_file = File::create(&dst).map_err(|e| format!("create staged file: {e}"))?;
        std::io::copy(&mut entry, &mut dst_file)
            .map_err(|e| format!("extract {}: {e}", rel.display()))?;
    }

    if !tmp_stage_dir.join("vise_core.dll").is_file() {
        let _ = fs::remove_dir_all(&tmp_dl_dir);
        let _ = fs::remove_dir_all(&tmp_stage_dir);
        return Err("Staged VISE archive is missing vise_core.dll; aborting update.".to_owned());
    }

    let mut bundle_files = HashSet::new();
    collect_bundle_rel_paths(&tmp_stage_dir, &tmp_stage_dir, &mut bundle_files);

    let mut backup_name: Option<String> = None;
    let mut backup_path: Option<PathBuf> = None;
    let mut preserved_files = Vec::new();
    if vise_root.exists() {
        let old_ver = before
            .version
            .as_deref()
            .unwrap_or("unknown")
            .trim_start_matches('v')
            .replace(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-', "_");
        let ts = Local::now().format("%Y%m%d-%H%M%S");
        let bname = format!("vise-{old_ver}-{ts}");
        let bdir = runtime.join("backups");
        fs::create_dir_all(&bdir).map_err(|e| format!("create backups dir: {e}"))?;
        let bpath = bdir.join(&bname);

        let old_bundle = read_bundle_json(&vise_root);
        let mut preserve_list: Vec<String> = DEFAULT_PRESERVED_FILES
            .iter()
            .map(|s| s.to_string())
            .collect();
        if let Some(arr) = old_bundle
            .as_ref()
            .and_then(|v| v.get("preserved_user_files"))
            .and_then(|v| v.as_array())
        {
            for item in arr {
                if let Some(s) = item.as_str() {
                    if !preserve_list.iter().any(|x| x.eq_ignore_ascii_case(s)) {
                        preserve_list.push(s.to_owned());
                    }
                }
            }
        }
        for rel_str in preserve_list {
            if let Some(clean) = updater::sanitize_zip_rel(&rel_str) {
                let src = vise_root.join(&clean);
                if src.is_file() {
                    let dst = tmp_stage_dir.join(&clean);
                    if let Some(parent) = dst.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if fs::copy(&src, &dst).is_ok() {
                        preserved_files.push(rel_str);
                    }
                }
            }
        }
        copy_user_extras_forward(&vise_root, &tmp_stage_dir, &bundle_files, &mut preserved_files);

        fs::rename(&vise_root, &bpath).map_err(|e| {
            let _ = fs::remove_dir_all(&tmp_dl_dir);
            let _ = fs::remove_dir_all(&tmp_stage_dir);
            format!("backup bin\\vise\\ failed (is the game running?): {e}")
        })?;
        backup_name = Some(bname);
        backup_path = Some(bpath);
    }

    if let Err(swap_err) = fs::rename(&tmp_stage_dir, &vise_root) {
        if let Some(bp) = backup_path.as_ref() {
            let _ = fs::rename(bp, &vise_root);
        }
        let _ = fs::remove_dir_all(&tmp_dl_dir);
        return Err(format!("swap staged VISE failed (rolled back): {swap_err}"));
    }

    if !vise_root.join("vise_core.dll").is_file() {
        let _ = fs::remove_dir_all(&vise_root);
        if let Some(bp) = backup_path.as_ref() {
            let _ = fs::rename(bp, &vise_root);
        }
        let _ = fs::remove_dir_all(&tmp_dl_dir);
        return Err(
            "Post-update sanity check failed (missing vise_core.dll); rolled back.".to_owned(),
        );
    }

    let _ = fs::remove_dir_all(&tmp_dl_dir);
    let _ = fs::remove_dir_all(&tmp_stage_dir);

    let after = inspect_vise_sync(&cfg);
    let installed_version = after.version.clone().or(Some(expected_version));
    Ok(ViseUpdateResult {
        status: after,
        previous_version: before.version,
        installed_version,
        backup_name,
        sha256_verified,
        skipped_files,
        preserved_files,
    })
}

#[tauri::command]
pub fn rollback_vise(cfg: JinxConfig, backup_name: Option<String>) -> Result<ViseStatus, String> {
    let runtime = Path::new(&cfg.runtime_dir);
    let backups_dir = runtime.join("backups");
    let chosen = match backup_name {
        Some(n) => {
            if n.contains("..") || n.contains('/') || n.contains('\\') || !n.starts_with("vise-") {
                return Err("Invalid VISE backup name.".to_owned());
            }
            n
        }
        None => list_vise_backups(&cfg)
            .into_iter()
            .next()
            .ok_or_else(|| "No VISE backup found in runtime\\backups\\.".to_owned())?,
    };
    let backup_path = backups_dir.join(&chosen);
    if !backup_path.is_dir() || !backup_path.join("vise_core.dll").is_file() {
        return Err(format!("Backup '{chosen}' is missing vise_core.dll."));
    }

    let vise_root = runtime.join("bin").join("vise");
    let prev_tmp = runtime
        .join("tmp")
        .join(format!("vise-rollback-prev-{}", Local::now().format("%Y%m%d-%H%M%S")));
    if vise_root.exists() {
        if let Some(parent) = prev_tmp.parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::rename(&vise_root, &prev_tmp).map_err(|e| {
            format!("move current bin\\vise\\ aside failed (is the game running?): {e}")
        })?;
    }
    if let Err(e) = fs::rename(&backup_path, &vise_root) {
        if prev_tmp.exists() {
            let _ = fs::rename(&prev_tmp, &vise_root);
        }
        return Err(format!("restore backup '{chosen}' failed: {e}"));
    }
    let _ = fs::remove_dir_all(&prev_tmp);
    Ok(inspect_vise_sync(&cfg))
}

fn sanitize_mod_id(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        "custom-mod".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn route_mod_rel(rel: &Path) -> (PathBuf, String) {
    let norm = rel.to_string_lossy().replace('\\', "/");
    let lc = norm.to_ascii_lowercase();
    if lc.starts_with("plugins/") {
        (rel.to_path_buf(), "bin\\vise\\plugins\\".to_owned())
    } else if lc.starts_with("scripts/lib/") {
        (rel.to_path_buf(), "bin\\vise\\scripts\\lib\\".to_owned())
    } else if lc.starts_with("scripts/") {
        (rel.to_path_buf(), "bin\\vise\\scripts\\".to_owned())
    } else {
        (rel.to_path_buf(), "bin\\vise\\".to_owned())
    }
}

fn analyze_mod_zip(
    cfg: &JinxConfig,
    zip_path: &str,
) -> Result<(ModZipPreview, HashSet<String>, Vec<String>), String> {
    let p = Path::new(zip_path);
    if !p.is_file() {
        return Err(format!("Mod zip not found: {zip_path}"));
    }
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom-mod")
        .to_owned();
    let mod_id = sanitize_mod_id(&stem);

    let file = File::open(p).map_err(|e| format!("open mod zip: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("invalid zip archive: {e}"))?;
    let wrapper = detect_single_wrapper_in_zip(&mut archive);

    let mut scripts_crcs: HashMap<String, (u32, u64)> = HashMap::new();
    let mut candidate_entries: Vec<(String, PathBuf, u32, u64)> = Vec::new();
    let mut required_vise: Option<String> = None;
    let mut required_abi: Option<String> = None;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry {i}: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().to_owned();
        let Some(clean) = updater::sanitize_zip_rel(&raw_name) else {
            continue;
        };
        let Some(rel) = strip_wrapper_prefix(&clean, wrapper.as_deref()) else {
            continue;
        };
        let rel_norm = rel.to_string_lossy().replace('\\', "/");
        let rel_lc = rel_norm.to_ascii_lowercase();
        if rel_lc.starts_with("scripts/") {
            let suffix = rel_lc.trim_start_matches("scripts/").to_owned();
            scripts_crcs.insert(suffix, (entry.crc32(), entry.size()));
        }

        if entry.size() > 0 && entry.size() <= MAX_NOTE_BYTES {
            let fname = rel
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if fname.contains("readme")
                || fname.contains("leggimi")
                || fname.contains("install")
                || fname.ends_with(".txt")
                || fname.ends_with(".md")
            {
                let mut text = String::new();
                if entry.read_to_string(&mut text).is_ok() {
                    if required_vise.is_none() {
                        required_vise = extract_token_after(&text, "VISE ");
                    }
                    if required_abi.is_none() {
                        required_abi = extract_token_after(&text, "ABI ");
                    }
                }
            }
        }
        candidate_entries.push((rel_norm, rel, entry.crc32(), entry.size()));
    }

    let mut routes_map: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    let mut duplicate_files = Vec::new();
    let mut duplicate_set = HashSet::new();
    let mut blocked_files = Vec::new();
    let mut total_bytes: u64 = 0;

    for (rel_norm, rel, crc, size) in &candidate_entries {
        let fname_lc = rel
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if PROTECTED_DLLS.contains(&fname_lc.as_str()) {
            blocked_files.push(rel_norm.clone());
            continue;
        }
        let rel_lc = rel_norm.to_ascii_lowercase();
        if !rel_lc.starts_with("scripts/") {
            if let Some((sc_crc, sc_size)) = scripts_crcs.get(&rel_lc) {
                if *sc_crc == *crc && *sc_size == *size {
                    duplicate_files.push(rel_norm.clone());
                    duplicate_set.insert(rel_norm.clone());
                }
            }
        }
        let (_, target) = route_mod_rel(rel);
        let entry = routes_map.entry(target).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += *size;
        total_bytes += *size;
    }

    let routes: Vec<ModZipRouteSummary> = routes_map
        .into_iter()
        .map(|(target, (count, bytes))| ModZipRouteSummary {
            target,
            count,
            total_mb: (bytes as f64) / (1024.0 * 1024.0),
        })
        .collect();

    let status = inspect_vise_sync(cfg);
    let mut abi_mismatch = false;
    let mut warnings = Vec::new();

    if let Some(req_v) = required_vise.as_deref() {
        match status.version.as_deref() {
            Some(inst_v) if updater::is_newer(inst_v, req_v) => {
                abi_mismatch = true;
                warnings.push(format!(
                    "Mod requires VISE {req_v}+ but installed VISE is {inst_v}."
                ));
            }
            None => {
                abi_mismatch = true;
                warnings.push(format!(
                    "Mod requires VISE {req_v}+ but VISE is not installed."
                ));
            }
            _ => {}
        }
    }
    if !blocked_files.is_empty() {
        warnings.push(format!(
            "Blocked {} protected core/proxy file(s) from overwriting Jinx or VISE loaders.",
            blocked_files.len()
        ));
    }
    if !duplicate_files.is_empty() {
        warnings.push(format!(
            "Detected {} duplicate file(s) outside scripts\\ that already exist inside scripts\\.",
            duplicate_files.len()
        ));
    }

    let preview = ModZipPreview {
        zip_path: zip_path.to_owned(),
        mod_id,
        mod_name: stem,
        total_files: candidate_entries.len(),
        total_mb: (total_bytes as f64) / (1024.0 * 1024.0),
        stripped_wrapper: wrapper,
        routes,
        duplicate_files,
        blocked_files: blocked_files.clone(),
        required_vise,
        required_abi,
        installed_vise: status.version,
        installed_abi: status.abi,
        abi_mismatch,
        warnings,
    };

    Ok((preview, duplicate_set, blocked_files))
}

#[tauri::command]
pub fn pick_mod_zip() -> Option<String> {
    rfd::FileDialog::new()
        .set_title("Select VISE Mod Archive (.zip)")
        .add_filter("ZIP Archive", &["zip"])
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn preview_mod_zip(cfg: JinxConfig, zip_path: String) -> Result<ModZipPreview, String> {
    let (preview, _, _) = analyze_mod_zip(&cfg, &zip_path)?;
    Ok(preview)
}

#[tauri::command]
pub fn install_mod_zip(
    cfg: JinxConfig,
    zip_path: String,
    skip_duplicates: bool,
    install_disabled: bool,
) -> Result<ModInstallResult, String> {
    let (preview, duplicate_set, blocked_files) = analyze_mod_zip(&cfg, &zip_path)?;
    let blocked_set: HashSet<String> = blocked_files.iter().cloned().collect();
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    fs::create_dir_all(&vise_root).map_err(|e| format!("create bin\\vise\\: {e}"))?;

    let file = File::open(&zip_path).map_err(|e| format!("open mod zip: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("invalid zip archive: {e}"))?;
    let mut installed_files = Vec::new();
    let mut skipped_duplicates = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("zip entry {i}: {e}"))?;
        if entry.is_dir() {
            continue;
        }
        if entry.size() > MAX_MOD_ZIP_MEMBER {
            return Err(format!(
                "Zip member {} exceeds size limit (256 MB).",
                entry.name()
            ));
        }
        let Some(clean) = updater::sanitize_zip_rel(entry.name()) else {
            continue;
        };
        let Some(rel) = strip_wrapper_prefix(&clean, preview.stripped_wrapper.as_deref()) else {
            continue;
        };
        let rel_norm = rel.to_string_lossy().replace('\\', "/");
        if blocked_set.contains(&rel_norm) {
            continue;
        }
        if skip_duplicates && duplicate_set.contains(&rel_norm) {
            skipped_duplicates += 1;
            continue;
        }
        let (mut target_rel, _) = route_mod_rel(&rel);
        if install_disabled {
            let ext = target_rel
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let comp_count = target_rel.components().count();
            if comp_count == 2 && matches!(ext.as_str(), "asi" | "dll" | "luau" | "lua") {
                let mut fname = target_rel
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_owned();
                fname.push_str(".disabled");
                target_rel.set_file_name(fname);
            }
        }
        let dst = vise_root.join(&target_rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create dir {}: {e}", parent.display()))?;
        }
        let mut dst_file =
            File::create(&dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
        std::io::copy(&mut entry, &mut dst_file)
            .map_err(|e| format!("extract {}: {e}", target_rel.display()))?;
        installed_files.push(target_rel.to_string_lossy().replace('\\', "/"));
    }

    let manifest_dir = vise_root.join(".jinx-mods");
    fs::create_dir_all(&manifest_dir).map_err(|e| format!("create .jinx-mods dir: {e}"))?;
    let manifest_path = manifest_dir.join(format!("{}.json", preview.mod_id));
    let source_zip = Path::new(&zip_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown.zip")
        .to_owned();
    let manifest = ModManifest {
        schema: "jinx.mod_manifest.v1".to_owned(),
        mod_id: preview.mod_id.clone(),
        source_zip,
        installed_at: Local::now().to_rfc3339(),
        required_vise: preview.required_vise,
        required_abi: preview.required_abi,
        installed_disabled: install_disabled,
        files: installed_files.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("serialize mod manifest: {e}"))?;
    fs::write(&manifest_path, manifest_json).map_err(|e| format!("write mod manifest: {e}"))?;

    Ok(ModInstallResult {
        mod_id: preview.mod_id,
        installed_count: installed_files.len(),
        skipped_duplicates,
        blocked_files,
        installed_disabled: install_disabled,
        manifest_path: manifest_path.to_string_lossy().into_owned(),
        warnings: preview.warnings,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModSummary {
    pub mod_id: String,
    pub source_zip: String,
    pub installed_at: String,
    pub required_vise: Option<String>,
    pub required_abi: Option<String>,
    pub file_count: usize,
    pub entrypoint_count: usize,
    pub enabled_count: usize,
    pub disabled_count: usize,
    pub missing_count: usize,
    pub total_mb: f64,
    pub state: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModUninstallResult {
    pub mod_id: String,
    pub deleted_count: usize,
    pub skipped_shared: usize,
    pub skipped_protected: usize,
    pub pruned_dirs: usize,
}

fn validate_mod_id(mod_id: &str) -> Result<(), String> {
    if mod_id.is_empty()
        || mod_id.contains("..")
        || mod_id.contains('/')
        || mod_id.contains('\\')
    {
        return Err("Invalid mod id.".to_owned());
    }
    Ok(())
}

fn normalize_variant_key(raw_rel: &str) -> String {
    let s = raw_rel.replace('\\', "/").to_ascii_lowercase();
    s.strip_suffix(".disabled").unwrap_or(&s).to_owned()
}

fn resolve_contained_path(vise_root: &Path, raw_rel: &str) -> Option<(PathBuf, PathBuf)> {
    let rel = updater::sanitize_zip_rel(raw_rel)?;
    let full = vise_root.join(&rel);
    if !full.starts_with(vise_root) {
        return None;
    }
    Some((rel, full))
}

fn variant_paths(full: &Path) -> (PathBuf, PathBuf) {
    let name = full
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_owned();
    if let Some(base) = name.strip_suffix(".disabled") {
        (full.with_file_name(base), full.to_path_buf())
    } else {
        (full.to_path_buf(), full.with_file_name(format!("{name}.disabled")))
    }
}

fn is_mod_entrypoint(rel: &Path) -> bool {
    let mut comps = rel.components();
    let Some(Component::Normal(dir)) = comps.next() else {
        return false;
    };
    let Some(Component::Normal(file)) = comps.next() else {
        return false;
    };
    if comps.next().is_some() {
        return false;
    }
    let dir_lc = dir.to_string_lossy().to_ascii_lowercase();
    if dir_lc != "plugins" && dir_lc != "scripts" {
        return false;
    }
    let fname = file.to_string_lossy().to_ascii_lowercase();
    let stripped = fname.strip_suffix(".disabled").unwrap_or(&fname);
    let ext = Path::new(stripped)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    matches!(ext, "asi" | "dll" | "luau" | "lua")
}

fn read_manifest_file(path: &Path) -> Option<ModManifest> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

#[tauri::command]
pub fn list_installed_mods(cfg: JinxConfig) -> Vec<InstalledModSummary> {
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    let manifest_dir = vise_root.join(".jinx-mods");
    let Ok(entries) = fs::read_dir(manifest_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() || p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Some(manifest) = read_manifest_file(&p) else {
            continue;
        };
        let mut entrypoint_count = 0usize;
        let mut enabled_count = 0usize;
        let mut disabled_count = 0usize;
        let mut missing_count = 0usize;
        let mut total_bytes = 0u64;

        for rel_str in &manifest.files {
            let Some((rel, full)) = resolve_contained_path(&vise_root, rel_str) else {
                missing_count += 1;
                continue;
            };
            let (en_path, dis_path) = variant_paths(&full);
            let is_ep = is_mod_entrypoint(&rel);
            if is_ep {
                entrypoint_count += 1;
            }
            if en_path.is_file() {
                if is_ep {
                    enabled_count += 1;
                }
                total_bytes += fs::metadata(&en_path).map(|m| m.len()).unwrap_or(0);
            } else if dis_path.is_file() {
                if is_ep {
                    disabled_count += 1;
                }
                total_bytes += fs::metadata(&dis_path).map(|m| m.len()).unwrap_or(0);
            } else {
                missing_count += 1;
            }
        }

        let state = if entrypoint_count == 0 {
            "no-entrypoints"
        } else if enabled_count > 0 && disabled_count == 0 {
            "enabled"
        } else if disabled_count > 0 && enabled_count == 0 {
            "disabled"
        } else if enabled_count > 0 && disabled_count > 0 {
            "partial"
        } else {
            "disabled"
        };

        out.push(InstalledModSummary {
            mod_id: manifest.mod_id,
            source_zip: manifest.source_zip,
            installed_at: manifest.installed_at,
            required_vise: manifest.required_vise,
            required_abi: manifest.required_abi,
            file_count: manifest.files.len(),
            entrypoint_count,
            enabled_count,
            disabled_count,
            missing_count,
            total_mb: (total_bytes as f64) / (1024.0 * 1024.0),
            state: state.to_owned(),
        });
    }
    out.sort_by(|a, b| a.mod_id.cmp(&b.mod_id));
    out
}

#[tauri::command]
pub fn toggle_installed_mod(
    cfg: JinxConfig,
    mod_id: String,
    enable: bool,
) -> Result<Vec<InstalledModSummary>, String> {
    if crate::features::is_game_running() {
        return Err("Close jinx.exe before toggling installed mods.".to_owned());
    }
    validate_mod_id(&mod_id)?;
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    let manifest_path = vise_root.join(".jinx-mods").join(format!("{mod_id}.json"));
    let mut manifest = read_manifest_file(&manifest_path)
        .ok_or_else(|| format!("Mod manifest not found for '{mod_id}'."))?;

    let mut updated_files = Vec::with_capacity(manifest.files.len());
    for rel_str in &manifest.files {
        let Some((rel, full)) = resolve_contained_path(&vise_root, rel_str) else {
            updated_files.push(rel_str.clone());
            continue;
        };
        if !is_mod_entrypoint(&rel) {
            updated_files.push(rel_str.clone());
            continue;
        }
        let (en_path, dis_path) = variant_paths(&full);
        if enable {
            if dis_path.is_file() && !en_path.exists() {
                fs::rename(&dis_path, &en_path)
                    .map_err(|e| format!("enable {}: {e}", rel.display()))?;
            }
            let base = rel_str.replace('\\', "/");
            updated_files.push(base.strip_suffix(".disabled").unwrap_or(&base).to_owned());
        } else {
            if en_path.is_file() && !dis_path.exists() {
                fs::rename(&en_path, &dis_path)
                    .map_err(|e| format!("disable {}: {e}", rel.display()))?;
            }
            let base = rel_str.replace('\\', "/");
            if base.ends_with(".disabled") {
                updated_files.push(base);
            } else {
                updated_files.push(format!("{base}.disabled"));
            }
        }
    }

    manifest.files = updated_files;
    manifest.installed_disabled = !enable;
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("serialize updated manifest: {e}"))?;
    fs::write(&manifest_path, json).map_err(|e| format!("write updated manifest: {e}"))?;

    Ok(list_installed_mods(cfg))
}

#[tauri::command]
pub fn uninstall_mod(cfg: JinxConfig, mod_id: String) -> Result<ModUninstallResult, String> {
    if crate::features::is_game_running() {
        return Err("Close jinx.exe before uninstalling mods.".to_owned());
    }
    validate_mod_id(&mod_id)?;
    let vise_root = Path::new(&cfg.runtime_dir).join("bin").join("vise");
    let manifest_dir = vise_root.join(".jinx-mods");
    let manifest_path = manifest_dir.join(format!("{mod_id}.json"));
    let manifest = read_manifest_file(&manifest_path)
        .ok_or_else(|| format!("Mod manifest not found for '{mod_id}'."))?;

    // Collect files claimed by other installed mod manifests
    let mut shared_keys: HashSet<String> = HashSet::new();
    if let Ok(entries) = fs::read_dir(&manifest_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file()
                || p.extension().and_then(|e| e.to_str()) != Some("json")
                || p == manifest_path
            {
                continue;
            }
            if let Some(other) = read_manifest_file(&p) {
                for f in other.files {
                    shared_keys.insert(normalize_variant_key(&f));
                }
            }
        }
    }

    let plugins_root = vise_root.join("plugins");
    let scripts_root = vise_root.join("scripts");
    let mut deleted_count = 0usize;
    let mut skipped_shared = 0usize;
    let mut skipped_protected = 0usize;
    let mut dirs_to_prune: HashSet<PathBuf> = HashSet::new();

    for rel_str in &manifest.files {
        let key = normalize_variant_key(rel_str);
        if shared_keys.contains(&key) {
            skipped_shared += 1;
            continue;
        }
        let Some((rel, full)) = resolve_contained_path(&vise_root, rel_str) else {
            continue;
        };
        let base_name = rel
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let stripped_name = base_name.strip_suffix(".disabled").unwrap_or(&base_name);
        if PROTECTED_DLLS.contains(&stripped_name) {
            skipped_protected += 1;
            continue;
        }

        let (en_path, dis_path) = variant_paths(&full);
        let mut removed_any = false;
        for candidate in [en_path, dis_path] {
            if candidate.is_file() && candidate.starts_with(&vise_root) {
                fs::remove_file(&candidate)
                    .map_err(|e| format!("delete {}: {e}", candidate.display()))?;
                deleted_count += 1;
                removed_any = true;
            }
        }
        if removed_any {
            let mut cur = full.parent();
            while let Some(d) = cur {
                if d == vise_root || d == plugins_root || d == scripts_root {
                    break;
                }
                if !d.starts_with(&vise_root) {
                    break;
                }
                dirs_to_prune.insert(d.to_path_buf());
                cur = d.parent();
            }
        }
    }

    // Prune empty subdirectories deepest-first without removing root plugins/ or scripts/
    let mut prune_list: Vec<PathBuf> = dirs_to_prune.into_iter().collect();
    prune_list.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    let mut pruned_dirs = 0usize;
    for d in prune_list {
        if d == vise_root || d == plugins_root || d == scripts_root {
            continue;
        }
        if d.is_dir() && d.starts_with(&vise_root) {
            if let Ok(mut rd) = fs::read_dir(&d) {
                if rd.next().is_none() && fs::remove_dir(&d).is_ok() {
                    pruned_dirs += 1;
                }
            }
        }
    }

    fs::remove_file(&manifest_path).map_err(|e| format!("remove mod manifest: {e}"))?;

    Ok(ModUninstallResult {
        mod_id,
        deleted_count,
        skipped_shared,
        skipped_protected,
        pruned_dirs,
    })
}