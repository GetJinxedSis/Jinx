//! `LARP_D3D_BG_IDLE` (default ON; `0` or `off` disables): lowers any host
//! D3D12 runtime background compile threads (`"D3D Background Thread"`) to
//! `THREAD_PRIORITY_IDLE` on timed passes so driver shader re-compilers never
//! steal P-cores from recording or title threads even if
//! `SetBackgroundProcessingMode` is unavailable or overridden (`LARP_D3D_BG_WORK=1`).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/bgidle.rs` (GPL-3.0-or-later).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThreadId, GetThreadDescription, GetThreadPriority, OpenThread, SetThreadPriority,
    THREAD_PRIORITY_IDLE, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_LIMITED_INFORMATION,
};

/// Seconds after device creation at which process threads are checked.
const PASSES_S: [u64; 15] = [0, 2, 5, 10, 20, 30, 45, 60, 90, 120, 180, 240, 300, 420, 600];

fn wanted() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    crate::perf_flags::env_bool(
        &ON,
        "LARP_D3D_BG_IDLE",
        "D3D12 runtime background compile threads at idle priority",
    )
}

/// Whether a thread description names a D3D12 runtime background thread
/// (`"D3D Background Thread"`, `"D3D12 Background ..."`), never one of ours.
pub(crate) fn is_background_name(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    !name.starts_with("larp")
        && !name.starts_with("jinx")
        && !name.starts_with("darner")
        && name.contains("d3d")
        && name.contains("background")
}

/// Starts timed priority-lowering passes once after the host D3D12 device is created.
pub(crate) fn start() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if !wanted() {
            return;
        }
        if let Err(e) = std::thread::Builder::new().name("larp-d3d-bg-idle".into()).spawn(run) {
            tracing::warn!("LARP_D3D_BG_IDLE: thread could not start: {e}");
        }
    });
}

fn run() {
    let began = Instant::now();
    let mut seen: HashSet<u32> = HashSet::new();
    for (n, at) in PASSES_S.iter().enumerate() {
        std::thread::sleep(Duration::from_secs(*at).saturating_sub(began.elapsed()));
        let pass = pass();
        let new = pass.threads.iter().filter(|t| seen.insert(t.0)).count();
        if n == 0 || n == PASSES_S.len() - 1 || new > 0 || pass.lowered > 0 || pass.failed > 0 {
            tracing::info!(
                after_s = at,
                found = pass.threads.len(),
                new,
                lowered = pass.lowered,
                already_idle = pass.already,
                failed = pass.failed,
                threads = %pass.summary(),
                "LARP_D3D_BG_IDLE: D3D12 runtime background compile threads checked"
            );
        }
    }
    tracing::debug!(threads_seen = seen.len(), "LARP_D3D_BG_IDLE: passes complete");
}

#[derive(Default)]
struct Pass {
    threads: Vec<(u32, String)>,
    lowered: usize,
    already: usize,
    failed: usize,
}

impl Pass {
    fn summary(&self) -> String {
        let mut groups: Vec<(&str, usize)> = Vec::new();
        for (_, name) in &self.threads {
            match groups.iter_mut().find(|g| g.0 == name) {
                Some(g) => g.1 += 1,
                None => groups.push((name, 1)),
            }
        }
        if groups.is_empty() {
            return "none".to_owned();
        }
        groups.iter().map(|(k, n)| format!("{k} x{n}")).collect::<Vec<_>>().join(", ")
    }
}

fn pass() -> Pass {
    // SAFETY: plain query.
    let me = unsafe { GetCurrentThreadId() };
    let mut pass = Pass::default();
    for id in thread_ids() {
        if id == me {
            continue;
        }
        // SAFETY: thread in this process; handle closed below.
        let handle = unsafe { OpenThread(THREAD_QUERY_LIMITED_INFORMATION | THREAD_SET_LIMITED_INFORMATION, 0, id) };
        if handle.is_null() {
            continue;
        }
        let desc = thread_name(handle);
        if is_background_name(&desc) {
            lower(handle, &mut pass);
            pass.threads.push((id, desc.trim().to_owned()));
        }
        // SAFETY: opened above.
        unsafe { CloseHandle(handle) };
    }
    pass
}

fn lower(handle: HANDLE, pass: &mut Pass) {
    // SAFETY: handle opened with query + set limited info rights.
    let now = unsafe { GetThreadPriority(handle) };
    if now == THREAD_PRIORITY_IDLE {
        pass.already += 1;
    // SAFETY: as above.
    } else if unsafe { SetThreadPriority(handle, THREAD_PRIORITY_IDLE) } != 0 {
        pass.lowered += 1;
    } else {
        pass.failed += 1;
    }
}

fn thread_name(handle: HANDLE) -> String {
    let mut text: *mut u16 = std::ptr::null_mut();
    // SAFETY: valid handle; allocated string freed via LocalFree below.
    if unsafe { GetThreadDescription(handle, &mut text) } < 0 || text.is_null() {
        return String::new();
    }
    // SAFETY: NUL-terminated UTF-16 string allocated by Windows.
    unsafe {
        let mut n = 0;
        while *text.add(n) != 0 && n < 256 {
            n += 1;
        }
        let name = String::from_utf16_lossy(std::slice::from_raw_parts(text, n));
        LocalFree(text.cast());
        name
    }
}

fn thread_ids() -> Vec<u32> {
    // SAFETY: plain toolhelp snapshot closed below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    // SAFETY: plain query.
    let pid = unsafe { GetCurrentProcessId() };
    let mut ids = Vec::new();
    // SAFETY: POD struct initialized with exact size.
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<THREADENTRY32>() as u32;
    // SAFETY: valid snapshot and sized entry.
    let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
    while more {
        if entry.th32OwnerProcessID == pid {
            ids.push(entry.th32ThreadID);
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
    }
    // SAFETY: opened above.
    unsafe { CloseHandle(snapshot) };
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn background_names() {
        for name in ["D3D Background Thread", "D3D12 Background Thread", "d3d background", " D3D Background Thread 3 "] {
            assert!(is_background_name(name), "{name:?}");
        }
        for name in [
            "",
            "D3D12 Present",
            "Background",
            "larp-d3d-background",
            "jinx-d3d-background",
            "larp-pipelines-3",
            "NV Background Worker",
            "DXGI Watchdog",
        ] {
            assert!(!is_background_name(name), "{name:?}");
        }
    }

    #[test]
    fn summary_groups_by_name() {
        let mut pass = Pass::default();
        assert_eq!(pass.summary(), "none");
        for id in 0..3 {
            pass.threads.push((id, "D3D Background Thread".into()));
        }
        pass.threads.push((9, "D3D12 Background".into()));
        assert_eq!(pass.summary(), "D3D Background Thread x3, D3D12 Background x1");
    }

    #[test]
    fn a_pass_finds_current_thread_and_never_touches_our_own() {
        assert!(thread_ids().contains(&unsafe { GetCurrentThreadId() }));
        let pass = pass();
        assert!(pass.threads.iter().all(|t| !t.1.starts_with("larp") && !t.1.starts_with("jinx")));
    }
}
