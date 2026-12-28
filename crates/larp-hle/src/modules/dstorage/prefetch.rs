//! Non-blocking OS read-ahead hints for DirectStorage archive reads
//! (`LARP_DSTORAGE_PREFETCH`, default ON; `0`/`off`/`false`/`no` disables).
//!
//! Adapted from `recompdev/tequila` `dstorage/prefetch.rs` (GPL-3.0-or-later).
//!
//! Lazily opens one read-only file mapping (`CreateFileMappingW(PAGE_READONLY)`)
//! and maps one read-only view (`MapViewOfFile(FILE_MAP_READ)`) per archive
//! `File`, consuming zero commit charge and zero private working set. While a
//! worker decompresses and writes the current request, [`Mapping::hint`] issues
//! `PrefetchVirtualMemory` for the next queued request on the same pinned file
//! so Windows overlaps NVMe page-in with CPU inflate/BCPack decode.

use std::ffi::c_void;
use std::fs::File;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Maximum file size eligible for whole-file read-only view mapping (16 GiB).
const MAX_MAP_BYTES: u64 = 16 << 30;
/// Maximum single prefetch span (64 MiB) so pathological requests never flood RAM.
const MAX_HINT_BYTES: usize = 64 << 20;

static HINTS_OK: AtomicU64 = AtomicU64::new(0);
static HINTS_FAIL: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
#[repr(C)]
struct Win32MemoryRangeEntry {
    virtual_address: *mut c_void,
    number_of_bytes: usize,
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn PrefetchVirtualMemory(
        h_process: *mut c_void,
        number_of_entries: usize,
        virtual_addresses: *const Win32MemoryRangeEntry,
        flags: u32,
    ) -> i32;
}

/// Validates and computes a safe `(offset, len)` prefetch window inside `file_len`.
#[inline]
pub(super) fn clamp_hint(file_len: u64, offset: u64, len: u32) -> Option<(usize, usize)> {
    let bytes = len as usize;
    if file_len == 0 || file_len > MAX_MAP_BYTES || bytes == 0 || bytes > MAX_HINT_BYTES {
        return None;
    }
    let end = offset.checked_add(u64::from(len))?;
    if end > file_len {
        return None;
    }
    let off = usize::try_from(offset).ok()?;
    off.checked_add(bytes)?;
    Some((off, bytes))
}

#[cfg(windows)]
struct MappedView {
    base: usize,
    len: usize,
    mapping: usize,
}

#[cfg(windows)]
impl MappedView {
    fn open(file: &File, file_len: u64) -> Option<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Memory::{
            CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY,
        };

        if file_len == 0 || file_len > MAX_MAP_BYTES {
            return None;
        }
        let len = usize::try_from(file_len).ok()?;
        // SAFETY: `file` is a live open read handle; read-only mapping needs no name/security desc.
        let mapping = unsafe {
            CreateFileMappingW(
                file.as_raw_handle(),
                std::ptr::null(),
                PAGE_READONLY,
                0,
                0,
                std::ptr::null(),
            )
        };
        if mapping.is_null() || mapping == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: `mapping` is a valid read-only section handle of `file_len` bytes.
        let view = unsafe { MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, len) };
        if view.Value.is_null() {
            // SAFETY: closing our newly created mapping handle on failure.
            unsafe { CloseHandle(mapping) };
            return None;
        }
        Some(Self {
            base: view.Value as usize,
            len,
            mapping: mapping as usize,
        })
    }
}

#[cfg(windows)]
impl Drop for MappedView {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Memory::{MEMORY_MAPPED_VIEW_ADDRESS, UnmapViewOfFile};
        // SAFETY: `base` and `mapping` are owned exclusively by this `MappedView`.
        unsafe {
            UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.base as *mut c_void,
            });
            CloseHandle(self.mapping as *mut c_void);
        }
    }
}

/// Per-archive lazy read-only mapping used for `PrefetchVirtualMemory` hints.
#[derive(Default)]
pub(super) struct Mapping {
    #[cfg(windows)]
    view: OnceLock<Option<MappedView>>,
}

impl Mapping {
    /// Issues a non-blocking OS read-ahead hint for `[offset, offset + len)` of `file`.
    pub(super) fn hint(&self, file: &File, file_len: u64, offset: u64, len: u32) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Threading::GetCurrentProcess;
            let Some((off, bytes)) = clamp_hint(file_len, offset, len) else {
                return;
            };
            let Some(view) = self.view.get_or_init(|| MappedView::open(file, file_len)).as_ref() else {
                return;
            };
            if off.saturating_add(bytes) > view.len {
                return;
            }
            let entry = Win32MemoryRangeEntry {
                virtual_address: (view.base + off) as *mut c_void,
                number_of_bytes: bytes,
            };
            // SAFETY: `[view.base + off, view.base + off + bytes)` lies inside the live read-only
            // mapped view owned by `&self` for the duration of this call.
            let ok = unsafe { PrefetchVirtualMemory(GetCurrentProcess(), 1, &entry, 0) } != 0;
            if ok {
                HINTS_OK.fetch_add(1, Relaxed);
            } else {
                HINTS_FAIL.fetch_add(1, Relaxed);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (file, file_len, offset, len);
        }
    }
}

/// Parses `LARP_DSTORAGE_PREFETCH` (default ON unless `0`/`off`/`false`/`no`).
pub(super) fn parse_enabled(raw: Option<&str>) -> bool {
    !raw.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "no"
        )
    })
}

pub(super) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = parse_enabled(std::env::var("LARP_DSTORAGE_PREFETCH").ok().as_deref());
        tracing::info!(on, "dstorage: sequential read-ahead prefetch (LARP_DSTORAGE_PREFETCH)");
        on
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_hint_rejects_empty_oversized_and_out_of_bounds_ranges() {
        assert_eq!(clamp_hint(0, 0, 4096), None);
        assert_eq!(clamp_hint(8192, 0, 0), None);
        assert_eq!(clamp_hint(8192, 4096, 4097), None);
        assert_eq!(clamp_hint(MAX_MAP_BYTES + 1, 0, 4096), None);
        assert_eq!(clamp_hint(128 << 20, 0, (MAX_HINT_BYTES as u32) + 1), None);
        assert_eq!(clamp_hint(8192, 4096, 4096), Some((4096, 4096)));
    }

    #[test]
    fn parse_enabled_defaults_on_and_honors_opt_out() {
        assert!(parse_enabled(None));
        assert!(parse_enabled(Some("")));
        assert!(parse_enabled(Some("1")));
        for off in ["0", "off", "FALSE", "no", " off "] {
            assert!(!parse_enabled(Some(off)), "{off}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn mapping_hints_a_real_temp_file_without_error() {
        let path = std::env::temp_dir().join(format!("larp-dstorage-prefetch-{}", std::process::id()));
        let bytes = vec![0x5Au8; 65536];
        std::fs::write(&path, &bytes).unwrap();
        let file = File::open(&path).unwrap();
        let mapping = Mapping::default();
        let before = HINTS_OK.load(Relaxed);
        mapping.hint(&file, bytes.len() as u64, 4096, 16384);
        assert!(HINTS_OK.load(Relaxed) > before);
        drop(mapping);
        drop(file);
        let _ = std::fs::remove_file(&path);
    }
}
