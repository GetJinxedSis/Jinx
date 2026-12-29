//! Clean-room Rust surgical recompilation of `RENDER_SubmitSubresourceBarriers`
//! (`game_scarlett_master.exe` 1.0.2.1, `+0x4e3b090`, Render Master thread).
//!
//! Eliminates:
//! - Two out-of-line calls per subresource (`sub_144E3B3F0` bitfield unpack +
//!   `sub_144DA9B70` subresource range encode with 4 integer `div/mod` ops).
//! - The duplicated unreachable second loop present in retail (`0x144e3b2e7`).
//!
//! Completely separate from `render.rs` (stays safe under 8 subrender workers).

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[cfg(windows)]
use super::{FunctionTarget, RecompStatus};

/// Image RVA of `RENDER_SubmitSubresourceBarriers` (`0x144e3b090 - 0x140000000`).
pub const RENDER_SUBMIT_SUBRESOURCE_BARRIERS_RVA: usize = 0x4e3_b090;

// Byte-verified globals & callees from `game_scarlett_master.exe` 1.0.2.1.
const CTX_PTR_RVA: usize = 0x75d_efe8; // qword ptr [0x1475DEFE8]
const FLAG_SINGLE_RVA: usize = 0x75d_eff0; // byte ptr [0x1475DEFF0]
const TEX_TBL_PTR_RVA: usize = 0xa94_3ac0; // qword ptr [0x14A943AC0]
const SUBMIT_BARRIER_FN_RVA: usize = 0x4db_d6c0; // sub_144DBD6C0
const FLUSH_BARRIERS_FN_RVA: usize = 0x003_6bc0; // sub_140036BC0

/// Verified 24-byte prologue of `RENDER_SubmitSubresourceBarriers` (`+0x4e3b090`).
#[cfg(any(windows, test))]
pub(crate) const RENDER_SUBMIT_SUBRESOURCE_BARRIERS_PROLOGUE: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
    0x48, 0x83, 0xec, 0x78, 0x48, 0x8b, 0x79, 0x08, 0x48, 0x89, 0xcb, 0x48,
];

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);

/// Records the loaded title image base for barrier dispatch callbacks.
pub fn init_base(base: usize) {
    IMAGE_BASE.store(base, Relaxed);
}

/// Bit 4 (`0x10`) encodes 2 planes for depth-stencil formats `0x14` (20) and `0x76` (118),
/// matching both `sub_144DBE210` and `sub_144DA9B70` after their `xor 0x10`.
#[inline(always)]
pub(crate) const fn format_plane_bit(fmt: u8) -> u16 {
    if fmt == 0x14 || fmt == 0x76 {
        0x10
    } else {
        0x00
    }
}

/// Inlined `sub_144DBE210` for the all-subresources sentinel `[0xFFFF, 0xFFFF, 0xFFFF]`.
#[inline(always)]
pub(crate) const fn decode_range_all(v1_3c: u16, v1_3e: u8, v1_3f: u8, v1_42: u8) -> [u16; 3] {
    let planes_bit = format_plane_bit(v1_3f);
    let mips = v1_42 as u16;
    let slices = if v1_3e == 3 { 1u16 } else { v1_3c };
    [
        0,
        (slices << 5) | (mips & 0xF) | planes_bit,
        (mips << 12) | (slices & 0xFFF),
    ]
}

/// Inlined `sub_144DA9B70` with a division-free fast path when
/// `slice < slices_per_plane && mip < mips_per_slice` (always true inside the
/// barrier loop's primary plane), falling back to exact integer division otherwise.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(crate) const fn encode_single_subresource(
    v1_3c: u16,
    v1_3e: u8,
    v1_3f: u8,
    v1_42: u8,
    sub_idx: u32,
    slice: u32,
    mip: u32,
    mips_per_slice: u32,
    slices_per_plane: u32,
) -> [u16; 3] {
    let _ = (v1_3c, v1_3e, v1_3f, v1_42);
    let (plane, s, m) = if slice < slices_per_plane && mip < mips_per_slice {
        (0u32, slice, mip)
    } else {
        let plane_stride = slices_per_plane.wrapping_mul(mips_per_slice);
        let plane = sub_idx / plane_stride;
        let rem = sub_idx % plane_stride;
        let s = rem / mips_per_slice;
        let m = rem % mips_per_slice;
        (plane, s, m)
    };
    let w0 = (((plane << 4) & 0x10) | (s << 5) | (m & 0xF)) as u16;
    // Byte-verified at `0x144da9bf0`: for `sub_idx != -1`, retail overwrites
    // `ax = 0x10` before `(0x21 | (ax & 0x10)) ^ 0x10`, so single-subresource
    // barriers ALWAYS encode 1 plane (`w1 = 0x21`), even for depth-stencil formats.
    let w1 = 0x21u16;
    let w2 = ((mips_per_slice << 12) | (slices_per_plane & 0xFFF)) as u16;
    [w0, w1, w2]
}

/// Inlined `sub_144E3B3F0` 10-bit packed state + flag unpacker:
/// - `bit_off = idx * 10`
/// - `byte_idx = (bit_off + 0x89) >> 3`
/// - `q_off = byte_idx - 7`
/// - `q = read_unaligned::<u64>(a1 + q_off)`
/// - `shift = (bit_off - q_off * 8) & 63`
/// - `state = (q >> shift) & 0x1FF`
/// - `flag = (q >> ((shift + 0x89) & 63)) & 1` (`0x89 mod 64 == 9`).
#[inline(always)]
pub(crate) unsafe fn unpack_10bit(a1: usize, idx: u32) -> (u16, u8) {
    let bit_off = idx.wrapping_mul(10) as usize;
    let q_off = ((bit_off + 0x89) >> 3) - 7;
    let q = unsafe { ((a1 + q_off) as *const u64).read_unaligned() };
    let shift = bit_off.wrapping_sub(q_off << 3) & 63;
    let state = ((q >> shift) & 0x1FF) as u16;
    let flag = ((q >> ((shift + 9) & 63)) & 1) as u8;
    (state, flag)
}

type SubmitBarrierFn = extern "win64" fn(usize, u8, usize, *const [u16; 3], u16, u8) -> u8;
type FlushBarriersFn = extern "win64" fn(usize);

#[inline(always)]
unsafe fn dispatch_barrier(
    v3: usize,
    flag_single_ptr: *const u8,
    flag_bit: u8,
    v1: usize,
    range: &[u16; 3],
    state: u16,
    submit_fn: SubmitBarrierFn,
    open_list_fn: FlushBarriersFn,
) {
    let bit = flag_bit & 1;
    // Retail re-reads `byte ptr [0x1475DEFF0]` on EVERY subresource (`0x144e3b1f6`):
    // `sub_140036BC0` lazily opens the barrier command list and sets this byte to `1`.
    // Caching it before the loop caused subsequent subresources to re-call `sub_140036BC0`
    // and wipe/re-open the command list mid-texture, breaking multi-slice lighting & mip barriers.
    if unsafe { flag_single_ptr.read_volatile() } == 1 {
        let _ = submit_fn(v3, bit, v1, range, state, 0);
    } else if submit_fn(v3, bit, v1, range, state, 1) != 0 {
        open_list_fn(v3);
        let _ = submit_fn(v3, bit, v1, range, state, 0);
    }
}

/// Win64 ABI replacement for `RENDER_SubmitSubresourceBarriers` (`sub_144E3B090`, `+0x4e3b090`).
pub extern "win64" fn recomp_render_submit_subresource_barriers(a1: usize) {
    let base = IMAGE_BASE.load(Relaxed);
    if base == 0 {
        return;
    }

    unsafe {
        let v1 = *((a1 + 8) as *const usize);
        let tex_tbl = *((base + TEX_TBL_PTR_RVA) as *const usize);
        let v3 = *((base + CTX_PTR_RVA) as *const usize);
        let flag_single_ptr = (base + FLAG_SINGLE_RVA) as *const u8;
        let submit_fn: SubmitBarrierFn = std::mem::transmute(base + SUBMIT_BARRIER_FN_RVA);
        let flush_fn: FlushBarriersFn = std::mem::transmute(base + FLUSH_BARRIERS_FN_RVA);

        let tbl_idx = *((v1 + 0x12) as *const u16) as usize;
        let tex_entry = *((tex_tbl as *const usize).wrapping_add(tbl_idx.wrapping_sub(1)));

        if *((tex_entry + 0x80) as *const u16) == 1 {
            let (state, flag_bit) = unpack_10bit(a1, 0);
            let all_range = [0xFFFFu16, 0xFFFFu16, 0xFFFFu16];
            dispatch_barrier(v3, flag_single_ptr, flag_bit, v1, &all_range, state, submit_fn, flush_fn);
            return;
        }

        let v1_3c = *((v1 + 0x3C) as *const u16);
        let v1_3e = *((v1 + 0x3E) as *const u8);
        let v1_3f = *((v1 + 0x3F) as *const u8);
        let v1_42 = *((v1 + 0x42) as *const u8);

        let range = decode_range_all(v1_3c, v1_3e, v1_3f, v1_42);
        let mip_count = (range[1] & 0xF) as u32;
        if range[1] < 0x20 || mip_count == 0 {
            return;
        }

        let mips_per_slice = (range[2] >> 12) as u32;
        let slice_start = (range[0] >> 5) as u32;
        let slice_end = slice_start + (range[1] >> 5) as u32;
        let mip_start = (range[0] & 0xF) as u32;
        let mip_end = mip_start + mip_count;
        let slices_per_plane = if v1_3e == 3 { 1u32 } else { v1_3c as u32 };

        for slice in slice_start..slice_end {
            let row_base = slice.wrapping_mul(mips_per_slice);
            for mip in mip_start..mip_end {
                let sub_idx = row_base.wrapping_add(mip);
                let (state, flag_bit) = unpack_10bit(a1, sub_idx);
                if state == 0 {
                    continue;
                }
                let sub_range = encode_single_subresource(
                    v1_3c,
                    v1_3e,
                    v1_3f,
                    v1_42,
                    sub_idx,
                    slice,
                    mip,
                    mips_per_slice,
                    slices_per_plane,
                );
                dispatch_barrier(v3, flag_single_ptr, flag_bit, v1, &sub_range, state, submit_fn, flush_fn);
            }
        }
    }
}

#[cfg(windows)]
pub(crate) unsafe fn apply(base: usize, size: usize, pool: &mut super::DetourPool) -> usize {
    init_base(base);

    let target = FunctionTarget {
        name: "RENDER_SubmitSubresourceBarriers",
        offset: RENDER_SUBMIT_SUBRESOURCE_BARRIERS_RVA,
        prologue: RENDER_SUBMIT_SUBRESOURCE_BARRIERS_PROLOGUE,
        replacement: recomp_render_submit_subresource_barriers as *const () as usize,
    };

    let status = unsafe { super::install_detour(base, size, pool, &target) };
    match status {
        RecompStatus::Done => {
            tracing::info!(
                func = target.name,
                offset = format_args!("{:#x}", target.offset),
                "surgical recomp [render_barriers]: replaced"
            );
            1
        }
        RecompStatus::Differs => {
            tracing::warn!(
                func = target.name,
                offset = format_args!("{:#x}", target.offset),
                "surgical recomp [render_barriers]: prologue differs, skipped"
            );
            0
        }
        RecompStatus::Failed(why) => {
            tracing::warn!(
                func = target.name,
                offset = format_args!("{:#x}", target.offset),
                why,
                "surgical recomp [render_barriers]: detour install failed"
            );
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exact instruction-by-instruction model of `sub_144DA9B70`.
    fn ref_da9b70(v1_3c: u16, v1_3e: u8, v1_3f: u8, v1_42: u8, sub_idx: u32) -> [u16; 3] {
        let r9 = if v1_3e == 3 { 1u32 } else { v1_3c as u32 };
        let r10 = v1_3f;
        let ax: u16 = if r10 == 0x37 || r10 == 0x14 || r10 == 0x28 || r10 == 0x76 {
            if r10 == 0x14 || r10 == 0x76 {
                0x20
            } else {
                0x10
            }
        } else {
            0x10
        };
        let mips = v1_42 as u32;
        let plane_stride = r9 * mips;
        let r8 = sub_idx / plane_stride;
        let rem = sub_idx % plane_stride;
        let s = rem / mips;
        let m = rem % mips;
        let w0 = (((r8 << 4) & 0x10) | ((s << 5) | (m & 0xF))) as u16;
        // At 0x144da9bf0, the `a3 != -1` branch sets `ax = 0x10` before `^ 0x10`.
        let _ = ax;
        let w1 = ((1u32 << 5) | 1u32 | 0x10u32) ^ 0x10;
        let w2 = (mips << 12) | (r9 & 0xFFF);
        [w0, w1 as u16, w2 as u16]
    }

    #[test]
    fn unpack_10bit_roundtrips_indices_0_to_128() {
        let mut buf = vec![0u8; 256];
        // Pack 128 10-bit entries starting at bit offset 128 (byte 16).
        for idx in 0u32..128 {
            let state = ((idx * 17 + 5) & 0x1FF) as u16;
            let flag = (idx & 1) as u8;
            let packed = (state as u16) | ((flag as u16) << 9);
            let start_bit = 128 + idx as usize * 10;
            for b in 0..10 {
                let bit_pos = start_bit + b;
                if (packed >> b) & 1 != 0 {
                    buf[bit_pos >> 3] |= 1 << (bit_pos & 7);
                }
            }
        }
        let base = buf.as_ptr() as usize;
        for idx in 0u32..128 {
            let exp_state = ((idx * 17 + 5) & 0x1FF) as u16;
            let exp_flag = (idx & 1) as u8;
            let (got_state, got_flag) = unsafe { unpack_10bit(base, idx) };
            assert_eq!(got_state, exp_state, "idx={idx} state");
            assert_eq!(got_flag, exp_flag, "idx={idx} flag");
        }
    }

    #[test]
    fn decode_range_all_matches_formats_and_dimensions() {
        for &fmt in &[20u8, 40, 55, 118, 28] {
            let exp_plane = if fmt == 20 || fmt == 118 { 0x10 } else { 0x00 };
            // 2D array: 6 slices, 10 mips
            let r2d = decode_range_all(6, 2, fmt, 10);
            assert_eq!(r2d, [0, (6 << 5) | 10 | exp_plane, (10 << 12) | 6], "fmt={fmt} 2D");
            // 3D texture: ignores v1_3c, forces slices = 1
            let r3d = decode_range_all(64, 3, fmt, 7);
            assert_eq!(r3d, [0, (1 << 5) | 7 | exp_plane, (7 << 12) | 1], "fmt={fmt} 3D");
        }
    }

    #[test]
    fn encode_single_subresource_matches_ref_fast_and_modulo() {
        for &fmt in &[20u8, 40, 55, 118, 28] {
            for &dim in &[2u8, 3u8] {
                let slices_raw = 6u16;
                let mips_raw = 10u8;
                let slices_per_plane = if dim == 3 { 1u32 } else { slices_raw as u32 };
                let mips_per_slice = mips_raw as u32;
                let plane_stride = slices_per_plane * mips_per_slice;
                // Cover plane 0 (fast path) and plane 1 (modulo fallback).
                for plane in 0u32..2 {
                    for slice in 0..slices_per_plane {
                        for mip in 0..mips_per_slice {
                            let sub_idx = plane * plane_stride + slice * mips_per_slice + mip;
                            let pass_slice = if plane == 0 { slice } else { slice + slices_per_plane };
                            let got = encode_single_subresource(
                                slices_raw,
                                dim,
                                fmt,
                                mips_raw,
                                sub_idx,
                                pass_slice,
                                mip,
                                mips_per_slice,
                                slices_per_plane,
                            );
                            let exp = ref_da9b70(slices_raw, dim, fmt, mips_raw, sub_idx);
                            assert_eq!(
                                got, exp,
                                "fmt={fmt} dim={dim} plane={plane} slice={slice} mip={mip}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn dispatch_barrier_rereads_flag_single_after_lazy_list_open() {
        use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::SeqCst};
        static FLAG: AtomicU8 = AtomicU8::new(0);
        static OPENS: AtomicUsize = AtomicUsize::new(0);
        static SUBMITS_REAL: AtomicUsize = AtomicUsize::new(0);
        static SUBMITS_PROBE: AtomicUsize = AtomicUsize::new(0);

        extern "win64" fn mock_submit(
            _v3: usize,
            _bit: u8,
            _v1: usize,
            _range: *const [u16; 3],
            _state: u16,
            probe: u8,
        ) -> u8 {
            if probe != 0 {
                SUBMITS_PROBE.fetch_add(1, SeqCst);
                1
            } else {
                SUBMITS_REAL.fetch_add(1, SeqCst);
                0
            }
        }
        extern "win64" fn mock_open(_v3: usize) {
            OPENS.fetch_add(1, SeqCst);
            FLAG.store(1, SeqCst);
        }

        FLAG.store(0, SeqCst);
        OPENS.store(0, SeqCst);
        SUBMITS_REAL.store(0, SeqCst);
        SUBMITS_PROBE.store(0, SeqCst);

        let range = [0u16, 0x21, 0x1001];
        let flag_ptr = (&FLAG as *const AtomicU8).cast::<u8>();
        for i in 0..16u16 {
            unsafe {
                dispatch_barrier(0x1234, flag_ptr, 0, 0x5678, &range, i + 1, mock_submit, mock_open);
            }
        }
        assert_eq!(OPENS.load(SeqCst), 1, "lazy list open must run at most once across subresources");
        assert_eq!(SUBMITS_PROBE.load(SeqCst), 1);
        assert_eq!(SUBMITS_REAL.load(SeqCst), 16);
    }
}
