//! Clean-room Rust surgical recompilation of RAGE's hot job-dependency ring
//! allocator, lock-free node enqueue, `SysDependency` bit-plane dispatch, and
//! entity bucket partition (`game_scarlett_master.exe` 1.0.2.1):
//!
//! - `JOB_AllocDependencySlotRing` (`+0x55ae4b0`): eliminates 32-bit hardware
//!   `DIV` inside the ring cursor `LOCK CMPXCHG` retry loop via branchless wrap
//!   and adds `spin_loop()` on contention.
//! - `JOB_EnqueueLockFreeNode16` (`+0x0054d50`, 833 xrefs): calls Rust
//!   `recomp_alloc_dependency_slot_ring` directly and adds `spin_loop()` backoff
//!   to the lock-free 16-bit tail append CAS loop.
//! - `SYSDEP_BitPlaneDispatch` (`+0x4e53ef0`): replaces the unconditional
//!   544-byte 7-plane SSE ripple-carry increment with an AVX2 zero-skipping
//!   (`_mm256_testz_si256`) 32-byte loop that skips all-zero sparse edge chunks
//!   without touching any plane or summary cache line.
//! - `ENTITY_BucketPartition` (`+0x0d31110`): replaces 8 sequential scalar
//!   two-pointer `std::partition` scans with a single-pass counting + scatter
//!   8-bucket partition using a reusable thread-local scratch buffer.

use std::cell::RefCell;
use std::mem::MaybeUninit;
use std::sync::atomic::{
    AtomicIsize, AtomicU8, AtomicU16, AtomicUsize,
    Ordering::{AcqRel, Acquire, Relaxed},
};

use super::{FunctionTarget, RecompStatus};

pub const ALLOC_DEPENDENCY_SLOT_RING_RVA: usize = 0x55a_e4b0;
pub const ENQUEUE_LOCK_FREE_NODE16_RVA: usize = 0x005_4d50;
pub const SYSDEP_BITPLANE_DISPATCH_RVA: usize = 0x4e5_3ef0;
pub const ENTITY_BUCKET_PARTITION_RVA: usize = 0x0d3_1110;

const DEP_RING_CAP_RVA: usize = 0x764_9c20;
const DEP_RING_SLOTS_RVA: usize = 0x764_9c28;
const DEP_RING_USED_RVA: usize = 0x764_9c30;
const DEP_RING_CURSOR_RVA: usize = 0x764_9c32;
const DEP_RING_FLUSH_RVA: usize = 0x0b8_39c0;

// Callees of `SYSDEP_BitPlaneDispatch` (`+0x4e53ef0`), verified via llvm-objdump.
const SYSDEP_NODE_NOTIFY_RVA: usize = 0x003_f890;
const SYSDEP_BATCH_PREPARE_RVA: usize = 0x4e5_3760;
const SYSDEP_BATCH_SUBMIT_RVA: usize = 0x005_60b0;
const SYSDEP_BATCH_FINISH_RVA: usize = 0x4e5_47d0;

// Globals of `ENTITY_BucketPartition` (`+0x0d31110`), verified via llvm-objdump.
const ENTITY_BUCKETS_RVA: usize = 0x76b_8f40; // 8 * [start, end] = 128 bytes through 0x76b_8fc0
const ENTITY_BASE_ARR_RVA: usize = 0x940_bff0;
const ENTITY_END_PTR_RVA: usize = 0x957_f170;

// `SysDependency` DAG struct layout offsets, verified via llvm-objdump (`+0x4e53ef0`).
const BITPLANE_STRIDE: usize = 0x220; // 544 bytes = 17 * 32 bytes
const PLANE0_OFF: usize = 0x310;
const PLANE1_OFF: usize = 0x530;
const PLANE2_OFF: usize = 0x750;
const PLANE3_OFF: usize = 0x970;
const PLANE4_OFF: usize = 0xb90;
const PLANE5_OFF: usize = 0xdb0;
const PLANE6_OFF: usize = 0xfd0;
const SUMMARY_OFF: usize = 0x11f0;
const MERGED_OFF: usize = 0x1410;
const EXTRA_OFF: usize = 0x1630;
const DIRTY_OFF: usize = 0x1850;
const USE_MERGED_OFF: usize = 0x1851;
const READY_BITS_OFF: usize = 0x1870;
const RANGE_LO_OFF: usize = 0x1a90;
const RANGE_HI_OFF: usize = 0x1a92;
const READY_COUNT_OFF: usize = 0x1a94;
const EDGE_MATRIX_OFF: usize = 0x1aa0;
const NODE_PTRS_OFF: usize = 0x1ab0;
const DEFAULT_PRIO_OFF: usize = 0x1b38;

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);

pub type EntityRecord = [u64; 4];

thread_local! {
    static ENTITY_SCRATCH: RefCell<Vec<EntityRecord>> = const { RefCell::new(Vec::new()) };
}

pub(crate) const ALLOC_DEPENDENCY_SLOT_RING_PROLOGUE: &[u8] = &[
    0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x0f, 0xb7, 0x35, 0x62, 0xb7,
    0x09, 0x02, 0x66, 0x8b,
];

pub(crate) const ENQUEUE_LOCK_FREE_NODE16_PROLOGUE: &[u8] = &[
    0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce, 0x44, 0x89,
    0xc1, 0x44, 0x89, 0xc3,
];

pub(crate) const SYSDEP_BITPLANE_DISPATCH_PROLOGUE: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
    0x48, 0x81, 0xec, 0xc8, 0x0a, 0x00, 0x00, 0x4d, 0x85, 0xc0, 0x74, 0x07,
];

pub(crate) const ENTITY_BUCKET_PARTITION_PROLOGUE: &[u8] = &[
    0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x28, 0x48, 0x8b, 0x05,
    0x50, 0xe0, 0x84, 0x08, 0xc5, 0xf8, 0x57, 0xc0, 0x48, 0x8d, 0x0d, 0xc5,
];

type DepRingFlushFn = unsafe extern "win64" fn() -> u8;
type SysdepNotifyFn = unsafe extern "win64" fn(usize, usize);
type SysdepBatchPrepareFn = unsafe extern "win64" fn(*mut u8, usize, usize);
type SysdepBatchSubmitFn = unsafe extern "win64" fn(*mut u8, usize, u32, u32);
type SysdepBatchFinishFn = unsafe extern "win64" fn(*mut u8);

#[inline(always)]
fn advance_ring_cursor(cursor: &AtomicU16, cap: u32) -> u16 {
    let mut old = cursor.load(Relaxed);
    loop {
        let next_u32 = u32::from(old) + 1;
        let next = if next_u32 < cap {
            next_u32 as u16
        } else if next_u32 == cap {
            0u16
        } else {
            (next_u32 % cap) as u16
        };
        match cursor.compare_exchange_weak(old, next, AcqRel, Relaxed) {
            Ok(_) => return next,
            Err(actual) => {
                old = actual;
                core::hint::spin_loop();
            }
        }
    }
}

/// Replacement for `JOB_AllocDependencySlotRing` (`+0x55ae4b0`): replaces the
/// hardware `DIV` inside the cursor CAS loop with zero-DIV wrap and adds
/// `spin_loop()` on contention.
pub extern "win64" fn recomp_alloc_dependency_slot_ring(tag: u8) -> u16 {
    let base = IMAGE_BASE.load(Relaxed);
    // SAFETY: verified instruction-by-instruction against `+0x55ae4b0`.
    unsafe {
        let cap = u32::from(((base + DEP_RING_CAP_RVA) as *const u16).read());
        let cursor = &*((base + DEP_RING_CURSOR_RVA) as *const AtomicU16);
        let used = &*((base + DEP_RING_USED_RVA) as *const AtomicU16);
        let slots_ptr = (base + DEP_RING_SLOTS_RVA) as *const *mut u8;

        let idx = advance_ring_cursor(cursor, cap);
        let slots = slots_ptr.read();
        let state = &*(slots.add(usize::from(idx) * 6 + 4) as *const AtomicU8);
        if state.compare_exchange(0, tag, AcqRel, Relaxed).is_ok() {
            used.fetch_add(1, AcqRel);
            let slots_now = slots_ptr.read();
            (slots_now.add(usize::from(idx) * 6) as *mut u16).write(0xfffe);
            return idx;
        }

        let flush_fn: DepRingFlushFn = std::mem::transmute(base + DEP_RING_FLUSH_RVA);
        let mut attempts = 1u32;
        loop {
            while u32::from(used.load(Acquire)) >= cap {
                let flushed = flush_fn();
                let u_now = u32::from(used.load(Acquire));
                if flushed != 0 && u_now >= cap {
                    #[cfg(target_arch = "x86_64")]
                    std::arch::asm!("int3", options(nostack, nomem));
                }
            }
            if attempts >= cap {
                #[cfg(target_arch = "x86_64")]
                std::arch::asm!("int3", options(nostack, nomem));
            }
            let next_idx = advance_ring_cursor(cursor, cap);
            attempts += 1;
            let s = slots_ptr.read();
            let st = &*(s.add(usize::from(next_idx) * 6 + 4) as *const AtomicU8);
            if st.compare_exchange(0, tag, AcqRel, Relaxed).is_ok() {
                used.fetch_add(1, AcqRel);
                let slots_now = slots_ptr.read();
                (slots_now.add(usize::from(next_idx) * 6) as *mut u16).write(0xfffe);
                return next_idx;
            }
        }
    }
}

/// Replacement for `JOB_EnqueueLockFreeNode16` (`+0x0054d50`, 833 xrefs):
/// calls Rust `recomp_alloc_dependency_slot_ring` directly and adds
/// `spin_loop()` backoff on the lock-free tail append CAS loop.
pub extern "win64" fn recomp_enqueue_lock_free_node16(queue: *mut u8, payload: u16, tag: u8) {
    let base = IMAGE_BASE.load(Relaxed);
    let idx = recomp_alloc_dependency_slot_ring(tag);
    // SAFETY: verified instruction-by-instruction against `+0x0054d50`.
    unsafe {
        let slots_ptr = (base + DEP_RING_SLOTS_RVA) as *const *mut u8;
        let slots = slots_ptr.read();
        (slots.add(usize::from(idx) * 6 + 2) as *mut u16).write(payload);

        let tail = &*(queue.add(0x186) as *const AtomicU16);
        loop {
            let cur = tail.load(Acquire);
            if cur == 0xffff {
                if tail.compare_exchange_weak(0xffff, idx, AcqRel, Relaxed).is_ok() {
                    let head = &*(queue.add(0x184) as *const AtomicU16);
                    head.swap(idx, AcqRel);
                    break;
                }
            } else {
                let s = slots_ptr.read();
                let prev_next = &*(s.add(usize::from(cur) * 6) as *const AtomicU16);
                if prev_next.compare_exchange_weak(0xfffe, idx, AcqRel, Relaxed).is_ok() {
                    tail.swap(idx, AcqRel);
                    break;
                }
            }
            core::hint::spin_loop();
        }

        if tag <= 7 && ((0xca_u32 >> tag) & 1) != 0 {
            let flag = &*(queue.add(0x188) as *const AtomicU8);
            flag.swap(1, AcqRel);
        }
    }
}

#[inline]
unsafe fn bitplane_merge_scalar(a1: *mut u8) {
    // SAFETY: caller guarantees `a1 + SUMMARY_OFF..EXTRA_OFF + BITPLANE_STRIDE` is mapped.
    unsafe {
        let mut off = 0usize;
        while off < BITPLANE_STRIDE {
            let s = (a1.add(SUMMARY_OFF + off) as *const u64).read_unaligned();
            let e = (a1.add(EXTRA_OFF + off) as *const u64).read_unaligned();
            (a1.add(MERGED_OFF + off) as *mut u64).write_unaligned(s | e);
            off += 8;
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn bitplane_merge_avx2(a1: *mut u8) {
    use core::arch::x86_64::{_mm256_loadu_si256, _mm256_or_si256, _mm256_storeu_si256};
    // SAFETY: `BITPLANE_STRIDE == 544 == 17 * 32`; unaligned loads/stores handle 16B alignment.
    unsafe {
        let mut off = 0usize;
        while off < BITPLANE_STRIDE {
            let s = _mm256_loadu_si256(a1.add(SUMMARY_OFF + off).cast());
            let e = _mm256_loadu_si256(a1.add(EXTRA_OFF + off).cast());
            _mm256_storeu_si256(a1.add(MERGED_OFF + off).cast(), _mm256_or_si256(s, e));
            off += 32;
        }
    }
}

#[inline(always)]
unsafe fn bitplane_merge(a1: *mut u8) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime-checked AVX2.
            unsafe { bitplane_merge_avx2(a1) };
            return;
        }
    }
    // SAFETY: delegated to caller.
    unsafe { bitplane_merge_scalar(a1) };
}

#[inline]
unsafe fn bitplane_increment_scalar(a1: *mut u8, edge_row: *const u8) {
    // SAFETY: caller guarantees all 7 planes, summary, and `edge_row` cover `BITPLANE_STRIDE`.
    unsafe {
        let mut off = 0usize;
        while off < BITPLANE_STRIDE {
            let c = (edge_row.add(off) as *const u64).read_unaligned();
            if c == 0 {
                off += 8;
                continue;
            }
            let p0 = (a1.add(PLANE0_OFF + off) as *const u64).read_unaligned();
            let s0 = p0 ^ c;
            let c1 = p0 & c;
            (a1.add(PLANE0_OFF + off) as *mut u64).write_unaligned(s0);

            let p1 = (a1.add(PLANE1_OFF + off) as *const u64).read_unaligned();
            let s1 = p1 ^ c1;
            let c2 = p1 & c1;
            (a1.add(PLANE1_OFF + off) as *mut u64).write_unaligned(s1);
            let mut or_acc = s1 | s0;

            let p2 = (a1.add(PLANE2_OFF + off) as *const u64).read_unaligned();
            let s2 = p2 ^ c2;
            let c3 = p2 & c2;
            (a1.add(PLANE2_OFF + off) as *mut u64).write_unaligned(s2);
            or_acc |= s2;

            let p3 = (a1.add(PLANE3_OFF + off) as *const u64).read_unaligned();
            let s3 = p3 ^ c3;
            let c4 = p3 & c3;
            (a1.add(PLANE3_OFF + off) as *mut u64).write_unaligned(s3);
            or_acc |= s3;

            let p4 = (a1.add(PLANE4_OFF + off) as *const u64).read_unaligned();
            let s4 = p4 ^ c4;
            let c5 = p4 & c4;
            (a1.add(PLANE4_OFF + off) as *mut u64).write_unaligned(s4);
            or_acc |= s4;

            let p5 = (a1.add(PLANE5_OFF + off) as *const u64).read_unaligned();
            let s5 = p5 ^ c5;
            let c6 = p5 & c5;
            (a1.add(PLANE5_OFF + off) as *mut u64).write_unaligned(s5);
            or_acc |= s5;

            let p6 = (a1.add(PLANE6_OFF + off) as *const u64).read_unaligned();
            let s6 = p6 ^ c6;
            (a1.add(PLANE6_OFF + off) as *mut u64).write_unaligned(s6);
            or_acc |= s6;

            (a1.add(SUMMARY_OFF + off) as *mut u64).write_unaligned(or_acc);
            off += 8;
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn bitplane_increment_avx2(a1: *mut u8, edge_row: *const u8) {
    use core::arch::x86_64::{
        _mm256_and_si256, _mm256_loadu_si256, _mm256_or_si256, _mm256_storeu_si256,
        _mm256_testz_si256, _mm256_xor_si256,
    };
    // SAFETY: `BITPLANE_STRIDE == 544 == 17 * 32`; zero-skip leaves planes and
    // summary invariant whenever the 32-byte edge chunk is all zeros.
    unsafe {
        let mut off = 0usize;
        while off < BITPLANE_STRIDE {
            let c = _mm256_loadu_si256(edge_row.add(off).cast());
            if _mm256_testz_si256(c, c) != 0 {
                off += 32;
                continue;
            }
            let p0 = _mm256_loadu_si256(a1.add(PLANE0_OFF + off).cast());
            let s0 = _mm256_xor_si256(p0, c);
            let c1 = _mm256_and_si256(p0, c);
            _mm256_storeu_si256(a1.add(PLANE0_OFF + off).cast(), s0);

            let p1 = _mm256_loadu_si256(a1.add(PLANE1_OFF + off).cast());
            let s1 = _mm256_xor_si256(p1, c1);
            let c2 = _mm256_and_si256(p1, c1);
            _mm256_storeu_si256(a1.add(PLANE1_OFF + off).cast(), s1);
            let mut or_acc = _mm256_or_si256(s1, s0);

            let p2 = _mm256_loadu_si256(a1.add(PLANE2_OFF + off).cast());
            let s2 = _mm256_xor_si256(p2, c2);
            let c3 = _mm256_and_si256(p2, c2);
            _mm256_storeu_si256(a1.add(PLANE2_OFF + off).cast(), s2);
            or_acc = _mm256_or_si256(s2, or_acc);

            let p3 = _mm256_loadu_si256(a1.add(PLANE3_OFF + off).cast());
            let s3 = _mm256_xor_si256(p3, c3);
            let c4 = _mm256_and_si256(p3, c3);
            _mm256_storeu_si256(a1.add(PLANE3_OFF + off).cast(), s3);
            or_acc = _mm256_or_si256(s3, or_acc);

            let p4 = _mm256_loadu_si256(a1.add(PLANE4_OFF + off).cast());
            let s4 = _mm256_xor_si256(p4, c4);
            let c5 = _mm256_and_si256(p4, c4);
            _mm256_storeu_si256(a1.add(PLANE4_OFF + off).cast(), s4);
            or_acc = _mm256_or_si256(s4, or_acc);

            let p5 = _mm256_loadu_si256(a1.add(PLANE5_OFF + off).cast());
            let s5 = _mm256_xor_si256(p5, c5);
            let c6 = _mm256_and_si256(p5, c5);
            _mm256_storeu_si256(a1.add(PLANE5_OFF + off).cast(), s5);
            or_acc = _mm256_or_si256(s5, or_acc);

            let p6 = _mm256_loadu_si256(a1.add(PLANE6_OFF + off).cast());
            let s6 = _mm256_xor_si256(p6, c6);
            or_acc = _mm256_or_si256(s6, or_acc);
            _mm256_storeu_si256(a1.add(PLANE6_OFF + off).cast(), s6);
            _mm256_storeu_si256(a1.add(SUMMARY_OFF + off).cast(), or_acc);

            off += 32;
        }
    }
}

#[inline(always)]
unsafe fn bitplane_increment(a1: *mut u8, edge_row: *const u8) {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: runtime-checked AVX2.
            unsafe { bitplane_increment_avx2(a1, edge_row) };
            return;
        }
    }
    // SAFETY: delegated to caller.
    unsafe { bitplane_increment_scalar(a1, edge_row) };
}

#[cold]
#[inline(never)]
unsafe fn dispatch_cold_batch(base: usize, a1: usize, node: usize) {
    #[repr(C, align(16))]
    struct Batch([u8; 0xaa0]);

    let mut batch = MaybeUninit::<Batch>::uninit();
    let b = batch.as_mut_ptr().cast::<u8>();
    // SAFETY: exact stack layout verified instruction-by-instruction against
    // `+0x4e545fe .. +0x4e546b4` (`r14 = rsp + 0x28` corresponds to `b`).
    unsafe {
        let init_hdr = |off: usize, cap: usize| {
            (b.add(off) as *mut usize).write(cap);
            (b.add(off + 8) as *mut usize).write(b.add(off + 0x10) as usize);
        };
        init_hdr(0x000, 0x78);
        init_hdr(0x3d0, 0x78);
        init_hdr(0x458, 0x40);
        init_hdr(0x668, 0x40);
        init_hdr(0x878, 0x40);
        (b.add(0xa88) as *mut usize).write(0);
        (b.add(0xa90) as *mut usize).write(a1);
        b.add(0xa98).write(0);

        let prepare: SysdepBatchPrepareFn = std::mem::transmute(base + SYSDEP_BATCH_PREPARE_RVA);
        let submit: SysdepBatchSubmitFn = std::mem::transmute(base + SYSDEP_BATCH_SUBMIT_RVA);
        let finish: SysdepBatchFinishFn = std::mem::transmute(base + SYSDEP_BATCH_FINISH_RVA);
        prepare(b, node, 0);
        submit(b, 0, 7, 4);
        finish(b);
    }
}

/// Replacement for `SYSDEP_BitPlaneDispatch` (`+0x4e53ef0`): skips all-zero
/// 32-byte chunks of the sparse dependency edge row with AVX2
/// `_mm256_testz_si256` without touching any of the 7 bit-planes or summary.
pub extern "win64" fn recomp_sysdep_bitplane_dispatch(
    a1: usize,
    a2: usize,
    a3: *mut usize,
    a4: i32,
    a5: i32,
) -> usize {
    let base = IMAGE_BASE.load(Relaxed);
    // SAFETY: verified instruction-by-instruction against `+0x4e53ef0 .. +0x4e546c6`.
    unsafe {
        if !a3.is_null() {
            a3.write(0);
        }
        let dag = a1 as *mut u8;
        let summary_ptr = a1 + SUMMARY_OFF;
        let merged_ptr = a1 + MERGED_OFF;

        loop {
            let mask_ptr = if dag.add(USE_MERGED_OFF).read() == 1 {
                if dag.add(DIRTY_OFF).read() == 1 {
                    bitplane_merge(dag);
                    dag.add(DIRTY_OFF).write(0);
                }
                merged_ptr
            } else {
                summary_ptr
            };

            let ready_count = (dag.add(READY_COUNT_OFF) as *const u16).read();
            let idx: usize;
            if ready_count < 2 {
                if ready_count == 0 {
                    return mask_ptr;
                }
                let lo = (dag.add(RANGE_LO_OFF) as *const u16).read();
                let hi = (dag.add(RANGE_HI_OFF) as *const u16).read();
                if lo == hi {
                    let w = usize::from(lo) >> 6;
                    let word = ((mask_ptr + 8 * w) as *const u64).read();
                    let bit = (!lo as u8) & 63;
                    if (word & (1u64 << bit)) != 0 {
                        return word as usize;
                    }
                    idx = usize::from(lo);
                } else {
                    let start_w = usize::from(lo) >> 6;
                    let end_w = usize::from(hi) >> 6;
                    if start_w > end_w {
                        return mask_ptr;
                    }
                    let mut found = None;
                    for w in start_w..=end_w {
                        let ready = ((a1 + READY_BITS_OFF + 8 * w) as *const u64).read();
                        let blocked = ((mask_ptr + 8 * w) as *const u64).read();
                        let avail = ready & !blocked;
                        if avail != 0 {
                            found = Some((w << 6) | (avail.leading_zeros() as usize));
                            break;
                        }
                    }
                    let Some(found_idx) = found else {
                        return mask_ptr;
                    };
                    idx = found_idx;
                }
            } else {
                let lo = (dag.add(RANGE_LO_OFF) as *const u16).read();
                let hi = (dag.add(RANGE_HI_OFF) as *const u16).read();
                let start_w = usize::from(lo) >> 6;
                let end_w = usize::from(hi) >> 6;
                if start_w > end_w {
                    return mask_ptr;
                }
                let mut found = None;
                for w in start_w..=end_w {
                    let ready = ((a1 + READY_BITS_OFF + 8 * w) as *const u64).read();
                    let blocked = ((mask_ptr + 8 * w) as *const u64).read();
                    let avail = ready & !blocked;
                    if avail != 0 {
                        found = Some((w << 6) | (avail.leading_zeros() as usize));
                        break;
                    }
                }
                let Some(found_idx) = found else {
                    return mask_ptr;
                };
                idx = found_idx;
            }

            let nodes = (dag.add(NODE_PTRS_OFF) as *const usize).read();
            let node = ((nodes + 8 * idx) as *const usize).read();
            let node_ptr = node as *mut u8;

            let mut prio = dag.add(DEFAULT_PRIO_OFF).read() as i8;
            if prio < 0 {
                prio = node_ptr.add(0xc8).read() as i8;
            }
            node_ptr.add(0x74).write(prio as u8);

            if !a3.is_null()
                && a3.read() == 0
                && i32::from(prio as u8) >= a4
                && i32::from(node_ptr.add(0x73).read()) == a5
            {
                a3.write(node);
            } else {
                let out = a2 as *mut u8;
                let n = (out.add(4) as *const u32).read();
                (out.add(4) as *mut u32).write(n.wrapping_add(1));
                (out.add(8 + 8 * (n as usize)) as *mut usize).write(node + 0x68);
            }

            let edge_matrix = (dag.add(EDGE_MATRIX_OFF) as *const usize).read();
            let edge_row = (edge_matrix + BITPLANE_STRIDE * idx) as *const u8;
            bitplane_increment(dag, edge_row);

            dag.add(DIRTY_OFF).write(1);
            let w = idx >> 6;
            let bit = (!idx as u8) & 63;
            let ready_word_ptr = (a1 + READY_BITS_OFF + 8 * w) as *mut u64;
            let cur = ready_word_ptr.read();
            let bit_mask = 1u64 << bit;
            if (cur & bit_mask) != 0 {
                ready_word_ptr.write(cur & !bit_mask);
                let cnt_ptr = dag.add(READY_COUNT_OFF) as *mut u16;
                cnt_ptr.write(cnt_ptr.read().wrapping_sub(1));
            }

            if node_ptr.add(0xf8).read() == 1 {
                let notify: SysdepNotifyFn = std::mem::transmute(base + SYSDEP_NODE_NOTIFY_RVA);
                notify(a1, node);
            }
            if ((node_ptr.add(0xd8) as *const u32).read() & 6) == 2 {
                dispatch_cold_batch(base, a1, node);
            }
        }
    }
}

#[inline(always)]
fn classify_entity_record(r: &EntityRecord) -> usize {
    // Alive check (`+0x0d31163`): `(byte[0x0c] & 1) != 0 && qword[0x00] != 0`.
    // `byte[0x0c]` is bits 32..39 of `r[1]`.
    if (r[1] & (1u64 << 32)) == 0 || r[0] == 0 {
        return 8;
    }
    // Priority/flag bucket (`+0x0d311d8`): `(byte[0x18] & 4) != 0` -> bucket 7.
    if (r[3] & 4) != 0 {
        return 7;
    }
    // Tag buckets (`+0x0d3126e`): `bextr(qword[0x18], start=30, len=3)`: 0..=5 or 6.
    let tag = ((r[3] >> 30) & 7) as usize;
    if tag < 6 { tag } else { 6 }
}

#[inline]
unsafe fn scatter_and_copy_back_scalar(
    base_arr: *mut EntityRecord,
    n: usize,
    scratch: *mut EntityRecord,
    total_alive: usize,
    offs: &mut [usize; 8],
) {
    // SAFETY: caller guarantees `base_arr` has `n` records and `scratch` has `total_alive`.
    unsafe {
        for i in 0..n {
            let rec = base_arr.add(i).read();
            let b = classify_entity_record(&rec);
            if b < 8 {
                let dst = offs[b];
                offs[b] = dst + 1;
                scratch.add(dst).write(rec);
            }
        }
        std::ptr::copy_nonoverlapping(scratch, base_arr, total_alive);
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn scatter_and_copy_back_avx2(
    base_arr: *mut EntityRecord,
    n: usize,
    scratch: *mut EntityRecord,
    total_alive: usize,
    offs: &mut [usize; 8],
) {
    use core::arch::x86_64::{_mm256_loadu_si256, _mm256_storeu_si256};
    // SAFETY: caller guarantees `base_arr` has `n` records and `scratch` has `total_alive`.
    unsafe {
        for i in 0..n {
            let src = base_arr.add(i);
            let rec = &*src;
            let b = classify_entity_record(rec);
            if b < 8 {
                let dst = offs[b];
                offs[b] = dst + 1;
                let v = _mm256_loadu_si256(src.cast());
                _mm256_storeu_si256(scratch.add(dst).cast(), v);
            }
        }
        for i in 0..total_alive {
            let v = _mm256_loadu_si256(scratch.add(i).cast());
            _mm256_storeu_si256(base_arr.add(i).cast(), v);
        }
    }
}

/// Partitions `base_arr..orig_end` into 8 contiguous buckets (`[0..=5]`,
/// `[6]`, `[7]`), discards dead records, writes the 8 `[start, end)` pointer
/// pairs to `buckets`, and returns `alive_end`.
unsafe fn partition_entity_records(
    base_arr: *mut EntityRecord,
    orig_end: *mut EntityRecord,
    buckets: *mut [*mut EntityRecord; 2],
    scratch: &mut Vec<EntityRecord>,
) -> *mut EntityRecord {
    // SAFETY: caller guarantees `[base_arr, orig_end)` and `buckets[0..8]` are valid.
    unsafe {
        if orig_end == base_arr {
            for i in 0..7 {
                buckets.add(i).write([std::ptr::null_mut(), std::ptr::null_mut()]);
            }
            buckets.add(7).write([base_arr, base_arr]);
            return base_arr;
        }

        let n = ((orig_end as usize) - (base_arr as usize)) / std::mem::size_of::<EntityRecord>();
        let mut counts = [0usize; 9];
        for i in 0..n {
            let b = classify_entity_record(&*base_arr.add(i));
            counts[b] += 1;
        }

        let mut offs = [0usize; 8];
        let mut cur = 0usize;
        for i in 0..8 {
            offs[i] = cur;
            let start = base_arr.add(cur);
            cur += counts[i];
            let end = base_arr.add(cur);
            buckets.add(i).write([start, end]);
        }
        let total_alive = cur;

        if total_alive > 0 {
            if scratch.capacity() < total_alive {
                scratch.reserve(total_alive - scratch.len());
            }
            let scratch_ptr = scratch.as_mut_ptr();
            #[cfg(target_arch = "x86_64")]
            {
                if std::arch::is_x86_feature_detected!("avx2") {
                    scatter_and_copy_back_avx2(base_arr, n, scratch_ptr, total_alive, &mut offs);
                    return base_arr.add(total_alive);
                }
            }
            scatter_and_copy_back_scalar(base_arr, n, scratch_ptr, total_alive, &mut offs);
        }

        base_arr.add(total_alive)
    }
}

/// Replacement for `ENTITY_BucketPartition` (`+0x0d31110`): single-pass
/// counting + scatter 8-bucket partition replacing 8 sequential two-pointer
/// `std::partition` scans.
pub extern "win64" fn recomp_entity_bucket_partition() -> usize {
    let base = IMAGE_BASE.load(Relaxed);
    // SAFETY: global RVAs verified instruction-by-instruction against `+0x0d31110`.
    unsafe {
        let end_atomic = &*((base + ENTITY_END_PTR_RVA) as *const AtomicIsize);
        let orig_end = end_atomic.load(Relaxed) as *mut EntityRecord;
        let base_arr = (base + ENTITY_BASE_ARR_RVA) as *mut EntityRecord;
        let buckets = (base + ENTITY_BUCKETS_RVA) as *mut [*mut EntityRecord; 2];

        if orig_end == base_arr {
            for i in 0..7 {
                buckets.add(i).write([std::ptr::null_mut(), std::ptr::null_mut()]);
            }
            buckets.add(7).write([base_arr, base_arr]);
            return base_arr as usize;
        }

        let alive_end = ENTITY_SCRATCH.with(|cell| {
            let mut scratch = cell.borrow_mut();
            partition_entity_records(base_arr, orig_end, buckets, &mut scratch)
        });
        let delta = (alive_end as isize).wrapping_sub(orig_end as isize);
        end_atomic.fetch_add(delta, AcqRel);
        orig_end as usize
    }
}

fn env_enabled(name: &str) -> bool {
    match std::env::var(name).ok().as_deref().map(str::trim) {
        Some(v) if matches!(v.to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no") => false,
        _ => true,
    }
}

#[cfg(windows)]
pub(crate) unsafe fn apply(base: usize, size: usize, pool: &mut super::DetourPool) -> usize {
    IMAGE_BASE.store(base, Relaxed);

    let enable_bitplanes = env_enabled("LARP_RECOMP_SYSDEP_BITPLANES");
    let enable_partition = env_enabled("LARP_RECOMP_ENTITY_PARTITION");

    let mut targets = Vec::with_capacity(4);
    targets.push(FunctionTarget {
        name: "JOB_AllocDependencySlotRing",
        offset: ALLOC_DEPENDENCY_SLOT_RING_RVA,
        prologue: ALLOC_DEPENDENCY_SLOT_RING_PROLOGUE,
        replacement: recomp_alloc_dependency_slot_ring as *const () as usize,
    });
    targets.push(FunctionTarget {
        name: "JOB_EnqueueLockFreeNode16",
        offset: ENQUEUE_LOCK_FREE_NODE16_RVA,
        prologue: ENQUEUE_LOCK_FREE_NODE16_PROLOGUE,
        replacement: recomp_enqueue_lock_free_node16 as *const () as usize,
    });
    if enable_bitplanes {
        targets.push(FunctionTarget {
            name: "SYSDEP_BitPlaneDispatch",
            offset: SYSDEP_BITPLANE_DISPATCH_RVA,
            prologue: SYSDEP_BITPLANE_DISPATCH_PROLOGUE,
            replacement: recomp_sysdep_bitplane_dispatch as *const () as usize,
        });
    } else {
        tracing::info!("surgical recomp [jobs]: SYSDEP_BitPlaneDispatch disabled by LARP_RECOMP_SYSDEP_BITPLANES=0");
    }
    if enable_partition {
        targets.push(FunctionTarget {
            name: "ENTITY_BucketPartition",
            offset: ENTITY_BUCKET_PARTITION_RVA,
            prologue: ENTITY_BUCKET_PARTITION_PROLOGUE,
            replacement: recomp_entity_bucket_partition as *const () as usize,
        });
    } else {
        tracing::info!("surgical recomp [jobs]: ENTITY_BucketPartition disabled by LARP_RECOMP_ENTITY_PARTITION=0");
    }

    let mut replaced = 0usize;
    for t in &targets {
        let status = unsafe { super::install_detour(base, size, pool, t) };
        match status {
            RecompStatus::Done => {
                replaced += 1;
                tracing::info!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    "surgical recomp [jobs]: replaced"
                );
            }
            RecompStatus::Differs => {
                tracing::warn!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    "surgical recomp [jobs]: prologue differs, skipped"
                );
            }
            RecompStatus::Failed(why) => {
                tracing::warn!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    why,
                    "surgical recomp [jobs]: detour install failed"
                );
            }
        }
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_ring_cursor_matches_modulo_across_wraparound() {
        for cap in [1u32, 7, 16, 255, 1024, 4096] {
            let cursor = AtomicU16::new(0);
            for step in 1..=(cap * 2 + 3) {
                let got = advance_ring_cursor(&cursor, cap);
                assert_eq!(u32::from(got), step % cap, "cap={cap} step={step}");
            }
        }
    }

    fn ref_bitplane_increment_scalar(dag: &mut [u8], edge_row: &[u8]) {
        assert_eq!(edge_row.len(), BITPLANE_STRIDE);
        let planes = [
            PLANE0_OFF, PLANE1_OFF, PLANE2_OFF, PLANE3_OFF, PLANE4_OFF, PLANE5_OFF, PLANE6_OFF,
        ];
        for off in 0..BITPLANE_STRIDE {
            let mut carry = edge_row[off];
            let mut or_acc = 0u8;
            for &poff in &planes {
                let p = dag[poff + off];
                let s = p ^ carry;
                carry &= p;
                dag[poff + off] = s;
                or_acc |= s;
            }
            dag[SUMMARY_OFF + off] = or_acc;
        }
    }

    fn ref_bitplane_merge(dag: &mut [u8]) {
        for off in 0..BITPLANE_STRIDE {
            dag[MERGED_OFF + off] = dag[SUMMARY_OFF + off] | dag[EXTRA_OFF + off];
        }
    }

    #[test]
    fn bitplane_avx2_and_scalar_match_reference() {
        const DAG_LEN: usize = 0x1c00;
        let mut ref_dag = vec![0u8; DAG_LEN];
        let mut scalar_dag = vec![0u8; DAG_LEN];
        let mut avx2_dag = vec![0u8; DAG_LEN];

        // Fill `EXTRA_OFF` with deterministic pattern to test merge as well.
        for i in 0..BITPLANE_STRIDE {
            let v = ((i * 73 + 19) & 0xff) as u8;
            ref_dag[EXTRA_OFF + i] = v;
            scalar_dag[EXTRA_OFF + i] = v;
            avx2_dag[EXTRA_OFF + i] = v;
        }

        // Case 1: all-zero edge row.
        let zero_row = [0u8; BITPLANE_STRIDE];
        ref_bitplane_increment_scalar(&mut ref_dag, &zero_row);
        unsafe {
            bitplane_increment_scalar(scalar_dag.as_mut_ptr(), zero_row.as_ptr());
            #[cfg(target_arch = "x86_64")]
            if std::arch::is_x86_feature_detected!("avx2") {
                bitplane_increment_avx2(avx2_dag.as_mut_ptr(), zero_row.as_ptr());
            }
        }
        assert_eq!(scalar_dag, ref_dag);
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            assert_eq!(avx2_dag, ref_dag);
        }

        // Case 2: sparse edge row (single bits set across 32B boundaries).
        let mut sparse_row = [0u8; BITPLANE_STRIDE];
        for idx in [0usize, 7, 31, 32, 63, 255, 511, 512, 543] {
            sparse_row[idx] = 0x81;
        }
        ref_bitplane_increment_scalar(&mut ref_dag, &sparse_row);
        unsafe {
            bitplane_increment_scalar(scalar_dag.as_mut_ptr(), sparse_row.as_ptr());
            #[cfg(target_arch = "x86_64")]
            if std::arch::is_x86_feature_detected!("avx2") {
                bitplane_increment_avx2(avx2_dag.as_mut_ptr(), sparse_row.as_ptr());
            }
        }
        assert_eq!(scalar_dag, ref_dag);
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            assert_eq!(avx2_dag, ref_dag);
        }

        // Case 3: dense all-1s repeated 130 times to force full 7-plane carry
        // propagation (`0x7f -> 0x00` wrap) and summary transitions.
        let dense_row = [0xffu8; BITPLANE_STRIDE];
        for iter in 0..130 {
            ref_bitplane_increment_scalar(&mut ref_dag, &dense_row);
            unsafe {
                bitplane_increment_scalar(scalar_dag.as_mut_ptr(), dense_row.as_ptr());
                #[cfg(target_arch = "x86_64")]
                if std::arch::is_x86_feature_detected!("avx2") {
                    bitplane_increment_avx2(avx2_dag.as_mut_ptr(), dense_row.as_ptr());
                }
            }
            assert_eq!(scalar_dag, ref_dag, "scalar mismatch on iter {iter}");
            #[cfg(target_arch = "x86_64")]
            if std::arch::is_x86_feature_detected!("avx2") {
                assert_eq!(avx2_dag, ref_dag, "avx2 mismatch on iter {iter}");
            }
        }

        // Byte 1 received 130 all-1s increments starting from 0: 130 % 128 = 2 (plane1 = 0xff, others = 0x00).
        assert_eq!(scalar_dag[PLANE0_OFF + 1], 0x00);
        assert_eq!(scalar_dag[PLANE1_OFF + 1], 0xff);
        assert_eq!(scalar_dag[PLANE2_OFF + 1], 0x00);
        assert_eq!(scalar_dag[PLANE6_OFF + 1], 0x00);
        assert_eq!(scalar_dag[SUMMARY_OFF + 1], 0xff);

        // Case 4: merge summary | extra -> merged.
        ref_bitplane_merge(&mut ref_dag);
        unsafe {
            bitplane_merge_scalar(scalar_dag.as_mut_ptr());
            #[cfg(target_arch = "x86_64")]
            if std::arch::is_x86_feature_detected!("avx2") {
                bitplane_merge_avx2(avx2_dag.as_mut_ptr());
            }
        }
        assert_eq!(scalar_dag, ref_dag);
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            assert_eq!(avx2_dag, ref_dag);
        }
    }

    fn ref_partition_8pass(records: &mut [EntityRecord]) -> (usize, [(usize, usize); 8]) {
        if records.is_empty() {
            return (0, [(0, 0); 8]);
        }
        let two_ptr_partition = |slice: &mut [EntityRecord], pred: &dyn Fn(&EntityRecord) -> bool| -> usize {
            let mut l = 0usize;
            let mut r = slice.len();
            while l < r {
                while l < r && pred(&slice[l]) {
                    l += 1;
                }
                while l < r && !pred(&slice[r - 1]) {
                    r -= 1;
                }
                if l < r {
                    slice.swap(l, r - 1);
                    l += 1;
                    r -= 1;
                }
            }
            l
        };

        let alive_end = two_ptr_partition(records, &|rec| {
            ((rec[1] >> 32) as u8 & 1) != 0 && rec[0] != 0
        });
        let flag4_start = two_ptr_partition(&mut records[..alive_end], &|rec| (rec[3] & 4) == 0);
        let mut ranges = [(0usize, 0usize); 8];
        ranges[7] = (flag4_start, alive_end);

        let mut cur = 0usize;
        for tag in 0..6u64 {
            let split = cur + two_ptr_partition(&mut records[cur..flag4_start], &|rec| ((rec[3] >> 30) & 7) == tag);
            ranges[tag as usize] = (cur, split);
            cur = split;
        }
        ranges[6] = (cur, flag4_start);
        (alive_end, ranges)
    }

    fn make_record(id: u64, alive_ptr: u64, alive_flag: u8, flag4: bool, tag: u64) -> EntityRecord {
        let mut r3 = (tag & 7) << 30;
        if flag4 {
            r3 |= 4;
        }
        // Mix extra bits into r[2] and unused bits of r[3] to verify full 32B payload preservation.
        let r3_noise = (id << 3) & 0x3fff_fff8;
        [alive_ptr, u64::from(alive_flag) << 32 | id, id.wrapping_mul(0x9e37_79b9_7f4a_7c15), r3 | r3_noise]
    }

    fn assert_partition_matches_ref(input: &[EntityRecord], label: &str) {
        let mut ref_buf = input.to_vec();
        let (ref_alive, ref_ranges) = ref_partition_8pass(&mut ref_buf);

        let mut got_buf = input.to_vec();
        let base_ptr = got_buf.as_mut_ptr();
        let orig_end = unsafe { base_ptr.add(got_buf.len()) };
        let mut buckets: [[*mut EntityRecord; 2]; 8] = [[std::ptr::null_mut(); 2]; 8];
        let mut scratch = Vec::new();

        let alive_end = unsafe {
            partition_entity_records(base_ptr, orig_end, buckets.as_mut_ptr(), &mut scratch)
        };
        let got_alive = unsafe { alive_end.offset_from(base_ptr) as usize };
        assert_eq!(got_alive, ref_alive, "{label}: alive_end mismatch");

        // Verify delta matches `alive_end - orig_end`.
        let delta = (alive_end as isize).wrapping_sub(orig_end as isize);
        let expected_delta =
            -((input.len() - ref_alive) as isize) * (std::mem::size_of::<EntityRecord>() as isize);
        assert_eq!(delta, expected_delta, "{label}: atomic end-ptr delta mismatch");

        if input.is_empty() {
            for b in 0..7 {
                assert!(buckets[b][0].is_null() && buckets[b][1].is_null(), "{label}: empty bucket {b} must be null");
            }
            assert_eq!(buckets[7], [base_ptr, base_ptr], "{label}: empty bucket 7");
            return;
        }

        for b in 0..8 {
            let s = unsafe { buckets[b][0].offset_from(base_ptr) as usize };
            let e = unsafe { buckets[b][1].offset_from(base_ptr) as usize };
            assert_eq!((s, e), ref_ranges[b], "{label}: bucket {b} range mismatch");

            let mut got_set = got_buf[s..e].to_vec();
            let mut ref_set = ref_buf[s..e].to_vec();
            got_set.sort_unstable();
            ref_set.sort_unstable();
            assert_eq!(got_set, ref_set, "{label}: bucket {b} multiset mismatch");
            for rec in &got_buf[s..e] {
                assert_eq!(classify_entity_record(rec), b, "{label}: wrong bucket {b}");
            }
        }
    }

    #[test]
    fn entity_partition_matches_8pass_reference() {
        // Empty.
        assert_partition_matches_ref(&[], "empty");

        // All dead (both null ptr and cleared alive bit).
        let all_dead: Vec<EntityRecord> = (0..64)
            .map(|i| {
                if i % 2 == 0 {
                    make_record(i, 0, 1, i % 3 == 0, i % 8)
                } else {
                    make_record(i, 0x1000 + i, 0, i % 5 == 0, i % 8)
                }
            })
            .collect();
        assert_partition_matches_ref(&all_dead, "all_dead");

        // All alive across all 8 buckets.
        let all_alive: Vec<EntityRecord> = (0..128)
            .map(|i| make_record(i, 0x2000 + i, 0xff, i % 9 == 0, i % 8))
            .collect();
        assert_partition_matches_ref(&all_alive, "all_alive");

        // Mixed deterministic pseudo-random 1,000 records spanning dead + buckets 0..=7.
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mixed: Vec<EntityRecord> = (0..1000)
            .map(|i| {
                let r = next();
                let alive_ptr = if r & 7 == 0 { 0 } else { 0x10000 + i };
                let alive_flag = if (r >> 3) & 3 == 0 { 0 } else { ((r >> 5) & 0xfe | 1) as u8 };
                let flag4 = (r >> 13) & 7 == 0;
                let tag = (r >> 16) & 7;
                make_record(i, alive_ptr, alive_flag, flag4, tag)
            })
            .collect();
        assert_partition_matches_ref(&mixed, "mixed_1000");
    }
}
