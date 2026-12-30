//! Hardware Variable-Rate Shading (`VrsMode::Safe` default | `Steady2x1` | `Full` | `Off`).
//!
//! Forwards RAGE's Tier-1 per-draw `RSSetShadingRate` calls to the host D3D12 command list while
//! protecting full 6-RT G-buffer passes, 6-RGBA8 deferred decal passes, partial G-buffer subsets,
//! and forward transparent passes bound against the live main scene depth buffer (vehicle windows /
//! glass) at `1x1` under `VrsMode::Safe`.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;

use super::layouts::Bound;

// DXGI formats of the title's opaque deferred G-buffer.
const RGBA8_UNORM: u32 = 28;
const RGBA8_UNORM_SRGB: u32 = 29;
const RG16_FLOAT: u32 = 34;
const COLOUR_TARGETS: usize = 6;
const MOTION_SLOT: usize = 4;

/// User-selectable VRS policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum VrsMode {
    Off = 0,
    Safe = 1,
    Steady2x1 = 2,
    Full = 3,
}

impl VrsMode {
    pub(crate) fn parse(raw: &str) -> Option<VrsMode> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "0" | "off" | "false" | "disabled" => Some(VrsMode::Off),
            "" | "1" | "on" | "true" | "safe" | "default" => Some(VrsMode::Safe),
            "2x1" | "steady" | "steady2x1" | "steady_2x1" => Some(VrsMode::Steady2x1),
            "full" | "raw" | "all" => Some(VrsMode::Full),
            _ => None,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            VrsMode::Off => "Off",
            VrsMode::Safe => "Safe",
            VrsMode::Steady2x1 => "2x1",
            VrsMode::Full => "Full",
        }
    }

    pub(crate) fn as_key(self) -> &'static str {
        match self {
            VrsMode::Off => "off",
            VrsMode::Safe => "safe",
            VrsMode::Steady2x1 => "2x1",
            VrsMode::Full => "full",
        }
    }

    fn from_u8(v: u8) -> VrsMode {
        match v {
            0 => VrsMode::Off,
            2 => VrsMode::Steady2x1,
            3 => VrsMode::Full,
            _ => VrsMode::Safe,
        }
    }
}

/// Hardware VRS capabilities reported by `D3D12_FEATURE_D3D12_OPTIONS6`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct VrsCaps {
    pub(crate) tier: u32,
    pub(crate) tile_size: u32,
    pub(crate) additional_rates: bool,
}

static CAPS: OnceLock<VrsCaps> = OnceLock::new();
static MODE: AtomicU8 = AtomicU8::new(VrsMode::Safe as u8);
static MODE_INITIALIZED: AtomicBool = AtomicBool::new(false);
static LOGGED_FIRST: AtomicBool = AtomicBool::new(false);

/// Lock-free texture IDs of the latest full 6-RT G-buffer color targets and main scene depth buffer.
static KNOWN_TARGETS: [AtomicU32; COLOUR_TARGETS] = [const { AtomicU32::new(0) }; COLOUR_TARGETS];
static KNOWN_DEPTH: AtomicU32 = AtomicU32::new(0);

thread_local! {
    /// Last `(base_rate, combiners)` requested by the engine on this recording thread.
    static THREAD_REQUESTED: Cell<(u32, Option<[u32; 2]>)> = const { Cell::new((0, None)) };
}

fn ensure_env_loaded() {
    if !MODE_INITIALIZED.swap(true, Relaxed) {
        if let Ok(val) = jinx_native_core::switch::env_var("JINX_NATIVE_VRS") {
            if let Some(m) = VrsMode::parse(&val) {
                MODE.store(m as u8, Relaxed);
            }
        }
    }
}

/// Records device VRS capabilities queried from `D3D12_FEATURE_D3D12_OPTIONS6`.
pub(crate) fn init_caps(tier: u32, tile_size: u32, additional_rates: bool) {
    ensure_env_loaded();
    let caps = VrsCaps { tier, tile_size, additional_rates };
    let _ = CAPS.set(caps);
    tracing::info!(
        "PC renderer: hardware VRS tier={} tile={} additional={} mode={}",
        caps.tier,
        caps.tile_size,
        caps.additional_rates,
        mode().label()
    );
}

pub(crate) fn caps() -> VrsCaps {
    CAPS.get().copied().unwrap_or_default()
}

pub(crate) fn mode() -> VrsMode {
    ensure_env_loaded();
    VrsMode::from_u8(MODE.load(Relaxed))
}

pub(crate) fn mode_label() -> &'static str {
    let c = caps();
    if c.tier == 0 { "N/A" } else { mode().label() }
}

pub(crate) fn set_mode(new_mode: VrsMode) {
    MODE_INITIALIZED.store(true, Relaxed);
    MODE.store(new_mode as u8, Relaxed);
    tracing::info!("PC renderer: hardware VRS mode -> {}", new_mode.label());
}

pub(crate) fn set_mode_str(value: &str) -> bool {
    let Some(m) = VrsMode::parse(value) else { return false };
    set_mode(m);
    true
}

/// Called from `objects::List` vtable slot `0x3f0` (`RSSetShadingRate`) on the engine's recording thread.
pub(crate) fn record_thread_request(base_rate: u32, combiners: Option<[u32; 2]>) {
    THREAD_REQUESTED.set((base_rate, combiners));
}

/// Resets per-list requested VRS state when a command list begins anew.
pub(crate) fn reset_thread_request() {
    THREAD_REQUESTED.set((0, None));
}

pub(crate) fn thread_request() -> (u32, Option<[u32; 2]>) {
    THREAD_REQUESTED.get()
}

fn is_rgba8(f: u32) -> bool {
    f == RGBA8_UNORM || f == RGBA8_UNORM_SRGB
}

fn is_gbuffer_formats(formats: &[u32], colours: usize, has_depth: bool) -> bool {
    if colours != COLOUR_TARGETS || !has_depth {
        return false;
    }
    (0..COLOUR_TARGETS).all(|s| if s == MOTION_SLOT { formats[s] == RG16_FLOAT } else { is_rgba8(formats[s]) })
}

fn is_gbuffer_decal_formats(formats: &[u32], colours: usize, has_depth: bool) -> bool {
    colours == COLOUR_TARGETS && has_depth && (0..COLOUR_TARGETS).all(|s| is_rgba8(formats[s]))
}

/// Notes the currently bound render targets and returns `true` when the pass should be protected
/// at `1x1` under `VrsMode::Safe` (full 6-RT G-buffer, 6-RGBA8 deferred decals, partial G-buffer
/// target subset, or forward transparent pass bound against main scene depth).
pub(crate) fn note_gbuffer_targets(formats: &[u32; 8], bound: &[Bound], colours: usize, has_depth: bool) -> bool {
    let depth_id = if has_depth && bound.len() > colours { bound[colours].tex.id } else { 0 };
    if is_gbuffer_formats(formats, colours, has_depth) {
        for (dst, b) in KNOWN_TARGETS.iter().zip(bound.iter().take(COLOUR_TARGETS)) {
            dst.store(b.tex.id, Relaxed);
        }
        KNOWN_DEPTH.store(depth_id, Relaxed);
        return true;
    }
    if is_gbuffer_decal_formats(formats, colours, has_depth) {
        return true;
    }
    if depth_id != 0 && colours > 0 && KNOWN_DEPTH.load(Relaxed) == depth_id {
        return true;
    }
    for b in bound.iter().take(colours) {
        let id = b.tex.id;
        if id != 0 && KNOWN_TARGETS.iter().any(|k| k.load(Relaxed) == id) {
            return true;
        }
    }
    false
}

/// Applies the active `VrsMode` policy to a requested `(base_rate, combiners)` pair.
pub(crate) fn effective_rate(
    req: (u32, Option<[u32; 2]>),
    is_protected: bool,
    mode: VrsMode,
) -> (u32, Option<[u32; 2]>) {
    match mode {
        VrsMode::Off => (0, None),
        VrsMode::Safe => {
            if is_protected {
                (0, req.1)
            } else {
                req
            }
        }
        VrsMode::Steady2x1 => {
            if is_protected && matches!(req.0, 1 | 4 | 5 | 6 | 9 | 10) {
                // Normalize alternating 1x2 <-> 2x1 or coarse 2x2 G-buffer rates to steady 2x1 (4).
                (4, req.1)
            } else {
                req
            }
        }
        VrsMode::Full => req,
    }
}

/// Sanitizes a console shading rate & combiners against host hardware capabilities.
pub(crate) fn sanitize_rate(
    base_rate: u32,
    combiners: Option<[u32; 2]>,
    caps: VrsCaps,
) -> Option<(D3D12_SHADING_RATE, Option<[D3D12_SHADING_RATE_COMBINER; 2]>)> {
    if caps.tier == 0 {
        return None;
    }
    let rate = match base_rate {
        0 => D3D12_SHADING_RATE_1X1,
        1 => D3D12_SHADING_RATE_1X2,
        4 => D3D12_SHADING_RATE_2X1,
        5 => D3D12_SHADING_RATE_2X2,
        6 if caps.additional_rates => D3D12_SHADING_RATE_2X4,
        9 if caps.additional_rates => D3D12_SHADING_RATE_4X2,
        10 if caps.additional_rates => D3D12_SHADING_RATE_4X4,
        6 | 9 | 10 => D3D12_SHADING_RATE_2X2,
        _ => D3D12_SHADING_RATE_1X1,
    };
    let comb = if caps.tier >= 2 {
        combiners.map(|[a, b]| {
            let map_c = |v: u32| match v {
                0 => D3D12_SHADING_RATE_COMBINER_PASSTHROUGH,
                1 => D3D12_SHADING_RATE_COMBINER_OVERRIDE,
                2 => D3D12_SHADING_RATE_COMBINER_MIN,
                3 => D3D12_SHADING_RATE_COMBINER_MAX,
                4 => D3D12_SHADING_RATE_COMBINER_SUM,
                _ => D3D12_SHADING_RATE_COMBINER_PASSTHROUGH,
            };
            [map_c(a), map_c(b)]
        })
    } else {
        None
    };
    Some((rate, comb))
}

/// Applies the effective shading rate to `list` when it differs from `applied`.
///
/// # Safety
/// `list` must be an open D3D12 graphics command list.
pub(crate) unsafe fn sync_list(
    list: &ID3D12GraphicsCommandList7,
    is_protected: bool,
    applied: &mut Option<(u32, Option<[u32; 2]>)>,
) {
    let c = caps();
    if c.tier == 0 {
        return;
    }
    let m = mode();
    let eff = effective_rate(thread_request(), is_protected, m);
    if *applied == Some(eff) {
        return;
    }
    if applied.is_none() && eff.0 == 0 && eff.1.is_none() {
        *applied = Some(eff);
        return;
    }
    let Some((rate, comb)) = sanitize_rate(eff.0, eff.1, c) else { return };
    if rate != D3D12_SHADING_RATE_1X1 && !LOGGED_FIRST.swap(true, Relaxed) {
        tracing::info!("PC renderer: hardware VRS active (first non-1x1 rate={:?} mode={})", rate, m.label());
    }
    // SAFETY: caller guarantees `list` is an open graphics command list and `c.tier >= 1`.
    unsafe {
        list.RSSetShadingRate(rate, comb.as_ref().map(|arr| arr.as_ptr()));
    }
    *applied = Some(eff);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_vrs_mode_aliases() {
        assert_eq!(VrsMode::parse("safe"), Some(VrsMode::Safe));
        assert_eq!(VrsMode::parse("1"), Some(VrsMode::Safe));
        assert_eq!(VrsMode::parse("2x1"), Some(VrsMode::Steady2x1));
        assert_eq!(VrsMode::parse("steady"), Some(VrsMode::Steady2x1));
        assert_eq!(VrsMode::parse("full"), Some(VrsMode::Full));
        assert_eq!(VrsMode::parse("off"), Some(VrsMode::Off));
        assert_eq!(VrsMode::parse("0"), Some(VrsMode::Off));
        assert_eq!(VrsMode::parse("bogus"), None);
    }

    #[test]
    fn safe_mode_clamps_protected_passes_to_1x1() {
        assert_eq!(effective_rate((5, Some([0, 0])), true, VrsMode::Safe), (0, Some([0, 0])));
        assert_eq!(effective_rate((4, Some([0, 0])), true, VrsMode::Safe), (0, Some([0, 0])));
        assert_eq!(effective_rate((5, Some([0, 0])), false, VrsMode::Safe), (5, Some([0, 0])));
    }

    #[test]
    fn steady_2x1_normalizes_alternating_gbuffer_rates() {
        assert_eq!(effective_rate((1, Some([0, 0])), true, VrsMode::Steady2x1), (4, Some([0, 0])));
        assert_eq!(effective_rate((5, Some([0, 0])), true, VrsMode::Steady2x1), (4, Some([0, 0])));
        assert_eq!(effective_rate((5, Some([0, 0])), false, VrsMode::Steady2x1), (5, Some([0, 0])));
    }

    #[test]
    fn sanitize_enforces_tier_and_additional_rates() {
        let none = VrsCaps { tier: 0, tile_size: 0, additional_rates: false };
        let t1 = VrsCaps { tier: 1, tile_size: 16, additional_rates: false };
        let t2_basic = VrsCaps { tier: 2, tile_size: 16, additional_rates: false };
        let t2_full = VrsCaps { tier: 2, tile_size: 16, additional_rates: true };

        assert_eq!(sanitize_rate(5, Some([1, 2]), none), None);
        assert_eq!(sanitize_rate(10, Some([1, 2]), t1), Some((D3D12_SHADING_RATE_2X2, None)));
        assert_eq!(
            sanitize_rate(10, Some([1, 99]), t2_basic),
            Some((
                D3D12_SHADING_RATE_2X2,
                Some([D3D12_SHADING_RATE_COMBINER_OVERRIDE, D3D12_SHADING_RATE_COMBINER_PASSTHROUGH])
            ))
        );
        assert_eq!(
            sanitize_rate(10, Some([1, 4]), t2_full),
            Some((
                D3D12_SHADING_RATE_4X4,
                Some([D3D12_SHADING_RATE_COMBINER_OVERRIDE, D3D12_SHADING_RATE_COMBINER_SUM])
            ))
        );
    }
}
