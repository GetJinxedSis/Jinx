//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        self.host_with_aniso16(crate::pipeline::samplers::aniso16_enabled())
    }

    fn host_with_aniso16(&self, aniso16: bool) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        // CreateSamplerX encodes point sampling as ANISO_POINT on both
        // axes. At 1x this is one point tap. D3D12's anisotropic filter
        // (especially with LARP_ANISO_16) would blend neighbouring texels
        // and force linear mip filtering.
        let point_1x = self.mag == 2 && self.min == 2 && self.anisotropy == 1;
        let aniso = !point_1x && (self.mag >= 2 || self.min >= 2);
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                if aniso16 { 16 } else { self.anisotropy.clamp(1, 16) }
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// Secondary LOD bias in the sampler's signed 1.4 field (`LOD_BIAS_SEC`).
/// Truncates magnitude toward zero and limits to `[-31/16, +31/16]`.
/// The title also sends a NaN when resetting the upscaler; it must not reach D3D12.
fn secondary_bias(second: f32) -> f32 {
    if !second.is_finite() {
        return 0.0;
    }
    (second * 16.0).trunc().clamp(-31.0, 31.0) / 16.0
}

/// The host's level bias for the console description's two bias words: LOD bias (word 11) and
/// secondary LOD bias (word 12). When the secondary bias is negative (marked by the title for its
/// upscaler), `offset` optionally eases it toward `0.0` (never past `0.0`). Default offset is
/// `0.0` so DLSS/FSR/XeSS receive full-resolution texture detail for temporal reconstruction.
fn level_bias_with_offset(first: f32, second: f32, offset: f32) -> f32 {
    let number = |v: f32| if v.is_finite() { v } else { 0.0 };
    let second = secondary_bias(second);
    let second = if second < 0.0 {
        (second + offset).min(0.0)
    } else {
        second
    };
    let sum = number(first) + second;
    sum.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

fn level_bias(first: f32, second: f32) -> f32 {
    let sec_quant = secondary_bias(second);
    let off = if sec_quant < 0.0 {
        offset_for(sec_quant)
    } else {
        0.0
    };
    level_bias_with_offset(first, second, off)
}

/// Full title secondary mip bias by default (`0.0f32`; negative = `auto` scale-softened).
static OFFSET_BITS: AtomicU32 = AtomicU32::new(0x0000_0000);

fn upscaler_bias_offset() -> f32 {
    static FROM_ENV: std::sync::Once = std::sync::Once::new();
    FROM_ENV.call_once(|| {
        let v = std::env::var("LARP_TEXTURE_BIAS").ok();
        let v = v.as_deref().map(str::trim);
        if v.is_some_and(|s| s.eq_ignore_ascii_case("auto")) {
            OFFSET_BITS.store((-1.0_f32).to_bits(), Ordering::Relaxed);
        } else if let Some(n) = v
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
        {
            OFFSET_BITS.store(n.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
        }
    });
    f32::from_bits(OFFSET_BITS.load(Ordering::Relaxed))
}

fn offset_for(second: f32) -> f32 {
    let set = upscaler_bias_offset();
    if set >= 0.0 {
        set
    } else {
        auto_offset(second)
    }
}

/// Computes the auto mip-bias softening offset for a given upscaler `scale` and secondary bias:
/// DLAA (`1.0`) -> `0.0`, Quality (`0.667`) -> `0.58`, Balanced (`0.58`) -> `0.79`,
/// Performance (`0.5`) -> `1.0`, Ultra Performance (`0.333`) -> `1.25`.
pub(crate) fn auto_offset_for_scale(scale: f32, second: f32) -> f32 {
    let x = if scale > 0.2 && scale <= 1.0 {
        -scale.log2()
    } else {
        (-(second + 1.0)).max(0.0)
    }
    .max(0.0);
    let v = if x <= 1.0 {
        x
    } else {
        1.0 + (x - 1.0) * (0.25 / 0.585)
    };
    (v * 100.0).round() / 100.0
}

pub(crate) fn auto_offset(second: f32) -> f32 {
    auto_offset_for_scale(crate::dlss::render_scale(), second)
}

/// Upscaler-marked host sampler slots and their console descriptions, for live rewriting when
/// `texture_bias` or render scale changes.
static MARKED: Mutex<Option<HashMap<usize, [u32; 27]>>> = Mutex::new(None);
/// Active host sampler heaps (start, end, kept alive) so live rewrites stay within valid heaps.
static HEAPS: Mutex<Vec<(usize, usize, ID3D12DescriptorHeap)>> = Mutex::new(Vec::new());

/// Records a host sampler heap of `bytes` starting at CPU descriptor handle `start`.
pub(crate) fn note_heap(heap: &ID3D12DescriptorHeap, start: usize, bytes: usize) {
    HEAPS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((start, start + bytes, heap.clone()));
}

/// Records or clears an upscaler-marked console sampler at CPU descriptor handle `at`.
pub(crate) fn written(at: usize, words: Option<&[u32; 27]>) {
    let marked = words.filter(|w| f32::from_bits(w[12]).is_finite() && f32::from_bits(w[12]) < 0.0);
    let mut m = MARKED.lock().unwrap_or_else(|e| e.into_inner());
    let m = m.get_or_insert_with(HashMap::new);
    match marked {
        Some(w) => {
            m.insert(at, *w);
        }
        None => {
            m.remove(&at);
        }
    }
}

/// Sets the upscaler mip LOD bias offset (`0.0..=2.0`, or `< 0.0` / non-finite for `auto`) and
/// immediately rewrites every tracked upscaler sampler in our host sampler heaps.
pub fn set_upscaler_bias(offset: f32) {
    let _ = upscaler_bias_offset();
    let v = if !offset.is_finite() || offset < 0.0 {
        -1.0
    } else {
        offset.clamp(0.0, 2.0)
    };
    if OFFSET_BITS.swap(v.to_bits(), Ordering::Relaxed) == v.to_bits() {
        return;
    }
    remake(v);
}

/// Rewrites tracked upscaler samplers whenever render scale changes under `auto` mode.
pub(crate) fn render_scale_changed() {
    if upscaler_bias_offset() < 0.0 {
        remake(-1.0);
    }
}

fn remake(v: f32) {
    let Some(host) = crate::host::host_if_initialized() else { return };
    let heaps = HEAPS.lock().unwrap_or_else(|e| e.into_inner());
    let marked = MARKED.lock().unwrap_or_else(|e| e.into_inner());
    let mut made = 0;
    for (&at, words) in marked.iter().flatten() {
        if !heaps.iter().any(|(start, end, _)| (*start..*end).contains(&at)) {
            continue;
        }
        // SAFETY: slot lies inside a live host sampler heap held in `HEAPS`.
        unsafe {
            host.device
                .CreateSampler(&console(words), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: at });
        }
        made += 1;
    }
    tracing::info!(
        offset = v,
        samplers = made,
        "samplers: upscaler texture mip LOD bias updated live"
    );
}

/// The console's sampler description (27 words).
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12)),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod tests {
    use super::{auto_offset_for_scale, level_bias_with_offset, secondary_bias};
    use windows::Win32::Graphics::Direct3D12::*;

    #[test]
    fn the_secondary_bias_reaches_the_host_sampler() {
        // Zero softening offset reproduces hardware-quantized signed 1.4 secondary bias.
        assert_eq!(secondary_bias(-1.580), -1.5625);
        assert_eq!(secondary_bias(-1.778), -1.75);
        assert_eq!(secondary_bias(-2.58), -1.9375);
        assert_eq!(secondary_bias(3.0), 1.9375);
        assert_eq!(secondary_bias(-0.0624), 0.0);
        assert_eq!(level_bias_with_offset(0.0, -2.0, 0.0), -1.9375);
        assert_eq!(level_bias_with_offset(0.0, -1.585, 0.0), -1.5625);
        assert_eq!(level_bias_with_offset(0.0, 0.0, 0.0), 0.0);
        assert_eq!(level_bias_with_offset(0.5, 0.0, 0.0), 0.5);
        assert_eq!(level_bias_with_offset(0.5, -1.5, 0.0), -1.0);
    }

    #[test]
    fn a_bias_stays_within_what_the_hardware_and_the_host_take() {
        assert_eq!(level_bias_with_offset(0.0, -2.585, 0.0), -1.9375);
        assert_eq!(level_bias_with_offset(0.0, 3.0, 0.0), 1.9375);
        assert_eq!(level_bias_with_offset(-15.0, -2.0, 0.0), -16.0);
        assert_eq!(level_bias_with_offset(15.0, 1.0, 0.0), 15.99);
        assert_eq!(level_bias_with_offset(f32::NAN, -2.0, 0.0), -1.9375);
        assert_eq!(level_bias_with_offset(0.5, f32::INFINITY, 0.0), 0.5);
    }

    #[test]
    fn auto_mip_bias_tracks_upscaler_render_scale() {
        assert_eq!(auto_offset_for_scale(1.0, -1.0), 0.0);
        assert_eq!(auto_offset_for_scale(2.0 / 3.0, -1.585), 0.58);
        assert_eq!(auto_offset_for_scale(0.58, -1.79), 0.79);
        assert_eq!(auto_offset_for_scale(0.5, -2.0), 1.0);
        assert_eq!(auto_offset_for_scale(1.0 / 3.0, -2.0), 1.25);
        // Offset eases negative secondary bias without pushing it past 0.0.
        assert!((level_bias_with_offset(0.0, -1.585, 0.58) - -0.9825).abs() < 1e-5);
        assert_eq!(level_bias_with_offset(0.0, -0.5, 1.25), 0.0);
    }

    #[test]
    fn aniso16_promotes_anisotropic_samplers_only_when_opted_in() {
        assert!(!crate::pipeline::samplers::parse_aniso16(None));
        assert!(!crate::pipeline::samplers::parse_aniso16(Some("0")));
        assert!(!crate::pipeline::samplers::parse_aniso16(Some("off")));
        assert!(crate::pipeline::samplers::parse_aniso16(Some("1")));
        assert!(crate::pipeline::samplers::parse_aniso16(Some("on")));

        let aniso4 = super::Fields {
            mag: 3,
            min: 3,
            mip: 2,
            mode: 0,
            address: [1, 1, 1],
            anisotropy: 4,
            compare: 1,
            min_lod: 0.0,
            max_lod: 12.0,
            bias: 0.0,
            border: [0.0; 4],
        };
        assert_eq!(aniso4.host_with_aniso16(false).MaxAnisotropy, 4);
        assert_eq!(aniso4.host_with_aniso16(true).MaxAnisotropy, 16);

        let linear = super::Fields { mag: 1, min: 1, anisotropy: 4, ..aniso4 };
        assert_eq!(linear.host_with_aniso16(true).MaxAnisotropy, 1);

        // CreateSamplerX 1-tap ANISO_POINT must remain point-sampled even when LARP_ANISO_16=1.
        let point_1x = super::Fields { mag: 2, min: 2, mip: 1, anisotropy: 1, ..aniso4 };
        let desc = point_1x.host_with_aniso16(true);
        assert_eq!(desc.Filter, D3D12_FILTER_MIN_MAG_MIP_POINT);
        assert_eq!(desc.MaxAnisotropy, 1);

        let point_1x_mip_linear = super::Fields { mip: 2, ..point_1x };
        assert_eq!(
            point_1x_mip_linear.host_with_aniso16(true).Filter,
            D3D12_FILTER_MIN_MAG_POINT_MIP_LINEAR
        );
    }
}
