//! Jinx Carbon F9 Telemetry HUD v2 for Native PC Engine.
//!
//! 5-tier F9 cycle: `Off (0) -> Pill (1) -> Bar (2) -> Deck (3) -> Pro (4)`, plus `F3` toggle
//! (`Off <-> Pro`), and `JINX_NATIVE_PERF_OVERLAY` / `LARP_PERF_OVERLAY` / `DARNER_PERF_OVERLAY`
//! startup selection. Repaints instantaneously whenever `panels::theme::epoch()` or `look::epoch()`
//! changes.
mod bar;
mod draw;
pub(super) mod line;
mod look;
mod small;
mod specs;
mod stats;
pub(super) mod temps;

pub(super) fn pc() -> String {
    specs::line()
}

use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use super::Pane;
use super::figures::Figures;
use super::page::Colour;
use super::theme::{self as carbon, Palette};
use crate::render::figures::{Counted, Kept, Made};
use crate::render::rr::State;
use crate::render::slow::{KINDS, On};
use crate::{render, settings};
use look::{Look, Part};
#[allow(unused_imports, reason = "called by the F10/F1 menu settings dispatch")]
pub(crate) use look::set;
use small::Said;
use stats::HISTORY;

/// Refresh cadence (10 Hz smooth sparkline updates).
pub(super) const EVERY: Duration = Duration::from_millis(100);
/// 5-tier Jinx Carbon F9 cycle: Off -> Pill -> Bar -> Deck -> Pro.
pub(super) const NOTHING: u8 = 0;
pub(super) const SMALL: u8 = 1;
pub(super) const BAR: u8 = 2;
pub(super) const MEDIUM: u8 = 3;
pub(super) const ALL: u8 = 4;

/// F3 toggle: all (`Pro`) if hidden, else hidden (`Off`).
pub(super) fn shown_or_not(now: u8) -> u8 {
    if now == NOTHING { ALL } else { NOTHING }
}

/// F9 cycle: `Off -> Pill -> Bar -> Deck -> Pro -> Off`.
pub(super) fn next_size(now: u8) -> u8 {
    if now >= ALL { NOTHING } else { now + 1 }
}

/// Startup tier parser for `JINX_NATIVE_PERF_OVERLAY` / `LARP_PERF_OVERLAY` / `DARNER_PERF_OVERLAY`.
pub(super) fn size_named(name: &str) -> u8 {
    match name.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "off" => NOTHING,
        "mini" | "small" | "simple" | "pill" => SMALL,
        "bar" | "strip" | "horizontal" => BAR,
        "large" | "full" | "all" | "pro" | "2" | "diag" | "diagnostics" => ALL,
        _ => MEDIUM,
    }
}

/// Minimum frames required before reporting 1% / 0.1% lows.
const ENOUGH: usize = 100;
/// Exponential smoothing factor for per-frame engine phase timings.
const SMOOTH: f32 = 0.25;

/// Deterministic frame pacing / bottleneck classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BoundState {
    Healthy,
    GpuBound,
    CpuBound,
    VramSpill,
}

/// Deterministic bottleneck classifier matching Jinx Carbon HUD v2 spec.
pub(super) fn classify_bound(
    fps: f32,
    gpu_busy_pct: Option<f32>,
    card_wait_ms: Option<f32>,
    draws_per_frame: Option<f32>,
    vram: Option<(u64, u64, u64)>,
    moved_out_bytes: u64,
    shared_vram: Option<(u64, u64)>,
) -> BoundState {
    if let Some((used, target, budget)) = vram {
        if (budget > 0 && used > budget)
            || moved_out_bytes >= crate::render::strayed::WORTH_A_WORD
            || (target > 0 && used > target && shared_vram.is_some_and(|(sh, _)| sh >= (512 << 20)))
        {
            return BoundState::VramSpill;
        }
    }
    if let Some(busy) = gpu_busy_pct.filter(|v| v.is_finite()) {
        if busy >= 88.0 || (busy >= 76.0 && card_wait_ms.is_some_and(|w| w >= 8.0)) {
            return BoundState::GpuBound;
        }
        if busy < 78.0 && (draws_per_frame.is_some_and(|d| d >= 3500.0 && fps > 0.5 && fps < 55.0)) {
            return BoundState::CpuBound;
        }
    }
    BoundState::Healthy
}

/// Compact host cache summary displayed in `Pro`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct HostCacheInfo {
    pub(super) used: u64,
    pub(super) limit: u64,
    pub(super) saved: u64,
    pub(super) restores: u64,
    pub(super) errors: u64,
}

/// Unified live telemetry snapshot shared across `Pill`, `Bar`, `Deck`, and `Pro`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HudSnapshot {
    pub(super) fps: f32,
    pub(super) screen_fps: Option<f32>,
    pub(super) frame_ms: f32,
    pub(super) low1_ms: Option<f32>,
    pub(super) low01_ms: Option<f32>,
    pub(super) counted: bool,
    pub(super) hitch_count: u32,
    pub(super) sparkline: Vec<f32>,
    pub(super) upscaler_badge: String,
    pub(super) fg_badge: Option<String>,
    pub(super) vrs_badge: Option<&'static str>,
    pub(super) upscaler_rr: String,
    pub(super) rr_warning: bool,
    pub(super) reflex_label: String,
    pub(super) ray_tracing: bool,
    pub(super) gpu_busy_pct: Option<f32>,
    pub(super) cpu_pct: Option<f32>,
    pub(super) draws_per_frame: Option<f32>,
    pub(super) card_wait_ms: Option<f32>,
    pub(super) idle_ms: Option<f32>,
    pub(super) idle_or_reflex_ms: Option<f32>,
    pub(super) bound: BoundState,
    pub(super) gpu_temp_c: Option<u32>,
    pub(super) gpu_power_w: Option<f32>,
    pub(super) gpu_clock_mhz: Option<u32>,
    pub(super) mem_clock_mhz: Option<u32>,
    pub(super) commit_bytes: u64,
    pub(super) ram_used_bytes: Option<u64>,
    pub(super) ram_total_bytes: Option<u64>,
    /// `(used_bytes, target_bytes, budget_bytes)`
    pub(super) vram: Option<(u64, u64, u64)>,
    /// Muted-Carbon VRAM pool rows: `(name, bytes, rgb)`.
    pub(super) pools: Vec<(String, u64, Colour)>,
    pub(super) shared_vram: Option<(u64, u64)>,
    pub(super) moved_out_bytes: u64,
    pub(super) host_cache: Option<HostCacheInfo>,
    pub(super) pcie_lanes_warn: Option<u32>,
    pub(super) console_model: String,
    pub(super) pipelines_ready: u64,
    pub(super) pipelines_compiling: u64,
    pub(super) specs: Vec<String>,
    pub(super) cost_us: f32,
}

impl Default for BoundState {
    fn default() -> Self {
        BoundState::Healthy
    }
}

/// Combined upscaler + VRS badge (e.g. `"DLSS · VRS Safe"`).
pub(super) fn pipeline_badge(s: &HudSnapshot) -> String {
    let mut parts: Vec<&str> = Vec::with_capacity(3);
    if !s.upscaler_badge.is_empty() {
        parts.push(&s.upscaler_badge);
    }
    if let Some(fg) = s.fg_badge.as_deref().filter(|f| !f.is_empty()) {
        parts.push(fg);
    }
    if let Some(vrs) = s.vrs_badge.filter(|v| !v.is_empty()) {
        parts.push(vrs);
    }
    parts.join(" · ")
}

/// Accent dot color reflecting bottleneck severity.
pub(super) fn status_dot_color(bound: BoundState, p: &Palette) -> Colour {
    match bound {
        BoundState::VramSpill => p.danger,
        BoundState::CpuBound => p.warn,
        BoundState::GpuBound => p.accent,
        BoundState::Healthy => p.ok,
    }
}

/// Semantic color for local VRAM usage against target and budget thresholds.
pub(super) fn vram_color(used: u64, target: u64, budget: u64, p: &Palette, healthy: Colour) -> Colour {
    if budget > 0 && used > budget {
        p.danger
    } else if target > 0 && used > target {
        p.warn
    } else {
        healthy
    }
}

/// Semantic color for GPU die temperature.
pub(super) fn temp_color(temp_c: Option<u32>, p: &Palette, healthy: Colour) -> Colour {
    match temp_c {
        Some(t) if t >= 86 => p.danger,
        Some(t) if t >= 78 => p.warn,
        _ => healthy,
    }
}

/// Cohesive muted-Carbon VRAM pool palette anchored to the active `UiTheme` (no rainbow stripes).
pub(super) fn muted_pool_palette(p: &Palette) -> [Colour; 5] {
    let blend = |a: Colour, b: Colour, t: f32| -> Colour {
        [
            draw::lerp_u8(a[0], b[0], t),
            draw::lerp_u8(a[1], b[1], t),
            draw::lerp_u8(a[2], b[2], t),
        ]
    };
    [
        p.accent,                                 // Files
        blend(p.accent, [148, 163, 184], 0.55),   // Textures
        blend(p.text_sec, [100, 116, 139], 0.45), // Buffers
        blend(p.accent_dim, p.surface, 0.35),     // Kept
        blend(p.muted, p.border, 0.35),           // Space
    ]
}

/// Process & system memory reading in bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Memory {
    committed: u64,
    free: u64,
    all: u64,
}

impl Memory {
    fn now() -> Option<Memory> {
        let mut game = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        // SAFETY: Win32 process/system memory queries with properly initialized struct sizes.
        unsafe {
            let mut all: MEMORYSTATUSEX = std::mem::zeroed();
            all.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            let known = K32GetProcessMemoryInfo(windows::Win32::Foundation::HANDLE(GetCurrentProcess()), &mut game, game.cb).as_bool()
                && GlobalMemoryStatusEx(&mut all) != 0;
            known.then_some(Memory {
                committed: game.PagefileUsage as u64,
                free: all.ullAvailPhys,
                all: all.ullTotalPhys,
            })
        }
    }
}

/// Per-frame average counts and phase waits between two [`Counted`] snapshots.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Each {
    draws: f32,
    held: [f32; KINDS],
}

impl Each {
    fn between(before: &Counted, now: &Counted) -> Option<Each> {
        let frames = now.frames.checked_sub(before.frames).filter(|&n| n > 0)? as f32;
        let each = |a: u64, b: u64| b.saturating_sub(a) as f32 / frames;
        let mut held: [f32; KINDS] = std::array::from_fn(|i| each(before.held[i], now.held[i]) / 1000.0);
        held[On::Mapping as usize] = (held[On::Mapping as usize] - held[On::Heaps as usize]).max(0.0);
        Some(Each { draws: each(before.draws, now.draws), held })
    }
}

fn reconstruction(state: &State) -> (&'static str, bool) {
    match state {
        State::Off => ("", false),
        State::Waits => (" + RR waits", false),
        State::Makes => (" + RR", false),
        State::Filtered { next: true } => (" + RR (restart)", true),
        State::Filtered { next: false } => (" + RR (filtered)", true),
        State::Not(_) => (", no RR", true),
    }
}

fn vrs_badge() -> Option<&'static str> {
    match render::vrs::mode_label() {
        "" | "Off" | "N/A" => None,
        "Safe" => Some("VRS Safe"),
        "2x1" | "Steady2x1" => Some("VRS 2x1"),
        "Full" => Some("VRS Full"),
        other => {
            if other.eq_ignore_ascii_case("off") || other.eq_ignore_ascii_case("n/a") {
                None
            } else {
                Some("VRS")
            }
        }
    }
}

fn build_pools(used: u64, kept: &Kept, pal: &Palette) -> Vec<(String, u64, Colour)> {
    let cols = muted_pool_palette(pal);
    let mut all = vec![
        ("Files".to_owned(), kept.files, cols[0]),
        ("Textures".to_owned(), kept.drawn, cols[1]),
        ("Buffers".to_owned(), kept.buffers, cols[2]),
        ("Kept".to_owned(), kept.later, cols[3]),
        ("Space".to_owned(), kept.free, cols[4]),
    ];
    let named: u64 = all.iter().map(|p| p.1).sum();
    if used > named + (64 << 20) {
        all.push(("Driver".to_owned(), used - named, pal.muted));
    }
    all.retain(|p| p.1 >= (16 << 20));
    all.sort_by_key(|p| std::cmp::Reverse(p.1));
    all
}

fn count_hitches(samples: &[f32]) -> u32 {
    if samples.len() < 8 {
        return 0;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f32::total_cmp);
    let median = sorted[sorted.len() / 2].max(1.0);
    samples.iter().filter(|&&ms| ms > median * 1.5).count() as u32
}

/// What a rendered HUD pane was painted from.
#[derive(Clone, Debug, PartialEq)]
enum Says {
    Little(Said),
    Bar(bar::Bar),
    Deck(HudSnapshot),
    Pro(HudSnapshot),
}

/// Cached overlay state owned by the `pc-panels` thread.
#[derive(Default)]
pub(super) struct Overlay {
    counted: Option<Counted>,
    each: Option<Each>,
    sampled: Option<Instant>,
    cost: f32,
    before: Option<(Says, Look, [u32; 2], u32, u64, u64, Arc<Pane>)>,
    failed: bool,
}

impl Overlay {
    /// Produces the cached or freshly painted [`Pane`] for the current F9 tier.
    pub(super) fn pane(&mut self, numbers: &Figures, how: u8, picture: [u32; 2], now: Instant) -> Option<Arc<Pane>> {
        let (began, look) = (Instant::now(), look::now());
        let says = match how {
            ALL => Says::Pro(self.snapshot(numbers, picture, now, &look)),
            MEDIUM => Says::Deck(self.snapshot(numbers, picture, now, &look)),
            BAR => {
                let snap = self.snapshot(numbers, picture, now, &look);
                Says::Bar(bar::Bar::from_hud(&snap, look.has(Part::Graphs), look.has(Part::Warm)))
            }
            _ => {
                let snap = self.snapshot(numbers, picture, now, &look);
                Says::Little(Said::from_hud(&snap, look.detail))
            }
        };
        let pane = self.painted(says, look, picture, settings::panel_scale(), !settings::panel_left());
        if let (true, Some(ms)) = (how == ALL, numbers.frame) {
            let cost = began.elapsed().as_micros() as f32 * ms / EVERY.as_millis() as f32;
            self.cost += SMOOTH * (cost - self.cost);
        }
        match pane {
            Ok(pane) => Some(pane),
            Err(why) => {
                if !std::mem::replace(&mut self.failed, true) {
                    tracing::warn!("panels: the figures: {why}");
                }
                None
            }
        }
    }

    fn snapshot(&mut self, numbers: &Figures, size: [u32; 2], now: Instant, look: &Look) -> HudSnapshot {
        let (card, memory, counted) = (render::figures::memory(), Memory::now(), render::figures::counted());
        if self.sampled.is_none_or(|at| now.saturating_duration_since(at) >= EVERY * 9 / 10) {
            self.sampled = Some(now);
            let new = self.counted.replace(counted).and_then(|before| Each::between(&before, &counted));
            self.each = match (self.each, new) {
                (Some(old), Some(new)) => Some(Each {
                    held: std::array::from_fn(|i| old.held[i] + SMOOTH * (new.held[i] - old.held[i])),
                    ..new
                }),
                (old, new) => new.or(old),
            };
        }

        let pal = carbon::current();
        let made: Made = render::figures::made(size);
        let kept = render::figures::kept();
        let moved_out_bytes = crate::render::strayed::bytes();

        let frame_ms = numbers.frame.filter(|&ms| ms > 0.05).unwrap_or(0.0);
        let fps = if frame_ms > 0.05 { 1000.0 / frame_ms } else { 0.0 };
        let counted_enough = numbers.last.len() >= ENOUGH;
        let (low1_ms, low01_ms) = match numbers.slow.filter(|_| counted_enough) {
            Some([l1, l01, _]) => (Some(l1), Some(l01)),
            None => (None, None),
        };
        let sparkline = if numbers.last.len() > HISTORY {
            numbers.last[numbers.last.len() - HISTORY..].to_vec()
        } else {
            numbers.last.clone()
        };
        let hitch_count = count_hitches(&numbers.last);

        let (rays_text, rr_warning) = reconstruction(&made.reconstruction);
        let up_name = made.upscaler.map_or("Title's own", |(name, _)| name);
        let upscaler_badge = made.upscaler.map_or_else(String::new, |(name, _)| name.to_owned());
        let upscaler_rr = format!("{up_name}{rays_text}");
        let fg_badge = numbers.shown.map(|n| format!("FG {n}"));
        let vrs = vrs_badge();

        let reflex_label = ["Off", "On", "On + boost", "Rests (XeSS)"]
            [usize::from(made.reflex.min(render::reflex::RESTING))]
            .to_owned();

        let vram = card.map(|[[used, budget], _]| {
            let target = (budget * 94 / 100).max(used.min(budget));
            (used, target, budget)
        });
        let shared_vram = card.map(|[_, [sh_used, sh_bud]]| (sh_used, sh_bud));
        let pools = vram.map_or_else(Vec::new, |(used, _, _)| build_pools(used, &kept, &pal));

        let draws_per_frame = self.each.map(|e| e.draws);
        let card_wait_ms = self.each.map(|e| e.held[On::Card as usize] / 1000.0);
        let idle_or_reflex_ms = render::reflex::holds();
        let bound = classify_bound(fps, numbers.card, card_wait_ms, draws_per_frame, vram, moved_out_bytes, shared_vram);

        let gpu_temp_c = if look.has(Part::Warm) {
            match temps::gpu() {
                temps::Reading::Celsius(c) => Some(c),
                _ => None,
            }
        } else {
            None
        };

        let cache = render::host_cache::stats();
        let host_cache = (cache.limit > 0 || cache.used > 0 || cache.entries > 0).then_some(HostCacheInfo {
            used: cache.used,
            limit: cache.limit,
            saved: cache.saved,
            restores: cache.restores,
            errors: cache.errors,
        });

        let (commit_bytes, ram_used_bytes, ram_total_bytes) = match memory {
            Some(m) => (m.committed, Some(m.all.saturating_sub(m.free)), Some(m.all)),
            None => (0, None, None),
        };

        HudSnapshot {
            fps,
            screen_fps: numbers.shown.map(|n| n as f32),
            frame_ms,
            low1_ms,
            low01_ms,
            counted: counted_enough,
            hitch_count,
            sparkline,
            upscaler_badge,
            fg_badge,
            vrs_badge: vrs,
            upscaler_rr,
            rr_warning,
            reflex_label,
            ray_tracing: made.rays,
            gpu_busy_pct: numbers.card,
            cpu_pct: numbers.processor.map(|p| p[1]),
            draws_per_frame,
            card_wait_ms,
            idle_ms: None,
            idle_or_reflex_ms,
            bound,
            gpu_temp_c,
            gpu_power_w: None,
            gpu_clock_mhz: None,
            mem_clock_mhz: None,
            commit_bytes,
            ram_used_bytes,
            ram_total_bytes,
            vram,
            pools,
            shared_vram,
            moved_out_bytes,
            host_cache,
            pcie_lanes_warn: temps::few_lanes(),
            console_model: crate::system::model().trim_start_matches("Xbox ").to_owned(),
            pipelines_ready: counted.pipelines,
            pipelines_compiling: numbers.waiting,
            specs: specs::lines(memory.map_or(0, |m| m.all)),
            cost_us: self.cost,
        }
    }

    /// Paints `says` for `picture` at `scale`, reusing the cached [`Pane`] unless inputs,
    /// `theme::epoch()`, or `look::epoch()` changed.
    fn painted(&mut self, says: Says, mut look: Look, picture: [u32; 2], scale: f32, right: bool) -> Result<Arc<Pane>, String> {
        let [width, height] = picture;
        let percent = (scale * 100.0).round() as u32;
        let corner = look.corner.unwrap_or([right, false]);
        look.corner = Some(corner);
        let theme_epoch = carbon::epoch();
        let look_epoch = look::epoch();
        if let Some((said, looked, over, large, te, le, pane)) = &self.before
            && (said, looked, over, large, te, le) == (&says, &look, &picture, &percent, &theme_epoch, &look_epoch)
        {
            return Ok(pane.clone());
        }

        let margin = (14 * height).div_ceil(941);
        let usual = look.percent.unwrap_or_else(|| draw::scale_for(height));
        let wanted = ((usual as f32) * scale).round().max(40.0) as u32;
        let room = [width, height].map(|n| n.saturating_sub(2 * margin));

        let (size, texels) = match &says {
            Says::Little(said) => said.paint(wanted, &look.ground())?,
            Says::Bar(bar) => bar.paint(wanted, &look.ground(), width)?,
            Says::Deck(snap) => {
                let fit = stats::fit_pct(snap, false, &look, wanted, room);
                stats::paint(snap, false, &look, fit, &look.ground())?
            }
            Says::Pro(snap) => {
                let fit = stats::fit_pct(snap, true, &look, wanted, room);
                stats::paint(snap, true, &look, fit, &look.whole_ground())?
            }
        };

        let at = if matches!(says, Says::Bar(_)) {
            let free_x = picture[0].saturating_sub(size[0]);
            let free_y = picture[1].saturating_sub(size[1]);
            [free_x / 2, if corner[1] { free_y.saturating_sub(margin) } else { margin.min(free_y) }]
        } else {
            std::array::from_fn(|i| {
                let free = picture[i].saturating_sub(size[i]);
                if corner[i] { free.saturating_sub(margin) } else { margin.min(free) }
            })
        };

        let pane = Arc::new(Pane { at, size, texels });
        self.before = Some((says, look, picture, percent, theme_epoch, look_epoch, pane.clone()));
        Ok(pane)
    }
}

#[cfg(test)]
mod tests;
