//! `LARP_ANISO` (default off / `0`; `2`, `4`, `8`, or `16`): enforces a minimum
//! anisotropic filtering level on the title's mip-ranged linear/anisotropic
//! samplers while leaving point, flat-LOD, and min/max reduction samplers
//! untouched. Comparison samplers preserve comparison mode (`0xd5`).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/aniso.rs` (GPL-3.0-or-later).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::{D3D12_FILTER, D3D12_SAMPLER_DESC};

pub const SWITCH: &str = "LARP_ANISO";

pub fn parse(value: &str) -> u32 {
    match value.trim().trim_end_matches(['x', 'X']).parse::<u32>() {
        Ok(n) if n >= 16 => 16,
        Ok(n) if n >= 8 => 8,
        Ok(n) if n >= 4 => 4,
        Ok(n) if n >= 2 => 2,
        _ => 0,
    }
}

fn cell() -> &'static AtomicU32 {
    static CELL: OnceLock<AtomicU32> = OnceLock::new();
    CELL.get_or_init(|| {
        let raw = std::env::var(SWITCH)
            .or_else(|_| std::env::var("DARNER_ANISO"))
            .unwrap_or_default();
        AtomicU32::new(parse(&raw))
    })
}

pub fn set(value: &str) {
    let new = parse(value);
    if cell().swap(new, Relaxed) != new {
        tracing::info!(
            strength = new,
            "LARP_ANISO: anisotropic filtering updated for new samplers (0 off)"
        );
    }
}

pub(crate) fn apply(mut desc: D3D12_SAMPLER_DESC, strength: u32) -> D3D12_SAMPLER_DESC {
    let filter = desc.Filter.0;
    let reduction = (filter >> 7) & 3;
    let point = filter & 0x40 == 0 && filter & 0x14 == 0;
    if strength == 0 || reduction > 1 || desc.MinLOD >= desc.MaxLOD || point {
        return desc;
    }
    // 0x55 = anisotropic, 0xd5 = comparison anisotropic (reduction == 1).
    desc.Filter = D3D12_FILTER(0x55 | (reduction << 7));
    desc.MaxAnisotropy = desc.MaxAnisotropy.max(strength).min(16);
    desc
}

#[inline]
pub(crate) fn adjust(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let strength = cell().load(Relaxed);
    if strength == 0 {
        return desc;
    }
    static ANNOUNCED: std::sync::Once = std::sync::Once::new();
    ANNOUNCED.call_once(|| {
        tracing::info!(strength, "LARP_ANISO: filtering samplers upgraded to anisotropic");
    });
    apply(desc, strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(filter: i32, min_lod: f32, max_lod: f32) -> D3D12_SAMPLER_DESC {
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER(filter),
            MaxAnisotropy: 1,
            MinLOD: min_lod,
            MaxLOD: max_lod,
            ..Default::default()
        }
    }

    #[test]
    fn parse_steps() {
        assert_eq!(parse("16"), 16);
        assert_eq!(parse("8x"), 8);
        assert_eq!(parse("6"), 4);
        assert_eq!(parse("2"), 2);
        assert_eq!(parse("1"), 0);
        assert_eq!(parse(""), 0);
        assert_eq!(parse("off"), 0);
        assert_eq!(parse("99"), 16);
    }

    #[test]
    fn upgrades_filtering_samplers_and_preserves_higher_or_comparison() {
        let trilinear = apply(desc(0x15, 0.0, 15.0), 16);
        assert_eq!((trilinear.Filter.0, trilinear.MaxAnisotropy), (0x55, 16));
        let mut own = desc(0x55, 0.0, 15.0);
        own.MaxAnisotropy = 16;
        assert_eq!(apply(own, 4).MaxAnisotropy, 16);
        assert_eq!(apply(desc(0x95, 0.0, 15.0), 8).Filter.0, 0xd5);
    }

    #[test]
    fn preserves_point_reduction_flat_and_off() {
        for (d, s) in [
            (desc(0x00, 0.0, 15.0), 16),
            (desc(0x115, 0.0, 15.0), 16),
            (desc(0x15, 0.0, 0.0), 16),
            (desc(0x15, 0.0, 15.0), 0),
        ] {
            let out = apply(d, s);
            assert_eq!((out.Filter.0, out.MaxAnisotropy), (d.Filter.0, d.MaxAnisotropy));
        }
    }
}
