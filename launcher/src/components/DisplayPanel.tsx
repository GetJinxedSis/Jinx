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
  { value: "default", label: "Default (Game Native)", tooltip: "Leaves the title's own output resolution untouched (console profile default)" },
  { value: "monitor", label: "Monitor Native", tooltip: "Auto-detects the selected monitor's exact native pixel resolution at launch" },
  { value: "1280x720", label: "720p (1280×720)" },
  { value: "1664x936", label: "936p (1664×936)" },
  { value: "1920x1080", label: "1080p (1920×1080)" },
  { value: "2560x1440", label: "1440p (2560×1440)" },
  { value: "3440x1440", label: "3440×1440 UW" },
  { value: "3840x2160", label: "4K (3840×2160)" },
  { value: "5120x1440", label: "5120×1440 SUW" },
];

const DISPLAY_MODE_OPTS: ChoiceOption[] = [
  { value: "borderless", label: "Borderless", tooltip: "Instant Alt-Tab with full screen coverage" },
  { value: "windowed", label: "Windowed", tooltip: "Standard resizable window" },
  { value: "fullscreen", label: "Fullscreen", tooltip: "Exclusive fullscreen" },
  { value: "default", label: "Default (Borderless)", tooltip: "Defaults to borderless window when unset" },
];

const FPS_CAP_OPTS: ChoiceOption[] = [
  { value: "menu", label: "Default (In-Game)", tooltip: "Uses the title's own frame-rate target (30/60 FPS)" },
  { value: "30", label: "30 FPS" },
  { value: "40", label: "40 FPS" },
  { value: "60", label: "60 FPS" },
  { value: "120", label: "120 FPS" },
  { value: "240", label: "240 FPS" },
  { value: "unlimited", label: "Unlimited" },
];

const VSYNC_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Off)", tooltip: "Runtime default: VSync off (sync interval 0)" },
  { value: "off", label: "Off" },
  { value: "on", label: "On" },
];

const TEARING_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Allow)", tooltip: "Runtime default: DXGI tearing allowed for lowest latency / VRR" },
  { value: "off", label: "Allow" },
  { value: "on", label: "Disable" },
];

const BG_FPS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Uncapped)", tooltip: "Runtime default: no background FPS throttle when unfocused" },
  { value: "off", label: "Uncapped" },
  { value: "15", label: "15 FPS" },
  { value: "30", label: "30 FPS" },
  { value: "60", label: "60 FPS" },
];

const HDR_NITS_OPTS: ChoiceOption[] = [
  { value: "display", label: "Default (Windows Peak)", tooltip: "Uses the peak luminance reported by Windows Display Settings" },
  { value: "400", label: "400 nits" },
  { value: "600", label: "600 nits" },
  { value: "800", label: "800 nits" },
  { value: "1000", label: "1000 nits" },
  { value: "1500", label: "1500 nits" },
  { value: "2000", label: "2000 nits" },
];

const HDR_TONEMAP_OPTS: ChoiceOption[] = [
  { value: "renodrt", label: "RenoDRT (Default)", tooltip: "Runtime default HDR tone mapper" },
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
            isModified={diff("resolution")}
            defaultLabel={base.resolution}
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

        {show("displayMode", "Display Mode", "borderless windowed fullscreen") && (
          <SettingRow
            label="Display Mode"
            description="Borderless gives instant Alt-Tab with full screen coverage."
            isModified={diff("displayMode")}
            defaultLabel={base.displayMode}
            onReset={() => updateSettings({ displayMode: base.displayMode })}
          >
            <ChoicePills
              value={s.displayMode}
              defaultValue={base.displayMode}
              options={DISPLAY_MODE_OPTS}
              onChange={(v) =>
                updateSettings({ displayMode: v, borderless: v === "borderless" })
              }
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

        {show("fpsCap", "Frame Rate Cap", "fps 30 40 60 120 unlimited") && (
          <SettingRow
            label="Frame Rate Cap"
            description="Ceiling on rendered frames per second."
            f10Live
            isModified={diff("fpsCap")}
            defaultLabel={base.fpsCap}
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

        {show("vsync", "VSync", "vertical sync tearing") && (
          <SettingRow
            label="VSync"
            description="Keep Default/Off on G-Sync & FreeSync displays."
            isModified={diff("vsync")}
            defaultLabel={base.vsync}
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
            defaultLabel={base.noTearing}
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
            isModified={diff("backgroundFps")}
            defaultLabel={base.backgroundFps}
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
            description="Reference diffuse white level in nits (default 150 nits)."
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
            label="HDR Peak Luminance"
            description="Maximum highlight brightness cap for your display."
            isModified={diff("hdrMaxNits")}
            defaultLabel={base.hdrMaxNits}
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
            isModified={diff("hdrTonemap")}
            defaultLabel={base.hdrTonemap}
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
            description="Non-peak HDR brightness multiplier (1.00× neutral, live in F10) to lift midtones on HDR400 displays."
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
  { value: "default", label: "Default (DLSS else FSR)", tooltip: "Uses NVIDIA DLSS when available, otherwise falls back to AMD FSR" },
  { value: "dlss", label: "NVIDIA DLSS" },
  { value: "dlss-rr", label: "DLSS Ray Reconstruction" },
  { value: "fsr", label: "AMD FSR" },
  { value: "xess", label: "Intel XeSS" },
  { value: "off", label: "Native (Off)" },
];

const UPSCALER_MODE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Performance 50%)", tooltip: "Runtime default render scale: Performance (50%)" },
  { value: "native", label: "Native AA (100%)" },
  { value: "ultra quality", label: "Ultra Quality (77%)" },
  { value: "quality", label: "Quality (67%)" },
  { value: "balanced", label: "Balanced (58%)" },
  { value: "performance", label: "Performance (50%)" },
  { value: "ultra performance", label: "Ultra Perf (33%)" },
];

const DLSS_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Auto)", tooltip: "NVIDIA's per-mode default transformer preset (NGX preset 0)" },
  { value: "m", label: "Preset M (Fast)" },
  { value: "l", label: "Preset L (Sharp)" },
  { value: "k", label: "Preset K (Stable)" },
  { value: "j", label: "Preset J (Legacy)" },
];

const SHARPEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Off)", tooltip: "Runtime default: post-upscale sharpening disabled" },
  { value: "off", label: "Off" },
  { value: "0.1", label: "0.1" },
  { value: "0.2", label: "0.2" },
  { value: "0.3", label: "0.3" },
  { value: "0.5", label: "0.5" },
  { value: "0.7", label: "0.7" },
  { value: "1", label: "1.0" },
];

const SHARPEN_MODE_OPTS: ChoiceOption[] = [
  { value: "cas", label: "FidelityFX CAS (Default)", tooltip: "AMD FidelityFX Contrast Adaptive Sharpening — crisp without ringing" },
  { value: "nis", label: "NVIDIA NIS", tooltip: "NVIDIA Image Scaling compute sharpen pass" },
];

const TEX_BIAS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (NVIDIA Curve)", tooltip: "NVIDIA DLSS guide curve (runtime default) — sharp textures without moiré" },
  { value: "nyquist", label: "Nyquist (Soft)", tooltip: "Softer Nyquist anti-shimmer auto curve (LARP_TEXTURE_BIAS=nyquist)" },
  { value: "0", label: "0 (Raw)" },
  { value: "0.25", label: "0.25" },
  { value: "0.5", label: "0.50" },
  { value: "0.75", label: "0.75" },
  { value: "1", label: "1.00" },
];

const MIP_BIAS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Title Default)", tooltip: "Leaves sampler MipLODBias untouched (LARP_MIP_BIAS unset)" },
  { value: "auto", label: "Auto (DLSS Formula)", tooltip: "NVIDIA DLSS formula: log2(render/display) - 1.0 on mip-filtered samplers" },
  { value: "auto-soft", label: "Auto-Soft (XeSS)", tooltip: "Softer flicker-free curve: log2(render/display) on mip-filtered samplers" },
  { value: "-0.5", label: "-0.50" },
  { value: "-1.0", label: "-1.00" },
  { value: "-1.5", label: "-1.50" },
];

const PAUSE_IDLE_SECS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Default)", tooltip: "No idle throttling on pause/shop menus" },
  { value: "30", label: "30 sec" },
  { value: "60", label: "60 sec" },
  { value: "120", label: "2 min" },
  { value: "300", label: "5 min" },
];

const PAUSE_IDLE_FPS_OPTS: ChoiceOption[] = [
  { value: "5", label: "5 FPS" },
  { value: "10", label: "10 FPS" },
  { value: "15", label: "15 FPS" },
  { value: "30", label: "30 FPS" },
];

const RR_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (F on 580+)", tooltip: "Runtime default: Preset F on NVIDIA 580+ drivers, auto-downgrades to Preset E on older drivers" },
  { value: "d", label: "Preset D" },
  { value: "e", label: "Preset E" },
  { value: "f", label: "Preset F" },
];

const BEER_RR_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Default)", tooltip: "Standard DLSS Ray Reconstruction without raw reflection chain (LARP_RR_RAW unset)" },
  { value: "arm", label: "Arm (Hot-Swap)", tooltip: "Arms Beer RR raw reflection pipeline at boot so it can be hot-swapped live (LARP_RR_RAW=arm)" },
  { value: "1", label: "On (Beer RR)", tooltip: "Enables Beer RR raw reflections & surface guide chain at boot (LARP_RR_RAW=1; requires Ultra reflections)" },
];

const RR_MASK_OPTS: ChoiceOption[] = [
  { value: "bias", label: "Bias (Default)", tooltip: "Continuous reactive + spatial-contrast firefly mask bound as current-color bias" },
  { value: "responsivity", label: "Responsivity", tooltip: "Binds continuous R16F mask to DLSSD.ResponsivityMask" },
  { value: "off", label: "Off", tooltip: "Disables the continuous RR reactive/firefly mask" },
];

const FG_CAMERA_OPTS: ChoiceOption[] = [
  { value: "projection", label: "Projection (Default)", tooltip: "Clean projection-only camera with identity reprojection; relies on title motion vectors" },
  { value: "real", label: "Real CPU", tooltip: "Passes CPU-captured per-frame title camera transforms to Streamline DLSS-G" },
];

const RR_SCALE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Follow Upscaler)" },
  { value: "native", label: "Native (100%)" },
  { value: "quality", label: "Quality (67%)" },
  { value: "balanced", label: "Balanced (58%)" },
  { value: "performance", label: "Performance (50%)" },
  { value: "ultra performance", label: "Ultra Perf (33%)" },
];

const FG_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Off)", tooltip: "Runtime default: frame generation disabled" },
  { value: "off", label: "Off" },
  { value: "2x", label: "2×" },
  { value: "3x", label: "3× (MFG / XeMFG)" },
  { value: "4x", label: "4× (MFG / XeMFG)" },
  { value: "5x", label: "5× (MVFG / Unlocker)" },
  { value: "6x", label: "6× (MVFG / Unlocker)" },
];

const FG_GEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (DLSS else FSR)", tooltip: "Uses NVIDIA DLSS FG when available, otherwise falls back to AMD FSR FG" },
  { value: "dlss", label: "NVIDIA DLSS" },
  { value: "skodar", label: "Skodar (Streamline)" },
  { value: "fsr", label: "AMD FSR" },
  { value: "xess", label: "Intel XeSS FG" },
  { value: "mvfg", label: "MVFG (Any)" },
];

const DLSS_DELIVERY_OPTS: ChoiceOption[] = [
  { value: "streamline", label: "Streamline (Recommended)", tooltip: "Driver-paced proxy swap chain (bin\\streamline\\); supports built-in & external MFG Unlocker; incompatible with Frame Warp" },
  { value: "native", label: "Native NGX", tooltip: "Host-paced presenter (dlssfg.rs); compatible with Reflex 2 Frame Warp and built-in Ada MFG Unlocker" },
];

const WARP_BACKEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (NGX → Native)" },
  { value: "ngx", label: "NVIDIA NGX Latewarp" },
  { value: "native", label: "Native HLSL Compute" },
];

const REFLEX_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (On)", tooltip: "Runtime default: NVIDIA Reflex On" },
  { value: "off", label: "Off" },
  { value: "on", label: "On" },
  { value: "boost", label: "Boost" },
];

const FG_TARGET_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Fixed / Default)" },
  { value: "auto", label: "Auto (FPS Cap)" },
  { value: "60", label: "60 FPS" },
  { value: "90", label: "90 FPS" },
  { value: "120", label: "120 FPS" },
  { value: "144", label: "144 FPS" },
  { value: "165", label: "165 FPS" },
  { value: "240", label: "240 FPS" },
  { value: "360", label: "360 FPS" },
];

const FG_MIN_FPS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Default)" },
  { value: "30", label: "30 FPS" },
  { value: "40", label: "40 FPS" },
  { value: "45", label: "45 FPS" },
  { value: "50", label: "50 FPS" },
  { value: "60", label: "60 FPS" },
  { value: "80", label: "80 FPS" },
  { value: "100", label: "100 FPS" },
  { value: "120", label: "120 FPS" },
];

const FG_HUDLESS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Default On)" },
  { value: "on", label: "On" },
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
        description="Your preferred upscaler, render scale, DLSS transformer preset, and Ray Reconstruction."
        scope="rig"
        badge={s.upscaler.toUpperCase()}
        layout="grid"
      >
        {show("upscaler", "Upscaler", "dlss fsr xess native ray reconstruction") && (
          <SettingRow
            label="Upscaler"
            description="Hardware super-resolution backend."
            f10Live
            isModified={diff("upscaler")}
            defaultLabel={base.upscaler}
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
            isModified={diff("upscalerMode")}
            defaultLabel={base.upscalerMode}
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
            isModified={diff("dlssPreset")}
            defaultLabel={base.dlssPreset}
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
            description="Sharpening strength after upscaling (uses FidelityFX CAS or NIS under DLSS)."
            f10Live
            isModified={diff("upscalerSharpening")}
            defaultLabel={base.upscalerSharpening}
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
            description="Selects FidelityFX CAS (default) or NVIDIA Image Scaling for post-DLSS sharpening."
            f10Live
            isModified={diff("sharpenMode")}
            defaultLabel={base.sharpenMode}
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

        {showWhen(upscalerLc !== "off", "textureBias", "Texture Mip Bias", "lod sharpness") && (
          <SettingRow
            label="Texture Mip Bias"
            description="Adjusts texture mip sharpness for the active render scale."
            f10Live
            isModified={diff("textureBias")}
            defaultLabel={base.textureBias}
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

        {show("mipBias", "Sampler Mip LOD Bias", "LARP_MIP_BIAS auto-soft dlss xess texture sharpness") && (
          <SettingRow
            label="Sampler Mip LOD Bias (LARP_MIP_BIAS)"
            description="Applies DLSS or softer XeSS LOD bias directly to mip-filtered samplers (leaves point/flat-LOD samplers untouched)."
            isModified={diff("mipBias")}
            defaultLabel={base.mipBias}
            onReset={() => updateSettings({ mipBias: base.mipBias })}
          >
            <ChoicePills
              value={s.mipBias || "off"}
              defaultValue={base.mipBias}
              options={MIP_BIAS_OPTS}
              forceSelect
              onChange={(v) => updateSettings({ mipBias: v })}
            />
          </SettingRow>
        )}

        {showWhen(isRr, "rrMode", "Ray Reconstruction Scale", "rr quality balanced") && (
          <SettingRow
            label="RR Render Scale"
            description="Independent render scale for DLSS Ray Reconstruction."
            f10Live
            isModified={diff("rrMode")}
            defaultLabel={base.rrMode}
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
            isModified={diff("rrPreset")}
            defaultLabel={base.rrPreset}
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

        {showWhen(isRr, "dlssRrMask", "RR Reactive & Firefly Mask", "bias responsivity ghosting") && (
          <SettingRow
            label="RR Reactive / Firefly Mask"
            description="Continuous mask combining title reactive/transparency masks with a 3×3 firefly contrast guard."
            isModified={diff("dlssRrMask")}
            defaultLabel={base.dlssRrMask}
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
            description="Sanitizes NaN/Inf/negative HDR pixels before DLSS-RR evaluation to prevent black/pink temporal blobs."
            checked={s.rrSanitizeColor}
            defaultValue={base.rrSanitizeColor}
            onChange={(v) => updateSettings({ rrSanitizeColor: v })}
          />
        )}

        {showWhen(isRr, "beerRr", "Beer RR Raw Reflections", "raw reflections rr_raw denoiser bypass") && (
          <SettingRow
            label="Beer RR Raw Reflections (LARP_RR_RAW)"
            description="Feeds raw reflection rays + surface guides directly to DLSS Ray Reconstruction (holds Reflection Quality at Ultra when armed)."
            isModified={diff("beerRr")}
            defaultLabel={base.beerRr}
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
            description="Coordinates per-frame sun-shadow denoising with DLSS Ray Reconstruction (default ON)."
            checked={s.sunRr}
            defaultValue={base.sunRr}
            onChange={(v) => updateSettings({ sunRr: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Frame Generation & Latency"
        description="DLSS / FSR / MVFG frame generation, Reflex low-latency pacing, and dynamic targets."
        scope="rig"
        badge={fgActive ? `FG ${s.frameGen.toUpperCase()}` : "FG Off"}
        layout="grid"
      >
        {show("frameGen", "Frame Generation", "2x 3x 4x mfg mvfg") && (
          <SettingRow
            label="Frame Generation"
            description="Interpolates frames for higher smoothness (uses extra VRAM)."
            f10Live
            isModified={diff("frameGen")}
            defaultLabel={base.frameGen}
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
          <div className={showFgGenBanner ? "@3xl:col-span-full bg-[#141210]" : "contents"}>
            <SettingRow
              label="Generator Backend"
              description="Which frame interpolation backend to use."
              f10Live
              isModified={diff("frameGenerator")}
              defaultLabel="dlss/fsr"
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
            defaultLabel="on"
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
          <div className={showStreamlineBanner ? "@3xl:col-span-full bg-[#141210]" : "contents"}>
            <SettingRow
              label="DLSS Delivery Mode"
              description={
                s.frameWarp
                  ? "Locked to Native NGX while Reflex 2 Frame Warp is active."
                  : "Streamline uses NVIDIA's proxy swap chain (supports built-in & external MFG Unlocker). Native NGX uses the host-paced presenter (supports Frame Warp)."
              }
              isModified={diff("streamline")}
              defaultLabel="streamline"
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
            description="Projection-only (default) relies cleanly on title motion vectors; Real CPU passes per-frame camera matrices."
            isModified={diff("fgCamera")}
            defaultLabel={base.fgCamera}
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
            defaultLabel={base.fgHudless}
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
            label="Dynamic FG Target"
            description="Auto-scales multiplier to hold a target refresh rate."
            isModified={diff("fgTarget")}
            defaultLabel={base.fgTarget}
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
            isModified={diff("fgMinFps")}
            defaultLabel={base.fgMinFps}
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
            description="Pauses Frame Generation during full-screen Bink movies to prevent letterbox border flicker (keeps FG on for in-world TVs)."
            checked={s.movieGate}
            defaultValue={base.movieGate}
            onChange={(v) => updateSettings({ movieGate: v })}
            dimmed={!fgActive}
          />
        )}

        {show("pauseIdleSecs", "Pause-Menu Idle Power Saver", "LARP_PAUSE_IDLE_SECS laptop thermals power") && (
          <SettingRow
            label="Pause-Menu Power Saver (LARP_PAUSE_IDLE_SECS)"
            description="Throttles idle pause/shop menus and holds FG off after inactivity to cool laptop GPUs (instant input wake)."
            isModified={diff("pauseIdleSecs")}
            defaultLabel={base.pauseIdleSecs}
            onReset={() => updateSettings({ pauseIdleSecs: base.pauseIdleSecs })}
          >
            <ChoicePills
              value={s.pauseIdleSecs || "off"}
              defaultValue={base.pauseIdleSecs}
              options={PAUSE_IDLE_SECS_OPTS}
              forceSelect
              onChange={(v) => updateSettings({ pauseIdleSecs: v })}
            />
          </SettingRow>
        )}

        {showWhen(s.pauseIdleSecs !== "off" && Boolean(s.pauseIdleSecs), "pauseIdleFps", "Idle Pause Target FPS", "LARP_PAUSE_IDLE_FPS") && (
          <SettingRow
            label="Idle Pause FPS Cap (LARP_PAUSE_IDLE_FPS)"
            description="Target framerate while Pause-Menu Power Saver is engaged."
            isModified={diff("pauseIdleFps")}
            defaultLabel={base.pauseIdleFps}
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
          <div className={showMfgBanner ? "@3xl:col-span-full bg-[#141210]" : "contents"}>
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
                    className="shrink-0 px-3 py-1.5 rounded-lg bg-[#E4B86A] text-[#0B0A09] text-[11.5px] font-semibold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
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
          <div className={frameWarpFull ? "@3xl:col-span-full bg-[#141210]" : "contents"}>
            <ToggleSettingRow
              label="Frame Warp (Reflex 2)"
              description="Experimental late-latched camera warp before display. Auto tries NVIDIA NGX Latewarp (nvngx_latewarp.dll) and falls back to native HLSL compute."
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
                    className="shrink-0 px-3 py-1.5 rounded-lg bg-[#E4B86A] text-[#0B0A09] text-[11.5px] font-semibold flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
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
            isModified={diff("frameWarpBackend")}
            defaultLabel={base.frameWarpBackend}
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
          <div className="@3xl:col-span-full px-4 py-2 bg-[#110F0D] text-[11px] text-[#8E8579]">
            Enable Frame Generation (2×–6×) to configure generator backend, Streamline/Native delivery, dynamic targets, and MFG Unlocker.
          </div>
        )}
      </SectionCard>
    </div>
  );
}
