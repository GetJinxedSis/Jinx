//! How much of the card's memory the game may take, and what goes beside it when that is not enough (`docs/PC_RENDER.md`, "A limit for the card's
//! memory").
//!
//! Windows says what it gives us of the card. The player may want the game to stay under less ([`set_most`]). And with [`set_beside`] the textures of the
//! files go into ordinary memory where the card would come nearer than a tenth to that: the card reads them there over the bus, which is slow, but
//! what it draws into and its structures for rays keep their places. (Without it Windows chooses what goes, and brings it back late.)
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use windows::Win32::Graphics::Direct3D12::{D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE, D3D12_HEAP_PROPERTIES, D3D12_HEAP_TYPE_CUSTOM, D3D12_MEMORY_POOL_L0};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

/// Unified VRAM containment policy (`JINX_NATIVE_VRAM_MODE` / `LARP_VRAM_MODE`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum VramMode {
    /// Resolves from detected card memory: `< 7 GiB` -> `Tight`, `7..=10 GiB` -> `Balanced`, `> 10 GiB` -> `Relaxed`.
    Auto = 0,
    /// Moderate proactive reclamation for 8–10 GiB cards.
    Balanced = 1,
    /// Aggressive zero-visual-loss containment for <= 6 GiB cards.
    Tight = 2,
    /// Upstream Darner defaults for 12+ GiB GPUs.
    Relaxed = 3,
}

impl VramMode {
    pub fn parse(value: &str) -> Option<VramMode> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(VramMode::Auto),
            "balanced" => Some(VramMode::Balanced),
            "tight" => Some(VramMode::Tight),
            "relaxed" => Some(VramMode::Relaxed),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            VramMode::Auto => "auto",
            VramMode::Balanced => "balanced",
            VramMode::Tight => "tight",
            VramMode::Relaxed => "relaxed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            VramMode::Auto => "Auto",
            VramMode::Balanced => "Balanced",
            VramMode::Tight => "Tight",
            VramMode::Relaxed => "Relaxed",
        }
    }

    fn from_u8(v: u8) -> VramMode {
        match v {
            1 => VramMode::Balanced,
            2 => VramMode::Tight,
            3 => VramMode::Relaxed,
            _ => VramMode::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StalePolicy {
    pub(super) left_trigger: u64,
    pub(super) batch_bytes: u64,
    pub(super) batch_count: usize,
    pub(super) idle_frames: u32,
    pub(super) default_keeps_small: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpacePolicy {
    pub(super) spare_bytes: u64,
    pub(super) low_bytes: u64,
    pub(super) kept_frames: u64,
    pub(super) skip_prealloc_when_short: bool,
    pub(super) compact_enabled: bool,
    pub(super) compact_every_frames: u64,
    pub(super) compact_max_used_tiles: u32,
    pub(super) compact_max_heaps_per_pass: usize,
    pub(super) compact_max_tiles_per_pass: usize,
    pub(super) compact_quiescent_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BenchPolicy {
    pub(super) initial_bytes: u64,
    pub(super) idle_frames: u64,
}

const UNSET_VRAM_MODE: u8 = u8::MAX;
static VRAM_MODE: AtomicU8 = AtomicU8::new(UNSET_VRAM_MODE);

/// Raw configured VRAM control mode (`Auto` / `Balanced` / `Tight` / `Relaxed`).
pub fn vram_mode() -> VramMode {
    let raw = VRAM_MODE.load(Relaxed);
    if raw != UNSET_VRAM_MODE {
        return VramMode::from_u8(raw);
    }
    let parsed = jinx_native_core::switch::env_var("JINX_NATIVE_VRAM_MODE")
        .ok()
        .and_then(|v| VramMode::parse(&v))
        .unwrap_or(VramMode::Auto);
    match VRAM_MODE.compare_exchange(UNSET_VRAM_MODE, parsed as u8, Relaxed, Relaxed) {
        Ok(_) => parsed,
        Err(existing) => VramMode::from_u8(existing),
    }
}

/// Set VRAM control mode live. Returns `false` if `value` is not recognized.
pub fn set_vram_mode_str(value: &str) -> bool {
    let Some(mode) = VramMode::parse(value) else { return false };
    let prev = VRAM_MODE.swap(mode as u8, Relaxed);
    if prev != mode as u8 {
        tracing::info!("PC renderer: VRAM control mode -> {}", mode.label());
    }
    true
}

pub fn vram_mode_label() -> &'static str {
    vram_mode().label()
}

/// Resolve `mode` against `card_bytes`; never returns `VramMode::Auto`.
pub fn effective_vram_mode_for(mode: VramMode, card_bytes: u64) -> VramMode {
    match mode {
        VramMode::Auto => {
            if card_bytes > 0 && card_bytes < (7 << 30) {
                VramMode::Tight
            } else if card_bytes > 0 && card_bytes <= (10 << 30) {
                VramMode::Balanced
            } else {
                VramMode::Relaxed
            }
        }
        other => other,
    }
}

/// Effective VRAM control mode for the active GPU; never returns `VramMode::Auto`.
pub fn effective_vram_mode() -> VramMode {
    effective_vram_mode_for(vram_mode(), super::card_memory())
}

pub(super) fn stale_policy_for(mode: VramMode) -> StalePolicy {
    match mode {
        VramMode::Tight => StalePolicy {
            left_trigger: 1024 << 20,
            batch_bytes: 64 << 20,
            batch_count: 24,
            idle_frames: 1800,
            default_keeps_small: true,
        },
        VramMode::Balanced => StalePolicy {
            left_trigger: 512 << 20,
            batch_bytes: 48 << 20,
            batch_count: 20,
            idle_frames: 2700,
            default_keeps_small: false,
        },
        VramMode::Relaxed | VramMode::Auto => StalePolicy {
            left_trigger: 256 << 20,
            batch_bytes: 32 << 20,
            batch_count: 16,
            idle_frames: 3600,
            default_keeps_small: false,
        },
    }
}

pub(super) fn stale_policy() -> StalePolicy {
    stale_policy_for(effective_vram_mode())
}

pub(super) fn space_policy_for(mode: VramMode) -> SpacePolicy {
    match mode {
        VramMode::Tight => SpacePolicy {
            spare_bytes: 8 << 20,
            low_bytes: 8 << 20,
            kept_frames: 120,
            skip_prealloc_when_short: true,
            compact_enabled: true,
            compact_every_frames: 30,
            compact_max_used_tiles: 6,
            compact_max_heaps_per_pass: 4,
            compact_max_tiles_per_pass: 24,
            compact_quiescent_frames: 60,
        },
        VramMode::Balanced => SpacePolicy {
            spare_bytes: 24 << 20,
            low_bytes: 16 << 20,
            kept_frames: 210,
            skip_prealloc_when_short: true,
            compact_enabled: true,
            compact_every_frames: 60,
            compact_max_used_tiles: 4,
            compact_max_heaps_per_pass: 2,
            compact_max_tiles_per_pass: 12,
            compact_quiescent_frames: 90,
        },
        VramMode::Relaxed | VramMode::Auto => SpacePolicy {
            spare_bytes: 48 << 20,
            low_bytes: 32 << 20,
            kept_frames: 300,
            skip_prealloc_when_short: false,
            compact_enabled: false,
            compact_every_frames: 0,
            compact_max_used_tiles: 0,
            compact_max_heaps_per_pass: 0,
            compact_max_tiles_per_pass: 0,
            compact_quiescent_frames: 0,
        },
    }
}

pub(super) fn space_policy() -> SpacePolicy {
    space_policy_for(effective_vram_mode())
}

pub(super) fn bench_policy_for(mode: VramMode) -> BenchPolicy {
    match mode {
        VramMode::Tight => BenchPolicy { initial_bytes: 8 << 20, idle_frames: 300 },
        VramMode::Balanced => BenchPolicy { initial_bytes: 16 << 20, idle_frames: 600 },
        VramMode::Relaxed | VramMode::Auto => BenchPolicy { initial_bytes: 32 << 20, idle_frames: 0 },
    }
}

pub(super) fn bench_policy() -> BenchPolicy {
    bench_policy_for(effective_vram_mode())
}

pub(super) fn empty_heap_kept_for(mode: VramMode) -> Duration {
    match mode {
        VramMode::Tight => Duration::from_secs(2),
        VramMode::Balanced => Duration::from_secs(3),
        VramMode::Relaxed | VramMode::Auto => Duration::from_secs(5),
    }
}

pub(super) fn empty_heap_kept() -> Duration {
    empty_heap_kept_for(effective_vram_mode())
}

pub(super) fn short_threshold_for(mode: VramMode) -> u64 {
    match mode {
        VramMode::Tight => 1024 << 20,
        VramMode::Balanced | VramMode::Relaxed | VramMode::Auto => SHORT,
    }
}

pub(super) fn short_threshold() -> u64 {
    short_threshold_for(effective_vram_mode())
}

/// Bytes the player lets the game have (0: what Windows gives).
static MOST: AtomicU64 = AtomicU64::new(0);
static BESIDE: AtomicBool = AtomicBool::new(false);
/// The card's memory is short when less than this is free of what Windows gives us (base for `DARNER_CARD_RESERVE_MB`).
pub(super) const SHORT: u64 = 768 << 20;
/// The most `DARNER_CARD_RESERVE_MB` may ask for in place of it, in MiB.
const RESERVE_MOST: u64 = 4096;
/// So much of the PC's memory, and of what Windows can promise of it, is left to others.
const OTHERS: u64 = 2 << 30;
/// On laptops with `<= 18 GiB` total RAM under `Tight`/`Balanced`, reserve `1 GiB` so idle-RT offloads aren't blocked.
const LAPTOP_RAM: u64 = 18 << 30;
const LAPTOP_OTHERS: u64 = 1 << 30;

/// The game is to stay under so many MiB of the card's memory; none: under what Windows gives it. Counts at once.
pub(crate) fn set_most(mib: Option<u64>) {
    let bytes = mib.unwrap_or(0) << 20;
    if MOST.swap(bytes, Relaxed) != bytes {
        tracing::info!("PC renderer: the card's memory: {}", mib.map_or("as much as Windows gives".into(), |mib| format!("{mib} MiB at the most")));
    }
}

/// Textures of the files go into ordinary memory when the card's comes near its limit. Counts at once.
pub(crate) fn set_beside(on: bool) {
    if BESIDE.swap(on, Relaxed) != on {
        tracing::info!("PC renderer: textures go beside the card when its memory comes near the limit: {}", if on { "yes" } else { "no" });
    }
}

pub(crate) fn beside() -> bool {
    BESIDE.load(Relaxed)
}

/// Of so many bytes that there are, those the game may have.
pub(crate) fn of(bytes: u64) -> u64 {
    match MOST.load(Relaxed) {
        0 => bytes,
        most => bytes.min(most),
    }
}

/// Of so many bytes that Windows gives, those that whoever keeps some of the card free counts on. With `DARNER_CARD_RESERVE_MB` it is less: the card is
/// short sooner by that ([`SHORT`]), and textures nobody shows leave as much more (`files.rs`). (What Windows gives is no promise. Close to it Windows
/// first puts away memory of ours or of other programs, and whoever makes a heap waits for that, up to 126 ms.)
pub(super) fn room(bytes: u64) -> u64 {
    of(bytes.saturating_sub(more()))
}

/// What `DARNER_CARD_RESERVE_MB` asks for beyond [`SHORT`].
pub(super) fn more() -> u64 {
    static MORE: OnceLock<u64> = OnceLock::new();
    *MORE.get_or_init(|| {
        let Some(said) = jinx_native_core::switch::env_var("DARNER_CARD_RESERVE_MB").ok().filter(|said| !said.trim().is_empty()) else { return 0 };
        beyond(&said).unwrap_or_else(|| {
            tracing::warn!("DARNER_CARD_RESERVE_MB={said}: it has to be a number from {} to {RESERVE_MOST}; it stays at {0}", SHORT >> 20);
            0
        })
    })
}

/// How much more than [`SHORT`] so many MiB are; none: that is no number we take.
fn beyond(said: &str) -> Option<u64> {
    let mib = said.trim().parse::<u64>().ok()?;
    (SHORT >> 20..=RESERVE_MOST).contains(&mib).then(|| (mib << 20) - SHORT)
}

/// What is left until textures go beside the card (below nought: what is over), with `used` bytes of a limit of `room` under `mode`.
pub(super) fn left_for(mode: VramMode, [used, room]: [u64; 2]) -> i64 {
    let reserve = match mode {
        VramMode::Tight => (room / 6).max(896 << 20),
        VramMode::Balanced => (room / 8).max(640 << 20),
        VramMode::Relaxed | VramMode::Auto => (room / 10).max(512 << 20),
    };
    let line = room.saturating_sub(reserve);
    line as i64 - used as i64
}

/// What is left until textures go beside the card (below nought: what is over), with `used` bytes of a limit of `room`.
pub(super) fn left([used, room]: [u64; 2]) -> i64 {
    left_for(effective_vram_mode(), [used, room])
}

/// Memory of the PC's own that only the card uses.
pub(super) fn ordinary() -> D3D12_HEAP_PROPERTIES {
    D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_CUSTOM,
        CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE,
        MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
        ..Default::default()
    }
}

/// OS memory reserve for off-card allocations: `1 GiB` on `<= 18 GiB` laptops under `Tight`/`Balanced`, else `2 GiB`.
fn ordinary_reserve_for(mode: VramMode, total_phys: u64) -> u64 {
    match mode {
        VramMode::Tight | VramMode::Balanced if total_phys <= LAPTOP_RAM => LAPTOP_OTHERS,
        _ => OTHERS,
    }
}

/// Whether the PC has so many bytes of its memory for the card, with enough left for everybody else.
pub(super) fn ordinary_has(bytes: u64) -> bool {
    // SAFETY: a plain question with a structure that says how large it is.
    let said = unsafe {
        let mut all: MEMORYSTATUSEX = std::mem::zeroed();
        all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        (GlobalMemoryStatusEx(&mut all) != 0).then_some(all)
    };
    let reserve = said.map_or(OTHERS, |all| ordinary_reserve_for(effective_vram_mode(), all.ullTotalPhys));
    said.is_some_and(|all| all.ullAvailPhys.min(all.ullAvailPageFile) >= bytes + reserve)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_may_stay_free_and_never_less() {
        assert_eq!(["768", " 1600 ", "4096"].map(beyond), [Some(0), Some(832 << 20), Some(3328 << 20)]);
        assert_eq!(["767", "4097", "0", "-1", "", "1.5", "1600 MB"].map(beyond), [None; 7]);
        // (Tests run without the variable.)
        assert_eq!(room(10 << 30), of(10 << 30));
    }

    #[test]
    fn a_tenth_stays_free_and_half_a_gigabyte_at_the_least() {
        const GIB: u64 = 1 << 30;
        assert_eq!(left_for(VramMode::Relaxed, [4 * GIB, 10 * GIB]), 5 * GIB as i64);
        assert_eq!(left_for(VramMode::Relaxed, [4 * GIB, 4 * GIB]), -(512i64 << 20));
        assert_eq!(left_for(VramMode::Relaxed, [GIB, 0]), -(GIB as i64));
        // With no card initialized in unit tests, effective_vram_mode() is Relaxed.
        assert_eq!(left([4 * GIB, 10 * GIB]), 5 * GIB as i64);
    }

    #[test]
    fn tight_cards_keep_a_sixth_or_896_mib_free() {
        let room = 5_848 << 20;
        let expected_reserve = (room / 6).max(896 << 20);
        assert_eq!(left_for(VramMode::Tight, [4_500 << 20, room]), (room - expected_reserve) as i64 - (4_500i64 << 20));
        assert!(left_for(VramMode::Tight, [4_900 << 20, room]) < 0, "steps down before hitting 5,848 MiB");
        assert!(left_for(VramMode::Tight, [4_800 << 20, room]) > 0);
        // Balanced keeps a eighth or 640 MiB.
        assert_eq!(left_for(VramMode::Balanced, [4 << 30, 4 << 30]), -(640i64 << 20));
        assert_eq!(left_for(VramMode::Balanced, [7 << 30, 8 << 30]), 0);
    }

    #[test]
    fn vram_mode_parsing_and_effective_resolution() {
        assert_eq!(VramMode::parse("auto"), Some(VramMode::Auto));
        assert_eq!(VramMode::parse(" BALANCED "), Some(VramMode::Balanced));
        assert_eq!(VramMode::parse("Tight"), Some(VramMode::Tight));
        assert_eq!(VramMode::parse("RELAXED"), Some(VramMode::Relaxed));
        assert_eq!(VramMode::parse("unknown"), None);

        assert_eq!(effective_vram_mode_for(VramMode::Auto, 0), VramMode::Relaxed);
        assert_eq!(effective_vram_mode_for(VramMode::Auto, 5_848 << 20), VramMode::Tight);
        assert_eq!(effective_vram_mode_for(VramMode::Auto, 7 << 30), VramMode::Balanced);
        assert_eq!(effective_vram_mode_for(VramMode::Auto, 10 << 30), VramMode::Balanced);
        assert_eq!(effective_vram_mode_for(VramMode::Auto, 12 << 30), VramMode::Relaxed);
        assert_eq!(effective_vram_mode_for(VramMode::Tight, 24 << 30), VramMode::Tight);
        assert_eq!(effective_vram_mode_for(VramMode::Relaxed, 4 << 30), VramMode::Relaxed);
    }

    #[test]
    fn policies_match_vram_mode_table() {
        let tight_stale = stale_policy_for(VramMode::Tight);
        assert_eq!((tight_stale.left_trigger, tight_stale.batch_bytes, tight_stale.batch_count, tight_stale.idle_frames, tight_stale.default_keeps_small), (1024 << 20, 64 << 20, 24, 1800, true));
        let rel_stale = stale_policy_for(VramMode::Relaxed);
        assert_eq!((rel_stale.left_trigger, rel_stale.batch_bytes, rel_stale.batch_count, rel_stale.idle_frames, rel_stale.default_keeps_small), (256 << 20, 32 << 20, 16, 3600, false));

        let tight_space = space_policy_for(VramMode::Tight);
        assert!(tight_space.skip_prealloc_when_short && tight_space.compact_enabled);
        assert_eq!((tight_space.spare_bytes, tight_space.low_bytes, tight_space.kept_frames, tight_space.compact_every_frames, tight_space.compact_max_used_tiles, tight_space.compact_max_heaps_per_pass, tight_space.compact_max_tiles_per_pass, tight_space.compact_quiescent_frames), (8 << 20, 8 << 20, 120, 30, 6, 4, 24, 60));
        let rel_space = space_policy_for(VramMode::Relaxed);
        assert!(!rel_space.skip_prealloc_when_short && !rel_space.compact_enabled);
        assert_eq!((rel_space.spare_bytes, rel_space.low_bytes, rel_space.kept_frames), (48 << 20, 32 << 20, 300));

        assert_eq!((bench_policy_for(VramMode::Tight).initial_bytes, bench_policy_for(VramMode::Tight).idle_frames), (8 << 20, 300));
        assert_eq!((bench_policy_for(VramMode::Balanced).initial_bytes, bench_policy_for(VramMode::Balanced).idle_frames), (16 << 20, 600));
        assert_eq!((bench_policy_for(VramMode::Relaxed).initial_bytes, bench_policy_for(VramMode::Relaxed).idle_frames), (32 << 20, 0));

        assert_eq!(empty_heap_kept_for(VramMode::Tight), Duration::from_secs(2));
        assert_eq!(empty_heap_kept_for(VramMode::Balanced), Duration::from_secs(3));
        assert_eq!(empty_heap_kept_for(VramMode::Relaxed), Duration::from_secs(5));
        assert_eq!(short_threshold_for(VramMode::Tight), 1024 << 20);
        assert_eq!(short_threshold_for(VramMode::Balanced), 768 << 20);
        assert_eq!(short_threshold_for(VramMode::Relaxed), 768 << 20);

        assert_eq!(ordinary_reserve_for(VramMode::Tight, 16 << 30), 1 << 30);
        assert_eq!(ordinary_reserve_for(VramMode::Balanced, 16 << 30), 1 << 30);
        assert_eq!(ordinary_reserve_for(VramMode::Tight, 32 << 30), 2 << 30);
        assert_eq!(ordinary_reserve_for(VramMode::Relaxed, 16 << 30), 2 << 30);
    }
}
