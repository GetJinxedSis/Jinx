export interface AdvancedFlagSpec {
  key: string;
  desc: string;
  defaultLabel: string;
  options: { value: string; label: string }[];
}

export interface AdvancedFlagGroup {
  title: string;
  subtitle: string;
  flags: AdvancedFlagSpec[];
}

/**
 * Canonical metadata registry of runtime LARP_* bisect and tuning flags,
 * kept in sync with Jinx's active defaults across CPU, GPU, memory, storage,
 * RT/shader, and audio subsystems.
 */
export const ADVANCED_FLAG_GROUPS: AdvancedFlagGroup[] = [
  {
    title: "CPU Layer, Title Remake & Threading",
    subtitle: "Default ON — click 0 to disable or check for parity",
    flags: [
      { key: "LARP_RECOMP_TUPDATE_OPT", desc: "Recomp tupdate prefetch optimization", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE", desc: "Master switch for native Rust render-layer remake", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_FILL", desc: "Native descriptor table fill replacement", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_BIND", desc: "Native buffer bind & shape cache", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_DIRECT", desc: "Direct GPU command-list state bridge", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_ADDRESS", desc: "Fast address-only buffer recording", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_MATERIAL", desc: "Native material binding path", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_WORDS", desc: "Gather table words directly during fill", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_PHASE_AWARE_SPIN", desc: "Phase-aware SysDependency spin (yields P-cores during recording)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SYSDEP_LINKED_RECHECK", desc: "Recheck linked dependency pools before parking in WaitOnAddress", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DISABLE_ECOQOS", desc: "Opt title, recording, and frame threads out of Windows 11 EcoQoS", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "GPU Bind, Descriptors & Native Flat Tables",
    subtitle: "Default ON — native descriptor & flat-table fast paths",
    flags: [
      { key: "LARP_TABLE_NATIVE", desc: "Per-frame native view word buffers (~54 MB VRAM)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_FLAT_NATIVE", desc: "Bind flat descriptor tables from native words (required for 99.5% native stage)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_FLAT_MEMO", desc: "Memoize repeated flat table copies per command list", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_UNPACKED_NATIVE", desc: "Unpacked native descriptor fast path", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_FED_PLACED_ONCE", desc: "Fed placed-descriptor once-view fast path", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_BIND_PLAN", desc: "Precomputed per-PSO stage bind steps", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_HOST_DEDUPE", desc: "OMSetRenderTargets host deduplication", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_VIEWS", desc: "Fast plain-view descriptor classification", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_PLACED", desc: "Plain-view path for placed textures/buffers", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_TARGETS", desc: "Skip redundant target tracking on plain reads/writes", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "reads", label: "reads" }, { value: "writes", label: "writes" }, { value: "0", label: "0" }] },
      { key: "LARP_PORT_FILL", desc: "Ported fill words without per-list walk", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_ONCE_WIDE", desc: "Wider once-view cache for descriptor slots", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_BUFFER_SEQ_ISOLATE", desc: "Keep buffer find caches valid across texture changes", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CONST_RAW_SRV_CACHE", desc: "Per-list deduplication cache for constant raw SRV descriptors", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DESC_BATCH_32", desc: "Batched 32-slot seqlock descriptor record reads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLACED_WORDS_FAST", desc: "Single-hash zero-clone placed descriptor word resolution", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Submit-Ahead, Direct Copies & Memory Slabs",
    subtitle: "Default ON — async submission, BAR1 direct writes, heap slabs & residency recovery",
    flags: [
      { key: "LARP_SUBMIT_AHEAD", desc: "Dedicated async command-list submission offload thread with early-drain wake", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SUBMIT_AHEAD_PREWAIT", desc: "Pre-prepare refresh/gpu-write ranges on larp-submit-translate for >= 8-list submits", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_OBJECT_DIRECT", desc: "Direct mapped BAR1 VRAM writes for buffer-object closes (skips staging DMAs)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_OWNED_SLAB", desc: "Shared zeroed DEFAULT heaps for owned GPU buffer copies (-230 MB unnamed_card)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PC_HEAPS_QUICK", desc: "Unzeroed PC heaps & persistent whole-heap cover mapping", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SAFECOPY_PRIVATE", desc: "Lock-free private graphics-heap reads with per-thread VirtualQuery cache", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WC_NO_BACK", desc: "Skip write-combined GPU copy-backs >= 1 MiB (cuts bus reads & cloth stretch)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_TWIN_SAME", desc: "Per-list stencil-twin equality tracking to elide redundant twin copies", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RESIDENCY_PRIORITY", desc: "WDDM four-tier video-memory residency priorities", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RESIDENCY_RECLAIM", desc: "Bounded priority recovery for spilled VRAM heaps when headroom returns", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_COMMIT_GROWTH", desc: "Include Windows pagefile growth headroom in SystemCommit guard", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_D3D_BG_IDLE", desc: "Lower D3D12 runtime background shader compiler threads to idle priority", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_HOST_BOUNDED_REAP", desc: "Bounded background COM completion reaper off submit/present threads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_COMMIT_GIVE_BACK", desc: "Emergency synchronous VRAM reclaim + single retry on E_OUTOFMEMORY", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Streaming, DirectStorage & Pager",
    subtitle: "Default ON — texture mip pacing, DirectStorage queue hygiene & 6 GB pager",
    flags: [
      { key: "LARP_MIPS_FRAME_BUDGET_MB", desc: "Per-frame optional mip upgrade pacing budget in MB (0 disables pacing)", defaultLabel: "48", options: [{ value: "48", label: "48" }, { value: "32", label: "32" }, { value: "64", label: "64" }, { value: "0", label: "0 (off)" }] },
      { key: "LARP_MIPS_FAST_EMPTY_DRAIN", desc: "Fast atomic skip when mip upload queue is empty", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DSTORAGE_FAST_EMPTY_PROBE", desc: "Lock-free DirectStorage empty destination_in_flight probe", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DSTORAGE_SKIP_EMPTY_WAKE", desc: "Skip 0-read wakes and use notify_one on single DirectStorage submits", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DSTORAGE_BARRIER_PRIO", desc: "Prioritize actively polled realtime streaming barriers over bulk bursts", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DSTORAGE_MIP_NORMAL_PRIO", desc: "Keep texture mip reads at normal I/O priority when low background I/O is enabled", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DSTORAGE_PREFETCH", desc: "Issue non-blocking PrefetchVirtualMemory read-ahead hints for next queued archive read", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PAGER_CPU_OFF_BUDGET", desc: "Track CPU streaming chunks outside GPU stream budget (<10 GB default ON)", defaultLabel: "Auto (<10G ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_TEXHEAP_FAST_SEARCH", desc: "Narrow D3D12MA TLSF free-list search on fragmented texture pools", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_MIPS_READ_POOL", desc: "Pool mip streaming read buffers outside the handles lock", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Ray Tracing, Shaders & Visual Fixes",
    subtitle: "Default ON / Auto — NVAPI RT VRAM savings, AVX2 occlusion & shader optimizer passes",
    flags: [
      { key: "LARP_VRS", desc: "Hardware VRS policy (safe protects G-buffer at 1x1; 2x1 steady; full raw; 0 off)", defaultLabel: "safe", options: [{ value: "safe", label: "safe" }, { value: "2x1", label: "2x1" }, { value: "full", label: "full" }, { value: "0", label: "0" }] },
      { key: "LARP_DISCARD_ZERO_UAV", desc: "In-place ClearUnorderedAccessView alias-pool zeroing (-41% list start)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RT_NVAPI_NATIVE", desc: "Native NVAPI op98 RT triangle-vertex fetch (NVIDIA)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RT_NVAPI_ELIDE_COPIES", desc: "Elide BLAS positions pool copies under NVAPI op98 (-42% RT VRAM)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RECOMP_OCCLUSION", desc: "AVX2+FMA / AVX-512 CPreScanGraph software occlusion", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_PATCH_INSERTQ", desc: "Patch faulting console SSE4a insertq with SSE2 thunk on Intel CPUs", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_D16_BIAS", desc: "Scale 16-bit depth bias (D16_S8 -> D24) to fix headlight shadow ripples", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CUBE_ARRAYS", desc: "Cube-array sampling fix for distant lamps past ~80 m", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RT_DROP_UNBUILT", desc: "Drop RT dispatches naming an unbuilt TLAS (auto ON on AMD/Intel, OFF on NVIDIA)", defaultLabel: "Auto", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WAVEC_OPT", desc: "Shader IR optimization passes (auto ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_FAST_FP", desc: "Fast-math float flags in shader codegen (full on NVIDIA, off on AMD)", defaultLabel: "Auto (NV full)", options: [{ value: "full", label: "full" }, { value: "safe", label: "safe" }, { value: "off", label: "off" }] },
      { key: "LARP_FLM3_FAST", desc: "Depth-3 finite-taint legacy-mul pruning in shaders (ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WAVE_FAST_SKIP", desc: "Dynamic waveAnyTrue fast-skip branches in shaders (ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_F1_FAST_SCAN", desc: "Fast shader constant/resource pre-scan", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RR_RAW_TITLE", desc: "Beer RR title hook mode when LARP_RR_RAW is armed/on", defaultLabel: "beer", options: [{ value: "beer", label: "beer" }, { value: "hooks", label: "hooks" }, { value: "full", label: "full" }] },
    ],
  },
  {
    title: "Audio DSP & Subrender Scheduler",
    subtitle: "Default ON — async SIMD audio & wake optimizations",
    flags: [
      { key: "LARP_DSP_AHEAD", desc: "Async convolution reverb helper thread", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CONV_SIMD", desc: "8-wide SIMD audio convolution", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_AUDIO_HELPER", desc: "Run audio helper threads as Pro Audio MMCSS", defaultLabel: "fast", options: [{ value: "fast", label: "fast" }, { value: "0", label: "off" }] },
      { key: "LARP_DSP_SILENCE_SKIP", desc: "Skip silent convolution reverb partitions", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_AUDIO_MIXER_DEMOTE", desc: "Keep audio mixer priority below render threads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SUBRENDER_UNLOCK_WAKE", desc: "Fire subrender worker wakes after mutex unlock", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Parallel Deferred Recording & Experimental (Opt-In)",
    subtitle: "Default OFF — experimental worker count, placement & LPT scheduler tuning",
    flags: [
      { key: "LARP_DEFER", desc: "Record command lists as notes & translate in parallel", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DEFER_WORKERS", desc: "Deferred translator worker thread count", defaultLabel: "Auto (4)", options: [{ value: "2", label: "2" }, { value: "3", label: "3" }, { value: "4", label: "4" }, { value: "6", label: "6" }] },
      { key: "LARP_XLATE_PLACE", desc: "Hybrid CPU placement for defer translators", defaultLabel: "OFF", options: [{ value: "slow-first", label: "slow-first" }, { value: "0", label: "off" }] },
      { key: "LARP_REPLAY", desc: "Replay lock mode for deferred command lists", defaultLabel: "default", options: [{ value: "lean", label: "lean" }] },
      { key: "LARP_NOTE_WORDS", desc: "Record gathered table words into deferred notes", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_EXEC_HELP", desc: "Submit thread helps translate queued lists while waiting", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_EXEC_ORDER", desc: "Prioritize executing lists to front of translator queue", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SUBRENDER_LPT", desc: "Alternative subrender LPT scheduler", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_LPT_HEAD_FIRST", desc: "Pop oldest queued subrender task first", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_LPT_EARLY_WAKE", desc: "Wake subrender workers on batch first task", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
];
