//! Opt-in texture mip LOD bias (`LARP_MIP_BIAS`, default OFF).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/mip_bias.rs`
//! (GPL-3.0-or-later).
//!
//! Supported values:
//! - unset / empty / `off` / `0`: untouched (title's own bias).
//! - `auto`: NVIDIA DLSS formula (`log2(render_w / display_w) - 1.0`), active
//!   when an upscaler context has live dimensions.
//! - `auto-soft`: softer formula (`log2(render_w / display_w)`), matching XeSS /
//!   flicker-free DLSS guidance.
//! - `<float>` (e.g. `-0.7`, `-1.0`): fixed offset clamped to `[-16.0, 16.0]`.
//!
//! Preserves point samplers, comparison samplers, min/max reduction samplers,
//! and flat-LOD samplers (`MinLOD >= MaxLOD`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::D3D12_SAMPLER_DESC;

pub const SWITCH: &str = "LARP_MIP_BIAS";
const MAX_OFFSET: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Off,
    Auto,
    AutoSoft,
    Offset(f32),
}

pub fn parse(value: &str) -> Mode {
    let value = value.trim();
    if value.is_empty() || value.eq_ignore_ascii_case("off") {
        return Mode::Off;
    }
    if value.eq_ignore_ascii_case("auto") {
        return Mode::Auto;
    }
    if value.eq_ignore_ascii_case("auto-soft") {
        return Mode::AutoSoft;
    }
    match value.parse::<f32>() {
        Ok(v) if v.is_finite() && v != 0.0 => Mode::Offset(v.clamp(-MAX_OFFSET, MAX_OFFSET)),
        _ => Mode::Off,
    }
}

fn pack(mode: Mode) -> u64 {
    match mode {
        Mode::Off => 0,
        Mode::Auto => 1 << 32,
        Mode::AutoSoft => 2 << 32,
        Mode::Offset(v) => (3 << 32) | u64::from(v.to_bits()),
    }
}

fn unpack(word: u64) -> Mode {
    match word >> 32 {
        1 => Mode::Auto,
        2 => Mode::AutoSoft,
        3 => Mode::Offset(f32::from_bits(word as u32)),
        _ => Mode::Off,
    }
}

fn cell() -> &'static AtomicU64 {
    static CELL: OnceLock<AtomicU64> = OnceLock::new();
    CELL.get_or_init(|| {
        let raw = std::env::var(SWITCH)
            .or_else(|_| std::env::var("DARNER_MIP_BIAS"))
            .unwrap_or_default();
        let mode = parse(&raw);
        if mode != Mode::Off {
            tracing::info!(?mode, "LARP_MIP_BIAS: texture LOD bias enabled for filtering samplers");
        }
        AtomicU64::new(pack(mode))
    })
}

pub fn set(value: &str) {
    let new = parse(value);
    if cell().swap(pack(new), Relaxed) != pack(new) {
        tracing::info!(mode = ?new, "LARP_MIP_BIAS: texture LOD bias updated for new samplers");
    }
}

fn offset_for(mode: Mode, sizes: Option<([u32; 2], [u32; 2])>) -> Option<f32> {
    match mode {
        Mode::Off => None,
        Mode::Offset(v) => Some(v),
        Mode::Auto | Mode::AutoSoft => {
            let ([rw, _], [dw, _]) = sizes?;
            if rw == 0 || dw == 0 || rw >= dw {
                return None;
            }
            let ratio = (rw as f32) / (dw as f32);
            let bias = ratio.log2() - if mode == Mode::Auto { 1.0 } else { 0.0 };
            Some(bias.clamp(-MAX_OFFSET, MAX_OFFSET))
        }
    }
}

pub(crate) fn apply(mut desc: D3D12_SAMPLER_DESC, offset: Option<f32>) -> D3D12_SAMPLER_DESC {
    let Some(bias) = offset else { return desc };
    let filter = desc.Filter.0;
    // Reduction bits [8:7]: 0 = standard, 1 = comparison, 2 = min, 3 = max.
    let reduction = (filter >> 7) & 3;
    // Anisotropic bit (0x40) or linear min/mag/mip bits (0x14 / 0x01).
    let has_mip_linear = (filter & 0x40) != 0 || (filter & 0x01) != 0;
    let point_only = (filter & 0x40) == 0 && (filter & 0x14) == 0;
    if reduction != 0 || desc.MinLOD >= desc.MaxLOD || point_only || !has_mip_linear {
        return desc;
    }
    desc.MipLODBias = (desc.MipLODBias + bias).clamp(-16.0, 15.99);
    desc
}

#[inline]
pub(crate) fn adjust(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let mode = unpack(cell().load(Relaxed));
    if mode == Mode::Off {
        return desc;
    }
    let offset = offset_for(mode, crate::dlss::live_sizes());
    apply(desc, offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Direct3D12::D3D12_FILTER;

    fn desc(filter: i32, min_lod: f32, max_lod: f32, bias: f32) -> D3D12_SAMPLER_DESC {
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER(filter),
            MinLOD: min_lod,
            MaxLOD: max_lod,
            MipLODBias: bias,
            ..Default::default()
        }
    }

    #[test]
    fn parses_modes_and_computes_auto_formulas() {
        assert_eq!(parse(""), Mode::Off);
        assert_eq!(parse("0"), Mode::Off);
        assert_eq!(parse("auto"), Mode::Auto);
        assert_eq!(parse("AUTO-SOFT"), Mode::AutoSoft);
        assert_eq!(parse("-0.75"), Mode::Offset(-0.75));
        assert_eq!(parse("-99"), Mode::Offset(-16.0));
        let auto = offset_for(Mode::Auto, Some(([960, 540], [1920, 1080]))).unwrap();
        assert!((auto - (-2.0)).abs() < 1e-4, "{auto}");
        let soft = offset_for(Mode::AutoSoft, Some(([960, 540], [1920, 1080]))).unwrap();
        assert!((soft - (-1.0)).abs() < 1e-4, "{soft}");
    }

    #[test]
    fn applies_to_filtering_samplers_and_skips_point_comparison_flat() {
        // Trilinear (0x15) and anisotropic (0x55) receive bias.
        let tri = apply(desc(0x15, 0.0, 15.0, 0.0), Some(-1.0));
        assert!((tri.MipLODBias - (-1.0)).abs() < 1e-4);
        let aniso = apply(desc(0x55, 0.0, 15.0, -0.5), Some(-1.0));
        assert!((aniso.MipLODBias - (-1.5)).abs() < 1e-4);
        // Point (0x00), comparison (0x95), reduction (0x115), flat LOD, and bilinear-without-mip (0x14) untouched.
        for d in [
            desc(0x00, 0.0, 15.0, 0.0),
            desc(0x95, 0.0, 15.0, 0.0),
            desc(0x115, 0.0, 15.0, 0.0),
            desc(0x15, 0.0, 0.0, 0.0),
            desc(0x14, 0.0, 15.0, 0.0),
        ] {
            assert_eq!(apply(d, Some(-1.0)).MipLODBias, d.MipLODBias);
        }
    }
}
