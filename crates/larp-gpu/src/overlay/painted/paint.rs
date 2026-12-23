//! Telemetry snapshots for the Jinx Warm Noir & Champagne Gold F9 performance HUD.

/// Live snapshot for the F9 compact pill (updated every 500 ms).
#[derive(Clone)]
pub(super) struct Snapshot {
    pub(super) fps: f64,
    pub(super) frame_ms: f64,
    pub(super) low1_fps: f64,
    /// Frame generation: frames shown for each of the title's (0: off), and whether it is AMD's.
    pub(super) generation: (u32, bool),
    /// Frames per second shown on screen (generated ones included).
    pub(super) screen_fps: f64,
    /// Whether enough frames were counted for 1 % low.
    pub(super) counted: bool,
    /// Active upscaler + FG badge (e.g. "DLSS · K" or "XeFG 2x").
    pub(super) badge: String,
    /// Current DXGI local VRAM used / budget in MB (if available).
    pub(super) vram_mb: Option<(u64, u64)>,
    /// Active F12 benchmark recording status `(elapsed_s, target_s)`.
    pub(super) bench_status: Option<(u32, u32)>,
    pub(super) height: u32,
}

/// Live snapshot for the F9 Telemetry Deck (updated every 250 ms).
#[derive(Clone)]
pub struct DeckSnapshot {
    pub fps: f32,
    pub screen_fps: Option<f32>,
    pub frame_ms: f32,
    pub low1_ms: Option<f32>,
    pub low01_ms: Option<f32>,
    pub longest_ms: Option<f32>,
    /// Rolling 60-second stutter/hitch count (frames > 1.5x median).
    pub hitch_count: u32,
    /// Up to 120 recent frame times (ms), oldest first.
    pub sparkline: Vec<f32>,
    pub upscaler_badge: String,
    pub fg_badge: Option<String>,
    pub framewarp_status: Option<String>,
    pub gpu_busy_pct: Option<f32>,
    pub copied_mb_per_frame: Option<f32>,
    /// Live NVML hardware sensors (when available on NVIDIA GPUs).
    pub gpu_temp_c: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_clock_mhz: Option<u32>,
    pub commit_bytes: u64,
    /// (used_bytes, target_bytes, budget_bytes)
    pub vram: Option<(u64, u64, u64)>,
    /// Top VRAM pools: (name, bytes, rgb)
    pub pools: Vec<(String, u64, [u8; 3])>,
    pub shared_vram: Option<(u64, u64)>,
    pub pipelines_ready: u64,
    pub pipelines_compiling: (u64, u64),
    /// Active F12 benchmark recording status `(elapsed_s, target_s)`.
    pub bench_status: Option<(u32, u32)>,
}
