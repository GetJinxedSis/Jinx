//! Shared zeroed `DEFAULT` heaps for small owned GPU buffer copies
//! (`Shadow::owned_copy` outside `poolheap` and `directslab`), replacing
//! `1–3 ms` per-buffer `CreateCommittedResource3` kernel calls with
//! microsecond `CreatePlacedResource2` placements (`LARP_OWNED_SLAB`, default ON).
//!
//! Adapted from `TrustNo1/Darner` `crates/darner-gpu/src/ownedslab.rs`
//! (GPL-3.0-or-later) with 6 GB VRAM sizing (`8 MiB` heaps / `16 MiB` slack on
//! `< 7 GiB` cards; `16 MiB` heaps / `64 MiB` slack on `>= 7 GiB` cards).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE, D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_DEFAULT, D3D12_RESOURCE_FLAGS, ID3D12Heap,
};

/// Standard heap size on `>= 7 GiB` cards (`16 MiB`).
const HEAP_LARGE: u64 = 16 << 20;
/// Compact heap size on `< 7 GiB` cards (`8 MiB`) to keep worst-case slab slack low on 6 GB GPUs.
const HEAP_TINY: u64 = 8 << 20;
/// Largest copy eligible for slab placement (`1 MiB`).
const LARGEST: u64 = 1 << 20;
/// Standard D3D12 buffer placement alignment (`64 KiB`).
const ALIGN: u64 = 1 << 16;
/// Optional tight placement alignment (`4 KiB`) when `LARP_TIGHT_COPIES=1` and supported.
const TIGHT: u64 = 4 << 10;
/// Zeroed tail bytes preserved behind tight-aligned copies.
const TAIL: u64 = 4 << 10;
/// Maximum kept-heap slack above `2 * live` on `>= 7 GiB` cards (`64 MiB`).
const SLACK_LARGE: u64 = 64 << 20;
/// Maximum kept-heap slack above `2 * live` on `< 7 GiB` cards (`16 MiB`).
const SLACK_TINY: u64 = 16 << 20;

/// `D3D12_RESOURCE_FLAG_USE_TIGHT_ALIGNMENT` (Agility SDK 1.618.5+).
pub(crate) const USE_TIGHT_ALIGNMENT: D3D12_RESOURCE_FLAGS = D3D12_RESOURCE_FLAGS(0x400);
/// `D3D12_FEATURE_D3D12_TIGHT_ALIGNMENT`.
const FEATURE_TIGHT_ALIGNMENT: D3D12_FEATURE = D3D12_FEATURE(54);
/// `D3D12_TIGHT_ALIGNMENT_TIER_1` (buffers).
const TIGHT_ALIGNMENT_TIER_1: i32 = 1;

/// `LARP_OWNED_SLAB` (default ON; `0`/`off` disables).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    crate::perf_flags::env_bool(&ON, "LARP_OWNED_SLAB", "shared zeroed heaps for owned GPU buffer copies")
}

/// Optional `LARP_TIGHT_COPIES=1` (default OFF): 4 KiB tight buffer placement when supported.
pub(crate) fn tight() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let asked = std::env::var("LARP_TIGHT_COPIES")
            .or_else(|_| std::env::var("DARNER_TIGHT_COPIES"))
            .is_ok_and(|v| v.trim() == "1");
        if !asked {
            return false;
        }
        let on = supported().unwrap_or(false);
        tracing::info!(
            on,
            "owned slab: 4 KiB tight buffer placement (LARP_TIGHT_COPIES=1)"
        );
        on
    })
}

pub(crate) fn slab_flags() -> D3D12_RESOURCE_FLAGS {
    if tight() {
        USE_TIGHT_ALIGNMENT
    } else {
        windows::Win32::Graphics::Direct3D12::D3D12_RESOURCE_FLAG_NONE
    }
}

fn supported() -> Option<bool> {
    let host = crate::host::host()?;
    let mut tier = 0i32;
    // SAFETY: valid query buffer matching D3D12_FEATURE_DATA_TIGHT_ALIGNMENT.
    let asked = unsafe {
        host.device
            .CheckFeatureSupport(FEATURE_TIGHT_ALIGNMENT, (&raw mut tier).cast(), size_of_val(&tier) as u32)
    };
    if asked.is_err() || tier < TIGHT_ALIGNMENT_TIER_1 {
        return Some(false);
    }
    Some([TIGHT, 3 * TIGHT, ALIGN + TIGHT, LARGEST].into_iter().all(|size| {
        let mut desc = crate::poolheap::buffer_desc(size);
        desc.Flags |= USE_TIGHT_ALIGNMENT;
        // SAFETY: plain query on a live device.
        let info = unsafe { host.device.GetResourceAllocationInfo(0, &[desc]) };
        info.SizeInBytes <= size && info.Alignment <= TIGHT
    }))
}

#[inline]
fn heap_size_for(dedicated: u64) -> u64 {
    if crate::heaps::tiny_card(dedicated) {
        HEAP_TINY
    } else {
        HEAP_LARGE
    }
}

#[inline]
fn slack_for(dedicated: u64) -> u64 {
    if crate::heaps::tiny_card(dedicated) {
        SLACK_TINY
    } else {
        SLACK_LARGE
    }
}

fn heap_size() -> u64 {
    heap_size_for(crate::heaps::dedicated())
}

fn slack() -> u64 {
    slack_for(crate::heaps::dedicated())
}

fn align() -> u64 {
    if tight() { TIGHT } else { ALIGN }
}

fn width_of(len: u64, is_tight: bool) -> u64 {
    let wide = len.next_multiple_of(ALIGN);
    if is_tight {
        (len + TAIL).next_multiple_of(TIGHT).min(wide)
    } else {
        wide
    }
}

pub(crate) fn width(len: u64) -> u64 {
    width_of(len, tight())
}

#[derive(Default)]
struct Counts {
    live: AtomicU64,
    kept: AtomicU64,
    copies: AtomicU64,
    heaps_made: AtomicU64,
}

impl Counts {
    fn add(&self, bytes: u64) {
        self.live.fetch_add(bytes, Relaxed);
        self.copies.fetch_add(1, Relaxed);
    }

    fn sub(&self, bytes: u64) {
        self.live.fetch_sub(bytes, Relaxed);
        self.copies.fetch_sub(1, Relaxed);
    }
}

static COUNTS: Counts = Counts {
    live: AtomicU64::new(0),
    kept: AtomicU64::new(0),
    copies: AtomicU64::new(0),
    heaps_made: AtomicU64::new(0),
};

struct Book {
    counts: &'static Counts,
    heap_bytes: u64,
    _reclaim: Option<crate::residency::ReclaimHandle>,
}

impl Drop for Book {
    fn drop(&mut self) {
        self.counts.kept.fetch_sub(self.heap_bytes, Relaxed);
    }
}

/// Lifetime guard held by a placed `Shadow` copy.
pub(crate) struct Placed {
    book: Arc<Book>,
    bytes: u64,
}

impl Placed {
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
    }
}

impl Drop for Placed {
    fn drop(&mut self) {
        self.book.counts.sub(self.bytes);
    }
}

fn fit(next: u64, size: u64, room: u64, align: u64) -> Option<(u64, u64)> {
    let at = next.checked_next_multiple_of(align)?;
    let end = at.checked_add(size.checked_next_multiple_of(align)?)?;
    (end <= room).then_some((at, end))
}

fn may_grow(live: u64, kept: u64, size: u64, heap_bytes: u64, slack_bytes: u64) -> bool {
    kept.saturating_add(heap_bytes)
        <= live
            .saturating_add(size)
            .saturating_mul(2)
            .saturating_add(slack_bytes)
}

struct Now<H> {
    heap: H,
    next: u64,
    room: u64,
    book: Arc<Book>,
}

struct Slabs<H> {
    counts: &'static Counts,
    now: Option<Now<H>>,
}

impl<H: Clone> Slabs<H> {
    fn place(
        &mut self,
        size: u64,
        align: u64,
        heap_bytes: u64,
        slack_bytes: u64,
        make: impl FnOnce(u64) -> Option<(H, Option<crate::residency::ReclaimHandle>)>,
    ) -> Option<(H, u64, Placed)> {
        if size == 0 || size > LARGEST {
            return None;
        }
        let bytes = size.next_multiple_of(align);
        let counts = self.counts;
        if let Some(n) = self.now.as_mut()
            && let Some((at, end)) = fit(n.next, bytes, n.room, align)
        {
            n.next = end;
            counts.add(bytes);
            let placed = Placed { book: n.book.clone(), bytes };
            return Some((n.heap.clone(), at, placed));
        }
        // Release our reference to the full slab; live copies in it keep it alive via `poolheap::hold`.
        self.now = None;
        if !may_grow(
            counts.live.load(Relaxed),
            counts.kept.load(Relaxed),
            bytes,
            heap_bytes,
            slack_bytes,
        ) {
            return None;
        }
        let (heap, reclaim) = make(heap_bytes)?;
        counts.kept.fetch_add(heap_bytes, Relaxed);
        counts.heaps_made.fetch_add(1, Relaxed);
        let book = Arc::new(Book { counts, heap_bytes, _reclaim: reclaim });
        let (at, end) = fit(0, bytes, heap_bytes, align)?;
        counts.add(bytes);
        let placed = Placed { book: book.clone(), bytes };
        self.now = Some(Now { heap: heap.clone(), next: end, room: heap_bytes, book });
        Some((heap, at, placed))
    }
}

static SLABS: Mutex<Slabs<ID3D12Heap>> = Mutex::new(Slabs { counts: &COUNTS, now: None });

/// Allocates a fresh zeroed slice `(heap, offset, Placed)` for an owned GPU buffer
/// copy of `size` bytes, or `None` if it should be committed individually.
pub(crate) fn place(size: u64) -> Option<(ID3D12Heap, u64, Placed)> {
    if !enabled() || size == 0 || size > LARGEST {
        return None;
    }
    let a = align();
    let hs = heap_size();
    let sl = slack();
    SLABS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .place(size, a, hs, sl, make)
}

fn make(heap_bytes: u64) -> Option<(ID3D12Heap, Option<crate::residency::ReclaimHandle>)> {
    let host = crate::host::host()?;
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: heap_bytes,
        Properties: D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let made = crate::cardmem::commit::retry_d3d12_oom("owned copy slab heap", heap_bytes, || {
        let mut heap: Option<ID3D12Heap> = None;
        // SAFETY: plain heap creation on live device.
        unsafe { host.device.CreateHeap(&desc, &mut heap) }?;
        heap.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_OUTOFMEMORY))
    });
    let Ok(heap) = made else {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(
                error = ?made.err(),
                bytes = heap_bytes,
                "owned slab: CreateHeap failed; falling back to committed buffers (said once)"
            );
        });
        return None;
    };
    crate::residency::set_heap(&host.device, &heap, crate::residency::Priority::Critical);
    let reclaim = crate::residency::register_reclaimable_heap(
        &heap,
        crate::residency::Priority::Critical,
        heap_bytes,
    );
    crate::hostmem::heap(crate::hostmem::Pool::Copies, &heap);
    crate::host::name(&heap, || "owned copy slab heap".to_owned());
    tracing::debug!(
        heap_mb = heap_bytes >> 20,
        live_mb = COUNTS.live.load(Relaxed) >> 20,
        kept_mb = (COUNTS.kept.load(Relaxed) + heap_bytes) >> 20,
        "owned slab: allocated shared zeroed heap"
    );
    Some((heap, reclaim))
}

#[allow(dead_code)]
pub(crate) fn stats() -> [u64; 4] {
    [
        COUNTS.copies.load(Relaxed),
        COUNTS.live.load(Relaxed),
        COUNTS.kept.load(Relaxed),
        COUNTS.heaps_made.load(Relaxed),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_counts() -> &'static Counts {
        Box::leak(Box::default())
    }

    #[test]
    fn bump_places_sequentially_and_bounds_growth_by_slack() {
        let counts = fresh_counts();
        let mut slabs = Slabs { counts, now: None };
        let mut made = 0u64;
        let mut held = Vec::new();
        let hs = 2 << 20;
        let sl = 2 << 20;

        // Fill first 2 MiB heap with 32 x 64 KiB slices.
        for i in 0..32u64 {
            let (h, at, p) = slabs
                .place(ALIGN, ALIGN, hs, sl, |_| {
                    made += 1;
                    Some((made, None))
                })
                .expect("fits in heap 1");
            assert_eq!(h, 1);
            assert_eq!(at, i * ALIGN);
            held.push(p);
        }
        assert_eq!(made, 1);
        assert_eq!(counts.live.load(Relaxed), hs);
        assert_eq!(counts.kept.load(Relaxed), hs);

        // Next placement rolls over to heap 2.
        let (h2, at2, p2) = slabs
            .place(ALIGN, ALIGN, hs, sl, |_| {
                made += 1;
                Some((made, None))
            })
            .expect("rolls to heap 2");
        assert_eq!((h2, at2, made), (2, 0, 2));
        assert_eq!(counts.kept.load(Relaxed), 2 * hs);

        // Drop all slices from heap 1 -> its Book drops and reclaims `kept`.
        held.clear();
        assert_eq!(counts.live.load(Relaxed), ALIGN);
        assert_eq!(counts.kept.load(Relaxed), hs);
        drop(p2);
        slabs.now = None;
        assert_eq!(counts.live.load(Relaxed), 0);
        assert_eq!(counts.kept.load(Relaxed), 0);
    }

    #[test]
    fn oversize_and_zero_are_declined_and_tiny_card_uses_compact_heaps() {
        assert_eq!(heap_size_for(6 << 30), HEAP_TINY);
        assert_eq!(slack_for(6 << 30), SLACK_TINY);
        assert_eq!(heap_size_for(12 << 30), HEAP_LARGE);
        assert_eq!(slack_for(12 << 30), SLACK_LARGE);
        assert_eq!(width_of(100, false), ALIGN);
        assert_eq!(width_of(100, true), 2 * TIGHT);
        assert_eq!(width_of(ALIGN, true), ALIGN);
        assert!(!may_grow(0, SLACK_TINY, ALIGN, HEAP_TINY, SLACK_TINY));
        assert!(may_grow(0, 0, ALIGN, HEAP_TINY, SLACK_TINY));
    }
}
