//! Telemetry snapshots for the Jinx Carbon F9 performance HUD.

/// High-level frame pacing and bottleneck classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundState {
    Healthy,
    GpuBound,
    CpuBound,
    VramSpill,
}

/// Unified live telemetry snapshot shared across Pill, Bar, Deck, and Pro modes.
#[derive(Clone, Debug)]
pub struct HudSnapshot {
    pub mode: super::super::perf::Size,
    pub fps: f32,
    pub screen_fps: Option<f32>,
    pub frame_ms: f32,
    pub low1_ms: Option<f32>,
    pub low01_ms: Option<f32>,
    #[allow(dead_code)]
    pub longest_ms: Option<f32>,
    /// Whether enough frames were counted for 1% / 0.1% lows.
    pub counted: bool,
    /// Rolling 60-second stutter/hitch count (frames > 1.5x median).
    pub hitch_count: u32,
    /// Up to 120 recent frame times (ms), oldest first.
    pub sparkline: Vec<f32>,
    pub upscaler_badge: String,
    pub fg_badge: Option<String>,
    pub vrs_badge: Option<&'static str>,
    pub framewarp_status: Option<String>,
    pub gpu_busy_pct: Option<f32>,
    pub copied_mb_per_frame: Option<f32>,
    pub draws_per_frame: Option<f32>,
    pub prep_ms: Option<f32>,
    pub gpu_wait_ms: Option<f32>,
    pub bound: BoundState,
    /// Live NVML hardware sensors (when available on NVIDIA GPUs).
    pub gpu_temp_c: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub commit_bytes: u64,
    /// `(used_bytes, target_bytes, budget_bytes)`
    pub vram: Option<(u64, u64, u64)>,
    /// Top VRAM pools: `(name, bytes, rgb)`
    pub pools: Vec<(String, u64, [u8; 3])>,
    pub shared_vram: Option<(u64, u64)>,
    pub pipelines_ready: u64,
    pub pipelines_compiling: (u64, u64),
    /// Active F12 benchmark recording status `(elapsed_s, target_s)`.
    pub bench_status: Option<(u32, u32)>,
}
