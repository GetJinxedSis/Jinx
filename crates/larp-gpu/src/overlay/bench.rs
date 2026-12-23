//! Timed benchmark capture triggered via `F12` or the F10 drawer.
//!
//! Zero cost when idle: `frame()` checks a single relaxed/acquire `AtomicBool`.
//! Saves structured JSON and per-frame CSV into `<logs>/benchmarks/` and shows
//! a Champagne Gold summary toast on completion.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::toasts::{ToastKind, push as push_toast};

/// Default timed run length when started via hotkey (seconds).
pub const DEFAULT_DURATION_SECS: u32 = 30;

static RECORDING: AtomicBool = AtomicBool::new(false);
/// Packed `(elapsed_secs << 32) | target_secs` while recording, `0` when idle.
static STATUS_PACKED: AtomicU64 = AtomicU64::new(0);
static SESSION: Mutex<Option<BenchSession>> = Mutex::new(None);

struct BenchSession {
    started_at: Instant,
    started_unix: u64,
    target_secs: u32,
    badge: String,
    frames_ms: Vec<f32>,
    last_hw_sample: Instant,
    peak_vram_mb: u32,
    budget_vram_mb: u32,
    temp_samples_c: Vec<u32>,
    power_samples_w: Vec<f32>,
}

/// Active benchmark progress `(elapsed_secs, target_secs)` if a run is recording.
pub fn status() -> Option<(u32, u32)> {
    if !RECORDING.load(Ordering::Acquire) {
        return None;
    }
    let packed = STATUS_PACKED.load(Ordering::Relaxed);
    if packed == 0 {
        return None;
    }
    Some(((packed >> 32) as u32, packed as u32))
}

/// Whether a benchmark capture is currently active.
#[inline]
pub fn is_recording() -> bool {
    RECORDING.load(Ordering::Acquire)
}

/// Starts or stops a benchmark run (defaults to 30 seconds).
pub fn toggle(target_secs: u32) {
    if is_recording() {
        stop_and_save();
    } else {
        start(target_secs.clamp(5, 300));
    }
}

/// Starts a fresh benchmark capture of `target_secs` seconds.
pub fn start(target_secs: u32) {
    let badge = {
        let up = crate::dlss::active_badge();
        match crate::dlssfg::active_badge() {
            Some(fg) => format!("{up} · {fg}"),
            None => up,
        }
    };
    let (used_mb, budget_mb) = crate::cardmem::vram_used_budget_mb();
    let now = Instant::now();
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let target = target_secs.clamp(5, 300);
    {
        let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(BenchSession {
            started_at: now,
            started_unix: unix,
            target_secs: target,
            badge,
            frames_ms: Vec::with_capacity((target as usize) * 90),
            last_hw_sample: now - Duration::from_secs(2),
            peak_vram_mb: used_mb,
            budget_vram_mb: budget_mb,
            temp_samples_c: Vec::with_capacity(target as usize + 2),
            power_samples_w: Vec::with_capacity(target as usize + 2),
        });
    }
    STATUS_PACKED.store(u64::from(target), Ordering::Relaxed);
    RECORDING.store(true, Ordering::Release);
    push_toast(
        format!("Benchmark Started ({target}s)"),
        "Press F12 again to stop early & save report",
        ToastKind::Gold,
    );
}

/// Records one title frame duration (ms) when a benchmark run is active.
#[inline]
pub fn record_frame(ms: f32) {
    if !RECORDING.load(Ordering::Acquire) || !ms.is_finite() || ms <= 0.0 || ms > 5000.0 {
        return;
    }
    let done = {
        let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = guard.as_mut() else {
            RECORDING.store(false, Ordering::Release);
            STATUS_PACKED.store(0, Ordering::Relaxed);
            return;
        };
        s.frames_ms.push(ms);
        let now = Instant::now();
        let elapsed = now.duration_since(s.started_at);
        let elapsed_s = elapsed.as_secs() as u32;
        STATUS_PACKED.store((u64::from(elapsed_s) << 32) | u64::from(s.target_secs), Ordering::Relaxed);
        if now.duration_since(s.last_hw_sample) >= Duration::from_secs(1) {
            s.last_hw_sample = now;
            let (used_mb, budget_mb) = crate::cardmem::vram_used_budget_mb();
            s.peak_vram_mb = s.peak_vram_mb.max(used_mb);
            if budget_mb > 0 {
                s.budget_vram_mb = budget_mb;
            }
            if let Some(hw) = crate::nvapi::gpu_telemetry() {
                if let Some(t) = hw.temp_c {
                    s.temp_samples_c.push(t);
                }
                if let Some(p) = hw.power_w {
                    s.power_samples_w.push(p);
                }
            }
        }
        elapsed.as_secs_f32() >= s.target_secs as f32
    };
    if done {
        stop_and_save();
    }
}

/// Finalizes the active benchmark session and writes JSON + CSV off the frame thread.
pub fn stop_and_save() {
    RECORDING.store(false, Ordering::Release);
    STATUS_PACKED.store(0, Ordering::Relaxed);
    let session = {
        let mut guard = SESSION.lock().unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    let Some(s) = session else {
        return;
    };
    let elapsed_s = s.started_at.elapsed().as_secs_f32().max(0.1);
    std::thread::Builder::new()
        .name("larp-bench-save".into())
        .spawn(move || save_session(s, elapsed_s))
        .ok();
}

pub(crate) fn compute_stats(frames_ms: &[f32]) -> Option<BenchStats> {
    if frames_ms.len() < 10 {
        return None;
    }
    let total_ms: f64 = frames_ms.iter().map(|&v| f64::from(v)).sum();
    let count = frames_ms.len();
    let avg_ms = total_ms / count as f64;
    let avg_fps = 1000.0 / avg_ms.max(0.001);

    let mut sorted: Vec<f32> = frames_ms.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    let one = count.div_ceil(100);
    let tenth = count.div_ceil(1000);
    let low1_ms = sorted[..one].iter().map(|&v| f64::from(v)).sum::<f64>() / one as f64;
    let low01_ms = sorted[..tenth].iter().map(|&v| f64::from(v)).sum::<f64>() / tenth as f64;
    let max_ms = f64::from(sorted[0]);
    let median_ms = f64::from(sorted[count / 2]).max(1.0);
    let hitch_threshold = median_ms * 1.5;
    let hitch_count = frames_ms.iter().filter(|&&v| f64::from(v) > hitch_threshold).count() as u32;

    Some(BenchStats {
        frame_count: count,
        avg_fps,
        avg_ms,
        low1_fps: 1000.0 / low1_ms.max(0.001),
        low1_ms,
        low01_fps: 1000.0 / low01_ms.max(0.001),
        low01_ms,
        max_ms,
        median_ms,
        hitch_count,
    })
}

pub(crate) struct BenchStats {
    pub frame_count: usize,
    pub avg_fps: f64,
    pub avg_ms: f64,
    pub low1_fps: f64,
    pub low1_ms: f64,
    pub low01_fps: f64,
    pub low01_ms: f64,
    pub max_ms: f64,
    pub median_ms: f64,
    pub hitch_count: u32,
}

fn benchmarks_dir() -> PathBuf {
    if let Some(data_dir) = std::env::var_os("LARP_DATA_DIR") {
        let p = PathBuf::from(data_dir);
        if let Some(root) = p.parent() {
            return root.join("logs").join("benchmarks");
        }
    }
    PathBuf::from("logs").join("benchmarks")
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn save_session(s: BenchSession, elapsed_s: f32) {
    let Some(stats) = compute_stats(&s.frames_ms) else {
        push_toast(
            "Benchmark Too Short",
            format!("Captured {} frames — need at least 10", s.frames_ms.len()),
            ToastKind::Warn,
        );
        return;
    };
    let avg_temp = (!s.temp_samples_c.is_empty())
        .then(|| s.temp_samples_c.iter().map(|&v| f64::from(v)).sum::<f64>() / s.temp_samples_c.len() as f64);
    let avg_power = (!s.power_samples_w.is_empty())
        .then(|| s.power_samples_w.iter().map(|&v| f64::from(v)).sum::<f64>() / s.power_samples_w.len() as f64);

    let dir = benchmarks_dir();
    let _ = fs::create_dir_all(&dir);
    let id = format!("bench-{}", s.started_unix);
    let json_path = dir.join(format!("{id}.json"));
    let csv_path = dir.join(format!("{id}.csv"));

    let temp_json = avg_temp.map_or("null".to_owned(), |v| format!("{v:.1}"));
    let power_json = avg_power.map_or("null".to_owned(), |v| format!("{v:.1}"));
    let mut spark: Vec<String> = Vec::with_capacity(120);
    if !s.frames_ms.is_empty() {
        let step = (s.frames_ms.len() as f64 / 120.0).max(1.0);
        let mut idx = 0.0f64;
        while (idx as usize) < s.frames_ms.len() && spark.len() < 120 {
            spark.push(format!("{:.2}", s.frames_ms[idx as usize]));
            idx += step;
        }
    }

    let json = format!(
        "{{\n\
  \"id\": \"{}\",\n\
  \"startedUnix\": {},\n\
  \"durationSecs\": {:.2},\n\
  \"frameCount\": {},\n\
  \"badge\": \"{}\",\n\
  \"avgFps\": {:.2},\n\
  \"avgMs\": {:.2},\n\
  \"low1Fps\": {:.2},\n\
  \"low1Ms\": {:.2},\n\
  \"low01Fps\": {:.2},\n\
  \"low01Ms\": {:.2},\n\
  \"medianMs\": {:.2},\n\
  \"maxMs\": {:.2},\n\
  \"hitchCount\": {},\n\
  \"peakVramMb\": {},\n\
  \"budgetVramMb\": {},\n\
  \"avgTempC\": {},\n\
  \"avgPowerW\": {},\n\
  \"sparklineMs\": [{}]\n\
}}\n",
        json_escape(&id),
        s.started_unix,
        elapsed_s,
        stats.frame_count,
        json_escape(&s.badge),
        stats.avg_fps,
        stats.avg_ms,
        stats.low1_fps,
        stats.low1_ms,
        stats.low01_fps,
        stats.low01_ms,
        stats.median_ms,
        stats.max_ms,
        stats.hitch_count,
        s.peak_vram_mb,
        s.budget_vram_mb,
        temp_json,
        power_json,
        spark.join(", "),
    );

    let mut csv = String::with_capacity(s.frames_ms.len() * 14 + 32);
    csv.push_str("frame,frametime_ms\n");
    for (i, &ms) in s.frames_ms.iter().enumerate() {
        csv.push_str(&format!("{},{ms:.3}\n", i + 1));
    }

    let _ = fs::write(&json_path, json);
    let _ = fs::write(&csv_path, csv);

    tracing::info!(
        path = %json_path.display(),
        avg_fps = stats.avg_fps,
        low1_fps = stats.low1_fps,
        low01_fps = stats.low01_fps,
        hitches = stats.hitch_count,
        peak_vram_mb = s.peak_vram_mb,
        "benchmark capture saved"
    );

    push_toast(
        format!("Bench Complete · {:.1} FPS", stats.avg_fps),
        format!(
            "1% {:.1} · 0.1% {:.1} · {} hitches · {} MB peak",
            stats.low1_fps, stats.low01_fps, stats.hitch_count, s.peak_vram_mb
        ),
        ToastKind::Gold,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_stats_detects_hitches_and_lows() {
        let mut frames = vec![16.0f32; 100];
        frames[10] = 40.0;
        frames[50] = 64.0;
        let st = compute_stats(&frames).expect("stats");
        assert_eq!(st.frame_count, 100);
        assert_eq!(st.hitch_count, 2);
        assert!(st.avg_fps > 55.0 && st.avg_fps < 65.0);
        assert!(st.low1_ms >= 40.0);
        assert_eq!(st.max_ms, 64.0);
    }
}
