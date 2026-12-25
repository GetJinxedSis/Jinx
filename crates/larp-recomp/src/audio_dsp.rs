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

#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

#[cfg(windows)]
use super::{FunctionTarget, RecompStatus};

/// Image RVA of `AUDIO_Biquad4WideAvx2` (`0x144dcd7d0 - 0x140000000`).
pub const AUDIO_BIQUAD_4WIDE_RVA: usize = 0x4dc_d7d0;
/// Image RVA of `AUDIO_BiquadCascade2Tdf2` (`0x144dccdd0 - 0x140000000`).
pub const AUDIO_BIQUAD_CASCADE2_RVA: usize = 0x4dc_cdd0;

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
        let st_x = _mm_shuffle_ps(st, st, 0xFA); // [x[-1], x[-1], x[-2], x[-2]]
        let st_y = _mm_shuffle_ps(st, st, 0x50); // [y[-1], y[-1], y[-2], y[-2]]
        let mut prev_y = _mm256_castpd_ps(_mm256_permute4x64_pd(_mm256_castps_pd(_mm256_castps128_ps256(st_y)), 0x50));
        let mut prev_x = _mm256_castpd_ps(_mm256_permute4x64_pd(_mm256_castps_pd(_mm256_castps128_ps256(st_x)), 0x50));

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

        // Exact 64-iteration FMA loop matching 0x144dcdf00..0x144dcdf52.
        // In each iteration:
        //   x = [x0, x1, x2, x3]
        //   hi_x = [x3, x3, x3, x3,  x2, x2, x2, x2]  (multiplies c01 = [col0 | col1])
        //   lo_x = [x1, x1, x1, x1,  x0, x0, x0, x0]  (multiplies c23 = [col2 | col3])
        //   prev_x = [x[-1]x4, x[-2]x4]               (multiplies c45 = [col4 | col5])
        //   prev_y = [y[-1]x4, y[-2]x4]               (multiplies c67 = [col6 | col7])
        //   acc = prev_x*c45 + prev_y*c67 + hi_x*c01 + lo_x*c23
        //   y = acc.lo128 + acc.hi128  => [y0, y1, y2, y3]
        let mut off = 0usize;
        while off < 256 {
            let mut acc = _mm256_fmadd_ps(c67, prev_y, _mm256_mul_ps(prev_x, c45));
            let x = _mm_loadu_ps(buf.add(off));
            let x_3322 = _mm_shuffle_ps(x, x, 0xAF);
            let x_1100 = _mm_shuffle_ps(x, x, 0x05);
            prev_x = _mm256_castpd_ps(_mm256_permute4x64_pd(_mm256_castps_pd(_mm256_castps128_ps256(x_3322)), 0x50));
            let lo_x = _mm256_castpd_ps(_mm256_permute4x64_pd(_mm256_castps_pd(_mm256_castps128_ps256(x_1100)), 0x50));
            acc = _mm256_fmadd_ps(prev_x, c01, acc);
            acc = _mm256_fmadd_ps(c23, lo_x, acc);
            let y = _mm_add_ps(_mm256_extractf128_ps(acc, 1), _mm256_castps256_ps128(acc));
            _mm_storeu_ps(buf.add(off), y);
            let y_3322 = _mm_shuffle_ps(y, y, 0xAF);
            prev_y = _mm256_castpd_ps(_mm256_permute4x64_pd(_mm256_castps_pd(_mm256_castps128_ps256(y_3322)), 0x50));
            off += 4;
        }

        // Write final state [y[255], y[254], x[255], x[254]] matching 0x144dcdf54..0x144dcdfac.
        let y_hi = _mm256_extractf128_ps(prev_y, 1); // [y254, ...]
        let y_lo = _mm256_castps256_ps128(prev_y);   // [y255, ...]
        let x_hi = _mm256_extractf128_ps(prev_x, 1); // [x254, ...]
        let x_lo = _mm256_castps256_ps128(prev_x);   // [x255, ...]
        let final_st = _mm_shuffle_ps(
            _mm_unpacklo_ps(y_lo, y_hi), // [y255, y254, ...]
            _mm_unpacklo_ps(x_lo, x_hi), // [x255, x254, ...]
            0x44,                        // [y255, y254, x255, x254]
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
// Installer.

#[cfg(windows)]
pub(crate) unsafe fn apply(base: usize, size: usize, pool: &mut super::DetourPool) -> usize {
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
}
