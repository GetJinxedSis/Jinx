//! `LARP_OBJECT_DIRECT` (default ON; `0`/`off` disables): writes uploaded
//! buffer-object write-lock closes (`Shadow::object_written`) directly into
//! persistently mapped `GPU_UPLOAD` VRAM (`directslab` `<= 48 KiB` slices and
//! `card_mapped_buffer_as` `> 48 KiB` buffers) whenever safe, bypassing
//! `OWNED_SENDS` staging, copy-queue DMA, and graphics-queue copy waits.
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/shadow/objdirect.rs`
//! (GPL-3.0-or-later), extended with dirty-4 KiB-span direct writes matching
//! Jinx's `LARP_OPT_BUFOBJ_DIRTY_UPLOAD`.

use std::sync::atomic::{AtomicU64, Ordering::{Acquire, Relaxed, Release, SeqCst}};
use std::sync::{Arc, Mutex};

use super::{OWNED_SENDS, Shadow};

/// Mark held in `marks[0]` while a staged upload for this copy is waiting in `OWNED_SENDS`.
const PENDING: u64 = u64::MAX;

/// Highest host submission number whose `owned_sends` drain has already cut.
static CUT: AtomicU64 = AtomicU64::new(0);

/// `[direct_count, direct_bytes, queued_count, queued_bytes]` since last log line.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Per-copy direct-write state for an uploaded buffer object mapped in BAR1 VRAM.
pub(super) struct Direct {
    /// Persistently mapped CPU-visible VRAM pointer covering at least `shadow.len` bytes.
    map: usize,
    /// `[0]` = newest submission taking a queued upload (`PENDING` while queued);
    /// `[1]` = first submission that can observe the newest in-place direct write.
    marks: [AtomicU64; 2],
    /// Serializes concurrent direct writes to the same copy (acquired after `OWNED_SENDS`).
    lock: Mutex<()>,
}

impl Direct {
    pub(super) fn new(map: *mut u8) -> Self {
        Self {
            map: map as usize,
            marks: [AtomicU64::new(0), AtomicU64::new(0)],
            lock: Mutex::new(()),
        }
    }
}

/// Pure hazard predicate (identical to Darner's `heapfeed::direct_may_write`):
/// a direct in-place write is safe iff the last queued copy has finished on the GPU
/// (`copy <= finished`) and no submission that can observe the previous direct write
/// is currently cut and still in flight (`!(direct > finished && direct <= cut)`).
#[inline]
pub(super) fn may_write(copy: u64, direct: u64, finished: u64, cut: u64) -> bool {
    let copy_landed = copy <= finished;
    let seen_in_flight = direct > finished && direct <= cut;
    copy_landed && !seen_in_flight
}

/// Records that host submission `number` has cut past `owned_sends` and is entering the queue.
#[inline]
pub(super) fn note_cut(number: u64) {
    if number != u64::MAX {
        CUT.fetch_max(number, Release);
    }
}

/// Marks `shadow` as having a pending staged upload (called under `OWNED_SENDS`).
#[inline]
pub(super) fn queued(shadow: &Shadow) {
    if let Some(d) = &shadow.object_direct {
        d.marks[0].store(PENDING, Relaxed);
    }
}

/// Marks `shadow`'s queued upload as claimed by submission `number` (called under `OWNED_SENDS`).
#[inline]
pub(super) fn taken(shadow: &Shadow, number: u64) {
    if let Some(d) = &shadow.object_direct {
        d.marks[0].store(number, Relaxed);
    }
}

/// Attempts a full-object in-place write into mapped VRAM at write-lock close.
/// Returns `true` if written directly, or `false` if caller must fall back to staged upload.
pub(super) fn written(shadow: &Arc<Shadow>) -> bool {
    let (Some(d), Some(object)) = (&shadow.object_direct, &shadow.uploaded) else {
        return false;
    };
    let len = shadow.len as usize;
    let sends = OWNED_SENDS.lock().unwrap_or_else(|e| e.into_inner());
    let (finished, cut) = (crate::host::finished(), CUT.load(Acquire));
    if !may_write(d.marks[0].load(Relaxed), d.marks[1].load(Relaxed), finished, cut) {
        drop(sends);
        COUNTS[2].fetch_add(1, Relaxed);
        COUNTS[3].fetch_add(len as u64, Relaxed);
        return false;
    }
    d.marks[1].fetch_max(cut.saturating_add(1), Relaxed);
    let writing = d.lock.lock().unwrap_or_else(|e| e.into_inner());
    drop(sends);

    // SAFETY: `d.map` covers `len` writable bytes of mapped VRAM owned by `shadow`,
    // serialized by `d.lock`.
    let into = unsafe { std::slice::from_raw_parts_mut(d.map as *mut u8, len) };
    #[cfg(feature = "diagnostics")]
    {
        let mut beside = vec![0u8; len];
        if !crate::host::read_title(shadow.start as *const u8, &mut beside) {
            beside.fill(0);
        }
        into.copy_from_slice(&beside);
        crate::bufobj::sent(object, crate::bufobj::Sent::Close, &beside);
    }
    #[cfg(not(feature = "diagnostics"))]
    {
        if !crate::host::read_title(shadow.start as *const u8, into) {
            into.fill(0);
        }
        crate::bufobj::sent(object, crate::bufobj::Sent::Close, into);
    }
    // Flush write-combining buffers before releasing `writing`.
    std::sync::atomic::fence(SeqCst);
    drop(writing);
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(len as u64, Relaxed);
    true
}

/// Attempts an incremental dirty-span in-place write into mapped VRAM at write-lock close.
/// Returns `true` if all dirty spans were written directly, or `false` to fall back to staging.
#[cfg(not(feature = "diagnostics"))]
pub(super) fn written_spans(shadow: &Arc<Shadow>, spans: &[(usize, usize)], total_bytes: u64) -> bool {
    let (Some(d), Some(object)) = (&shadow.object_direct, &shadow.uploaded) else {
        return false;
    };
    let len = shadow.len as usize;
    let sends = OWNED_SENDS.lock().unwrap_or_else(|e| e.into_inner());
    let (finished, cut) = (crate::host::finished(), CUT.load(Acquire));
    if !may_write(d.marks[0].load(Relaxed), d.marks[1].load(Relaxed), finished, cut) {
        drop(sends);
        COUNTS[2].fetch_add(1, Relaxed);
        COUNTS[3].fetch_add(total_bytes, Relaxed);
        return false;
    }
    d.marks[1].fetch_max(cut.saturating_add(1), Relaxed);
    let writing = d.lock.lock().unwrap_or_else(|e| e.into_inner());
    drop(sends);

    // SAFETY: `d.map` covers `len` writable bytes of mapped VRAM owned by `shadow`,
    // serialized by `d.lock`.
    let into = unsafe { std::slice::from_raw_parts_mut(d.map as *mut u8, len) };
    for &(a, b) in spans {
        let end = b.min(len);
        if a >= end {
            continue;
        }
        let dst = &mut into[a..end];
        if !crate::host::read_title((shadow.start as usize + a) as *const u8, dst) {
            dst.fill(0);
        }
    }
    crate::bufobj::sent(object, crate::bufobj::Sent::Close, &[]);
    std::sync::atomic::fence(SeqCst);
    drop(writing);
    COUNTS[0].fetch_add(1, Relaxed);
    COUNTS[1].fetch_add(total_bytes, Relaxed);
    true
}

/// Logs periodic direct-write stats when `LARP_OBJECT_DIRECT` is active.
pub(crate) fn line(frames: f64) {
    let c: [u64; 4] = std::array::from_fn(|i| COUNTS[i].swap(0, Relaxed));
    let all = c[0] + c[2];
    if all == 0 || frames <= 0.0 {
        return;
    }
    tracing::debug!(
        "  buffer objects written in place (LARP_OBJECT_DIRECT)/frame: {:.1} ({:.2} MB); queued instead {:.1} ({:.2} MB); {:.1}% direct",
        c[0] as f64 / frames,
        c[1] as f64 / 1e6 / frames,
        c[2] as f64 / frames,
        c[3] as f64 / 1e6 / frames,
        100.0 * c[0] as f64 / all as f64,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_marks_enforce_copy_and_in_flight_hazards() {
        let mut buf = [0u8; 32];
        let d = Direct::new(buf.as_mut_ptr());
        let ok = |finished, cut| may_write(d.marks[0].load(Relaxed), d.marks[1].load(Relaxed), finished, cut);

        // Pending staged upload blocks direct writes regardless of GPU progress.
        d.marks[0].store(PENDING, Relaxed);
        assert!(!ok(100, 100));

        // Taken by submission 5: blocked while finished < 5, allowed once finished >= 5.
        d.marks[0].store(5, Relaxed);
        assert!(!ok(4, 5));
        assert!(ok(5, 5));

        // Direct write claims cut+1 = 6: allowed before submission 6 cuts, blocked while 6 is in flight, allowed once finished >= 6.
        d.marks[1].fetch_max(6, Relaxed);
        assert!(ok(5, 5), "submission 6 has not cut yet");
        assert!(!ok(5, 6), "submission 6 is in flight and may read this buffer");
        assert!(ok(6, 7), "submission 6 finished");
    }
}
