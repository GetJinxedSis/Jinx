//! The title's G-buffer, watched while DLSS Ray Reconstruction is the
//! upscaler (`crate::dlss`): its guides (diffuse and specular albedo,
//! normals, roughness) come from the targets of the title's opaque deferred
//! pass. Ported from DropItLikeItsHot (`dilih-gpu` `streamline/rr.rs`).
//!
//! The set (`known-pipelines.bin`: 5,427 opaque deferred pipelines declare
//! it) is `[29, 28, 28, 28, 34, 28]` with depth: RGBA8 sRGB, RGBA8 x3,
//! RG16F, RGBA8. Read from its pixel shaders' translations:
//!
//! - 0 (sRGB): `base * (1 - metalness)`, the diffuse albedo.
//! - 1: red smoothness (`1 - roughness`); green, blue, alpha a 24-bit
//!   octahedral world normal, 12 bits a side, low byte in green.
//! - 2: `sqrt(1 - sqrt(1 - F0))` per channel: the specular albedo, encoded.
//! - 4 (RG16F): motion vectors; 3 and 5: no guide.
//!
//! Slots 0 to 2 go through [`crate::rrdecode`] before they are handed to
//! ray reconstruction.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::object::This;

// DXGI formats of the title's deferred pass.
const RGBA8_UNORM: u32 = 28;
const RGBA8_UNORM_SRGB: u32 = 29;
const RG16_FLOAT: u32 = 34;
/// The G-buffer's colour targets.
const COLOUR_TARGETS: usize = 6;
/// The slot of the motion vectors.
const MOTION_SLOT: usize = 4;
/// The slots the guides are read from: albedo, normals with smoothness,
/// specular.
const GUIDE_SLOTS: [usize; 3] = [0, 1, 2];

/// Frames a G-buffer seen stays good for the upscaling (its targets are the
/// same textures from frame to frame; this drops a set the title stopped
/// binding: a menu, a load).
pub(crate) const FRESH_FRAMES: u64 = 8;

/// Whether a render target set (eight colour formats, then depth's) is the
/// title's G-buffer: RGBA8 (sRGB or not) in slots 0 to 3 and 5, RG16F in
/// slot 4, nothing in 6 and 7, with depth. Its blended decal pipelines draw
/// into six RGBA8 targets instead.
pub(crate) fn is_gbuffer(formats: &[u32; 9]) -> bool {
    let rgba8 = |f: u32| f == RGBA8_UNORM || f == RGBA8_UNORM_SRGB;
    (0..COLOUR_TARGETS).all(|s| {
        if s == MOTION_SLOT {
            formats[s] == RG16_FLOAT
        } else {
            rgba8(formats[s])
        }
    }) && formats[COLOUR_TARGETS..8].iter().all(|&f| f == 0)
        && formats[8] != 0
}

/// Whether a G-buffer seen at frame `seen` of `size` can guide an upscaling
/// at frame `now` of a `render`-sized scene.
pub(crate) fn usable(
    seen: u64,
    now: u64,
    size: [u32; 2],
    render: [u32; 2],
) -> Result<(), &'static str> {
    if now.saturating_sub(seen) > FRESH_FRAMES {
        return Err("no G-buffer bound in the last frames");
    }
    if size[0] < render[0] || size[1] < render[1] {
        return Err("the G-buffer is smaller than the scene");
    }
    Ok(())
}

/// Each guide is read over the active render rectangle.
pub(crate) fn guides_cover(sizes: [Option<[u64; 2]>; 3], render: [u32; 2]) -> bool {
    sizes.into_iter().all(|size| {
        size.is_some_and(|[width, height]| width >= u64::from(render[0]) && height >= u64::from(render[1]))
    })
}

/// Binds are watched (ray reconstruction was asked for and can run).
static WATCHING: AtomicBool = AtomicBool::new(false);

pub(crate) fn watch(on: bool) {
    WATCHING.store(on, Relaxed);
}

/// Whether render target binds are to be shown to [`targets_bound`].
pub(crate) fn watching() -> bool {
    WATCHING.load(Relaxed)
}

/// The last G-buffer bound: the title resources in the guide slots, whether
/// the albedo target was bound sRGB, its size and the frame.
struct Seen {
    slots: [usize; 3],
    albedo_srgb: bool,
    size: [u32; 2],
    frame: u64,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// Lock-free title resource pointers of the latest full 6-target G-buffer
/// (`slots[0..6]`), updated regardless of whether DLSS Ray Reconstruction is
/// watching so `LARP_VRS=safe` can identify both full G-buffer passes and
/// partial G-buffer binds (e.g. road/foliage decals targeting RT0..RT2).
static KNOWN_TARGETS: [std::sync::atomic::AtomicUsize; COLOUR_TARGETS] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; COLOUR_TARGETS];

/// Lock-free title resource pointer of the main scene depth buffer bound with
/// the latest full 6-target G-buffer, so `LARP_VRS=safe` also protects forward
/// transparent passes (vehicle windows / glass) rendering against main scene depth.
static KNOWN_DEPTH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Whether a render target set is the title's 6-RGBA8 deferred decal G-buffer
/// bind (`[RGBA8 x 6]` with depth, slots 6..8 empty).
fn is_gbuffer_decals(formats: &[u32; 9]) -> bool {
    let rgba8 = |f: u32| f == RGBA8_UNORM || f == RGBA8_UNORM_SRGB;
    (0..COLOUR_TARGETS).all(|s| rgba8(formats[s]))
        && formats[COLOUR_TARGETS..8].iter().all(|&f| f == 0)
        && formats[8] != 0
}

/// Notes `formats` / `slots` / `depth` from `OMSetRenderTargets` and returns `true`
/// when the bind should be protected at 1x1 under `LARP_VRS=safe`:
/// - the full 6-target G-buffer,
/// - a 6-RGBA8 deferred decal G-buffer bind,
/// - a partial render-target subset targeting any live G-buffer color resource, or
/// - a forward color pass rendering against the live main scene depth buffer
///   (e.g. transparent vehicle windows / glass).
pub(crate) fn note_gbuffer_targets(formats: &[u32; 9], slots: &[usize; 8], depth: usize) -> bool {
    if is_gbuffer(formats) {
        for (dst, &res) in KNOWN_TARGETS.iter().zip(&slots[..COLOUR_TARGETS]) {
            dst.store(res, Relaxed);
        }
        KNOWN_DEPTH.store(depth, Relaxed);
        return true;
    }
    if is_gbuffer_decals(formats) {
        return true;
    }
    if depth != 0 && slots[0] != 0 && KNOWN_DEPTH.load(Relaxed) == depth {
        return true;
    }
    for &res in slots {
        if res == 0 {
            continue;
        }
        if KNOWN_TARGETS.iter().any(|k| k.load(Relaxed) == res) {
            return true;
        }
    }
    false
}

/// Render targets were bound (`crate::draw`): `formats` as [`is_gbuffer`]
/// takes them, `slots` the title's resources in the colour slots (0 where
/// none). Kept if they are the G-buffer.
pub(crate) fn targets_bound(formats: &[u32; 9], slots: &[usize; 8]) {
    if !watching() || !is_gbuffer(formats) {
        return;
    }
    let Some(first) = crate::resource::host_resource(slots[0] as This) else {
        return;
    };
    // SAFETY: a live texture.
    let desc = unsafe { first.GetDesc() };
    let seen = Seen {
        slots: GUIDE_SLOTS.map(|s| slots[s]),
        albedo_srgb: formats[0] == RGBA8_UNORM_SRGB,
        size: [desc.Width as u32, desc.Height],
        frame: crate::frame::current(),
    };
    let mut slot = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        tracing::info!(size = ?seen.size, ?formats, "DLSS Ray Reconstruction: the title's G-buffer found (its guides come from it)");
    }
    // A smaller set of the same formats bound while the scene's own is
    // current (a pass of its own at a lower size) does not take its place:
    // taken, the next dispatch found "the G-buffer is smaller than the
    // scene" and ray reconstruction gave way to Super Resolution for a
    // frame, both features made anew and their history lost. One not bound
    // for [`REPLACED_AFTER`] frames gives way to any (a smaller scene after
    // a mode change).
    if let Some(kept) = slot.as_ref()
        && (seen.size[0] < kept.size[0] || seen.size[1] < kept.size[1])
        && seen.frame.saturating_sub(kept.frame) < REPLACED_AFTER
    {
        SMALLER_PASSED.fetch_add(1, Relaxed);
        return;
    }
    *slot = Some(seen);
}

/// Forgets the G-buffer seen: at the title's frame reset and when its upscaler context goes, the
/// targets are made again (sov87's larp-rt-ultra guide: a stale one kept ray reconstruction off).
pub(crate) fn clear() {
    *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    for k in &KNOWN_TARGETS {
        k.store(0, Relaxed);
    }
    KNOWN_DEPTH.store(0, Relaxed);
}

/// Frames the largest G-buffer seen is kept over smaller ones ([`targets_bound`]).
const REPLACED_AFTER: u64 = 2;

/// Smaller G-buffer binds passed over for the scene's own ([`targets_bound`]).
static SMALLER_PASSED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The G-buffer targets the guides come from.
pub(crate) struct Guides {
    /// Title resources: albedo, normals with smoothness, specular.
    pub targets: [This; 3],
    /// The albedo target was bound sRGB (read through an sRGB view).
    pub albedo_srgb: bool,
}

/// The guides for a `render`-sized scene; why not if there are none.
pub(crate) fn guides(render: [u32; 2]) -> Result<Guides, &'static str> {
    let seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.as_ref().ok_or("no G-buffer bound yet")?;
    usable(seen.frame, crate::frame::current(), seen.size, render)?;
    let targets = seen.slots.map(|s| s as This);
    // The title may have let a target go since (a slot is a resource noted
    // up to [`FRESH_FRAMES`] ago).
    if targets.iter().any(|&t| !crate::resource::is_resource(t)) {
        return Err("a G-buffer target of a guide is gone");
    }
    Ok(Guides {
        targets,
        albedo_srgb: seen.albedo_srgb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_gbuffer_targets_tracks_full_and_partial_gbuffer_binds() {
        clear();
        let scene_depth = 0xD000;
        let gbuf_fmts = [RGBA8_UNORM_SRGB, RGBA8_UNORM, RGBA8_UNORM, RGBA8_UNORM, RG16_FLOAT, RGBA8_UNORM, 0, 0, 1];
        let gbuf_slots = [0x1000, 0x2000, 0x3000, 0x4000, 0x5000, 0x6000, 0, 0];
        assert!(note_gbuffer_targets(&gbuf_fmts, &gbuf_slots, scene_depth));

        // 6-RGBA8 deferred decal pass (even before/without pointer match).
        let decal6_fmts = [RGBA8_UNORM_SRGB, RGBA8_UNORM, RGBA8_UNORM, RGBA8_UNORM, RGBA8_UNORM, RGBA8_UNORM, 0, 0, 1];
        let decal6_slots = [0x7001, 0x7002, 0x7003, 0x7004, 0x7005, 0x7006, 0, 0];
        assert!(note_gbuffer_targets(&decal6_fmts, &decal6_slots, scene_depth));

        // Partial G-buffer decal pass targeting albedo + normal + roughness only (3 RTs).
        let decal_fmts = [RGBA8_UNORM_SRGB, RGBA8_UNORM, RGBA8_UNORM, 0, 0, 0, 0, 0, 1];
        let decal_slots = [0x1000, 0x2000, 0x3000, 0, 0, 0, 0, 0];
        assert!(note_gbuffer_targets(&decal_fmts, &decal_slots, scene_depth));

        // Forward transparent / glass pass targeting HDR scene color with main scene depth is protected.
        let hdr_fmts = [10, 0, 0, 0, 0, 0, 0, 0, 1];
        let hdr_slots = [0x9000, 0, 0, 0, 0, 0, 0, 0];
        assert!(note_gbuffer_targets(&hdr_fmts, &hdr_slots, scene_depth));

        // Depth-only pass (no color RT) and secondary-depth passes stay free for VRS.
        let depth_only_fmts = [0, 0, 0, 0, 0, 0, 0, 0, 1];
        let empty_slots = [0; 8];
        assert!(!note_gbuffer_targets(&depth_only_fmts, &empty_slots, scene_depth));
        assert!(!note_gbuffer_targets(&hdr_fmts, &hdr_slots, 0xD999));

        clear();
        assert!(!note_gbuffer_targets(&decal_fmts, &decal_slots, scene_depth));
        assert!(!note_gbuffer_targets(&hdr_fmts, &hdr_slots, scene_depth));
    }

    #[test]
    fn every_guide_must_cover_both_render_dimensions() {
        let render = [2560, 1440];
        let full = Some([2560, 1440]);
        assert!(guides_cover([full; 3], render));
        assert!(!guides_cover([full, Some([2559, 1440]), full], render));
        assert!(!guides_cover([full, full, Some([2560, 1439])], render));
        assert!(!guides_cover([full, full, None], render));
    }

    #[test]
    fn the_gbuffer_is_recognised() {
        let mut f = [29, 28, 28, 28, 34, 28, 0, 0, 45];
        assert!(is_gbuffer(&f));
        f[0] = 28;
        assert!(is_gbuffer(&f));
        // Without depth, a seventh target, RG16F last, the decals' six
        // RGBA8, the lit scene's targets: not it.
        assert!(!is_gbuffer(&[29, 28, 28, 28, 34, 28, 0, 0, 0]));
        assert!(!is_gbuffer(&[29, 28, 28, 28, 34, 28, 28, 0, 45]));
        assert!(!is_gbuffer(&[28, 28, 28, 28, 28, 34, 0, 0, 45]));
        assert!(!is_gbuffer(&[29, 28, 28, 28, 28, 28, 0, 0, 45]));
        assert!(!is_gbuffer(&[10, 42, 0, 0, 0, 0, 0, 0, 45]));
    }

    #[test]
    fn a_gbuffer_guides_while_fresh_and_large_enough() {
        assert!(usable(100, 100, [1707, 960], [1707, 960]).is_ok());
        assert!(usable(100, 100 + FRESH_FRAMES, [2560, 1440], [1707, 960]).is_ok());
        assert!(usable(100, 101 + FRESH_FRAMES, [2560, 1440], [1707, 960]).is_err());
        assert!(usable(100, 100, [1280, 720], [1707, 960]).is_err());
    }
}
