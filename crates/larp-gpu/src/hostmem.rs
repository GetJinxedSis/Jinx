//! The memory the layer takes on the host device, by pool: what each pool
//! holds now, in every build, for a log line ([`second`]) and the
//! performance panel (`crate::overlay::perf`).
//!
//! A pool is a purpose, as one tuning memory names it ([`Pool`]); the
//! maker of a resource names the pool, as a parameter of the function that
//! makes it (`Host::uav_buffer` and its kin, `crate::heaps::buffer`). Each
//! count says where the memory lies ([`Place`], from the heap's
//! properties): the card's own memory (heap types DEFAULT and GPU_UPLOAD,
//! a custom heap in pool L1) or the PC's (UPLOAD, READBACK, the custom
//! write-back heap of `Host::shared_buffer`).
//!
//! What is counted, and its bytes:
//! - A committed resource ([`committed`]): a buffer's width on 64 KiB (the
//!   step D3D12 places a buffer on), a texture's `GetResourceAllocationInfo`
//!   size.
//! - A heap used whole by one maker ([`heap`]): its size. A resource placed
//!   in it takes nothing more (`Host::uav_buffer_from`).
//! - A piece of a heap of `crate::heaps`' ([`piece`]): the piece's length,
//!   in the maker's pool; the heaps themselves ([`heap_of_pieces`]) are
//!   counted apart, and what pieces do not take of them is their free
//!   space.
//! - The textures the title places (`crate::texheap`): D3D12 Memory
//!   Allocator's own counts of its heaps and of the pieces taken, read when
//!   the account is read; the pieces are [`Pool::Streamed`], the rest of
//!   those heaps is free space.
//!
//! What is done with the account, the card's budget and what each pool
//! gives up for it, is `crate::cardmem`; its figures end the line.
//!
//! So the pools on the card and the free space of the layer's heaps there
//! are the card's memory the layer took. The system's count of the card's
//! memory in use (`Host::video_memory_groups`) less that is memory nothing
//! here names: the runtime's and the driver's own, DLSS's, the swap chain,
//! pipelines, descriptor and query heaps (not counted: small, and their
//! memory is the host's to lay out).
//!
//! A count ends when the host destroys the object: a private-data object of
//! the resource's or the heap's ([`Tag`]), which the host releases then, as
//! `crate::host`'s `Gone` and `crate::heaps`' pieces are; no release path
//! has to know of the account. A piece of `crate::heaps` is taken out by
//! that module's own private data, so a piece costs two atomic adds and
//! nothing else. The counts are atomics, read without a lock of the
//! layer's by the panel four times a second ([`now`]).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Opt-in detailed VRAM audit (`LARP_VRAM_AUDIT=1`): zero overhead when off.
#[inline]
pub(crate) fn audit_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_VRAM_AUDIT").ok().as_deref().map(str::trim).is_some_and(|v| {
            matches!(v.to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes")
        })
    })
}

#[derive(Clone, Copy)]
struct TexAudit {
    bytes: u64,
    width: u64,
    height: u32,
    depth: u16,
    mips: u16,
    format: i32,
    flags: i32,
    tex_sub: u8,
}

static AUDIT_TEX: Mutex<Option<HashMap<usize, TexAudit>>> = Mutex::new(None);
static AUDIT_COPIES: Mutex<Option<HashMap<usize, (u64, u64, String)>>> = Mutex::new(None);

/// Attaches a human-readable origin tag (e.g. `taken@0x...`) to a committed
/// `Pool::Copies` card buffer when `LARP_VRAM_AUDIT=1` is enabled.
#[inline]
pub(crate) fn note_copy_origin(resource: &ID3D12Resource, tag: impl FnOnce() -> String) {
    if !audit_enabled() {
        return;
    }
    let k = resource.as_raw() as usize;
    let mut g = AUDIT_COPIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(entry) = g.as_mut().and_then(|m| m.get_mut(&k)) {
        entry.2 = tag();
    }
}
static AUDIT_WRITTEN: AtomicU64 = AtomicU64::new(0);
const AUDIT_EVERY: Duration = Duration::from_secs(30);

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// What memory is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Pool {
    /// The textures the title places in its memory and streams: pieces of
    /// D3D12 Memory Allocator's heaps (`crate::texheap`), the kept mip
    /// textures among them (`crate::mips`).
    Streamed = 0,
    /// The title's texture objects (its render targets and the other
    /// textures it makes as objects, `crate::resource` `host_texture`),
    /// their depth twins and the buffers copies between twins and aliased
    /// textures go through.
    Textures,
    /// Host copies of title memory (`crate::shadow`): buffers on the card,
    /// windows mapped on the card or in the PC's memory, buffer objects'
    /// copies, the hashes of copies' pieces on the card.
    Copies,
    /// The title's graphics heap fed on the card (`crate::heapfeed`,
    /// `Host::uav_buffer_in_heap`).
    FedHeap,
    /// The buffers streamed geometry is cut from (`crate::pieces`).
    Geometry,
    /// Ray tracing (`crate::rt`): structures, scratch, the positions' pool,
    /// decoded inputs, instance arrays, counts.
    RayTracing,
    /// What binding takes: the lists' scratch chunks and constants on the
    /// card, indirect work's budget and arguments, the shift table
    /// (`crate::descriptor::host`), the walks' directory and tables
    /// (`crate::memory`), buffers a list's copy goes through.
    Bind,
    /// Frame generation's own textures (`crate::dlssfg`).
    FrameGen,
    /// The sharpening pass's copy of the upscaled picture (`crate::sharpen`).
    Sharpen,
    /// Upload and staging memory the CPU fills for the card to read.
    Upload,
    /// Memory the card writes for the CPU to read: read-back buffers,
    /// textures' read-back buffers (`crate::copyback`), what shaders wrote
    /// to copies fetched back, occlusion query results.
    ReadBack,
    /// Diagnostics and timing: time stamps, the pass recorder, captures.
    Diagnostics,
    /// The heaps the title's alias pool's host copies share
    /// (`crate::poolheap`); without sharing those copies are with the
    /// texture objects and the title memory copies.
    AliasPool,
}

/// Every pool, in [`Pool`]'s order.
pub(crate) const POOLS: [Pool; 13] = [
    Pool::Streamed,
    Pool::Textures,
    Pool::Copies,
    Pool::FedHeap,
    Pool::Geometry,
    Pool::RayTracing,
    Pool::Bind,
    Pool::FrameGen,
    Pool::Sharpen,
    Pool::Upload,
    Pool::ReadBack,
    Pool::Diagnostics,
    Pool::AliasPool,
];
const N: usize = POOLS.len();

impl Pool {
    /// Its name in the log line and on the panel (20 characters at most).
    pub(crate) fn name(self) -> &'static str {
        let (key, fallback) = match self {
            Pool::Streamed => ("pool.streamed", "streamed textures"),
            Pool::Textures => ("pool.textures", "texture objects"),
            Pool::Copies => ("pool.copies", "title memory copies"),
            Pool::FedHeap => ("pool.fed_heap", "fed graphics heap"),
            Pool::Geometry => ("pool.geometry", "geometry pieces"),
            Pool::RayTracing => ("pool.ray_tracing", "ray tracing"),
            Pool::Bind => ("pool.bind", "bind scratch, tables"),
            Pool::FrameGen => ("pool.frame_gen", "frame generation"),
            Pool::Sharpen => ("pool.sharpen", "sharpening"),
            Pool::Upload => ("pool.upload", "upload, staging"),
            Pool::ReadBack => ("pool.read_back", "read-backs"),
            Pool::Diagnostics => ("pool.diagnostics", "diagnostics"),
            Pool::AliasPool => ("pool.alias_pool", "alias pool, shared"),
        };
        larp_core::i18n::lookup(key).unwrap_or(fallback)
    }
}

/// Where memory lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Place {
    /// The card's own memory.
    Card = 0,
    /// The PC's memory.
    Pc = 1,
}

/// Where a heap of `heap`'s properties lies.
pub(crate) fn place_of(heap: &D3D12_HEAP_PROPERTIES) -> Place {
    match heap.Type {
        D3D12_HEAP_TYPE_DEFAULT | D3D12_HEAP_TYPE_GPU_UPLOAD => Place::Card,
        D3D12_HEAP_TYPE_CUSTOM if heap.MemoryPoolPreference == D3D12_MEMORY_POOL_L1 => Place::Card,
        _ => Place::Pc,
    }
}

/// Bytes alive by pool and place: committed resources, heaps used whole,
/// pieces of `crate::heaps`' heaps (not `crate::texheap`'s, read at
/// [`now`]).
static BYTES: [[AtomicU64; 2]; N] = [const { [const { AtomicU64::new(0) }; 2] }; N];
/// `crate::heaps`' heaps by place, and the bytes of their pieces taken.
static HEAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static IN_HEAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Objects that took no private data, so are not counted (said once).
static UNTAGGED: AtomicU64 = AtomicU64::new(0);

/// Sub-bucket live bytes for `Pool::Textures` on Card:
/// 0 = other/buffer, 1 = committed RT/DS, 2 = committed UAV-only, 3 = committed SRV-only,
/// 4 = depth/plane twins, 5 = present staging.
pub(crate) const TEX_SUB_OTHER: u8 = 0;
pub(crate) const TEX_SUB_RT_DS: u8 = 1;
pub(crate) const TEX_SUB_UAV: u8 = 2;
pub(crate) const TEX_SUB_SRV: u8 = 3;
pub(crate) const TEX_SUB_TWIN: u8 = 4;
pub(crate) const TEX_SUB_PRESENT: u8 = 5;
static TEX_SUB_BYTES: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];

fn add(pool: Pool, place: Place, bytes: u64) {
    BYTES[pool as usize][place as usize].fetch_add(bytes, Ordering::Relaxed);
}

fn sub(pool: usize, place: usize, bytes: u64) {
    BYTES[pool][place].fetch_sub(bytes, Ordering::Relaxed);
}

/// `resource`, made committed in a heap of `heap`'s properties, is counted
/// into `pool` until the host destroys it.
pub(crate) fn committed(pool: Pool, heap: &D3D12_HEAP_PROPERTIES, resource: &ID3D12Resource) {
    committed_sub(pool, TEX_SUB_OTHER, heap, resource);
}

/// Like [`committed`], with a `Pool::Textures` sub-bucket tag (`TEX_SUB_*`).
pub(crate) fn committed_sub(pool: Pool, tex_sub: u8, heap: &D3D12_HEAP_PROPERTIES, resource: &ID3D12Resource) {
    // SAFETY: a plain query of a live resource.
    let desc = unsafe { resource.GetDesc() };
    let bytes = if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
        desc.Width.next_multiple_of(64 << 10)
    } else {
        let Some(host) = crate::host::host() else { return };
        // SAFETY: a plain query on a live device.
        unsafe { host.device.GetResourceAllocationInfo(0, &[desc]).SizeInBytes }
    };
    let place = place_of(heap);
    let key = if audit_enabled() && place == Place::Card && matches!(pool, Pool::Textures | Pool::Copies) {
        let k = resource.as_raw() as usize;
        if pool == Pool::Textures {
            let mut g = AUDIT_TEX.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_insert_with(HashMap::new).insert(
                k,
                TexAudit {
                    bytes,
                    width: desc.Width,
                    height: desc.Height,
                    depth: desc.DepthOrArraySize,
                    mips: desc.MipLevels,
                    format: desc.Format.0,
                    flags: desc.Flags.0,
                    tex_sub,
                },
            );
        } else {
            let mut g = AUDIT_COPIES.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_insert_with(HashMap::new).insert(k, (desc.Width, bytes, String::new()));
        }
        k
    } else {
        0
    };
    tag_sub(resource, pool, tex_sub, place, bytes, key);
}

/// `heap`, made for `pool` and used whole by it, is counted into it until
/// the host destroys it.
pub(crate) fn heap(pool: Pool, heap: &ID3D12Heap) {
    heap_sub(pool, TEX_SUB_OTHER, heap);
}

/// Like [`heap`], with a `Pool::Textures` sub-bucket tag (`TEX_SUB_*`).
pub(crate) fn heap_sub(pool: Pool, tex_sub: u8, heap: &ID3D12Heap) {
    // SAFETY: a plain query of a live heap.
    let desc = unsafe { heap.GetDesc() };
    tag_sub(heap, pool, tex_sub, place_of(&desc.Properties), desc.SizeInBytes, 0);
}

/// A heap of `crate::heaps`' of `bytes` was made at `place`;
/// [`heap_of_pieces_gone`] when it is released.
pub(crate) fn heap_of_pieces(place: Place, bytes: u64) {
    HEAPS[place as usize].fetch_add(bytes, Ordering::Relaxed);
}

/// A heap [`heap_of_pieces`] counted was released.
pub(crate) fn heap_of_pieces_gone(place: Place, bytes: u64) {
    HEAPS[place as usize].fetch_sub(bytes, Ordering::Relaxed);
}

/// A piece of `bytes` of a heap of `crate::heaps`' at `place` was taken for
/// `pool`; [`piece_back`] when it is given back.
pub(crate) fn piece(pool: Pool, place: Place, bytes: u64) {
    add(pool, place, bytes);
    IN_HEAPS[place as usize].fetch_add(bytes, Ordering::Relaxed);
}

/// A piece [`piece`] counted was given back.
pub(crate) fn piece_back(pool: Pool, place: Place, bytes: u64) {
    sub(pool as usize, place as usize, bytes);
    IN_HEAPS[place as usize].fetch_sub(bytes, Ordering::Relaxed);
}

/// Counts `bytes` at `place` into `pool` until the host destroys `object`.
fn tag_sub(object: &ID3D12Object, pool: Pool, tex_sub: u8, place: Place, bytes: u64, audit_key: usize) {
    let tag = Box::into_raw(Box::new(Tag {
        methods: &METHODS,
        refs: AtomicU32::new(1),
        pool,
        tex_sub,
        place,
        bytes,
        audit_key,
    }));
    // SAFETY: a COM object of ours, its first field its method table; the
    // `IUnknown` made here owns the reference it was made with.
    let unknown = unsafe { IUnknown::from_raw(tag.cast()) };
    // Counted first: the host may release the tag at once on a refusal.
    add(pool, place, bytes);
    if pool == Pool::Textures && place == Place::Card {
        TEX_SUB_BYTES[(tex_sub as usize).min(TEX_SUB_BYTES.len() - 1)].fetch_add(bytes, Ordering::Relaxed);
    }
    // SAFETY: a plain call on a live object; the host takes a reference of
    // its own and releases it when it destroys the object.
    if let Err(e) = unsafe { object.SetPrivateDataInterface(&KEY, &unknown) } {
        // `unknown` goes here and takes the bytes out again.
        if UNTAGGED.fetch_add(1, Ordering::Relaxed) == 0 {
            tracing::warn!(error = %e, pool = pool.name(), bytes, "memory account: a host object takes no private data and is not counted (said once; counted)");
        }
    }
}

/// A counted object's pool, place and bytes: private data of the object, a
/// minimal COM object (its first field the table of `IUnknown`'s three
/// methods) whose last release takes the bytes out.
#[repr(C)]
struct Tag {
    methods: &'static Methods,
    refs: AtomicU32,
    pool: Pool,
    tex_sub: u8,
    place: Place,
    bytes: u64,
    audit_key: usize,
}

#[repr(C)]
struct Methods {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

static METHODS: Methods = Methods { query: Tag::query, add_ref: Tag::add_ref, release: Tag::release };

/// The key of a [`Tag`] in an object's private data.
const KEY: GUID = GUID::from_u128(0x2b7e_41c9_d305_4a86_b1f2_6c0e_93a5_d71b);

impl Tag {
    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        if out.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        // SAFETY: the caller's pointers; `this` is a live `Tag`.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Tag::add_ref(this);
                *out = this;
                return windows::Win32::Foundation::S_OK;
            }
            *out = std::ptr::null_mut();
        }
        windows::Win32::Foundation::E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live `Tag`.
        unsafe { &*this.cast::<Tag>() }.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: a live `Tag`.
        let left = unsafe { &*this.cast::<Tag>() }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            // SAFETY: the last reference: made by `Box::into_raw` in `tag_sub`.
            let tag = unsafe { Box::from_raw(this.cast::<Tag>()) };
            sub(tag.pool as usize, tag.place as usize, tag.bytes);
            if tag.pool == Pool::Textures && tag.place == Place::Card {
                TEX_SUB_BYTES[(tag.tex_sub as usize).min(TEX_SUB_BYTES.len() - 1)]
                    .fetch_sub(tag.bytes, Ordering::Relaxed);
                if tag.audit_key != 0 {
                    if let Ok(mut g) = AUDIT_TEX.lock()
                        && let Some(map) = g.as_mut()
                    {
                        map.remove(&tag.audit_key);
                    }
                }
            } else if tag.pool == Pool::Copies && tag.place == Place::Card && tag.audit_key != 0 {
                if let Ok(mut g) = AUDIT_COPIES.lock()
                    && let Some(map) = g.as_mut()
                {
                    map.remove(&tag.audit_key);
                }
            }
        }
        left
    }
}

/// The account as it stands.
pub(crate) struct Account {
    /// Bytes by pool and place.
    pub(crate) pools: [[u64; 2]; N],
    /// The free space of the layer's heaps by place, and of it what is in
    /// the streamed textures' heaps (on the card).
    pub(crate) free: [u64; 2],
    pub(crate) streamed_free: u64,
}

impl Account {
    /// What the layer took at `place`: its pools and its heaps' free space.
    pub(crate) fn total(&self, place: Place) -> u64 {
        self.pools.iter().map(|p| p[place as usize]).sum::<u64>() + self.free[place as usize]
    }

    /// The pools at `place` with bytes, largest first.
    pub(crate) fn largest(&self, place: Place) -> Vec<(Pool, u64)> {
        let mut pools: Vec<(Pool, u64)> =
            POOLS.iter().map(|&p| (p, self.pools[p as usize][place as usize])).filter(|&(_, b)| b > 0).collect();
        pools.sort_by_key(|&(_, b)| std::cmp::Reverse(b));
        pools
    }
}

/// Reads the account: atomics, and D3D12 Memory Allocator's own counts
/// (`crate::texheap::bytes`, under the allocator's budget lock, which it
/// writes only when it asks the system for the budget; no lock of the
/// layer's).
pub(crate) fn now() -> Account {
    let mut pools = [[0u64; 2]; N];
    for (p, bytes) in pools.iter_mut().zip(&BYTES) {
        *p = [0, 1].map(|i| bytes[i].load(Ordering::Relaxed));
    }
    let free_of = |i: usize| HEAPS[i].load(Ordering::Relaxed).saturating_sub(IN_HEAPS[i].load(Ordering::Relaxed));
    let mut free = [free_of(0), free_of(1)];
    let [heaps, taken] = crate::texheap::bytes().unwrap_or_default();
    let streamed_free = heaps.saturating_sub(taken);
    pools[Pool::Streamed as usize][Place::Card as usize] += taken;
    free[Place::Card as usize] += streamed_free;
    Account { pools, free, streamed_free }
}

/// The title's write-combined heap's allocator object, 0 until named
/// ([`title_wc_heap`]).
static TITLE_WC_HEAP: AtomicU64 = AtomicU64::new(0);

/// Names the title's write-combined heap's allocator (the object's address;
/// `larp_game::hooks::Capacities::wc_heap_allocator`), for the line's
/// reading of how full that heap is: the title stops at a break when an
/// allocation finds no room in it.
pub fn title_wc_heap(allocator: usize) {
    TITLE_WC_HEAP.store(allocator as u64, Ordering::Relaxed);
}

/// The title's write-combined heap as its allocator counts it: bytes
/// handed out, the heap's size, and the largest allocation made so far.
/// Zeros before the title made the heap.
fn title_wc_heap_use() -> Option<[u64; 3]> {
    let allocator = TITLE_WC_HEAP.load(Ordering::Relaxed) as usize;
    if allocator == 0 {
        return None;
    }
    // SAFETY: a static object of the title's image, named by the build's
    // table; three aligned u64 fields the title writes under its own lock,
    // read here as figures for a log line.
    Some([88, 48, 128].map(|at| unsafe { ((allocator + at) as *const u64).read_volatile() }))
}

/// How often the debug line is written, and how often the compact release VRAM census is written.
const EVERY: Duration = Duration::from_secs(30);
const CENSUS_EVERY: Duration = Duration::from_secs(15);

/// When the line was last written, in milliseconds from [`START`]; whether
/// the card's use was above its budget at the last look.
static START: OnceLock<Instant> = OnceLock::new();
static WRITTEN: AtomicU64 = AtomicU64::new(0);
static CENSUS_WRITTEN: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicBool = AtomicBool::new(false);

/// Once a second (the frame line's): writes the compact release-mode VRAM
/// census every [`CENSUS_EVERY`] (and immediately when DXGI local usage first
/// passes its budget), plus the full debug line every [`EVERY`].
pub(crate) fn second() {
    let start = *START.get_or_init(Instant::now);
    let now_ms = start.elapsed().as_millis() as u64;
    let groups = crate::host::host().and_then(|h| h.video_memory_groups());
    let over = groups.is_some_and(|[own, _]| own[1] > own[0]);
    let was_over = OVER.swap(over, Ordering::Relaxed);
    let passed = over && !was_over;

    let last_census = CENSUS_WRITTEN.load(Ordering::Relaxed);
    if passed || last_census == 0 || now_ms >= last_census + CENSUS_EVERY.as_millis() as u64 {
        CENSUS_WRITTEN.store(now_ms, Ordering::Relaxed);
        census_line(groups, passed);
    }

    if audit_enabled() {
        let last_audit = AUDIT_WRITTEN.load(Ordering::Relaxed);
        if passed || last_audit == 0 || now_ms >= last_audit + AUDIT_EVERY.as_millis() as u64 {
            AUDIT_WRITTEN.store(now_ms, Ordering::Relaxed);
            audit_line();
        }
    }

    if !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    if !passed && now_ms < WRITTEN.load(Ordering::Relaxed) + EVERY.as_millis() as u64 {
        return;
    }
    WRITTEN.store(now_ms, Ordering::Relaxed);
    line(groups, passed);
}

/// Compact release-mode VRAM census (`INFO`) attributing DXGI local/shared
/// usage across all 13 hostmem pools, texheap fragmentation/empty blocks,
/// shadow copy sub-buckets, directslab, placed buffer heaps, and unnamed
/// driver/DLSS/swapchain memory.
fn census_line(groups: Option<[[u64; 4]; 2]>, passed: bool) {
    let mb = |b: u64| b >> 20;
    let a = now();
    let kept_mips = crate::mips::kept_bytes();
    let card_total = a.total(Place::Card);
    let pc_total = a.total(Place::Pc);
    let (local_used, local_budget, shared_used, shared_budget, unnamed_mb) = match groups {
        Some([own, shared]) => (
            mb(own[1]),
            mb(own[0]),
            mb(shared[1]),
            mb(shared[0]),
            (own[1] as i64 - card_total as i64) / (1 << 20),
        ),
        None => (0, 0, 0, 0, 0),
    };
    let pools_str = a
        .largest(Place::Card)
        .iter()
        .map(|&(p, b)| format!("{}={}", p.name(), mb(b)))
        .collect::<Vec<_>>()
        .join(", ");
    let tex_str = match (crate::texheap::blocks(), crate::texheap::bytes()) {
        (Some([blocks, pooled, all, spare]), Some([_, taken])) => {
            let block_mb = mb(crate::texheap::block());
            let own_mb = mb(all.saturating_sub(pooled));
            let empty_mb = spare.saturating_mul(block_mb);
            let frag_mb = mb(all.saturating_sub(taken)).saturating_sub(empty_mb);
            format!(
                "blocks={blocks}x{block_mb}MB pooled={}MB taken={}MB frag={}MB empty={}MB({spare}) own={}MB kept_mips={}MB",
                mb(pooled),
                mb(taken),
                frag_mb,
                empty_mb,
                own_mb,
                mb(kept_mips)
            )
        }
        _ => "uninit".to_owned(),
    };
    let [card_side, before_twin] = crate::shadow::card_bytes();
    let mapped_win = crate::shadow::MAPPED[0].load(Ordering::Relaxed);
    let [owned_n, owned_b, _] = crate::shadow::owned_copies();
    let [taken_n, taken_b] = crate::shadow::taken_copies();
    let [up_n, up_b] = crate::shadow::uploaded_copies();
    let [ds_slabs, ds_slab_b, ds_slices, ds_slice_b] = crate::directslab::stats();
    let heaps_str = crate::heaps::card_census()
        .iter()
        .map(|(k, _, _, live)| format!("{k:?}={live}"))
        .collect::<Vec<_>>()
        .join(",");
    let [ts_other, ts_rt_ds, ts_uav, ts_srv, ts_twin, ts_present] =
        std::array::from_fn::<u64, 6, _>(|i| mb(TEX_SUB_BYTES[i].load(Ordering::Relaxed)));
    tracing::info!(
        "vram_census{}: dxgi_local={local_used}/{local_budget}MB dxgi_shared={shared_used}/{shared_budget}MB layer_card={}MB unnamed_card={unnamed_mb}MB free_card={}MB(streamed={}MB) pc_total={}MB | pools: [{pools_str}] | tex_sub: [rt_ds={ts_rt_ds} uav={ts_uav} srv={ts_srv} twin={ts_twin} present={ts_present} other={ts_other}] | texheap: [{tex_str}] | copies: [mapped={}MB card={}MB before={}MB owned={}MB({owned_n}) taken={}MB({taken_n}) uploaded={}MB({up_n}) directslab={ds_slabs}x4MB({}MB/{}MB,{ds_slices})] | heaps_live: [{heaps_str}] placed_tex={} retired_wait={}",
        if passed { " [OVER_BUDGET]" } else { "" },
        mb(card_total),
        mb(a.free[0]),
        mb(a.streamed_free),
        mb(pc_total),
        mb(mapped_win),
        mb(card_side),
        mb(before_twin),
        mb(owned_b),
        mb(taken_b),
        mb(up_b),
        mb(ds_slab_b),
        mb(ds_slice_b),
        crate::resource::placed_textures(),
        crate::host::retired_waiting(),
    );
}

fn tex_sub_name(sub: u8) -> &'static str {
    match sub {
        TEX_SUB_RT_DS => "rt_ds",
        TEX_SUB_UAV => "uav",
        TEX_SUB_SRV => "srv",
        TEX_SUB_TWIN => "twin",
        TEX_SUB_PRESENT => "present",
        _ => "other",
    }
}

/// Opt-in detailed VRAM audit (`LARP_VRAM_AUDIT=1`): logs top committed
/// `Pool::Textures` (including twins), `pieces.rs` live-vs-mapped chunk waste,
/// `Pool::Copies` size/padding histogram, and shader-visible descriptor heap count.
fn audit_line() {
    let mb = |b: u64| b >> 20;
    let pieces_audit = crate::pieces::audit_live();
    let geom_held_b = crate::sparse::held_bytes(crate::sparse::Class::Geometry);
    let geom_str = match pieces_audit {
        Some((pieces_n, pieces_live_b)) => format!(
            "pieces={} live={}MB sparse_held={}MB waste={}MB",
            pieces_n,
            mb(pieces_live_b),
            mb(geom_held_b),
            mb(geom_held_b.saturating_sub(pieces_live_b)),
        ),
        None => format!("pieces=busy live=?MB sparse_held={}MB", mb(geom_held_b)),
    };
    let rt_pos_b = crate::sparse::held_bytes(crate::sparse::Class::Positions);
    let rt_str_b = crate::sparse::held_bytes(crate::sparse::Class::Structures);
    let (view_heaps_n, view_heaps_b) = crate::descriptor::host::view_heap_audit();

    let (copy_total_n, copy_req_b, copy_alloc_b, copy_hist, top_copies) = {
        let g = AUDIT_COPIES.lock().unwrap_or_else(|e| e.into_inner());
        let mut hist = [(0u64, 0u64); 4]; // <=64K, 64K..256K, 256K..1M, >1M
        let (mut n, mut req, mut alloc) = (0u64, 0u64, 0u64);
        let mut big: Vec<(u64, String)> = Vec::new();
        if let Some(map) = g.as_ref() {
            for (w, b, tag) in map.values() {
                let (w, b) = (*w, *b);
                n += 1;
                req += w;
                alloc += b;
                let idx = if w <= 64 << 10 {
                    0
                } else if w <= 256 << 10 {
                    1
                } else if w <= 1 << 20 {
                    2
                } else {
                    big.push((b, tag.clone()));
                    3
                };
                hist[idx].0 += 1;
                hist[idx].1 += b;
            }
        }
        big.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        big.truncate(12);
        (n, req, alloc, hist, big)
    };
    let heaps_free_str = crate::heaps::card_free_census()
        .iter()
        .map(|(k, n, tot, free)| format!("{k:?}:{n}({}MB/{}MB_free)", mb(*tot), mb(*free)))
        .collect::<Vec<_>>()
        .join(",");
    let (cp_n, cp_tot, cp_used) = crate::card_pool::audit_stats();
    let (rt_pos_copy_b, rt_pos_arr_b, rt_stg_u, rt_stg_t, rt_cmp_u, rt_cmp_t) = crate::rt::audit_stats();
    let (def_n, def_b, def_bar) = crate::resource::deferred_tex_audit();
    let twins_str = crate::resource::twin_audit();
    let copies_top_str = top_copies
        .iter()
        .map(|(b, tag)| {
            if tag.is_empty() {
                format!("{}MB", mb(*b))
            } else {
                format!("{}MB({tag})", mb(*b))
            }
        })
        .collect::<Vec<_>>()
        .join(",");

    let (tex_count, top_tex) = {
        let g = AUDIT_TEX.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(map) = g.as_ref() {
            let mut entries: Vec<TexAudit> = map.values().copied().collect();
            let count = entries.len();
            entries.sort_unstable_by_key(|e| std::cmp::Reverse(e.bytes));
            entries.truncate(20);
            (count, entries)
        } else {
            (0, Vec::new())
        }
    };

    let top_str = top_tex
        .iter()
        .map(|e| {
            format!(
                "{}MB({} {}x{}x{} m{} f{} fl{:#x})",
                mb(e.bytes),
                tex_sub_name(e.tex_sub),
                e.width,
                e.height,
                e.depth,
                e.mips,
                e.format,
                e.flags
            )
        })
        .collect::<Vec<_>>()
        .join(", ");

    let live_res_tex = crate::resource::live_texture_resource_count();
    tracing::info!(
        "vram_audit: geom[{geom_str}] rt_sparse[pos={}MB(live={}MB+arr={}MB) struct={}MB slabs=stg:{}/{}MB,cmp:{}/{}MB] deferred_tex[n={} est={}MB bar={}] heaps_free=[{heaps_free_str}] card_pool=[{cp_n}x4MB({}MB/{}MB_used)] twins=[{twins_str}] view_heaps[n={} vram={}MB] copies_card[n={} req={}MB alloc={}MB pad={}MB | <=64K:{}({}MB) 64-256K:{}({}MB) 256K-1M:{}({}MB) >1M:{}({}MB) top12: {copies_top_str}] tex_committed[n={} live_res={} top20: {}]",
        mb(rt_pos_b),
        mb(rt_pos_copy_b),
        mb(rt_pos_arr_b),
        mb(rt_str_b),
        mb(rt_stg_u),
        mb(rt_stg_t),
        mb(rt_cmp_u),
        mb(rt_cmp_t),
        def_n,
        mb(def_b),
        def_bar,
        mb(cp_tot),
        mb(cp_used),
        view_heaps_n,
        mb(view_heaps_b),
        copy_total_n,
        mb(copy_req_b),
        mb(copy_alloc_b),
        mb(copy_alloc_b.saturating_sub(copy_req_b)),
        copy_hist[0].0, mb(copy_hist[0].1),
        copy_hist[1].0, mb(copy_hist[1].1),
        copy_hist[2].0, mb(copy_hist[2].1),
        copy_hist[3].0, mb(copy_hist[3].1),
        tex_count,
        live_res_tex,
        top_str,
    );
}

/// The account's line. The kept mip textures' bytes in it are read under
/// the mip handles' lock (`crate::mips::kept_bytes`): once a line, not by
/// the panel.
fn line(groups: Option<[[u64; 4]; 2]>, passed: bool) {
    let mb = |b: u64| b >> 20;
    let a = now();
    let kept = crate::mips::kept_bytes();
    let list = |place: Place| {
        a.largest(place)
            .iter()
            .map(|&(p, b)| {
                if p == Pool::Streamed {
                    format!("{} {} (kept mip textures {})", p.name(), mb(b), mb(kept))
                } else {
                    format!("{} {}", p.name(), mb(b))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let card = a.total(Place::Card);
    let system = groups.map_or_else(
        || "the system reports no figures".to_owned(),
        |[own, shared]| {
            format!(
                "the system's count: the card's own memory in use {} of a budget of {}, the PC's shared with the card in \
                 use {} of {}; on the card and in no pool (the runtime's and the driver's, DLSS's, the swap chain, \
                 pipelines, descriptor heaps): {}",
                mb(own[1]),
                mb(own[0]),
                mb(shared[1]),
                mb(shared[0]),
                (own[1] as i64 - card as i64) / (1 << 20)
            )
        },
    );
    tracing::debug!(
        "the layer's memory on the host device, MB{}: on the card {}: {}; free in the layer's heaps there {} (of it in the \
         streamed textures' heaps {}); in the PC's memory {}: {}; free in the layer's heaps there {}; {}{}{}{}",
        if passed { ", as the card's use passes its budget" } else { "" },
        mb(card),
        list(Place::Card),
        mb(a.free[0]),
        mb(a.streamed_free),
        mb(a.total(Place::Pc)),
        list(Place::Pc),
        mb(a.free[1]),
        system,
        match title_wc_heap_use() {
            Some([used, size, largest]) if size > 0 => format!(
                "; the title's write-combined heap: {} of {} handed out, its largest allocation {}{}",
                mb(used),
                mb(size),
                mb(largest),
                match crate::wcdemand::figures() {
                    Some(([now, most, outside, refused], [commits, commit_ms, decommits, decommit_ms])) => format!(
                        ", committed for it {} (at most {}), {outside} pages committed for an access outside an \
                         allocation, {refused} commits refused, {commits:.1} commits ({commit_ms:.3} ms) and \
                         {decommits:.1} decommits ({decommit_ms:.3} ms) a frame",
                        mb(now),
                        mb(most)
                    ),
                    None => ", committed whole".to_owned(),
                }
            ),
            _ => String::new(),
        },
        match UNTAGGED.load(Ordering::Relaxed) {
            0 => String::new(),
            n => format!("; {n} objects not counted (they took no private data)"),
        },
        crate::cardmem::line(&a, kept)
    );
}
