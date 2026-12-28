//! Windows pagefile growth headroom calculator (`LARP_COMMIT_GROWTH`, default ON;
//! `0`/`off` disables).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/memguard.rs`
//! (GPL-3.0-or-later).
//!
//! `K32GetPerformanceInfo` (`CommitLimit - CommitTotal`) reports only the commit
//! headroom under the *current* pagefile size. On 16 GB RAM Windows 11 systems
//! with a system-managed pagefile, Windows seamlessly grows the pagefile up to
//! `min(max(3 * RAM, 4 GiB), volume_total / 8)` (bounded by `free_disk - 8 GiB`)
//! when commit rises. Adding this growable headroom prevents false
//! `DRAWN_COMMIT_LOW` / `COMPILE_LOW_COMMIT_HEADROOM_BYTES` stalls during shader
//! loads while still refusing real OOM pressure.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

const MIB: u64 = 1 << 20;
const GIB: u64 = 1 << 30;
const REFRESH_MS: u64 = 5_000;

struct Pagefile {
    root: String,
    max_mb: Option<u64>,
}

/// Additional bytes the system's pagefiles may still grow by beyond the current
/// `commit_limit`, given total physical RAM `physical_bytes`.
pub(crate) fn available_growth(commit_limit: u64, physical_bytes: u64) -> u64 {
    static OFF: OnceLock<bool> = OnceLock::new();
    let disabled = *OFF.get_or_init(|| {
        let raw = std::env::var("LARP_COMMIT_GROWTH")
            .or_else(|_| std::env::var("DARNER_COMMIT_GROWTH"))
            .ok();
        raw.as_deref().map(str::trim).is_some_and(|v| {
            v == "0"
                || v.eq_ignore_ascii_case("off")
                || v.eq_ignore_ascii_case("false")
                || v.eq_ignore_ascii_case("no")
        })
    });
    if disabled || physical_bytes == 0 {
        return 0;
    }

    static FILES: OnceLock<Vec<Pagefile>> = OnceLock::new();
    let files = FILES.get_or_init(|| {
        let files = pagefiles();
        if !files.is_empty() {
            let said: Vec<String> = files
                .iter()
                .map(|f| match f.max_mb {
                    Some(mb) => format!("{} up to {mb} MB", f.root),
                    None => format!("{} system-managed", f.root),
                })
                .collect();
            tracing::info!(
                pagefiles = ?said,
                commit_limit_mib = commit_limit >> 20,
                "commit guard: counting Windows pagefile growth headroom (LARP_COMMIT_GROWTH=0 disables)"
            );
        }
        files
    });
    if files.is_empty() {
        return 0;
    }

    static NEXT_MS: AtomicU64 = AtomicU64::new(0);
    static GROWTH: AtomicU64 = AtomicU64::new(0);
    let now = crate::host::now_ms();
    let next = NEXT_MS.load(Ordering::Relaxed);
    if now >= next
        && NEXT_MS
            .compare_exchange(next, now.saturating_add(REFRESH_MS), Ordering::Relaxed, Ordering::Relaxed)
            .is_ok()
    {
        let volumes: Vec<Option<(u64, u64)>> = files.iter().map(|f| volume_space(&f.root)).collect();
        GROWTH.store(growth_of(commit_limit, physical_bytes, files, &volumes), Ordering::Relaxed);
    }
    GROWTH.load(Ordering::Relaxed)
}

fn growth_of(commit_limit: u64, physical: u64, files: &[Pagefile], volumes: &[Option<(u64, u64)>]) -> u64 {
    let size_now = commit_limit.saturating_sub(physical);
    let mut most = 0u64;
    let mut room = 0u64;
    let mut roots: Vec<&str> = Vec::new();
    for (file, volume) in files.iter().zip(volumes) {
        let Some((total, free)) = *volume else { continue };
        most = most.saturating_add(match file.max_mb {
            Some(mb) => mb.saturating_mul(MIB),
            None => physical.saturating_mul(3).max(4 * GIB).min(total / 8),
        });
        if !roots.contains(&file.root.as_str()) {
            roots.push(&file.root);
            room = room.saturating_add(free.saturating_sub(8 * GIB));
        }
    }
    most.saturating_sub(size_now).min(room)
}

fn pagefiles() -> Vec<Pagefile> {
    use windows_sys::Win32::System::Registry::{
        HKEY_LOCAL_MACHINE, RRF_RT_REG_MULTI_SZ, RRF_RT_REG_SZ, RegGetValueW,
    };
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let key = wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management");
    let value = wide("PagingFiles");
    let types = RRF_RT_REG_MULTI_SZ | RRF_RT_REG_SZ;
    let mut bytes = 0u32;
    // SAFETY: registry value size query.
    let sized = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            types,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut bytes,
        )
    };
    if sized != 0 || bytes == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u16; (bytes as usize).div_ceil(2)];
    // SAFETY: buffer is sized to `bytes` bytes from the query above.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            types,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if read != 0 {
        return Vec::new();
    }
    let system_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let len = (bytes as usize / 2).min(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
        .split('\0')
        .filter_map(|entry| parse_pagefile(entry, &system_drive))
        .collect()
}

fn parse_pagefile(entry: &str, system_drive: &str) -> Option<Pagefile> {
    let mut parts = entry.split_whitespace();
    let path = parts.next()?;
    let drive = path.get(..2).filter(|d| d.ends_with(':'))?;
    let drive = if drive.starts_with('?') { system_drive.get(..2)? } else { drive };
    let sizes: Vec<u64> = parts.filter_map(|p| p.parse().ok()).collect();
    let max_mb = match sizes.as_slice() {
        [_, max] if *max > 0 => Some(*max),
        _ => None,
    };
    Some(Pagefile { root: format!(r"{}\", drive.to_ascii_uppercase()), max_mb })
}

fn volume_space(root: &str) -> Option<(u64, u64)> {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = root.encode_utf16().chain([0]).collect();
    let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
    // SAFETY: NUL-terminated UTF-16 path and valid output pointers.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) } != 0;
    ok.then_some((total, free))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_system_managed_and_custom_pagefile_entries() {
        let sys = parse_pagefile(r"?:\pagefile.sys", "C:").unwrap();
        assert_eq!((sys.root.as_str(), sys.max_mb), (r"C:\", None));

        let auto = parse_pagefile(r"d:\pagefile.sys 0 0", "C:").unwrap();
        assert_eq!((auto.root.as_str(), auto.max_mb), (r"D:\", None));

        let fixed = parse_pagefile(r"c:\pagefile.sys 16384 32768", "C:").unwrap();
        assert_eq!((fixed.root.as_str(), fixed.max_mb), (r"C:\", Some(32768)));

        assert!(parse_pagefile("", "C:").is_none());
    }

    #[test]
    fn growth_respects_ram_cap_volume_eighth_and_free_disk_floor() {
        let files = vec![Pagefile { root: r"C:\".into(), max_mb: None }];
        // 16 GiB RAM, current commit limit 24 GiB (8 GiB pagefile now), 512 GiB drive with 100 GiB free:
        // cap = min(3 * 16 GiB = 48 GiB, 512 / 8 = 64 GiB) = 48 GiB; growth = 48 - 8 = 40 GiB.
        assert_eq!(
            growth_of(24 * GIB, 16 * GIB, &files, &[Some((512 * GIB, 100 * GIB))]),
            40 * GIB,
        );
        // Tight disk (14 GiB free -> only 6 GiB above 8 GiB floor) clamps growth to 6 GiB.
        assert_eq!(
            growth_of(24 * GIB, 16 * GIB, &files, &[Some((512 * GIB, 14 * GIB))]),
            6 * GIB,
        );
        // Very tight disk (< 8 GiB free) reports 0 growth.
        assert_eq!(
            growth_of(24 * GIB, 16 * GIB, &files, &[Some((512 * GIB, 5 * GIB))]),
            0,
        );
    }
}
