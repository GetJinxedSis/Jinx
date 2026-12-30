//! Rich `frame-report`-grade telemetry parser for Jinx `play*.log` and VISE `vise.log` files.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Local;
use serde::Serialize;

use crate::JinxConfig;

const DEFAULT_TAIL_LINES: usize = 400;
const MAX_TAIL_LINES: usize = 1000;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VramCensus {
    pub dxgi_local_mb: u64,
    pub dxgi_budget_mb: u64,
    pub dxgi_shared_mb: u64,
    pub dxgi_shared_budget_mb: u64,
    pub layer_card_mb: u64,
    pub unnamed_card_mb: u64,
    pub free_card_mb: u64,
    pub streamed_textures_mb: u64,
    pub geometry_pieces_mb: u64,
    pub texture_objects_mb: u64,
    pub alias_pool_mb: u64,
    pub title_copies_mb: u64,
    pub fed_graphics_heap_mb: u64,
    pub ray_tracing_mb: u64,
    pub bind_scratch_mb: u64,
    pub sharpening_mb: u64,
    pub frame_generation_mb: u64,
    pub rt_ds_mb: u64,
    pub uav_mb: u64,
    pub srv_mb: u64,
    pub twin_mb: u64,
    pub texheap_pooled_mb: u64,
    pub texheap_taken_mb: u64,
    pub texheap_frag_mb: u64,
    pub texheap_empty_mb: u64,
    pub kept_mips_mb: u64,
    pub retired_wait: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VramSeriesPoint {
    pub index: usize,
    pub label: String,
    pub used_mb: u64,
    pub budget_mb: u64,
    pub shared_mb: u64,
    pub over_budget: bool,
    pub refusal_spike: bool,
    pub is_gameplay: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfSeriesPoint {
    pub index: usize,
    pub label: String,
    pub fps: f64,
    pub gap_ms: f64,
    pub submit_span_ms: Option<f64>,
    pub max_submit_ms: Option<f64>,
    pub is_gameplay: bool,
    pub prep_ms: Option<f64>,
    pub draws: Option<u64>,
    pub gpu_busy_pct: Option<f64>,
    pub present_p95_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawDensityBucket {
    pub id: String,
    pub label: String,
    pub windows: usize,
    pub fps_med: f64,
    pub ms_med: f64,
    pub ms_p90: f64,
    pub prep_med_ms: f64,
    pub prep_p90_ms: f64,
    pub gpu_busy_med_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryRunSummary {
    pub file_name: String,
    pub file_path: String,
    pub modified: String,
    pub size_kb: u64,
    pub line_count: usize,
    pub duration_label: Option<String>,
    pub gameplay_start_label: Option<String>,
    pub intro_census_count: usize,
    pub gameplay_census_count: usize,
    pub intro_perf_count: usize,
    pub gameplay_perf_count: usize,
    pub dxgi_budget_mb: Option<u64>,
    pub dxgi_local_avg_mb: Option<f64>,
    pub dxgi_local_peak_mb: Option<u64>,
    pub dxgi_local_avg_gameplay_mb: Option<f64>,
    pub dxgi_local_peak_gameplay_mb: Option<u64>,
    pub dxgi_local_med_gameplay_mb: Option<u64>,
    pub unnamed_card_med_gameplay_mb: Option<u64>,
    pub dxgi_local_last_mb: Option<u64>,
    pub dxgi_shared_last_mb: Option<u64>,
    pub dxgi_shared_budget_mb: Option<u64>,
    pub stream_budget_from_mb: Option<u64>,
    pub stream_budget_to_mb: Option<u64>,
    pub stream_used_last_mb: Option<f64>,
    pub stream_cpu_mb: Option<f64>,
    pub stream_gpu_mb: Option<f64>,
    pub stream_other_mb: Option<f64>,
    pub over_budget_count: usize,
    pub compaction_refused_count: usize,
    pub stream_refusals: u64,
    pub stream_refusal_mb: f64,
    pub avg_fps: Option<f64>,
    pub min_fps: Option<f64>,
    pub avg_fps_gameplay: Option<f64>,
    pub min_fps_gameplay: Option<f64>,
    pub avg_gap_ms: Option<f64>,
    pub avg_gap_ms_gameplay: Option<f64>,
    pub avg_submit_span_ms: Option<f64>,
    pub avg_submit_span_ms_gameplay: Option<f64>,
    pub avg_max_submit_ms: Option<f64>,
    pub avg_max_submit_ms_gameplay: Option<f64>,
    pub present_p50_ms: Option<f64>,
    pub present_p95_ms: Option<f64>,
    pub present_p99_ms: Option<f64>,
    pub present_longest_ms: Option<f64>,
    pub present_jitter_p50_ms: Option<f64>,
    pub present_jitter_p95_ms: Option<f64>,
    pub frame_fps_med_gameplay: Option<f64>,
    pub frame_ms_med_gameplay: Option<f64>,
    pub frame_ms_p90_gameplay: Option<f64>,
    pub prep_ms_med_gameplay: Option<f64>,
    pub prep_ms_p90_gameplay: Option<f64>,
    pub draws_med_gameplay: Option<f64>,
    pub gpu_busy_med_pct: Option<f64>,
    pub gpu_idle_med_ms: Option<f64>,
    pub gpu_behind_us_med_ms: Option<f64>,
    pub gpu_behind_us_p90_ms: Option<f64>,
    pub gpu_stood_med_ms: Option<f64>,
    pub flight_to_phases_med_ms: Option<f64>,
    pub flight_submit_span_med_ms: Option<f64>,
    pub flight_present_med_ms: Option<f64>,
    pub submit_ahead_active: bool,
    pub submit_ahead_submits_avg: Option<f64>,
    pub submit_ahead_detach_ms: Option<f64>,
    pub submit_ahead_worker_ms: Option<f64>,
    pub submit_ahead_drain_ms: Option<f64>,
    pub dstorage_slow_reads: u64,
    pub dstorage_longest_wait_ms: Option<f64>,
    pub residency_reclaim_cycles: u64,
    pub residency_reclaim_mb: u64,
    pub commit_growth_info: Option<String>,
    pub streamline_slow_frame_warns: usize,
    pub streamline_oom_warns: usize,
    pub draw_buckets: Vec<DrawDensityBucket>,
    pub last_census: Option<VramCensus>,
    pub vram_series: Vec<VramSeriesPoint>,
    pub perf_series: Vec<PerfSeriesPoint>,
    pub vise_version: Option<String>,
    pub vise_warn_count: usize,
    pub vise_error_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryLogResponse {
    pub source: String,
    pub path: String,
    pub found: bool,
    pub total_lines: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct FrameSummaryParsed {
    pub fps: f64,
    pub ms: f64,
    pub prep_ms: Option<f64>,
    pub draws: u64,
    pub gpu_busy_pct: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PresentIntervalsParsed {
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: Option<f64>,
    pub longest_ms: f64,
    pub jitter_p50_ms: Option<f64>,
    pub jitter_p95_ms: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct CardClockParsed {
    idle_ms: f64,
    busy_pct: Option<f64>,
    behind_us_ms: Option<f64>,
    stood_ms: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct SubmitAheadParsed {
    submits: f64,
    detach_ms: f64,
    worker_ms: f64,
    drain_ms: f64,
}

pub(crate) fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for ch in chars.by_ref() {
                if ('@'..='~').contains(&ch) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn extract_num(haystack: &str, key: &str) -> Option<f64> {
    let idx = haystack.find(key)?;
    let rest = haystack[idx + key.len()..].trim_start();
    let num_str: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if num_str.is_empty() {
        return None;
    }
    num_str.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn extract_num_before(haystack: &str, suffix: &str) -> Option<f64> {
    let idx = haystack.find(suffix)?;
    let prefix = haystack[..idx].trim_end();
    let rev: String = prefix
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if rev.is_empty() {
        return None;
    }
    let forward: String = rev.chars().rev().collect();
    forward.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn extract_u64(haystack: &str, key: &str) -> Option<u64> {
    extract_num(haystack, key).map(|v| v.round() as u64)
}

fn extract_pair_mb(haystack: &str, key: &str) -> Option<(u64, u64)> {
    let idx = haystack.find(key)?;
    let rest = haystack[idx + key.len()..].trim_start();
    let slash = rest.find('/')?;
    let a: String = rest[..slash]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let b: String = rest[slash + 1..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn extract_timestamp_hms(line: &str) -> Option<String> {
    let t_idx = line.find('T')?;
    if t_idx + 9 <= line.len() {
        let hms = &line[t_idx + 1..t_idx + 9];
        if hms.as_bytes().get(2) == Some(&b':') && hms.as_bytes().get(5) == Some(&b':') {
            return Some(hms.to_owned());
        }
    }
    None
}

fn parse_hms_seconds(hms: &str) -> Option<u32> {
    let mut parts = hms.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let s: u32 = parts.next()?.parse().ok()?;
    Some(h * 3600 + m * 60 + s)
}

fn percentile_f64(values: &[f64], p: f64) -> Option<f64> {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 1 {
        return Some(sorted[0]);
    }
    let pos = p.clamp(0.0, 1.0) * (n - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        Some(sorted[lo])
    } else {
        let frac = pos - lo as f64;
        Some(sorted[lo] + (sorted[hi] - sorted[lo]) * frac)
    }
}

fn median_u64(values: &[u64]) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        Some(sorted[mid])
    } else {
        Some((sorted[mid - 1] + sorted[mid]) / 2)
    }
}

fn mean_f64(values: &[f64]) -> Option<f64> {
    let mut sum = 0.0;
    let mut n = 0usize;
    for &v in values {
        if v.is_finite() {
            sum += v;
            n += 1;
        }
    }
    if n > 0 { Some(sum / n as f64) } else { None }
}

/// Parses `host.rs:23673` main frame summary line:
/// `17.3 fps, 57.7 ms/frame (5.1 ms preparing: ...), 5253 draws/frame; dropped per frame: ...; the card about 82% busy`
pub(crate) fn parse_frame_summary_line(line: &str) -> Option<FrameSummaryParsed> {
    if !line.contains("ms/frame") || !line.contains("draws/frame") {
        return None;
    }
    let fps = extract_num_before(line, " fps,")?;
    let ms = extract_num_before(line, " ms/frame")?;
    let draws = extract_num_before(line, " draws/frame")?.round() as u64;
    let prep_ms = extract_num_before(line, " ms preparing");
    let gpu_busy_pct = extract_num(line, "the card about ");
    Some(FrameSummaryParsed {
        fps,
        ms,
        prep_ms,
        draws,
        gpu_busy_pct,
    })
}

/// Parses `host.rs:18866` present intervals line:
/// `times between presents over 120 frames: shortest 32.1 ms, median 55.9, 95th percentile 69.4, 99th 78.4, longest 124.5; change from one to the next: median 5.0 ms, 95th percentile 14.2, largest 41.3`
pub(crate) fn parse_present_intervals_line(line: &str) -> Option<PresentIntervalsParsed> {
    if !line.contains("times between presents over ") {
        return None;
    }
    let (head, tail) = match line.split_once("change from one to the next:") {
        Some((a, b)) => (a, Some(b)),
        None => (line, None),
    };
    let p50_ms = extract_num(head, "median ")?;
    let p95_ms = extract_num(head, "95th percentile ")?;
    let p99_ms = extract_num(head, "99th ");
    let longest_ms = extract_num(head, "longest ")?;
    let jitter_p50_ms = tail.and_then(|t| extract_num(t, "median "));
    let jitter_p95_ms = tail.and_then(|t| extract_num(t, "95th percentile "));
    Some(PresentIntervalsParsed {
        p50_ms,
        p95_ms,
        p99_ms,
        longest_ms,
        jitter_p50_ms,
        jitter_p95_ms,
    })
}

/// Parses `host.rs:2174` card clock line OR Native `hooks.rs` graphics queue work/idle line.
fn parse_card_clock_line(line: &str) -> Option<CardClockParsed> {
    if line.contains("the card's clock per frame:") {
        let idle_ms = extract_num(line, "nothing of ours queued ")?;
        let busy_pct = extract_num(line, "the card about ");
        let behind_us_ms = extract_num_before(line, " ms of that while the submitting thread was working");
        let stood_ms = extract_num(line, "stood waiting for the card ");
        return Some(CardClockParsed {
            idle_ms,
            busy_pct,
            behind_us_ms,
            stood_ms,
        });
    }
    // Native PC Engine:
    // `PC renderer: the card worked 33.6 ms for a frame on the graphics queue (62 frames looked at); between lists it stood 3.9 ms (4.3 at once) with a list there and nothing of ours to wait for, 0.1 ms (3.9 at once) behind memory, 10.4 ms (24.3 at once) with no list there`
    if line.contains("the card worked ") && line.contains("between lists it stood ") {
        let work_ms = extract_num(line, "the card worked ")?;
        let wait_ours_ms = extract_num(line, "between lists it stood ").unwrap_or(0.0);
        let mem_ms = line
            .split_once("nothing of ours to wait for, ")
            .and_then(|(_, rest)| rest.split_once(" ms"))
            .and_then(|(n, _)| n.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let no_list_ms = line
            .split_once("behind memory, ")
            .and_then(|(_, rest)| rest.split_once(" ms"))
            .and_then(|(n, _)| n.trim().parse::<f64>().ok())
            .unwrap_or(0.0);
        let idle_ms = wait_ours_ms + mem_ms + no_list_ms;
        let total = work_ms + idle_ms;
        let busy_pct = (total > 0.0).then_some((work_ms / total) * 100.0);
        return Some(CardClockParsed {
            idle_ms,
            busy_pct,
            behind_us_ms: Some(wait_ours_ms),
            stood_ms: Some(mem_ms),
        });
    }
    None
}

/// Parses Native `darner_gpu::host: card memory: ...` line including shared RAM.
fn parse_native_card_memory_line(line: &str) -> Option<(u64, u64, u64)> {
    if !line.contains("the card's own in use ") {
        return None;
    }
    let used = extract_u64(line, "the card's own in use ")?;
    let budget = extract_u64(line, "of a budget of ")?;
    let shared = extract_u64(line, "shared with the card in use ").unwrap_or(0);
    Some((used, budget, shared))
}

/// Parses `submitahead.rs:542` periodic submit-ahead summary line.
fn parse_submit_ahead_line(line: &str) -> Option<SubmitAheadParsed> {
    let idx = line.find("submit ahead:")?;
    let rest = &line[idx + "submit ahead:".len()..];
    let submits = extract_num_before(rest, " submits")?;
    let detach_ms = extract_num(rest, "detach ")?;
    let worker_ms = extract_num(rest, "worker ")?;
    let drain_ms = extract_num(rest, "drain ")?;
    Some(SubmitAheadParsed {
        submits,
        detach_ms,
        worker_ms,
        drain_ms,
    })
}

/// Parses `host.rs:2190` live card memory line OR `vram_census:` `dxgi_local=USED/BUDGET`.
pub(crate) fn parse_live_vram_pair(line: &str) -> Option<(u64, u64)> {
    if let Some(pair) = extract_pair_mb(line, "dxgi_local=") {
        return Some(pair);
    }
    if line.contains("the card's own in use ") {
        let used = extract_u64(line, "the card's own in use ")?;
        let budget = extract_u64(line, "of a budget of ")?;
        return Some((used, budget));
    }
    None
}

/// Verified against real play.log / play-1.log / play-2.log ramp-up:
/// 2D intro/menu stays at geometry=0..9MB, ray_tracing=0MB, rt_ds=64..97MB;
/// 3D gameplay jumps immediately to geometry>=567MB, ray_tracing>=72MB, rt_ds>=345MB.
fn is_3d_gameplay_census(c: &VramCensus) -> bool {
    c.geometry_pieces_mb >= 64
        || c.ray_tracing_mb >= 16
        || (c.streamed_textures_mb >= 350 && c.rt_ds_mb >= 180)
}

fn parse_vram_census(line: &str) -> Option<VramCensus> {
    if !line.contains("vram_census:") {
        return None;
    }
    let (dxgi_local_mb, dxgi_budget_mb) = extract_pair_mb(line, "dxgi_local=")?;
    let (dxgi_shared_mb, dxgi_shared_budget_mb) =
        extract_pair_mb(line, "dxgi_shared=").unwrap_or((0, 0));

    Some(VramCensus {
        dxgi_local_mb,
        dxgi_budget_mb,
        dxgi_shared_mb,
        dxgi_shared_budget_mb,
        layer_card_mb: extract_u64(line, "layer_card=").unwrap_or(0),
        unnamed_card_mb: extract_u64(line, "unnamed_card=").unwrap_or(0),
        free_card_mb: extract_u64(line, "free_card=").unwrap_or(0),
        streamed_textures_mb: extract_u64(line, "streamed textures=").unwrap_or(0),
        geometry_pieces_mb: extract_u64(line, "geometry pieces=").unwrap_or(0),
        texture_objects_mb: extract_u64(line, "texture objects=").unwrap_or(0),
        alias_pool_mb: extract_u64(line, "alias pool, shared=").unwrap_or(0),
        title_copies_mb: extract_u64(line, "title memory copies=").unwrap_or(0),
        fed_graphics_heap_mb: extract_u64(line, "fed graphics heap=").unwrap_or(0),
        ray_tracing_mb: extract_u64(line, "ray tracing=").unwrap_or(0),
        bind_scratch_mb: extract_u64(line, "bind scratch, tables=").unwrap_or(0),
        sharpening_mb: extract_u64(line, "sharpening=").unwrap_or(0),
        frame_generation_mb: extract_u64(line, "frame generation=").unwrap_or(0),
        rt_ds_mb: extract_u64(line, "rt_ds=").unwrap_or(0),
        uav_mb: extract_u64(line, "uav=").unwrap_or(0),
        srv_mb: extract_u64(line, "srv=").unwrap_or(0),
        twin_mb: extract_u64(line, "twin=").unwrap_or(0),
        texheap_pooled_mb: extract_u64(line, "pooled=").unwrap_or(0),
        texheap_taken_mb: extract_u64(line, "taken=").unwrap_or(0),
        texheap_frag_mb: extract_u64(line, "frag=").unwrap_or(0),
        texheap_empty_mb: extract_u64(line, "empty=").unwrap_or(0),
        kept_mips_mb: extract_u64(line, "kept_mips=").unwrap_or(0),
        retired_wait: extract_u64(line, "retired_wait=").unwrap_or(0),
    })
}

fn read_vise_summary(cfg: &JinxConfig) -> (Option<String>, usize, usize) {
    let p = Path::new(&cfg.runtime_dir)
        .join("bin")
        .join("vise")
        .join("vise.log");
    let Ok(raw) = fs::read_to_string(p) else {
        return (None, 0, 0);
    };
    let mut ver = None;
    let mut warns = 0usize;
    let mut errs = 0usize;
    for line in raw.lines() {
        if ver.is_none() && line.contains("version=") {
            if let Some(idx) = line.find("version=") {
                let tok: String = line[idx + 8..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if !tok.is_empty() {
                    ver = Some(tok);
                }
            }
        }
        if line.contains("[WARN]") {
            warns += 1;
        }
        if line.contains("[ERROR]") || line.contains("[FATAL]") {
            errs += 1;
        }
    }
    (ver, warns, errs)
}

#[derive(Default)]
struct BucketAccum {
    fps: Vec<f64>,
    ms: Vec<f64>,
    prep: Vec<f64>,
    busy: Vec<f64>,
}

fn parse_play_log_str(
    raw: &str,
    file_name: String,
    file_path: String,
    modified: String,
    size_kb: u64,
    vise_info: &(Option<String>, usize, usize),
) -> TelemetryRunSummary {
    let mut line_count = 0usize;
    let mut first_hms: Option<String> = None;
    let mut last_hms: Option<String> = None;
    let mut dxgi_budget_mb: Option<u64> = None;
    let mut dxgi_last: Option<u64> = None;
    let mut shared_last: Option<u64> = None;
    let mut shared_budget: Option<u64> = None;

    let mut stream_budget_from_mb: Option<u64> = None;
    let mut stream_budget_to_mb: Option<u64> = None;
    let mut stream_used_last_mb: Option<f64> = None;
    let mut stream_cpu_mb: Option<f64> = None;
    let mut stream_gpu_mb: Option<f64> = None;
    let mut stream_other_mb: Option<f64> = None;

    let mut over_budget_count = 0usize;
    let mut compaction_refused_count = 0usize;
    let mut stream_refusals: u64 = 0;
    let mut stream_refusal_mb: f64 = 0.0;

    let mut last_census: Option<VramCensus> = None;
    let mut vram_series: Vec<VramSeriesPoint> = Vec::new();
    let mut perf_series: Vec<PerfSeriesPoint> = Vec::new();
    let mut pending_refusal_spike = false;
    let mut gameplay_started = false;
    let mut gameplay_start_label: Option<String> = None;

    // Rich Batch 1–8 accumulators
    let mut gp_dxgi_local: Vec<u64> = Vec::new();
    let mut gp_unnamed_card: Vec<u64> = Vec::new();

    let mut pres_p50: Vec<f64> = Vec::new();
    let mut pres_p95: Vec<f64> = Vec::new();
    let mut pres_p99: Vec<f64> = Vec::new();
    let mut pres_longest_max: Option<f64> = None;
    let mut pres_j50: Vec<f64> = Vec::new();
    let mut pres_j95: Vec<f64> = Vec::new();

    let mut gp_fps: Vec<f64> = Vec::new();
    let mut gp_ms: Vec<f64> = Vec::new();
    let mut gp_prep: Vec<f64> = Vec::new();
    let mut gp_draws: Vec<f64> = Vec::new();

    let mut clk_busy: Vec<f64> = Vec::new();
    let mut clk_idle: Vec<f64> = Vec::new();
    let mut clk_behind: Vec<f64> = Vec::new();
    let mut clk_stood: Vec<f64> = Vec::new();

    let mut fl_to_phases: Vec<f64> = Vec::new();
    let mut fl_submit_span: Vec<f64> = Vec::new();
    let mut fl_present: Vec<f64> = Vec::new();

    let mut sa_submits: Vec<f64> = Vec::new();
    let mut sa_detach: Vec<f64> = Vec::new();
    let mut sa_worker: Vec<f64> = Vec::new();
    let mut sa_drain: Vec<f64> = Vec::new();

    let mut dstorage_slow_reads: u64 = 0;
    let mut dstorage_longest_wait_ms: Option<f64> = None;
    let mut residency_reclaim_cycles: u64 = 0;
    let mut residency_reclaim_mb: u64 = 0;
    let mut commit_growth_info: Option<String> = None;
    let mut streamline_slow_frame_warns: usize = 0;
    let mut streamline_oom_warns: usize = 0;

    // 4 draw-density buckets: [light 0.5k-2.5k, medium 2.5k-5k, heavy 5k-7.5k, extreme 7.5k+]
    let mut buckets: [BucketAccum; 4] = Default::default();

    // Window-local state to enrich aligned PerfSeriesPoints
    let mut pending_p95: Option<f64> = None;
    let mut pending_jitter: Option<f64> = None;
    let mut pending_busy: Option<f64> = None;
    let mut saw_flight_in_window = false;

    for raw_line in raw.lines() {
        line_count += 1;
        let line = strip_ansi(raw_line);
        if let Some(hms) = extract_timestamp_hms(&line) {
            if first_hms.is_none() {
                first_hms = Some(hms.clone());
            }
            last_hms = Some(hms);
        }

        if line.contains("OVER_BUDGET") {
            over_budget_count += 1;
        }
        if line.contains("compaction refused") {
            compaction_refused_count += 1;
        }
        if line.contains("Streamline") || line.contains("[streamline]") {
            let lc = line.to_ascii_lowercase();
            if lc.contains(">100")
                || lc.contains("> 100")
                || lc.contains("over 100")
                || lc.contains("slow frame")
                || lc.contains("multiple presents")
            {
                streamline_slow_frame_warns += 1;
            }
            if line.contains("eWarnOutOfVRAM") {
                streamline_oom_warns += 1;
            }
        }
        if line.contains("dstorage waits:") {
            if let Some(old) = extract_num_before(&line, " waited >=") {
                dstorage_slow_reads = dstorage_slow_reads.saturating_add(old.round() as u64);
            }
            if let Some(longest) = extract_num(&line, "longest ") {
                dstorage_longest_wait_ms =
                    Some(dstorage_longest_wait_ms.map_or(longest, |m| m.max(longest)));
            }
        }
        if line.contains("residency reclaim: refreshed spilled VRAM heap priorities") {
            if let Some(c) = extract_u64(&line, "cycles=") {
                residency_reclaim_cycles = residency_reclaim_cycles.max(c);
            } else {
                residency_reclaim_cycles += 1;
            }
            if let Some(mb) = extract_u64(&line, "mb=") {
                residency_reclaim_mb = residency_reclaim_mb.saturating_add(mb);
            }
        }
        if commit_growth_info.is_none()
            && line.contains("commit guard: counting Windows pagefile growth headroom")
        {
            let pf = line
                .find("pagefiles=")
                .and_then(|i| {
                    let s = &line[i + "pagefiles=".len()..];
                    s.find(']').map(|end| s[..=end].to_owned())
                });
            let lim = extract_u64(&line, "commit_limit_mib=");
            commit_growth_info = Some(match (pf, lim) {
                (Some(p), Some(l)) => format!("{p} (limit {l} MiB)"),
                (Some(p), None) => p,
                (None, Some(l)) => format!("Active (limit {l} MiB)"),
                (None, None) => "Active".to_owned(),
            });
        }

        if let Some(idx) = line.find("pool budget lowered from ") {
            let rest = &line[idx + "pool budget lowered from ".len()..];
            let from_s: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Some(to_idx) = rest.find("to ") {
                let to_s: String = rest[to_idx + 3..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect();
                stream_budget_from_mb = from_s.parse().ok();
                stream_budget_to_mb = to_s.parse().ok();
            }
        }
        if line.contains("streamed memory:") && line.contains("refusals of") {
            pending_refusal_spike = true;
            if let Some(n) = extract_u64(&line, "streamed memory:") {
                stream_refusals = stream_refusals.max(n);
            }
            if let Some(mb) = extract_num(&line, "refusals of") {
                stream_refusal_mb = stream_refusal_mb.max(mb);
            }
            if let Some(used) = extract_num(&line, "in use ") {
                stream_used_last_mb = Some(used);
            }
            if let Some(c) = extract_num(&line, "cpu=") {
                stream_cpu_mb = Some(c);
            }
            if let Some(g) = extract_num(&line, "gpu=") {
                stream_gpu_mb = Some(g);
            }
            if let Some(o) = extract_num(&line, "other=") {
                stream_other_mb = Some(o);
            }
        }

        if let Some(c) = parse_vram_census(&line) {
            if !gameplay_started && is_3d_gameplay_census(&c) {
                gameplay_started = true;
                gameplay_start_label = last_hms.clone();
            }
            if gameplay_started {
                gp_dxgi_local.push(c.dxgi_local_mb);
                if c.unnamed_card_mb > 0 {
                    gp_unnamed_card.push(c.unnamed_card_mb);
                }
            }
            dxgi_budget_mb = Some(c.dxgi_budget_mb);
            dxgi_last = Some(c.dxgi_local_mb);
            shared_last = Some(c.dxgi_shared_mb);
            shared_budget = Some(c.dxgi_shared_budget_mb);
            let label = last_hms
                .clone()
                .unwrap_or_else(|| format!("#{}", vram_series.len() + 1));
            vram_series.push(VramSeriesPoint {
                index: vram_series.len() + 1,
                label,
                used_mb: c.dxgi_local_mb,
                budget_mb: c.dxgi_budget_mb,
                shared_mb: c.dxgi_shared_mb,
                over_budget: c.dxgi_budget_mb > 0 && c.dxgi_local_mb > c.dxgi_budget_mb,
                refusal_spike: pending_refusal_spike,
                is_gameplay: gameplay_started,
            });
            pending_refusal_spike = false;
            last_census = Some(c);
        } else if last_census.is_none() {
            // Native PC Engine emits `card memory: the card's own in use X MB of a budget of Y MB, the PC's shared with the card in use Z MB`
            // without a Classic `vram_census:` breakdown.
            if let Some((used_mb, budget_mb, shared_mb)) = parse_native_card_memory_line(&line) {
                if gameplay_started {
                    gp_dxgi_local.push(used_mb);
                }
                dxgi_budget_mb = Some(budget_mb);
                dxgi_last = Some(used_mb);
                shared_last = Some(shared_mb);
                let label = last_hms
                    .clone()
                    .unwrap_or_else(|| format!("#{}", vram_series.len() + 1));
                vram_series.push(VramSeriesPoint {
                    index: vram_series.len() + 1,
                    label,
                    used_mb,
                    budget_mb,
                    shared_mb,
                    over_budget: budget_mb > 0 && used_mb > budget_mb,
                    refusal_spike: pending_refusal_spike,
                    is_gameplay: gameplay_started,
                });
                pending_refusal_spike = false;
            }
        }

        if let Some(clk) = parse_card_clock_line(&line) {
            pending_busy = clk.busy_pct;
            if gameplay_started {
                clk_idle.push(clk.idle_ms);
                if let Some(b) = clk.busy_pct {
                    clk_busy.push(b);
                }
                if let Some(bu) = clk.behind_us_ms {
                    clk_behind.push(bu);
                }
                if let Some(st) = clk.stood_ms {
                    clk_stood.push(st);
                }
            }
        }

        if let Some(pr) = parse_present_intervals_line(&line) {
            pending_p95 = Some(pr.p95_ms);
            pending_jitter = pr.jitter_p50_ms;
            if gameplay_started {
                pres_p50.push(pr.p50_ms);
                pres_p95.push(pr.p95_ms);
                if let Some(p99) = pr.p99_ms {
                    pres_p99.push(p99);
                }
                pres_longest_max = Some(pres_longest_max.map_or(pr.longest_ms, |m| m.max(pr.longest_ms)));
                if let Some(j50) = pr.jitter_p50_ms {
                    pres_j50.push(j50);
                }
                if let Some(j95) = pr.jitter_p95_ms {
                    pres_j95.push(j95);
                }
            }
            if let Some(last) = perf_series.last_mut() {
                if last.present_p95_ms.is_none() {
                    last.present_p95_ms = Some(pr.p95_ms);
                    last.jitter_ms = pr.jitter_p50_ms;
                }
            }
        }

        if let Some(sa) = parse_submit_ahead_line(&line) {
            if gameplay_started || sa_submits.is_empty() {
                sa_submits.push(sa.submits);
                sa_detach.push(sa.detach_ms);
                sa_worker.push(sa.worker_ms);
                sa_drain.push(sa.drain_ms);
            }
        }

        if let Some(g) = extract_num(&line, "gap=").or_else(|| extract_num(&line, "gap =")) {
            if g > 1.0 && g < 500.0 {
                let fps = 1000.0 / g;
                let sub = extract_num(&line, "submit_span=")
                    .or_else(|| extract_num(&line, "submit_span ="));
                let ms = extract_num(&line, "max_submit=")
                    .or_else(|| extract_num(&line, "max_submit ="));
                let tp = extract_num(&line, "to_phases=");
                let pres = extract_num(&line, "present=");
                if gameplay_started {
                    if let Some(v) = tp {
                        fl_to_phases.push(v);
                    }
                    if let Some(v) = sub {
                        fl_submit_span.push(v);
                    }
                    if let Some(v) = pres {
                        fl_present.push(v);
                    }
                }
                let label = last_hms
                    .clone()
                    .unwrap_or_else(|| format!("#{}", perf_series.len() + 1));
                perf_series.push(PerfSeriesPoint {
                    index: perf_series.len() + 1,
                    label,
                    fps,
                    gap_ms: g,
                    submit_span_ms: sub,
                    max_submit_ms: ms,
                    is_gameplay: gameplay_started,
                    prep_ms: None,
                    draws: None,
                    gpu_busy_pct: pending_busy,
                    present_p95_ms: pending_p95,
                    jitter_ms: pending_jitter,
                });
                saw_flight_in_window = true;
            }
        }

        if let Some(fm) = parse_frame_summary_line(&line) {
            let active_draws = fm.draws >= 2500;
            if active_draws && !gameplay_started {
                gameplay_started = true;
                if gameplay_start_label.is_none() {
                    gameplay_start_label = last_hms.clone();
                }
            }
            let busy = fm.gpu_busy_pct.or(pending_busy);
            if active_draws {
                gp_fps.push(fm.fps);
                gp_ms.push(fm.ms);
                gp_draws.push(fm.draws as f64);
                if let Some(p) = fm.prep_ms {
                    gp_prep.push(p);
                }
                if let Some(b) = fm.gpu_busy_pct {
                    if clk_busy.len() < gp_fps.len() {
                        clk_busy.push(b);
                    }
                }
            }
            // Assign into draw-density bucket
            let bucket_idx = if fm.draws >= 7500 {
                Some(3)
            } else if fm.draws >= 5000 {
                Some(2)
            } else if fm.draws >= 2500 {
                Some(1)
            } else if fm.draws >= 500 {
                Some(0)
            } else {
                None
            };
            if let Some(bi) = bucket_idx {
                buckets[bi].fps.push(fm.fps);
                buckets[bi].ms.push(fm.ms);
                if let Some(p) = fm.prep_ms {
                    buckets[bi].prep.push(p);
                }
                if let Some(b) = busy {
                    buckets[bi].busy.push(b);
                }
            }

            if saw_flight_in_window {
                if let Some(last) = perf_series.last_mut() {
                    last.prep_ms = fm.prep_ms;
                    last.draws = Some(fm.draws);
                    if busy.is_some() {
                        last.gpu_busy_pct = busy;
                    }
                    if active_draws {
                        last.is_gameplay = true;
                    }
                }
            } else if fm.ms > 1.0 && fm.ms < 500.0 {
                let label = last_hms
                    .clone()
                    .unwrap_or_else(|| format!("#{}", perf_series.len() + 1));
                perf_series.push(PerfSeriesPoint {
                    index: perf_series.len() + 1,
                    label,
                    fps: fm.fps,
                    gap_ms: fm.ms,
                    submit_span_ms: None,
                    max_submit_ms: None,
                    is_gameplay: gameplay_started || active_draws,
                    prep_ms: fm.prep_ms,
                    draws: Some(fm.draws),
                    gpu_busy_pct: busy,
                    present_p95_ms: pending_p95,
                    jitter_ms: pending_jitter,
                });
            }
            saw_flight_in_window = false;
            pending_p95 = None;
            pending_jitter = None;
            pending_busy = None;
        }
    }

    // Build DrawDensityBuckets
    let bucket_meta = [
        ("light", "0.5k–2.5k"),
        ("medium", "2.5k–5k"),
        ("heavy", "5k–7.5k"),
        ("extreme", "7.5k+"),
    ];
    let mut draw_buckets = Vec::new();
    for (idx, (id, label)) in bucket_meta.iter().enumerate() {
        let b = &buckets[idx];
        if b.ms.is_empty() {
            continue;
        }
        draw_buckets.push(DrawDensityBucket {
            id: (*id).to_owned(),
            label: (*label).to_owned(),
            windows: b.ms.len(),
            fps_med: percentile_f64(&b.fps, 0.5).unwrap_or(0.0),
            ms_med: percentile_f64(&b.ms, 0.5).unwrap_or(0.0),
            ms_p90: percentile_f64(&b.ms, 0.9).unwrap_or(0.0),
            prep_med_ms: percentile_f64(&b.prep, 0.5).unwrap_or(0.0),
            prep_p90_ms: percentile_f64(&b.prep, 0.9).unwrap_or(0.0),
            gpu_busy_med_pct: percentile_f64(&b.busy, 0.5),
        });
    }

    // Compute full vs gameplay-only aggregates before trimming series for UI display
    let intro_census_count = vram_series.iter().filter(|p| !p.is_gameplay).count();
    let gameplay_census_count = vram_series.iter().filter(|p| p.is_gameplay).count();
    let intro_perf_count = perf_series.iter().filter(|p| !p.is_gameplay).count();
    let gameplay_perf_count = perf_series.iter().filter(|p| p.is_gameplay).count();

    let vram_stats = |only_gp: bool| -> (Option<f64>, Option<u64>) {
        let iter = vram_series.iter().filter(|p| !only_gp || p.is_gameplay);
        let mut sum = 0u64;
        let mut n = 0usize;
        let mut peak = 0u64;
        for p in iter {
            sum += p.used_mb;
            peak = peak.max(p.used_mb);
            n += 1;
        }
        if n > 0 {
            (Some(sum as f64 / n as f64), Some(peak))
        } else {
            (None, None)
        }
    };
    let (dxgi_local_avg_mb, dxgi_local_peak_mb) = vram_stats(false);
    let (dxgi_local_avg_gameplay_mb, dxgi_local_peak_gameplay_mb) = vram_stats(true);

    type PerfAggregates = (Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<f64>);
    let perf_stats = |only_gp: bool| -> PerfAggregates {
        let iter = perf_series.iter().filter(|p| !only_gp || p.is_gameplay);
        let mut fps_s = 0.0;
        let mut gap_s = 0.0;
        let mut n = 0usize;
        let mut min_f: Option<f64> = None;
        let mut sub_s = 0.0;
        let mut sub_n = 0usize;
        let mut max_s = 0.0;
        let mut max_n = 0usize;
        for p in iter {
            fps_s += p.fps;
            gap_s += p.gap_ms;
            min_f = Some(min_f.map_or(p.fps, |m| m.min(p.fps)));
            n += 1;
            if let Some(sub) = p.submit_span_ms {
                sub_s += sub;
                sub_n += 1;
            }
            if let Some(ms) = p.max_submit_ms {
                max_s += ms;
                max_n += 1;
            }
        }
        (
            if n > 0 { Some(fps_s / n as f64) } else { None },
            min_f,
            if n > 0 { Some(gap_s / n as f64) } else { None },
            if sub_n > 0 { Some(sub_s / sub_n as f64) } else { None },
            if max_n > 0 { Some(max_s / max_n as f64) } else { None },
        )
    };
    let (avg_fps, min_fps, avg_gap_ms, avg_submit_span_ms, avg_max_submit_ms) = perf_stats(false);
    let (
        avg_fps_gameplay,
        min_fps_gameplay,
        avg_gap_ms_gameplay,
        avg_submit_span_ms_gameplay,
        avg_max_submit_ms_gameplay,
    ) = perf_stats(true);

    if vram_series.len() > 80 {
        let drop_n = vram_series.len() - 80;
        vram_series.drain(0..drop_n);
        for (i, pt) in vram_series.iter_mut().enumerate() {
            pt.index = i + 1;
        }
    }
    if perf_series.len() > 80 {
        let drop_n = perf_series.len() - 80;
        perf_series.drain(0..drop_n);
        for (i, pt) in perf_series.iter_mut().enumerate() {
            pt.index = i + 1;
        }
    }

    let duration_label = match (
        first_hms.as_deref().and_then(parse_hms_seconds),
        last_hms.as_deref().and_then(parse_hms_seconds),
    ) {
        (Some(a), Some(b)) if b >= a => {
            let secs = b - a;
            if secs >= 60 {
                Some(format!("{}m {:02}s", secs / 60, secs % 60))
            } else {
                Some(format!("{secs}s"))
            }
        }
        _ => None,
    };

    TelemetryRunSummary {
        file_name,
        file_path,
        modified,
        size_kb,
        line_count,
        duration_label,
        gameplay_start_label,
        intro_census_count,
        gameplay_census_count,
        intro_perf_count,
        gameplay_perf_count,
        dxgi_budget_mb,
        dxgi_local_avg_mb,
        dxgi_local_peak_mb,
        dxgi_local_avg_gameplay_mb,
        dxgi_local_peak_gameplay_mb,
        dxgi_local_med_gameplay_mb: median_u64(&gp_dxgi_local),
        unnamed_card_med_gameplay_mb: median_u64(&gp_unnamed_card),
        dxgi_local_last_mb: dxgi_last,
        dxgi_shared_last_mb: shared_last,
        dxgi_shared_budget_mb: shared_budget,
        stream_budget_from_mb,
        stream_budget_to_mb,
        stream_used_last_mb,
        stream_cpu_mb,
        stream_gpu_mb,
        stream_other_mb,
        over_budget_count,
        compaction_refused_count,
        stream_refusals,
        stream_refusal_mb,
        avg_fps,
        min_fps,
        avg_fps_gameplay,
        min_fps_gameplay,
        avg_gap_ms,
        avg_gap_ms_gameplay,
        avg_submit_span_ms,
        avg_submit_span_ms_gameplay,
        avg_max_submit_ms,
        avg_max_submit_ms_gameplay,
        present_p50_ms: percentile_f64(&pres_p50, 0.5),
        present_p95_ms: percentile_f64(&pres_p95, 0.5),
        present_p99_ms: percentile_f64(&pres_p99, 0.5),
        present_longest_ms: pres_longest_max,
        present_jitter_p50_ms: percentile_f64(&pres_j50, 0.5),
        present_jitter_p95_ms: percentile_f64(&pres_j95, 0.5),
        frame_fps_med_gameplay: percentile_f64(&gp_fps, 0.5),
        frame_ms_med_gameplay: percentile_f64(&gp_ms, 0.5),
        frame_ms_p90_gameplay: percentile_f64(&gp_ms, 0.9),
        prep_ms_med_gameplay: percentile_f64(&gp_prep, 0.5),
        prep_ms_p90_gameplay: percentile_f64(&gp_prep, 0.9),
        draws_med_gameplay: percentile_f64(&gp_draws, 0.5),
        gpu_busy_med_pct: percentile_f64(&clk_busy, 0.5),
        gpu_idle_med_ms: percentile_f64(&clk_idle, 0.5),
        gpu_behind_us_med_ms: percentile_f64(&clk_behind, 0.5),
        gpu_behind_us_p90_ms: percentile_f64(&clk_behind, 0.9),
        gpu_stood_med_ms: percentile_f64(&clk_stood, 0.5),
        flight_to_phases_med_ms: percentile_f64(&fl_to_phases, 0.5),
        flight_submit_span_med_ms: percentile_f64(&fl_submit_span, 0.5),
        flight_present_med_ms: percentile_f64(&fl_present, 0.5),
        submit_ahead_active: !sa_submits.is_empty(),
        submit_ahead_submits_avg: mean_f64(&sa_submits),
        submit_ahead_detach_ms: mean_f64(&sa_detach),
        submit_ahead_worker_ms: mean_f64(&sa_worker),
        submit_ahead_drain_ms: mean_f64(&sa_drain),
        dstorage_slow_reads,
        dstorage_longest_wait_ms,
        residency_reclaim_cycles,
        residency_reclaim_mb,
        commit_growth_info,
        streamline_slow_frame_warns,
        streamline_oom_warns,
        draw_buckets,
        last_census,
        vram_series,
        perf_series,
        vise_version: vise_info.0.clone(),
        vise_warn_count: vise_info.1,
        vise_error_count: vise_info.2,
    }
}

fn parse_play_log(
    path: &Path,
    vise_info: &(Option<String>, usize, usize),
) -> Option<TelemetryRunSummary> {
    let meta = fs::metadata(path).ok()?;
    let raw = fs::read_to_string(path).unwrap_or_default();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("play.log")
        .to_owned();
    let modified = meta
        .modified()
        .map(|t| {
            let dt: chrono::DateTime<Local> = t.into();
            dt.format("%Y-%m-%d %H:%M").to_string()
        })
        .unwrap_or_else(|_| "-".to_owned());

    Some(parse_play_log_str(
        &raw,
        file_name,
        path.to_string_lossy().into_owned(),
        modified,
        meta.len() / 1024,
        vise_info,
    ))
}

fn find_play_log_paths(cfg: &JinxConfig) -> Vec<PathBuf> {
    let logs_dir = Path::new(&cfg.runtime_dir).join("logs");
    let mut out = Vec::new();
    for name in ["play.log", "play-1.log", "play-2.log", "play-3.log"] {
        let p = logs_dir.join(name);
        if p.is_file() {
            out.push(p);
        }
    }
    if out.is_empty() {
        let root_play = Path::new(&cfg.runtime_dir).join("play.log");
        if root_play.is_file() {
            out.push(root_play);
        }
    }
    out
}

#[tauri::command]
pub fn get_telemetry_runs(cfg: JinxConfig) -> Vec<TelemetryRunSummary> {
    let vise_info = read_vise_summary(&cfg);
    find_play_log_paths(&cfg)
        .into_iter()
        .filter_map(|p| parse_play_log(&p, &vise_info))
        .collect()
}

#[tauri::command]
pub fn get_telemetry_log_tail(
    cfg: JinxConfig,
    source: String,
    max_lines: Option<usize>,
) -> TelemetryLogResponse {
    let runtime = Path::new(&cfg.runtime_dir);
    let path = match source.as_str() {
        "play.log" => runtime.join("logs").join("play.log"),
        "play-1.log" => runtime.join("logs").join("play-1.log"),
        "play-2.log" => runtime.join("logs").join("play-2.log"),
        "play-3.log" => runtime.join("logs").join("play-3.log"),
        "vise.log" => runtime.join("bin").join("vise").join("vise.log"),
        _ => {
            return TelemetryLogResponse {
                source,
                path: String::new(),
                found: false,
                total_lines: 0,
                lines: Vec::new(),
            };
        }
    };

    if !path.is_file() {
        return TelemetryLogResponse {
            source,
            path: path.to_string_lossy().into_owned(),
            found: false,
            total_lines: 0,
            lines: Vec::new(),
        };
    }

    let limit = max_lines.unwrap_or(DEFAULT_TAIL_LINES).clamp(1, MAX_TAIL_LINES);
    let raw = fs::read_to_string(&path).unwrap_or_default();
    let all: Vec<&str> = raw.lines().collect();
    let total_lines = all.len();
    let start = total_lines.saturating_sub(limit);
    let lines = all[start..].iter().map(|l| strip_ansi(l)).collect();

    TelemetryLogResponse {
        source,
        path: path.to_string_lossy().into_owned(),
        found: true,
        total_lines,
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_batch8_multi_window_log_and_draw_buckets() {
        let log = "\
\x1b[32m2026-12-28T10:00:01Z INFO\x1b[0m commit guard: counting Windows pagefile growth headroom (LARP_COMMIT_GROWTH=0 disables) pagefiles=[\"C:\\\\ up to 32768 MB\"] commit_limit_mib=40589
2026-12-28T10:00:10Z INFO vram_census: dxgi_local=1200/5860 dxgi_shared=200/8192 layer_card=900 unnamed_card=300 free_card=100 streamed textures=80 geometry pieces=4 texture objects=120 alias pool, shared=100 title memory copies=50 fed graphics heap=64 ray tracing=0 bind scratch, tables=49 sharpening=10 frame generation=0 rt_ds=72 uav=10 srv=20 twin=0 pooled=100 taken=80 frag=0 empty=20 kept_mips=10 retired_wait=0
2026-12-28T10:00:11Z INFO 60.0 fps, 16.6 ms/frame (1.2 ms preparing: copies 0.1 ms 1.0 MB; 10.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 80 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; the card about 20% busy
2026-12-28T10:01:00Z INFO vram_census: dxgi_local=4620/5860 dxgi_shared=650/8192 layer_card=3620 unnamed_card=1000 free_card=120 streamed textures=1400 geometry pieces=620 texture objects=520 alias pool, shared=510 title memory copies=180 fed graphics heap=128 ray tracing=120 bind scratch, tables=49 sharpening=41 frame generation=240 rt_ds=410 uav=90 srv=110 twin=80 pooled=1500 taken=1400 frag=32 empty=68 kept_mips=96 retired_wait=2
2026-12-28T10:01:05Z INFO the card's clock per frame: nothing of ours queued 10.4 ms (the card about 82% busy by this count), 3.6 ms of that while the submitting thread was working (the card idle behind us), the rest while the title had not submitted; the submitting thread stood waiting for the card 2.1 ms; both host queues had something of ours to run
2026-12-28T10:01:05Z INFO flight breakdown (85 frames): gap=58.1ms (to_phases=18.1 + phases_to_sub=0.4 + sub_to_submit=0.9 + submit_span=37.3 + post_submit=0.2 + present=1.2); submits=8.0 max_submit=14.5ms tex_drain=0.2ms
2026-12-28T10:01:05Z INFO times between presents over 85 frames: shortest 41.0 ms, median 55.9, 95th percentile 69.4, 99th 78.4, longest 124.5; change from one to the next: median 5.0 ms, 95th percentile 14.2, largest 41.3
2026-12-28T10:01:05Z INFO 17.5 fps, 57.1 ms/frame (4.8 ms preparing: copies 0.7 ms 11.2 MB; 48.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 3800 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 40 indirect executions; the card about 82% busy
2026-12-28T10:01:05Z INFO   submit ahead: 8.0 submits (223.0 lists, 7.0 fences)/frame; detach 1.70 ms, worker 10.00 ms, drain 0.35 ms (12, spun 10); avg queue delay 120 us
2026-12-28T10:01:10Z INFO 17.0 fps, 58.9 ms/frame (6.2 ms preparing: copies 0.9 ms 14.0 MB; 49.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 6100 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 45 indirect executions; the card about 84% busy
2026-12-28T10:01:15Z INFO 14.5 fps, 69.0 ms/frame (7.9 ms preparing: copies 1.1 ms 16.0 MB; 58.0 ms on the GPU; 0.1 ms copying back 0.0 MB), 8200 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 55 indirect executions; the card about 88% busy
2026-12-28T10:01:20Z INFO 24.0 fps, 41.7 ms/frame (3.1 ms preparing: copies 0.4 ms 6.0 MB; 32.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 1600 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 12 indirect executions; the card about 70% busy
2026-12-28T10:01:25Z INFO dstorage waits: of 412 reads started, 3 waited >= 25 ms (8 ms high/rt); longest 41.2 ms
2026-12-28T10:01:30Z INFO residency reclaim: refreshed spilled VRAM heap priorities (LARP_RESIDENCY_RECLAIM) cycles=2 objects=4 mb=256
2026-12-28T10:01:35Z WARN Streamline: DLSS-G reported multiple presents since the last query
2026-12-28T10:01:36Z WARN Streamline: slDLSSGGetState returned eWarnOutOfVRAM (39)
";
        let sum = parse_play_log_str(
            log,
            "play.log".into(),
            "play.log".into(),
            "2026-12-28 10:01".into(),
            12,
            &(None, 0, 0),
        );

        assert_eq!(sum.intro_census_count, 1);
        assert_eq!(sum.gameplay_census_count, 1);
        assert_eq!(sum.dxgi_local_med_gameplay_mb, Some(4620));
        assert_eq!(sum.unnamed_card_med_gameplay_mb, Some(1000));
        assert_eq!(sum.present_p50_ms, Some(55.9));
        assert_eq!(sum.present_p95_ms, Some(69.4));
        assert_eq!(sum.present_p99_ms, Some(78.4));
        assert_eq!(sum.present_longest_ms, Some(124.5));
        assert_eq!(sum.present_jitter_p50_ms, Some(5.0));
        assert_eq!(sum.gpu_idle_med_ms, Some(10.4));
        assert_eq!(sum.gpu_behind_us_med_ms, Some(3.6));
        assert_eq!(sum.gpu_stood_med_ms, Some(2.1));
        assert_eq!(sum.flight_to_phases_med_ms, Some(18.1));
        assert_eq!(sum.flight_submit_span_med_ms, Some(37.3));
        assert!(sum.submit_ahead_active);
        assert_eq!(sum.submit_ahead_detach_ms, Some(1.70));
        assert_eq!(sum.submit_ahead_drain_ms, Some(0.35));
        assert_eq!(sum.dstorage_slow_reads, 3);
        assert_eq!(sum.dstorage_longest_wait_ms, Some(41.2));
        assert_eq!(sum.residency_reclaim_cycles, 2);
        assert_eq!(sum.residency_reclaim_mb, 256);
        assert!(sum.commit_growth_info.as_deref().unwrap_or("").contains("32768"));
        assert_eq!(sum.streamline_slow_frame_warns, 1);
        assert_eq!(sum.streamline_oom_warns, 1);
        assert_eq!(sum.draw_buckets.len(), 4);
        assert_eq!(sum.draw_buckets[0].id, "light");
        assert_eq!(sum.draw_buckets[1].id, "medium");
        assert_eq!(sum.draw_buckets[2].id, "heavy");
        assert_eq!(sum.draw_buckets[3].id, "extreme");
        assert_eq!(sum.frame_fps_med_gameplay, Some(17.0));
    }

    #[test]
    fn handles_empty_and_malformed_logs_without_panic() {
        let sum = parse_play_log_str(
            "garbage\n\x1b[31mtruncated times between presents over \ngap=NaN\n",
            "play.log".into(),
            "play.log".into(),
            "-".into(),
            0,
            &(None, 0, 0),
        );
        assert!(sum.draw_buckets.is_empty());
        assert_eq!(sum.present_p50_ms, None);
        assert_eq!(sum.dstorage_slow_reads, 0);
        assert!(!sum.submit_ahead_active);
    }

    #[test]
    fn parses_live_vram_pair_variants() {
        assert_eq!(
            parse_live_vram_pair("  card memory, the system's count: the card's own in use 4621 MB of a budget of 5860 MB, the PC's shared"),
            Some((4621, 5860))
        );
        assert_eq!(
            parse_live_vram_pair("vram_census: dxgi_local=4749/5152 dxgi_shared=500/8192"),
            Some((4749, 5152))
        );
    }
}
