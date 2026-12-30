use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Serialize;
use tauri::Emitter;

use crate::hidden_cmd;

pub const NATIVE_PATCH_VERSION: &str = "Jinx-Native-0.8.1";
pub const PACK_MAGIC: &[u8; 8] = b"HUSTLER2";
pub const PIPELINES_MAGIC: &[u8; 8] = b"VICPSOS1";
pub const DEFAULT_CARD_KIND: &str = "nvidia-32";
pub const TITLE_BUILD_HASH: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeStatus {
    pub dll_ready: bool,
    pub patcher_ready: bool,
    pub packer_ready: bool,
    pub game_exe_ready: bool,
    pub pack_ready: bool,
    pub raw_pack_ready: bool,
    pub more_pack_ready: bool,
    pub pipelines_ready: bool,
    pub pack_size_mb: f64,
    pub raw_pack_size_mb: f64,
    pub ready_to_play: bool,
    pub native_dir: String,
    pub missing_summary: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeProgressEvent {
    pub step: String,
    pub done: u64,
    pub total: u64,
    pub message: String,
}

pub(crate) fn native_dir_for(runtime_dir: &str) -> PathBuf {
    if runtime_dir.trim().is_empty() {
        PathBuf::from("native")
    } else {
        Path::new(runtime_dir).join("native")
    }
}

fn has_magic(path: &Path, expected: &[u8; 8]) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 8];
    file.read_exact(&mut head).is_ok() && &head == expected
}

pub(crate) fn has_hustler2_magic(path: &Path) -> bool {
    has_magic(path, PACK_MAGIC)
}

pub(crate) fn pack_version(card_kind: &str, is_raw: bool) -> u32 {
    if is_raw {
        3
    } else if card_kind.to_ascii_lowercase().starts_with("nvidia-") {
        7
    } else {
        6
    }
}

pub(crate) fn write_pack_provenance(pack_path: &Path, card_kind: &str, is_raw: bool) -> Result<(), String> {
    let bytes = fs::metadata(pack_path)
        .map_err(|e| format!("stat {}: {e}", pack_path.display()))?
        .len();
    let ver = pack_version(card_kind, is_raw);
    let stamp = format!("{TITLE_BUILD_HASH} {card_kind} {ver} {bytes}");
    let mut from_os = pack_path.as_os_str().to_os_string();
    from_os.push(".from");
    let from_path = PathBuf::from(from_os);
    fs::write(&from_path, stamp.as_bytes())
        .map_err(|e| format!("write {}: {e}", from_path.display()))
}

pub(crate) fn seed_pipelines_if_missing(runtime_root: &Path, native_dir: &Path) -> Result<bool, String> {
    let dst = native_dir.join("render.pipelines");
    if dst.is_file() {
        return Ok(false);
    }
    let src = runtime_root
        .join("cache")
        .join("pipelines")
        .join("created-pipelines.bin");
    if !has_magic(&src, PIPELINES_MAGIC) {
        return Ok(false);
    }
    fs::copy(&src, &dst)
        .map_err(|e| format!("seed {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(true)
}

fn file_size_mb(path: &Path) -> f64 {
    fs::metadata(path)
        .map(|m| m.len() as f64 / (1024.0 * 1024.0))
        .unwrap_or(0.0)
}

fn is_forbidden_sidecar(name: &str) -> bool {
    let lc = name.to_ascii_lowercase();
    matches!(
        lc.as_str(),
        "dxgi.dll" | "optiscaler.asi" | "relimiter.addon64" | "vise"
    )
}

fn copy_file_if_missing(src: &Path, dst: &Path) -> Result<bool, String> {
    let Some(name) = src.file_name().and_then(|n| n.to_str()) else {
        return Ok(false);
    };
    if is_forbidden_sidecar(name) || dst.exists() || !src.is_file() {
        return Ok(false);
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(true)
}

fn copy_dir_missing_recursive(src: &Path, dst: &Path) -> Result<usize, String> {
    if !src.is_dir() {
        return Ok(0);
    }
    if let Some(name) = src.file_name().and_then(|n| n.to_str()) {
        if is_forbidden_sidecar(name) {
            return Ok(0);
        }
    }
    fs::create_dir_all(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;
    let mut copied = 0usize;
    for entry in fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if is_forbidden_sidecar(&name_str) {
            continue;
        }
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let to = dst.join(&name);
        if ty.is_dir() {
            copied += copy_dir_missing_recursive(&entry.path(), &to)?;
        } else if copy_file_if_missing(&entry.path(), &to)? {
            copied += 1;
        }
    }
    Ok(copied)
}

/// Copies missing runtime sidecars from `<runtime_dir>\bin\` into `<runtime_dir>\native\`
/// while strictly excluding `dxgi.dll`, `OptiScaler.asi`, `relimiter.addon64`, and `vise\`.
pub(crate) fn copy_missing_sidecars(bin_dir: &Path, native_dir: &Path) -> Result<usize, String> {
    if !bin_dir.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(native_dir).map_err(|e| format!("create {}: {e}", native_dir.display()))?;
    let mut copied = 0usize;

    let d3d_core_src = bin_dir.join("D3D12").join("D3D12Core.dll");
    let d3d_core_dst = native_dir.join("D3D12").join("D3D12Core.dll");
    if copy_file_if_missing(&d3d_core_src, &d3d_core_dst)? {
        copied += 1;
    }

    for entry in fs::read_dir(bin_dir).map_err(|e| format!("read {}: {e}", bin_dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        let lc = name_str.to_ascii_lowercase();
        if is_forbidden_sidecar(&lc) {
            continue;
        }
        let path = entry.path();
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            if matches!(lc.as_str(), "dlss" | "fsr" | "streamline" | "xess" | "reflex2") {
                copied += copy_dir_missing_recursive(&path, &native_dir.join(&name))?;
            }
        } else if ty.is_file() {
            let wanted = lc == "sdl3.dll"
                || lc == "msvcp140.dll"
                || (lc.starts_with("nvngx_dlss") && lc.ends_with(".dll"))
                || (lc.starts_with("vcruntime140") && lc.ends_with(".dll"));
            if wanted && copy_file_if_missing(&path, &native_dir.join(&name))? {
                copied += 1;
            }
        }
    }
    Ok(copied)
}

fn parse_progress_line(line: &str) -> Option<(u64, u64)> {
    let rest = line.trim().strip_prefix("PROGRESS ")?;
    let (done_s, total_s) = rest.split_once('/')?;
    let done = done_s.trim().parse::<u64>().ok()?;
    let total = total_s.trim().parse::<u64>().ok()?;
    Some((done, total))
}

fn emit_progress(app: &tauri::AppHandle, step: &str, done: u64, total: u64, message: impl Into<String>) {
    let _ = app.emit(
        "jinx-native-progress",
        NativeProgressEvent {
            step: step.to_owned(),
            done,
            total,
            message: message.into(),
        },
    );
}

fn push_tail(tail: &Arc<Mutex<Vec<String>>>, line: String) {
    let trimmed = line.trim().to_owned();
    if trimmed.is_empty() {
        return;
    }
    if let Ok(mut guard) = tail.lock() {
        guard.push(trimmed);
        if guard.len() > 20 {
            let drop_n = guard.len() - 20;
            guard.drain(0..drop_n);
        }
    }
}

fn replace_file_atomic(tmp: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        fs::remove_file(dest).map_err(|e| format!("remove old {}: {e}", dest.display()))?;
    }
    fs::rename(tmp, dest).map_err(|e| format!("rename {} -> {}: {e}", tmp.display(), dest.display()))
}

fn run_streaming_tool(
    app: &tauri::AppHandle,
    exe: &Path,
    args: &[String],
    cwd: &Path,
    step: &str,
    label: &str,
) -> Result<(), String> {
    let mut child = hidden_cmd(exe)
        .args(args)
        .current_dir(cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", exe.display()))?;

    let tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let stdout_handle = child.stdout.take().map(|stdout| {
        let tail_c = Arc::clone(&tail);
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                push_tail(&tail_c, line);
            }
        })
    });

    let stderr_handle = child.stderr.take().map(|stderr| {
        let app_c = app.clone();
        let tail_c = Arc::clone(&tail);
        let step_c = step.to_owned();
        let label_c = label.to_owned();
        thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Some((done, total)) = parse_progress_line(&line) {
                    emit_progress(
                        &app_c,
                        &step_c,
                        done,
                        total,
                        format!("{label_c} ({done}/{total})"),
                    );
                } else {
                    push_tail(&tail_c, line);
                }
            }
        })
    });

    let status = child
        .wait()
        .map_err(|e| format!("Failed waiting for {}: {e}", exe.display()))?;

    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }

    if !status.success() {
        let detail = tail
            .lock()
            .map(|g| g.join("\n"))
            .unwrap_or_default();
        let suffix = if detail.is_empty() {
            String::new()
        } else {
            format!("\n{detail}")
        };
        return Err(format!(
            "{} exited with status {}{suffix}",
            exe.file_name().and_then(|n| n.to_str()).unwrap_or("tool"),
            status
        ));
    }
    Ok(())
}

pub(crate) fn compute_native_status(runtime_dir: &str, game_dir: &str) -> NativeStatus {
    let native_dir = native_dir_for(runtime_dir);
    let dll_path = native_dir.join("jinx_native.dll");
    let patcher_path = native_dir.join("jinx-native.exe");
    let packer_path = native_dir.join("jinx-pack.exe");
    let game_exe_path = native_dir.join("jinx.exe");
    let pack_path = native_dir.join("render.pack");
    let raw_pack_path = native_dir.join("render.raw.pack");
    let more_pack_path = native_dir.join("render.more.pack");
    let pipelines_path = native_dir.join("render.pipelines");

    let dll_ready = dll_path.is_file();
    let patcher_ready = patcher_path.is_file();
    let packer_ready = packer_path.is_file();
    let game_exe_ready = game_exe_path.is_file();
    let pack_ready = has_hustler2_magic(&pack_path);
    let raw_pack_ready = has_hustler2_magic(&raw_pack_path);
    let more_pack_ready = more_pack_path.is_file();
    let pipelines_ready = pipelines_path.is_file();

    let pack_size_mb = if pack_path.is_file() {
        file_size_mb(&pack_path)
    } else {
        0.0
    };
    let raw_pack_size_mb = if raw_pack_path.is_file() {
        file_size_mb(&raw_pack_path)
    } else {
        0.0
    };

    let mut missing_summary = Vec::new();
    if !dll_ready {
        missing_summary.push("jinx_native.dll (native engine library)".into());
    }
    if !patcher_ready {
        missing_summary.push("jinx-native.exe (PE patcher)".into());
    }
    if !packer_ready {
        missing_summary.push("jinx-pack.exe (shader pack builder)".into());
    }
    if !game_exe_ready {
        let source_missing = game_dir.trim().is_empty()
            || !Path::new(game_dir).join("game_scarlett_master.exe").is_file();
        if source_missing {
            missing_summary.push("game_scarlett_master.exe (in Game Directory)".into());
        }
        missing_summary.push("jinx.exe (patched game binary)".into());
    }
    if !pack_ready {
        missing_summary.push("render.pack (main shader pack)".into());
    }

    let ready_to_play = dll_ready && game_exe_ready && pack_ready;

    NativeStatus {
        dll_ready,
        patcher_ready,
        packer_ready,
        game_exe_ready,
        pack_ready,
        raw_pack_ready,
        more_pack_ready,
        pipelines_ready,
        pack_size_mb,
        raw_pack_size_mb,
        ready_to_play,
        native_dir: native_dir.to_string_lossy().into_owned(),
        missing_summary,
    }
}

#[tauri::command]
pub fn get_native_status(runtime_dir: String, game_dir: String) -> NativeStatus {
    compute_native_status(&runtime_dir, &game_dir)
}

#[tauri::command]
pub async fn prepare_native_runtime(
    app: tauri::AppHandle,
    runtime_dir: String,
    game_dir: String,
    build_raw: bool,
) -> Result<NativeStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if runtime_dir.trim().is_empty() {
            return Err("Runtime Directory is not configured.".into());
        }
        if game_dir.trim().is_empty() {
            return Err("Game Directory is not configured.".into());
        }

        let runtime_root = Path::new(&runtime_dir);
        let native_dir = runtime_root.join("native");
        let bin_dir = runtime_root.join("bin");
        let game_root = Path::new(&game_dir);
        let game_exe = game_root.join("game_scarlett_master.exe");
        let patcher_exe = native_dir.join("jinx-native.exe");
        let packer_exe = native_dir.join("jinx-pack.exe");

        if !patcher_exe.is_file() {
            return Err(format!("Missing PE patcher: {}", patcher_exe.display()));
        }
        if !packer_exe.is_file() {
            return Err(format!("Missing shader pack builder: {}", packer_exe.display()));
        }
        if !game_exe.is_file() {
            return Err(format!("Missing game executable: {}", game_exe.display()));
        }

        // 1. Copy missing clean sidecar DLLs/folders from bin\ (never OptiScaler/dxgi/relimiter/vise).
        emit_progress(&app, "sidecars", 0, 1, "Syncing runtime sidecar DLLs...");
        let copied = copy_missing_sidecars(&bin_dir, &native_dir)?;
        emit_progress(
            &app,
            "sidecars",
            1,
            1,
            if copied > 0 {
                format!("Copied {copied} missing runtime sidecar file(s)")
            } else {
                "Runtime sidecar DLLs already present".into()
            },
        );

        // 2. Patch game_scarlett_master.exe -> native\jinx.exe
        emit_progress(&app, "patch", 0, 1, "Patching game_scarlett_master.exe -> native\\jinx.exe...");
        let patched_exe = native_dir.join("jinx.exe");
        let patch_args = vec![
            "pc-program".to_owned(),
            game_exe.to_string_lossy().into_owned(),
            patched_exe.to_string_lossy().into_owned(),
            NATIVE_PATCH_VERSION.to_owned(),
        ];
        run_streaming_tool(
            &app,
            &patcher_exe,
            &patch_args,
            &native_dir,
            "patch",
            "Patching native executable",
        )?;
        emit_progress(&app, "patch", 1, 1, "Patched native\\jinx.exe");

        let making_dir = native_dir.join("making");
        let main_work = making_dir.join("main");
        let raw_work = making_dir.join("raw");

        // 3. Build main shader pack (render.pack)
        let main_pack = native_dir.join("render.pack");
        let main_pack_new = native_dir.join("render.pack.new");
        let _ = fs::remove_file(&main_pack_new);
        let mut main_args = vec![
            game_root.to_string_lossy().into_owned(),
            main_pack_new.to_string_lossy().into_owned(),
            "--card".to_owned(),
            DEFAULT_CARD_KIND.to_owned(),
            "--work".to_owned(),
            main_work.to_string_lossy().into_owned(),
            "--progress".to_owned(),
        ];
        if has_hustler2_magic(&main_pack) {
            main_args.push("--before".to_owned());
            main_args.push(main_pack.to_string_lossy().into_owned());
        }
        emit_progress(&app, "pack", 0, 1, "Building main shader pack (render.pack)...");
        run_streaming_tool(
            &app,
            &packer_exe,
            &main_args,
            &native_dir,
            "pack",
            "Building render.pack",
        )?;
        replace_file_atomic(&main_pack_new, &main_pack)?;
        write_pack_provenance(&main_pack, DEFAULT_CARD_KIND, false)?;

        // 4. Optional Beer RR raw shader pack (render.raw.pack)
        if build_raw {
            let raw_pack = native_dir.join("render.raw.pack");
            let raw_pack_new = native_dir.join("render.raw.pack.new");
            let _ = fs::remove_file(&raw_pack_new);
            let raw_args = vec![
                game_root.to_string_lossy().into_owned(),
                raw_pack_new.to_string_lossy().into_owned(),
                "--raw".to_owned(),
                "--card".to_owned(),
                DEFAULT_CARD_KIND.to_owned(),
                "--work".to_owned(),
                raw_work.to_string_lossy().into_owned(),
                "--progress".to_owned(),
            ];
            emit_progress(&app, "raw", 0, 1, "Building Beer RR shader pack (render.raw.pack)...");
            run_streaming_tool(
                &app,
                &packer_exe,
                &raw_args,
                &native_dir,
                "raw",
                "Building render.raw.pack",
            )?;
            replace_file_atomic(&raw_pack_new, &raw_pack)?;
            write_pack_provenance(&raw_pack, DEFAULT_CARD_KIND, true)?;
        }

        // 5. Optional mod/extra shader pack (render.more.pack)
        let wanted_bin = runtime_root
            .join("cache")
            .join("pipelines")
            .join("pc")
            .join("programs-wanted.bin");
        if wanted_bin.is_file() {
            let more_pack = native_dir.join("render.more.pack");
            let more_pack_new = native_dir.join("render.more.pack.new");
            let _ = fs::remove_file(&more_pack_new);
            let more_args = vec![
                "--more".to_owned(),
                wanted_bin.to_string_lossy().into_owned(),
                more_pack_new.to_string_lossy().into_owned(),
                "--card".to_owned(),
                DEFAULT_CARD_KIND.to_owned(),
                "--progress".to_owned(),
            ];
            emit_progress(&app, "more", 0, 1, "Building extra shader pack (render.more.pack)...");
            run_streaming_tool(
                &app,
                &packer_exe,
                &more_args,
                &native_dir,
                "more",
                "Building render.more.pack",
            )?;
            replace_file_atomic(&more_pack_new, &more_pack)?;
        }

        // 6. Seed render.pipelines from Classic created-pipelines.bin (VICPSOS1) if absent
        let _ = seed_pipelines_if_missing(&runtime_root, &native_dir)?;

        // Clean up temporary packing work directory after success
        if making_dir.exists() {
            let _ = fs::remove_dir_all(&making_dir);
        }

        let final_status = compute_native_status(&runtime_dir, &game_dir);
        emit_progress(&app, "done", 1, 1, "Native runtime ready");
        Ok(final_status)
    })
    .await
    .map_err(|e| format!("Native preparation task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "jinx-launcher-native-test-{label}-{}-{nanos}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp dir");
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn parses_progress_lines() {
        assert_eq!(parse_progress_line("PROGRESS 0/1234"), Some((0, 1234)));
        assert_eq!(parse_progress_line("  PROGRESS 500/1000 \r\n"), Some((500, 1000)));
        assert_eq!(parse_progress_line("noise line"), None);
        assert_eq!(parse_progress_line("PROGRESS bad/10"), None);
    }

    #[test]
    fn verifies_hustler2_magic_for_packs() {
        let tmp = TempDirGuard::new("status");
        let rt = tmp.0.join("runtime");
        let game = tmp.0.join("game");
        let native = rt.join("native");
        fs::create_dir_all(&native).unwrap();
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("game_scarlett_master.exe"), b"stub").unwrap();
        fs::write(native.join("jinx_native.dll"), b"dll").unwrap();
        fs::write(native.join("jinx-native.exe"), b"patch").unwrap();
        fs::write(native.join("jinx-pack.exe"), b"pack").unwrap();
        fs::write(native.join("jinx.exe"), b"exe").unwrap();
        fs::write(native.join("render.pack"), b"BADMAGIC1234").unwrap();

        let status_bad = compute_native_status(&rt.to_string_lossy(), &game.to_string_lossy());
        assert!(!status_bad.pack_ready);
        assert!(!status_bad.ready_to_play);
        assert!(status_bad.missing_summary.iter().any(|s| s.contains("render.pack")));

        let mut pack_bytes = b"HUSTLER2".to_vec();
        pack_bytes.resize(1024, 0);
        fs::write(native.join("render.pack"), &pack_bytes).unwrap();
        fs::write(native.join("render.raw.pack"), &pack_bytes).unwrap();

        let status_ok = compute_native_status(&rt.to_string_lossy(), &game.to_string_lossy());
        assert!(status_ok.dll_ready);
        assert!(status_ok.patcher_ready);
        assert!(status_ok.packer_ready);
        assert!(status_ok.game_exe_ready);
        assert!(status_ok.pack_ready);
        assert!(status_ok.raw_pack_ready);
        assert!(status_ok.ready_to_play);
        assert!(status_ok.missing_summary.is_empty());
    }

    #[test]
    fn sidecar_copy_excludes_forbidden_files_and_dirs() {
        let tmp = TempDirGuard::new("sidecars");
        let bin = tmp.0.join("bin");
        let native = tmp.0.join("native");
        fs::create_dir_all(bin.join("D3D12")).unwrap();
        fs::create_dir_all(bin.join("dlss")).unwrap();
        fs::create_dir_all(bin.join("vise")).unwrap();
        fs::write(bin.join("D3D12").join("D3D12Core.dll"), b"ok").unwrap();
        fs::write(bin.join("SDL3.dll"), b"ok").unwrap();
        fs::write(bin.join("nvngx_dlss.dll"), b"ok").unwrap();
        fs::write(bin.join("vcruntime140_1.dll"), b"ok").unwrap();
        fs::write(bin.join("msvcp140.dll"), b"ok").unwrap();
        fs::write(bin.join("dlss").join("nvngx_dlssg.dll"), b"ok").unwrap();
        fs::write(bin.join("dxgi.dll"), b"nope").unwrap();
        fs::write(bin.join("OptiScaler.asi"), b"nope").unwrap();
        fs::write(bin.join("relimiter.addon64"), b"nope").unwrap();
        fs::write(bin.join("vise").join("plugin.dll"), b"nope").unwrap();

        let copied = copy_missing_sidecars(&bin, &native).unwrap();
        assert_eq!(copied, 6);
        assert!(native.join("D3D12").join("D3D12Core.dll").is_file());
        assert!(native.join("SDL3.dll").is_file());
        assert!(native.join("nvngx_dlss.dll").is_file());
        assert!(native.join("vcruntime140_1.dll").is_file());
        assert!(native.join("msvcp140.dll").is_file());
        assert!(native.join("dlss").join("nvngx_dlssg.dll").is_file());
        assert!(!native.join("dxgi.dll").exists());
        assert!(!native.join("OptiScaler.asi").exists());
        assert!(!native.join("relimiter.addon64").exists());
        assert!(!native.join("vise").exists());
    }

    #[test]
    fn writes_pack_provenance_and_seeds_vicpsos1_pipelines() {
        let tmp = TempDirGuard::new("provenance");
        let rt = tmp.0.join("runtime");
        let native = rt.join("native");
        let classic_pipe_dir = rt.join("cache").join("pipelines");
        fs::create_dir_all(&native).unwrap();
        fs::create_dir_all(&classic_pipe_dir).unwrap();

        let main_pack = native.join("render.pack");
        let raw_pack = native.join("render.raw.pack");
        fs::write(&main_pack, b"HUSTLER201234567").unwrap();
        fs::write(&raw_pack, b"HUSTLER2raw").unwrap();

        write_pack_provenance(&main_pack, DEFAULT_CARD_KIND, false).unwrap();
        write_pack_provenance(&raw_pack, DEFAULT_CARD_KIND, true).unwrap();

        assert_eq!(
            fs::read_to_string(native.join("render.pack.from")).unwrap(),
            format!("{TITLE_BUILD_HASH} nvidia-32 7 16")
        );
        assert_eq!(
            fs::read_to_string(native.join("render.raw.pack.from")).unwrap(),
            format!("{TITLE_BUILD_HASH} nvidia-32 3 11")
        );

        let src_pipe = classic_pipe_dir.join("created-pipelines.bin");
        fs::write(&src_pipe, b"NOTMAGIC1234").unwrap();
        assert!(!seed_pipelines_if_missing(&rt, &native).unwrap());
        assert!(!native.join("render.pipelines").exists());

        fs::write(&src_pipe, b"VICPSOS1payload").unwrap();
        assert!(seed_pipelines_if_missing(&rt, &native).unwrap());
        assert_eq!(fs::read(native.join("render.pipelines")).unwrap(), b"VICPSOS1payload");
        fs::write(&src_pipe, b"VICPSOS1newer").unwrap();
        assert!(!seed_pipelines_if_missing(&rt, &native).unwrap());
        assert_eq!(fs::read(native.join("render.pipelines")).unwrap(), b"VICPSOS1payload");
    }
}
