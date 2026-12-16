//! Rules for single programs, keyed by hash: what the general forms cannot give a program, and
//! what in its console code justifies the exception. The title is never updated, so a program's
//! code never changes and a rule here is for good. A rule belongs here when only that program
//! needs it; what many programs need is a rule of the translation itself.
//!
//! Three kinds of rule, each with the key available where it is consulted:
//!
//! - Replaced code ([`CODE`]): a stretch of the program's GFX10 code is swapped for other
//!   GFX10 code before the program is decoded (a program may have several such stretches),
//!   on a host of 32-lane waves or on every host as the rule says ([`replace_code`],
//!   consulted from [`crate::native::NativeProgram::patched_code`], which every translation
//!   path builds its IR from). What follows – IR, structurisation, lowering – then treats the
//!   program like any other. The key is the length and FNV-1a of the code, the only bytes
//!   that path holds. Code replaced to keep more in LDS than the title's build of the program
//!   allocates gets its LDS by the same key ([`LDS_BYTES`]).
//! - Lowering rules ([`Rules`], [`TABLE`]): what the lowering does differently for the
//!   program ([`rules`], entered in `emit` for every form tried). The key is the first 8
//!   bytes of the BLAKE3 hash of the container's `DXIL` part (the console code and its stage
//!   data): the 16 hex digits whose first 8 the `translate` tool prints as `~code` beside a
//!   container's `#hash`.
//!
//! - Rules by the program's own hash ([`Rule`], [`WHOLE`], [`IDLE_LDS_READS`], and the
//!   lowering lists [`ALIKE`], [`HALF_WAVE_LDS`], [`BATCHED_LANE_READS`], [`COUNTED_VIEWS`],
//!   [`CHOSEN_SAMPLERS`], [`OWN_BARRIERS`], [`ORDERED_VIEWS`], [`EXCHANGED_ADDS`],
//!   [`STRIPPED_GONE`]): a
//!   form chosen for the program in `emit`, or a lowering detail ([`rule`], [`idle_lds_reads`],
//!   [`lowering`], [`stripped_gone`]: the lists' analyses are general, the lists say for which
//!   programs they are on). The key is the hash a program is known by ([`hash`]): the first 16 hex digits of the BLAKE3 of
//!   its container, which the saved shaders, the logs and the crash reports name it with.
//!
//! Containers that differ only around the code share either of the first two keys, so such a
//! rule holds for each of them; a rule of the third kind is for the one container.

pub(crate) mod tune_table;

use crate::dxbc::{Container, FourCC};
use crate::ir::Reg;

/// A stretch of one program's code replaced by other code.
pub(crate) struct Code {
    /// The key: the length in bytes and the FNV-1a (64-bit) of the program's GFX10 code as
    /// stored, which is what is replaced. (Containers that differ only around the code share a
    /// rule.)
    pub len: usize,
    pub fnv: u64,
    /// The bytes replaced, `from..to`: `words`, then `s_nop` up to `to`.
    pub from: usize,
    pub to: usize,
    pub words: &'static [u32],
    /// Whether the rule holds on every host, or only on one of 32-lane waves (code that has
    /// no form there; a host with the console's waves runs the title's code as it is).
    pub every_host: bool,
}

/// The table.
pub(crate) const CODE: &[Code] = include!("by_hash/code.rs");

/// The replacement of CS_DefragHeap_ComputeRelocations' scan (0xcc..0x5dc), for the two builds
/// of the program in [`CODE`]: see the comment of the first.
const DEFRAG_SCAN: &[u32] = include!("by_hash/defrag_scan.rs");

const S_NOP: u32 = 0xBF80_0000;

/// The rules of [`CODE`] for a program's GFX10 code as stored, on this host, in the table's
/// order: a program may have several, each a stretch of its own.
fn code_rules(code: &[u8]) -> impl Iterator<Item = &'static Code> {
    let (len, fnv) = (code.len(), code_key(code));
    CODE.iter()
        .filter(|r| r.every_host || super::host_uses_wave32())
        .filter(move |r| r.len == len && r.fnv == fnv)
}

/// `code` (a program's GFX10 code as stored) with what [`CODE`] replaces in that program on
/// this host.
pub(crate) fn replace_code(code: &mut [u8]) {
    let rules: Vec<&Code> = code_rules(code).collect();
    for rule in rules {
        let words = rule.words.iter().copied().chain(std::iter::repeat(S_NOP));
        for (at, word) in (rule.from..rule.to).step_by(4).zip(words) {
            code[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// The FNV-1a (64-bit) of a program's code as stored: with the code's length, the key of a
/// [`Code`] rule.
pub fn code_key(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Compute programs that get more LDS than their header allocates
/// (`native::ComputeIo::lds_bytes`): (the length and the FNV-1a of the program's code as
/// stored, the bytes of thread-group shared memory the program has on the host). For code that
/// [`CODE`] changes, on every host, to keep more in LDS than the title's build of the program
/// does, and keyed as those rules are so that the two cannot part: the lowering takes an LDS
/// address to be inside the program's LDS (the shortcut at `lower`'s `ds_*` instructions). What
/// each program keeps there: with the entries.
const LDS_BYTES: &[(usize, u64, u32)] = include!("by_hash/lds_bytes.rs");

/// [`LDS_BYTES`]' entry for a program's code as stored.
fn lds_rule(code: &[u8]) -> Option<u32> {
    let len = code.len();
    if !LDS_BYTES.iter().any(|e| e.0 == len) {
        return None;
    }
    lds_rule_for_key(len, code_key(code))
}

/// [`lds_rule`] of a program whose code has `len` bytes and [`code_key`] `fnv`.
fn lds_rule_for_key(len: usize, fnv: u64) -> Option<u32> {
    LDS_BYTES.iter().find(|e| e.0 == len && e.1 == fnv).map(|e| e.2)
}

/// The LDS of a compute program, in bytes: [`LDS_BYTES`]' for its code (as stored), or what
/// its header allocates.
pub(super) fn lds_bytes(code: &[u8], cs: &crate::native::ComputeIo) -> u32 {
    lds_rule(code).unwrap_or_else(|| cs.lds_bytes())
}

/// What is overridden for one program. The default overrides nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Rules {
    /// `ds_swizzle_b32` gives 0 for a source lane outside EXEC, as the ISA has it (the
    /// instruction reads `thread_valid[j] ? data[j] : 0`), where every lane of the wave walks
    /// the code and EXEC is each lane's guard. Without the rule a swizzle reads whatever the
    /// source lane's register holds.
    pub swizzle_exec: bool,
    /// Registers whose values coming into a join over one of its edges the console never
    /// reads ([`Unread`]): the lowering takes those edges for dead (`Lower::live_edges`), so a
    /// value without a host form there stops nothing. The entry's comment says why no lane
    /// that comes that way reads them.
    pub unread: &'static [Unread],
}

/// Registers no lane carries to a read over one edge into a join: the join's and the
/// predecessor's block, each by the offset of its first instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unread {
    pub join: usize,
    pub from: usize,
    pub regs: &'static [Reg],
}

/// (code hash, the saved container and the program's name, what is overridden).
const TABLE: &[(u64, &str, Rules)] = include!("by_hash/rules.rs");

/// The key of the program in `c`: see the module notes. None without a `DXIL` part.
fn key(c: &Container) -> Option<u64> {
    let code = c.part(FourCC::DXIL)?.data;
    let hash = blake3::hash(code);
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    Some(u64::from_be_bytes(first))
}

/// The rules of the program in `c`.
pub(super) fn rules(c: &Container) -> Rules {
    let Some(key) = key(c) else {
        return Rules::default();
    };
    let Some(row) = TABLE.iter().find(|row| row.0 == key) else {
        return Rules::default();
    };
    row.2
}

thread_local! {
    /// The rules of the program being emitted on this thread ([`enter`]).
    static CURRENT: std::cell::Cell<Rules> =
        const { std::cell::Cell::new(Rules { swizzle_exec: false, unread: &[] }) };
}

/// Restores the rules that held before [`enter`] when dropped.
pub(super) struct Entered(Rules);

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// Makes `rules` the current ones on this thread until the result is dropped: the lowering
/// reads them ([`current`]) for every form of the program it tries.
pub(super) fn enter(rules: Rules) -> Entered {
    Entered(CURRENT.replace(rules))
}

/// The rules of the program being emitted on this thread; none outside [`enter`].
pub(super) fn current() -> Rules {
    CURRENT.get()
}

thread_local! {
    /// The hash of the program being emitted on this thread ([`enter_hash`]).
    static HASH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Restores the hash that held before [`enter_hash`] when dropped.
pub(super) struct EnteredHash(u64);

impl Drop for EnteredHash {
    fn drop(&mut self) {
        HASH.set(self.0);
    }
}

/// Makes `hash` ([`hash`]) the current program's on this thread until the result is dropped.
pub(super) fn enter_hash(hash: u64) -> EnteredHash {
    EnteredHash(HASH.replace(hash))
}

/// The hash of the program being emitted on this thread; 0 outside [`enter_hash`].
pub(super) fn current_hash() -> u64 {
    HASH.get()
}

/// What is done differently for a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: the program as it is, with the per-lane branches around its cross-lane
    /// code taken by the whole console wave (`widen` in the parent module) and the two host
    /// waves exchanging through group memory – before the forms that leave skips out and
    /// before any approximate form. For a program whose wave is its unit of work (a tile, a probe):
    /// each half-wave on its own would compute half-tile results.
    WaveWide,
    /// A console wave64 compute program on a host of 32-lane waves: before any other form
    /// for such a host, the program as the console runs it with every thread carrying two
    /// console lanes (`lane_pairs` in the parent module). A host wave then is a whole console
    /// wave and gives the wave-wide values itself: no group barrier, no group memory but the
    /// dword the host waves count themselves with. The entry's comment names the wave-wide
    /// values and why each half-wave's own would be wrong.
    LanePairs,
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: before any approximate form, the program as the console runs it. The
    /// per-lane branches around its wave-wide values are taken by the whole console wave
    /// (`widen` in the parent module, on the program with every skip left in), and the two
    /// host waves exchange those values through group memory. The entry's comment names the
    /// wave-wide values and why each half-wave's own would be wrong.
    ///
    /// Unlike [`Rule::WaveWide`] it is tried after the exact forms, with the resources
    /// (waterfall proofs) tracked on the per-lane form of the program and with the lowering's
    /// rules for console branches (`lower::with_console_branches`: lane loops kept whole in
    /// their regions, values made of scalars read without an exchange).
    ConsoleBranches,
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: the program as it is, with the per-lane branches around its cross-lane
    /// code taken by the whole console wave (`widen` in the parent module) and the two host
    /// waves exchanging through group memory – before the forms that leave skips out and
    /// before any approximate form – and its first-lane reads of values made of scalars alone
    /// given as what each thread's scalars make (`lower::with_made`, `made`), with no
    /// exchange. For a program whose wave is its unit of work: each half-wave on its own would
    /// compute half-wave results.
    ///
    /// Not `emit`'s own wave-wide form, which starts from the program with its skips left
    /// out: there a wave with no lane in EXEC walks into loops the console never enters with
    /// EXEC empty, and a loop left by a VCC test (`s_cbranch_vccz` back while no lane's compare
    /// holds) never ends, since no lane's compare can hold. It runs to the iteration limit
    /// with every group barrier inside it, which is what stood on the card in four runs
    /// (`ptfx_CS_lightAtlas_Sprite`, 0x3898..0x612c, entered with the skip at 0x377c gone).
    WaveWideMade,
    /// A console wave64 compute program on a host of 32-lane waves whose only wave-wide values
    /// are the allocation idiom's (`lower::wave_local` proves it, or the rule does nothing):
    /// before any other form, each host wave as a wave of its own (`lower::with_local_waves`).
    /// Each host wave counts its own lanes and reserves its own slots with its own atomic add:
    /// no group barrier and no group memory but the dword the host waves count themselves with.
    /// For a program whose first form translates, with the two host waves exchanging lane masks
    /// and the reservation's base through group memory, and loses one host wave's slots on a
    /// host: the entry's comment says what was seen.
    LocalWaves,
}

const WHOLE: &[(u64, Rule)] = include!("by_hash/whole.rs");

/// Programs whose LDS reads stay inside the group's memory in the lanes outside EXEC
/// (`lower::with_idle_lds_reads`). Each of them runs on a host of 32-lane waves in a form that
/// leaves skips or early-outs out, so that every lane walks to the group barriers its LDS
/// accesses need; the lanes the console keeps out of a region then stand at its `ds_read`s
/// with whatever their address registers last held (the places of each program with its
/// entries).
// The same holds for every program that reads LDS under a guard; the rule is by hash only so
// that the other programs' translations stay as they are.
const IDLE_LDS_READS: &[u64] = include!("by_hash/idle_lds_reads.rs");

/// Whether the program in `c` is one of [`IDLE_LDS_READS`].
pub(super) fn idle_lds_reads(c: &Container) -> bool {
    idle_lds_reads_of(hash(c))
}

/// Opaque RT reflection denoiser shaders (`LARP_RR_RT_BLEND`, rickestrickster/larp v1.3.0-rr-release).
pub const RT_OPAQUE_TEMPORAL_RESOLVE: u64 = 0x7188_3e40_620a_567a;
pub const RT_OPAQUE_SPATIAL_FILTER_STD: u64 = 0x6338_1c32_50b2_87fa;
pub const RT_OPAQUE_SPATIAL_FILTER: u64 = 0xff6f_df23_ce0b_9048;

/// Parses `LARP_RR_RT_BLEND`:
/// - `"0"` / `"raw"` / `"bypass"` -> `Some(0.0)` (1-frame raw temporal resolve + spatial filter bypass)
/// - numeric `0.0..0.999` (e.g. `"0.5"`, `"0.75"`) -> `Some(cap)` (caps temporal history weight)
/// - unset / `"1"` / `"off"` -> `None` (keeps game's denoiser untouched)
pub fn parse_rr_rt_blend(value: Option<&str>) -> Option<f32> {
    let raw = value?.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("off") {
        return None;
    }
    if raw.eq_ignore_ascii_case("raw") || raw.eq_ignore_ascii_case("bypass") {
        return Some(0.0);
    }
    raw.parse::<f32>()
        .ok()
        .filter(|c| c.is_finite() && *c < 0.999)
        .map(|c| c.clamp(0.0, 0.99))
}

struct RrShaderGate(std::sync::OnceLock<bool>);

impl RrShaderGate {
    const fn new() -> Self {
        Self(std::sync::OnceLock::new())
    }

    fn latch(&self, active: bool) -> bool {
        *self.0.get_or_init(|| active)
    }

    fn get(&self) -> bool {
        self.0.get().copied().unwrap_or(false)
    }
}

static RR_SHADER_GATE: RrShaderGate = RrShaderGate::new();

pub fn latch_rr_shader_gate(active: bool) -> bool {
    RR_SHADER_GATE.latch(active)
}

pub fn rr_shader_gate() -> bool {
    RR_SHADER_GATE.get()
}

fn rr_rt_blend_env() -> Option<f32> {
    static CAP: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    *CAP.get_or_init(|| parse_rr_rt_blend(std::env::var("LARP_RR_RT_BLEND").ok().as_deref()))
}

pub fn rr_rt_blend_for(env_cap: Option<f32>, rr_on: bool) -> Option<f32> {
    if rr_on { env_cap } else { None }
}

fn rr_rt_blend() -> Option<f32> {
    rr_rt_blend_for(rr_rt_blend_env(), rr_shader_gate())
}

pub(super) fn rt_temporal_blend_cap(c: &Container) -> Option<f32> {
    rt_temporal_blend_cap_of(hash(c))
}

fn rt_temporal_blend_cap_for(h: u64, cap: Option<f32>) -> Option<f32> {
    (h == RT_OPAQUE_TEMPORAL_RESOLVE).then_some(cap).flatten()
}

fn rt_temporal_blend_cap_of(h: u64) -> Option<f32> {
    rt_temporal_blend_cap_for(h, rr_rt_blend())
}

pub(super) fn rt_spatial_filter_bypass(c: &Container) -> bool {
    rt_spatial_filter_bypass_of(hash(c))
}

fn rt_spatial_filter_bypass_for(h: u64, cap: Option<f32>) -> bool {
    matches!(h, RT_OPAQUE_SPATIAL_FILTER_STD | RT_OPAQUE_SPATIAL_FILTER)
        && cap.is_some_and(|c| c <= 0.0)
}

fn rt_spatial_filter_bypass_of(h: u64) -> bool {
    rt_spatial_filter_bypass_for(h, rr_rt_blend())
}

/// Shader hashes that `shader-replace/` MUST skip for a given `LARP_RR_RT_BLEND` cap so the
/// IR-level denoiser bypass runs instead of any pre-baked non-bypassed replacement `.dxil`.
pub fn rr_rt_blend_excluded_hashes_for(cap: Option<f32>) -> &'static [&'static str] {
    match cap {
        Some(c) if c <= 0.0 => &[
            "71883e40620a567a",
            "63381c3250b287fa",
            "ff6fdf23ce0b9048",
        ],
        Some(_) => &["71883e40620a567a"],
        None => &[],
    }
}

/// Active `shader-replace/` exclusions for the current `LARP_RR_RT_BLEND` setting.
pub fn rr_rt_blend_excluded_hashes() -> &'static [&'static str] {
    rr_rt_blend_excluded_hashes_for(rr_rt_blend())
}

fn feed_rr_rt_blend(h: u64, cap: Option<f32>, f: &mut Feed) -> bool {
    let mut any = false;
    if h == RT_OPAQUE_TEMPORAL_RESOLVE
        && let Some(c) = cap
    {
        f.u64(0x5252_5f42_4c45_4e44);
        f.u32(c.to_bits());
        any = true;
    }
    if matches!(h, RT_OPAQUE_SPATIAL_FILTER_STD | RT_OPAQUE_SPATIAL_FILTER)
        && cap.is_some_and(|c| c <= 0.0)
    {
        f.u64(0x5252_5f53_5041_5449);
        any = true;
    }
    any
}

/// The programs whose legacy multiplies are translated soundly ([`super::with_sound_legacy_muls`]):
/// the ray traced reflection and lighting denoisers and the bloom and corona passes.
const SOUND_LEGACY_MULS: &[u64] = &[
    0x488b12f581b37bfc,
    0xdf5831eb7400953d,
    0x53f242cb822600f4,
    0xefb3e6d88a347c60,
    0xca51795af843817e,
    0x3e55d5ea47dbcfb1,
    0xc256ba4a5ae07ebe,
    0x58eaf4a171102e0a,
    0x773e5dd5d74eba77,
    0xe57ca0144ecd8f70,
    0xb8b848e6fed7f700,
    0xd101b70715dbf2ce,
    0xdce085c07b9414b6,
    0x2d16a9b30ad8b6bb,
    0xb92705a8d54e0bdc,
    0x349b369241a4a2c0,
    0x6fad2980c2774c90,
    0xff6fdf23ce0b9048,
    0x63381c3250b287fa,
    0x6547aeeef562cc81,
    0x34992f2b65a789a5,
    0x71883e40620a567a,
    0x9a33a94e28209a2f,
    0x81c535cf85fd9fd5,
    0x4031c6c05fa7ec48,
    0x1069ceb574bc92ca,
    0x441c0b3940ddfa2d,
    0x5964b734c70b91eb,
    0xac0a990d1e4100f9,
    0x16a299aaa23d8bfb,
    0x2f0101814913d7df,
    0x03546d9c50d82518,
    0x559fb027c6d5b1db,
    0x2c3592e9bbad543f,
    0x5053352ac4370ca1,
    0x2fc5d11ece80c884,
    0x8cb27ccf2d50c606,
    0x51b2cf55e244b3f5,
    0x24da8a76ee9d2bda,
    0xa1f08b8b7d514a39,
    0xaa234683ca380edb,
    // Additional bloom, spatial-filter and screen-probe passes with
    // loaded zero factors and potentially infinite HDR operands.
    0x93cbd0fbe56c13e3,
    0x78f54f95839e3adf,
    0x84cab312955c0693,
    0x0b922bb75dab88ed,
    0x17e736204a05a105,
    0x2da4beb386509b77,
    // Shadow-mask generation, shadow-mask denoising, and RT spatial/temporal
    // filter passes whose legacy zero products must stay guarded under FLM3.
    0x0a5ecfee6b79e13b, // CS_GenerateShadowMasks_HairOnly
    0x0ea6fac38d096770, // CS_DenoiseShadowMaskLDSPacked
    0x27eda70a9b51b1b7, // CS_Primary_SpatialFilter
    0x34fb51b8a0312e82, // CS_ScreenProbes_TemporalResolve_ReflectiveCaustics
    0x5cf00dc39042edaf, // CS_GenerateShadowMasks_Checkerboard_NoHair
    0xc89f7bd38af4f529, // CS_SceneColorTemporalResolveDualOutputDOFAware
    // Global illumination final gather passes.
    0x2dc364df5d3278b8, // FinalGather_0_1_1_0
    0x940c2635dc1312f4, // FinalGather_1_1_1_0
];

/// Whether the program in `c` is one of [`SOUND_LEGACY_MULS`].
pub(super) fn sound_legacy_muls(c: &Container) -> bool {
    sound_legacy_muls_of(hash(c))
}

fn sound_legacy_muls_of(h: u64) -> bool {
    SOUND_LEGACY_MULS.contains(&h)
}

fn feed_sound_legacy_muls(h: u64, f: &mut Feed) -> bool {
    let on = sound_legacy_muls_of(h);
    if on {
        f.u64(14);
    }
    on
}

fn idle_lds_reads_of(h: u64) -> bool {
    IDLE_LDS_READS.contains(&h)
}

const IDLE_RAW_LOADS: &[u64] = include!("by_hash/idle_raw_loads.rs");

pub(super) fn idle_raw_loads(c: &Container) -> bool {
    idle_raw_loads_of(hash(c))
}

fn idle_raw_loads_of(h: u64) -> bool {
    IDLE_RAW_LOADS.contains(&h)
}

/// Programs that are one console wave per group and keep wave-uniform data in VGPRs: the
/// lowering asks [`super::alike`] what every lane of the console wave holds alike and which
/// blocks the wave reaches together, instead of the plainer `lower::lane_uniform` and
/// `lower::all_lane_blocks`. A first-lane read of a value alike in every lane is then the
/// lane's own value (no exchange), and a branch on such values is one the wave takes
/// together (the two host waves can meet behind it).
const ALIKE: &[u64] = include!("by_hash/alike.rs");

/// Programs whose LDS is read and written in one lane-branch region that only lanes of one
/// half of the console wave enter (`lower::lds_meetings` with the lane's number): one host wave
/// holds all of them, and the halves meet before and after the region.
const HALF_WAVE_LDS: &[u64] = include!("by_hash/half_wave_lds.rs");

/// Programs whose lane reads (`v_readlane_b32` at a lane of the other host wave, in a block
/// every lane runs) that stand together in one block share their two group barriers, one LDS
/// dword each (`Lower::lane_reads`).
const BATCHED_LANE_READS: &[u64] = include!("by_hash/batched_lane_reads.rs");

/// Programs that load a 4-dword buffer view from their table only to read its record count
/// (dword 2) as a number, and use the view for nothing else (`Lower::descriptor_data`): the
/// count is the host view's size over the stride of the program's used-resource entry, as for
/// a view an instruction uses.
const COUNTED_VIEWS: &[u64] = include!("by_hash/counted_views.rs");

/// Programs whose immediate sampler is one of two constants by the branch the wave took
/// (`Lower::chosen_samplers`): each constant gets a static sampler of its own, the sample is made
/// with each at the same place and coordinates, and each channel is taken from the sample of the
/// edge the wave came into the join by. The host has no sampler handle that control flow picks
/// (neither a phi nor a select of handles), so the program does not translate otherwise. What
/// the console code does, and the places of each program: with the entries.
const CHOSEN_SAMPLERS: &[u64] = include!("by_hash/chosen_samplers.rs");

/// Programs of several console waves per group, on a host of 32-lane waves, whose LDS needs no
/// barrier beyond the console's own when each host wave runs as a wave of its own (local waves,
/// `lower::with_local_waves`): between two of the console's `s_barrier`s, every LDS dword that
/// one lane writes and another lane reads is touched only by atomics, or by one lane alone. The
/// two host waves of a console wave then keep every order the program relies on without the
/// group barriers a console wave split in two otherwise gets before its LDS accesses
/// (`lower::lds_meetings`), and the wave-wide values are the allocation idiom's, whose
/// reservation may be an atomic add on a counter in LDS (`lower::wave_local`), shared by the
/// whole group as a buffer counter is by every group. These programs' local waves reserve no
/// exchange dwords. (The host waves' own count, `wave_base`, keeps its barrier in the prologue.)
///
/// The number is the LDS the program's own arrays take, in dwords (the console allocates in
/// 512-byte steps): the dword the host waves count themselves with (`wave_base`) goes after it,
/// inside the 32 KiB a host group may have. Every form of the program gets its LDS cut to that
/// number, so the program must not reach past it: say in the entry what bounds its addresses.
const OWN_BARRIERS: &[(u64, u32)] = include!("by_hash/own_barriers.rs");

/// Pixel programs whose unordered views are all rasterizer ordered on the console (its
/// primitive-ordered section, which waits for the earlier overlapping waves before it reads
/// and writes them): every UAV handle of the program is declared rasterizer ordered
/// (`Shader::heap_handle`). What in the console code shows which views the section orders:
/// with the entries.
const ORDERED_VIEWS: &[u64] = include!("by_hash/ordered_views.rs");

/// Compute programs whose LDS atomic adds (`ds_add_u32`, `ds_add_rtn_u32`) are emitted as a
/// compare-exchange loop on the dword (`lower::Lower::lds_exchanged_add`) instead of an
/// `atomicrmw add`: the same value stored, the same old value returned, for a host driver that
/// refuses the pipeline of the program with the atomic add. What the program adds and what
/// the driver refuses: with the entries.
const EXCHANGED_ADDS: &[u64] = include!("by_hash/exchanged_adds.rs");

/// Programs whose point samples through an immediate sampler that rounds (truncation bit clear)
/// move their coordinates up by 1/512 of a texel, half the 1/256 grid read back on PC RDNA2 (the
/// console's own is not measured), so the host reads the texel that grid rounds to at an edge
/// (`lower`, `point_rounds`). Each entry's comment says which samples read at texel edges and
/// what reading the texel before them breaks.
const ROUNDED_POINT_SAMPLES: &[u64] = include!("by_hash/rounded_point_samples.rs");

/// Programs whose scalar buffer reads (`s_buffer_load_dword*`) of a table's SRV at an offset
/// the code computes must stop at the title's view (`Lower::smem`): each such entry is taken
/// as a slot alone (`HostShader::slot_views`), so the host binds a raw view with the title's
/// bounds and D3D12 gives zero past it, as the console's range check does.
const BOUNDED_SCALAR_READS: &[u64] = include!("by_hash/bounded_scalar_reads.rs");

/// The lowering details switched on for one program. The default switches nothing on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Lowering {
    /// [`ALIKE`].
    pub alike: bool,
    /// [`HALF_WAVE_LDS`].
    pub halves: bool,
    /// [`BATCHED_LANE_READS`].
    pub batch: bool,
    /// [`COUNTED_VIEWS`].
    pub counted: bool,
    /// [`CHOSEN_SAMPLERS`].
    pub chosen_samplers: bool,
    /// [`OWN_BARRIERS`]: the dwords of LDS the program's own arrays take.
    pub own_barriers: Option<u32>,
    /// [`ORDERED_VIEWS`].
    pub ordered_views: bool,
    /// [`EXCHANGED_ADDS`].
    pub exchanged_adds: bool,
    /// [`ROUNDED_POINT_SAMPLES`].
    pub rounded_points: bool,
    /// [`BOUNDED_SCALAR_READS`].
    pub bounded_scalar_reads: bool,
    /// Table view containing a scalar unsigned UAV: user-data index and table dword.
    pub uint_buffer: Option<(u8, u32)>,
}

/// The lowering details of the program in `c`.
pub(super) fn lowering(c: &Container) -> Lowering {
    lowering_of(hash(c))
}

fn lowering_of(h: u64) -> Lowering {
    Lowering {
        alike: ALIKE.contains(&h),
        halves: HALF_WAVE_LDS.contains(&h),
        batch: BATCHED_LANE_READS.contains(&h),
        counted: COUNTED_VIEWS.contains(&h),
        chosen_samplers: CHOSEN_SAMPLERS.contains(&h),
        own_barriers: OWN_BARRIERS.iter().find(|e| e.0 == h).map(|e| e.1),
        ordered_views: ORDERED_VIEWS.contains(&h),
        exchanged_adds: EXCHANGED_ADDS.contains(&h),
        rounded_points: ROUNDED_POINT_SAMPLES.contains(&h),
        bounded_scalar_reads: BOUNDED_SCALAR_READS.contains(&h),
        // The shadow and raster classifiers access packed tile flags through R32_UINT.
        uint_buffer: matches!(h, 0x9991e29feaa26e3e | 0x67353810417f6c19 | 0x4e9b58cc637d9272)
            .then_some((4, 480)),
    }
}

thread_local! {
    /// The lowering details of the program being emitted on this thread ([`enter_lowering`]).
    static LOWERING: std::cell::Cell<Lowering> =
        const { std::cell::Cell::new(Lowering {
            alike: false,
            halves: false,
            batch: false,
            counted: false,
            chosen_samplers: false,
            own_barriers: None,
            ordered_views: false,
            exchanged_adds: false,
            rounded_points: false,
            bounded_scalar_reads: false,
            uint_buffer: None,
        }) };
}

/// Restores the details that held before [`enter_lowering`] when dropped.
pub(super) struct EnteredLowering(Lowering);

impl Drop for EnteredLowering {
    fn drop(&mut self) {
        LOWERING.set(self.0);
    }
}

/// Makes `l` the current details on this thread until the result is dropped: the lowering
/// reads them ([`current_lowering`]) for every form of the program it tries.
pub(super) fn enter_lowering(l: Lowering) -> EnteredLowering {
    EnteredLowering(LOWERING.replace(l))
}

/// The lowering details of the program being emitted on this thread; none outside
/// [`enter_lowering`].
pub(super) fn current_lowering() -> Lowering {
    LOWERING.get()
}

/// Programs whose stripped forms (`ir::without_early_outs`, `ir::without_skips`, alone or under
/// the wave-wide branches) keep each `s_cbranch_execz` they leave out as a mark, and keep a wave
/// that has no lane left there from what the console does not run behind it (`ir::gone_on`,
/// `lower::Lower::gone`): at an early-out it ends; behind a skip it loads and stores nothing and
/// leaves every loop at its next test. What in the console code asks for it: with the entries.
///
/// Keyed by hash so that no other program reaches the code: CS_ClusterLightsWorldSpace
/// (d3e5b737ea7cc150), whose APPROXIMATE local-waves form also leaves early-outs out, chose
/// another form with it and stays as it was.
pub(super) const STRIPPED_GONE: &[u64] = include!("by_hash/stripped_gone.rs");

/// Whether the program in `c` is one of [`STRIPPED_GONE`].
pub(super) fn stripped_gone(c: &Container) -> bool {
    stripped_gone_of(hash(c))
}

/// Programs of [`STRIPPED_GONE`] whose stripped forms can leave out the cautious half of the
/// stall guard (`ir::loops_open`) when opted in via `LARP_TILED_SHADOWS_OPEN=1`: all 10 tiled
/// shadow programs (including `CS_ShadowRenderTiledCascades`, larp-rt-ultra 2.0).
pub(super) const LOOPS_OPEN: &[u64] = &[
    0xd7db57731ada919b, // CS_ShadowRenderTiledCascadesAlphaPPPC
    0xb4b0427232707598, // CS_ShadowRenderTiledMiscHairPPPC
    0xabd7a22106898c66, // CS_ShadowRenderTiledMiscHairAlphaPPPC
    0xf133e35efed2a48a, // CS_ShadowRenderTiledCascadesAlphaCBPPPC
    0x20b78ee12ecdb57d, // CS_ShadowRenderTiledCascadesCBPPPC
    0xce79e9eba7ae0348, // CS_ShadowRenderTiledCascadesPPPC
    0xfa0bd10a35bfef3c, // CS_ShadowRenderTiledMiscAlphaPPPC
    0x922e1d0ee1e19a85, // CS_ShadowRenderTiledCascadesAlphaCB
    0xbe6ce5d849d51127, // CS_ShadowRenderTiledCascadesCB
    0x191ecaed66eea3b1, // CS_ShadowRenderTiledCascades (larp-rt-ultra 2.0)
];

/// The four tiled hair shadow programs (`LARP_HAIR_SHADOWS=stripped|guarded|pairs|larpcity`).
const HAIR_SHADOWS: &[u64] = &[
    0xb4b0427232707598, // CS_ShadowRenderTiledMiscHairPPPC
    0xabd7a22106898c66, // CS_ShadowRenderTiledMiscHairAlphaPPPC
    0x240cb516c1af0bc3, // CS_ShadowRenderTiledMiscHair
    0x1d44a723bdebbf27, // CS_ShadowRenderTiledMiscHairAlpha
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum HairShadows {
    /// Follow the default tiled-shadow policy (stripped or larpcity on NVIDIA Windows).
    Default,
    /// `stripped`: force stripped form (respecting `LARP_TILED_SHADOWS_OPEN`).
    Stripped,
    /// `guarded`: stripped with the full stall guard kept.
    Guarded,
    /// `pairs` / `larpcity`: two console lanes per host thread (whole console wave).
    Pairs,
}

fn hair_shadows() -> HairShadows {
    static MODE: std::sync::OnceLock<HairShadows> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| {
        match std::env::var("LARP_HAIR_SHADOWS")
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Ok("stripped") => HairShadows::Stripped,
            Ok("guarded") => HairShadows::Guarded,
            Ok("pairs" | "larpcity") => HairShadows::Pairs,
            _ => HairShadows::Default,
        }
    })
}

fn loops_open_asked() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_TILED_SHADOWS_OPEN").is_ok_and(|v| v.trim() == "1"))
}

pub(super) fn loops_open(c: &Container) -> bool {
    loops_open_of(hash(c))
}

fn loops_open_of(h: u64) -> bool {
    loops_open_asked()
        && !(matches!(hair_shadows(), HairShadows::Guarded | HairShadows::Pairs) && HAIR_SHADOWS.contains(&h))
        && LOOPS_OPEN.contains(&h)
}

fn stripped_gone_of(h: u64) -> bool {
    if HAIR_SHADOWS.contains(&h) {
        match hair_shadows() {
            HairShadows::Pairs => return false,
            HairShadows::Stripped | HairShadows::Guarded => return STRIPPED_GONE.contains(&h),
            HairShadows::Default => {}
        }
    }
    if tiled_shadow_larpcity() && TILED_SHADOW_LARPCITY.contains(&h) {
        return false;
    }
    STRIPPED_GONE.contains(&h)
}

/// The host is an NVIDIA card on Windows' own D3D12 (set when the host device is made, before any
/// program is translated): [`tiled_shadows_mode`]'s default.
static HOST_NVIDIA_WINDOWS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Called by the GPU layer when its device is made.
pub fn set_host_nvidia_windows(on: bool) {
    HOST_NVIDIA_WINDOWS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// `LARP_TILED_SHADOWS` (read once): unset or `default` takes `larpcity` on an NVIDIA card on
/// native Windows (clears 16x16 shadow stair-stepping on RTX 40/50 without affecting Wine/AMD),
/// `stripped` forces the stripped forms anywhere, and `larpcity` enables them anywhere.
fn tiled_shadows_mode() -> &'static str {
    static MODE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MODE.get_or_init(|| {
        let asked = std::env::var("LARP_TILED_SHADOWS")
            .map(|v| v.trim().to_ascii_lowercase())
            .unwrap_or_default();
        tiled_shadows_mode_for(
            asked,
            HOST_NVIDIA_WINDOWS.load(std::sync::atomic::Ordering::Relaxed),
        )
    })
}

fn tiled_shadows_mode_for(asked: String, nvidia_windows: bool) -> String {
    match asked.as_str() {
        "" | "default" if nvidia_windows => "larpcity".to_owned(),
        "" | "default" => String::new(),
        _ => asked,
    }
}

fn tiled_shadow_larpcity() -> bool {
    matches!(tiled_shadows_mode(), "larpcity" | "all" | "pairs")
}

/// Tiled shadow programs (no LDS, no `s_barrier`, no cross-lane value moves) whose stripped forms
/// leave 16x16 stair-step blocks on native Windows NVIDIA cards (RTX 40/50); running them as lane
/// pairs removes the blocks (`R16 b89833a` / LarpCity #2586).
const TILED_SHADOW_LARPCITY: &[u64] = &[
    0x65de113e23fa4fdd, // CS_ShadowRenderTiledMisc
    0x466ec41d3f9d24c0, // CS_ShadowRenderTiledMiscPPPC
    0x56f3bf2d9388e5a7, // CS_ShadowRenderTiledMiscCBPPPC
    0x31d703207b51549a, // CS_ShadowRenderTiledMiscAlpha
    0x240cb516c1af0bc3, // CS_ShadowRenderTiledMiscHair
    0x1d44a723bdebbf27, // CS_ShadowRenderTiledMiscHairAlpha
    0xb4b0427232707598, // CS_ShadowRenderTiledMiscHairPPPC
    0xabd7a22106898c66, // CS_ShadowRenderTiledMiscHairAlphaPPPC
    0xab5455fc6abb804f, // CS_ShadowRenderTiledCascadesAlpha
    0xd7db57731ada919b, // CS_ShadowRenderTiledCascadesAlphaPPPC
    0x804b342cb4b9d1e9, // CS_ShadowRenderTiledMiscCB
];

/// The hash `c` is known by, as a number (its 16 hex digits).
pub(super) fn hash(c: &Container) -> u64 {
    let h = blake3::hash(c.raw);
    u64::from_be_bytes(h.as_bytes()[..8].try_into().expect("8 bytes"))
}

/// The rule for the program in `c`, if it has one.
pub(super) fn rule(c: &Container) -> Option<Rule> {
    rule_of(hash(c))
}

fn rule_of(h: u64) -> Option<Rule> {
    if let Some(wm) = tune_table::tune_for(h).and_then(|tv| tv.wave_mode) {
        return wm.to_rule();
    }
    rule_for_host(h, nvidia_pairs(super::host_nvidia(), tiled_shadows_mode()))
}

fn nvidia_pairs(nvidia: bool, tiled_shadows: &str) -> bool {
    nvidia && tiled_shadows != "stripped"
}

const CASCADES_ALPHA_CB: u64 = 0x922e_1d0e_e1e1_9a85;

fn rule_for_host(h: u64, nvidia_pairs: bool) -> Option<Rule> {
    if h == CASCADES_ALPHA_CB && nvidia_pairs {
        return Some(Rule::LanePairs);
    }
    if HAIR_SHADOWS.contains(&h) {
        match hair_shadows() {
            HairShadows::Pairs => return Some(Rule::LanePairs),
            HairShadows::Stripped | HairShadows::Guarded => return WHOLE.iter().find(|e| e.0 == h).map(|e| e.1),
            HairShadows::Default => {}
        }
    }
    if tiled_shadow_larpcity() && TILED_SHADOW_LARPCITY.contains(&h) {
        return Some(Rule::LanePairs);
    }
    WHOLE.iter().find(|e| e.0 == h).map(|e| e.1)
}

/// [`rules_for`] of a program no table names.
pub const NO_RULES: [u8; 32] = [0; 32];

/// The rules by hash that apply to the program in `container`, as one digest of their values
/// (not of their source text, so that a comment or the order of a table's entries changes
/// nothing): what each lookup above gives for it, the same lookups [`super::translate`]
/// consults, and the [`super::sites`] entry ([`super::sites::feed`]), each in a canonical
/// encoding behind a tag of its own; [`NO_RULES`] when none applies. The shader cache keys
/// each translation on it (`larp-gpu` `shader_cache`), and the tables' data files
/// (`by_hash/`, `sites/`) are not among the translator's sources ([`crate::sources`]): an
/// entry edited, added or removed changes the key of the programs it applies to and of no
/// other. What an entry's fields mean is this file's and the lowering's code, which are.
pub fn rules_for(container: &[u8]) -> [u8; 32] {
    let Ok(c) = Container::parse(container) else {
        return NO_RULES;
    };
    let h = hash(&c);
    let mut f = Feed(blake3::Hasher::new());
    let mut any = false;
    // [`CODE`], by the code of the program `translate` builds from
    // (`NativeProgram::patched_code`), on this host
    let program = super::translated_program(&c).ok();
    for rule in program.iter().flat_map(|p| code_rules(&p.code)) {
        let Code { len, fnv, from, to, words, every_host } = rule;
        f.u64(1);
        f.usize(*len);
        f.u64(*fnv);
        f.usize(*from);
        f.usize(*to);
        f.list(words, |f, &w| f.u32(w));
        f.bool(*every_host);
        any = true;
    }
    // [`LDS_BYTES`], by the same code
    if let Some(bytes) = program.as_ref().and_then(|p| lds_rule(&p.code)) {
        f.u64(9);
        f.u32(bytes);
        any = true;
    }
    // [`TABLE`], by the code's key
    let r = rules(&c);
    if r != Rules::default() {
        let Rules { swizzle_exec, unread } = r;
        f.u64(2);
        f.bool(swizzle_exec);
        f.list(unread, |f, u| {
            let Unread { join, from, regs } = u;
            f.usize(*join);
            f.usize(*from);
            f.list(regs, |f, &r| f.reg(r));
        });
        any = true;
    }
    // [`WHOLE`]
    if let Some(rule) = rule_of(h) {
        f.u64(3);
        f.u64(match rule {
            Rule::WaveWide => 0,
            Rule::LanePairs => 1,
            Rule::ConsoleBranches => 2,
            Rule::WaveWideMade => 3,
            Rule::LocalWaves => 4,
        });
        any = true;
    }
    // the lowering lists
    let l = lowering_of(h);
    if l != Lowering::default() {
        let Lowering {
            alike,
            halves,
            batch,
            counted,
            chosen_samplers,
            own_barriers,
            ordered_views,
            exchanged_adds,
            rounded_points,
            bounded_scalar_reads,
            uint_buffer,
        } = l;
        f.u64(4);
        for on in [alike, halves, batch, counted, chosen_samplers] {
            f.bool(on);
        }
        match own_barriers {
            None => f.u64(0),
            Some(dwords) => {
                f.u64(1);
                f.u32(dwords);
            }
        }
        f.bool(ordered_views);
        f.bool(exchanged_adds);
        if let Some((user_data, dword)) = uint_buffer {
            f.u64(8);
            f.u64(u64::from(user_data));
            f.u32(dword);
        }
        // (fed only when on, so the keys of the programs listed before it stay as they were)
        if rounded_points {
            f.u64(9);
        }
        if bounded_scalar_reads {
            f.u64(10);
        }
        any = true;
    }
    if idle_lds_reads_of(h) {
        f.u64(5);
        any = true;
    }
    if idle_raw_loads_of(h) {
        f.u64(11);
        any = true;
    }
    if stripped_gone_of(h) {
        f.u64(6);
        any = true;
    }
    if loops_open_of(h) {
        f.u64(13);
        any = true;
    }
    any |= feed_sound_legacy_muls(h, &mut f);
    // (tag 7)
    any |= super::sites::feed(h, &mut f);
    if let Some(p) = program.as_ref() {
        any |= feed_translator_toggles(&c, p, &mut f);
    }
    // (tag 12: Cache: PARTIAL per-hash ShaderTuneVec)
    if let Some(tv) = tune_table::tune_for(h) {
        tv.feed(&mut f);
        any = true;
    }
    any |= feed_rr_rt_blend(h, rr_rt_blend(), &mut f);
    if any { *f.0.finalize().as_bytes() } else { NO_RULES }
}

fn sig_part_has_fp16(part: &[u8]) -> bool {
    let Ok(count) = crate::dxbc::u32_at(part, 0) else { return true };
    let Ok(base) = crate::dxbc::u32_at(part, 4) else { return true };
    for i in 0..count as usize {
        let Some(at) = (base as usize).checked_add(32 * i) else { return true };
        let (Ok(kind), Ok(raw)) = (
            crate::dxbc::u32_at(part, at + 12),
            crate::dxbc::u32_at(part, at + 16),
        ) else {
            return true;
        };
        if kind == 0 && matches!(raw, 4..=6) {
            return true;
        }
    }
    false
}

fn container_has_fp16_sig(c: &Container, stage: crate::HwStage) -> bool {
    let parts: &[crate::FourCC] = match stage {
        crate::HwStage::Ps => &[crate::FourCC::ISG1],
        crate::HwStage::Ms => &[crate::FourCC::OSG1, crate::FourCC::PSG1],
        _ => &[crate::FourCC::OSG1],
    };
    parts
        .iter()
        .any(|&fourcc| c.part(fourcc).is_some_and(|part| sig_part_has_fp16(part.data)))
}

fn code_uses_f16_ops(code: &[u8]) -> bool {
    let Ok(insts) = crate::gfx10::decode(code) else {
        return true;
    };
    insts.iter().any(|inst| {
        if inst.encoding == crate::gfx10::Encoding::Mimg
            && inst.words.get(1).is_some_and(|w1| (w1 >> 31) & 1 != 0)
        {
            return true;
        }
        inst.name().is_some_and(|name| {
            matches!(
                name,
                "v_fma_mix_f32"
                    | "v_fma_mixlo_f16"
                    | "v_fma_mixhi_f16"
                    | "v_cvt_pkrtz_f16_f32"
                    | "v_cvt_f16_f32"
                    | "v_cvt_f32_f16"
            ) || name.ends_with("_f16")
                || name.ends_with("_u16")
                || name.ends_with("_i16")
                || name.ends_with("_b16")
                || name.contains("_d16")
        })
    })
}

fn w6_mesh_f16_applies(c: &Container, p: &crate::NativeProgram) -> bool {
    p.stage == crate::HwStage::Ms
        || container_has_fp16_sig(c, p.stage)
        || code_uses_f16_ops(&p.patched_code())
}

fn w4_mesh_fp16_io_applies(c: &Container, p: &crate::NativeProgram) -> bool {
    p.stage != crate::HwStage::Cs && container_has_fp16_sig(c, p.stage)
}

fn w5_rayquery_dead_lds_applies(p: &crate::NativeProgram) -> bool {
    p.stage == crate::HwStage::Cs
        && matches!(p.io, crate::native::StageIo::Cs(cs) if cs.lds_bytes() > 0)
}

fn w5_e2_lds_preload_applies(p: &crate::NativeProgram) -> bool {
    p.stage == crate::HwStage::Cs
        && matches!(p.io, crate::native::StageIo::Cs(cs) if cs.threads.iter().product::<u32>() > 0)
}

fn feed_translator_toggles(c: &Container, p: &crate::NativeProgram, f: &mut Feed) -> bool {
    let mut any = false;
    if super::mesh_f16_intrinsic_sram_enabled() && w6_mesh_f16_applies(c, p) {
        f.u64(8);
        f.u64(1);
        any = true;
    }
    if super::rayquery_dead_lds_enabled() && w5_rayquery_dead_lds_applies(p) {
        f.u64(8);
        f.u64(2);
        any = true;
    }
    if super::w5_e2_lds_preload_enabled() && w5_e2_lds_preload_applies(p) {
        f.u64(8);
        f.u64(5);
        any = true;
    }
    if super::mesh_fp16_io_enabled() && w4_mesh_fp16_io_applies(c, p) {
        f.u64(8);
        f.u64(7);
        any = true;
    }
    if super::load_vectorize_align_enabled() {
        f.u64(8);
        f.u64(11);
        any = true;
    }
    let cs_only = super::uldc_cs_s3_only_enabled() || super::uldc_cs_s2_only_enabled();
    let flat_active = super::lower::uldc_flat_for(p.stage);
    let promo_active = super::lower::uldc_promo_for(p.stage);
    if flat_active {
        f.u64(8);
        f.u64(24);
        any = true;
    }
    if promo_active {
        f.u64(8);
        f.u64(25);
        any = true;
    }
    if super::e3_gfx_uldc_s3_enabled() {
        f.u64(8);
        f.u64(29);
        f.u64(u64::from(super::e3_gfx_uldc_ps_s2_cap()));
        any = true;
    }
    if promo_active && super::promo_window_enabled() {
        f.u64(8);
        f.u64(27);
        any = true;
    }
    if super::uldc_skip_mesh_enabled() && !cs_only && (flat_active || promo_active) {
        f.u64(8);
        f.u64(26);
        any = true;
    }
    if p.stage == crate::HwStage::Cs && super::cs_single_root_enabled() {
        f.u64(8);
        f.u64(28);
        any = true;
    }
    if super::w32_pressure_hoist_enabled() {
        f.u64(8);
        f.u64(30);
        any = true;
    }
    if super::w32_pressure_v2_enabled() {
        f.u64(8);
        f.u64(38);
        any = true;
    }
    if super::nv_uniform_size_view_enabled() {
        f.u64(8);
        f.u64(33);
        any = true;
    }
    if super::f16_ssa_enabled() {
        f.u64(8);
        f.u64(34);
        any = true;
    }
    if super::mesh_guard_merge() && p.stage == crate::HwStage::Ms {
        f.u64(8);
        f.u64(35);
        any = true;
    }
    if super::flm_fmad_enabled() {
        f.u64(8);
        f.u64(37);
        any = true;
    }
    if super::legacy_mul_zero_sign_enabled() {
        f.u64(8);
        f.u64(39);
        any = true;
    }
    if super::w32_cbv_remat_enabled() {
        f.u64(8);
        f.u64(31);
        any = true;
    }
    any
}

/// The encoding [`rules_for`] digests: every number as 8 bytes little-endian, a list with its
/// length first, a choice by a number of its own.
pub(super) struct Feed(blake3::Hasher);

impl Feed {
    pub(super) fn u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }

    pub(super) fn usize(&mut self, v: usize) {
        self.u64(v as u64);
    }

    pub(super) fn u32(&mut self, v: u32) {
        self.u64(u64::from(v));
    }

    pub(super) fn u8(&mut self, v: u8) {
        self.u64(u64::from(v));
    }

    pub(super) fn bool(&mut self, v: bool) {
        self.u64(u64::from(v));
    }

    pub(super) fn reg(&mut self, r: Reg) {
        match r {
            Reg::S(n) => {
                self.u64(0);
                self.u8(n);
            }
            Reg::Scc => self.u64(1),
            Reg::V(n) => {
                self.u64(2);
                self.u8(n);
            }
        }
    }

    pub(super) fn list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Self, &T)) {
        self.usize(items.len());
        for item in items {
            each(self, item);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/page_boundaries/page_boundary_input.rs"]
mod page_boundary_input;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascades_alpha_cb_takes_lane_pairs_on_nvidia_only() {
        assert_eq!(rule_for_host(CASCADES_ALPHA_CB, true), Some(Rule::LanePairs));
        assert_eq!(rule_for_host(CASCADES_ALPHA_CB, false), None);
        assert!(STRIPPED_GONE.contains(&CASCADES_ALPHA_CB));
        let others = STRIPPED_GONE.iter().copied().chain(WHOLE.iter().map(|e| e.0));
        for h in others.filter(|&h| h != CASCADES_ALPHA_CB) {
            assert_eq!(rule_for_host(h, true), rule_for_host(h, false), "{h:016x}");
        }
    }

    #[test]
    fn stripped_tiled_shadows_stay_stripped_on_every_host() {
        for nvidia_windows in [true, false] {
            assert_eq!(
                tiled_shadows_mode_for("stripped".to_owned(), nvidia_windows),
                "stripped"
            );
            assert_eq!(
                tiled_shadows_mode_for("larpcity".to_owned(), nvidia_windows),
                "larpcity"
            );
            assert_eq!(
                tiled_shadows_mode_for(String::new(), nvidia_windows).is_empty(),
                !nvidia_windows
            );
        }
        assert_eq!(
            tiled_shadows_mode_for("default".to_owned(), true),
            "larpcity"
        );
        assert!(tiled_shadows_mode_for("default".to_owned(), false).is_empty());
        assert!(!nvidia_pairs(true, "stripped"));
        assert!(nvidia_pairs(true, ""));
        assert!(nvidia_pairs(true, "larpcity"));
        assert!(!nvidia_pairs(false, ""));
    }

    /// Each program once per table: of a hash [`TABLE`], [`WHOLE`] or [`OWN_BARRIERS`] names
    /// twice only the first entry would be read, and a list that names one twice holds a copy
    /// meant for another program. ([`CODE`] may hold several stretches of one program's code.)
    /// The tables are grouped by program family, not sorted; lookups and [`rules_for`] do not
    /// depend on the order.
    #[test]
    fn rounded_point_samples_reach_the_lowering() {
        assert!(!ROUNDED_POINT_SAMPLES.is_empty());
        for &h in ROUNDED_POINT_SAMPLES {
            assert!(lowering_of(h).rounded_points, "{h:016x}");
        }
        assert!(!lowering_of(0).rounded_points);
    }

    #[test]
    fn tables_name_each_program_once() {
        let tables: [(&str, Vec<u64>); 15] = [
            ("TABLE", TABLE.iter().map(|e| e.0).collect()),
            ("WHOLE", WHOLE.iter().map(|e| e.0).collect()),
            ("OWN_BARRIERS", OWN_BARRIERS.iter().map(|e| e.0).collect()),
            ("IDLE_LDS_READS", IDLE_LDS_READS.to_vec()),
            ("ALIKE", ALIKE.to_vec()),
            ("HALF_WAVE_LDS", HALF_WAVE_LDS.to_vec()),
            ("BATCHED_LANE_READS", BATCHED_LANE_READS.to_vec()),
            ("COUNTED_VIEWS", COUNTED_VIEWS.to_vec()),
            ("CHOSEN_SAMPLERS", CHOSEN_SAMPLERS.to_vec()),
            ("ORDERED_VIEWS", ORDERED_VIEWS.to_vec()),
            ("EXCHANGED_ADDS", EXCHANGED_ADDS.to_vec()),
            ("ROUNDED_POINT_SAMPLES", ROUNDED_POINT_SAMPLES.to_vec()),
            ("BOUNDED_SCALAR_READS", BOUNDED_SCALAR_READS.to_vec()),
            ("STRIPPED_GONE", STRIPPED_GONE.to_vec()),
            ("SOUND_LEGACY_MULS", SOUND_LEGACY_MULS.to_vec()),
        ];
        for (name, table) in tables {
            let mut seen = crate::det::HashSet::default();
            let twice: Vec<String> = table
                .iter()
                .filter(|&&h| !seen.insert(h))
                .map(|h| format!("{h:016x}"))
                .collect();
            assert!(twice.is_empty(), "{name} names {twice:?} more than once");
        }
    }

    /// An entry of [`LDS_BYTES`] goes with code [`CODE`] replaces on every host (the header's
    /// LDS is right for the title's own code), in a header's 512-byte steps and inside the
    /// 32 KiB a host group may have.
    #[test]
    fn lds_bytes_go_with_replaced_code() {
        for &(len, fnv, bytes) in LDS_BYTES {
            assert!(
                CODE.iter().any(|r| r.len == len && r.fnv == fnv && r.every_host),
                "{len} bytes, {fnv:#018x}: LDS for code no rule of CODE replaces on every host"
            );
            assert!(
                bytes.is_multiple_of(512) && bytes <= 32 * 1024,
                "{fnv:#018x}: {bytes} bytes of LDS"
            );
            assert_eq!(LDS_BYTES.iter().filter(|e| e.0 == len && e.1 == fnv).count(), 1);
            assert_eq!(lds_rule_for_key(len, fnv), Some(bytes));
        }
        let s_endpgm_s_nop = [0x00, 0x00, 0x81, 0xBF, 0x00, 0x00, 0x80, 0xBF];
        assert_eq!(lds_rule(&s_endpgm_s_nop), None);
        let header = crate::native::ComputeIo { rsrc2: 3 << 15, threads: [8, 8, 1] };
        assert_eq!(lds_bytes(&s_endpgm_s_nop, &header), 1536);
    }

    fn compute_container() -> Vec<u8> {
        super::page_boundary_input::boundary_container(&[0xBF81_0000], 4, 0, [64, 1, 1])
    }

    #[test]
    fn w32_scoped_switches_reach_the_rules_digest() {
        use crate::emit::{with_w32_cbv_remat, with_w32_pressure_hoist};
        let container = compute_container();
        let dxbc: &[u8] = &container;
        let digest = |hoist: bool, remat: bool| with_w32_pressure_hoist(hoist, || with_w32_cbv_remat(remat, || rules_for(dxbc)));
        let (plain, hoist, remat, both) = (digest(false, false), digest(true, false), digest(false, true), digest(true, true));
        assert_eq!(plain, digest(false, false));
        assert_ne!(plain, hoist);
        assert_ne!(plain, remat);
        assert_ne!(hoist, remat);
        assert_ne!(both, hoist);
        assert_ne!(both, remat);
    }

    #[test]
    fn sound_legacy_muls_key_only_the_listed_programs() {
        let digest = |h: u64| {
            let mut f = Feed(blake3::Hasher::new());
            feed_sound_legacy_muls(h, &mut f).then(|| *f.0.finalize().as_bytes())
        };
        for &h in SOUND_LEGACY_MULS {
            assert!(digest(h).is_some(), "{h:016x}");
        }
        assert_eq!(digest(0x71883e40620a567a), digest(0xff6fdf23ce0b9048));
        for h in [0, 0x6d7fe7745ab9c6d8, 0x36f04a4ed0ad1d9b, 0xeae3498e6553afa8] {
            assert_eq!(digest(h), None, "{h:016x}");
        }
    }

    #[test]
    fn audited_hdr_passes_use_sound_legacy_mul_and_key_it() {
        let mut tag = Feed(blake3::Hasher::new());
        tag.u64(14);
        let guarded = tag.0.finalize();
        let unchanged = blake3::hash(&[]);
        assert_eq!(SOUND_LEGACY_MULS.len(), 55);
        for hash in [
            0x93cbd0fbe56c13e3,
            0x78f54f95839e3adf,
            0x84cab312955c0693,
            0x0b922bb75dab88ed,
            0x17e736204a05a105,
            0x2da4beb386509b77,
            0x0a5ecfee6b79e13b,
            0x0ea6fac38d096770,
            0x27eda70a9b51b1b7,
            0x34fb51b8a0312e82,
            0x5cf00dc39042edaf,
            0xc89f7bd38af4f529,
            0x2dc364df5d3278b8,
            0x940c2635dc1312f4,
        ] {
            let mut feed = Feed(blake3::Hasher::new());
            assert!(feed_sound_legacy_muls(hash, &mut feed), "{hash:016x}");
            assert_eq!(feed.0.finalize(), guarded);
            let mut other = Feed(blake3::Hasher::new());
            assert!(!feed_sound_legacy_muls(hash ^ 1, &mut other));
            assert_eq!(other.0.finalize(), unchanged);
        }
    }

    #[test]
    fn w32_pressure_v2_reaches_the_rules_digest() {
        use crate::emit::{with_w32_pressure_hoist, with_w32_pressure_v2};
        let container = compute_container();
        let dxbc: &[u8] = &container;
        let digest = |v2: bool| with_w32_pressure_hoist(true, || with_w32_pressure_v2(v2, || rules_for(dxbc)));
        assert_eq!(digest(false), digest(false));
        assert_ne!(digest(false), digest(true));
    }

    #[test]
    fn nv_uniform_size_view_reaches_the_rules_digest() {
        use crate::emit::with_nv_uniform_size_view;
        let container = compute_container();
        let dxbc: &[u8] = &container;
        let digest = |on: bool| with_nv_uniform_size_view(on, || rules_for(dxbc));
        assert_eq!(digest(false), digest(false));
        assert_ne!(digest(false), digest(true));
    }

    #[test]
    fn f16_ssa_reaches_the_rules_digest() {
        use crate::emit::with_f16_ssa;
        let container = compute_container();
        let dxbc: &[u8] = &container;
        let digest = |on: bool| with_f16_ssa(on, || rules_for(dxbc));
        assert_eq!(digest(false), digest(false));
        assert_ne!(digest(false), digest(true));
    }

    #[test]
    fn flm_fmad_reaches_the_rules_digest() {
        use crate::emit::with_flm_fmad;
        let container = compute_container();
        let dxbc: &[u8] = &container;
        let digest = |on: bool| with_flm_fmad(on, || rules_for(dxbc));
        assert_eq!(digest(false), digest(false));
        assert_ne!(digest(false), digest(true));
    }

    #[test]
    fn bounded_scalar_reads_name_the_decoration_blur_only() {
        for h in [0xfd67_a8f1_ed9d_bd52, 0x99c7_7b68_6a2d_332c] {
            let on = Lowering { bounded_scalar_reads: true, ..Lowering::default() };
            assert_eq!(lowering_of(h), on, "{h:016x}");
        }
        assert!(!lowering_of(0xfd67_a8f1_ed9d_bd53).bounded_scalar_reads);
        assert_eq!(BOUNDED_SCALAR_READS.len(), 2);
    }
}

#[cfg(test)]
mod rr_blend_cache_tests {
    use super::*;

    fn digest_for(h: u64, cap: Option<f32>) -> [u8; 32] {
        let mut f = Feed(blake3::Hasher::new());
        if feed_rr_rt_blend(h, cap, &mut f) {
            *f.0.finalize().as_bytes()
        } else {
            NO_RULES
        }
    }

    #[test]
    fn rr_rt_blend_cache_digests_are_isolated_per_mode_and_hash() {
        assert_eq!(parse_rr_rt_blend(None), None);
        assert_eq!(parse_rr_rt_blend(Some("1")), None);
        assert_eq!(parse_rr_rt_blend(Some("off")), None);
        assert_eq!(parse_rr_rt_blend(Some("0")), Some(0.0));
        assert_eq!(parse_rr_rt_blend(Some("raw")), Some(0.0));
        assert_eq!(parse_rr_rt_blend(Some("0.5")), Some(0.5));

        // Temporal resolve hash gets distinct digests for off / 0.5 / 0.0
        let off = digest_for(RT_OPAQUE_TEMPORAL_RESOLVE, None);
        let half = digest_for(RT_OPAQUE_TEMPORAL_RESOLVE, Some(0.5));
        let raw = digest_for(RT_OPAQUE_TEMPORAL_RESOLVE, Some(0.0));
        assert_eq!(off, NO_RULES);
        assert_ne!(off, half);
        assert_ne!(half, raw);
        assert_ne!(off, raw);

        // Spatial filter hashes only change under raw (cap <= 0.0)
        for h in [RT_OPAQUE_SPATIAL_FILTER_STD, RT_OPAQUE_SPATIAL_FILTER] {
            assert_eq!(digest_for(h, None), NO_RULES);
            assert_eq!(digest_for(h, Some(0.5)), NO_RULES);
            assert_ne!(digest_for(h, Some(0.0)), NO_RULES);
        }

        // Unrelated shaders are never perturbed (Cache: PARTIAL)
        assert_eq!(digest_for(0x002e_93a6_cc2a_a355, Some(0.0)), NO_RULES);

        // Pack C3 exclusion lists match active bypass scope
        assert!(rr_rt_blend_excluded_hashes_for(None).is_empty());
        assert_eq!(rr_rt_blend_excluded_hashes_for(Some(0.5)), &["71883e40620a567a"]);
        assert_eq!(
            rr_rt_blend_excluded_hashes_for(Some(0.0)),
            &["71883e40620a567a", "63381c3250b287fa", "ff6fdf23ce0b9048"]
        );

        for (env_cap, rr_on) in [
            (None, false),
            (None, true),
            (Some(0.5), false),
            (Some(0.5), true),
            (Some(0.0), false),
            (Some(0.0), true),
        ] {
            let cap = rr_rt_blend_for(env_cap, rr_on);
            let expected_cap = if rr_on { env_cap } else { None };
            assert_eq!(cap, expected_cap);
            assert_eq!(rt_temporal_blend_cap_for(RT_OPAQUE_TEMPORAL_RESOLVE, cap), expected_cap);
            assert_eq!(rt_temporal_blend_cap_for(RT_OPAQUE_SPATIAL_FILTER_STD, cap), None);
            let expect_spatial = expected_cap.is_some_and(|c| c <= 0.0);
            assert_eq!(rt_spatial_filter_bypass_for(RT_OPAQUE_SPATIAL_FILTER_STD, cap), expect_spatial);
            assert_eq!(rt_spatial_filter_bypass_for(RT_OPAQUE_SPATIAL_FILTER, cap), expect_spatial);
            assert_eq!(rt_spatial_filter_bypass_for(RT_OPAQUE_TEMPORAL_RESOLVE, cap), false);
            assert_eq!(digest_for(RT_OPAQUE_TEMPORAL_RESOLVE, cap) != NO_RULES, expected_cap.is_some());
            assert_eq!(digest_for(RT_OPAQUE_SPATIAL_FILTER_STD, cap) != NO_RULES, expect_spatial);
            assert_eq!(digest_for(RT_OPAQUE_SPATIAL_FILTER, cap) != NO_RULES, expect_spatial);
            let excl = rr_rt_blend_excluded_hashes_for(cap);
            assert_eq!(excl.contains(&"71883e40620a567a"), expected_cap.is_some());
            assert_eq!(excl.contains(&"63381c3250b287fa"), expect_spatial);
            assert_eq!(excl.contains(&"ff6fdf23ce0b9048"), expect_spatial);
        }
    }

    #[test]
    fn rr_shader_gate_latch_is_immutable_and_all_readers_agree() {
        let on = RrShaderGate::new();
        assert!(!on.get());
        assert!(on.latch(true));
        assert!(on.latch(false));
        assert!(on.get());

        let off = RrShaderGate::new();
        assert!(!off.get());
        assert!(!off.latch(false));
        assert!(!off.latch(true));
        assert!(!off.get());

        let first = latch_rr_shader_gate(true);
        assert_eq!(latch_rr_shader_gate(!first), first);
        assert_eq!(rr_shader_gate(), first);

        let cap = rr_rt_blend();
        assert_eq!(rt_temporal_blend_cap_of(RT_OPAQUE_TEMPORAL_RESOLVE), cap);
        assert_eq!(rt_spatial_filter_bypass_of(RT_OPAQUE_SPATIAL_FILTER_STD), cap.is_some_and(|c| c <= 0.0));
        assert_eq!(rt_spatial_filter_bypass_of(RT_OPAQUE_SPATIAL_FILTER), cap.is_some_and(|c| c <= 0.0));
        assert_eq!(rr_rt_blend_excluded_hashes(), rr_rt_blend_excluded_hashes_for(cap));
        assert_eq!(digest_for(RT_OPAQUE_TEMPORAL_RESOLVE, cap) != NO_RULES, cap.is_some());
    }
}
