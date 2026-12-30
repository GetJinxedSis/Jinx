use super::super::theme::{self as carbon, UiTheme};
use super::*;

fn sample_snapshot() -> HudSnapshot {
    let pal = UiTheme::ObsidianIce.palette();
    let kept = Kept {
        files: 2400 << 20,
        drawn: 920 << 20,
        buffers: 510 << 20,
        later: 380 << 20,
        free: 200 << 20,
    };
    HudSnapshot {
        fps: 60.0,
        screen_fps: Some(120.0),
        frame_ms: 16.7,
        low1_ms: Some(18.5),
        low01_ms: Some(22.0),
        counted: true,
        hitch_count: 2,
        sparkline: (0..64).map(|i| 15.2 + (i % 7) as f32 * 0.7 + if i == 42 { 18.0 } else { 0.0 }).collect(),
        upscaler_badge: "DLSS".into(),
        fg_badge: Some("FG 120".into()),
        vrs_badge: Some("VRS Safe"),
        upscaler_rr: "DLSS + RR".into(),
        rr_warning: false,
        reflex_label: "On".into(),
        ray_tracing: true,
        gpu_busy_pct: Some(92.0),
        cpu_pct: Some(48.0),
        draws_per_frame: Some(5312.0),
        card_wait_ms: Some(5.2),
        idle_ms: None,
        idle_or_reflex_ms: Some(11.4),
        bound: BoundState::GpuBound,
        gpu_temp_c: Some(72),
        gpu_power_w: Some(68.0),
        gpu_clock_mhz: Some(2355),
        mem_clock_mhz: Some(8001),
        commit_bytes: 6 << 30,
        ram_used_bytes: Some(11 << 30),
        ram_total_bytes: Some(16 << 30),
        vram: Some((4410 << 20, 4830 << 20, 5152 << 20)),
        pools: build_pools(4410 << 20, &kept, &pal),
        shared_vram: Some((420 << 20, 8192 << 20)),
        moved_out_bytes: 0,
        host_cache: Some(HostCacheInfo {
            used: 720 << 20,
            limit: 1024 << 20,
            saved: 2400 << 20,
            restores: 12_500,
            errors: 0,
        }),
        pcie_lanes_warn: None,
        console_model: "Series X".into(),
        pipelines_ready: 8421,
        pipelines_compiling: 3,
        specs: vec!["CPU i5-13420H · 12 threads".into(), "GPU RTX 4050 Laptop · 6 GB".into()],
        cost_us: 14.0,
    }
}

#[test]
fn f3_shows_all_or_nothing() {
    assert_eq!([NOTHING, SMALL, BAR, MEDIUM, ALL].map(shown_or_not), [ALL, NOTHING, NOTHING, NOTHING, NOTHING]);
}

#[test]
fn f9_goes_through_every_size_and_parses_aliases() {
    assert_eq!([NOTHING, SMALL, BAR, MEDIUM, ALL].map(next_size), [SMALL, BAR, MEDIUM, ALL, NOTHING]);
    assert_eq!(["0", "mini", "bar", "1", "large"].map(size_named), [NOTHING, SMALL, BAR, MEDIUM, ALL]);
    assert_eq!(["", " Off ", "pill", "strip", "horizontal", "deck", "pro", "2", "diag"].map(size_named), [
        NOTHING, NOTHING, SMALL, BAR, BAR, MEDIUM, ALL, ALL, ALL,
    ]);
}

#[test]
fn bound_state_classification_is_deterministic() {
    assert_eq!(classify_bound(60.0, Some(50.0), Some(2.0), Some(1200.0), Some((4000 << 20, 4800 << 20, 5152 << 20)), 0, None), BoundState::Healthy);
    assert_eq!(classify_bound(45.0, Some(94.0), Some(12.0), Some(2000.0), Some((4000 << 20, 4800 << 20, 5152 << 20)), 0, None), BoundState::GpuBound);
    assert_eq!(classify_bound(40.0, Some(62.0), Some(3.0), Some(4800.0), Some((4000 << 20, 4800 << 20, 5152 << 20)), 0, None), BoundState::CpuBound);
    assert_eq!(classify_bound(35.0, Some(80.0), Some(5.0), Some(2000.0), Some((5300 << 20, 4800 << 20, 5152 << 20)), 0, None), BoundState::VramSpill);
    assert_eq!(classify_bound(35.0, Some(80.0), Some(5.0), Some(2000.0), Some((4900 << 20, 4800 << 20, 5152 << 20)), 0, Some((600 << 20, 8192 << 20))), BoundState::VramSpill);
}

#[test]
fn draw_sheet_baseline_metrics_and_primitives() {
    let p = UiTheme::ObsidianIce.palette();
    let mut c = draw::Sheet::new([160, 80], 1.0);
    c.backdrop(8.0, 0.80, &p, p.border, 0.9, true);
    let (w, h, asc) = c.measure_metrics(draw::Face::Mono, 14.0, 600, "60 FPS");
    assert!(w > 0.0 && h > 0.0 && asc > 0.0 && asc <= h);
    c.glow_dot(20.0, 20.0, 2.5, p.accent, 1.0);
    c.pill(32.0, 12.0, 54.0, 16.0, p.well, 0.92, p.accent_dim, 0.7);
    c.sparkline(&[16.0, 17.5, 22.0, 15.8, 16.2, 34.0, 16.4], 10.0, 34.0, 140.0, 28.0, &p, true);
    c.vram_bar(10.0, 68.0, 140.0, 6.0, &[(10.0, 90.0, p.accent, 0.95)], Some(0.82), false, &p);
    let texels = c.into_texels();
    assert_eq!(texels.len(), 160 * 80);
    assert!(texels.iter().filter(|&&t| (t >> 24) > 0).count() > 8000);
}

#[test]
fn all_four_carbon_modes_render_across_all_three_themes() {
    let snap = sample_snapshot();
    let look = Look::default();
    let ground = look.ground();
    for theme in UiTheme::ALL {
        let p = theme.palette();

        let pill = Said::from_hud(&snap, true);
        let ([pw, ph], ptex) = pill.paint_with(100, &ground, &p);
        assert!(pw > 100 && ph == 34 && ptex.len() == (pw * ph) as usize);
        assert_eq!(ptex[0] >> 24, 0, "rounded corner");

        let bar = bar::Bar::from_hud(&snap, true, true);
        let ([bw, bh], btex) = bar.paint_with(100, &ground, 1920, &p);
        assert!(bw > 240 && bw <= 1920 && bh == 34 && btex.len() == (bw * bh) as usize);

        let ([dw, dh], dtex) = stats::paint_with(&snap, false, &look, 100, &ground, &p);
        assert!(dw == 336 && dh > 180 && dtex.len() == (dw * dh) as usize);

        let ([prw, prh], prtex) = stats::paint_with(&snap, true, &look, 100, &ground, &p);
        assert!(prw == 356 && prh > dh && prtex.len() == (prw * prh) as usize);
    }
}

#[test]
fn toggling_modular_parts_auto_measures_and_shrinks_deck() {
    let snap = sample_snapshot();
    let p = UiTheme::TacticalAmber.palette();
    let full_look = Look::default();
    let ground = full_look.ground();
    let ([_, full_h], _) = stats::paint_with(&snap, true, &full_look, 100, &ground, &p);

    let mut slim = Look::default();
    slim.set_part(Part::Graphs, false);
    slim.set_part(Part::Warm, false);
    slim.set_part(Part::VramPools, false);
    slim.set_part(Part::EngineStats, false);
    let ([_, slim_h], _) = stats::paint_with(&snap, true, &slim, 100, &ground, &p);
    assert!(slim_h + 120 < full_h, "expected slim height ({slim_h}) well below full ({full_h})");
}

#[test]
fn muted_pool_palette_tracks_active_theme_accent() {
    let ice = muted_pool_palette(&UiTheme::ObsidianIce.palette());
    let crm = muted_pool_palette(&UiTheme::ViceCrimson.palette());
    assert_eq!(ice[0], UiTheme::ObsidianIce.palette().accent);
    assert_eq!(crm[0], UiTheme::ViceCrimson.palette().accent);
    assert_ne!(ice[0], crm[0]);
}

#[test]
fn what_is_counted_is_said_for_each_frame() {
    let before = Counted { frames: 100, draws: 1000, ..Default::default() };
    let mut now = Counted { frames: 110, draws: 51_000, late: 20, ..Default::default() };
    now.held[On::Mapping as usize] = 30_000_000;
    now.held[On::Heaps as usize] = 10_000_000;
    let each = Each::between(&before, &now).unwrap();
    assert_eq!(each.draws, 5000.0);
    assert_eq!((each.held[On::Mapping as usize], each.held[On::Heaps as usize]), (2000.0, 1000.0));
    assert_eq!(Each::between(&now, &now), None);
}

#[test]
fn cache_reuses_identical_pane_and_invalidates_on_theme_change() {
    let mut overlay = Overlay::default();
    let snap = sample_snapshot();
    let look = Look::default();
    let bar = Says::Bar(bar::Bar::from_hud(&snap, true, true));
    let deck = Says::Deck(snap.clone());
    let pro = Says::Pro(snap);

    let first = overlay.painted(pro.clone(), look.clone(), [2560, 1440], 1.0, false).unwrap();
    assert!(Arc::ptr_eq(&first, &overlay.painted(pro.clone(), look.clone(), [2560, 1440], 1.0, false).unwrap()));
    assert_eq!(first.at, [22, 22]);

    let right = overlay.painted(pro.clone(), look.clone(), [2560, 1440], 1.0, true).unwrap();
    assert_eq!(right.at, [2560 - 22 - right.size[0], 22]);

    // Bar docks horizontally centered.
    let top_bar = overlay.painted(bar.clone(), look.clone(), [2560, 1440], 1.0, false).unwrap();
    assert_eq!(top_bar.at[0], (2560 - top_bar.size[0]) / 2);
    assert_eq!(top_bar.at[1], 22);

    // Bottom corner docks Bar at Bottom-Center.
    let mut bot_look = look.clone();
    bot_look.corner = Some([true, true]);
    let bot_bar = overlay.painted(bar, bot_look, [2560, 1440], 1.0, true).unwrap();
    assert_eq!(bot_bar.at[0], (2560 - bot_bar.size[0]) / 2);
    assert_eq!(bot_bar.at[1], 1440 - 22 - bot_bar.size[1]);

    // Deck fits strictly inside small viewports even at large scale.
    for picture in [[1280, 720], [3840, 2160], [640, 360]] {
        let pane = overlay.painted(deck.clone(), look.clone(), picture, 2.0, true).unwrap();
        assert!((0..2).all(|i| pane.at[i] + pane.size[i] <= picture[i]), "{picture:?}: {:?} at {:?}", pane.size, pane.at);
    }

    // Theme epoch bump invalidates cached Pane immediately.
    let cached_a = overlay.painted(deck.clone(), look.clone(), [1920, 1080], 1.0, true).unwrap();
    let prev = carbon::active();
    let next = if prev == UiTheme::ViceCrimson { UiTheme::TacticalAmber } else { UiTheme::ViceCrimson };
    carbon::set(next);
    let cached_b = overlay.painted(deck, look, [1920, 1080], 1.0, true).unwrap();
    carbon::set(prev);
    assert!(!Arc::ptr_eq(&cached_a, &cached_b), "theme switch must repaint HUD");
}

#[test]
fn it_is_there_before_the_first_frame() {
    let (mut overlay, now) = (Overlay::default(), Instant::now());
    let numbers = Figures::of_frames(&[]);
    for (i, how) in [ALL, MEDIUM, BAR, SMALL].into_iter().enumerate() {
        assert!(overlay.pane(&numbers, how, [1920, 1080], now + EVERY * i as u32).is_some());
    }
}

#[test]
fn nvml_sensor_chips_render_cleanly_when_present_or_absent() {
    let p = UiTheme::ObsidianIce.palette();
    let look = Look::default();
    let ground = look.ground();

    let mut full = sample_snapshot();
    full.gpu_temp_c = Some(72);
    full.gpu_power_w = Some(62.4);
    full.gpu_clock_mhz = Some(2460);
    full.mem_clock_mhz = Some(8001);

    let mut none = full.clone();
    none.gpu_temp_c = None;
    none.gpu_power_w = None;
    none.gpu_clock_mhz = None;
    none.mem_clock_mhz = None;

    let mut partial = full.clone();
    partial.gpu_power_w = None;
    partial.mem_clock_mhz = None;

    for snap in [&full, &partial, &none] {
        let ([bw, bh], btex) = bar::Bar::from_hud(snap, true, true).paint_with(100, &ground, 1920, &p);
        assert!(bw > 120 && bw <= 1920 && bh == 34 && btex.len() == (bw * bh) as usize);

        let ([dw, dh], dtex) = stats::paint_with(snap, false, &look, 100, &ground, &p);
        assert!(dw == 336 && dh > 180 && dtex.len() == (dw * dh) as usize);

        let ([pw, ph], ptex) = stats::paint_with(snap, true, &look, 100, &ground, &p);
        assert!(pw == 356 && ph > dh && ptex.len() == (pw * ph) as usize);
    }

    let ([_, full_h], _) = stats::paint_with(&full, false, &look, 100, &ground, &p);
    let ([_, none_h], _) = stats::paint_with(&none, false, &look, 100, &ground, &p);
    assert!(full_h > none_h, "expected sensor chip row ({full_h}) taller than commit-only row ({none_h})");
    let ([bar_full_w, _], _) = bar::Bar::from_hud(&full, true, true).paint_with(100, &ground, 1920, &p);
    let ([bar_none_w, _], _) = bar::Bar::from_hud(&none, true, true).paint_with(100, &ground, 1920, &p);
    assert!(bar_full_w > bar_none_w, "expected bar with sensors ({bar_full_w}) wider than without ({bar_none_w})");
}
