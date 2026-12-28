//! WDDM video-memory residency priorities (`ID3D12Device1::SetResidencyPriority`).
//!
//! By default every D3D12 heap and committed resource receives
//! `D3D12_RESIDENCY_PRIORITY_NORMAL`. On 6–12 GiB GPUs under memory pressure,
//! WDDM's video memory manager (`VidMm`) treats render targets, depth-stencil
//! buffers, frame-generation surfaces, and GPU work heaps the same as cold
//! streamed textures or system-memory staging buffers, causing eviction stalls
//! when hot frame resources are paged out across PCIe.
//!
//! This module assigns a four-tier priority hierarchy strictly within D3D12's
//! guaranteed non-privileged range (`LOW`..=`HIGH`; `MAXIMUM` is avoided per
//! Microsoft's D3D12 guidance because it is not guaranteed on all systems):
//!
//! - [`Priority::Critical`] (`D3D12_RESIDENCY_PRIORITY_HIGH`, `0xA001_0000`):
//!   committed render targets, depth-stencil textures and depth twins, frame
//!   generation and sharpening surfaces, and card-local buffer heaps (`heaps::Kind::Card`).
//! - [`Priority::Elevated`] (`0x9000_0000`, midpoint between `NORMAL` and `HIGH`):
//!   committed unordered-access textures, shader-writable card buffers, and
//!   CPU-visible VRAM (`GPU_UPLOAD` / NVAPI CVV) allocations.
//! - *(Untouched WDDM default `NORMAL`, `0x7800_0000`)*: read-only streamed and
//!   sampled textures, so WDDM trims cold streamed textures before hot targets.
//! - [`Priority::Low`] (`D3D12_RESIDENCY_PRIORITY_LOW`, `0x5000_0000`):
//!   system-memory upload, read-back, and shared staging heaps/buffers.
//!
//! Note: D3D12 requires `SetResidencyPriority` to be called on committed
//! resources or on the owning `ID3D12Heap` (never on placed resources).
//!
//! Enabled by default; set `LARP_RESIDENCY_PRIORITY=0` (or `off`/`false`/`no`)
//! to disable for A/B testing.

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{E_NOINTERFACE, E_NOTIMPL};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_RESIDENCY_PRIORITY, D3D12_RESIDENCY_PRIORITY_HIGH, D3D12_RESIDENCY_PRIORITY_LOW,
    ID3D12Device, ID3D12Device1, ID3D12Heap, ID3D12Pageable, ID3D12Resource,
};
use windows::core::Interface;

/// Midpoint between `D3D12_RESIDENCY_PRIORITY_NORMAL` (`0x7800_0000`) and
/// `D3D12_RESIDENCY_PRIORITY_HIGH` (`0xA001_0000`).
const PRIORITY_ELEVATED: D3D12_RESIDENCY_PRIORITY = D3D12_RESIDENCY_PRIORITY(0x9000_0000_u32 as i32);

/// Residency tier for a committed resource or `ID3D12Heap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Priority {
    /// Render targets, depth-stencil buffers, frame-gen/sharpening surfaces,
    /// and card-local buffer heaps (`D3D12_RESIDENCY_PRIORITY_HIGH`).
    Critical,
    /// Shader-writable UAV textures, card UAV buffers, and CPU-visible VRAM
    /// buffers (strictly above WDDM `NORMAL`, below `Critical`).
    Elevated,
    /// System-memory upload, read-back, and shared staging allocations
    /// (`D3D12_RESIDENCY_PRIORITY_LOW`).
    Low,
}

impl Priority {
    #[inline]
    pub(crate) const fn raw(self) -> D3D12_RESIDENCY_PRIORITY {
        match self {
            Self::Critical => D3D12_RESIDENCY_PRIORITY_HIGH,
            Self::Elevated => PRIORITY_ELEVATED,
            Self::Low => D3D12_RESIDENCY_PRIORITY_LOW,
        }
    }

    #[inline]
    const fn bucket(self) -> usize {
        match self {
            Self::Critical => 0,
            Self::Elevated => 1,
            Self::Low => 2,
        }
    }
}

/// Applied residency priority calls by tier (`[Critical, Elevated, Low]`) plus failures.
static COUNTS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Cleared once if the runtime reports `ID3D12Device1` / `SetResidencyPriority` unsupported.
static SUPPORTED: AtomicBool = AtomicBool::new(true);

fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_none_or(|v| {
            v != "0"
                && !v.eq_ignore_ascii_case("off")
                && !v.eq_ignore_ascii_case("false")
                && !v.eq_ignore_ascii_case("no")
        })
}

/// Whether WDDM residency priority tagging is active (`LARP_RESIDENCY_PRIORITY`, default on).
#[inline]
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = flag_on(std::env::var_os("LARP_RESIDENCY_PRIORITY").as_deref());
        tracing::info!(on, "residency: WDDM tiered residency priorities (LARP_RESIDENCY_PRIORITY)");
        on
    })
}

/// Classifies a committed texture's `D3D12_RESOURCE_FLAGS` bitmask into a
/// residency tier, or `None` to leave read-only/streamed textures at WDDM's
/// default `NORMAL` priority.
///
/// Bit definitions match `D3D12_RESOURCE_FLAGS`:
/// `0x1` = `ALLOW_RENDER_TARGET`, `0x2` = `ALLOW_DEPTH_STENCIL`,
/// `0x4` = `ALLOW_UNORDERED_ACCESS`.
#[inline]
pub(crate) const fn for_texture_flags(flags: u32) -> Option<Priority> {
    const ALLOW_RENDER_TARGET: u32 = 1;
    const ALLOW_DEPTH_STENCIL: u32 = 2;
    const ALLOW_UNORDERED_ACCESS: u32 = 4;
    if flags & (ALLOW_RENDER_TARGET | ALLOW_DEPTH_STENCIL) != 0 {
        Some(Priority::Critical)
    } else if flags & ALLOW_UNORDERED_ACCESS != 0 {
        Some(Priority::Elevated)
    } else {
        None
    }
}

/// Sets the WDDM residency priority of a **committed** `ID3D12Resource`.
///
/// Must not be called on placed resources (call [`set_heap`] on their owning
/// `ID3D12Heap` instead).
pub(crate) fn set_resource(device: &ID3D12Device, resource: &ID3D12Resource, priority: Priority) {
    if !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(pageable) = resource.cast::<ID3D12Pageable>() {
        set_pageable(device, &pageable, priority);
    }
}

/// Sets the WDDM residency priority of an `ID3D12Heap` (covering all resources
/// placed inside it).
pub(crate) fn set_heap(device: &ID3D12Device, heap: &ID3D12Heap, priority: Priority) {
    if !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(pageable) = heap.cast::<ID3D12Pageable>() {
        set_pageable(device, &pageable, priority);
    }
}

fn set_pageable(device: &ID3D12Device, pageable: &ID3D12Pageable, priority: Priority) {
    let Ok(device1) = device.cast::<ID3D12Device1>() else {
        if SUPPORTED.swap(false, Ordering::Relaxed) {
            tracing::info!("residency: ID3D12Device1 unavailable; leaving default residency priorities");
        }
        return;
    };
    let objects = [Some(pageable.clone())];
    let priorities = [priority.raw()];
    // SAFETY: `objects` and `priorities` are valid 1-element arrays backed by a live pageable.
    let result = unsafe { device1.SetResidencyPriority(1, objects.as_ptr(), priorities.as_ptr()) };
    match result {
        Ok(()) => {
            COUNTS[priority.bucket()].fetch_add(1, Ordering::Relaxed);
        }
        Err(e) if e.code() == E_NOTIMPL || e.code() == E_NOINTERFACE => {
            if SUPPORTED.swap(false, Ordering::Relaxed) {
                tracing::info!(error = %e, "residency: SetResidencyPriority unsupported; leaving default priorities");
            }
        }
        Err(e) => {
            COUNTS[3].fetch_add(1, Ordering::Relaxed);
            static SAID: AtomicBool = AtomicBool::new(false);
            if !SAID.swap(true, Ordering::Relaxed) {
                tracing::debug!(error = %e, ?priority, "residency: SetResidencyPriority failed (said once)");
            }
        }
    }
}

fn set_pageables(device: &ID3D12Device, objects: &[Option<ID3D12Pageable>], priorities: &[Priority]) {
    if objects.is_empty() || !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return;
    }
    let Ok(device1) = device.cast::<ID3D12Device1>() else {
        if SUPPORTED.swap(false, Ordering::Relaxed) {
            tracing::info!("residency: ID3D12Device1 unavailable; leaving default residency priorities");
        }
        return;
    };
    let raw_prios: Vec<D3D12_RESIDENCY_PRIORITY> = priorities.iter().map(|p| p.raw()).collect();
    // SAFETY: `objects` and `raw_prios` have equal length and live COM pageables.
    let result = unsafe { device1.SetResidencyPriority(objects.len() as u32, objects.as_ptr(), raw_prios.as_ptr()) };
    match result {
        Ok(()) => {
            for p in priorities {
                COUNTS[p.bucket()].fetch_add(1, Ordering::Relaxed);
            }
        }
        Err(e) if e.code() == E_NOTIMPL || e.code() == E_NOINTERFACE => {
            if SUPPORTED.swap(false, Ordering::Relaxed) {
                tracing::info!(error = %e, "residency: SetResidencyPriority unsupported; leaving default priorities");
            }
        }
        Err(_) => {
            COUNTS[3].fetch_add(objects.len() as u64, Ordering::Relaxed);
        }
    }
}

// ---------------------------------------------------------------------------
// WDDM spilled-VRAM recovery (`LARP_RESIDENCY_RECLAIM`, default ON).
// Adapted from `recompdev/tequila` v0.7.2 `residency.rs` (GPL-3.0-or-later).
// ---------------------------------------------------------------------------

const RECLAIM_HEADROOM_MIN: u64 = 512 << 20;
const RECLAIM_HEADROOM_PCT: u64 = 5;
const RECLAIM_SPILL_SHARED_DELTA: u64 = 64 << 20;
const RECLAIM_SHARED_MIN: u64 = 128 << 20;
const RECLAIM_PROGRESS_BYTES: u64 = 32 << 20;
const RECLAIM_CALM_SAMPLES: u32 = 3;
const RECLAIM_COOLDOWN: Duration = Duration::from_secs(15);
const RECLAIM_MAX_COOLDOWN: Duration = Duration::from_secs(120);
const RECLAIM_BATCH_BYTES: u64 = 256 << 20;
const RECLAIM_BATCH_MAX: usize = 4;

/// `LARP_RESIDENCY_RECLAIM` (default ON; `0`/`off`/`false`/`no` disables).
pub(crate) fn reclaim_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = flag_on(std::env::var_os("LARP_RESIDENCY_RECLAIM").as_deref());
        tracing::info!(on, "residency: WDDM spilled-VRAM priority recovery (LARP_RESIDENCY_RECLAIM)");
        on
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReclaimSample {
    now: Instant,
    local_budget: u64,
    local_used: u64,
    shared_used: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReclaimAction {
    None,
    Refresh { max_bytes: u64, max_items: usize },
}

#[derive(Debug)]
struct ReclaimState {
    baseline_shared: Option<u64>,
    spilled: bool,
    observed_local_over: bool,
    shared_at_spill_start: u64,
    peak_shared: u64,
    calm_samples: u32,
    cooldown: Duration,
    last_reclaim: Option<Instant>,
    awaiting_progress: bool,
    shared_before_reclaim: u64,
    cursor: usize,
}

impl ReclaimState {
    const fn new() -> Self {
        Self {
            baseline_shared: None,
            spilled: false,
            observed_local_over: false,
            shared_at_spill_start: 0,
            peak_shared: 0,
            calm_samples: 0,
            cooldown: RECLAIM_COOLDOWN,
            last_reclaim: None,
            awaiting_progress: false,
            shared_before_reclaim: 0,
            cursor: 0,
        }
    }

    fn required_headroom(local_budget: u64) -> u64 {
        RECLAIM_HEADROOM_MIN.max(local_budget.saturating_mul(RECLAIM_HEADROOM_PCT) / 100)
    }

    fn step(&mut self, sample: ReclaimSample, enabled: bool) -> ReclaimAction {
        if !enabled || sample.local_budget == 0 {
            return ReclaimAction::None;
        }
        if sample.local_used >= sample.local_budget {
            if !self.spilled {
                self.spilled = true;
                self.shared_at_spill_start =
                    self.baseline_shared.map_or(0, |base| base.min(sample.shared_used));
                self.peak_shared = sample.shared_used;
            } else {
                self.peak_shared = self.peak_shared.max(sample.shared_used);
            }
            self.observed_local_over = true;
            self.calm_samples = 0;
            return ReclaimAction::None;
        }
        let headroom = sample.local_budget.saturating_sub(sample.local_used);
        if headroom < Self::required_headroom(sample.local_budget) {
            self.calm_samples = 0;
            return ReclaimAction::None;
        }
        if !self.spilled {
            let base = self.baseline_shared.map_or(sample.shared_used, |b| b.min(sample.shared_used));
            self.baseline_shared = Some(base);
            if sample.shared_used >= RECLAIM_SHARED_MIN
                && sample.shared_used >= base.saturating_add(RECLAIM_SPILL_SHARED_DELTA)
            {
                self.spilled = true;
                self.observed_local_over = false;
                self.shared_at_spill_start = base;
                self.peak_shared = sample.shared_used;
                self.calm_samples = 1;
            } else {
                self.calm_samples = 0;
                return ReclaimAction::None;
            }
        } else {
            self.peak_shared = self.peak_shared.max(sample.shared_used);
            self.calm_samples = self.calm_samples.saturating_add(1);
        }
        if sample.shared_used < RECLAIM_SHARED_MIN
            || sample.shared_used <= self.shared_at_spill_start.saturating_add(RECLAIM_PROGRESS_BYTES)
        {
            self.clear_spill(sample.shared_used);
            return ReclaimAction::None;
        }
        if self.calm_samples < RECLAIM_CALM_SAMPLES {
            return ReclaimAction::None;
        }
        if let Some(last) = self.last_reclaim
            && sample.now.saturating_duration_since(last) < self.cooldown
        {
            return ReclaimAction::None;
        }
        if self.awaiting_progress {
            self.awaiting_progress = false;
            if sample.shared_used.saturating_add(RECLAIM_PROGRESS_BYTES) <= self.shared_before_reclaim {
                self.cooldown = RECLAIM_COOLDOWN;
            } else {
                self.cooldown = self.cooldown.saturating_mul(2).min(RECLAIM_MAX_COOLDOWN);
                if (!self.observed_local_over || self.baseline_shared.is_none())
                    && self.cooldown == RECLAIM_MAX_COOLDOWN
                {
                    self.clear_spill(sample.shared_used);
                    return ReclaimAction::None;
                }
            }
        }
        ReclaimAction::Refresh {
            max_bytes: RECLAIM_BATCH_BYTES.min(headroom.saturating_sub(RECLAIM_HEADROOM_MIN / 2)),
            max_items: RECLAIM_BATCH_MAX,
        }
    }

    fn record_cycle(&mut self, now: Instant, shared_used: u64, objects: usize) {
        self.last_reclaim = Some(now);
        if objects > 0 {
            self.awaiting_progress = true;
            self.shared_before_reclaim = shared_used;
        }
    }

    fn clear_spill(&mut self, new_baseline: u64) {
        self.spilled = false;
        self.observed_local_over = false;
        self.calm_samples = 0;
        self.awaiting_progress = false;
        self.cooldown = RECLAIM_COOLDOWN;
        self.baseline_shared = Some(new_baseline);
        self.shared_at_spill_start = new_baseline;
        self.peak_shared = new_baseline;
    }
}

struct ReclaimSlot {
    pageable: Mutex<Option<ID3D12Pageable>>,
    priority: Priority,
    bytes: u64,
}

// SAFETY: D3D12 pageables are free-threaded; the mutex guards slot clearing on drop.
unsafe impl Send for ReclaimSlot {}
unsafe impl Sync for ReclaimSlot {}

/// RAII registration for an active card-local heap eligible for spilled-VRAM
/// priority refresh. Dropping clears the COM reference immediately.
pub(crate) struct ReclaimHandle(Arc<ReclaimSlot>);

impl Drop for ReclaimHandle {
    fn drop(&mut self) {
        let pageable = self.0.pageable.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(pageable);
    }
}

static RECLAIM_STATE: Mutex<ReclaimState> = Mutex::new(ReclaimState::new());
static RECLAIM_SLOTS: Mutex<Vec<Weak<ReclaimSlot>>> = Mutex::new(Vec::new());
static RECLAIM_COUNTS: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub(crate) fn register_reclaimable_heap(
    heap: &ID3D12Heap,
    priority: Priority,
    bytes: u64,
) -> Option<ReclaimHandle> {
    if !reclaim_on() || !matches!(priority, Priority::Critical | Priority::Elevated) || bytes == 0 {
        return None;
    }
    let pageable = heap.cast::<ID3D12Pageable>().ok()?;
    let slot = Arc::new(ReclaimSlot {
        pageable: Mutex::new(Some(pageable)),
        priority,
        bytes,
    });
    let mut slots = RECLAIM_SLOTS.lock().unwrap_or_else(|e| e.into_inner());
    if slots.len() == slots.capacity() {
        slots.retain(|w| w.strong_count() > 0);
        let slack = (slots.len() / 4).max(4);
        slots.reserve(slack);
    }
    slots.push(Arc::downgrade(&slot));
    Some(ReclaimHandle(slot))
}

/// Refreshes residency priority on a bounded batch of active card-local heaps
/// when WDDM shared-memory spill is detected and local headroom returns.
/// Never evicts while GPU queues are active.
pub(crate) fn reclaim_spilled(device: &ID3D12Device, groups: [[u64; 4]; 2]) -> usize {
    if !reclaim_on() || !enabled() || !SUPPORTED.load(Ordering::Relaxed) {
        return 0;
    }
    let now = Instant::now();
    let sample = ReclaimSample {
        now,
        local_budget: groups[0][0],
        local_used: groups[0][1],
        shared_used: groups[1][1],
    };
    let (action, cursor) = {
        let mut state = RECLAIM_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let action = state.step(sample, true);
        (action, state.cursor)
    };
    let ReclaimAction::Refresh { max_bytes, max_items } = action else {
        return 0;
    };
    let mut candidates = {
        let Ok(mut slots) = RECLAIM_SLOTS.try_lock() else {
            return 0;
        };
        let mut out = Vec::with_capacity(slots.len());
        slots.retain(|weak| {
            let Some(slot) = weak.upgrade() else { return false };
            out.push(slot);
            true
        });
        out
    };
    if candidates.is_empty() || max_items == 0 || max_bytes == 0 {
        return 0;
    }
    candidates.sort_by_key(|slot| (slot.priority.bucket(), std::cmp::Reverse(slot.bytes)));
    let len = candidates.len();
    let start = cursor % len;
    let mut objects: Vec<Option<ID3D12Pageable>> = Vec::with_capacity(max_items);
    let mut priorities: Vec<Priority> = Vec::with_capacity(max_items);
    let mut reclaimed_bytes = 0u64;
    for slot in candidates[start..].iter().chain(&candidates[..start]) {
        if !objects.is_empty() && reclaimed_bytes.saturating_add(slot.bytes) > max_bytes {
            continue;
        }
        let Ok(guard) = slot.pageable.try_lock() else { continue };
        let Some(pageable) = guard.as_ref() else { continue };
        if objects.iter().flatten().any(|p| p.as_raw() == pageable.as_raw()) {
            continue;
        }
        objects.push(Some(pageable.clone()));
        priorities.push(slot.priority);
        reclaimed_bytes = reclaimed_bytes.saturating_add(slot.bytes);
        if objects.len() >= max_items {
            break;
        }
    }
    let count = objects.len();
    if count == 0 {
        return 0;
    }
    set_pageables(device, &objects, &priorities);
    {
        let mut state = RECLAIM_STATE.lock().unwrap_or_else(|e| e.into_inner());
        state.cursor = start.wrapping_add(count) % len;
        state.record_cycle(now, sample.shared_used, count);
    }
    let cycles = RECLAIM_COUNTS[0].fetch_add(1, Ordering::Relaxed) + 1;
    RECLAIM_COUNTS[1].fetch_add(count as u64, Ordering::Relaxed);
    RECLAIM_COUNTS[2].fetch_add(reclaimed_bytes, Ordering::Relaxed);
    if cycles == 1 || cycles.is_power_of_two() {
        tracing::info!(
            cycles,
            objects = count,
            mb = reclaimed_bytes >> 20,
            local_used_mb = sample.local_used >> 20,
            local_budget_mb = sample.local_budget >> 20,
            shared_used_mb = sample.shared_used >> 20,
            "residency reclaim: refreshed spilled VRAM heap priorities (LARP_RESIDENCY_RECLAIM)"
        );
    }
    count
}

#[cfg(test)]
pub(crate) fn counts() -> [u64; 4] {
    [
        COUNTS[0].load(Ordering::Relaxed),
        COUNTS[1].load(Ordering::Relaxed),
        COUNTS[2].load(Ordering::Relaxed),
        COUNTS[3].load(Ordering::Relaxed),
    ]
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
    use windows::Win32::Graphics::Direct3D12::{
        D3D12_HEAP_DESC, D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
        D3D12_HEAP_TYPE_DEFAULT, D3D12_HEAP_TYPE_UPLOAD, D3D12_RESIDENCY_PRIORITY_HIGH,
        D3D12_RESIDENCY_PRIORITY_LOW, D3D12_RESIDENCY_PRIORITY_MAXIMUM, D3D12_RESIDENCY_PRIORITY_MINIMUM,
        D3D12_RESIDENCY_PRIORITY_NORMAL, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER,
        D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COMMON,
        D3D12_RESOURCE_STATE_GENERIC_READ, D3D12_TEXTURE_LAYOUT_ROW_MAJOR, D3D12CreateDevice, ID3D12Device,
        ID3D12Heap, ID3D12Resource,
    };
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

    use super::{
        Priority, RECLAIM_CALM_SAMPLES, RECLAIM_COOLDOWN, RECLAIM_MAX_COOLDOWN, ReclaimAction,
        ReclaimSample, ReclaimState, counts, flag_on, for_texture_flags, set_heap, set_resource,
    };
    use std::time::{Duration, Instant};

    #[test]
    fn env_flag_defaults_on_and_respects_disable_values() {
        assert!(flag_on(None));
        assert!(flag_on(Some(OsStr::new(""))));
        assert!(flag_on(Some(OsStr::new("1"))));
        assert!(flag_on(Some(OsStr::new("on"))));
        assert!(flag_on(Some(OsStr::new("true"))));
        for off in ["0", "off", "OFF", "false", "FALSE", "no", "NO", " 0 ", "off\r\n", "\tfalse "] {
            assert!(!flag_on(Some(OsStr::new(off))), "{off:?} should disable residency priorities");
        }
    }

    #[test]
    fn reclaim_state_detects_spill_waits_for_headroom_and_backs_off() {
        let mut state = ReclaimState::new();
        let mut t = Instant::now();
        let budget = 6 << 30;
        assert_eq!(
            state.step(ReclaimSample { now: t, local_budget: budget, local_used: 4600 << 20, shared_used: 200 << 20 }, true),
            ReclaimAction::None
        );
        for step in 0..RECLAIM_CALM_SAMPLES {
            t += Duration::from_secs(1);
            let act = state.step(
                ReclaimSample { now: t, local_budget: budget, local_used: 4800 << 20, shared_used: 500 << 20 },
                true,
            );
            if step + 1 < RECLAIM_CALM_SAMPLES {
                assert_eq!(act, ReclaimAction::None);
            } else {
                assert!(matches!(act, ReclaimAction::Refresh { .. }));
            }
        }
        state.record_cycle(t, 500 << 20, 4);
        assert_eq!(
            state.step(ReclaimSample { now: t + Duration::from_secs(5), local_budget: budget, local_used: 4800 << 20, shared_used: 500 << 20 }, true),
            ReclaimAction::None
        );
        for _ in 0..4 {
            t += RECLAIM_MAX_COOLDOWN;
            let act = state.step(ReclaimSample { now: t, local_budget: budget, local_used: 4800 << 20, shared_used: 500 << 20 }, true);
            if matches!(act, ReclaimAction::Refresh { .. }) {
                state.record_cycle(t, 500 << 20, 4);
            }
        }
        assert!(!state.spilled, "persistent non-shrinking shared floor should rebase");
        assert_eq!(state.cooldown, RECLAIM_COOLDOWN);
    }

    #[test]
    fn priority_ordering_stays_within_d3d12_guaranteed_range() {
        let min = D3D12_RESIDENCY_PRIORITY_MINIMUM.0 as u32;
        let low = Priority::Low.raw().0 as u32;
        let normal = D3D12_RESIDENCY_PRIORITY_NORMAL.0 as u32;
        let elevated = Priority::Elevated.raw().0 as u32;
        let critical = Priority::Critical.raw().0 as u32;
        let max = D3D12_RESIDENCY_PRIORITY_MAXIMUM.0 as u32;

        assert_eq!(low, D3D12_RESIDENCY_PRIORITY_LOW.0 as u32);
        assert_eq!(critical, D3D12_RESIDENCY_PRIORITY_HIGH.0 as u32);
        assert!(min < low);
        assert!(low < normal);
        assert!(normal < elevated);
        assert!(elevated < critical);
        assert!(critical < max);
    }

    #[test]
    fn texture_flags_classify_targets_uavs_and_read_only_textures() {
        // Plain read-only / streamed texture -> untouched WDDM NORMAL.
        assert_eq!(for_texture_flags(0), None);
        // Deny-shader-resource (0x8) without RT/DS/UAV -> untouched NORMAL.
        assert_eq!(for_texture_flags(0x8), None);
        // Render target, depth-stencil, or combined with UAV -> Critical.
        assert_eq!(for_texture_flags(0x1), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x2), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x1 | 0x4), Some(Priority::Critical));
        assert_eq!(for_texture_flags(0x2 | 0x4), Some(Priority::Critical));
        // Compute UAV-only texture -> Elevated.
        assert_eq!(for_texture_flags(0x4), Some(Priority::Elevated));
    }

    #[test]
    #[ignore = "requires a D3D12 device"]
    fn set_residency_priority_succeeds_for_all_tiers_on_hardware() {
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: plain device creation on the default adapter.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }
            .expect("D3D12CreateDevice failed");
        let device = device.expect("D3D12 device missing");

        let before = counts();

        // 1. Committed DEFAULT UAV buffer -> Elevated.
        let default_heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let uav_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: 65536,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut uav_buf: Option<ID3D12Resource> = None;
        // SAFETY: plain committed buffer creation.
        unsafe {
            device.CreateCommittedResource(
                &default_heap,
                D3D12_HEAP_FLAG_NONE,
                &uav_desc,
                D3D12_RESOURCE_STATE_COMMON,
                None,
                &mut uav_buf,
            )
        }
        .expect("CreateCommittedResource (default) failed");
        set_resource(&device, uav_buf.as_ref().unwrap(), Priority::Elevated);

        // 2. Committed UPLOAD buffer -> Low.
        let upload_heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() };
        let upload_desc = D3D12_RESOURCE_DESC { Flags: Default::default(), ..uav_desc };
        let mut upload_buf: Option<ID3D12Resource> = None;
        // SAFETY: plain committed upload buffer creation.
        unsafe {
            device.CreateCommittedResource(
                &upload_heap,
                D3D12_HEAP_FLAG_NONE,
                &upload_desc,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                None,
                &mut upload_buf,
            )
        }
        .expect("CreateCommittedResource (upload) failed");
        set_resource(&device, upload_buf.as_ref().unwrap(), Priority::Low);

        // 3. Card ID3D12Heap -> Critical.
        let heap_desc = D3D12_HEAP_DESC {
            SizeInBytes: 65536,
            Properties: default_heap,
            Alignment: 0,
            Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
        };
        let mut card_heap: Option<ID3D12Heap> = None;
        // SAFETY: plain heap creation.
        unsafe { device.CreateHeap(&heap_desc, &mut card_heap) }.expect("CreateHeap failed");
        set_heap(&device, card_heap.as_ref().unwrap(), Priority::Critical);

        let after = counts();
        assert_eq!(after[0] - before[0], 1, "Critical heap priority should succeed");
        assert_eq!(after[1] - before[1], 1, "Elevated resource priority should succeed");
        assert_eq!(after[2] - before[2], 1, "Low resource priority should succeed");
        assert_eq!(after[3] - before[3], 0, "no SetResidencyPriority errors expected");
    }
}
