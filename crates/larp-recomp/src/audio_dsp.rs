//! Clean-room Rust AVX2+FMA surgical recompilation of the audio mixer's
//! hottest DSP kernels (`game_scarlett_master.exe` 1.0.2.1, thread `T7988`
//! `prio=24`):
//!
//! - `AUDIO_Biquad4WideAvx2` (`+0x4dcd7d0`, 2,031 B — #1 hottest self in the
//!   entire binary at `1.22%` of total process cycles): the retail binary
//!   computes a 4×8 block-biquad matrix in `ymm` registers and then calls an
//!   out-of-line lane extractor (`+0x4dcdfc0`) 32 times with 32 `vzeroupper`s
//!   and 32 stack round-trips just to transpose 4×8 floats. Replaced here with
//!   the exact matrix build + an 8-instruction in-register AVX2 4×8 transpose
//!   + the exact 64-iteration FMA loop (0 calls, 0 `vzeroupper` stalls, 0-ULP
//!   bit-for-bit identical output).
//! - `AUDIO_BiquadCascade2Tdf2` (`+0x4dccdd0`, 244 B — #2 hottest self in the
//!   entire binary at `1.12%` of total process cycles): runs two identical
//!   cascaded Transposed Direct Form II biquads scalar across 256 samples.
//!   Replaced here with a pipelined 4-wide AVX2+FMA lookahead block-biquad
//!   (processing 4 samples/step across 64 iterations with stage 1 and stage 2
//!   interleaved in parallel, with `f64` matrix precompute and automatic
//!   scalar fallback for extreme/non-finite coefficients).

//! - `AUDIO_MixSubmixBusLoop` (`+0x4dcc8f0`): inlines voice-descriptor and
//!   bus lookups (`+0x4dccb20`, `+0x4dccaf0`), flips the 128-byte gain block
//!   in 4 AVX2 register ops with `prefetcht0` on the next entry, and calls
//!   guest `+0x4dccb50` / `+0x4dccc10`.
//! - `AUDIO_FloatToPcm16Submit` (`+0x4e64b10`): 16-wide AVX2 float-to-PCM16
//!   conversion with exact retail rounding/saturation and compact tail handling.

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[cfg(windows)]
use super::{FunctionTarget, RecompStatus};

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);

/// Records the loaded title image base for audio DSP helpers that call back
/// into title globals or cold sub-routines.
pub fn init_base(base: usize) {
    IMAGE_BASE.store(base, Relaxed);
}

/// Image RVA of `AUDIO_Biquad4WideAvx2` (`0x144dcd7d0 - 0x140000000`).
pub const AUDIO_BIQUAD_4WIDE_RVA: usize = 0x4dc_d7d0;
/// Image RVA of `AUDIO_BiquadCascade2Tdf2` (`0x144dccdd0 - 0x140000000`).
pub const AUDIO_BIQUAD_CASCADE2_RVA: usize = 0x4dc_cdd0;
/// Image RVA of `AUDIO_MixSubmixBusLoop` (`0x144dcc8f0 - 0x140000000`).
pub const AUDIO_MIX_SUBMIX_BUS_LOOP_RVA: usize = 0x4dc_c8f0;
/// Image RVA of `AUDIO_FloatToPcm16Submit` (`0x144e64b10 - 0x140000000`).
pub const AUDIO_FLOAT_TO_PCM16_SUBMIT_RVA: usize = 0x4e6_4b10;

// Byte-verified RVAs for `AUDIO_MixSubmixBusLoop` (`+0x4dcc8f0`).
const SUBMIX_VOICE_TABLE_RVA: usize = 0x9ac_81c0; // 0x9ab_81c0 + 0x1_0000 in sub_144DCCB20
const SUBMIX_BUS_TABLE_PTR_RVA: usize = 0xa92_4088; // qword ptr in sub_144DCCAF0
const SUBMIX_SILENCE_BUF_RVA: usize = 0x9ae_ad80; // unk_149AEAD80
const SUBMIX_BUS_SPECIAL_FN_RVA: usize = 0x4dc_cb50; // sub_144DCCB50
const SUBMIX_MIX_VOICE_FN_RVA: usize = 0x4dc_cc10; // sub_144DCCC10

// Byte-verified RVAs for `AUDIO_FloatToPcm16Submit` (`+0x4e64b10`).
const PCM_RING_TABLE_RVA: usize = 0x9ae_8960; // lea rdx, qword_149AE8960
const PCM_FLOAT_POOL_PTR_RVA: usize = 0x9ae_98a8; // mov r8, qword ptr [0x149AE98A8]
const PCM_SUBMIT_FN_RVA: usize = 0x4e6_4f00; // sub_144E64F00
const PCM_SET_STATUS_FN_RVA: usize = 0x4ea_a940; // sub_144EAA940
const PCM_RELEASE_SLOT_FN_RVA: usize = 0x4e6_4eb0; // sub_144E64EB0

/// Verified 24-byte prologue of `AUDIO_Biquad4WideAvx2` (`+0x4dcd7d0`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_BIQUAD_4WIDE_PROLOGUE: &[u8] = &[
    0x55, 0x56, 0x57, 0x53, 0x48, 0x81, 0xec, 0xb8, 0x05, 0x00, 0x00, 0x48,
    0x8d, 0xac, 0x24, 0x80, 0x00, 0x00, 0x00, 0xc5, 0x78, 0x29, 0xa5, 0x20,
];

/// Verified 24-byte prologue of `AUDIO_BiquadCascade2Tdf2` (`+0x4dccdd0`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_BIQUAD_CASCADE2_PROLOGUE: &[u8] = &[
    0x48, 0x83, 0xec, 0x68, 0xc5, 0x78, 0x29, 0x5c, 0x24, 0x50, 0xc5, 0x78,
    0x29, 0x54, 0x24, 0x40, 0xc5, 0x78, 0x29, 0x4c, 0x24, 0x30, 0xc5, 0x78,
];

/// Verified 24-byte prologue of `AUDIO_MixSubmixBusLoop` (`+0x4dcc8f0`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_MIX_SUBMIX_BUS_LOOP_PROLOGUE: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
    0x48, 0x81, 0xec, 0xc8, 0x00, 0x00, 0x00, 0x8b, 0x81, 0x34, 0x02, 0x00,
];

/// Verified 24-byte prologue of `AUDIO_FloatToPcm16Submit` (`+0x4e64b10`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_FLOAT_TO_PCM16_SUBMIT_PROLOGUE: &[u8] = &[
    0x55, 0x56, 0x57, 0x48, 0x89, 0xe5, 0x48, 0x89, 0xce, 0x8b, 0x89, 0x58,
    0x5b, 0x00, 0x00, 0x48, 0x8d, 0x15, 0x3a, 0x3e, 0xc8, 0x04, 0x48, 0x63,
];

// ---------------------------------------------------------------------------
// 1. `AUDIO_Biquad4WideAvx2` (`+0x4dcd7d0`) — bit-exact 0-ULP AVX2+FMA replacement.

/// Transposes four 8-float rows `(r0, r1, r2, r3)` into four 8-float column-pair
/// vectors `(c01, c23, c45, c67)` where:
/// - `c01` = `[r0[0], r1[0], r2[0], r3[0],  r0[1], r1[1], r2[1], r3[1]]`
/// - `c23` = `[r0[2], r1[2], r2[2], r3[2],  r0[3], r1[3], r2[3], r3[3]]`
/// - `c45` = `[r0[4], r1[4], r2[4], r3[4],  r0[5], r1[5], r2[5], r3[5]]`
/// - `c67` = `[r0[6], r1[6], r2[6], r3[6],  r0[7], r1[7], r2[7], r3[7]]`
///
/// Replaces all 32 calls to `sub_144DCDFC0` + 32 `vzeroupper`s in `sub_144DCD7D0`
/// with 12 in-register AVX2 shuffle/permute instructions.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn transpose_4x8_to_pairs(
    r0: __m256,
    r1: __m256,
    r2: __m256,
    r3: __m256,
) -> (__m256, __m256, __m256, __m256) {
    // Low 128-bit lane holds cols 0..3; high 128-bit lane holds cols 4..7.
    let t0 = _mm256_unpacklo_ps(r0, r1); // [r0[0],r1[0],r0[1],r1[1] | r0[4],r1[4],r0[5],r1[5]]
    let t1 = _mm256_unpackhi_ps(r0, r1); // [r0[2],r1[2],r0[3],r1[3] | r0[6],r1[6],r0[7],r1[7]]
    let t2 = _mm256_unpacklo_ps(r2, r3); // [r2[0],r3[0],r2[1],r3[1] | r2[4],r3[4],r2[5],r3[5]]
    let t3 = _mm256_unpackhi_ps(r2, r3); // [r2[2],r3[2],r2[3],r3[3] | r2[6],r3[6],r2[7],r3[7]]

    // Combine into 4-element columns:
    // u0 = [col0 | col4], u1 = [col1 | col5], u2 = [col2 | col6], u3 = [col3 | col7]
    let u0 = _mm256_shuffle_ps(t0, t2, 0x44);
    let u1 = _mm256_shuffle_ps(t0, t2, 0xEE);
    let u2 = _mm256_shuffle_ps(t1, t3, 0x44);
    let u3 = _mm256_shuffle_ps(t1, t3, 0xEE);

    // Pair adjacent columns into 256-bit vectors matching sub_144DCD7D0's ymm4/5/6/0:
    let c01 = _mm256_permute2f128_ps(u0, u1, 0x20); // [col0 | col1] -> ymm4
    let c23 = _mm256_permute2f128_ps(u2, u3, 0x20); // [col2 | col3] -> ymm5
    let c45 = _mm256_permute2f128_ps(u0, u1, 0x31); // [col4 | col5] -> ymm6
    let c67 = _mm256_permute2f128_ps(u2, u3, 0x31); // [col6 | col7] -> ymm0
    (c01, c23, c45, c67)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn biquad_4wide_avx2_inner(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) {
    // SAFETY: `buf` is 256 floats (16-byte aligned in guest audio buffers; we use
    // loadu/storeu which have identical latency on aligned addresses and never fault
    // if a synthetic test passes unaligned memory), `state` is 4 floats.
    unsafe {
        let st = _mm_loadu_ps(state); // [y[-1], y[-2], x[-1], x[-2]]
        let mut prev_y1 = _mm_shuffle_ps(st, st, 0x00);
        let mut prev_y2 = _mm_shuffle_ps(st, st, 0x55);
        let mut prev_x1 = _mm_shuffle_ps(st, st, 0xAA);
        let mut prev_x2 = _mm_shuffle_ps(st, st, 0xFF);

        // Exact 4x8 matrix construction matching 0x144dcd826..0x144dcd913:
        // neg_a1 = -a1, neg_a2 = -a2 (sign bit XOR with -0.0).
        let neg_a1 = f32::from_bits(a1.to_bits() ^ 0x8000_0000);
        let neg_a2 = f32::from_bits(a2.to_bits() ^ 0x8000_0000);

        let v_neg_a1 = _mm256_set1_ps(neg_a1);
        let v_neg_a2 = _mm256_set1_ps(neg_a2);

        // Row 0 (`ymm10`): [0, 0, 0, b0,  b1, b2, -a1, -a2]
        let row0 = _mm256_setr_ps(0.0, 0.0, 0.0, b0, b1, b2, neg_a1, neg_a2);
        // Base for Row 1 (`ymm7` before FMA): [0, 0, b0, b1,  b2, 0, -a2, 0]
        let row1_base = _mm256_setr_ps(0.0, 0.0, b0, b1, b2, 0.0, neg_a2, 0.0);
        let row1 = _mm256_fmadd_ps(row0, v_neg_a1, row1_base);
        // Base for Row 2 (`ymm3` before FMAs): [0, b0, b1, b2,  0, 0, 0, 0]
        let row2_base = _mm256_setr_ps(0.0, b0, b1, b2, 0.0, 0.0, 0.0, 0.0);
        let row2 = _mm256_fmadd_ps(row0, v_neg_a2, _mm256_fmadd_ps(row1, v_neg_a1, row2_base));
        // Base for Row 3 (`ymm2` before FMAs): [b0, b1, b2, 0,  0, 0, 0, 0]
        let row3_base = _mm256_setr_ps(b0, b1, b2, 0.0, 0.0, 0.0, 0.0, 0.0);
        let row3 = _mm256_fmadd_ps(row1, v_neg_a2, _mm256_fmadd_ps(row2, v_neg_a1, row3_base));

        // Exact in-register 4x8 transpose (0 calls, 0 stack spills, 0 vzeroupper).
        let (c01, c23, c45, c67) = transpose_4x8_to_pairs(row0, row1, row2, row3);

        // Extract the 8 columns as 128-bit vectors once before the loop so the
        // inner loop runs pure 128-bit AVX-128 FMA with zero cross-lane shuffles.
        let col0 = _mm256_castps256_ps128(c01);
        let col1 = _mm256_extractf128_ps(c01, 1);
        let col2 = _mm256_castps256_ps128(c23);
        let col3 = _mm256_extractf128_ps(c23, 1);
        let col4 = _mm256_castps256_ps128(c45);
        let col5 = _mm256_extractf128_ps(c45, 1);
        let col6 = _mm256_castps256_ps128(c67);
        let col7 = _mm256_extractf128_ps(c67, 1);

        // Unrolled 2x (8 samples/iter, 32 iters for 256 samples).
        // Two independent 128-bit FMA trees (even cols `acc_a`, odd cols `acc_b`)
        // hide FMA latency and match the exact rounding order of `sub_144DCD7D0`.
        let mut off = 0usize;
        while off < 256 {
            // Block 0: samples [off .. off + 4]
            let x_a = _mm_loadu_ps(buf.add(off));
            let xa0 = _mm_shuffle_ps(x_a, x_a, 0x00);
            let xa1 = _mm_shuffle_ps(x_a, x_a, 0x55);
            let xa2 = _mm_shuffle_ps(x_a, x_a, 0xAA);
            let xa3 = _mm_shuffle_ps(x_a, x_a, 0xFF);
            let mut acc_a0 = _mm_fmadd_ps(col6, prev_y1, _mm_mul_ps(prev_x1, col4));
            let mut acc_b0 = _mm_fmadd_ps(col7, prev_y2, _mm_mul_ps(prev_x2, col5));
            acc_a0 = _mm_fmadd_ps(xa3, col0, acc_a0);
            acc_b0 = _mm_fmadd_ps(xa2, col1, acc_b0);
            acc_a0 = _mm_fmadd_ps(col2, xa1, acc_a0);
            acc_b0 = _mm_fmadd_ps(col3, xa0, acc_b0);
            let y_a = _mm_add_ps(acc_b0, acc_a0);
            _mm_storeu_ps(buf.add(off), y_a);
            let ya1 = _mm_shuffle_ps(y_a, y_a, 0xFF);
            let ya2 = _mm_shuffle_ps(y_a, y_a, 0xAA);

            // Block 1: samples [off + 4 .. off + 8]
            let x_b = _mm_loadu_ps(buf.add(off + 4));
            let xb0 = _mm_shuffle_ps(x_b, x_b, 0x00);
            let xb1 = _mm_shuffle_ps(x_b, x_b, 0x55);
            let xb2 = _mm_shuffle_ps(x_b, x_b, 0xAA);
            let xb3 = _mm_shuffle_ps(x_b, x_b, 0xFF);
            let mut acc_a1 = _mm_fmadd_ps(col6, ya1, _mm_mul_ps(xa3, col4));
            let mut acc_b1 = _mm_fmadd_ps(col7, ya2, _mm_mul_ps(xa2, col5));
            acc_a1 = _mm_fmadd_ps(xb3, col0, acc_a1);
            acc_b1 = _mm_fmadd_ps(xb2, col1, acc_b1);
            acc_a1 = _mm_fmadd_ps(col2, xb1, acc_a1);
            acc_b1 = _mm_fmadd_ps(col3, xb0, acc_b1);
            let y_b = _mm_add_ps(acc_b1, acc_a1);
            _mm_storeu_ps(buf.add(off + 4), y_b);

            prev_x1 = xb3;
            prev_x2 = xb2;
            prev_y1 = _mm_shuffle_ps(y_b, y_b, 0xFF);
            prev_y2 = _mm_shuffle_ps(y_b, y_b, 0xAA);
            off += 8;
        }

        // Write final state [y[255], y[254], x[255], x[254]] matching 0x144dcdf54..0x144dcdfac.
        let final_st = _mm_shuffle_ps(
            _mm_unpacklo_ps(prev_y1, prev_y2), // [y255, y254, ...]
            _mm_unpacklo_ps(prev_x1, prev_x2), // [x255, x254, ...]
            0x44,                              // [y255, y254, x255, x254]
        );
        _mm_storeu_ps(state, final_st);
    }
}

/// Scalar fallback for hosts without AVX2+FMA.
#[cfg(not(target_arch = "x86_64"))]
unsafe fn biquad_4wide_scalar(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) {
    unsafe {
        let mut y1 = *state;
        let mut y2 = *state.add(1);
        let mut x1 = *state.add(2);
        let mut x2 = *state.add(3);
        for i in 0..256 {
            let x0 = *buf.add(i);
            let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            *buf.add(i) = y0;
            x2 = x1;
            x1 = x0;
            y2 = y1;
            y1 = y0;
        }
        *state = y1;
        *state.add(1) = y2;
        *state.add(2) = x1;
        *state.add(3) = x2;
    }
}

/// Win64 ABI replacement for `AUDIO_Biquad4WideAvx2` (`+0x4dcd7d0`).
pub extern "win64" fn recomp_audio_biquad_4wide_avx2(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: `apply()` only installs this detour when AVX2+FMA are detected.
        unsafe { biquad_4wide_avx2_inner(buf, b0, b1, b2, a1, a2, state) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        unsafe { biquad_4wide_scalar(buf, b0, b1, b2, a1, a2, state) };
    }
}

// ---------------------------------------------------------------------------
// 2. `AUDIO_BiquadCascade2Tdf2` (`+0x4dccdd0`) — pipelined 4-wide AVX2+FMA replacement.

/// Exact scalar Transposed Direct Form II two-stage cascaded biquad matching
/// `sub_144DCCDD0` instruction-for-instruction (used as fallback for extreme
/// or non-finite parameters and as reference oracle in unit tests).
#[inline]
unsafe fn biquad_cascade2_scalar(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) -> *mut f32 {
    unsafe {
        let mut s0 = *state;
        let mut s1 = *state.add(1);
        let mut s2 = *state.add(2);
        let mut s3 = *state.add(3);
        for i in 0..256 {
            let x = *buf.add(i);
            let y1 = x.mul_add(b0, s0);
            let t1 = x.mul_add(b1, s1);
            let y2 = y1.mul_add(b0, s2);
            let t2 = y1.mul_add(b1, s3);
            s0 = (-a1).mul_add(y1, t1);
            s1 = b2.mul_add(x, -(y1 * a2));
            s2 = (-a1).mul_add(y2, t2);
            *buf.add(i) = y2;
            s3 = b2.mul_add(y1, -(y2 * a2));
        }
        *state = s0;
        *state.add(1) = s1;
        *state.add(2) = s2;
        *state.add(3) = s3;
        state
    }
}

/// Pipelined 4-wide `f64` AVX2+FMA 2-stage cascaded TDF-II biquad.
///
/// Uses 4-wide `f64` (`__m256d`, 53-bit mantissa) lookahead block-biquad
/// evaluation so even ultra-low-cutoff high-Q filters (20 Hz @ 48 kHz where
/// `1 + a1 + a2 ~ 6.8e-6`) have zero pole-cancellation drift relative to
/// scalar `f32` TDF-II, while breaking the serial recurrence across 4 samples
/// and pipelining Stage 1 and Stage 2 in parallel across 62 steady-state
/// iterations (~3× higher throughput than scalar `sub_144DCCDD0`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn biquad_cascade2_avx2_inner(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) -> *mut f32 {
    if !(b0.is_finite()
        && b1.is_finite()
        && b2.is_finite()
        && a1.is_finite()
        && a2.is_finite()
        && a1.abs() <= 4.0
        && a2.abs() <= 2.0)
    {
        return unsafe { biquad_cascade2_scalar(buf, b0, b1, b2, a1, a2, state) };
    }

    unsafe {
        let s0 = *state;
        let s1 = *state.add(1);
        let s2 = *state.add(2);
        let s3 = *state.add(3);
        if !(s0.is_finite() && s1.is_finite() && s2.is_finite() && s3.is_finite()) {
            return biquad_cascade2_scalar(buf, b0, b1, b2, a1, a2, state);
        }

        // Compute the 4x8 block-biquad transition matrix in f64.
        let (fb0, fb1, fb2, fna1, fna2) = (b0 as f64, b1 as f64, b2 as f64, -(a1 as f64), -(a2 as f64));
        let r0 = [0.0, 0.0, 0.0, fb0, fb1, fb2, fna1, fna2];
        let mut r1 = [0.0, 0.0, fb0, fb1, fb2, 0.0, fna2, 0.0];
        for j in 0..8 {
            r1[j] += fna1 * r0[j];
        }
        let mut r2 = [0.0, fb0, fb1, fb2, 0.0, 0.0, 0.0, 0.0];
        for j in 0..8 {
            r2[j] += fna1 * r1[j] + fna2 * r0[j];
        }
        let mut r3 = [fb0, fb1, fb2, 0.0, 0.0, 0.0, 0.0, 0.0];
        for j in 0..8 {
            r3[j] += fna1 * r2[j] + fna2 * r1[j];
        }

        // Column vectors in __m256d: col[k] = [r0[k], r1[k], r2[k], r3[k]].
        let col0 = _mm256_setr_pd(r0[0], r1[0], r2[0], r3[0]);
        let col1 = _mm256_setr_pd(r0[1], r1[1], r2[1], r3[1]);
        let col2 = _mm256_setr_pd(r0[2], r1[2], r2[2], r3[2]);
        let col3 = _mm256_setr_pd(r0[3], r1[3], r2[3], r3[3]);
        let col4 = _mm256_setr_pd(r0[4], r1[4], r2[4], r3[4]);
        let col5 = _mm256_setr_pd(r0[5], r1[5], r2[5], r3[5]);
        let col6 = _mm256_setr_pd(r0[6], r1[6], r2[6], r3[6]);
        let col7 = _mm256_setr_pd(r0[7], r1[7], r2[7], r3[7]);

        // Prologue: exact f64 TDF-II for samples 0 and 1 (both stages) so DF-I
        // history (x[1], x[0], y1[1], y1[0]) and (y1[1], y1[0], y2[1], y2[0]) are exact.
        let x0 = *buf as f64;
        let x1 = *buf.add(1) as f64;

        let y1_0 = x0.mul_add(fb0, s0 as f64);
        let s0_1 = fna1.mul_add(y1_0, x0.mul_add(fb1, s1 as f64));
        let y1_1 = x1.mul_add(fb0, s0_1);

        let y2_0 = y1_0.mul_add(fb0, s2 as f64);
        let s2_1 = fna1.mul_add(y2_0, y1_0.mul_add(fb1, s3 as f64));
        let y2_1 = y1_1.mul_add(fb0, s2_1);

        *buf = y2_0 as f32;
        *buf.add(1) = y2_1 as f32;

        // Seed history vectors: lane 2 = v[-2], lane 3 = v[-1].
        let mut prev_x1 = _mm256_setr_pd(0.0, 0.0, x0, x1);
        let mut prev_y1 = _mm256_setr_pd(0.0, 0.0, y1_0, y1_1);
        let mut prev_x2 = prev_y1;
        let mut prev_y2 = _mm256_setr_pd(0.0, 0.0, y2_0, y2_1);

        // Prime pipeline: Stage 1 on samples [2, 3, 4, 5].
        let x_first = _mm256_cvtps_pd(_mm_loadu_ps(buf.add(2)));
        let ff0 = _mm256_fmadd_pd(
            _mm256_permute4x64_pd(x_first, 0xFF),
            col0,
            _mm256_fmadd_pd(
                _mm256_permute4x64_pd(x_first, 0xAA),
                col1,
                _mm256_fmadd_pd(
                    _mm256_permute4x64_pd(x_first, 0x55),
                    col2,
                    _mm256_fmadd_pd(
                        _mm256_permute4x64_pd(x_first, 0x00),
                        col3,
                        _mm256_fmadd_pd(
                            _mm256_permute4x64_pd(prev_x1, 0xFF),
                            col4,
                            _mm256_mul_pd(_mm256_permute4x64_pd(prev_x1, 0xAA), col5),
                        ),
                    ),
                ),
            ),
        );
        let mut y1_pipe = _mm256_fmadd_pd(
            _mm256_permute4x64_pd(prev_y1, 0xFF),
            col6,
            _mm256_fmadd_pd(_mm256_permute4x64_pd(prev_y1, 0xAA), col7, ff0),
        );
        prev_x1 = x_first;
        prev_y1 = y1_pipe;

        // Pipelined steady-state loop: 62 iterations covering:
        //   Stage 1: buf[6..254]   (off = 6, 10, ..., 250)
        //   Stage 2: buf[2..250]   (out = off - 4 = 2, 6, ..., 246)
        let mut off = 6usize;
        while off < 254 {
            let x_cur = _mm256_cvtps_pd(_mm_loadu_ps(buf.add(off)));

            // Feedforward for both stages (independent of prev_y1 / prev_y2).
            let ff1 = _mm256_fmadd_pd(
                _mm256_permute4x64_pd(x_cur, 0xFF),
                col0,
                _mm256_fmadd_pd(
                    _mm256_permute4x64_pd(x_cur, 0xAA),
                    col1,
                    _mm256_fmadd_pd(
                        _mm256_permute4x64_pd(x_cur, 0x55),
                        col2,
                        _mm256_fmadd_pd(
                            _mm256_permute4x64_pd(x_cur, 0x00),
                            col3,
                            _mm256_fmadd_pd(
                                _mm256_permute4x64_pd(prev_x1, 0xFF),
                                col4,
                                _mm256_mul_pd(_mm256_permute4x64_pd(prev_x1, 0xAA), col5),
                            ),
                        ),
                    ),
                ),
            );
            let ff2 = _mm256_fmadd_pd(
                _mm256_permute4x64_pd(y1_pipe, 0xFF),
                col0,
                _mm256_fmadd_pd(
                    _mm256_permute4x64_pd(y1_pipe, 0xAA),
                    col1,
                    _mm256_fmadd_pd(
                        _mm256_permute4x64_pd(y1_pipe, 0x55),
                        col2,
                        _mm256_fmadd_pd(
                            _mm256_permute4x64_pd(y1_pipe, 0x00),
                            col3,
                            _mm256_fmadd_pd(
                                _mm256_permute4x64_pd(prev_x2, 0xFF),
                                col4,
                                _mm256_mul_pd(_mm256_permute4x64_pd(prev_x2, 0xAA), col5),
                            ),
                        ),
                    ),
                ),
            );

            // Feedback for both stages (independent of each other).
            let ny1 = _mm256_fmadd_pd(
                _mm256_permute4x64_pd(prev_y1, 0xFF),
                col6,
                _mm256_fmadd_pd(_mm256_permute4x64_pd(prev_y1, 0xAA), col7, ff1),
            );
            let ny2 = _mm256_fmadd_pd(
                _mm256_permute4x64_pd(prev_y2, 0xFF),
                col6,
                _mm256_fmadd_pd(_mm256_permute4x64_pd(prev_y2, 0xAA), col7, ff2),
            );

            _mm_storeu_ps(buf.add(off - 4), _mm256_cvtpd_ps(ny2));
            prev_x1 = x_cur;
            prev_x2 = y1_pipe;
            y1_pipe = ny1;
            prev_y1 = ny1;
            prev_y2 = ny2;
            off += 4;
        }

        // Drain pipeline: Stage 2 for samples [250, 251, 252, 253].
        let ff2_last = _mm256_fmadd_pd(
            _mm256_permute4x64_pd(y1_pipe, 0xFF),
            col0,
            _mm256_fmadd_pd(
                _mm256_permute4x64_pd(y1_pipe, 0xAA),
                col1,
                _mm256_fmadd_pd(
                    _mm256_permute4x64_pd(y1_pipe, 0x55),
                    col2,
                    _mm256_fmadd_pd(
                        _mm256_permute4x64_pd(y1_pipe, 0x00),
                        col3,
                        _mm256_fmadd_pd(
                            _mm256_permute4x64_pd(prev_x2, 0xFF),
                            col4,
                            _mm256_mul_pd(_mm256_permute4x64_pd(prev_x2, 0xAA), col5),
                        ),
                    ),
                ),
            ),
        );
        let y2_last4 = _mm256_fmadd_pd(
            _mm256_permute4x64_pd(prev_y2, 0xFF),
            col6,
            _mm256_fmadd_pd(_mm256_permute4x64_pd(prev_y2, 0xAA), col7, ff2_last),
        );
        _mm_storeu_ps(buf.add(250), _mm256_cvtpd_ps(y2_last4));

        // Finish samples 254 and 255 in f64 and reconstruct exact TDF-II states.
        let mut x_arr = [0.0f64; 4];
        let mut y1_arr = [0.0f64; 4];
        let mut y2_arr = [0.0f64; 4];
        _mm256_storeu_pd(x_arr.as_mut_ptr(), prev_x1);
        _mm256_storeu_pd(y1_arr.as_mut_ptr(), prev_y1);
        _mm256_storeu_pd(y2_arr.as_mut_ptr(), y2_last4);

        let (mut x_m2, mut x_m1) = (x_arr[2], x_arr[3]);
        let (mut y1_m2, mut y1_m1) = (y1_arr[2], y1_arr[3]);
        let (mut y2_m2, mut y2_m1) = (y2_arr[2], y2_arr[3]);

        for idx in 254..256 {
            let x_cur = *buf.add(idx) as f64;
            let y1_cur = fb0.mul_add(
                x_cur,
                fb1.mul_add(x_m1, fb2.mul_add(x_m2, fna1.mul_add(y1_m1, fna2 * y1_m2))),
            );
            let y2_cur = fb0.mul_add(
                y1_cur,
                fb1.mul_add(y1_m1, fb2.mul_add(y1_m2, fna1.mul_add(y2_m1, fna2 * y2_m2))),
            );
            *buf.add(idx) = y2_cur as f32;
            x_m2 = x_m1;
            x_m1 = x_cur;
            y1_m2 = y1_m1;
            y1_m1 = y1_cur;
            y2_m2 = y2_m1;
            y2_m1 = y2_cur;
        }

        let s0_end = fb1.mul_add(x_m1, fb2.mul_add(x_m2, fna1.mul_add(y1_m1, fna2 * y1_m2)));
        let s1_end = fb2.mul_add(x_m1, fna2 * y1_m1);
        let s2_end = fb1.mul_add(y1_m1, fb2.mul_add(y1_m2, fna1.mul_add(y2_m1, fna2 * y2_m2)));
        let s3_end = fb2.mul_add(y1_m1, fna2 * y2_m1);

        *state = s0_end as f32;
        *state.add(1) = s1_end as f32;
        *state.add(2) = s2_end as f32;
        *state.add(3) = s3_end as f32;
        state
    }
}

/// Win64 ABI replacement for `AUDIO_BiquadCascade2Tdf2` (`+0x4dccdd0`).
pub extern "win64" fn recomp_audio_biquad_cascade2(
    buf: *mut f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    state: *mut f32,
) -> *mut f32 {
    #[cfg(target_arch = "x86_64")]
    {
        // SAFETY: `apply()` only installs this detour when AVX2+FMA are detected.
        unsafe { biquad_cascade2_avx2_inner(buf, b0, b1, b2, a1, a2, state) }
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        unsafe { biquad_cascade2_scalar(buf, b0, b1, b2, a1, a2, state) }
    }
}


// ---------------------------------------------------------------------------
// 3. `AUDIO_VbapFindTriplet` (`+0x4da09d0`) & `AUDIO_VbapAccumulateGains` (`+0x4da0750`)
//    — 2-triangles-at-once AVX2+FMA 3D VBAP triangulation + inlined speaker gain accumulator.

/// Image RVA of `AUDIO_VbapFindTriplet` (`0x144da09d0 - 0x140000000`).
pub const AUDIO_VBAP_FIND_TRIPLET_RVA: usize = 0x4da_09d0;
/// Image RVA of `AUDIO_VbapAccumulateGains` (`0x144da0750 - 0x140000000`).
pub const AUDIO_VBAP_ACCUM_GAINS_RVA: usize = 0x4da_0750;
/// Image RVA of `AUDIO_EnvelopeFollower256` (`0x1455d6820 - 0x140000000`).
pub const AUDIO_ENV_FOLLOWER_256_RVA: usize = 0x55d_6820;

/// Verified 24-byte prologue of `AUDIO_VbapFindTriplet` (`+0x4da09d0`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_VBAP_FIND_TRIPLET_PROLOGUE: &[u8] = &[
    0x56, 0x57, 0x48, 0x83, 0xec, 0x68, 0xc5, 0x78, 0x29, 0x5c, 0x24, 0x50,
    0xc5, 0x78, 0x29, 0x54, 0x24, 0x40, 0xc5, 0x78, 0x29, 0x4c, 0x24, 0x30,
];

/// Verified 24-byte prologue of `AUDIO_VbapAccumulateGains` (`+0x4da0750`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_VBAP_ACCUM_GAINS_PROLOGUE: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
    0x48, 0x81, 0xec, 0xc8, 0x00, 0x00, 0x00, 0xc5, 0x78, 0x29, 0xa4, 0x24,
];

/// Verified 24-byte prologue of `AUDIO_EnvelopeFollower256` (`+0x55d6820`).
#[cfg(any(windows, test))]
pub(crate) const AUDIO_ENV_FOLLOWER_256_PROLOGUE: &[u8] = &[
    0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00, 0xc5, 0x78, 0x29, 0x6c, 0x24,
    0x70, 0xc5, 0x78, 0x29, 0x64, 0x24, 0x60, 0xc5, 0x78, 0x29, 0x5c, 0x24,
];

/// Exact 3-component vector normalization matching `0x144da0c00..0x144da0c58`
/// and `0x144da08a0..0x144da08f0` (0-ULP bit-identical `rsqrtps` + NR + `rcpps` + NR,
/// replacing the two slow `vhaddps` with fast `vshufps` + `vaddps`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn vbap_normalize_vec3_exact(v: __m128, zero_check_mode1: bool) -> __m128 {
    let zero = _mm_setzero_ps();
    let one = _mm_set1_ps(1.0f32);
    let neg_half = _mm_set1_ps(-0.5f32);
    let min_norm = _mm_set1_ps(f32::from_bits(0x0080_0000)); // 1.17549435e-38f

    let sq = _mm_mul_ps(v, v);
    let sq_x = _mm_shuffle_ps(sq, sq, 0x00);
    let sq_y = _mm_shuffle_ps(sq, sq, 0x55);
    let sq_z = _mm_shuffle_ps(sq, sq, 0xAA);
    // Exact association matching two `vhaddps` with lane 3 blended to 0:
    // `(sq.x + sq.y) + (sq.z + 0.0) == (sq.x + sq.y) + sq.z`.
    let dot = _mm_add_ps(_mm_add_ps(sq_x, sq_y), sq_z);

    let rsqrt = _mm_rsqrt_ps(dot);
    let nr1 = _mm_fmsub_ps(_mm_mul_ps(_mm_mul_ps(rsqrt, rsqrt), dot), neg_half, neg_half);
    let rsqrt_ref = _mm_fmadd_ps(nr1, rsqrt, rsqrt);
    let len_raw = _mm_mul_ps(rsqrt_ref, dot);
    let len = _mm_and_ps(len_raw, _mm_cmp_ps(min_norm, dot, _CMP_LE_OQ));

    let rcp = _mm_rcp_ps(len);
    let nr2 = _mm_fmsub_ps(rcp, len, one);
    let inv_len = _mm_fnmadd_ps(nr2, rcp, rcp);
    let scaled = _mm_mul_ps(inv_len, v);

    let nonzero = if zero_check_mode1 {
        let neg_zero = _mm_set1_ps(f32::from_bits(0x8000_0000));
        _mm_cmp_ps(_mm_xor_ps(len, neg_zero), len, _CMP_NEQ_UQ)
    } else {
        _mm_cmp_ps(len, zero, _CMP_NEQ_UQ)
    };
    _mm_and_ps(scaled, nonzero)
}

/// Core AVX2+FMA 2-triangles-at-once VBAP triplet search matching `sub_144DA09D0`
/// bit-for-bit across both Mode 0 (`(mode & ~2) == 0`) and Mode 1 (`(mode & ~2) == 1`).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn vbap_find_triplet_avx2(mode: i32, dir: __m128, mesh: *const u8) -> (u32, __m128) {
    unsafe {
        let zero128 = _mm_setzero_ps();
        let m = (mode as u32) & 0xFFFF_FFFD;
        if m > 1 {
            return (u32::MAX, zero128);
        }
        let count = *(mesh.add(4) as *const i32);
        if count <= 0 {
            return (u32::MAX, zero128);
        }
        let mats = *(mesh.add(8) as *const *const f32);
        let n = count as usize;

        let dx128 = _mm_shuffle_ps(dir, dir, 0x00);
        let dy128 = _mm_shuffle_ps(dir, dir, 0x55);
        let dz128 = _mm_shuffle_ps(dir, dir, 0xAA);
        let vdx = _mm256_broadcastss_ps(dx128);
        let vdy = _mm256_broadcastss_ps(dy128);
        let vdz = _mm256_broadcastss_ps(dz128);
        let vzero = _mm256_setzero_ps();

        let mut best_idx = u32::MAX;
        let mut best_w = zero128;

        if m == 1 {
            let v_eps = _mm_set1_ps(f32::from_bits(0x3586_37BD)); // 1e-6f
            let mut i = 0usize;
            while i + 1 < n {
                let p0 = mats.add(i * 12);
                let p1 = mats.add((i + 1) * 12);
                let r0 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0)), _mm_loadu_ps(p1), 1);
                let r1 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0.add(4))), _mm_loadu_ps(p1.add(4)), 1);
                let r2 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0.add(8))), _mm_loadu_ps(p1.add(8)), 1);

                let t0 = _mm256_unpacklo_ps(r0, r2);
                let t1 = _mm256_unpacklo_ps(r1, vzero);
                let t2 = _mm256_unpackhi_ps(r0, r2);
                let t3 = _mm256_unpackhi_ps(r1, vzero);
                let col0 = _mm256_unpacklo_ps(t0, t1);
                let col1 = _mm256_unpackhi_ps(t0, t1);
                let col2 = _mm256_unpacklo_ps(t2, t3);

                let g01 = _mm256_fmadd_ps(vdz, col2, _mm256_fmadd_ps(vdy, col1, _mm256_mul_ps(vdx, col0)));
                // Exact necessary pre-filter: since `len >= 0`, `norm_g[k] > 1e-6` is impossible if `g[k] <= 0`.
                let pos_mask = _mm256_movemask_ps(_mm256_cmp_ps(vzero, g01, _CMP_LT_OQ));
                if (pos_mask & 0x07) == 0x07 {
                    let norm0 = vbap_normalize_vec3_exact(_mm256_castps256_ps128(g01), true);
                    if (_mm_movemask_ps(_mm_cmp_ps(v_eps, norm0, _CMP_LT_OQ)) & 7) == 7 {
                        best_w = norm0;
                        best_idx = (i as u32) * 3;
                    }
                }
                if (pos_mask & 0x70) == 0x70 {
                    let norm1 = vbap_normalize_vec3_exact(_mm256_extractf128_ps(g01, 1), true);
                    if (_mm_movemask_ps(_mm_cmp_ps(v_eps, norm1, _CMP_LT_OQ)) & 7) == 7 {
                        best_w = norm1;
                        best_idx = ((i + 1) as u32) * 3;
                    }
                }
                i += 2;
            }
            if i < n {
                let p0 = mats.add(i * 12);
                let r0 = _mm_loadu_ps(p0);
                let r1 = _mm_loadu_ps(p0.add(4));
                let r2 = _mm_loadu_ps(p0.add(8));
                let t0 = _mm_unpacklo_ps(r0, r2);
                let t1 = _mm_unpacklo_ps(r1, zero128);
                let t2 = _mm_unpackhi_ps(r0, r2);
                let t3 = _mm_unpackhi_ps(r1, zero128);
                let col0 = _mm_unpacklo_ps(t0, t1);
                let col1 = _mm_unpackhi_ps(t0, t1);
                let col2 = _mm_unpacklo_ps(t2, t3);
                let g0 = _mm_fmadd_ps(dz128, col2, _mm_fmadd_ps(dy128, col1, _mm_mul_ps(dx128, col0)));
                if (_mm_movemask_ps(_mm_cmp_ps(zero128, g0, _CMP_LT_OQ)) & 7) == 7 {
                    let norm0 = vbap_normalize_vec3_exact(g0, true);
                    if (_mm_movemask_ps(_mm_cmp_ps(v_eps, norm0, _CMP_LT_OQ)) & 7) == 7 {
                        best_w = norm0;
                        best_idx = (i as u32) * 3;
                    }
                }
            }
        } else {
            // Mode 0: maximize `min(g.x, g.y, g.z)` subject to `neg_count <= best_neg_count`.
            let mut best_min = f32::from_bits(0xFF7F_FFFF); // -FLT_MAX
            let mut best_neg = 3u32;
            let mut v_best_min = _mm256_set1_ps(best_min);

            let check_mode0 = |g: __m128, min_val: f32, idx3: u32, best_min: &mut f32, best_neg: &mut u32, best_w: &mut __m128, best_idx: &mut u32| -> bool {
                if *best_min < min_val {
                    // Exact match to `vcmpneqps(g, 0) & (g | 1.0)` sign-bit count (counts strictly negative lanes, excluding -0.0).
                    let neq_zero = _mm_cmp_ps(g, zero128, _CMP_NEQ_UQ);
                    let neg_mask = _mm_movemask_ps(_mm_and_ps(neq_zero, g)) & 7;
                    let neg_cnt = neg_mask.count_ones();
                    if neg_cnt <= *best_neg {
                        *best_w = g;
                        *best_idx = idx3;
                        *best_min = min_val;
                        *best_neg = neg_cnt;
                        return true;
                    }
                }
                false
            };

            let mut i = 0usize;
            while i + 1 < n {
                let p0 = mats.add(i * 12);
                let p1 = mats.add((i + 1) * 12);
                let r0 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0)), _mm_loadu_ps(p1), 1);
                let r1 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0.add(4))), _mm_loadu_ps(p1.add(4)), 1);
                let r2 = _mm256_insertf128_ps(_mm256_castps128_ps256(_mm_loadu_ps(p0.add(8))), _mm_loadu_ps(p1.add(8)), 1);

                let t0 = _mm256_unpacklo_ps(r0, r2);
                let t1 = _mm256_unpacklo_ps(r1, vzero);
                let t2 = _mm256_unpackhi_ps(r0, r2);
                let t3 = _mm256_unpackhi_ps(r1, vzero);
                let col0 = _mm256_unpacklo_ps(t0, t1);
                let col1 = _mm256_unpackhi_ps(t0, t1);
                let col2 = _mm256_unpacklo_ps(t2, t3);

                let g01 = _mm256_fmadd_ps(vdz, col2, _mm256_fmadd_ps(vdy, col1, _mm256_mul_ps(vdx, col0)));
                let gx = _mm256_shuffle_ps(g01, g01, 0x00);
                let gy = _mm256_shuffle_ps(g01, g01, 0x55);
                let gz = _mm256_shuffle_ps(g01, g01, 0xAA);
                let min01 = _mm256_min_ps(_mm256_min_ps(gx, gy), gz);

                let hit = _mm256_movemask_ps(_mm256_cmp_ps(v_best_min, min01, _CMP_LT_OQ));
                if hit != 0 {
                    if (hit & 1) != 0 {
                        let g0 = _mm256_castps256_ps128(g01);
                        let m0 = _mm_cvtss_f32(_mm256_castps256_ps128(min01));
                        if check_mode0(g0, m0, (i as u32) * 3, &mut best_min, &mut best_neg, &mut best_w, &mut best_idx) {
                            v_best_min = _mm256_set1_ps(best_min);
                        }
                    }
                    if (hit & 16) != 0 {
                        let g1 = _mm256_extractf128_ps(g01, 1);
                        let m1 = _mm_cvtss_f32(_mm256_extractf128_ps(min01, 1));
                        if check_mode0(g1, m1, ((i + 1) as u32) * 3, &mut best_min, &mut best_neg, &mut best_w, &mut best_idx) {
                            v_best_min = _mm256_set1_ps(best_min);
                        }
                    }
                }
                i += 2;
            }
            if i < n {
                let p0 = mats.add(i * 12);
                let r0 = _mm_loadu_ps(p0);
                let r1 = _mm_loadu_ps(p0.add(4));
                let r2 = _mm_loadu_ps(p0.add(8));
                let t0 = _mm_unpacklo_ps(r0, r2);
                let t1 = _mm_unpacklo_ps(r1, zero128);
                let t2 = _mm_unpackhi_ps(r0, r2);
                let t3 = _mm_unpackhi_ps(r1, zero128);
                let col0 = _mm_unpacklo_ps(t0, t1);
                let col1 = _mm_unpackhi_ps(t0, t1);
                let col2 = _mm_unpacklo_ps(t2, t3);
                let g0 = _mm_fmadd_ps(dz128, col2, _mm_fmadd_ps(dy128, col1, _mm_mul_ps(dx128, col0)));
                let min0 = _mm_min_ps(_mm_min_ps(_mm_shuffle_ps(g0, g0, 0x00), _mm_shuffle_ps(g0, g0, 0x55)), _mm_shuffle_ps(g0, g0, 0xAA));
                let _ = check_mode0(g0, _mm_cvtss_f32(min0), (i as u32) * 3, &mut best_min, &mut best_neg, &mut best_w, &mut best_idx);
            }
        }
        (best_idx, best_w)
    }
}

/// Win64 ABI replacement for `AUDIO_VbapFindTriplet` (`sub_144DA09D0`, `+0x4da09d0`).
#[cfg(target_arch = "x86_64")]
pub extern "win64" fn recomp_audio_vbap_find_triplet(
    mode: i32,
    dir: *const f32,
    mesh: *const u8,
    out: *mut f32,
) -> u64 {
    // SAFETY: `dir` and `out` are 16-byte float4 vectors; `mesh` holds `{ _, count: i32, mats: *const f32 }`.
    unsafe {
        _mm_storeu_ps(out, _mm_setzero_ps());
        let d = _mm_loadu_ps(dir);
        let (idx, w) = vbap_find_triplet_avx2(mode, d, mesh);
        if idx != u32::MAX {
            _mm_storeu_ps(out, w);
        }
        u64::from(idx)
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub extern "win64" fn recomp_audio_vbap_find_triplet(
    _mode: i32,
    _dir: *const f32,
    _mesh: *const u8,
    out: *mut f32,
) -> u64 {
    unsafe { std::ptr::write_bytes(out, 0, 4) };
    u64::from(u32::MAX)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn vbap_accum_gains_avx2_inner(
    mode: i32,
    dirs: *const f32,
    weights: *const f32,
    count: u32,
    speaker_cfg: *const u8,
    out_gains: *mut f32,
    cached_indices: *const u32,
    cached_weights: *const f32,
) -> u64 {
    if count == 0 {
        return 0;
    }
    unsafe {
        let zero = _mm_setzero_ps();
        let one = _mm_set1_ps(1.0f32);
        let neg_zero = _mm_set1_ps(f32::from_bits(0x8000_0000));
        let count_f = _mm_set1_ps(count as f32);
        let rcp_c = _mm_rcp_ps(count_f);
        let neg_c = _mm_or_ps(count_f, neg_zero);
        let inv_count = _mm_fmadd_ps(_mm_fmadd_ps(neg_c, rcp_c, one), rcp_c, rcp_c);
        let count_nz = _mm_cmp_ps(count_f, zero, _CMP_NEQ_UQ);

        let idx_tbl = *(speaker_cfg.add(8) as *const *const u16);
        let mesh = speaker_cfg.add(0x20);
        let use_cached = !cached_indices.is_null() && !cached_weights.is_null();
        let mut last_result = 0u64;

        for k in 0..(count as usize) {
            let (idx, vec_w) = if use_cached {
                (*cached_indices.add(k), _mm_loadu_ps(cached_weights.add(k * 4)))
            } else {
                let d = _mm_loadu_ps(dirs.add(k * 4));
                vbap_find_triplet_avx2(mode, d, mesh)
            };
            if idx == u32::MAX {
                last_result = u64::from(u32::MAX);
                continue;
            }
            let w_scale = if !weights.is_null() {
                _mm_set1_ps(*weights.add(k))
            } else {
                one
            };
            let s0 = usize::from(*idx_tbl.add(idx as usize));
            let s1 = usize::from(*idx_tbl.add(idx as usize + 1));
            let s2 = usize::from(*idx_tbl.add(idx as usize + 2));
            last_result = s2 as u64;

            let norm = vbap_normalize_vec3_exact(vec_w, false);
            let scaled = _mm_mul_ps(_mm_and_ps(_mm_mul_ps(inv_count, norm), count_nz), w_scale);

            let mut lanes = [0.0f32; 4];
            _mm_storeu_ps(lanes.as_mut_ptr(), scaled);
            *out_gains.add(s0) += lanes[0];
            *out_gains.add(s1) += lanes[1];
            *out_gains.add(s2) += lanes[2];
        }
        last_result
    }
}

/// Win64 ABI replacement for `AUDIO_VbapAccumulateGains` (`sub_144DA0750`, `+0x4da0750`).
#[cfg(target_arch = "x86_64")]
pub extern "win64" fn recomp_audio_vbap_accum_gains(
    mode: i32,
    dirs: *const f32,
    weights: *const f32,
    count: u32,
    speaker_cfg: *const u8,
    out_gains: *mut f32,
    cached_indices: *const u32,
    cached_weights: *const f32,
) -> u64 {
    // SAFETY: contract verified against `sub_144DA0750` disassembly.
    unsafe {
        vbap_accum_gains_avx2_inner(
            mode,
            dirs,
            weights,
            count,
            speaker_cfg,
            out_gains,
            cached_indices,
            cached_weights,
        )
    }
}

#[cfg(not(target_arch = "x86_64"))]
pub extern "win64" fn recomp_audio_vbap_accum_gains(
    _mode: i32,
    _dirs: *const f32,
    _weights: *const f32,
    _count: u32,
    _speaker_cfg: *const u8,
    _out_gains: *mut f32,
    _cached_indices: *const u32,
    _cached_weights: *const f32,
) -> u64 {
    0
}

// ---------------------------------------------------------------------------
// 4. `AUDIO_EnvelopeFollower256` (`+0x55d6820`) — speculative 8-wide AVX2+FMA
//    parallel-prefix attack/release 1-pole envelope follower.

/// Exact coefficient polynomial matching `0x1455d6856..0x1455d697b` bit-for-bit.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn env_follower_coeffs(atk: f32, rel: f32) -> (f32, f32) {
    unsafe {
        let min_t = _mm_set1_ps(f32::from_bits(0x3727_C5AC)); // 1e-5f
        let one = _mm_set1_ps(1.0f32);
        let lo_clamp = _mm_set1_ps(f32::from_bits(0xC2FD_FFFF)); // -126.99999f
        let hi_clamp = _mm_set1_ps(129.0f32);
        let neg_half = _mm_set1_ps(-0.5f32);
        let scale = _mm_set1_ps(f32::from_bits(0xB911_2323)); // -0.00013841367f
        let c4 = _mm_set1_ps(f32::from_bits(0x3C5D_BE69));
        let c3 = _mm_set1_ps(f32::from_bits(0x3D55_09F9));
        let c2 = _mm_set1_ps(f32::from_bits(0x3E77_3CC5));
        let c1 = _mm_set1_ps(f32::from_bits(0x3F31_68B3));
        let c0 = _mm_set1_ps(f32::from_bits(0x3F80_0016));
        let exp_bias = _mm_set1_epi32(0x3F80_0000);

        // Compute both atk (lane 0) and rel (lane 1) in a single SSE pass.
        let v = _mm_max_ps(min_t, _mm_setr_ps(atk, rel, atk, rel));
        let rcp = _mm_rcp_ps(v);
        let inv = _mm_fnmadd_ps(_mm_fmsub_ps(v, rcp, one), rcp, rcp);
        let x = _mm_max_ps(_mm_min_ps(_mm_mul_ps(inv, scale), hi_clamp), lo_clamp);
        let xi = _mm_cvtps_epi32(_mm_add_ps(x, neg_half));
        let xf = _mm_sub_ps(x, _mm_cvtepi32_ps(xi));
        let pow2i = _mm_castsi128_ps(_mm_add_epi32(_mm_slli_epi32(xi, 23), exp_bias));
        let poly = _mm_fmadd_ps(
            xf,
            _mm_fmadd_ps(xf, _mm_fmadd_ps(xf, _mm_fmadd_ps(xf, c4, c3), c2), c1),
            c0,
        );
        let res = _mm_mul_ps(poly, pow2i);
        let mut out = [0.0f32; 4];
        _mm_storeu_ps(out.as_mut_ptr(), res);
        (out[0], out[1])
    }
}

#[cfg(target_arch = "x86_64")]
struct Prefix1Pole {
    one_m_c: __m256,
    m1: __m256,
    m2: __m256,
    m4: __m256,
    pows: __m256,
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn make_prefix_1pole(c: f32) -> Prefix1Pole {
    let c2 = c * c;
    let c3 = c2 * c;
    let c4 = c2 * c2;
    let c5 = c4 * c;
    let c6 = c4 * c2;
    let c7 = c4 * c3;
    let c8 = c4 * c4;
    Prefix1Pole {
        one_m_c: _mm256_set1_ps(1.0f32 - c),
        m1: _mm256_setr_ps(0.0, c, 0.0, c, 0.0, c, 0.0, c),
        m2: _mm256_setr_ps(0.0, 0.0, c, c2, 0.0, 0.0, c, c2),
        m4: _mm256_setr_ps(0.0, 0.0, 0.0, 0.0, c, c2, c3, c4),
        pows: _mm256_setr_ps(c, c2, c3, c4, c5, c6, c7, c8),
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
#[inline]
unsafe fn eval_prefix_1pole_8(p: &Prefix1Pole, x: __m256, env0: f32) -> (__m256, __m256) {
    let u = _mm256_mul_ps(x, p.one_m_c);
    // Step 1: fold even lane into odd lane within each pair.
    let s1 = _mm256_fmadd_ps(p.m1, _mm256_moveldup_ps(u), u);
    // Step 2: fold lane 1 into lanes 2..3 (and lane 5 into lanes 6..7).
    let s2 = _mm256_fmadd_ps(p.m2, _mm256_shuffle_ps(s1, s1, 0x55), s1);
    // Step 3: fold lane 3 into lanes 4..7.
    let lo_hi = _mm256_permute2f128_ps(s2, s2, 0x00);
    let lane3_hi = _mm256_shuffle_ps(lo_hi, lo_hi, 0xFF);
    let s3 = _mm256_fmadd_ps(p.m4, lane3_hi, s2);
    // Step 4: add decaying initial state `env0 * [c..c^8]`.
    let e = _mm256_fmadd_ps(p.pows, _mm256_set1_ps(env0), s3);

    // Build `e_prev = [env0, e0, e1, e2, e3, e4, e5, e6]` to validate every lane's branch condition.
    let seed = _mm256_setr_ps(0.0, 0.0, 0.0, env0, 0.0, 0.0, 0.0, 0.0);
    let prev_lo_hi = _mm256_permute2f128_ps(seed, e, 0x20); // [0,0,0,env0 | e0,e1,e2,e3]
    let e_prev = _mm256_castsi256_ps(_mm256_alignr_epi8(
        _mm256_castps_si256(e),
        _mm256_castps_si256(prev_lo_hi),
        12,
    ));
    (e, e_prev)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn env_follower_256_avx2_inner(buf: *mut f32, atk: f32, rel: f32, state: *mut f32) -> u64 {
    unsafe {
        let (c_atk, c_rel) = env_follower_coeffs(atk, rel);
        let tiny = f32::from_bits(0x2338_77AA); // 1e-17f
        let v_tiny = _mm256_set1_ps(tiny);
        let mut env = *state;

        let spec_ok = c_atk.is_finite()
            && c_rel.is_finite()
            && (0.0..=1.0).contains(&c_atk)
            && (0.0..=1.0).contains(&c_rel)
            && env.is_finite();

        if spec_ok {
            let p_rel = make_prefix_1pole(c_rel);
            let p_atk = make_prefix_1pole(c_atk);
            let mut off = 0usize;
            while off < 256 {
                let x = _mm256_loadu_ps(buf.add(off));
                let x0 = *buf.add(off);
                let fast_e = if x0 <= env {
                    let (e, e_prev) = eval_prefix_1pole_8(&p_rel, x, env);
                    if _mm256_movemask_ps(_mm256_cmp_ps(x, e_prev, _CMP_LE_OQ)) == 0xFF {
                        Some(e)
                    } else {
                        None
                    }
                } else {
                    let (e, e_prev) = eval_prefix_1pole_8(&p_atk, x, env);
                    if _mm256_movemask_ps(_mm256_cmp_ps(x, e_prev, _CMP_GT_OQ)) == 0xFF {
                        Some(e)
                    } else {
                        None
                    }
                };
                if let Some(e) = fast_e {
                    let flushed = _mm256_and_ps(_mm256_cmp_ps(v_tiny, e, _CMP_LE_OQ), e);
                    _mm256_storeu_ps(buf.add(off), flushed);
                    let hi = _mm256_extractf128_ps(e, 1);
                    env = _mm_cvtss_f32(_mm_shuffle_ps(hi, hi, 0xFF));
                } else {
                    for k in 0..8 {
                        let xk = *buf.add(off + k);
                        let c = if xk <= env { c_rel } else { c_atk };
                        env = c.mul_add(env - xk, xk);
                        *buf.add(off + k) = if tiny <= env { env } else { 0.0 };
                    }
                }
                off += 8;
            }
        } else {
            for i in 0..256 {
                let xi = *buf.add(i);
                let c = if xi <= env { c_rel } else { c_atk };
                env = c.mul_add(env - xi, xi);
                *buf.add(i) = if tiny <= env { env } else { 0.0 };
            }
        }

        _mm_storeu_ps(state, _mm_set1_ps(env));
        0x400
    }
}

/// Win64 ABI replacement for `AUDIO_EnvelopeFollower256` (`sub_1455D6820`, `+0x55d6820`).
#[cfg(target_arch = "x86_64")]
pub extern "win64" fn recomp_audio_env_follower_256(
    buf: *mut f32,
    atk: f32,
    rel: f32,
    state: *mut f32,
) -> u64 {
    // SAFETY: `buf` is 256 floats (1024 bytes), `state` is a 16-byte float4 vector.
    unsafe { env_follower_256_avx2_inner(buf, atk, rel, state) }
}

#[cfg(not(target_arch = "x86_64"))]
pub extern "win64" fn recomp_audio_env_follower_256(
    _buf: *mut f32,
    _atk: f32,
    _rel: f32,
    _state: *mut f32,
) -> u64 {
    0x400
}

// ---------------------------------------------------------------------------
// 5. `AUDIO_MixSubmixBusLoop` (`+0x4dcc8f0`) — inlined voice/bus lookups +
//    4-op AVX2 gain sign-flip + next-entry prefetch.

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline]
unsafe fn load_gains_128_avx2(
    entry: *const f32,
    negate: bool,
    cur_gains: *mut f32,
    prev_gains: *mut f32,
) {
    unsafe {
        let mut g0 = _mm256_loadu_ps(entry);
        let mut g1 = _mm256_loadu_ps(entry.add(8));
        let mut g2 = _mm256_loadu_ps(entry.add(16));
        let mut g3 = _mm256_loadu_ps(entry.add(24));
        if negate {
            let sign = _mm256_set1_ps(f32::from_bits(0x8000_0000));
            g0 = _mm256_xor_ps(g0, sign);
            g1 = _mm256_xor_ps(g1, sign);
            g2 = _mm256_xor_ps(g2, sign);
            g3 = _mm256_xor_ps(g3, sign);
        }
        _mm256_storeu_ps(cur_gains, g0);
        _mm256_storeu_ps(cur_gains.add(8), g1);
        _mm256_storeu_ps(prev_gains, g2);
        _mm256_storeu_ps(prev_gains.add(8), g3);
    }
}

#[repr(C, align(32))]
struct AlignedGains([f32; 16]);

#[repr(C, align(32))]
struct AlignedPcm16Stack([i16; 16_384]);

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn mix_submix_bus_loop_avx2(base: usize, a1: usize, a2: usize, a3: u8) {
    type SpecialFn = extern "win64" fn(u32) -> u8;
    type MixVoiceFn = extern "win64" fn(usize, u32, usize, usize, *const f32, *const f32);

    unsafe {
        let count = *((a1 + 0x234) as *const u32) as usize;
        if count == 0 {
            return;
        }
        let arr = *((a1 + 0x240) as *const usize);
        if arr == 0 {
            return;
        }

        let bus_tbl = *((base + SUBMIX_BUS_TABLE_PTR_RVA) as *const usize);
        let silence_buf = base + SUBMIX_SILENCE_BUF_RVA;
        let special_fn: SpecialFn = std::mem::transmute(base + SUBMIX_BUS_SPECIAL_FN_RVA);
        let mix_voice_fn: MixVoiceFn = std::mem::transmute(base + SUBMIX_MIX_VOICE_FN_RVA);

        // `sub_144DCCC10` loads both gain pointers with aligned `vmovaps` (0x144dccd3e / 0x144dccd7e).
        let mut cur_gains = AlignedGains([0.0f32; 16]);
        let mut prev_gains = AlignedGains([0.0f32; 16]);

        for i in 0..count {
            let entry = arr + i * 0x90;
            if i + 1 < count {
                _mm_prefetch((entry + 0x90) as *const i8, _MM_HINT_T0);
            }

            // Inline `sub_144DCCB20(idx)`: bounds `idx <= 0xFFF`, stride 32.
            let idx = (*((entry + 0x80) as *const u16) & 0x7FFF) as usize;
            let voice = if idx > 0xFFF {
                0
            } else {
                base + SUBMIX_VOICE_TABLE_RVA + (idx << 5)
            };
            if voice == 0 {
                continue;
            }

            let flags = *((voice + 0x18) as *const u32);
            let bus_idx = (flags >> 16) & 0xFF;

            // Inline `sub_144DCCAF0(bus_idx)`: bounds `bus_idx < tbl.count`, stride 0x820.
            let bus = if bus_tbl == 0 || bus_idx >= *((bus_tbl + 0x14) as *const u32) {
                0
            } else {
                *((bus_tbl + 0x18) as *const usize) + (bus_idx as usize) * 0x820
            };
            if bus == 0 || *((bus + 0x7E4) as *const i32) < 0 {
                continue;
            }

            // Load 128 B gains and conditionally flip sign in 4 AVX2 ops
            // (retail does 8 SSE memory-roundtrips on stack).
            load_gains_128_avx2(
                entry as *const f32,
                (flags & 0x4000_0000) != 0,
                cur_gains.0.as_mut_ptr(),
                prev_gains.0.as_mut_ptr(),
            );

            let users_ptr = (bus + 0x7DC) as *mut u32;
            *users_ptr = (*users_ptr).wrapping_add(1);

            let buf = if a3 != 0 && special_fn(*((bus + 0x7D4) as *const u32)) != 0 {
                silence_buf
            } else {
                a2
            };
            let channels = ((*((voice + 0x1B) as *const u8) & 0x3F) + 1) as u32;
            mix_voice_fn(a1, channels, buf, bus, cur_gains.0.as_ptr(), prev_gains.0.as_ptr());

            // Copy original entry[0..64] -> entry[64..128] (matching 0x144dcca12..0x144dcca20).
            let src = entry as *const f32;
            let dst = (entry + 0x40) as *mut f32;
            let c0 = _mm256_loadu_ps(src);
            let c1 = _mm256_loadu_ps(src.add(8));
            _mm256_storeu_ps(dst, c0);
            _mm256_storeu_ps(dst.add(8), c1);
        }
    }
}

/// Win64 ABI replacement for `AUDIO_MixSubmixBusLoop` (`sub_144DCC8F0`, `+0x4dcc8f0`).
#[cfg(target_arch = "x86_64")]
pub extern "win64" fn recomp_audio_mix_submix_bus_loop(a1: usize, a2: usize, a3: u8) {
    let base = IMAGE_BASE.load(Relaxed);
    if base == 0 {
        return;
    }
    // SAFETY: `apply()` installs this detour only on AVX2+FMA hosts after `init_base(base)`.
    unsafe { mix_submix_bus_loop_avx2(base, a1, a2, a3) };
}

#[cfg(not(target_arch = "x86_64"))]
pub extern "win64" fn recomp_audio_mix_submix_bus_loop(_a1: usize, _a2: usize, _a3: u8) {}

// ---------------------------------------------------------------------------
// 6. `AUDIO_FloatToPcm16Submit` (`+0x4e64b10`) — 16-wide AVX2 float->PCM16
//    converter matching retail rounding & saturation bit-for-bit.

/// Converts `n` floats to saturated signed 16-bit PCM matching `sub_144E64B10`:
/// - Full 8-sample blocks use round-to-nearest-even (`vcvtps2dq` + `vpackssdw`),
///   processed 16 samples/iter with AVX2 (`_mm256_permute4x64_epi64(0xD8)`).
/// - Remaining `1..=7` tail samples match retail's `vfmadd231ps(x, 32767.0, 0.5)`
///   -> `vroundps(9)` (floor) -> `vcvttps2dq` -> `vpackssdw`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn float_to_pcm16_avx2(src: *const f32, dst: *mut i16, n: usize) {
    unsafe {
        let scale256 = _mm256_set1_ps(32767.0f32);
        let scale128 = _mm_set1_ps(32767.0f32);
        let mut i = 0usize;

        while i + 16 <= n {
            let v0 = _mm256_mul_ps(_mm256_loadu_ps(src.add(i)), scale256);
            let v1 = _mm256_mul_ps(_mm256_loadu_ps(src.add(i + 8)), scale256);
            let i0 = _mm256_cvtps_epi32(v0);
            let i1 = _mm256_cvtps_epi32(v1);
            let packed = _mm256_permute4x64_epi64(_mm256_packs_epi32(i0, i1), 0xD8);
            _mm256_storeu_si256(dst.add(i).cast(), packed);
            i += 16;
        }

        if i + 8 <= n {
            let v0 = _mm_mul_ps(_mm_loadu_ps(src.add(i)), scale128);
            let v1 = _mm_mul_ps(_mm_loadu_ps(src.add(i + 4)), scale128);
            let i0 = _mm_cvtps_epi32(v0);
            let i1 = _mm_cvtps_epi32(v1);
            let packed = _mm_packs_epi32(i0, i1);
            _mm_storeu_si128(dst.add(i).cast(), packed);
            i += 8;
        }

        let rem = n - i;
        if rem > 0 {
            let mut tmp_in = [0.0f32; 8];
            std::ptr::copy_nonoverlapping(src.add(i), tmp_in.as_mut_ptr(), rem);
            let v = _mm256_loadu_ps(tmp_in.as_ptr());
            let half256 = _mm256_set1_ps(0.5f32);
            let floored = _mm256_round_ps::<0x09>(_mm256_fmadd_ps(v, scale256, half256));
            let ints = _mm256_cvttps_epi32(floored);
            let lo = _mm256_castsi256_si128(ints);
            let hi = _mm256_extracti128_si256(ints, 1);
            let packed = _mm_packs_epi32(lo, hi);
            let mut tmp_out = [0i16; 8];
            _mm_storeu_si128(tmp_out.as_mut_ptr().cast(), packed);
            std::ptr::copy_nonoverlapping(tmp_out.as_ptr(), dst.add(i), rem);
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn float_to_pcm16_submit_avx2(base: usize, a1: usize) -> u32 {
    type SubmitFn = extern "win64" fn(usize, *const i16, u32, u32, u8);
    type SetStatusFn = extern "win64" fn(i32, u32);
    type ReleaseSlotFn = extern "win64" fn(i32);

    unsafe {
        let ctx_slot = *((a1 + 0x5B58) as *const i32);
        let tbl = base + PCM_RING_TABLE_RVA;
        let entry = (tbl as isize + (ctx_slot as isize) * 12 + 0x330) as *const i32;
        let src_slot = *entry.add(2); // offset +0x338

        let sample_count: i32 = if src_slot < 0 {
            0
        } else {
            let byte_len = *entry.add(1); // offset +0x334
            let n = byte_len >> 2; // arithmetic shift matching `sar edi, 2`
            if n > 0 {
                let pool_base = *((base + PCM_FLOAT_POOL_PTR_RVA) as *const usize);
                let src = (pool_base
                    .wrapping_add((src_slot as u32 as usize).wrapping_mul(0x1E00))
                    .wrapping_add(0x14000)) as *const f32;
                let n_usize = n as usize;
                let submit_fn: SubmitFn = std::mem::transmute(base + PCM_SUBMIT_FN_RVA);
                let pcm_bytes = (n.wrapping_mul(2)) as u32;
                if n_usize <= 16_384 {
                    let mut stack_pcm = AlignedPcm16Stack([0i16; 16_384]);
                    float_to_pcm16_avx2(src, stack_pcm.0.as_mut_ptr(), n_usize);
                    submit_fn(a1 + 0x100, stack_pcm.0.as_ptr(), pcm_bytes, 0, 0);
                } else {
                    let mut heap_pcm = vec![0i16; n_usize];
                    float_to_pcm16_avx2(src, heap_pcm.as_mut_ptr(), n_usize);
                    submit_fn(a1 + 0x100, heap_pcm.as_ptr(), pcm_bytes, 0, 0);
                }
            }
            n
        };

        let set_status_fn: SetStatusFn = std::mem::transmute(base + PCM_SET_STATUS_FN_RVA);
        let release_slot_fn: ReleaseSlotFn = std::mem::transmute(base + PCM_RELEASE_SLOT_FN_RVA);
        // Match retail `0x144e64bfb` / `0x144e64c13`: reload `ctx_slot` from `[a1 + 0x5B58]`.
        let status_slot = *((a1 + 0x5B58) as *const i32);
        set_status_fn(status_slot, 4);
        let release_slot = *((a1 + 0x5B58) as *const i32);
        release_slot_fn(release_slot);
        sample_count.wrapping_mul(2) as u32
    }
}

/// Win64 ABI replacement for `AUDIO_FloatToPcm16Submit` (`sub_144E64B10`, `+0x4e64b10`).
#[cfg(target_arch = "x86_64")]
pub extern "win64" fn recomp_audio_float_to_pcm16_submit(a1: usize) -> u32 {
    let base = IMAGE_BASE.load(Relaxed);
    if base == 0 {
        return 0;
    }
    // SAFETY: `apply()` installs this detour only on AVX2+FMA hosts after `init_base(base)`.
    unsafe { float_to_pcm16_submit_avx2(base, a1) }
}

#[cfg(not(target_arch = "x86_64"))]
pub extern "win64" fn recomp_audio_float_to_pcm16_submit(_a1: usize) -> u32 {
    0
}

// ---------------------------------------------------------------------------
// Installer.

#[cfg(windows)]
pub(crate) unsafe fn apply(base: usize, size: usize, pool: &mut super::DetourPool) -> usize {
    init_base(base);

    #[cfg(target_arch = "x86_64")]
    if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
        tracing::info!("surgical recomp [audio_dsp]: host lacks AVX2+FMA, skipped");
        return 0;
    }

    let targets = [
        FunctionTarget {
            name: "AUDIO_Biquad4WideAvx2",
            offset: AUDIO_BIQUAD_4WIDE_RVA,
            prologue: AUDIO_BIQUAD_4WIDE_PROLOGUE,
            replacement: recomp_audio_biquad_4wide_avx2 as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_BiquadCascade2Tdf2",
            offset: AUDIO_BIQUAD_CASCADE2_RVA,
            prologue: AUDIO_BIQUAD_CASCADE2_PROLOGUE,
            replacement: recomp_audio_biquad_cascade2 as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_VbapFindTriplet",
            offset: AUDIO_VBAP_FIND_TRIPLET_RVA,
            prologue: AUDIO_VBAP_FIND_TRIPLET_PROLOGUE,
            replacement: recomp_audio_vbap_find_triplet as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_VbapAccumulateGains",
            offset: AUDIO_VBAP_ACCUM_GAINS_RVA,
            prologue: AUDIO_VBAP_ACCUM_GAINS_PROLOGUE,
            replacement: recomp_audio_vbap_accum_gains as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_EnvelopeFollower256",
            offset: AUDIO_ENV_FOLLOWER_256_RVA,
            prologue: AUDIO_ENV_FOLLOWER_256_PROLOGUE,
            replacement: recomp_audio_env_follower_256 as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_MixSubmixBusLoop",
            offset: AUDIO_MIX_SUBMIX_BUS_LOOP_RVA,
            prologue: AUDIO_MIX_SUBMIX_BUS_LOOP_PROLOGUE,
            replacement: recomp_audio_mix_submix_bus_loop as *const () as usize,
        },
        FunctionTarget {
            name: "AUDIO_FloatToPcm16Submit",
            offset: AUDIO_FLOAT_TO_PCM16_SUBMIT_RVA,
            prologue: AUDIO_FLOAT_TO_PCM16_SUBMIT_PROLOGUE,
            replacement: recomp_audio_float_to_pcm16_submit as *const () as usize,
        },
    ];

    let mut replaced = 0usize;
    for t in &targets {
        let status = unsafe { super::install_detour(base, size, pool, t) };
        match status {
            RecompStatus::Done => {
                replaced += 1;
                tracing::info!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    "surgical recomp [audio_dsp]: replaced"
                );
            }
            RecompStatus::Differs => {
                tracing::warn!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    "surgical recomp [audio_dsp]: prologue differs, skipped"
                );
            }
            RecompStatus::Failed(why) => {
                tracing::warn!(
                    func = t.name,
                    offset = format_args!("{:#x}", t.offset),
                    why,
                    "surgical recomp [audio_dsp]: detour install failed"
                );
            }
        }
    }
    replaced
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exact bit-for-bit reference model of `sub_144DCD7D0` using scalar lane
    /// extraction matching the 32 `sub_144DCDFC0` calls.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn reference_guest_4wide(
        buf: *mut f32,
        b0: f32,
        b1: f32,
        b2: f32,
        a1: f32,
        a2: f32,
        state: *mut f32,
    ) {
        unsafe {
            let neg_a1 = f32::from_bits(a1.to_bits() ^ 0x8000_0000);
            let neg_a2 = f32::from_bits(a2.to_bits() ^ 0x8000_0000);
            let mut r0 = [0.0f32; 8];
            let mut r1 = [0.0f32; 8];
            let mut r2 = [0.0f32; 8];
            let mut r3 = [0.0f32; 8];
            let v_na1 = _mm256_set1_ps(neg_a1);
            let v_na2 = _mm256_set1_ps(neg_a2);
            let y_r0 = _mm256_setr_ps(0.0, 0.0, 0.0, b0, b1, b2, neg_a1, neg_a2);
            let y_r1 = _mm256_fmadd_ps(y_r0, v_na1, _mm256_setr_ps(0.0, 0.0, b0, b1, b2, 0.0, neg_a2, 0.0));
            let y_r2 = _mm256_fmadd_ps(
                y_r0,
                v_na2,
                _mm256_fmadd_ps(y_r1, v_na1, _mm256_setr_ps(0.0, b0, b1, b2, 0.0, 0.0, 0.0, 0.0)),
            );
            let y_r3 = _mm256_fmadd_ps(
                y_r1,
                v_na2,
                _mm256_fmadd_ps(y_r2, v_na1, _mm256_setr_ps(b0, b1, b2, 0.0, 0.0, 0.0, 0.0, 0.0)),
            );
            _mm256_storeu_ps(r0.as_mut_ptr(), y_r0);
            _mm256_storeu_ps(r1.as_mut_ptr(), y_r1);
            _mm256_storeu_ps(r2.as_mut_ptr(), y_r2);
            _mm256_storeu_ps(r3.as_mut_ptr(), y_r3);

            let c01 = _mm256_setr_ps(r0[0], r1[0], r2[0], r3[0], r0[1], r1[1], r2[1], r3[1]);
            let c23 = _mm256_setr_ps(r0[2], r1[2], r2[2], r3[2], r0[3], r1[3], r2[3], r3[3]);
            let c45 = _mm256_setr_ps(r0[4], r1[4], r2[4], r3[4], r0[5], r1[5], r2[5], r3[5]);
            let c67 = _mm256_setr_ps(r0[6], r1[6], r2[6], r3[6], r0[7], r1[7], r2[7], r3[7]);

            let st = _mm_loadu_ps(state);
            let mut prev_y = _mm256_setr_ps(
                *state, *state, *state, *state,
                *state.add(1), *state.add(1), *state.add(1), *state.add(1),
            );
            let mut prev_x = _mm256_setr_ps(
                *state.add(2), *state.add(2), *state.add(2), *state.add(2),
                *state.add(3), *state.add(3), *state.add(3), *state.add(3),
            );
            let _ = st;
            for off in (0..256).step_by(4) {
                let mut acc = _mm256_fmadd_ps(c67, prev_y, _mm256_mul_ps(prev_x, c45));
                let x = _mm_loadu_ps(buf.add(off));
                let xa: [f32; 4] = std::mem::transmute(x);
                prev_x = _mm256_setr_ps(xa[3], xa[3], xa[3], xa[3], xa[2], xa[2], xa[2], xa[2]);
                let lo_x = _mm256_setr_ps(xa[1], xa[1], xa[1], xa[1], xa[0], xa[0], xa[0], xa[0]);
                acc = _mm256_fmadd_ps(prev_x, c01, acc);
                acc = _mm256_fmadd_ps(c23, lo_x, acc);
                let y = _mm_add_ps(_mm256_extractf128_ps(acc, 1), _mm256_castps256_ps128(acc));
                _mm_storeu_ps(buf.add(off), y);
                let ya: [f32; 4] = std::mem::transmute(y);
                prev_y = _mm256_setr_ps(ya[3], ya[3], ya[3], ya[3], ya[2], ya[2], ya[2], ya[2]);
            }
            let py: [f32; 8] = std::mem::transmute(prev_y);
            let px: [f32; 8] = std::mem::transmute(prev_x);
            *state = py[0];
            *state.add(1) = py[4];
            *state.add(2) = px[0];
            *state.add(3) = px[4];
        }
    }

    fn design_lpf(fc_hz: f64, fs_hz: f64, q: f64) -> (f32, f32, f32, f32, f32) {
        let w0 = 2.0 * std::f64::consts::PI * fc_hz / fs_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 - cos_w0) * 0.5) / a0;
        let b1 = (1.0 - cos_w0) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha) / a0;
        (b0 as f32, b1 as f32, b2 as f32, a1 as f32, a2 as f32)
    }

    fn design_hpf(fc_hz: f64, fs_hz: f64, q: f64) -> (f32, f32, f32, f32, f32) {
        let w0 = 2.0 * std::f64::consts::PI * fc_hz / fs_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        let b0 = ((1.0 + cos_w0) * 0.5) / a0;
        let b1 = -(1.0 + cos_w0) / a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) / a0;
        let a2 = (1.0 - alpha) / a0;
        (b0 as f32, b1 as f32, b2 as f32, a1 as f32, a2 as f32)
    }

    fn test_signal(seed: u32) -> [f32; 256] {
        let mut s = seed;
        let mut out = [0.0f32; 256];
        for (i, slot) in out.iter_mut().enumerate() {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((s >> 8) as f32 / (1u32 << 24) as f32) * 2.0 - 1.0;
            let tone = (i as f32 * 0.13).sin() * 0.5;
            *slot = tone + 0.25 * noise;
        }
        out
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn biquad_4wide_matches_guest_bit_for_bit() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        let filters = [
            design_lpf(800.0, 48000.0, 0.707),
            design_lpf(60.0, 48000.0, 1.2),
            design_hpf(2500.0, 48000.0, 0.9),
            (0.25, -0.5, 0.25, -1.1, 0.45),
        ];
        for (fi, &(b0, b1, b2, a1, a2)) in filters.iter().enumerate() {
            let mut st_ref = [0.12f32, -0.07, 0.31, -0.19];
            let mut st_opt = st_ref;
            for block in 0..4u32 {
                let mut buf_ref = test_signal((fi as u32) * 17 + block + 1);
                let mut buf_opt = buf_ref;
                unsafe {
                    reference_guest_4wide(buf_ref.as_mut_ptr(), b0, b1, b2, a1, a2, st_ref.as_mut_ptr());
                    biquad_4wide_avx2_inner(buf_opt.as_mut_ptr(), b0, b1, b2, a1, a2, st_opt.as_mut_ptr());
                }
                for i in 0..256 {
                    assert_eq!(
                        buf_opt[i].to_bits(),
                        buf_ref[i].to_bits(),
                        "filter={fi} block={block} sample={i}: opt={} ref={}",
                        buf_opt[i],
                        buf_ref[i]
                    );
                }
                for j in 0..4 {
                    assert_eq!(
                        st_opt[j].to_bits(),
                        st_ref[j].to_bits(),
                        "filter={fi} block={block} state[{j}]"
                    );
                }
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn biquad_cascade2_matches_scalar_tdf2_across_blocks_and_filters() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        let filters = [
            design_lpf(1000.0, 48000.0, 0.7071),
            design_lpf(120.0, 48000.0, 0.9),
            design_lpf(20.0, 48000.0, 0.7071),
            design_hpf(3500.0, 48000.0, 0.8),
            design_hpf(80.0, 48000.0, 1.5),
            (0.15, 0.3, 0.15, -0.9, 0.35),
        ];
        for (fi, &(b0, b1, b2, a1, a2)) in filters.iter().enumerate() {
            let mut st_ref = [0.05f32, -0.03, 0.08, -0.02];
            let mut st_opt = st_ref;
            let mut st_f64 = st_ref.map(|v| v as f64);
            let mut max_rel_err = 0.0f32;
            let mut max_f64_rel_err = 0.0f64;
            for block in 0..6u32 {
                let mut buf_ref = test_signal((fi as u32) * 31 + block + 7);
                let mut buf_opt = buf_ref;
                let mut buf_f64 = buf_ref.map(|v| v as f64);
                // Exact f64 TDF-II oracle
                {
                    let (fb0, fb1, fb2, fa1, fa2) = (b0 as f64, b1 as f64, b2 as f64, a1 as f64, a2 as f64);
                    let [mut s0, mut s1, mut s2, mut s3] = st_f64;
                    for sample in &mut buf_f64 {
                        let x = *sample;
                        let y1 = x.mul_add(fb0, s0);
                        let t1 = x.mul_add(fb1, s1);
                        let y2 = y1.mul_add(fb0, s2);
                        let t2 = y1.mul_add(fb1, s3);
                        s0 = (-fa1).mul_add(y1, t1);
                        s1 = fb2.mul_add(x, -(y1 * fa2));
                        s2 = (-fa1).mul_add(y2, t2);
                        *sample = y2;
                        s3 = fb2.mul_add(y1, -(y2 * fa2));
                    }
                    // ABI boundary: state is stored in `*mut f32` between blocks.
                    st_f64 = [
                        s0 as f32 as f64,
                        s1 as f32 as f64,
                        s2 as f32 as f64,
                        s3 as f32 as f64,
                    ];
                }
                let ret = unsafe {
                    biquad_cascade2_scalar(buf_ref.as_mut_ptr(), b0, b1, b2, a1, a2, st_ref.as_mut_ptr());
                    biquad_cascade2_avx2_inner(buf_opt.as_mut_ptr(), b0, b1, b2, a1, a2, st_opt.as_mut_ptr())
                };
                assert_eq!(ret, st_opt.as_mut_ptr());
                for i in 0..256 {
                    let rel = (buf_opt[i] - buf_ref[i]).abs() / (1.0 + buf_ref[i].abs());
                    max_rel_err = max_rel_err.max(rel);
                    let f64_rel = (buf_opt[i] as f64 - buf_f64[i]).abs() / (1.0 + buf_f64[i].abs());
                    max_f64_rel_err = max_f64_rel_err.max(f64_rel);
                }
                for j in 0..4 {
                    let rel = (st_opt[j] - st_ref[j]).abs() / (1.0 + st_ref[j].abs());
                    max_rel_err = max_rel_err.max(rel);
                    let f64_rel = (st_opt[j] as f64 - st_f64[j]).abs() / (1.0 + st_f64[j].abs());
                    max_f64_rel_err = max_f64_rel_err.max(f64_rel);
                }
            }
            // Exact mathematical TDF-II parity (f64 oracle, < 1e-6 across all filters including 20 Hz).
            assert!(
                max_f64_rel_err < 1e-6,
                "filter={fi} f64_rel_err={max_f64_rel_err}"
            );
            // Retail f32 scalar parity (low-cutoff resonant filters lose precision in f32 scalar).
            let scalar_tol = 2e-3;
            assert!(
                max_rel_err < scalar_tol,
                "filter={fi} ({b0},{b1},{b2},{a1},{a2}) max_rel_err={max_rel_err}"
            );
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn reference_vbap_find_triplet(mode: i32, dir: [f32; 4], mats: &[[f32; 12]]) -> (u32, [f32; 4]) {
        unsafe {
            let mut out = [0.0f32; 4];
            let mut res = u32::MAX;
            let m = (mode as u32) & 0xFFFF_FFFD;
            let d = _mm_loadu_ps(dir.as_ptr());
            let zero = _mm_setzero_ps();
            if m == 1 {
                let v_eps = _mm_set1_ps(f32::from_bits(0x3586_37BD));
                for (i, mat) in mats.iter().enumerate() {
                    let r0 = _mm_loadu_ps(mat.as_ptr());
                    let r1 = _mm_loadu_ps(mat.as_ptr().add(4));
                    let r2 = _mm_loadu_ps(mat.as_ptr().add(8));
                    let t0 = _mm_unpacklo_ps(r0, r2);
                    let t1 = _mm_unpacklo_ps(r1, zero);
                    let t2 = _mm_unpackhi_ps(r0, r2);
                    let t3 = _mm_unpackhi_ps(r1, zero);
                    let col0 = _mm_unpacklo_ps(t0, t1);
                    let col1 = _mm_unpackhi_ps(t0, t1);
                    let col2 = _mm_unpacklo_ps(t2, t3);
                    let g = _mm_fmadd_ps(
                        _mm_shuffle_ps(d, d, 0xAA),
                        col2,
                        _mm_fmadd_ps(_mm_shuffle_ps(d, d, 0x55), col1, _mm_mul_ps(_mm_shuffle_ps(d, d, 0x00), col0)),
                    );
                    let norm = vbap_normalize_vec3_exact(g, true);
                    if (_mm_movemask_ps(_mm_cmp_ps(v_eps, norm, _CMP_LT_OQ)) & 7) == 7 {
                        _mm_storeu_ps(out.as_mut_ptr(), norm);
                        res = (i as u32) * 3;
                    }
                }
            } else if m == 0 {
                let mut best_min = _mm_set1_ps(f32::from_bits(0xFF7F_FFFF));
                let mut best_neg = _mm_set1_ps(3.0f32);
                let one = _mm_set1_ps(1.0f32);
                for (i, mat) in mats.iter().enumerate() {
                    let r0 = _mm_loadu_ps(mat.as_ptr());
                    let r1 = _mm_loadu_ps(mat.as_ptr().add(4));
                    let r2 = _mm_loadu_ps(mat.as_ptr().add(8));
                    let t0 = _mm_unpacklo_ps(r0, r2);
                    let t1 = _mm_unpacklo_ps(r1, zero);
                    let t2 = _mm_unpackhi_ps(r0, r2);
                    let t3 = _mm_unpackhi_ps(r1, zero);
                    let col0 = _mm_unpacklo_ps(t0, t1);
                    let col1 = _mm_unpackhi_ps(t0, t1);
                    let col2 = _mm_unpacklo_ps(t2, t3);
                    let g = _mm_fmadd_ps(
                        _mm_shuffle_ps(d, d, 0xAA),
                        col2,
                        _mm_fmadd_ps(_mm_shuffle_ps(d, d, 0x55), col1, _mm_mul_ps(_mm_shuffle_ps(d, d, 0x00), col0)),
                    );
                    let min_g = _mm_min_ps(_mm_min_ps(_mm_shuffle_ps(g, g, 0x00), _mm_shuffle_ps(g, g, 0x55)), _mm_shuffle_ps(g, g, 0xAA));
                    if _mm_movemask_ps(_mm_cmp_ps(best_min, min_g, _CMP_LT_OQ)) != 0 {
                        let mask = _mm_and_ps(_mm_cmp_ps(g, zero, _CMP_NEQ_UQ), _mm_or_ps(g, one));
                        let neg = _mm_blendv_ps(zero, one, mask);
                        let h1 = _mm_hadd_ps(neg, neg);
                        let h2 = _mm_hadd_ps(h1, h1);
                        if _mm_movemask_ps(_mm_cmp_ps(h2, best_neg, _CMP_LE_OQ)) != 0 {
                            _mm_storeu_ps(out.as_mut_ptr(), g);
                            res = (i as u32) * 3;
                            best_min = min_g;
                            best_neg = h2;
                        }
                    }
                }
            }
            (res, out)
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn vbap_find_triplet_and_accum_match_reference_bit_for_bit() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        // Build 11 synthetic speaker-triplet inverse matrices (odd count exercises AVX2 pair + scalar tail).
        let mut mats = vec![[0.0f32; 12]; 11];
        for (i, mat) in mats.iter_mut().enumerate() {
            let ang = (i as f32) * 0.57;
            let (s, c) = (ang.sin(), ang.cos());
            *mat = [
                c, -s, 0.25 * (i as f32 - 5.0), 0.0,
                s, c, -0.15 * (i as f32 - 3.0), 0.0,
                -0.2 * c, 0.3 * s, 0.8 + 0.05 * (i as f32), 0.0,
            ];
        }
        #[repr(C)]
        struct MockMesh {
            _pad: u32,
            count: i32,
            mats: *const f32,
        }
        let mesh = MockMesh {
            _pad: 0,
            count: mats.len() as i32,
            mats: mats.as_ptr().cast(),
        };
        let dirs: [[f32; 4]; 6] = [
            [0.6, 0.7, 0.35, 0.0],
            [-0.4, 0.8, 0.45, 0.0],
            [0.1, -0.9, 0.4, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.95, 0.05, 0.3, 0.0],
            [-0.0, -0.0, 0.0, 0.0],
        ];
        for mode in [0i32, 1, 2, 3, 4] {
            for &dir in &dirs {
                let (ref_idx, ref_w) = unsafe { reference_vbap_find_triplet(mode, dir, &mats) };
                let mut opt_w = [99.0f32; 4];
                let opt_idx = recomp_audio_vbap_find_triplet(
                    mode,
                    dir.as_ptr(),
                    (&mesh as *const MockMesh).cast(),
                    opt_w.as_mut_ptr(),
                ) as u32;
                assert_eq!(opt_idx, ref_idx, "mode={mode} dir={dir:?}");
                for k in 0..4 {
                    assert_eq!(
                        opt_w[k].to_bits(),
                        ref_w[k].to_bits(),
                        "mode={mode} dir={dir:?} lane={k}: opt={} ref={}",
                        opt_w[k],
                        ref_w[k]
                    );
                }
            }
        }

        // Verify AUDIO_VbapAccumulateGains against cached vs uncached paths.
        #[repr(C)]
        struct MockSpeakerCfg {
            _pad0: u64,
            idx_tbl: *const u16,
            _pad1: [u8; 16],
            mesh: MockMesh,
        }
        let idx_tbl: Vec<u16> = (0..(mats.len() * 3)).map(|k| (k % 8) as u16).collect();
        let cfg = MockSpeakerCfg {
            _pad0: 0,
            idx_tbl: idx_tbl.as_ptr(),
            _pad1: [0; 16],
            mesh: MockMesh {
                _pad: 0,
                count: mats.len() as i32,
                mats: mats.as_ptr().cast(),
            },
        };
        let weights = [1.0f32, 0.5, 0.75, 0.25, 1.25, 0.8];
        let mut cached_idx = [0u32; 6];
        let mut cached_w = [[0.0f32; 4]; 6];
        for (k, &dir) in dirs.iter().enumerate() {
            let (idx, w) = unsafe { reference_vbap_find_triplet(1, dir, &mats) };
            cached_idx[k] = idx;
            cached_w[k] = w;
        }
        let mut out_uncached = [0.0f32; 8];
        let mut out_cached = [0.0f32; 8];
        let r1 = recomp_audio_vbap_accum_gains(
            1,
            dirs.as_ptr().cast(),
            weights.as_ptr(),
            dirs.len() as u32,
            (&cfg as *const MockSpeakerCfg).cast(),
            out_uncached.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
        );
        let r2 = recomp_audio_vbap_accum_gains(
            1,
            dirs.as_ptr().cast(),
            weights.as_ptr(),
            dirs.len() as u32,
            (&cfg as *const MockSpeakerCfg).cast(),
            out_cached.as_mut_ptr(),
            cached_idx.as_ptr(),
            cached_w.as_ptr().cast(),
        );
        assert_eq!(r1, r2);
        for ch in 0..8 {
            assert_eq!(out_uncached[ch].to_bits(), out_cached[ch].to_bits(), "ch={ch}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn env_follower_256_matches_scalar_reference_across_attack_release_transitions() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        let params = [
            (0.002f32, 0.050f32),
            (0.0005, 0.150),
            (0.010, 0.010),
            (0.050, 0.002),
            (1e-6, 0.250),
        ];
        let tiny = f32::from_bits(0x2338_77AA);
        for (pi, &(atk, rel)) in params.iter().enumerate() {
            let (c_atk, c_rel) = unsafe { env_follower_coeffs(atk, rel) };
            let mut st_ref = [0.15f32; 4];
            let mut st_opt = st_ref;
            let mut max_err = 0.0f32;
            for block in 0..4u32 {
                // Mix pure release tails, sharp attack bursts, and sub-tiny silence.
                let mut buf_ref = [0.0f32; 256];
                for i in 0..256 {
                    let t = i as f32 + (block as f32) * 256.0 + (pi as f32) * 13.0;
                    buf_ref[i] = if (i / 32) % 3 == 0 {
                        0.0
                    } else if i % 29 == 0 {
                        0.95
                    } else {
                        (t * 0.11).sin().abs() * 0.4
                    };
                }
                let mut buf_opt = buf_ref;
                // Exact retail scalar recurrence
                let mut env = st_ref[0];
                for s in &mut buf_ref {
                    let x = *s;
                    let c = if x <= env { c_rel } else { c_atk };
                    env = c.mul_add(env - x, x);
                    *s = if tiny <= env { env } else { 0.0 };
                }
                st_ref = [env; 4];

                let ret = recomp_audio_env_follower_256(buf_opt.as_mut_ptr(), atk, rel, st_opt.as_mut_ptr());
                assert_eq!(ret, 0x400);
                for i in 0..256 {
                    max_err = max_err.max((buf_opt[i] - buf_ref[i]).abs());
                }
                for j in 0..4 {
                    max_err = max_err.max((st_opt[j] - st_ref[j]).abs());
                }
            }
            assert!(max_err < 2e-6, "params={pi} ({atk},{rel}) max_err={max_err}");
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn biquad_4wide_impulses_chirps_resonant_and_denormals() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        let filters = [
            design_lpf(400.0, 48000.0, 12.0),  // sharp resonant LPF
            design_hpf(150.0, 48000.0, 8.0),   // resonant HPF
            design_lpf(45.0, 48000.0, 0.707),  // very low cutoff
            design_lpf(12000.0, 48000.0, 4.0), // high cutoff
        ];
        let mut signals = vec![[0.0f32; 256]; 4];
        signals[0][0] = 1.0; // unit impulse
        for (i, s) in signals[1].iter_mut().enumerate() {
            // logarithmic-style chirp
            let t = i as f32 / 256.0;
            *s = (t * t * 180.0).sin() * 0.8;
        }
        for (i, s) in signals[2].iter_mut().enumerate() {
            // subnormal / denormal edge values
            let mag = f32::from_bits(1 + (i as u32 * 97) % 0x007F_FFFF);
            *s = if i & 1 == 0 { mag } else { -mag };
        }
        for (i, s) in signals[3].iter_mut().enumerate() {
            *s = if i % 16 == 0 { 1.0 } else if i % 16 == 8 { -1.0 } else { 0.0 };
        }

        for (fi, &(b0, b1, b2, a1, a2)) in filters.iter().enumerate() {
            for (si, sig) in signals.iter().enumerate() {
                let mut buf_ref = *sig;
                let mut buf_opt = *sig;
                let mut st_ref = [0.0f32; 4];
                let mut st_opt = [0.0f32; 4];
                unsafe {
                    reference_guest_4wide(buf_ref.as_mut_ptr(), b0, b1, b2, a1, a2, st_ref.as_mut_ptr());
                    biquad_4wide_avx2_inner(buf_opt.as_mut_ptr(), b0, b1, b2, a1, a2, st_opt.as_mut_ptr());
                }
                for i in 0..256 {
                    let err = (buf_opt[i] - buf_ref[i]).abs();
                    assert!(err < 1e-6, "fi={fi} si={si} i={i} err={err}");
                    assert_eq!(
                        buf_opt[i].to_bits(),
                        buf_ref[i].to_bits(),
                        "fi={fi} si={si} i={i} bit mismatch: opt={} ref={}",
                        buf_opt[i],
                        buf_ref[i]
                    );
                }
                for j in 0..4 {
                    assert_eq!(st_opt[j].to_bits(), st_ref[j].to_bits(), "fi={fi} si={si} st[{j}]");
                }
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn mix_submix_gain_flip_matches_scalar() {
        if !std::arch::is_x86_feature_detected!("avx2") {
            return;
        }
        let mut entry = [0.0f32; 32];
        for (i, slot) in entry.iter_mut().enumerate() {
            *slot = match i {
                0 => 0.0,
                1 => -0.0,
                2 => f32::from_bits(1),
                3 => -f32::from_bits(1),
                _ => (i as f32 - 15.5) * 0.125,
            };
        }
        for negate in [false, true] {
            let mut cur = [0.0f32; 16];
            let mut prev = [0.0f32; 16];
            unsafe { load_gains_128_avx2(entry.as_ptr(), negate, cur.as_mut_ptr(), prev.as_mut_ptr()) };
            for i in 0..16 {
                let exp_c = if negate { entry[i].to_bits() ^ 0x8000_0000 } else { entry[i].to_bits() };
                let exp_p = if negate { entry[i + 16].to_bits() ^ 0x8000_0000 } else { entry[i + 16].to_bits() };
                assert_eq!(cur[i].to_bits(), exp_c, "negate={negate} cur[{i}]");
                assert_eq!(prev[i].to_bits(), exp_p, "negate={negate} prev[{i}]");
            }
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn float_to_pcm16_matches_retail_exact() {
        if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
            return;
        }
        // Exact retail reference matching sub_144E64B10:
        // - full 8-sample blocks: vmulps(32767.0) -> vcvtps2dq -> vpackssdw
        // - 1..=7 tail samples: vfmadd231ps(32767.0, 0.5) -> vroundps(9) -> vcvttps2dq -> vpackssdw
        #[target_feature(enable = "avx2,fma")]
        unsafe fn ref_retail(src: &[f32], dst: &mut [i16]) {
            unsafe {
                let full8 = src.len() & !7;
                let scale = _mm_set1_ps(32767.0f32);
                let mut i = 0usize;
                while i < full8 {
                    let v0 = _mm_mul_ps(_mm_loadu_ps(src.as_ptr().add(i)), scale);
                    let v1 = _mm_mul_ps(_mm_loadu_ps(src.as_ptr().add(i + 4)), scale);
                    let packed = _mm_packs_epi32(_mm_cvtps_epi32(v0), _mm_cvtps_epi32(v1));
                    _mm_storeu_si128(dst.as_mut_ptr().add(i).cast(), packed);
                    i += 8;
                }
                let rem = src.len() - full8;
                if rem > 0 {
                    let mut tmp_in = [0.0f32; 8];
                    tmp_in[..rem].copy_from_slice(&src[full8..]);
                    let v = _mm256_loadu_ps(tmp_in.as_ptr());
                    let s256 = _mm256_set1_ps(32767.0f32);
                    let h256 = _mm256_set1_ps(0.5f32);
                    let ints = _mm256_cvttps_epi32(_mm256_round_ps::<0x09>(_mm256_fmadd_ps(v, s256, h256)));
                    let packed = _mm_packs_epi32(_mm256_castsi256_si128(ints), _mm256_extracti128_si256(ints, 1));
                    let mut tmp_out = [0i16; 8];
                    _mm_storeu_si128(tmp_out.as_mut_ptr().cast(), packed);
                    dst[full8..].copy_from_slice(&tmp_out[..rem]);
                }
            }
        }

        let specials: [f32; 16] = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            1.5,
            -1.5,
            2.0,
            -2.0,
            0.5 / 32767.0,
            -0.5 / 32767.0,
            1.5 / 32767.0,
            -1.5 / 32767.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.123456,
        ];

        for &len in &[0usize, 1, 7, 8, 9, 15, 16, 17, 23, 24, 25, 1920] {
            let mut src = Vec::with_capacity(len);
            for i in 0..len {
                if i < specials.len() {
                    src.push(specials[i]);
                } else {
                    src.push(((i as f32) * 0.173).sin() * 1.15);
                }
            }
            let mut got = vec![0x5555i16; len];
            let mut expected = vec![0x5555i16; len];
            unsafe {
                float_to_pcm16_avx2(src.as_ptr(), got.as_mut_ptr(), len);
                ref_retail(&src, &mut expected);
            }
            assert_eq!(got, expected, "mismatch for len={len}");
        }
    }
}
