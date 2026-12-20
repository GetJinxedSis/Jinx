//! SHA-256-verified runtime DLL catalog, installer, and verifier for Jinx Launcher.
//! Pinned hashes & upstream publisher URLs ported from VODKA's runtime manifest.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::blocking::Client;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

use crate::{copy_dir_recursive, JinxConfig};

const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_MEMBER: u64 = 192 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Member {
    name: &'static str,
    in_archive: &'static str,
    sha256: &'static str,
}

impl Member {
    const fn new(name: &'static str, in_archive: &'static str, sha256: &'static str) -> Self {
        Self {
            name,
            in_archive,
            sha256,
        }
    }
}

#[derive(Clone, Copy)]
enum Source {
    Archive {
        url: &'static str,
        pin: Option<&'static str>,
    },
    Files {
        base: &'static str,
    },
}

#[derive(Clone, Copy)]
struct Package {
    id: &'static str,
    name: &'static str,
    detail: &'static str,
    source_label: &'static str,
    folder: &'static str,
    required: bool,
    vendor_hint: &'static str, // "all" | "nvidia" | "amd" | "intel" | "optional"
    source: Source,
    members: &'static [Member],
    mirror_to: Option<(&'static str, &'static str)>, // optional (member_name, extra_folder)
}

const PACKAGES: &[Package] = &[
    Package {
        id: "d3d12",
        name: "Direct3D 12 Agility SDK 1.620.2",
        detail: "Microsoft Direct3D 12 Enhanced Barriers runtime (bin\\D3D12\\)",
        source_label: "Microsoft NuGet",
        folder: "D3D12",
        required: true,
        vendor_hint: "all",
        source: Source::Archive {
            url: concat!(
                "https://",
                "api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg"
            ),
            pin: Some("70489669c2bbeaf318b62d72b0ac3e753d521387bfc848c9763791c4e920bfcc"),
        },
        members: &[
            Member::new(
                "D3D12Core.dll",
                "build/native/bin/x64/D3D12Core.dll",
                "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0",
            ),
            Member::new(
                "LICENSE.txt",
                "LICENSE.txt",
                "c30b054818f141f016901bbb6260069bed3bdb0ee30bbad52f389258ec1a50af",
            ),
        ],
        mirror_to: None,
    },
    Package {
        id: "sdl3",
        name: "SDL3 Input Runtime 3.4.20",
        detail: "Windowing, keyboard/mouse, and native DualSense/Xbox input (bin\\SDL3.dll)",
        source_label: "libsdl-org/SDL",
        folder: "",
        required: true,
        vendor_hint: "all",
        source: Source::Archive {
            url: concat!(
                "https://",
                "github.com/libsdl-org/SDL/releases/download/release-3.4.20/SDL3-3.4.20-win32-x64.zip"
            ),
            pin: Some("368bed8b24e44ad9ea372990814f2343fcfb9e468abb7f8f4a3bc146c7304752"),
        },
        members: &[
            Member::new(
                "SDL3.dll",
                "SDL3.dll",
                "66844f10251cc1c10619ed5d8e4e3224f564900ee6d69ba87d63de782addae40",
            ),
            Member::new(
                "sdl3-license.txt",
                "LICENSE.txt",
                "1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd",
            ),
        ],
        mirror_to: None,
    },
    Package {
        id: "dlss",
        name: "NVIDIA DLSS Super Resolution 310.9.16",
        detail: "Transformer DLSS upscaling for GeForce RTX (bin\\dlss\\nvngx_dlss.dll)",
        source_label: "NVIDIA/DLSS",
        folder: "dlss",
        required: false,
        vendor_hint: "nvidia",
        source: Source::Files {
            base: concat!(
                "https://",
                "github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel"
            ),
        },
        members: &[Member::new(
            "nvngx_dlss.dll",
            "",
            "d00b5b0ab29c3ca101b70c3a5ecb3a01b7ef33766a3383a28a18623083e6123e",
        )],
        mirror_to: Some(("nvngx_dlss.dll", "streamline")),
    },
    Package {
        id: "dlss_rr",
        name: "NVIDIA DLSS Ray Reconstruction 310.9.16",
        detail: "AI ray-traced denoiser for GeForce RTX (bin\\dlss\\nvngx_dlssd.dll)",
        source_label: "NVIDIA/DLSS",
        folder: "dlss",
        required: false,
        vendor_hint: "nvidia",
        source: Source::Files {
            base: concat!(
                "https://",
                "github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689/lib/Windows_x86_64/rel"
            ),
        },
        members: &[Member::new(
            "nvngx_dlssd.dll",
            "",
            "b49435ae346f227feafe7bbe937d88277ea0ee7323975ec06488f377fdb46cee",
        )],
        mirror_to: None,
    },
    Package {
        id: "dlss_latewarp",
        name: "NVIDIA Reflex 2 Frame Warp 310.7",
        detail: "NGX Latewarp DLL for Reflex 2 Frame Warp (bin\\reflex2\\ & bin\\dlss\\)",
        source_label: "NVIDIA NGX (Verified)",
        folder: "reflex2",
        required: false,
        vendor_hint: "optional",
        source: Source::Files {
            base: concat!(
                "https://",
                "github.com/skuza-oss/vodka-runtimes/releases/download/latewarp-310.7"
            ),
        },
        members: &[Member::new(
            "nvngx_latewarp.dll",
            "",
            "4cd075c1602458f731480db39c8c84965fb15c36e77c5ecc3304a6c199a893d2",
        )],
        mirror_to: Some(("nvngx_latewarp.dll", "dlss")),
    },
    Package {
        id: "streamline",
        name: "NVIDIA Streamline SDK 2.14.16",
        detail: "DLSS Frame Generation + Reflex + PCL plugins (bin\\streamline\\)",
        source_label: "NVIDIA-RTX/Streamline",
        folder: "streamline",
        required: false,
        vendor_hint: "nvidia",
        source: Source::Archive {
            url: concat!(
                "https://",
                "github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip"
            ),
            pin: Some("32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b"),
        },
        members: &[
            Member::new(
                "sl.interposer.dll",
                "bin/x64/sl.interposer.dll",
                "b1d7395aebd7b9722841d64dcf7433680020b6a8e421f851c16d5ba0c2182edf",
            ),
            Member::new(
                "sl.common.dll",
                "bin/x64/sl.common.dll",
                "38eea3b4209afc455636ea372b5933d65fcc13becec6c84d101dcfc4d8648f75",
            ),
            Member::new(
                "sl.dlss_g.dll",
                "bin/x64/sl.dlss_g.dll",
                "3ed9538df724993bea8a050195a6a78b9c8c8a566d5b05ade477aab3c390e90f",
            ),
            Member::new(
                "sl.reflex.dll",
                "bin/x64/sl.reflex.dll",
                "443577e869352436ff7ec8f4d9c90418d3e95368436ce219261e0f4f07a38122",
            ),
            Member::new(
                "sl.pcl.dll",
                "bin/x64/sl.pcl.dll",
                "5698c38e722318681f215c9fe68e45b9bedd51378acc699d8eee26e961e57770",
            ),
            Member::new(
                "nvngx_dlssg.dll",
                "bin/x64/nvngx_dlssg.dll",
                "8d59d49b36410dd6b62fef2503a5871d347415bd85d943fa0848563a95dd50c7",
            ),
        ],
        mirror_to: Some(("nvngx_dlssg.dll", "dlss")),
    },
    Package {
        id: "mfg_unlocker",
        name: "Universal MFG-Unlocker 1.7.3",
        detail: "3x-6x Multi-Frame Gen unlocker for RTX 20/30/40 (bin\\mfg\\MFGUnlocker.dll)",
        source_label: "dashdogy/MFG-Unlocker",
        folder: "mfg",
        required: false,
        vendor_hint: "optional",
        source: Source::Archive {
            url: concat!(
                "https://",
                "github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip"
            ),
            pin: Some("004a22747fd00aa0ea906b5d9a6f2f7ef35578631b7f3849da73cba811cd1222"),
        },
        members: &[Member::new(
            "MFGUnlocker.dll",
            "MFGUnlocker.dll",
            "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c",
        )],
        mirror_to: None,
    },
    Package {
        id: "fsr",
        name: "AMD FidelityFX SDK 2.4.0",
        detail: "FSR upscaling and 2x frame generation (bin\\fsr\\)",
        source_label: "GPUOpen FidelityFX",
        folder: "fsr",
        required: false,
        vendor_hint: "amd",
        source: Source::Files {
            base: concat!(
                "https://",
                "github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX/signedbin"
            ),
        },
        members: &[
            Member::new(
                "amd_fidelityfx_loader_dx12.dll",
                "",
                "e2191d3c0828be45eb8affd4e3ec0378f2293adc345b772a7170edcf3b021ecb",
            ),
            Member::new(
                "amd_fidelityfx_upscaler_dx12.dll",
                "",
                "aad4fccccb29084a655f9a4f9f613bd22c8c03fb4a0f8840148cc6543b4ccace",
            ),
            Member::new(
                "amd_fidelityfx_framegeneration_dx12.dll",
                "",
                "e6843252f58b0341a0d80f6a20bc0d840643ee95bc48c22cac08745344577bb6",
            ),
        ],
        mirror_to: None,
    },
    Package {
        id: "xess",
        name: "Intel XeSS SDK 3.0.2",
        detail: "XeSS super resolution, XeSS Frame Gen & XeLL low latency (bin\\xess\\)",
        source_label: "intel/xess",
        folder: "xess",
        required: false,
        vendor_hint: "intel",
        source: Source::Archive {
            url: concat!(
                "https://",
                "github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip"
            ),
            pin: Some("88b8a373f30e33f3558a77a93e634f11b8132fc3047ea1a8edeead32b8471990"),
        },
        members: &[
            Member::new(
                "libxess.dll",
                "bin/libxess.dll",
                "251659dd84a3e84de67c886a4186e01f3eca49b00641906fe38bb6b807e5d5b7",
            ),
            Member::new(
                "libxess_fg.dll",
                "bin/libxess_fg.dll",
                "ec5e0c65e075570c6ede72618bb666d0be0c2e10b2ea9762c0fe8cb8e375ab27",
            ),
            Member::new(
                "libxell.dll",
                "bin/libxell.dll",
                "d2030dcd694fda8f2ec7e044b13e6db8f0b56d4ba9113a5efad334e3f3ded8c7",
            ),
            Member::new(
                "LICENSE.txt",
                "LICENSE.txt",
                "784be42c39a4a4d03cf85d88e15e59d75828fca773ce45b8dbfffbd7eaf208df",
            ),
        ],
        mirror_to: None,
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeComponent {
    pub id: String,
    pub name: String,
    pub required: bool,
    pub installed: bool,
    pub verified: bool,
    pub status: String, // "verified" | "installed" | "missing"
    pub recommended: bool,
    pub folder: String,
    pub source_label: String,
    pub detail: String,
    pub missing_files: Vec<String>,
    pub mismatched_files: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeProgress {
    pub id: String,
    pub stage: String,
    pub message: String,
    pub bytes: u64,
    pub total: Option<u64>,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

fn detect_gpu_vendor_hint() -> &'static str {
    let (_, gpu) = crate::cached_hardware_names();
    let lc = gpu.to_ascii_lowercase();
    if lc.contains("nvidia") || lc.contains("geforce") || lc.contains("rtx") || lc.contains("gtx") {
        "nvidia"
    } else if lc.contains("amd") || lc.contains("radeon") {
        "amd"
    } else if lc.contains("intel") || lc.contains("arc") {
        "intel"
    } else {
        "all"
    }
}

fn pkg_dir(bin: &Path, pkg: &Package) -> PathBuf {
    if pkg.folder.is_empty() {
        bin.to_path_buf()
    } else {
        bin.join(pkg.folder)
    }
}

fn inspect_package(bin: &Path, pkg: &Package, gpu_vendor: &str) -> RuntimeComponent {
    let dir = pkg_dir(bin, pkg);
    let mut missing = Vec::new();
    let mut mismatched = Vec::new();

    for m in pkg.members {
        // Also accept dlss_latewarp in bin\dlss\ or mfg_unlocker in legacy bin\version.dll
        let primary = dir.join(m.name);
        let candidate = if primary.is_file() {
            Some(primary)
        } else if pkg.id == "dlss_latewarp" && bin.join("dlss").join(m.name).is_file() {
            Some(bin.join("dlss").join(m.name))
        } else if pkg.id == "mfg_unlocker" && bin.join("version.dll").is_file() {
            Some(bin.join("version.dll"))
        } else if pkg.id == "mfg_unlocker" && bin.join("MFGUnlocker.dll").is_file() {
            Some(bin.join("MFGUnlocker.dll"))
        } else {
            None
        };

        match candidate {
            Some(p) => {
                if let Ok(actual) = sha256_file(&p) {
                    if !actual.eq_ignore_ascii_case(m.sha256) {
                        mismatched.push(m.name.to_owned());
                    }
                } else {
                    mismatched.push(m.name.to_owned());
                }
            }
            None => {
                // Skip non-DLL license files when determining whether a manually imported DLL is present
                if m.name.to_ascii_lowercase().ends_with(".dll") {
                    missing.push(m.name.to_owned());
                }
            }
        }
    }

    let verified = missing.is_empty() && mismatched.is_empty();
    let installed = missing.is_empty();
    let status = if verified {
        "verified"
    } else if installed {
        "installed"
    } else {
        "missing"
    };
    let recommended = pkg.required || pkg.vendor_hint == "all" || pkg.vendor_hint == gpu_vendor;

    RuntimeComponent {
        id: pkg.id.to_owned(),
        name: pkg.name.to_owned(),
        required: pkg.required,
        installed,
        verified,
        status: status.to_owned(),
        recommended,
        folder: if pkg.folder.is_empty() {
            "bin\\".into()
        } else {
            format!("bin\\{}\\", pkg.folder)
        },
        source_label: pkg.source_label.to_owned(),
        detail: pkg.detail.to_owned(),
        missing_files: missing,
        mismatched_files: mismatched,
    }
}

pub fn inspect_all_sync(cfg: &JinxConfig) -> Vec<RuntimeComponent> {
    let bin = Path::new(&cfg.runtime_dir).join("bin");
    let vendor = detect_gpu_vendor_hint();
    PACKAGES
        .iter()
        .map(|p| inspect_package(&bin, p, vendor))
        .collect()
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .user_agent(concat!("Jinx-Launcher/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn download_to_temp_and_hash(
    app: &AppHandle,
    pkg_id: &str,
    label: &str,
    url: &str,
    max_bytes: u64,
    temp_path: &Path,
) -> Result<String, String> {
    let client = http_client()?;
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Download request failed for {label}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} downloading {label}", resp.status()));
    }
    let total = resp.content_length();
    if let Some(len) = total {
        if len > max_bytes {
            return Err(format!("{label} exceeds maximum allowed size ({len} bytes)"));
        }
    }

    let mut out = File::create(temp_path).map_err(|e| format!("create temp file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut received = 0u64;
    let mut last_emit = Instant::now();

    let _ = app.emit(
        "runtime-progress",
        RuntimeProgress {
            id: pkg_id.to_owned(),
            stage: "downloading".into(),
            message: format!("Downloading {label}..."),
            bytes: 0,
            total,
        },
    );

    loop {
        let n = resp.read(&mut buf).map_err(|e| format!("read stream: {e}"))?;
        if n == 0 {
            break;
        }
        received += n as u64;
        if received > max_bytes {
            return Err(format!("{label} exceeded size limit during download"));
        }
        out.write_all(&buf[..n]).map_err(|e| format!("write temp: {e}"))?;
        hasher.update(&buf[..n]);
        if last_emit.elapsed() >= Duration::from_millis(120) {
            last_emit = Instant::now();
            let _ = app.emit(
                "runtime-progress",
                RuntimeProgress {
                    id: pkg_id.to_owned(),
                    stage: "downloading".into(),
                    message: format!("Downloading {label}..."),
                    bytes: received,
                    total,
                },
            );
        }
    }
    out.flush().map_err(|e| format!("flush temp: {e}"))?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn atomic_write_bytes(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let part = dest.with_extension("jinx.part");
    fs::write(&part, bytes).map_err(|e| format!("write {}: {e}", part.display()))?;
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&part, dest).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("replace {}: {e}", dest.display())
    })
}

fn install_package_sync(app: &AppHandle, bin: &Path, pkg: &Package) -> Result<String, String> {
    let dest_dir = pkg_dir(bin, pkg);
    fs::create_dir_all(&dest_dir).map_err(|e| format!("create dir: {e}"))?;

    let stage_dir = std::env::temp_dir().join(format!(
        "jinx-rt-{}-{}",
        pkg.id,
        chrono::Local::now().timestamp_millis()
    ));
    fs::create_dir_all(&stage_dir).map_err(|e| format!("create temp dir: {e}"))?;

    let res = (|| -> Result<String, String> {
        let mut verified_files: Vec<(String, Vec<u8>)> = Vec::new();

        match pkg.source {
            Source::Archive { url, pin } => {
                let archive_path = stage_dir.join("archive.zip");
                let actual_hash =
                    download_to_temp_and_hash(app, pkg.id, pkg.name, url, MAX_DOWNLOAD, &archive_path)?;
                if let Some(expected) = pin {
                    if !actual_hash.eq_ignore_ascii_case(expected) {
                        return Err(format!(
                            "{} archive SHA-256 mismatch (got {}, expected {})",
                            pkg.name, actual_hash, expected
                        ));
                    }
                }
                let _ = app.emit(
                    "runtime-progress",
                    RuntimeProgress {
                        id: pkg.id.to_owned(),
                        stage: "verifying".into(),
                        message: format!("Extracting & verifying {}...", pkg.name),
                        bytes: 0,
                        total: None,
                    },
                );
                let mut f = File::open(&archive_path).map_err(|e| format!("open archive: {e}"))?;
                f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
                let mut zip = ZipArchive::new(f).map_err(|e| format!("invalid zip archive: {e}"))?;

                for m in pkg.members {
                    let mut entry = zip
                        .by_name(m.in_archive)
                        .map_err(|_| format!("Archive missing expected file '{}'", m.in_archive))?;
                    if entry.size() > MAX_MEMBER {
                        return Err(format!("Member {} exceeds size cap", m.name));
                    }
                    let mut bytes = Vec::with_capacity(entry.size() as usize);
                    entry
                        .read_to_end(&mut bytes)
                        .map_err(|e| format!("extract {}: {e}", m.name))?;
                    let digest = format!("{:x}", Sha256::digest(&bytes));
                    if !digest.eq_ignore_ascii_case(m.sha256) {
                        return Err(format!(
                            "{} SHA-256 mismatch (got {}, expected {})",
                            m.name, digest, m.sha256
                        ));
                    }
                    verified_files.push((m.name.to_owned(), bytes));
                }
            }
            Source::Files { base } => {
                for m in pkg.members {
                    let src_name = if m.in_archive.is_empty() { m.name } else { m.in_archive };
                    let url = format!("{base}/{src_name}");
                    let tmp_file = stage_dir.join(m.name);
                    let actual_hash =
                        download_to_temp_and_hash(app, pkg.id, m.name, &url, MAX_MEMBER, &tmp_file)?;
                    if !actual_hash.eq_ignore_ascii_case(m.sha256) {
                        return Err(format!(
                            "{} SHA-256 mismatch (got {}, expected {})",
                            m.name, actual_hash, m.sha256
                        ));
                    }
                    let bytes = fs::read(&tmp_file).map_err(|e| format!("read {}: {e}", m.name))?;
                    verified_files.push((m.name.to_owned(), bytes));
                }
            }
        }

        // Write verified files atomically only after EVERY member hash succeeded
        for (name, bytes) in &verified_files {
            atomic_write_bytes(&dest_dir.join(name), bytes)?;
            if let Some((mirror_name, mirror_folder)) = pkg.mirror_to {
                if name.eq_ignore_ascii_case(mirror_name) {
                    let mirror_dir = bin.join(mirror_folder);
                    if mirror_dir.is_dir() || mirror_folder == "dlss" {
                        let _ = atomic_write_bytes(&mirror_dir.join(name), bytes);
                    }
                }
            }
        }

        let _ = app.emit(
            "runtime-progress",
            RuntimeProgress {
                id: pkg.id.to_owned(),
                stage: "done".into(),
                message: format!("Verified & installed {}", pkg.name),
                bytes: 1,
                total: Some(1),
            },
        );
        Ok(format!(
            "Verified & installed {} -> bin\\{}",
            pkg.name,
            if pkg.folder.is_empty() { "" } else { pkg.folder }
        ))
    })();

    let _ = fs::remove_dir_all(&stage_dir);
    res
}

#[tauri::command]
pub async fn get_runtime_components(cfg: JinxConfig) -> Vec<RuntimeComponent> {
    tauri::async_runtime::spawn_blocking(move || inspect_all_sync(&cfg))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub async fn download_component(
    app: AppHandle,
    cfg: JinxConfig,
    id: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bin = crate::runtime_bin_dir(&cfg)?;
        let pkg = PACKAGES
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("Unknown runtime component: {id}"))?;
        install_package_sync(&app, &bin, pkg)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn install_recommended_components(
    app: AppHandle,
    cfg: JinxConfig,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bin = crate::runtime_bin_dir(&cfg)?;
        let vendor = detect_gpu_vendor_hint();
        let mut installed_names = Vec::new();
        for pkg in PACKAGES {
            let status = inspect_package(&bin, pkg, vendor);
            if status.recommended && !status.verified {
                install_package_sync(&app, &bin, pkg)?;
                installed_names.push(pkg.name);
            }
        }
        if installed_names.is_empty() {
            Ok("All recommended runtimes are already verified.".into())
        } else {
            Ok(format!("Verified & installed: {}", installed_names.join(", ")))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn import_components_from_dir(cfg: JinxConfig) -> Result<String, String> {
    let bin = crate::runtime_bin_dir(&cfg)?;
    let Some(picked) = rfd::FileDialog::new()
        .set_title("Select an existing bin/ folder containing D3D12, SDL3.dll, dlss, fsr, xess, reflex2, streamline")
        .pick_folder()
    else {
        return Ok("Import cancelled.".into());
    };

    let src_bin = if picked.join("bin").is_dir() {
        picked.join("bin")
    } else {
        picked
    };

    let mut copied = Vec::new();
    for dir_name in ["D3D12", "dlss", "fsr", "xess", "reflex2", "streamline", "mfg"] {
        let s = src_bin.join(dir_name);
        if s.is_dir() {
            copy_dir_recursive(&s, &bin.join(dir_name))?;
            copied.push(dir_name);
        }
    }
    for file_name in [
        "SDL3.dll",
        "msvcp140.dll",
        "vcruntime140.dll",
        "vcruntime140_1.dll",
    ] {
        let s = src_bin.join(file_name);
        if s.is_file() {
            fs::copy(&s, bin.join(file_name)).map_err(|e| format!("copy {file_name}: {e}"))?;
            copied.push(file_name);
        }
    }

    if copied.is_empty() {
        Err("No compatible runtime DLLs found in selected folder.".into())
    } else {
        Ok(format!("Imported: {}", copied.join(", ")))
    }
}
