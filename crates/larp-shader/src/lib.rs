//! Xbox Series shaders to host shaders.
//!
//! An Xbox Series shader is a standard DXBC container ([`dxbc`]). Its `DXIL`
//! part ([`dxil`]) may carry Xbox additions around the LLVM bitcode: an
//! `XDAT` table before it indexing blobs after it, among them `xbop`
//! (compiler options) and the zlib-compressed GFX10 code. The bitcode may use
//! console-only intrinsics, so the GFX10 code is translated in general.

pub mod bvh;
pub mod dxbc;
pub mod det;
pub mod dxil;
pub mod emit;
pub mod gfx10;
pub mod io;
pub mod ir;
pub mod native;
pub mod resource;
pub mod spill;
pub mod structure;
mod tile_alloc;

pub use dxbc::{Container, FourCC, Part};
pub use dxil::{DxilProgram, ShaderKind, XboxExtras};
pub use native::{
    HwStage, NativeProgram, ResourceType, RootParam, RootType, UsedResource, native_programs,
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ShaderError {
    #[error("not a DXBC container")]
    NotDxbc,
    #[error("malformed shader: {0}")]
    Malformed(&'static str),
    #[error("GFX10 code at {offset:#x}: {reason}")]
    Isa { offset: usize, reason: &'static str },
    /// Valid code the translator cannot handle yet: an opcode name or a construct.
    #[error("GFX10 code at {offset:#x}: {what} is not supported")]
    Unsupported { offset: usize, what: &'static str },
}

/// The translator's own sources, by which translations kept on disk tell
/// whether this translator made them (`larp-gpu` `shader_cache`): a
/// rebuild that changed no file here keeps them (the fork larp-amd,
/// 4436f8f1). Every source file of the crate but the data files of the
/// rules by hash (`emit/by_hash/*.rs` and `emit/sites/table.rs`, the
/// tables read by the code of `emit::by_hash` and `emit::sites`): each
/// translation is kept by what of them applies to its program instead
/// ([`emit::rules_for`]).
pub fn sources() -> &'static [&'static str] {
    &[
        include_str!("bvh.rs"),
        include_str!("dxbc.rs"),
        include_str!("det.rs"),
        include_str!("dxil.rs"),
        include_str!("emit/alike.rs"),
        include_str!("emit/bitcode.rs"),
        include_str!("emit/bitcode/d2.rs"),
        include_str!("emit/bitcode/load_vec.rs"),
        include_str!("emit/bitcode/lds_preload.rs"),
        include_str!("emit/bitcode/structural.rs"),
        include_str!("emit/bitcode/opt.rs"),
        include_str!("emit/bitcode/opt/bounded_loops.rs"),
        include_str!("emit/bitcode/opt/cbv_remat.rs"),
        include_str!("emit/bitcode/mesh_fold.rs"),
        include_str!("emit/bitcode/opt/finite_legacy_mul.rs"),
        include_str!("emit/bitcode/opt/flm3.rs"),
        include_str!("emit/bitcode/opt/flm_bounds.rs"),
        include_str!("emit/bitcode/opt/gfx_flow.rs"),
        include_str!("emit/bitcode/opt/mesh_fold_v2.rs"),
        include_str!("emit/bitcode/opt/pressure.rs"),
        include_str!("emit/bitcode/opt/trial.rs"),
        include_str!("emit/bitcode/opt/guarded_facts.rs"),
        include_str!("emit/bitcode/opt/half_lanes.rs"),
        include_str!("emit/bitcode/opt/vodka_passes.rs"),
        include_str!("emit/bitcode/pairs.rs"),
        include_str!("emit/bitcode/pass.rs"),
        include_str!("emit/bitcode/reuse.rs"),
        include_str!("emit/bitcode/uniform_analysis.rs"),
        include_str!("emit/bitcode/uniformity.rs"),
        include_str!("emit/bitcode/verify.rs"),
        include_str!("emit/by_hash.rs"),
        include_str!("emit/const_fold.rs"),
        include_str!("emit/container.rs"),
        include_str!("emit/counted.rs"),
        include_str!("emit/f16native.rs"),
        include_str!("emit/halves.rs"),
        include_str!("emit/host.rs"),
        include_str!("emit/interphigh.rs"),
        include_str!("emit/intersect.rs"),
        include_str!("emit/lower.rs"),
        include_str!("emit/lower/perm.rs"),
        include_str!("emit/made.rs"),
        include_str!("emit/meshcounts.rs"),
        include_str!("emit/meshexact.rs"),
        include_str!("emit/mod.rs"),
        include_str!("emit/own_bits.rs"),
        include_str!("emit/rect.rs"),
        include_str!("emit/rayquery.rs"),
        include_str!("emit/sampler.rs"),
        include_str!("emit/shader.rs"),
        include_str!("emit/sites.rs"),
        include_str!("emit/threading.rs"),
        include_str!("emit/tile_balance.rs"),
        include_str!("emit/validator.rs"),
        include_str!("emit/wave.rs"),
        include_str!("gfx10/fields.rs"),
        include_str!("gfx10/mod.rs"),
        include_str!("gfx10/opcodes.rs"),
        include_str!("gfx10/sp3.rs"),
        include_str!("io.rs"),
        include_str!("ir.rs"),
        include_str!("lib.rs"),
        include_str!("native.rs"),
        include_str!("resource.rs"),
        include_str!("spill.rs"),
        include_str!("structure.rs"),
        include_str!("tile_alloc.rs"),
    ]
}

/// The switches the translation of a shader reads (`LARP_...`): part of
/// what a kept translation was made with.
pub const SWITCHES: &[&str] = &[
    "LARP_BOUNDED_LOOPS",
    "LARP_E3_DEMAND_SINK",
    "LARP_E3_FMAD_CONTRACT",
    "LARP_E3_LOAD_VEC_WIDE",
    "LARP_E3_MESH_FOLD_DYN",
    "LARP_E3_NATIVE_F16_EXT",
    "LARP_E3_UNIFORM_VIEWID",
    "LARP_W32_PRESSURE_HOIST",
    "LARP_LEGACY_MUL_ZERO_SIGN",
    "LARP_W32_PRESSURE_V2",
    "LARP_NV_UNIFORM_SIZE_VIEW",
    "LARP_F16_SSA",
    "LARP_FLM_FMAD",
    "LARP_W32_CBV_REMAT",
    "LARP_W4_BYTE_LOOP",
    "LARP_W4_EARLY_COUNTS",
    "LARP_MESH_GUARD_MERGE",
    "LARP_W4_TABLE_SPAN",
    "LARP_W4_CLIFF",
    "LARP_GFX_ULDC_PS_S2_CAP",
    "LARP_GFX_ULDC_S3",
    "LARP_CS_CANON_ROOT",
    "LARP_CS_S23_SINGLE_BANK",
    "LARP_CS_SINGLE_ROOT",
    "LARP_FLAT_TABLE_ULDC",
    "LARP_GFX_STATIC_SAMPLER_ROOT",
    "LARP_HOST_NATIVE_16BIT",
    "LARP_PROMO_CBV_ULDC",
    "LARP_PROMO_WINDOW",
    "LARP_ULDC_COMPUTE_ONLY",
    "LARP_BVH_FENCES",
    "LARP_F16_NATIVE",
    "LARP_FLM3",
    "LARP_HEAP_FIRST_LANE",
    "LARP_HOST_FLOAT",
    "LARP_INTERP_HIGH_HALF",
    "LARP_LICM_CBUF",
    "LARP_LOOP_REPORT",
    "LARP_MESH_EDGE_FLAGS",
    "LARP_MESH_EXACT",
    "LARP_NATIVE_F16",
    "LARP_NO_LIVE_QUADS",
    "LARP_OPT_ACTIVE",
    "LARP_OPT_BISECT",
    "LARP_SHADER_D2",
    "LARP_SHADER_LOOP_LIMIT",
    "LARP_SHADER_OPT",
    "LARP_SHADER_SINK_LCA",
    "LARP_TILED_SHADOWS",
    "LARP_TILE_ALLOC_PATCH",
    "LARP_TILE_BALANCE_CLAMP",
];
