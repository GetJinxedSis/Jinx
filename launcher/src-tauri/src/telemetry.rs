//! Rich telemetry parser for Jinx play*.log and VISE vise.log files.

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

fn strip_ansi(input: &str) -> String {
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
    num_str.parse::<f64>().ok()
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
        }

        if let Some(g) = extract_num(&line, "gap=").or_else(|| extract_num(&line, "gap =")) {
            if g > 1.0 && g < 500.0 {
                let fps = 1000.0 / g;
                let sub = extract_num(&line, "submit_span=")
                    .or_else(|| extract_num(&line, "submit_span ="));
                let ms = extract_num(&line, "max_submit=")
                    .or_else(|| extract_num(&line, "max_submit ="));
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
                });
            }
        }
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

    let perf_stats = |only_gp: bool| -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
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

    Some(TelemetryRunSummary {
        file_name,
        file_path: path.to_string_lossy().into_owned(),
        modified,
        size_kb: meta.len() / 1024,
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
        last_census,
        vram_series,
        perf_series,
        vise_version: vise_info.0.clone(),
        vise_warn_count: vise_info.1,
        vise_error_count: vise_info.2,
    })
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
