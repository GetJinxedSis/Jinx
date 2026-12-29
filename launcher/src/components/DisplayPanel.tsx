import { AlertTriangle, Download } from "lucide-react";
import { MonitorInfo, RuntimeSettings } from "../types";
import { isSettingDifferent } from "../presets";
import {
  ChoiceOption,
  ChoicePills,
  matchesSettingFilter,
  SectionCard,
  SettingRow,
  SliderSettingRow,
  ToggleSettingRow,
} from "./SettingControls";

interface DisplayProps {
  settings: RuntimeSettings;
  baseline: RuntimeSettings;
  monitors: MonitorInfo[];
  search: string;
  modifiedOnly: boolean;
  updateSettings: (patch: Partial<RuntimeSettings>) => void;
}

const RES_OPTS: ChoiceOption[] = [
  { value: "default", label: "Game Native", tooltip: "Leaves the console profile's own output resolution untouched" },
  { value: "monitor", label: "Monitor Native", tooltip: "Auto-detects the selected monitor's native resolution at launch" },
  { value: "1280x720", label: "720p" },
  { value: "1664x936", label: "936p" },
  { value: "1920x1080", label: "1080p" },
  { value: "2560x1440", label: "1440p" },
  { value: "3440x1440", label: "3440×1440" },
  { value: "3840x2160", label: "4K" },
  { value: "5120x1440", label: "5120×1440" },
];

const DISPLAY_MODE_OPTS: ChoiceOption[] = [
  { value: "borderless", label: "Borderless", aliases: ["default"], tooltip: "Instant Alt-Tab with full screen coverage" },
  { value: "windowed", label: "Windowed", tooltip: "Standard resizable window" },
  { value: "fullscreen", label: "Fullscreen", tooltip: "Exclusive fullscreen" },
];

const FPS_CAP_OPTS: ChoiceOption[] = [
  { value: "menu", label: "In-Game", tooltip: "Uses the title's own frame-rate target (30/60 FPS)" },
  { value: "30", label: "30" },
  { value: "40", label: "40" },
  { value: "60", label: "60" },
  { value: "120", label: "120" },
  { value: "240", label: "240" },
  { value: "unlimited", label: "Unlimited", aliases: ["0"] },
];

const VSYNC_OPTS: ChoiceOption[] = [
  { value: "default", label: "Off", aliases: ["off"], tooltip: "Runtime default: VSync off (sync interval 0)" },
  { value: "on", label: "On", tooltip: "Forces vertical sync on (LARP_VSYNC=1)" },
];

const TEARING_OPTS: ChoiceOption[] = [
  { value: "default", label: "Allow", aliases: ["off"], tooltip: "Runtime default: DXGI tearing allowed for lowest latency / VRR" },
  { value: "on", label: "Disable", tooltip: "Disables DXGI tearing if VRR flickers or drops signal (LARP_NO_TEARING=1)" },
];

const BG_FPS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Uncapped", aliases: ["off", "0"], tooltip: "No background FPS throttle when unfocused" },
  { value: "15", label: "15 FPS" },
  { value: "30", label: "30 FPS" },
  { value: "60", label: "60 FPS" },
];

const HDR_NITS_OPTS: ChoiceOption[] = [
  { value: "display", label: "Windows Peak", tooltip: "Uses the peak luminance reported by Windows Display Settings" },
  { value: "400", label: "400" },
  { value: "600", label: "600" },
  { value: "800", label: "800" },
  { value: "1000", label: "1000" },
  { value: "1500", label: "1500" },
  { value: "2000", label: "2000" },
];

const HDR_TONEMAP_OPTS: ChoiceOption[] = [
  { value: "renodrt", label: "RenoDRT", tooltip: "Runtime default HDR tone mapper" },
  { value: "renodx", label: "RenoDX" },
  { value: "aces", label: "ACES" },
  { value: "dice", label: "DICE" },
  { value: "reinhard", label: "Reinhard" },
  { value: "psychov", label: "PsychoV" },
  { value: "game", label: "Game Native" },
  { value: "off", label: "Off" },
];

export function DisplaySyncPanel({
  settings: s,
  baseline: base,
  monitors,
  search,
  modifiedOnly,
  updateSettings,
}: DisplayProps) {
  const monitorOpts: ChoiceOption[] = [
    { value: "primary", label: "Primary Display" },
    ...monitors.map((m) => ({
      value: m.deviceName,
      label: m.label,
    })),
  ];

  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...text: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...text);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Display, Window & Frame Pacing"
        description="Your monitor, output resolution, FPS cap, and swap-chain preferences — never overwritten by presets."
        scope="rig"
        badge="Window & Sync"
        layout="grid"
      >
        {show("resolution", "Output Resolution", "1080p 1440p 4k monitor native") && (
          <SettingRow
            label="Output Resolution"
            description="Game render & window target resolution."
            f10Live
            stacked
            isModified={diff("resolution")}
            defaultLabel="Game Native"
            onReset={() => updateSettings({ resolution: base.resolution })}
          >
            <ChoicePills
              value={s.resolution}
              defaultValue={base.resolution}
              options={RES_OPTS}
              onChange={(v) => updateSettings({ resolution: v })}
            />
          </SettingRow>
        )}

        {show("fpsCap", "Frame Rate Cap", "fps 30 40 60 120 unlimited") && (
          <SettingRow
            label="Frame Rate Cap"
            description="Ceiling on rendered frames per second."
            f10Live
            stacked
            isModified={diff("fpsCap")}
            defaultLabel="In-Game"
            onReset={() => updateSettings({ fpsCap: base.fpsCap })}
          >
            <ChoicePills
              value={s.fpsCap}
              defaultValue={base.fpsCap}
              options={FPS_CAP_OPTS}
              onChange={(v) => updateSettings({ fpsCap: v })}
            />
          </SettingRow>
        )}

        {show("displayMode", "Display Mode", "borderless windowed fullscreen") && (
          <SettingRow
            label="Display Mode"
            description="Borderless gives instant Alt-Tab with full screen coverage."
            stacked
            isModified={diff("displayMode")}
            defaultLabel="Borderless"
            onReset={() => updateSettings({ displayMode: base.displayMode, borderless: true })}
          >
            <ChoicePills
              value={s.displayMode}
              defaultValue={base.displayMode}
              options={DISPLAY_MODE_OPTS}
              onChange={(v) => updateSettings({ displayMode: v, borderless: v === "borderless" })}
            />
          </SettingRow>
        )}

        {show("monitor", "Target Monitor", "display screen") && (
          <SettingRow
            label="Target Monitor"
            description="Choose which connected display Jinx opens on."
            isModified={diff("monitor")}
            defaultLabel="Primary"
            onReset={() => updateSettings({ monitor: "primary" })}
          >
            <ChoicePills
              value={s.monitor}
              defaultValue="primary"
              options={monitorOpts}
              forceSelect
              onChange={(v) => updateSettings({ monitor: v })}
            />
          </SettingRow>
        )}

        {show("vsync", "VSync", "vertical sync tearing") && (
          <SettingRow
            label="VSync"
            description="Keep Off on G-Sync & FreeSync displays."
            isModified={diff("vsync")}
            defaultLabel="Off"
            onReset={() => updateSettings({ vsync: base.vsync })}
          >
            <ChoicePills
              value={s.vsync}
              defaultValue={base.vsync}
              options={VSYNC_OPTS}
              onChange={(v) => updateSettings({ vsync: v })}
            />
          </SettingRow>
        )}

        {show("noTearing", "DXGI Tearing", "vrr flicker") && (
          <SettingRow
            label="DXGI Tearing"
            description="Disable if VRR flickers or your display drops signal."
            isModified={diff("noTearing")}
            defaultLabel="Allow"
            onReset={() => updateSettings({ noTearing: base.noTearing })}
          >
            <ChoicePills
              value={s.noTearing}
              defaultValue={base.noTearing}
              options={TEARING_OPTS}
              onChange={(v) => updateSettings({ noTearing: v })}
            />
          </SettingRow>
        )}

        {show("backgroundFps", "Unfocused / Alt-Tab FPS", "background throttle") && (
          <SettingRow
            label="Background FPS Cap"
            description="Throttles frame rate while alt-tabbed to cut heat & fan noise."
            stacked
            isModified={diff("backgroundFps")}
            defaultLabel="Uncapped"
            onReset={() => updateSettings({ backgroundFps: base.backgroundFps })}
          >
            <ChoicePills
              value={s.backgroundFps}
              defaultValue={base.backgroundFps}
              options={BG_FPS_OPTS}
              onChange={(v) => updateSettings({ backgroundFps: v })}
            />
          </SettingRow>
        )}

        {show("noLetterbox", "Remove Cutscene Letterbox", "black bars ultrawide aspect") && (
          <ToggleSettingRow
            label="Remove Cutscene Letterbox Bars"
            description="Removes top/bottom black letterbox bars during in-engine cutscenes (LARP_NO_LETTERBOX)."
            checked={s.noLetterbox}
            defaultValue={base.noLetterbox}
            onChange={(v) => updateSettings({ noLetterbox: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Native HDR Calibration"
        description="10-bit/16-bit HDR swapchain, paper white, peak luminance, and tone mapper."
        scope="rig"
        badge={s.hdr ? "HDR Active" : "SDR"}
        collapsible
        defaultCollapsed={!s.hdr}
        layout="grid"
      >
        {show("hdr", "Enable Native HDR", "hdr10 scrgb") && (
          <ToggleSettingRow
            label="Enable Native HDR"
            description="Activates native HDR output (requires Windows HDR enabled)."
            checked={s.hdr}
            defaultValue={base.hdr}
            onChange={(v) => updateSettings({ hdr: v })}
          />
        )}

        {show("hdrAuto", "Auto-Enable Windows HDR", "auto switch") && (
          <ToggleSettingRow
            label="Auto-Switch Windows HDR"
            description="Automatically toggles Windows HDR on launch and restores SDR on exit."
            checked={s.hdrAuto}
            defaultValue={base.hdrAuto}
            onChange={(v) => updateSettings({ hdrAuto: v })}
            dimmed={!s.hdr}
          />
        )}

        {show("hdrPaperWhite", "HDR Paper White", "nits brightness ui") && (
          <SliderSettingRow
            label="HDR Paper White (UI & Midtones)"
            description="Reference diffuse white level in nits."
            value={s.hdrPaperWhite}
            defaultValue={base.hdrPaperWhite}
            min={80}
            max={400}
            step={10}
            formatValue={(v) => `${v} nits`}
            onChange={(v) => updateSettings({ hdrPaperWhite: v })}
            dimmed={!s.hdr}
          />
        )}

        {show("hdrMaxNits", "HDR Peak Luminance", "nits oled") && (
          <SettingRow
            label="HDR Peak Luminance (nits)"
            description="Maximum highlight brightness cap for your display."
            stacked
            isModified={diff("hdrMaxNits")}
            defaultLabel="Windows Peak"
            onReset={() => updateSettings({ hdrMaxNits: base.hdrMaxNits })}
            dimmed={!s.hdr}
          >
            <ChoicePills
              value={s.hdrMaxNits}
              defaultValue={base.hdrMaxNits}
              options={HDR_NITS_OPTS}
              onChange={(v) => updateSettings({ hdrMaxNits: v })}
            />
          </SettingRow>
        )}

        {show("hdrTonemap", "HDR Tone Mapper", "renodrt renodx aces dice") && (
          <SettingRow
            label="HDR Tone Mapper"
            description="Highlight roll-off and color grading curve."
            f10Live
            stacked
            isModified={diff("hdrTonemap")}
            defaultLabel="RenoDRT"
            onReset={() => updateSettings({ hdrTonemap: base.hdrTonemap })}
            dimmed={!s.hdr}
          >
            <ChoicePills
              value={s.hdrTonemap}
              defaultValue={base.hdrTonemap}
              options={HDR_TONEMAP_OPTS}
              onChange={(v) => updateSettings({ hdrTonemap: v })}
            />
          </SettingRow>
        )}

        {show("hdrBrightness", "HDR Midtone Brightness", "hdr400 lift exposure") && (
          <SliderSettingRow
            label="HDR Midtone Brightness"
            description="Non-peak HDR brightness multiplier (live in F10) to lift midtones on HDR400 displays."
            value={s.hdrBrightness}
            defaultValue={base.hdrBrightness}
            min={0.5}
            max={2.0}
            step={0.05}
            formatValue={(v) => `${v.toFixed(2)}×`}
            onChange={(v) => updateSettings({ hdrBrightness: v })}
            dimmed={!s.hdr}
          />
        )}
      </SectionCard>
    </div>
  );
}

const UPSCALER_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (DLSS→FSR)", tooltip: "Uses NVIDIA DLSS when available, otherwise falls back to AMD FSR" },
  { value: "dlss", label: "DLSS" },
  { value: "dlss-rr", label: "DLSS-RR", tooltip: "DLSS Super Resolution + AI Ray Reconstruction denoiser" },
  { value: "fsr", label: "FSR" },
  { value: "xess", label: "XeSS" },
  { value: "off", label: "Native (Off)", aliases: ["native"] },
];

const UPSCALER_MODE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (Perf 50%)", tooltip: "Runtime default render scale: Performance (50%)" },
  { value: "native", label: "Native 100%" },
  { value: "ultra quality", label: "Ultra 77%" },
  { value: "quality", label: "Quality 67%" },
  { value: "balanced", label: "Balanced 58%" },
  { value: "performance", label: "Perf 50%" },
  { value: "ultra performance", label: "Ultra Perf 33%" },
];

const DLSS_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto", tooltip: "NVIDIA's per-mode default transformer preset (NGX preset 0)" },
  { value: "m", label: "M (Fast)" },
  { value: "l", label: "L (Sharp)" },
  { value: "k", label: "K (Stable)" },
  { value: "j", label: "J (Legacy)" },
];

const SHARPEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Off", aliases: ["off"], tooltip: "Runtime default: post-upscale sharpening disabled" },
  { value: "0.1", label: "0.1" },
  { value: "0.2", label: "0.2" },
  { value: "0.3", label: "0.3" },
  { value: "0.5", label: "0.5" },
  { value: "0.7", label: "0.7" },
  { value: "1", label: "1.0" },
];

const SHARPEN_MODE_OPTS: ChoiceOption[] = [
  { value: "cas", label: "FidelityFX CAS", tooltip: "AMD FidelityFX Contrast Adaptive Sharpening — crisp without ringing" },
  { value: "nis", label: "NVIDIA NIS", tooltip: "NVIDIA Image Scaling compute sharpen pass" },
];

const TEX_BIAS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (NVIDIA)", tooltip: "NVIDIA DLSS guide curve — sharp textures without moiré" },
  { value: "nyquist", label: "Nyquist (Soft)", tooltip: "Softer Nyquist anti-shimmer auto curve" },
  { value: "0", label: "0 (Raw)" },
  { value: "0.25", label: "0.25" },
  { value: "0.5", label: "0.50" },
  { value: "0.75", label: "0.75" },
  { value: "1", label: "1.00" },
];

const MIP_BIAS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "Leaves sampler MipLODBias untouched (LARP_MIP_BIAS unset)" },
  { value: "auto", label: "Auto (DLSS)", tooltip: "NVIDIA DLSS formula: log2(render/display) - 1.0 on mip-filtered samplers" },
  { value: "auto-soft", label: "Auto-Soft (XeSS)", tooltip: "Softer flicker-free curve: log2(render/display) on mip-filtered samplers" },
  { value: "-0.5", label: "-0.5" },
  { value: "-1.0", label: "-1.0" },
  { value: "-1.5", label: "-1.5" },
];

const RR_BLEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Game Denoiser", aliases: ["off"], tooltip: "Uses the game's built-in temporal RT denoiser blend (default)" },
  { value: "0.5", label: "Half (0.5)" },
  { value: "0", label: "Bypass (Raw 1-Frame)" },
];

const PAUSE_IDLE_SECS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "No idle throttling on pause/shop menus" },
  { value: "30", label: "30s" },
  { value: "60", label: "60s" },
  { value: "120", label: "2m" },
  { value: "300", label: "5m" },
];

const PAUSE_IDLE_FPS_OPTS: ChoiceOption[] = [
  { value: "5", label: "5 FPS" },
  { value: "10", label: "10 FPS" },
  { value: "15", label: "15 FPS" },
  { value: "30", label: "30 FPS" },
];

const RR_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (F on 580+)", tooltip: "Preset F on NVIDIA 580+ drivers, auto-downgrades to E on older drivers" },
  { value: "d", label: "D" },
  { value: "e", label: "E" },
  { value: "f", label: "F" },
];

const BEER_RR_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "Standard DLSS Ray Reconstruction without raw reflection chain" },
  { value: "arm", label: "Arm (Hot-Swap)", tooltip: "Arms Beer RR raw reflection pipeline at boot so it can be toggled live" },
  { value: "1", label: "On (Beer RR)", tooltip: "Enables Beer RR raw reflections & surface guide chain at boot (requires Ultra reflections)" },
];

const RR_MASK_OPTS: ChoiceOption[] = [
  { value: "bias", label: "Bias", tooltip: "Continuous reactive + spatial-contrast firefly mask bound as current-color bias" },
  { value: "responsivity", label: "Responsivity", tooltip: "Binds continuous R16F mask to DLSSD.ResponsivityMask" },
  { value: "off", label: "Off", tooltip: "Disables the continuous RR reactive/firefly mask" },
];

const FG_CAMERA_OPTS: ChoiceOption[] = [
  { value: "projection", label: "Projection", tooltip: "Clean projection-only camera with identity reprojection; relies on title motion vectors" },
  { value: "real", label: "Real CPU", tooltip: "Passes CPU-captured per-frame title camera transforms to Streamline DLSS-G" },
];

const RR_SCALE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Follow Upscaler" },
  { value: "native", label: "100%" },
  { value: "quality", label: "67%" },
  { value: "balanced", label: "58%" },
  { value: "performance", label: "50%" },
  { value: "ultra performance", label: "33%" },
];

const FG_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", aliases: ["default"], tooltip: "Frame generation disabled" },
  { value: "2x", label: "2×" },
  { value: "3x", label: "3×", tooltip: "Multi-Frame Gen (MFG / XeMFG)" },
  { value: "4x", label: "4×", tooltip: "Multi-Frame Gen (MFG / XeMFG)" },
  { value: "5x", label: "5×", tooltip: "MVFG / External MFG Unlocker" },
  { value: "6x", label: "6×", tooltip: "MVFG / External MFG Unlocker" },
];

const FG_GEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (DLSS→FSR)", tooltip: "Uses NVIDIA DLSS FG when available, otherwise falls back to AMD FSR FG" },
  { value: "dlss", label: "DLSS" },
  { value: "skodar", label: "Skodar" },
  { value: "fsr", label: "FSR" },
  { value: "xess", label: "XeSS FG" },
  { value: "mvfg", label: "MVFG" },
];

const DLSS_DELIVERY_OPTS: ChoiceOption[] = [
  { value: "streamline", label: "Streamline", tooltip: "Driver-paced proxy swap chain (bin\\streamline\\); supports built-in & external MFG Unlocker; incompatible with Frame Warp" },
  { value: "native", label: "Native NGX", tooltip: "Host-paced presenter (dlssfg.rs); compatible with Reflex 2 Frame Warp and built-in Ada MFG Unlocker" },
];

const WARP_BACKEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (NGX→Native)" },
  { value: "ngx", label: "NGX Latewarp" },
  { value: "native", label: "Native HLSL" },
];

const REFLEX_OPTS: ChoiceOption[] = [
  { value: "default", label: "On", aliases: ["on"], tooltip: "Runtime default: NVIDIA Reflex On" },
  { value: "off", label: "Off" },
  { value: "boost", label: "On + Boost" },
];

const FG_TARGET_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Fixed)" },
  { value: "auto", label: "Auto (Cap)" },
  { value: "60", label: "60" },
  { value: "90", label: "90" },
  { value: "120", label: "120" },
  { value: "144", label: "144" },
  { value: "165", label: "165" },
  { value: "240", label: "240" },
  { value: "360", label: "360" },
];

const FG_MIN_FPS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off" },
  { value: "30", label: "30" },
  { value: "40", label: "40" },
  { value: "45", label: "45" },
  { value: "50", label: "50" },
  { value: "60", label: "60" },
  { value: "80", label: "80" },
  { value: "100", label: "100" },
  { value: "120", label: "120" },
];

const FG_HUDLESS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "On (Auto)", aliases: ["on"], tooltip: "Runtime default: HUD-less masking enabled for sharp UI" },
  { value: "off", label: "Off" },
];

export function UpscalingPanel({
  settings: s,
  baseline: base,
  search,
  modifiedOnly,
  updateSettings,
  mfgDllInstalled = true,
  mfgInstalling = false,
  onInstallMfg,
  latewarpDllInstalled = true,
  latewarpInstalling = false,
  onInstallLatewarp,
}: Omit<DisplayProps, "monitors"> & {
  mfgDllInstalled?: boolean;
  mfgInstalling?: boolean;
  onInstallMfg?: () => void;
  latewarpDllInstalled?: boolean;
  latewarpInstalling?: boolean;
  onInstallLatewarp?: () => void;
}) {
  const upscalerLc = s.upscaler.toLowerCase();
  const isDlss = upscalerLc === "dlss" || upscalerLc === "dlss-rr" || upscalerLc === "default";
  const isRr = upscalerLc === "dlss-rr";
  const fgActive = s.frameGen !== "off" && s.frameGen !== "default";
  const fgGenLc = s.frameGenerator.toLowerCase();
  const isDlssOrAutoFg = fgGenLc === "" || fgGenLc === "default" || fgGenLc === "dlss";
  const isSkodarFg = fgGenLc === "skodar";
  const isXessFg = fgGenLc === "xess";
  const isHostPacedNonDlss = fgGenLc === "fsr" || fgGenLc === "mvfg" || fgGenLc === "ditto";

  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...text: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...text);
  const hasQuery = search.trim().length > 0;
  const showWhen = <K extends keyof RuntimeSettings>(
    active: boolean,
    k: K,
    ...text: string[]
  ) => {
    if (!matchesSettingFilter(search, modifiedOnly, diff(k), ...text)) return false;
    return active || hasQuery || (modifiedOnly && diff(k));
  };
  const showFgGenBanner = isSkodarFg || isXessFg || isHostPacedNonDlss;
  const showStreamlineBanner = s.frameWarp;
  const showMfgBanner = s.mfgUnlocker && !mfgDllInstalled;
  const showFrameWarpBanner =
    s.frameWarp && s.frameWarpBackend !== "native" && !latewarpDllInstalled;
  const showFgHint = !fgActive && !hasQuery && !modifiedOnly;
  const frameWarpFull = showFrameWarpBanner || showFgHint;

  return (
    <div className="space-y-5">
      <SectionCard
        title="Super Resolution & Upscaling"
        description="Your preferred upscaler, render scale, sharpening, and DLSS Ray Reconstruction."
        scope="rig"
        badge={s.upscaler.toUpperCase()}
        layout="grid"
      >
        {show("upscaler", "Upscaler", "dlss fsr xess native ray reconstruction") && (
          <SettingRow
            label="Upscaler"
            description="Hardware super-resolution backend."
            f10Live
            stacked
            isModified={diff("upscaler")}
            defaultLabel="Auto (DLSS→FSR)"
            onReset={() => updateSettings({ upscaler: base.upscaler })}
          >
            <ChoicePills
              value={s.upscaler}
              defaultValue={base.upscaler}
              options={UPSCALER_OPTS}
              onChange={(v) => updateSettings({ upscaler: v })}
            />
          </SettingRow>
        )}

        {showWhen(upscalerLc !== "off", "upscalerMode", "Upscaler Quality Mode", "dlaa quality balanced performance") && (
          <SettingRow
            label="Quality Mode"
            description="Internal render resolution scale."
            f10Live
            stacked
            isModified={diff("upscalerMode")}
            defaultLabel="Auto (Perf 50%)"
            onReset={() => updateSettings({ upscalerMode: base.upscalerMode })}
            dimmed={upscalerLc === "off"}
          >
            <ChoicePills
              value={s.upscalerMode}
              defaultValue={base.upscalerMode}
              options={UPSCALER_MODE_OPTS}
              onChange={(v) => updateSettings({ upscalerMode: v })}
            />
          </SettingRow>
        )}

        {showWhen(isDlss, "dlssPreset", "DLSS Transformer Preset", "preset j k l m") && (
          <SettingRow
            label="DLSS Preset"
            description="Transformer model selection for NVIDIA DLSS."
            stacked
            isModified={diff("dlssPreset")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ dlssPreset: base.dlssPreset })}
            dimmed={!isDlss}
          >
            <ChoicePills
              value={s.dlssPreset}
              defaultValue={base.dlssPreset}
              options={DLSS_PRESET_OPTS}
              onChange={(v) => updateSettings({ dlssPreset: v })}
            />
          </SettingRow>
        )}

        {showWhen(upscalerLc !== "off", "upscalerSharpening", "Upscaler Sharpening", "cas nis sharpness") && (
          <SettingRow
            label="Post-Upscale Sharpening"
            description="Sharpening strength after upscaling (CAS or NIS under DLSS)."
            f10Live
            stacked
            isModified={diff("upscalerSharpening")}
            defaultLabel="Off"
            onReset={() => updateSettings({ upscalerSharpening: base.upscalerSharpening })}
          >
            <ChoicePills
              value={s.upscalerSharpening}
              defaultValue={base.upscalerSharpening}
              options={SHARPEN_OPTS}
              onChange={(v) => updateSettings({ upscalerSharpening: v })}
            />
          </SettingRow>
        )}

        {showWhen(isDlss, "sharpenMode", "Sharpening Algorithm", "cas nis fidelityfx") && (
          <SettingRow
            label="DLSS Sharpening Mode"
            description="FidelityFX CAS (clean, low ringing) or NVIDIA Image Scaling compute sharpen."
            f10Live
            isModified={diff("sharpenMode")}
            defaultLabel="FidelityFX CAS"
            onReset={() => updateSettings({ sharpenMode: base.sharpenMode })}
          >
            <ChoicePills
              value={s.sharpenMode}
              defaultValue={base.sharpenMode}
              options={SHARPEN_MODE_OPTS}
              onChange={(v) => updateSettings({ sharpenMode: v })}
            />
          </SettingRow>
        )}

        {showWhen(upscalerLc !== "off", "textureBias", "Upscaler Texture Bias", "lod sharpness nyquist") && (
          <SettingRow
            label="Upscaler Texture Bias"
            description="Built-in upscaler mip curve (Auto = NVIDIA guide, Nyquist = softer anti-shimmer)."
            f10Live
            stacked
            isModified={diff("textureBias")}
            defaultLabel="Auto (NVIDIA)"
            onReset={() => updateSettings({ textureBias: base.textureBias })}
          >
            <ChoicePills
              value={s.textureBias}
              defaultValue={base.textureBias}
              options={TEX_BIAS_OPTS}
              onChange={(v) => updateSettings({ textureBias: v })}
            />
          </SettingRow>
        )}

        {show("mipBias", "Sampler Mip LOD Bias Override", "LARP_MIP_BIAS auto-soft dlss xess texture sharpness") && (
          <SettingRow
            label="Sampler Mip LOD Bias Override (LARP_MIP_BIAS)"
            description="Optional D3D12 sampler-level LOD offset (leave Off unless overriding sampler sharpness directly)."
            stacked
            isModified={diff("mipBias")}
            defaultLabel="Off"
            onReset={() => updateSettings({ mipBias: base.mipBias })}
          >
            <ChoicePills
              value={s.mipBias || "off"}
              defaultValue={base.mipBias}
              options={MIP_BIAS_OPTS}
              onChange={(v) => updateSettings({ mipBias: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "rrMode", "Ray Reconstruction Scale", "rr quality balanced") && (
          <SettingRow
            label="RR Render Scale"
            description="Independent render scale for DLSS Ray Reconstruction."
            f10Live
            stacked
            isModified={diff("rrMode")}
            defaultLabel="Follow Upscaler"
            onReset={() => updateSettings({ rrMode: base.rrMode })}
          >
            <ChoicePills
              value={s.rrMode}
              defaultValue={base.rrMode}
              options={RR_SCALE_OPTS}
              onChange={(v) => updateSettings({ rrMode: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "rrPreset", "Ray Reconstruction Preset", "rr model d e f") && (
          <SettingRow
            label="RR Model Preset"
            description="Transformer denoiser model for Ray Reconstruction."
            f10Live
            stacked
            isModified={diff("rrPreset")}
            defaultLabel="Auto (F on 580+)"
            onReset={() => updateSettings({ rrPreset: base.rrPreset })}
          >
            <ChoicePills
              value={s.rrPreset}
              defaultValue={base.rrPreset}
              options={RR_PRESET_OPTS}
              onChange={(v) => updateSettings({ rrPreset: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "rrRtBlend", "RR RT Temporal Blend", "ray reconstruction denoiser") && (
          <SettingRow
            label="RR RT Temporal Blend"
            description="Controls temporal RT blending when DLSS Ray Reconstruction is active."
            stacked
            isModified={diff("rrRtBlend")}
            defaultLabel="Game Denoiser"
            onReset={() => updateSettings({ rrRtBlend: base.rrRtBlend })}
          >
            <ChoicePills
              value={s.rrRtBlend}
              defaultValue={base.rrRtBlend}
              options={RR_BLEND_OPTS}
              onChange={(v) => updateSettings({ rrRtBlend: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "dlssRrMask", "RR Reactive & Firefly Mask", "bias responsivity ghosting") && (
          <SettingRow
            label="RR Reactive / Firefly Mask"
            description="Continuous mask combining title reactive masks with a 3×3 firefly contrast guard."
            stacked
            isModified={diff("dlssRrMask")}
            defaultLabel="Bias"
            onReset={() => updateSettings({ dlssRrMask: base.dlssRrMask })}
          >
            <ChoicePills
              value={s.dlssRrMask}
              defaultValue={base.dlssRrMask}
              options={RR_MASK_OPTS}
              onChange={(v) => updateSettings({ dlssRrMask: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "rrSanitizeColor", "RR Firefly / NaN Guard", "sanitize hdr color blobs") && (
          <ToggleSettingRow
            label="RR HDR Color NaN / Firefly Guard"
            description="Sanitizes NaN/Inf/negative HDR pixels before DLSS-RR evaluation to prevent temporal blobs."
            checked={s.rrSanitizeColor}
            defaultValue={base.rrSanitizeColor}
            onChange={(v) => updateSettings({ rrSanitizeColor: v })}
          />
        )}

        {showWhen(isRr, "beerRr", "Beer RR Raw Reflections", "raw reflections rr_raw denoiser bypass") && (
          <SettingRow
            label="Beer RR Raw Reflections (LARP_RR_RAW)"
            description="Feeds raw reflection rays + surface guides directly to DLSS-RR (holds Reflection Quality at Ultra when armed)."
            stacked
            isModified={diff("beerRr")}
            defaultLabel="Off"
            onReset={() => updateSettings({ beerRr: base.beerRr })}
          >
            <ChoicePills
              value={s.beerRr}
              defaultValue={base.beerRr}
              options={BEER_RR_OPTS}
              onChange={(v) => updateSettings({ beerRr: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "sunRr", "RR Sun Shadows", "sun shadows rr_sun") && (
          <ToggleSettingRow
            label="RR Sun Shadow Latch (LARP_SUN_RR)"
            description="Coordinates per-frame sun-shadow denoising with DLSS Ray Reconstruction."
            checked={s.sunRr}
            defaultValue={base.sunRr}
            onChange={(v) => updateSettings({ sunRr: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Frame Generation, Latency & Idle Power"
        description="DLSS / FSR / XeSS / MVFG frame generation, Reflex pacing, and menu power saving."
        scope="rig"
        badge={fgActive ? `FG ${s.frameGen.toUpperCase()}` : "FG Off"}
        layout="grid"
      >
        {show("frameGen", "Frame Generation", "2x 3x 4x mfg mvfg") && (
          <SettingRow
            label="Frame Generation"
            description="Interpolates frames for higher smoothness (uses extra VRAM)."
            f10Live
            stacked
            isModified={diff("frameGen")}
            defaultLabel="Off"
            onReset={() => updateSettings({ frameGen: base.frameGen })}
          >
            <ChoicePills
              value={s.frameGen}
              defaultValue={base.frameGen}
              options={FG_OPTS}
              onChange={(v) => updateSettings({ frameGen: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "frameGenerator", "Frame Generator Backend", "dlss fsr mvfg skodar xess") && (
          <div className={showFgGenBanner ? "@3xl:col-span-full bg-[#101014]" : "contents"}>
            <SettingRow
              label="Generator Backend"
              description="Which frame interpolation backend to use."
              f10Live
              stacked
              isModified={diff("frameGenerator")}
              defaultLabel="Auto (DLSS→FSR)"
              onReset={() => updateSettings({ frameGenerator: base.frameGenerator })}
              dimmed={!fgActive}
              fullWidth={showFgGenBanner}
            >
              <ChoicePills
                value={s.frameGenerator}
                defaultValue={base.frameGenerator}
                options={FG_GEN_OPTS}
                onChange={(v) => updateSettings({ frameGenerator: v })}
              />
            </SettingRow>
            {isSkodarFg && (
              <div className="mx-5 mb-3 px-3.5 py-2 rounded-xl bg-amber-500/8 border border-amber-400/25 text-[11.5px] text-amber-100/90">
                <strong className="text-amber-300">Skodar</strong> always uses its own{" "}
                <span className="font-mono">bin\streamline\</span> proxy swap chain (3 buffers), ignores DLSS Delivery Mode, and is{" "}
                <strong>incompatible with Reflex 2 Frame Warp</strong> (launcher automatically falls back to DLSS Native NGX when Frame Warp is enabled).
              </div>
            )}
            {isXessFg && (
              <div className="mx-5 mb-3 px-3.5 py-2 rounded-xl bg-sky-500/8 border border-sky-400/25 text-[11.5px] text-sky-100/90">
                <strong className="text-sky-300">Intel XeSS FG</strong> uses its own Intel XeLL pacer (pauses NVAPI Reflex automatically), unlocks native{" "}
                <strong>2×–4× Multi-Frame Generation</strong> on XeSS SDK 3.0+ (<span className="font-mono">bin\xess\libxess_fg.dll</span>), and is{" "}
                <strong>incompatible with Reflex 2 Frame Warp</strong> (launcher falls back to DLSS Native NGX when Frame Warp is enabled).
              </div>
            )}
            {isHostPacedNonDlss && (
              <div className="mx-5 mb-3 px-3.5 py-2 rounded-xl bg-emerald-500/8 border border-emerald-400/25 text-[11.5px] text-emerald-100/90">
                <strong className="text-emerald-300">{fgGenLc === "fsr" ? "AMD FSR FG (2× max)" : "MVFG (2×–6×, any GPU)"}</strong>{" "}
                runs directly on the host-paced native presenter (never routed through Streamline) and is{" "}
                <strong>compatible with Reflex 2 Frame Warp</strong>.
              </div>
            )}
          </div>
        )}

        {show("reflex", "NVIDIA Reflex", "low latency boost") && (
          <SettingRow
            label="NVIDIA Reflex"
            description="Minimizes render queue latency on NVIDIA GPUs (Streamline/Skodar force On; XeSS FG uses XeLL)."
            f10Live
            isModified={diff("reflex")}
            defaultLabel="On"
            onReset={() => updateSettings({ reflex: base.reflex })}
          >
            <ChoicePills
              value={s.reflex}
              defaultValue={base.reflex}
              options={REFLEX_OPTS}
              onChange={(v) => updateSettings({ reflex: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive && isDlssOrAutoFg, "streamline", "DLSS Delivery Mode Streamline Native NGX", "sl interposer") && (
          <div className={showStreamlineBanner ? "@3xl:col-span-full bg-[#101014]" : "contents"}>
            <SettingRow
              label="DLSS Delivery Mode"
              description={
                s.frameWarp
                  ? "Locked to Native NGX while Reflex 2 Frame Warp is active."
                  : "Streamline uses NVIDIA's proxy swap chain. Native NGX uses the host-paced presenter (supports Frame Warp)."
              }
              isModified={diff("streamline")}
              defaultLabel="Streamline"
              onReset={() => updateSettings({ streamline: base.streamline })}
              dimmed={!fgActive || s.frameWarp}
              fullWidth={showStreamlineBanner}
            >
              <ChoicePills
                value={s.frameWarp ? "native" : s.streamline ? "streamline" : "native"}
                defaultValue="streamline"
                options={DLSS_DELIVERY_OPTS}
                onChange={(v) => {
                  if (s.frameWarp) return;
                  updateSettings({ streamline: v === "streamline" });
                }}
              />
            </SettingRow>
            {s.frameWarp && (
              <div className="mx-5 mb-3 px-3.5 py-2 rounded-xl bg-amber-500/8 border border-amber-400/25 text-[11.5px] text-amber-100/90">
                <strong className="text-amber-300">Reflex 2 Frame Warp</strong> requires the host-paced native presenter — Streamline proxy swap chains (DLSS Streamline, Skodar, and XeSS FG) are automatically disabled at launch.
              </div>
            )}
          </div>
        )}

        {showWhen(fgActive, "fgCamera", "FG Camera Mode", "projection real streamline camera") && (
          <SettingRow
            label="FG Camera Mode"
            description="Projection relies cleanly on title motion vectors; Real CPU passes per-frame camera matrices."
            isModified={diff("fgCamera")}
            defaultLabel="Projection"
            onReset={() => updateSettings({ fgCamera: base.fgCamera })}
            dimmed={!fgActive}
          >
            <ChoicePills
              value={s.fgCamera}
              defaultValue={base.fgCamera}
              options={FG_CAMERA_OPTS}
              onChange={(v) => updateSettings({ fgCamera: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "fgHudless", "HUD-less Frame Masking", "sharp minimap ui") && (
          <SettingRow
            label="HUD-less Masking"
            description="Keeps reticles and minimap crisp during frame generation."
            isModified={diff("fgHudless")}
            defaultLabel="On (Auto)"
            onReset={() => updateSettings({ fgHudless: base.fgHudless })}
            dimmed={!fgActive}
          >
            <ChoicePills
              value={s.fgHudless}
              defaultValue={base.fgHudless}
              options={FG_HUDLESS_OPTS}
              onChange={(v) => updateSettings({ fgHudless: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "fgTarget", "Dynamic FG Target FPS", "adaptive frame gen") && (
          <SettingRow
            label="Dynamic FG Target (FPS)"
            description="Auto-scales multiplier to hold a target refresh rate."
            stacked
            isModified={diff("fgTarget")}
            defaultLabel="Off (Fixed)"
            onReset={() => updateSettings({ fgTarget: base.fgTarget })}
            dimmed={!fgActive}
          >
            <ChoicePills
              value={s.fgTarget}
              defaultValue={base.fgTarget}
              options={FG_TARGET_OPTS}
              onChange={(v) => updateSettings({ fgTarget: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "fgMinFps", "Minimum Base FPS Guard", "input feel") && (
          <SettingRow
            label="Min Base FPS Guard"
            description="Steps down FG multiplier if real FPS dips below threshold."
            stacked
            isModified={diff("fgMinFps")}
            defaultLabel="Off"
            onReset={() => updateSettings({ fgMinFps: base.fgMinFps })}
            dimmed={!fgActive}
          >
            <ChoicePills
              value={s.fgMinFps}
              defaultValue={base.fgMinFps}
              options={FG_MIN_FPS_OPTS}
              onChange={(v) => updateSettings({ fgMinFps: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "movieGate", "Bink Movie FG Gate", "LARP_MOVIE_GATE letterbox video cutscene") && (
          <ToggleSettingRow
            label="Bink Movie FG Gate (LARP_MOVIE_GATE)"
            description="Pauses FG during full-screen Bink movies to prevent letterbox flicker (keeps FG on for in-world TVs)."
            checked={s.movieGate}
            defaultValue={base.movieGate}
            onChange={(v) => updateSettings({ movieGate: v })}
            dimmed={!fgActive}
          />
        )}

        {show("pauseIdleSecs", "Pause-Menu Idle Power Saver", "LARP_PAUSE_IDLE_SECS laptop thermals power") && (
          <SettingRow
            label="Pause-Menu Power Saver (LARP_PAUSE_IDLE_SECS)"
            description="Throttles idle pause/shop menus and holds FG off after inactivity to cool laptop GPUs (instant wake)."
            stacked
            isModified={diff("pauseIdleSecs")}
            defaultLabel="Off"
            onReset={() => updateSettings({ pauseIdleSecs: base.pauseIdleSecs })}
          >
            <ChoicePills
              value={s.pauseIdleSecs || "off"}
              defaultValue={base.pauseIdleSecs}
              options={PAUSE_IDLE_SECS_OPTS}
              onChange={(v) => updateSettings({ pauseIdleSecs: v })}
            />
          </SettingRow>
        )}

        {showWhen(s.pauseIdleSecs !== "off" && Boolean(s.pauseIdleSecs), "pauseIdleFps", "Idle Pause Target FPS", "LARP_PAUSE_IDLE_FPS") && (
          <SettingRow
            label="Idle Pause FPS Cap (LARP_PAUSE_IDLE_FPS)"
            description="Target framerate while Pause-Menu Power Saver is engaged."
            stacked
            isModified={diff("pauseIdleFps")}
            defaultLabel="5 FPS"
            onReset={() => updateSettings({ pauseIdleFps: base.pauseIdleFps })}
          >
            <ChoicePills
              value={s.pauseIdleFps || "5"}
              defaultValue={base.pauseIdleFps}
              options={PAUSE_IDLE_FPS_OPTS}
              onChange={(v) => updateSettings({ pauseIdleFps: v })}
            />
          </SettingRow>
        )}

        {showWhen(fgActive, "mfgUnlocker", "Multi-Frame Gen Unlocker", "3x 4x rtx 40") && (
          <div className={showMfgBanner ? "@3xl:col-span-full bg-[#101014]" : "contents"}>
            <ToggleSettingRow
              label="Multi-Frame Gen Unlocker"
              description="Unlocks 3×–6× Multi-Frame Gen via dashdogy/MFG-Unlocker (bin\\version.dll)."
              checked={s.mfgUnlocker}
              defaultValue={base.mfgUnlocker}
              onChange={(v) => updateSettings({ mfgUnlocker: v })}
              dimmed={!fgActive}
              fullWidth={showMfgBanner}
            />
            {s.mfgUnlocker && !mfgDllInstalled && (
              <div className="mx-5 mb-3 px-3.5 py-2.5 rounded-xl bg-amber-500/10 border border-amber-400/35 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2 text-[11.5px] text-amber-200">
                  <AlertTriangle className="w-4 h-4 shrink-0 text-amber-300" />
                  <span>
                    MFG Unlocker DLL (<span className="font-mono">bin\version.dll</span>) is not installed yet — required for external MFG Unlocker.
                  </span>
                </div>
                {onInstallMfg && (
                  <button
                    type="button"
                    disabled={mfgInstalling}
                    onClick={onInstallMfg}
                    className="shrink-0 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] text-[11.5px] font-semibold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
                  >
                    <Download className="w-3.5 h-3.5" />
                    {mfgInstalling ? "Installing..." : "Download MFG Unlocker"}
                  </button>
                )}
              </div>
            )}
          </div>
        )}

        {show("frameWarp", "Reflex 2 Frame Warp", "experimental latency latewarp") && (
          <div className={frameWarpFull ? "@3xl:col-span-full bg-[#101014]" : "contents"}>
            <ToggleSettingRow
              label="Frame Warp (Reflex 2)"
              description="Experimental late-latched camera warp before display. Auto tries NVIDIA NGX Latewarp and falls back to native HLSL compute."
              checked={s.frameWarp}
              defaultValue={base.frameWarp}
              onChange={(v) => updateSettings({ frameWarp: v })}
              fullWidth={frameWarpFull}
            />
            {s.frameWarp && s.frameWarpBackend !== "native" && !latewarpDllInstalled && (
              <div className="mx-5 mb-3 px-3.5 py-2.5 rounded-xl bg-amber-500/10 border border-amber-400/35 flex items-center justify-between gap-3">
                <div className="flex items-center gap-2 text-[11.5px] text-amber-200">
                  <AlertTriangle className="w-4 h-4 shrink-0 text-amber-300" />
                  <span>
                    NVIDIA Reflex 2 DLL (<span className="font-mono">nvngx_latewarp.dll</span>) is not installed — Auto falls back to native HLSL compute until installed.
                  </span>
                </div>
                {onInstallLatewarp && (
                  <button
                    type="button"
                    disabled={latewarpInstalling}
                    onClick={onInstallLatewarp}
                    className="shrink-0 px-3 py-1.5 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] text-[11.5px] font-semibold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
                  >
                    <Download className="w-3.5 h-3.5" />
                    {latewarpInstalling ? "Installing..." : "Download Reflex 2 DLL"}
                  </button>
                )}
              </div>
            )}
          </div>
        )}

        {showWhen(s.frameWarp, "frameWarpBackend", "Frame Warp Backend", "ngx latewarp native") && (
          <SettingRow
            label="Frame Warp Backend"
            description="Select NVIDIA NGX Latewarp or native HLSL compute."
            stacked
            isModified={diff("frameWarpBackend")}
            defaultLabel="Auto (NGX→Native)"
            onReset={() => updateSettings({ frameWarpBackend: base.frameWarpBackend })}
          >
            <ChoicePills
              value={s.frameWarpBackend}
              defaultValue={base.frameWarpBackend}
              options={WARP_BACKEND_OPTS}
              onChange={(v) => updateSettings({ frameWarpBackend: v })}
            />
          </SettingRow>
        )}

        {showWhen(s.frameWarp, "frameWarpMaxDeg", "Frame Warp Reach", "degrees warp clamp") && (
          <SliderSettingRow
            label="Frame Warp Reach (Max Degrees)"
            description="Caps camera reprojection per frame (1.9° stays inside NGX's clean single-pass kernel)."
            value={s.frameWarpMaxDeg}
            defaultValue={base.frameWarpMaxDeg}
            min={0.5}
            max={4.0}
            step={0.1}
            formatValue={(v) => `${v.toFixed(1)}°`}
            onChange={(v) => updateSettings({ frameWarpMaxDeg: v })}
          />
        )}

        {showFgHint && (
          <div className="@3xl:col-span-full px-4 py-2 bg-[#101014] text-[11px] text-[#71717A]">
            Enable Frame Generation (2×–6×) to configure generator backend, Streamline/Native delivery, dynamic targets, Bink Movie Gate, and MFG Unlocker.
          </div>
        )}
      </SectionCard>
    </div>
  );
}
