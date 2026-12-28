//! The colour of a presented frame without the title's interface, for
//! frame generation's UI exclusion (DLSS-G's `DLSSG.HUDLess`, FSR's
//! `hudless`): where the interface is drawn into the texture the title
//! presents by one triangle of the interface composite, the texture as it
//! is before that draw is copied into one of our textures in front of it,
//! and the present after the list's submission tags the frame with the
//! copy. Mirrors `victory-gpu`'s `streamline.rs` hudless capture.
//!
//! A copy is recorded by [`before_target_draw`], called from
//! `crate::draw` before a draw into a single colour target with no
//! depth, while frame generation is on ([`wanted`]): the target is one
//! the title presents ([`SHOWN`]) and the draw is the title's interface
//! composite ([`INTERFACE_COMPOSITE`]; `triangle`: one triangle, one
//! instance). One copy a list ([`crate::host::HostList::hudless`]); a
//! list that recorded one has it taken at its submission
//! ([`submitted`], from `crate::host`), and the present of its target
//! ([`presented`], from `crate::dlssfg`) takes the first copy submitted
//! for it since the target's last present.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_TEXTURE2D, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
    D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATES, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
};
use windows::core::Interface;

use crate::host::HostList;
use crate::object::This;
use crate::pipeline::host::HostPipeline;

/// The title's interface composite where the interface is no plane of the
/// present: one triangle that blends the interface target over the
/// frame's colour, the frame's last draw into the texture it presents.
/// The hashes are the shaders' content hashes (`pipeline.rs` `Shader::hash`,
/// blake3's first 16 hex digits), as `victory-gpu` names the same draw.
pub(crate) const INTERFACE_COMPOSITE: [&str; 2] = ["0602c2384acbb3b2", "a78d088fa55aa495"];

static WANTED: AtomicBool = AtomicBool::new(false);

/// The draw path only reads the cached capture state.
#[inline]
pub(crate) fn wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

/// Called at startup and when FG requests, running counts, or the proxy change.
pub(crate) fn update_wanted() {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Only these infrequent updates take a lock. Read live inputs under it so
    // an older update cannot publish a stale snapshot over a newer one.
    static UPDATE: Mutex<()> = Mutex::new(());
    let _update = lock(&UPDATE);
    let off = *OFF.get_or_init(|| {
        let off = std::env::var("LARP_FG_HUDLESS")
            .is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false" | "no"));
        if off {
            tracing::info!("hudless: LARP_FG_HUDLESS=0, interface capture off");
        }
        off
    });
    let needed = hudless_needed(
        off,
        crate::dlssfg::generated_each(),
        crate::slfg::live(),
        crate::dlssfg::skodar_asked() && crate::skodar::ready(),
        crate::dlssfg::asked_count(),
        crate::framewarp::wanted(),
    );
    WANTED.store(needed, Ordering::Relaxed);
}

/// The host textures of the last presents (their addresses): the textures
/// the title presents (it has two, in turn).
static SHOWN: [AtomicUsize; 4] = [const { AtomicUsize::new(0) }; 4];
static SHOWN_NEXT: AtomicU32 = AtomicU32::new(0);

/// A copy of a presented texture taken in front of the interface composite.
struct Copied {
    id: u64,
    /// The host texture copied (its address).
    target: usize,
    texture: Arc<ID3D12Resource>,
}

/// The copies recorded in lists not submitted yet, and those submitted and
/// not presented yet, in submission order.
static HUD_PENDING: Mutex<Vec<Copied>> = Mutex::new(Vec::new());
static HUD_SUBMITTED: Mutex<Vec<Copied>> = Mutex::new(Vec::new());
static HUD_NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// The textures the copies go to in turn (a present reads one while later
/// lists may already be recorded), with their size and format.
struct HudlessTextures {
    size: [u32; 2],
    format: i32,
    textures: Vec<Arc<ID3D12Resource>>,
}

static HUD_TEXTURES: Mutex<Option<HudlessTextures>> = Mutex::new(None);

struct PremultipliedUi {
    target: usize,
    texture: Arc<ID3D12Resource>,
    size: [u32; 2],
}

static UI_TEXTURES: Mutex<Option<HudlessTextures>> = Mutex::new(None);
static UI_PRESENTED: Mutex<Option<PremultipliedUi>> = Mutex::new(None);
static UI_NEXT: AtomicUsize = AtomicUsize::new(0);
/// Base SDR UI capture ring size (scaled up via `hudless_pool_count` when
/// Streamline / Skodar / Frame Warp retain tagged UI captures across presents).
const UI_TEXTURE_COUNT: usize = 4;
pub(crate) const UI_COPY_REST: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COMMON;

fn is_premultiplied_ui(hdr: bool, planes: usize, viewed: DXGI_FORMAT) -> bool {
    !hdr && planes == 1 && matches!(viewed, DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM)
}

fn ui_texture(desc: D3D12_RESOURCE_DESC, viewed: DXGI_FORMAT, size: [u32; 2]) -> Option<Arc<ID3D12Resource>> {
    let plain = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.DepthOrArraySize == 1
        && desc.MipLevels == 1
        && desc.SampleDesc.Count == 1;
    if !plain {
        return None;
    }
    let mut slot = lock(&UI_TEXTURES);
    if slot.as_ref().is_none_or(|t| t.size != size || t.format != viewed.0) {
        let mut ours = desc;
        (ours.Width, ours.Height) = (u64::from(size[0]), size[1]);
        ours.Format = viewed;
        ours.Flags = D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
        ours.Alignment = 0;
        let count = hudless_pool_count(
            crate::framewarp::wanted(),
            crate::dlssfg::skodar_asked() && crate::skodar::ready(),
            crate::slfg::live(),
        )
        .max(UI_TEXTURE_COUNT);
        let textures = (0..count)
            .map(|_| crate::dlssfg::texture(&ours, UI_COPY_REST).map(Arc::new))
            .collect::<Option<Vec<_>>>()?;
        *slot = Some(HudlessTextures { size, format: viewed.0, textures });
    }
    let textures = &slot.as_ref()?.textures;
    let start = UI_NEXT.fetch_add(1, Ordering::Relaxed);
    for i in 0..textures.len() {
        let pick = (start + i) % textures.len();
        if Arc::strong_count(&textures[pick]) == 1 {
            return Some(textures[pick].clone());
        }
    }
    None
}

/// Records a picture-sized SDR premultiplied UI plane copy/scale into our
/// Streamline `BUFFER_UI_COLOR_AND_ALPHA` capture pool so mismatched UI
/// resolutions (e.g., 4K UI on 1080p/1440p displays) do not flicker or tear
/// on generated frames.
pub(crate) fn record_ui(
    host: &crate::host::Host,
    list: &HostList,
    shown: &ID3D12Resource,
    over: &[(&crate::resource::HostTexture, DXGI_FORMAT, u32, u32)],
    picture: [u32; 2],
) {
    if !wanted() {
        lock(&UI_PRESENTED).take();
        return;
    }
    let Some((plane, viewed, ..)) = over.first() else {
        lock(&UI_PRESENTED).take();
        return;
    };
    if !is_premultiplied_ui(crate::hdr::hdr_active(), over.len(), *viewed) {
        lock(&UI_PRESENTED).take();
        return;
    }
    let shown_addr = shown.as_raw() as usize;
    if !lock(&HUD_SUBMITTED).iter().any(|c| c.target == shown_addr) {
        lock(&UI_PRESENTED).take();
        return;
    }
    let desc = *plane.desc();
    let Some(texture) = ui_texture(desc, *viewed, picture) else {
        lock(&UI_PRESENTED).take();
        return;
    };
    list.hold(Box::new(texture.clone()));
    let turn = |from, to| unsafe {
        list.list.ResourceBarrier(&[crate::host::transition(&texture, from, to)])
    };
    let ok = if [desc.Width as u32, desc.Height] == picture {
        let (to, from) = crate::barriers::bracket(plane, crate::barriers::ACCESS_COPY_SOURCE);
        crate::barriers::record_textures(&list.list, &to);
        turn(UI_COPY_REST, D3D12_RESOURCE_STATE_COPY_DEST);
        // SAFETY: both textures are live and matched in size and format.
        unsafe { list.list.CopyResource(texture.as_ref(), &plane.texture) };
        turn(D3D12_RESOURCE_STATE_COPY_DEST, UI_COPY_REST);
        crate::barriers::record_textures(&list.list, &from);
        true
    } else {
        let (readable, restored) = crate::barriers::bracket(plane, crate::barriers::ACCESS_SHADER_RESOURCE);
        crate::barriers::record_textures(&list.list, &readable);
        turn(UI_COPY_REST, D3D12_RESOURCE_STATE_RENDER_TARGET);
        // SAFETY: `texture` has ALLOW_RENDER_TARGET and is in RENDER_TARGET state.
        unsafe { list.list.ClearRenderTargetView(host.rtv(0, Some(&texture), None), &[0.0; 4], None) };
        let drawn = crate::planes::record(host, &list.list, &texture, picture, *viewed, &plane.texture, *viewed, true);
        turn(D3D12_RESOURCE_STATE_RENDER_TARGET, UI_COPY_REST);
        crate::barriers::record_textures(&list.list, &restored);
        drawn
    };
    *lock(&UI_PRESENTED) = ok.then_some(PremultipliedUi {
        target: shown.as_raw() as usize,
        texture,
        size: picture,
    });
}

/// Takes the scaled premultiplied UI plane recorded for `shown` at `picture` size.
pub(crate) fn presented_ui(shown: &ID3D12Resource, picture: [u32; 2]) -> Option<Arc<ID3D12Resource>> {
    let ui = lock(&UI_PRESENTED).take()?;
    (ui.target == shown.as_raw() as usize && ui.size == picture).then_some(ui.texture)
}

// Since the last line about it (every ten seconds): copies recorded,
// presents tagged with one, presents with frame generation on that had
// none, composite draws, those after a copy in their list, draws of other
// pipelines into a presented texture, copies with no free texture.
static HUD_COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
const HUD_COPIES: usize = 0;
const HUD_TAGGED: usize = 1;
const HUD_MISSING: usize = 2;
const HUD_COMPOSITES: usize = 3;
const HUD_AGAIN: usize = 4;
const HUD_OTHERS: usize = 5;
const HUD_BUSY: usize = 6;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the card's time in the copy [`before_target_draw`] records goes
/// under (`crate::cardzones`): the draw behind it takes a mark of its own.
pub(crate) const CARD_COPY: &str =
    "layer: frame generation's copy of the colour without the interface";

/// Before a draw of `pipeline` into `target` alone (no depth), with frame
/// generation: if `target` is a texture the title presents and the draw is
/// the title's interface composite ([`INTERFACE_COMPOSITE`]; `triangle`:
/// one triangle, one instance), the target as it is now, the frame
/// without the interface, is copied into a texture of ours, recorded into
/// `list` in front of the draw; the present after the list's submission
/// takes it as the colour without the interface. One copy a list. Other
/// pipelines that draw into a presented texture are named in the log once
/// each with their shader hashes: the interface is in the copy if one of
/// them draws it before the composite, and the hashes say whether the
/// composite's are [`INTERFACE_COMPOSITE`]'s.
pub(crate) fn before_target_draw(list: &HostList, target: This, pipeline: &HostPipeline, triangle: bool) {
    let Some(texture) = crate::resource::host_resource(target) else { return };
    let shown = texture.as_raw() as usize;
    if !SHOWN.iter().any(|s| s.load(Ordering::Relaxed) == shown) {
        return;
    }
    let composite =
        triangle && INTERFACE_COMPOSITE.iter().all(|hash| pipeline.stages.iter().any(|s| s.shader.hash == *hash));
    if !composite {
        HUD_COUNTS[HUD_OTHERS].fetch_add(1, Ordering::Relaxed);
        static SEEN_FULL: AtomicBool = AtomicBool::new(false);
        if !SEEN_FULL.load(Ordering::Relaxed) {
            static SEEN: Mutex<Vec<usize>> = Mutex::new(Vec::new());
            let key = std::ptr::from_ref(pipeline) as usize;
            let mut seen = lock(&SEEN);
            if seen.len() < 24 {
                if !seen.contains(&key) {
                    seen.push(key);
                    let hashes: Vec<&str> = pipeline.stages.iter().map(|s| s.shader.hash.as_str()).collect();
                    tracing::info!(
                        pipeline = %pipeline.name,
                        state = %pipeline.state,
                        triangle,
                        hashes = ?hashes,
                        after_the_copy_in_its_list = list.hudless() != 0,
                        "frame generation: this pipeline draws into the texture the title presents (the scene's \
                         composite does; an interface drawn here before the interface composite would be in the \
                         colour without the interface)"
                    );
                }
                if seen.len() >= 24 {
                    SEEN_FULL.store(true, Ordering::Relaxed);
                }
            } else {
                SEEN_FULL.store(true, Ordering::Relaxed);
            }
        }
        return;
    }
    HUD_COUNTS[HUD_COMPOSITES].fetch_add(1, Ordering::Relaxed);
    if list.hudless() != 0 {
        HUD_COUNTS[HUD_AGAIN].fetch_add(1, Ordering::Relaxed);
        return;
    }
    let id = HUD_NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1;
    // The target's host copy and the layout it is in at this point of the
    // list's recording: the copy's barriers bracket from and back to it.
    let Some(host_texture) = crate::resource::host_copy(target) else { return };
    let Some(layout) = list.layout_now(&host_texture) else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                "frame generation: the presented texture has more than one subresource; no colour without \
                 the interface is copied for it (said once)"
            );
        }
        return;
    };
    let Some(copy) = hudless_texture(texture, id) else { return };
    crate::cardzones::own(list, CARD_COPY);
    // To a layout that holds the copy's read, the copy, back to the layout
    // the draw's own preparation finds it in.
    let [to, back] = crate::barriers::around(texture, crate::barriers::WHOLE, layout, crate::barriers::ACCESS_COPY_SOURCE);
    list.mark_work();
    crate::barriers::record_textures7(&list.list7, std::slice::from_ref(&to));
    // SAFETY: an open list; the source is in a copy-source layout in it,
    // ours is a copy's destination; same size, one level, formats of one
    // family.
    unsafe { list.list.CopyResource(copy.as_ref(), texture) };
    crate::barriers::record_textures7(&list.list7, std::slice::from_ref(&back));
    list.hold(Box::new(copy.clone()));
    // The host copy outlives the title's release of its resource until the
    // list has run.
    list.hold(Box::new(host_texture));
    let mut pending = lock(&HUD_PENDING);
    pending.retain(|c| id.saturating_sub(c.id) < 16);
    pending.push(Copied { id, target: shown, texture: copy });
    drop(pending);
    list.mark_hudless(id);
    HUD_COUNTS[HUD_COPIES].fetch_add(1, Ordering::Relaxed);
    static ONCE: AtomicBool = AtomicBool::new(false);
    if !ONCE.swap(true, Ordering::Relaxed) {
        // SAFETY: a live texture.
        let desc = unsafe { texture.GetDesc() };
        tracing::info!(
            width = desc.Width,
            height = desc.Height,
            format = desc.Format.0,
            pipeline = %pipeline.name,
            state = %pipeline.state,
            "frame generation: the colour without the interface is copied in front of the title's \
             interface composite (first time)"
        );
    }
}

/// One of the capture textures the colour without the interface is copied to
/// (the first of them, from `id` on, that no pending or submitted copy
/// still names), made like `target` in the swap chain's format; `None` if
/// `target` is no plain 2D texture of a format that is shown, or all four
/// are in use.
fn hudless_texture(target: &ID3D12Resource, id: u64) -> Option<Arc<ID3D12Resource>> {
    // SAFETY: a live texture.
    let desc = unsafe { target.GetDesc() };
    let plain = desc.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D
        && desc.DepthOrArraySize == 1
        && desc.MipLevels == 1
        && desc.SampleDesc.Count == 1;
    let format = crate::host::swap_format(desc.Format).filter(|_| plain);
    let Some(format) = format else {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                format = desc.Format.0,
                levels = desc.MipLevels,
                samples = desc.SampleDesc.Count,
                "frame generation: the presented texture cannot be copied for the colour without the \
                 interface; none is tagged (said once)"
            );
        }
        return None;
    };
    let size = [desc.Width as u32, desc.Height];
    let mut slot = lock(&HUD_TEXTURES);
    if slot.as_ref().is_none_or(|t| t.size != size || t.format != format.0) {
        let mut ours = desc;
        ours.Format = format;
        ours.Flags = D3D12_RESOURCE_FLAG_NONE;
        ours.Alignment = 0;
        let count = hudless_pool_count(
            crate::framewarp::wanted(),
            crate::dlssfg::skodar_asked() && crate::skodar::ready(),
            crate::slfg::live(),
        );
        let textures = (0..count)
            .map(|_| crate::dlssfg::texture(&ours, D3D12_RESOURCE_STATE_COPY_DEST).map(Arc::new))
            .collect::<Option<Vec<_>>>()?;
        *slot = Some(HudlessTextures { size, format: format.0, textures });
    }
    let textures = &slot.as_ref()?.textures;
    // Recording, GPU submission, and tagging each keep a lease on the slot.
    for i in 0..textures.len() {
        let pick = (id as usize + i) % textures.len();
        if Arc::strong_count(&textures[pick]) == 1 {
            return Some(textures[pick].clone());
        }
    }
    HUD_COUNTS[HUD_BUSY].fetch_add(1, Ordering::Relaxed);
    None
}

pub(crate) fn discarded(id: u64) {
    if id != 0 {
        lock(&HUD_PENDING).retain(|copy| copy.id != id);
    }
}

/// A host list that recorded copy `id` of the colour without the interface
/// is submitted (in submission order, before the present that follows it).
pub(crate) fn submitted(id: u64) {
    if id == 0 {
        return;
    }
    let copied = {
        let mut pending = lock(&HUD_PENDING);
        let at = pending.iter().position(|c| c.id == id);
        at.map(|i| pending.swap_remove(i))
    };
    if let Some(copied) = copied {
        let mut submitted = lock(&HUD_SUBMITTED);
        if submitted.len() >= 8 {
            submitted.remove(0);
        }
        submitted.push(copied);
    }
}

/// At a present of host texture `shown`: it is one the title presents
/// ([`SHOWN`]), and the first copy of it submitted since its last present,
/// if any, is the frame's colour without the interface. Called for every
/// present, frame generation or not: a copy is never left for a later
/// frame's present to take.
pub(crate) fn presented(shown: &ID3D12Resource) -> Option<Arc<ID3D12Resource>> {
    if !wanted() {
        return None;
    }
    let shown_addr = shown.as_raw() as usize;
    if !SHOWN.iter().any(|s| s.load(Ordering::Relaxed) == shown_addr) {
        SHOWN[SHOWN_NEXT.fetch_add(1, Ordering::Relaxed) as usize % SHOWN.len()].store(shown_addr, Ordering::Relaxed);
    }
    let mut submitted = lock(&HUD_SUBMITTED);
    let first = submitted.iter().position(|c| c.target == shown_addr).map(|i| submitted.remove(i));
    submitted.retain(|c| c.target != shown_addr);
    if first.is_some() {
        HUD_COUNTS[HUD_TAGGED].fetch_add(1, Ordering::Relaxed);
    } else if wanted() {
        HUD_COUNTS[HUD_MISSING].fetch_add(1, Ordering::Relaxed);
    }
    // Every ten seconds: where the copies stand.
    static REPORT: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    let mut report = lock(&REPORT);
    let now = std::time::Instant::now();
    if report.is_none_or(|last| now.duration_since(last) >= std::time::Duration::from_secs(10)) {
        *report = Some(now);
        drop(report);
        let take = |n: usize| HUD_COUNTS[n].swap(0, Ordering::Relaxed);
        tracing::debug!(
            copies = take(HUD_COPIES),
            tagged = take(HUD_TAGGED),
            missing = take(HUD_MISSING),
            composites = take(HUD_COMPOSITES),
            again = take(HUD_AGAIN),
            others = take(HUD_OTHERS),
            busy = take(HUD_BUSY),
            "frame generation: hudless copies, last ten seconds"
        );
    }
    first.map(|c| c.texture)
}

/// Capture ring size for `HUD_TEXTURES` / `UI_TEXTURES`: 8 slots when Skodar
/// (`SKODAR_KEEP = 6`) or Streamline `slfg` (`KEPT_PRESENTS = 4`) retain tagged
/// captures across async presents (leaving headroom for in-flight frames),
/// 6 for Frame Warp, else 4.
#[inline]
fn hudless_pool_count(framewarp: bool, skodar: bool, slfg: bool) -> usize {
    if skodar || slfg {
        8
    } else if framewarp {
        6
    } else {
        4
    }
}

#[inline]
fn hudless_needed(
    off: bool,
    generated_each: u32,
    slfg_live: bool,
    skodar_active: bool,
    asked_count: u32,
    framewarp_wanted: bool,
) -> bool {
    !off && (generated_each != 0
        || ((slfg_live || skodar_active) && asked_count != 0)
        || framewarp_wanted)
}

#[cfg(test)]
mod tests {
    use super::{hudless_needed, hudless_pool_count, is_premultiplied_ui};

    #[test]
    fn only_one_sdr_plane_is_tagged_as_premultiplied_ui() {
        use windows::Win32::Graphics::Dxgi::Common::*;
        assert!(is_premultiplied_ui(false, 1, DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(is_premultiplied_ui(false, 1, DXGI_FORMAT_B8G8R8A8_UNORM));
        assert!(!is_premultiplied_ui(true, 1, DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(!is_premultiplied_ui(false, 0, DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(!is_premultiplied_ui(false, 2, DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(!is_premultiplied_ui(false, 1, DXGI_FORMAT_R10G10B10A2_UNORM));
        assert!(!is_premultiplied_ui(false, 1, DXGI_FORMAT_R16G16B16A16_FLOAT));
    }

    #[test]
    fn hudless_needed_enables_capture_for_skodar_first_frame_and_respects_off() {
        // Skodar ready + FG requested enables HUDLess before generated_each becomes non-zero.
        assert!(hudless_needed(false, 0, false, true, 1, false));
        // Skodar ready with asked_count == 0 keeps HUDLess off.
        assert!(!hudless_needed(false, 0, false, true, 0, false));
        // Streamline live + asked_count > 0 enables HUDLess.
        assert!(hudless_needed(false, 0, true, false, 2, false));
        // Frame Warp enables HUDLess even with FG off.
        assert!(hudless_needed(false, 0, false, false, 0, true));
        // Explicit LARP_FG_HUDLESS=0 override always disables capture.
        assert!(!hudless_needed(true, 2, true, true, 2, true));
        assert_eq!(hudless_pool_count(false, false, false), 4);
        assert_eq!(hudless_pool_count(true, false, false), 6);
        assert_eq!(hudless_pool_count(false, true, false), 8);
        assert_eq!(hudless_pool_count(false, false, true), 8);
    }
}
