//! Dual-source release autoupdater (GitHub primary, git.gtahub.st mirror fallback)
//! with SHA-256 verification, atomic runtime + launcher self-swap, and rollback support.

use std::cmp::Ordering;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use reqwest::redirect::Policy;
use reqwest::Url;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

use crate::JinxConfig;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ASSET_NAME: &str = "jinx-win64.zip";
pub const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";

const MAX_RELEASE_ZIP: u64 = 256 * 1024 * 1024;
const MAX_RELEASE_MEMBER: u64 = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    GitHub,
    Mirror,
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::GitHub => "GitHub",
            Source::Mirror => "git.gtahub.st",
        }
    }

    fn api(self) -> &'static str {
        match self {
            Source::GitHub => concat!("https://", "api.github.com/repos/GetJinxedSis/Jinx/releases"),
            Source::Mirror => concat!("https://", "git.gtahub.st/api/v1/repos/GetJinxedSis/Jinx/releases"),
        }
    }

    fn releases_page(self) -> &'static str {
        match self {
            Source::GitHub => concat!("https://", "github.com/GetJinxedSis/Jinx/releases"),
            Source::Mirror => concat!("https://", "git.gtahub.st/GetJinxedSis/Jinx/releases"),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub installed_runtime_version: Option<String>,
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
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgress {
    pub stage: String,
    pub message: String,
    pub bytes: u64,
    pub total: Option<u64>,
}

#[derive(Deserialize)]
struct ReleaseDto {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    name: Option<String>,
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Deserialize)]
struct AssetDto {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: String,
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let stripped = stripped.split_once('+').map_or(stripped, |(v, _)| v);
    let (core, pre) = match stripped.split_once('-') {
        Some((c, p)) => (c, p.to_owned()),
        None => (stripped, String::new()),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub(crate) fn allowed_host(url: &Url) -> bool {
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    matches!(
        url.host_str(),
        Some(
            "api.github.com"
                | "github.com"
                | "objects.githubusercontent.com"
                | "release-assets.githubusercontent.com"
                | "uploads.github.com"
                | "git.gtahub.st"
                | "lucia.st"
        )
    )
}

pub(crate) fn http_client(timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .https_only(true)
        .referer(false)
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() > 10 {
                attempt.error("Too many redirects")
            } else if allowed_host(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("Blocked redirect to untrusted host")
            }
        }))
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .user_agent(format!("Jinx-Launcher/{CURRENT_VERSION}"))
        .build()
        .map_err(|e| format!("HTTP client init failed: {e}"))
}

pub fn read_installed_runtime_version(runtime_dir: &str) -> Option<String> {
    let p = Path::new(runtime_dir).join("bin").join("version.json");
    let raw = fs::read_to_string(p).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    val.get("version")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn pick_release_asset(assets: &[AssetDto]) -> Option<&AssetDto> {
    assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(ASSET_NAME))
        .or_else(|| {
            assets.iter().find(|a| {
                let lc = a.name.to_ascii_lowercase();
                lc.starts_with("jinx") && lc.ends_with(".zip")
            })
        })
        .or_else(|| {
            assets.iter().find(|a| {
                let lc = a.name.to_ascii_lowercase();
                lc.starts_with("jinx") && lc.ends_with(".exe")
            })
        })
}

fn to_update_info(
    rel: ReleaseDto,
    source: Source,
    installed_runtime: Option<String>,
) -> UpdateInfo {
    let asset = pick_release_asset(&rel.assets);
    let checksums = rel
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(CHECKSUMS_NAME));
    let latest_version = rel.tag_name.trim().to_owned();
    let effective_current = installed_runtime
        .as_deref()
        .filter(|v| parse_semver(v).is_some())
        .unwrap_or(CURRENT_VERSION);
    let update_available =
        is_newer(CURRENT_VERSION, &latest_version) || is_newer(effective_current, &latest_version);

    UpdateInfo {
        current_version: format!("v{CURRENT_VERSION}"),
        installed_runtime_version: installed_runtime,
        latest_version: latest_version.clone(),
        update_available,
        release_name: rel
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(latest_version),
        release_url: if rel.html_url.is_empty() {
            source.releases_page().to_owned()
        } else {
            rel.html_url
        },
        published_at: rel.published_at,
        notes: rel.body.unwrap_or_default(),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
        asset_size: asset.map(|a| a.size),
        checksums_url: checksums.map(|c| c.browser_download_url.clone()),
        source: source.name().to_owned(),
    }
}

fn fetch_releases_from(source: Source) -> Result<Vec<ReleaseDto>, String> {
    let client = http_client(Duration::from_secs(20))?;
    let resp = client
        .get(source.api())
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| format!("{} unreachable: {e}", source.name()))?;
    if !resp.status().is_success() {
        return Err(format!("{} returned HTTP {}", source.name(), resp.status()));
    }
    let list: Vec<ReleaseDto> = resp
        .json()
        .map_err(|e| format!("{} returned invalid release JSON: {e}", source.name()))?;
    Ok(list
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .collect())
}

fn fetch_releases_dual() -> Result<(Source, Vec<ReleaseDto>), String> {
    match fetch_releases_from(Source::GitHub) {
        Ok(list) if !list.is_empty() => Ok((Source::GitHub, list)),
        gh_res => match fetch_releases_from(Source::Mirror) {
            Ok(list) if !list.is_empty() => Ok((Source::Mirror, list)),
            mirror_res => match gh_res {
                Ok(empty) => Ok((Source::GitHub, empty)),
                Err(gh_err) => Err(format!(
                    "Release check failed (GitHub: {gh_err}; git.gtahub.st: {})",
                    mirror_res.err().unwrap_or_else(|| "no releases".into())
                )),
            },
        },
    }
}

pub(crate) fn parse_checksum(contents: &str, filename: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next().unwrap_or("").trim_start_matches('*');
        if hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
            && (name.eq_ignore_ascii_case(filename)
                || Path::new(name)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(filename)))
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub(crate) fn sanitize_zip_rel(raw: &str) -> Option<PathBuf> {
    let norm = raw.replace('\\', "/");
    let p = Path::new(&norm);
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => out.push(s),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        None
    } else {
        Some(out)
    }
}

pub fn cleanup_old_launcher() {
    if let Ok(exe) = std::env::current_exe() {
        let mut os = exe.into_os_string();
        os.push(".old");
        let old = PathBuf::from(os);
        if old.is_file() {
            let _ = fs::remove_file(&old);
        }
    }
}

#[tauri::command]
pub async fn check_for_update(cfg: JinxConfig) -> Result<UpdateInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let installed_rt = read_installed_runtime_version(&cfg.runtime_dir);
        let (source, mut list) = fetch_releases_dual()?;
        if list.is_empty() {
            return Ok(UpdateInfo {
                current_version: format!("v{CURRENT_VERSION}"),
                installed_runtime_version: installed_rt,
                latest_version: format!("v{CURRENT_VERSION}"),
                update_available: false,
                release_name: format!("Jinx v{CURRENT_VERSION}"),
                release_url: source.releases_page().to_owned(),
                published_at: String::new(),
                notes: "No published releases found yet.".into(),
                asset_url: None,
                asset_name: None,
                asset_size: None,
                checksums_url: None,
                source: source.name().to_owned(),
            });
        }
        list.sort_by(|a, b| parse_semver(&b.tag_name).cmp(&parse_semver(&a.tag_name)));
        Ok(to_update_info(list.remove(0), source, installed_rt))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_releases(cfg: JinxConfig) -> Result<Vec<UpdateInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let installed_rt = read_installed_runtime_version(&cfg.runtime_dir);
        let (source, mut list) = fetch_releases_dual()?;
        list.sort_by(|a, b| parse_semver(&b.tag_name).cmp(&parse_semver(&a.tag_name)));
        Ok(list
            .into_iter()
            .take(10)
            .map(|r| to_update_info(r, source, installed_rt.clone()))
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    cfg: JinxConfig,
    tag: String,
    asset_url: String,
    asset_name: String,
    checksums_url: Option<String>,
) -> Result<String, String> {
    let app_for_relaunch = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || -> Result<(String, Option<PathBuf>), String> {
        if crate::features::is_game_running() {
            return Err("Close Jinx / the running game before installing an update.".into());
        }
        let parsed_url = Url::parse(&asset_url).map_err(|e| format!("Invalid asset URL: {e}"))?;
        if !allowed_host(&parsed_url) {
            return Err("Refused untrusted update download URL.".into());
        }

        let bin_dir = crate::runtime_bin_dir(&cfg)?;
        let client = http_client(Duration::from_secs(300))?;

        // 1. Optional SHA256SUMS.txt fetch
        let expected_sha = if let Some(cs_url) = checksums_url.as_deref() {
            let parsed_cs = Url::parse(cs_url).map_err(|e| format!("Invalid checksum URL: {e}"))?;
            if !allowed_host(&parsed_cs) {
                return Err("Refused untrusted checksum URL.".into());
            }
            let _ = app.emit(
                "update-progress",
                UpdateProgress {
                    stage: "checksum".into(),
                    message: format!("Fetching {CHECKSUMS_NAME}..."),
                    bytes: 0,
                    total: None,
                },
            );
            let txt = client
                .get(parsed_cs)
                .send()
                .map_err(|e| format!("Checksum fetch failed: {e}"))?
                .error_for_status()
                .map_err(|e| format!("Checksum HTTP error: {e}"))?
                .text()
                .map_err(|e| format!("Read checksums: {e}"))?;
            let found = parse_checksum(&txt, &asset_name)
                .ok_or_else(|| format!("{CHECKSUMS_NAME} did not contain an entry for {asset_name}"))?;
            Some(found)
        } else {
            None
        };

        // 2. Download asset with progress events
        let stage_dir = std::env::temp_dir().join(format!(
            "jinx-update-{}",
            chrono::Local::now().timestamp_millis()
        ));
        fs::create_dir_all(&stage_dir).map_err(|e| format!("create temp dir: {e}"))?;
        let dl_path = stage_dir.join(&asset_name);

        let mut resp = client
            .get(parsed_url)
            .send()
            .map_err(|e| format!("Download failed: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Download HTTP error: {e}"))?;
        let total = resp.content_length();
        if let Some(t) = total {
            if t > MAX_RELEASE_ZIP {
                return Err(format!("Release asset exceeds size limit ({t} bytes)"));
            }
        }

        let mut out = File::create(&dl_path).map_err(|e| format!("create temp file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut received = 0u64;
        let mut last_emit = Instant::now();
        loop {
            let n = resp.read(&mut buf).map_err(|e| format!("read stream: {e}"))?;
            if n == 0 {
                break;
            }
            received += n as u64;
            if received > MAX_RELEASE_ZIP {
                let _ = fs::remove_dir_all(&stage_dir);
                return Err("Release asset exceeded maximum size.".into());
            }
            out.write_all(&buf[..n]).map_err(|e| format!("write temp: {e}"))?;
            hasher.update(&buf[..n]);
            if last_emit.elapsed() >= Duration::from_millis(120) {
                last_emit = Instant::now();
                let _ = app.emit(
                    "update-progress",
                    UpdateProgress {
                        stage: "downloading".into(),
                        message: format!("Downloading {asset_name}..."),
                        bytes: received,
                        total,
                    },
                );
            }
        }
        out.flush().map_err(|e| e.to_string())?;
        drop(out);

        let actual_sha = format!("{:x}", hasher.finalize());
        if let Some(ref expected) = expected_sha {
            if !actual_sha.eq_ignore_ascii_case(expected) {
                let _ = fs::remove_dir_all(&stage_dir);
                return Err(format!(
                    "SHA-256 verification failed for {asset_name} (got {actual_sha}, expected {expected})"
                ));
            }
        }

        let _ = app.emit(
            "update-progress",
            UpdateProgress {
                stage: "installing".into(),
                message: format!("Installing {tag}..."),
                bytes: received,
                total,
            },
        );

        let mut relaunch_exe: Option<PathBuf> = None;
        let mut installed_parts: Vec<String> = Vec::new();

        if asset_name.to_ascii_lowercase().ends_with(".exe") {
            let bytes = fs::read(&dl_path).map_err(|e| e.to_string())?;
            let dest = bin_dir.join("jinx.exe");
            let part = bin_dir.join("jinx.exe.new");
            fs::write(&part, &bytes).map_err(|e| format!("stage jinx.exe: {e}"))?;
            if dest.exists() {
                let _ = fs::remove_file(&dest);
            }
            fs::rename(&part, &dest).map_err(|e| format!("replace jinx.exe: {e}"))?;
            installed_parts.push("jinx.exe".into());
        } else {
            let f = File::open(&dl_path).map_err(|e| format!("open zip: {e}"))?;
            let mut archive = ZipArchive::new(f).map_err(|e| format!("invalid zip: {e}"))?;
            let mut runtime_entries: Vec<(PathBuf, Vec<u8>)> = Vec::new();
            let mut launcher_bytes: Option<Vec<u8>> = None;

            for i in 0..archive.len() {
                let mut member = archive.by_index(i).map_err(|e| format!("zip entry: {e}"))?;
                if member.is_dir() {
                    continue;
                }
                let Some(rel) = sanitize_zip_rel(member.name()) else {
                    continue;
                };
                if member.size() > MAX_RELEASE_MEMBER {
                    return Err(format!("Entry {} exceeds member size limit", rel.display()));
                }
                let mut bytes = Vec::with_capacity(member.size() as usize);
                member
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("extract {}: {e}", rel.display()))?;

                let file_name_lc = rel
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if file_name_lc == "jinx-launcher.exe" {
                    launcher_bytes = Some(bytes);
                } else {
                    // Strip leading "bin/" or "runtime/bin/" prefix if packaged that way
                    let stripped = rel
                        .strip_prefix("runtime/bin")
                        .or_else(|_| rel.strip_prefix("bin"))
                        .unwrap_or(&rel)
                        .to_path_buf();
                    runtime_entries.push((stripped, bytes));
                }
            }

            // Replace jinx.exe first so any locked file aborts cleanly before touching other files
            runtime_entries.sort_by_key(|(p, _)| p != Path::new("jinx.exe"));
            for (rel, bytes) in runtime_entries {
                let dest = bin_dir.join(&rel);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("mkdir: {e}"))?;
                }
                let part = dest.with_extension("jinx.part");
                fs::write(&part, &bytes).map_err(|e| format!("stage {}: {e}", rel.display()))?;
                if dest.exists() {
                    let _ = fs::remove_file(&dest);
                }
                fs::rename(&part, &dest).map_err(|e| {
                    let _ = fs::remove_file(&part);
                    format!("replace {} (is the game open?): {e}", rel.display())
                })?;
                if rel == Path::new("jinx.exe") {
                    installed_parts.push("jinx.exe".into());
                }
            }

            if let Some(lbytes) = launcher_bytes {
                if let Ok(cur_exe) = std::env::current_exe() {
                    let mut old_os = cur_exe.clone().into_os_string();
                    old_os.push(".old");
                    let old_exe = PathBuf::from(old_os);
                    let _ = fs::remove_file(&old_exe);
                    let part = cur_exe.with_extension("exe.new");
                    fs::write(&part, &lbytes).map_err(|e| format!("stage launcher: {e}"))?;
                    fs::rename(&cur_exe, &old_exe)
                        .map_err(|e| format!("backup running launcher: {e}"))?;
                    if let Err(e) = fs::rename(&part, &cur_exe) {
                        let _ = fs::rename(&old_exe, &cur_exe);
                        let _ = fs::remove_file(&part);
                        return Err(format!("swap launcher: {e}"));
                    }
                    relaunch_exe = Some(cur_exe);
                    installed_parts.push("jinx-launcher.exe".into());
                }
            }
        }

        // Write bin\version.json
        let ver_json = serde_json::json!({
            "version": tag,
            "sha256": actual_sha,
            "updatedAt": chrono::Local::now().to_rfc3339(),
        });
        let _ = fs::write(
            bin_dir.join("version.json"),
            serde_json::to_string_pretty(&ver_json).unwrap_or_default(),
        );

        let _ = fs::remove_dir_all(&stage_dir);
        let _ = app.emit(
            "update-progress",
            UpdateProgress {
                stage: "done".into(),
                message: format!("Installed {tag} ({})", installed_parts.join(" + ")),
                bytes: received,
                total,
            },
        );

        Ok((
            format!(
                "Updated to {tag} ({}){}",
                installed_parts.join(" + "),
                if relaunch_exe.is_some() {
                    " — restarting launcher..."
                } else {
                    ""
                }
            ),
            relaunch_exe,
        ))
    })
    .await
    .map_err(|e| e.to_string())??;

    if let Some(exe) = result.1 {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            let _ = Command::new(&exe).spawn();
            app_for_relaunch.exit(0);
        });
    }

    Ok(result.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_ordering_and_checksum_parsing() {
        assert!(is_newer("0.2.0", "v0.3.0"));
        assert!(!is_newer("0.3.0", "v0.3.0"));
        assert!(!is_newer("0.3.0", "v0.2.0"));
        assert!(is_newer("0.3.0-beta.1", "v0.3.0"));

        let sums = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  jinx-win64.zip\n";
        assert_eq!(
            parse_checksum(sums, "jinx-win64.zip").as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert!(parse_checksum(sums, "other.zip").is_none());
    }
}
