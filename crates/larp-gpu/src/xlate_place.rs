//! Hybrid CPU thread placement for `crate::defer` translator workers (`LARP_XLATE_PLACE=slow-first`,
//! `LARP_PLACE=demand`).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

pub(crate) static DEMAND_RAISED: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

#[repr(C)]
struct CpuSetInfoHeader {
    size: u32,
    info_type: u32,
    id: u32,
    group: u16,
    logical_processor_index: u8,
    core_index: u8,
    last_level_cache_index: u8,
    numa_node_index: u8,
    efficiency_class: u8,
    all_flags: u8,
}

unsafe extern "system" {
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn GetCurrentProcess() -> isize;
    fn DuplicateHandle(
        source_process: isize,
        source_handle: isize,
        target_process: isize,
        target_handle: *mut isize,
        desired_access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
    fn GetSystemCpuSetInformation(
        info: *mut u8,
        len: u32,
        returned: *mut u32,
        process: isize,
        flags: u32,
    ) -> i32;
    fn SetThreadSelectedCpuSets(thread: isize, ids: *const u32, count: u32) -> i32;
}

const DUPLICATE_SAME_ACCESS: u32 = 2;

struct Classes {
    slow: Vec<u32>,
    fast: Vec<u32>,
}

fn classes() -> Option<&'static Classes> {
    static CLASSES: OnceLock<Option<Classes>> = OnceLock::new();
    CLASSES
        .get_or_init(|| {
            let mut len = 0u32;
            unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut len, 0, 0) };
            if len == 0 {
                return None;
            }
            let mut buf = vec![0u8; len as usize];
            if unsafe { GetSystemCpuSetInformation(buf.as_mut_ptr(), len, &mut len, 0, 0) } == 0 {
                return None;
            }
            let mut entries: Vec<(u8, u32)> = Vec::new();
            let mut off = 0usize;
            while off + std::mem::size_of::<CpuSetInfoHeader>() <= len as usize {
                let hdr = unsafe { &*(buf.as_ptr().add(off) as *const CpuSetInfoHeader) };
                if hdr.size == 0 {
                    break;
                }
                if hdr.info_type == 0 {
                    entries.push((hdr.efficiency_class, hdr.id));
                }
                off += hdr.size as usize;
            }
            let min_c = entries.iter().map(|&(c, _)| c).min()?;
            let max_c = entries.iter().map(|&(c, _)| c).max()?;
            if min_c == max_c {
                return None;
            }
            let slow: Vec<u32> = entries.iter().filter(|&&(c, _)| c == min_c).map(|&(_, id)| id).collect();
            let fast: Vec<u32> = entries.iter().filter(|&&(c, _)| c == max_c).map(|&(_, id)| id).collect();
            if slow.is_empty() || fast.is_empty() {
                return None;
            }
            Some(Classes { slow, fast })
        })
        .as_ref()
}

pub(crate) fn slow_first_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_XLATE_PLACE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("slow-first"))
            || demand_on();
        if asked {
            if let Some(c) = classes() {
                tracing::info!(
                    slow = c.slow.len(),
                    fast = c.fast.len(),
                    demand = demand_on(),
                    "bandaid: defer translators prefer the slow class while unwaited (LARP_XLATE_PLACE=slow-first)"
                );
                return true;
            }
            tracing::info!("LARP_XLATE_PLACE=slow-first: single efficiency class host, no-op");
        }
        false
    })
}

pub(crate) fn demand_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_PLACE").is_ok_and(|v| v.trim().eq_ignore_ascii_case("demand")))
}

static TRANSLATORS: Mutex<Vec<isize>> = Mutex::new(Vec::new());
static BOOSTS: AtomicU32 = AtomicU32::new(0);
static FAST_NOW: AtomicBool = AtomicBool::new(false);

pub(crate) fn xlate_fast() -> bool {
    FAST_NOW.load(Ordering::Relaxed)
}

fn apply_sets(thread: isize, slow: bool) {
    let Some(c) = classes() else { return };
    if slow {
        unsafe { SetThreadSelectedCpuSets(thread, c.slow.as_ptr(), c.slow.len() as u32) };
    } else {
        unsafe { SetThreadSelectedCpuSets(thread, std::ptr::null(), 0) };
    }
}

pub(crate) fn translator() {
    if !slow_first_on() {
        return;
    }
    let mut dup: isize = 0;
    let ok = unsafe {
        let p = GetCurrentProcess();
        DuplicateHandle(p, GetCurrentThread() as isize, p, &mut dup, 0, 0, DUPLICATE_SAME_ACCESS) != 0
    };
    if ok && dup != 0 {
        TRANSLATORS.lock().unwrap_or_else(|e| e.into_inner()).push(dup);
    }
    apply_sets(unsafe { GetCurrentThread() as isize }, BOOSTS.load(Ordering::Acquire) == 0);
}

pub(crate) fn xlate_level_now() {
    if !slow_first_on() {
        return;
    }
    apply_sets(unsafe { GetCurrentThread() as isize }, BOOSTS.load(Ordering::Acquire) == 0);
}

pub(crate) fn boost(up: bool) {
    if !slow_first_on() || demand_on() {
        return;
    }
    let changed = if up {
        BOOSTS.fetch_add(1, Ordering::AcqRel) == 0
    } else {
        BOOSTS.fetch_sub(1, Ordering::AcqRel) == 1
    };
    if !changed {
        return;
    }
    FAST_NOW.store(up, Ordering::Relaxed);
    let handles = TRANSLATORS.lock().unwrap_or_else(|e| e.into_inner());
    for &h in handles.iter() {
        apply_sets(h, !up);
    }
}

pub(crate) fn waited_thread(thread: isize, up: bool, _is_xlate: bool) {
    if !slow_first_on() || thread == 0 {
        return;
    }
    apply_sets(thread, !up);
}
