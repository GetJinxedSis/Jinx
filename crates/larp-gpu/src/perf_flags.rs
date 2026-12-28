//! Environment-variable feature flags for GPU CPU-overhead optimizations.
//! Every optimization defaults to ON; set `<FLAG>=0` or `<FLAG>=off` to
//! disable it for A/B testing without rebuilding.

use std::sync::OnceLock;

#[inline]
pub(crate) fn env_bool(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = flag_on(std::env::var_os(var).as_deref());
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// Whether a flag's value leaves its optimization on: unset, or anything but
/// `0` / `off`. The value is trimmed first: `set LARP_OPT_COPY_BATCH=0 ` in a
/// `.cmd` keeps the space, and the switch must still turn the path off.
fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_none_or(|v| v != "0" && !v.eq_ignore_ascii_case("off"))
}

/// Whether a default-OFF opt-in flag is explicitly enabled (`1`/`on`/`true`/`yes`).
fn flag_on_default_off(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_some_and(|v| {
            v == "1"
                || v.eq_ignore_ascii_case("on")
                || v.eq_ignore_ascii_case("true")
                || v.eq_ignore_ascii_case("yes")
        })
}

pub(crate) const PRECISE_COPY_WAIT: &str = "LARP_PRECISE_COPY_WAIT";
pub(crate) const FAST_VALUE_WATCH: &str = "LARP_FAST_VALUE_WATCH";
pub(crate) const INLINE_GFX_PIECES: &str = "LARP_INLINE_GFX_PIECES";
pub(crate) const PLANE_MAIN_HEAP: &str = "LARP_PLANE_MAIN_HEAP";
pub(crate) const RT_NVAPI_NATIVE: &str = "LARP_RT_NVAPI_NATIVE";
pub(crate) const RT_NVAPI_ELIDE_COPIES: &str = "LARP_RT_NVAPI_ELIDE_COPIES";

pub(crate) fn flag_on_with_default(value: Option<&str>, default_on: bool) -> bool {
    match value.map(str::trim) {
        None | Some("") => default_on,
        Some(v) if v == "0" || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false") || v.eq_ignore_ascii_case("no") => false,
        Some(v) if v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes") => true,
        Some(_) => default_on,
    }
}

#[inline]
pub(crate) fn env_bool_default_if(
    cell: &OnceLock<bool>,
    var: &'static str,
    default_on: bool,
    label: &str,
) -> bool {
    #[cfg(test)]
    if let Some(on) = FORCED.with_borrow(|forced| {
        forced.iter().rev().find(|(name, _)| *name == var).map(|&(_, on)| on)
    }) {
        return on;
    }
    *cell.get_or_init(|| {
        let val = std::env::var(var).ok();
        let on = flag_on_with_default(val.as_deref(), default_on);
        tracing::info!(on, default_on, "perf: {label} ({var})");
        on
    })
}

#[cfg(test)]
thread_local! {
    static FORCED: std::cell::RefCell<Vec<(&'static str, bool)>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(crate) fn with_forced<R>(var: &'static str, on: bool, f: impl FnOnce() -> R) -> R {
    struct Unforce(&'static str);
    impl Drop for Unforce {
        fn drop(&mut self) {
            FORCED.with_borrow_mut(|forced| {
                if let Some(at) = forced.iter().rposition(|(name, _)| *name == self.0) {
                    forced.remove(at);
                }
            });
        }
    }
    FORCED.with_borrow_mut(|forced| forced.push((var, on)));
    let _unforce = Unforce(var);
    f()
}

#[inline]
pub(crate) fn env_bool_default_off(cell: &OnceLock<bool>, var: &'static str, label: &str) -> bool {
    #[cfg(test)]
    if let Some(on) = FORCED.with_borrow(|forced| {
        forced
            .iter()
            .rev()
            .find(|(name, _)| *name == var)
            .map(|&(_, on)| on)
    }) {
        return on;
    }
    *cell.get_or_init(|| {
        let on = flag_on_default_off(std::env::var_os(var).as_deref());
        tracing::info!(on, "perf: {label} ({var}, default off)");
        on
    })
}

#[inline]
pub(crate) fn fast_heap_tables() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_FAST_HEAP_TABLES", "fast heap table cache")
}

#[inline]
pub(crate) fn opt_copy_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_OPT_COPY_BATCH", "copy-upload batching & coalescing")
}

#[inline]
pub(crate) fn opt_view_mirror() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_OPT_VIEW_MIRROR", "descriptor view mirror fast path")
}

#[inline]
pub(crate) fn opt_list_reuse() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_OPT_LIST_REUSE", "command-list reset/recycle fast path")
}

#[inline]
pub(crate) fn opt_release_held() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_OPT_RELEASE_HELD",
        "non-blocking release_held + bounded COM reaper",
    )
}

/// Whether to install the title's native fence wait detour on supported builds.
pub fn opt_fence_wait() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_off(&ON, "LARP_OPT_FENCE_WAIT", "title fence wait")
}

#[inline]
pub(crate) fn opt_bufobj_dirty_upload() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_BUFOBJ_DIRTY_UPLOAD",
        "write-watch partial dirty-page uploads for buffer objects",
    )
}

#[inline]
pub(crate) fn heap_pass_claim() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_HEAP_PASS_CLAIM",
        "atomic heap-pass frame claim before HEAP_PICKS lock (#5664)",
    )
}

#[inline]
pub(crate) fn wddm_batch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_WDDM_BATCH",
        "batch graphics prelude lists into ExecuteCommandLists (Loom C63)",
    )
}

#[inline]
pub(crate) fn upload_pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_UPLOAD_POOL",
        "per-bucket pooled upload arenas (Loom C60)",
    )
}

#[inline]
pub(crate) fn rt_live_cache() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_RT_LIVE_CACHE",
        "cached GPU_UPLOAD LiveBuffer for RT bottom-level tables (Wave 15G-57)",
    )
}

#[inline]
pub(crate) fn rt_parallel_blas() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_RT_PARALLEL_BLAS",
        "parallel BLAS/TLAS batches & deferred RT barriers (Loom C50A/C66/C67A)",
    )
}

#[inline]
pub(crate) fn deep_barriers() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_DEEP_BARRIERS",
        "narrowed Enhanced Barriers sync/access scopes (Loom C51/C67B)",
    )
}

#[inline]
pub(crate) fn copy_batch_barriers() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_COPY_BATCH_BARRIERS",
        "collapsed copy-after batch barriers (Loom C56)",
    )
}

#[inline]
pub(crate) fn smart_split() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_SMART_SPLIT",
        "resolution-aware indirect split & clamp elision (Loom C53)",
    )
}

#[inline]
pub(crate) fn rt_fast_read() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_RT_FAST_READ",
        "VEH-protected in-place reads for RT build descriptors & packed indices",
    )
}

#[inline]
pub(crate) fn rt_transient_pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_RT_TRANSIENT_POOL",
        "pooled transient UAV buffers for RT instances, decodes & scratch",
    )
}

#[inline]
pub(crate) fn rt_live_chunked() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_RT_LIVE_CHUNKED",
        "incremental 4 MiB bucketed RT Live BLAS snapshot table",
    )
}

#[inline]
pub(crate) fn barriers_sorted_rt() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_BARRIERS_SORTED_RT",
        "sorted/coalesced O(M log K) RT range overlap tracking",
    )
}

/// Replace the global `WHOLE` mutex in `draw::update_heap_buffers` with per-`Shadow`
/// lock-free `AtomicU64` CAS frame claim (`LARP_WHOLE_ATOMIC`, default ON).
#[inline]
pub(crate) fn whole_atomic() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        "LARP_WHOLE_ATOMIC",
        true,
        "per-shadow atomic whole-frame claim (drop global WHOLE mutex)",
    )
}

/// 1-descent `shadow::holding_entry` + lazy `until` + uninitialized spare-capacity
/// title read buffers (`LARP_SHADOW_FAST_LOOKUP`, default ON).
#[inline]
pub(crate) fn shadow_fast_lookup() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        "LARP_SHADOW_FAST_LOOKUP",
        true,
        "1-descent shadow BTree lookup and zero-fill-free title reads",
    )
}

/// Bounded `yield_now()` (`SwitchToThread`) stage before 1 ms sleep in
/// `descriptor::read_record` (`LARP_DESC_READ_YIELD`, default ON).
#[inline]
pub(crate) fn desc_read_yield() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "LARP_DESC_READ_YIELD",
        "short yield_now backoff before 1 ms sleep in descriptor::read_record",
    )
}

/// Move the 5-second frame-meter report onto a dedicated background thread so
/// `Present` never waits on DXGI memory queries, shadow locks, or stderr flush
/// (`LARP_ASYNC_METER`, default ON).
#[inline]
pub(crate) fn async_meter() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        "LARP_ASYNC_METER",
        true,
        "async 5-second frame-meter writer thread",
    )
}

/// Pass live DLSS/upscaler internal render dimensions (e.g. `1920x1088`) to
/// `LARP_SMART_SPLIT` instead of swapchain output dimensions (`3840x2160`)
/// (`LARP_FIX_BOUND_SPLIT_RENDER_RES`, default ON).
#[inline]
pub(crate) fn fix_bound_split_render_res() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        "LARP_FIX_BOUND_SPLIT_RENDER_RES",
        true,
        "use live DLSS internal render resolution for LARP_SMART_SPLIT",
    )
}

/// Wait on the copy queue only up to the copies a submission names, and carry
/// copy waits transitively across inter-queue fences (`LARP_PRECISE_COPY_WAIT`, default ON).
#[inline]
pub(crate) fn precise_copy_wait() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        PRECISE_COPY_WAIT,
        true,
        "a host queue waits for the copy queue only up to the copies it names",
    )
}

/// Spin-poll the memory value a queue stands at for up to 250 us before
/// falling back to 100 us sleeps (`LARP_FAST_VALUE_WATCH`, default ON).
#[inline]
pub(crate) fn fast_value_watch() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        FAST_VALUE_WATCH,
        true,
        "spin-poll the memory value a queue stands at before sleeping",
    )
}

/// Record pieces' uploads inline on the graphics queue instead of the copy
/// queue for graphics submissions (`LARP_INLINE_GFX_PIECES`, default OFF).
#[inline]
pub(crate) fn inline_gfx_pieces() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_off(
        &ON,
        INLINE_GFX_PIECES,
        "pieces' copies on the graphics queue instead of the copy queue",
    )
}

/// Draw depth-plane passes from a submission-guarded 256-slot ring carved out
/// of the bound view heap instead of swapping descriptor heaps
/// (`LARP_PLANE_MAIN_HEAP`, default ON).
#[inline]
pub(crate) fn plane_main_heap() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(
        &ON,
        PLANE_MAIN_HEAP,
        true,
        "depth plane pass views in the bound view heap",
    )
}

/// Enable per-stage `Host::submit` QPC breakdown clocks (`LARP_SUBMIT_PHASE_CLOCKS`,
/// default OFF) and sampled `draw.rs` / `rt.rs` recording timers.
#[inline]
pub(crate) fn submit_phase_clocks_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_off(
        &ON,
        "LARP_SUBMIT_PHASE_CLOCKS",
        "host submit phase timings & sampled recording clocks",
    )
}

/// Logs startup state of opt-in Crown CPU hot-path switches once per process.
pub(crate) fn log_crown_cpu_flags() {
    static LOGGED: std::sync::Once = std::sync::Once::new();
    LOGGED.call_once(|| {
        let _ = whole_atomic();
        let _ = shadow_fast_lookup();
        let _ = desc_read_yield();
        let _ = async_meter();
        let _ = fix_bound_split_render_res();
        let _ = precise_copy_wait();
        let _ = fast_value_watch();
        let _ = inline_gfx_pieces();
        let _ = plane_main_heap();
        let _ = submit_phase_clocks_enabled();
        let card_times = crate::cardzones::times();
        tracing::info!(
            card_times,
            "perf: inline AtomicU8 cardzones::times initialized (LARP_CARD_TIMES)"
        );
    });
}

#[cfg(test)]
mod tests {
    use super::flag_on;
    use std::ffi::OsStr;

    #[test]
    fn unset_or_other_values_leave_the_optimization_on() {
        assert!(flag_on(None));
        assert!(flag_on(Some(OsStr::new("1"))));
        assert!(flag_on(Some(OsStr::new("on"))));
        assert!(flag_on(Some(OsStr::new(""))));
    }

    #[test]
    fn zero_or_off_turn_it_off_even_with_spaces() {
        for v in ["0", "off", "OFF", "Off", "0 ", " 0", "off ", "\t0\r\n"] {
            assert!(
                !flag_on(Some(OsStr::new(v))),
                "{v:?} should turn the flag off"
            );
        }
    }

    #[test]
    fn default_off_flags_require_explicit_enable() {
        use super::flag_on_default_off;
        assert!(!flag_on_default_off(None));
        for off in ["", "0", "off", "false", "no", "maybe"] {
            assert!(!flag_on_default_off(Some(OsStr::new(off))), "{off:?}");
        }
        for on in ["1", " 1 ", "on", "ON", "true", "YES"] {
            assert!(flag_on_default_off(Some(OsStr::new(on))), "{on:?}");
        }
        if std::env::var_os(super::PRECISE_COPY_WAIT).is_none() {
            assert!(super::precise_copy_wait());
        }
        if std::env::var_os(super::FAST_VALUE_WATCH).is_none() {
            assert!(super::fast_value_watch());
        }
        if std::env::var_os(super::INLINE_GFX_PIECES).is_none() {
            assert!(!super::inline_gfx_pieces());
        }
        if std::env::var_os(super::PLANE_MAIN_HEAP).is_none() {
            assert!(super::plane_main_heap());
        }
        if std::env::var_os("LARP_SUBMIT_PHASE_CLOCKS").is_none() {
            assert!(!super::submit_phase_clocks_enabled());
        }
    }

    #[test]
    fn forced_flags_are_scoped_to_the_closure_and_nest() {
        let outside = super::fast_value_watch();
        super::with_forced(super::FAST_VALUE_WATCH, true, || {
            assert!(super::fast_value_watch());
            super::with_forced(super::FAST_VALUE_WATCH, false, || assert!(!super::fast_value_watch()));
            assert!(super::fast_value_watch());
        });
        assert_eq!(super::fast_value_watch(), outside);
    }
}

#[inline]
pub(crate) fn ecl_coalesce() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(&ON, "LARP_ECL_COALESCE", true, "append independent DIRECT preludes in place")
}

#[inline]
pub(crate) fn sendprep() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_off(&ON, "LARP_SENDPREP", "split large late submissions into closed groups")
}

#[inline]
pub(crate) fn submit_post_offload() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(&ON, "LARP_SUBMIT_POST_OFFLOAD", true, "return completed submit allocator leases off-thread")
}

#[inline]
pub(crate) fn submit_spare_prefill() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_off(&ON, "LARP_SUBMIT_SPARE_PREFILL", "prefill one texture upload arena")
}

#[inline]
pub(crate) fn rt_nvapi_native() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(&ON, RT_NVAPI_NATIVE, !crate::host::on_wine(), "native NVAPI op98 RT triangle-vertex fetch")
}

#[inline]
pub(crate) fn rt_nvapi_elide_copies() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool_default_if(&ON, RT_NVAPI_ELIDE_COPIES, !crate::host::on_wine(), "elide BLAS position copies under NVAPI op98")
}

/// Narrowed D3D12MA TLSF worst-case search (`d3d12ma/D3D12MemAlloc.cpp`,
/// `LARP_TEXHEAP_FAST_SEARCH`, default on): skips empty and too-small free lists.
#[inline]
pub(crate) fn texheap_fast_search() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_TEXHEAP_FAST_SEARCH", "placed textures' heap search narrowed")
}

/// Pooled power-of-two mip read buffers allocated outside the handles lock
/// (`LARP_MIPS_READ_POOL`, default on).
#[inline]
pub(crate) fn mips_read_pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_MIPS_READ_POOL", "pooled mip read buffers")
}

/// Per-list deduplication cache for constant raw SRV views created during table
/// building (`LARP_CONST_RAW_SRV_CACHE`, default on).
#[inline]
pub(crate) fn const_raw_srv_cache() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_CONST_RAW_SRV_CACHE", "per-list constant raw SRV dedup cache")
}

/// Batched 32-slot seqlock descriptor record reads during table rebuilds
/// (`LARP_DESC_BATCH_32`, default on).
#[inline]
pub(crate) fn desc_batch_32() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_DESC_BATCH_32", "batched 32-slot descriptor record reads")
}

/// Single-hash placed descriptor word resolution avoiding View clones and double
/// shape hashing (`LARP_PLACED_WORDS_FAST`, default on).
#[inline]
pub(crate) fn placed_words_fast() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_PLACED_WORDS_FAST", "single-hash placed descriptor words")
}

/// Bounded background completion reaper (`LARP_HOST_BOUNDED_REAP`, default on):
/// offloads completed release-only COM drops off submit/present threads with
/// bounded item & byte watermarks and synchronous emergency drain support.
#[inline]
pub(crate) fn host_bounded_reap() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_HOST_BOUNDED_REAP", "bounded completion reaper")
}

/// Per-command-list stencil-plane / UAV twin equality tracking (`LARP_TWIN_SAME`,
/// default ON) to elide redundant `CopyTextureRegion` transfers.
#[inline]
/// `LARP_OBJECT_DIRECT` (default ON; `0`/`off` disables): write buffer-object
/// closes directly into persistently mapped `GPU_UPLOAD` VRAM when safe.
#[inline]
pub(crate) fn object_direct() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_OBJECT_DIRECT", "buffer objects written in place in CPU-visible VRAM")
}

pub(crate) fn twin_same() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "LARP_TWIN_SAME", "elide redundant stencil-twin copies")
}
