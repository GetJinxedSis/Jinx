//! Live VRAM fit estimator calibrated to Jinx's 6 GB RTX 4050 measurements
//! and 8–24 GB desktop profiles, with 1-click "Trim to Fit" recommendations.

use serde::Serialize;

use crate::features::GameSettingsIni;
use crate::JinxConfig;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VramSegment {
    pub id: String,
    pub label: String,
    pub gb: f64,
    pub kind: String, // "base" | "feature" | "experimental"
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrimAction {
    pub target: String, // "runtime" | "game"
    pub key: String,
    pub value: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VramEstimate {
    pub verdict: String, // "fits" | "tight" | "over"
    pub estimated_gb: f64,
    pub budget_gb: f64,
    pub total_vram_gb: f64,
    pub gpu_vendor: String,
    pub gpu_arch: String,
    pub segments: Vec<VramSegment>,
    pub reasons: Vec<String>,
    pub trim_actions: Vec<TrimAction>,
}

fn parse_resolution(raw: &str, console: &str) -> (f64, f64) {
    let lc = raw.trim().to_ascii_lowercase();
    if let Some((w, h)) = lc.split_once('x') {
        if let (Ok(wf), Ok(hf)) = (w.parse::<f64>(), h.parse::<f64>()) {
            if wf >= 640.0 && hf >= 360.0 {
                return (wf, hf);
            }
        }
    }
    if console == "series-s" {
        (1920.0, 1080.0)
    } else {
        (2560.0, 1440.0)
    }
}

fn upscaler_scale_factor(upscaler: &str, mode: &str) -> f64 {
    if upscaler == "off" || upscaler == "native" {
        return 1.0;
    }
    match mode.trim().to_ascii_lowercase().as_str() {
        "native" | "dlaa" => 1.0,
        "ultra quality" => 0.77,
        "quality" => 0.667,
        "balanced" | "default" | "" => 0.58,
        "performance" => 0.50,
        "ultra performance" => 0.333,
        _ => 0.58,
    }
}

pub fn compute_vram_estimate(
    cfg: &JinxConfig,
    gs: &GameSettingsIni,
    total_vram_gb: f64,
    live_budget_mb: Option<u64>,
    gpu_vendor: &str,
    gpu_arch: &str,
) -> VramEstimate {
    let s = &cfg.settings;
    let total_mb = if total_vram_gb > 1.0 {
        total_vram_gb * 1024.0
    } else {
        6144.0
    };
    // Prefer the real live DXGI local budget (IDXGIAdapter3::QueryVideoMemoryInfo)
    // so WDDM MemoryManager overrides or OS reservations are reflected accurately;
    // fall back to calibrated reserve ratios (~84% on 6 GB -> 5,152 MB, ~88% on 12+ GB).
    let reserve_ratio = if total_mb <= 7168.0 {
        0.161
    } else if total_mb <= 10240.0 {
        0.14
    } else {
        0.12
    };
    let system_budget_mb = live_budget_mb
        .filter(|&b| b >= 1024)
        .map(|b| b as f64)
        .unwrap_or_else(|| (total_mb * (1.0 - reserve_ratio)).round());
    let budget_mb = s
        .card_budget_mb
        .map(|cap| f64::from(cap).min(system_budget_mb))
        .unwrap_or(system_budget_mb);

    let is_x = s.console_target != "series-s";
    let low_vram_card = total_mb <= 7168.0;

    // Calibrated to Jinx's verified 6 GB optimizations (including LARP_OWNED_SLAB -230 MB
    // unnamed_card savings: Series X 1080p Balanced FG off <= 4,700 MB; Series S 1080p ~4,150 MB).
    let mut base_mb: f64 = if is_x {
        if low_vram_card { 4430.0 } else { 5400.0 }
    } else if low_vram_card {
        3960.0
    } else {
        4650.0
    };

    // Half-size 4K UI target & DSV savings (LARP_UI_HALF=1: -46 MB gameplay / -93 MB boot)
    if matches!(s.ui_half.trim().to_ascii_lowercase().as_str(), "on" | "1") {
        base_mb -= 48.0;
    }

    // Texture detail reduction
    let tex_lc = gs.texture_detail.trim().to_ascii_lowercase();
    if tex_lc.contains("-2") || tex_lc.contains("2 level") || tex_lc == "low" {
        base_mb -= if is_x { 420.0 } else { 240.0 };
    } else if tex_lc.contains("-1") || tex_lc.contains("1 level") || tex_lc == "medium" {
        base_mb -= if is_x { 220.0 } else { 120.0 };
    }

    // Stream budget override delta
    if let Some(sb) = s.stream_budget_mb {
        let auto_mb = if low_vram_card { 2880.0 } else { 3600.0 };
        base_mb += ((f64::from(sb) - auto_mb) * 0.35).clamp(-450.0, 900.0);
    }

    // PS5 Pro / elevated RT quality delta
    let mut pro_mb = 0.0;
    if gs.global_illumination_quality.eq_ignore_ascii_case("high")
        || gs.global_illumination_quality.eq_ignore_ascii_case("ultra")
    {
        pro_mb += 180.0;
    }
    if gs.extra_cvars.get("bvh_quality").is_some_and(|v| v.eq_ignore_ascii_case("ultra")) {
        pro_mb += 240.0;
    }
    if s.rt_ultra != "off" && !s.rt_ultra.is_empty() {
        pro_mb += 260.0;
    }

    // Output resolution & internal render scale delta relative to 1080p Balanced (1120x624)
    let (out_w, out_h) = parse_resolution(&s.resolution, &s.console_target);
    let out_mp = (out_w * out_h) / 2_073_600.0; // relative to 1080p
    let res_mb = ((out_mp - 1.0) * 210.0).clamp(-100.0, 1400.0);

    let upscaler_lc = s.upscaler.trim().to_ascii_lowercase();
    let scale = upscaler_scale_factor(&upscaler_lc, &s.upscaler_mode);
    let internal_mp = out_mp * scale * scale;
    let ref_internal_mp = 0.58 * 0.58; // 1080p Balanced reference
    let scale_mb = ((internal_mp - ref_internal_mp) * 420.0).clamp(-140.0, 1800.0);

    // Optional features
    let is_rr = upscaler_lc == "dlss-rr";
    let rr_mb = if is_rr {
        (230.0 + (out_mp - 1.0).max(0.0) * 110.0).round()
    } else {
        0.0
    };

    let fg_lc = s.frame_gen.trim().to_ascii_lowercase();
    let fg_on = !fg_lc.is_empty() && fg_lc != "off" && fg_lc != "default";
    let fg_mb = if fg_on {
        let base_fg = match fg_lc.as_str() {
            "2x" => 260.0,
            "3x" => 310.0,
            "4x" | "5x" | "6x" => 360.0,
            _ => 260.0,
        };
        (base_fg + (out_mp - 1.0).max(0.0) * 90.0).round()
    } else {
        0.0
    };

    let warp_mb = if s.frame_warp {
        if fg_on { 90.0 } else { 190.0 }
    } else {
        0.0
    };

    let total_est_mb = (base_mb + pro_mb + res_mb + scale_mb + rr_mb + fg_mb + warp_mb).max(2048.0);
    let headroom_mb = budget_mb - total_est_mb;

    let verdict = if headroom_mb < -60.0 {
        "over"
    } else if headroom_mb < 220.0 {
        "tight"
    } else {
        "fits"
    };

    let mut segments = Vec::new();
    let mut push_seg = |id: &str, label: &str, mb: f64, kind: &str| {
        if mb >= 25.0 {
            segments.push(VramSegment {
                id: id.to_owned(),
                label: label.to_owned(),
                gb: (mb / 1024.0 * 100.0).round() / 100.0,
                kind: kind.to_owned(),
            });
        }
    };

    push_seg(
        "console",
        if is_x { "Series X Base" } else { "Series S Base" },
        (base_mb + res_mb.min(0.0) + scale_mb.min(0.0)).max(1024.0),
        "base",
    );
    push_seg("pro", "RT / Pro Detail", pro_mb, "base");
    push_seg("resolution", "Output Resolution", res_mb.max(0.0), "base");
    push_seg("upscaler", "Render Scale", scale_mb.max(0.0), "feature");
    push_seg("rr", "DLSS Ray Reconstruction", rr_mb, "experimental");
    push_seg("fg", "Frame Generation", fg_mb, "feature");
    push_seg("warp", "Reflex 2 Frame Warp", warp_mb, "experimental");

    let mut reasons = Vec::new();
    let mut trim_actions = Vec::new();

    if verdict != "fits" {
        if verdict == "over" {
            reasons.push(format!(
                "Estimated {:.2} GB exceeds your {:.2} GB DXGI budget — expect WDDM spills or lower FPS.",
                total_est_mb / 1024.0,
                budget_mb / 1024.0
            ));
        } else {
            reasons.push(format!(
                "Tight headroom ({:.0} MB under {:.2} GB DXGI budget) — busy late-mission areas may briefly peak.",
                headroom_mb.max(0.0),
                budget_mb / 1024.0
            ));
        }

        // Propose non-destructive trim steps ordered by least visual impact
        if is_rr && fg_on && low_vram_card {
            trim_actions.push(TrimAction {
                target: "runtime".into(),
                key: "upscaler".into(),
                value: "dlss".into(),
                label: "Switch DLSS-RR → Standard DLSS (-230 MB)".into(),
            });
        }
        if scale > 0.51 {
            trim_actions.push(TrimAction {
                target: "runtime".into(),
                key: "upscalerMode".into(),
                value: "performance".into(),
                label: "Set Upscaler to Performance (-110 MB)".into(),
            });
        }
        if fg_on && verdict == "over" && low_vram_card && is_x {
            trim_actions.push(TrimAction {
                target: "runtime".into(),
                key: "consoleTarget".into(),
                value: "series-s".into(),
                label: "Switch Console Profile → Series S (-480 MB)".into(),
            });
        } else if fg_on && verdict == "over" {
            trim_actions.push(TrimAction {
                target: "runtime".into(),
                key: "frameGen".into(),
                value: "off".into(),
                label: "Disable Frame Generation (-260 MB)".into(),
            });
        }
        if s.frame_warp && verdict == "over" {
            trim_actions.push(TrimAction {
                target: "runtime".into(),
                key: "frameWarp".into(),
                value: "false".into(),
                label: "Disable Reflex 2 Frame Warp".into(),
            });
        }
    } else {
        reasons.push(format!(
            "Comfortable headroom ({:.0} MB free under {:.2} GB DXGI budget).",
            headroom_mb,
            budget_mb / 1024.0
        ));
    }

    VramEstimate {
        verdict: verdict.to_owned(),
        estimated_gb: (total_est_mb / 1024.0 * 100.0).round() / 100.0,
        budget_gb: (budget_mb / 1024.0 * 100.0).round() / 100.0,
        total_vram_gb: (total_mb / 1024.0 * 100.0).round() / 100.0,
        gpu_vendor: gpu_vendor.to_owned(),
        gpu_arch: gpu_arch.to_owned(),
        segments,
        reasons,
        trim_actions,
    }
}

#[tauri::command]
pub fn estimate_vram_fit(cfg: JinxConfig, game_settings: GameSettingsIni) -> VramEstimate {
    let hw = crate::features::cached_gpu_details();
    let live_budget_mb = crate::live::detect_dxgi_gpu().and_then(|g| g.local_budget_mb);
    compute_vram_estimate(
        &cfg,
        &game_settings,
        hw.vram_gb,
        live_budget_mb,
        &hw.vendor,
        &hw.arch,
    )
}

#[cfg(test)]
mod tests {
    use super::compute_vram_estimate;
    use crate::features::GameSettingsIni;
    use crate::JinxConfig;

    #[test]
    fn prefers_live_dxgi_budget_and_honors_card_budget_cap() {
        let mut cfg = JinxConfig::default();
        let gs = GameSettingsIni::default();
        // Live DXGI budget (e.g. 5,564 MiB after WDDM MemoryManager tweak) replaces ~84% fallback.
        let est = compute_vram_estimate(&cfg, &gs, 5920.0 / 1024.0, Some(5564), "nvidia", "ada");
        assert_eq!(est.budget_gb, 5.43);

        // Explicit --card-budget still caps below the live system budget.
        cfg.settings.card_budget_mb = Some(4800);
        let capped = compute_vram_estimate(&cfg, &gs, 5920.0 / 1024.0, Some(5564), "nvidia", "ada");
        assert_eq!(capped.budget_gb, 4.69);

        // Fallback ratio applies when live DXGI budget is unavailable.
        cfg.settings.card_budget_mb = None;
        let fallback = compute_vram_estimate(&cfg, &gs, 6.0, None, "nvidia", "ada");
        assert_eq!(fallback.budget_gb, 5.03);
    }

    #[test]
    fn ui_half_reduces_estimated_vram() {
        let mut cfg = JinxConfig::default();
        let gs = GameSettingsIni::default();
        cfg.settings.resolution = "1920x1080".into();
        cfg.settings.ui_half = "off".into();
        let full_ui = compute_vram_estimate(&cfg, &gs, 6.0, Some(5152), "nvidia", "ada");
        cfg.settings.ui_half = "on".into();
        let half_ui = compute_vram_estimate(&cfg, &gs, 6.0, Some(5152), "nvidia", "ada");
        assert!(half_ui.estimated_gb < full_ui.estimated_gb);
    }
}
