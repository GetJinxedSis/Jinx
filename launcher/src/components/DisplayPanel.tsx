import { JinxConfig, MonitorInfo, RuntimeSettings } from "../types";
import { getProfileBaseline, isSettingDifferent } from "../presets";
import {
  ChoiceOption,
  ChoicePills,
  matchesSettingFilter,
  SectionCard,
  SettingRow,
  SliderSettingRow,
  ToggleSettingRow,
} from "./SettingControls";

interface Props {
  cfg: JinxConfig;
  monitors: MonitorInfo[];
  search: string;
  modifiedOnly: boolean;
  updateSettings: (patch: Partial<RuntimeSettings>) => void;
}

const RES_OPTS: ChoiceOption[] = [
  { value: "default", label: "Display Default", tooltip: "Leaves the title's own output resolution untouched" },
  { value: "monitor", label: "Monitor Native", tooltip: "Auto-detects the selected monitor's exact native pixel resolution at launch" },
  { value: "1280x720", label: "720p", tooltip: "1280 × 720 — lightest GPU load" },
  { value: "1664x936", label: "936p", tooltip: "1664 × 936 — console-style dynamic resolution step" },
  { value: "1920x1080", label: "1080p", tooltip: "1920 × 1080 — recommended for 6–8 GB GPUs" },
  { value: "2560x1440", label: "1440p", tooltip: "2560 × 1440 — balanced sharpness for 8–12 GB+ GPUs" },
  { value: "3440x1440", label: "3440×1440 UW", tooltip: "21:9 ultrawide 1440p" },
  { value: "3840x2160", label: "4K", tooltip: "3840 × 2160 — high-end 12–16 GB+ GPUs" },
  { value: "5120x1440", label: "5120×1440 SUW", tooltip: "32:9 super-ultrawide" },
];

const DISPLAY_MODE_OPTS: ChoiceOption[] = [
  { value: "borderless", label: "Borderless", tooltip: "Instant Alt-Tab with full screen coverage (recommended)" },
  { value: "windowed", label: "Windowed", tooltip: "Standard resizable desktop window" },
  { value: "fullscreen", label: "Exclusive Fullscreen", tooltip: "Dedicated display mode; may slightly reduce latency on older Windows builds" },
  { value: "default", label: "Menu Default", tooltip: "Let the in-game display setting decide" },
];

const FPS_CAP_OPTS: ChoiceOption[] = [
  { value: "menu", label: "In-Game Menu", tooltip: "Uses whatever cap is set inside the game's F10 menu" },
  { value: "30", label: "30 FPS", tooltip: "Steady console-style 30 FPS pacing (lowest GPU/thermal load)" },
  { value: "40", label: "40 FPS", tooltip: "Smooth 40 FPS target (ideal for 120 Hz VRR displays)" },
  { value: "60", label: "60 FPS", tooltip: "Standard 60 FPS target" },
  { value: "120", label: "120 FPS", tooltip: "High-refresh 120 FPS cap" },
  { value: "240", label: "240 FPS", tooltip: "Ultra-high refresh cap" },
  { value: "unlimited", label: "Unlimited", tooltip: "No frame-rate ceiling (recommended for mouse & keyboard responsiveness)" },
];

const VSYNC_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Off)", tooltip: "Leaves explicit Present VSync off (recommended with G-Sync / FreeSync)" },
  { value: "off", label: "Force Off", tooltip: "Forces VSync off (LARP_VSYNC=0)" },
  { value: "on", label: "Force On", tooltip: "Forces VSync on (try if VRR flickers or frames tear)" },
];

const TEARING_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Allow)", tooltip: "Allows DXGI tearing for lowest latency on VRR displays" },
  { value: "on", label: "Disable Tearing", tooltip: "Forces composed flip (LARP_NO_TEARING=1); try if VRR flickers or display loses signal" },
  { value: "off", label: "Allow Tearing", tooltip: "Explicitly allows swap-chain tearing (LARP_NO_TEARING=0)" },
];

const BG_FPS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default", tooltip: "Runtime default unfocused frame pacing" },
  { value: "off", label: "Uncapped", tooltip: "Keep full frame rate while alt-tabbed" },
  { value: "15", label: "15 FPS", tooltip: "Throttle to 15 FPS in background to save power/heat" },
  { value: "30", label: "30 FPS", tooltip: "Throttle to 30 FPS while alt-tabbed" },
  { value: "60", label: "60 FPS", tooltip: "Cap background rendering at 60 FPS" },
];

const UPSCALER_OPTS: ChoiceOption[] = [
  { value: "default", label: "Menu Default", tooltip: "Uses the upscaler currently saved in settings.ini" },
  { value: "dlss", label: "NVIDIA DLSS", tooltip: "NVIDIA DLSS Super Resolution (requires bin\\dlss\\nvngx_dlss.dll)" },
  { value: "dlss-rr", label: "DLSS Ray Reconstruction", tooltip: "DLSS Super Resolution + AI Ray Reconstruction denoiser for cleaner reflections & GI" },
  { value: "fsr", label: "AMD FSR", tooltip: "AMD FidelityFX Super Resolution (FSR 4 on supported AMD GPUs, else FSR 3.1)" },
  { value: "xess", label: "Intel XeSS", tooltip: "Intel XeSS upscaler (requires bin\\xess\\libxess.dll)" },
  { value: "off", label: "Native (Off)", tooltip: "Disables PC upscalers and uses the title's built-in temporal path" },
];

const UPSCALER_MODE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Menu Default", tooltip: "Follows settings.ini" },
  { value: "native", label: "Native AA (100%)", tooltip: "Full output resolution (DLAA / Native AA) — sharpest image, highest GPU cost" },
  { value: "ultra quality", label: "Ultra Quality (77%)", tooltip: "77% internal render scale" },
  { value: "quality", label: "Quality (67%)", tooltip: "67% internal render scale — great balance of clarity and performance" },
  { value: "balanced", label: "Balanced (58%)", tooltip: "58% internal render scale — solid 1440p/4K middle ground" },
  { value: "performance", label: "Performance (50%)", tooltip: "50% internal render scale — recommended for 6 GB GPUs or 4K" },
  { value: "ultra performance", label: "Ultra Perf (33%)", tooltip: "33% internal render scale — maximum frame rate" },
];

const DLSS_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (M)", tooltip: "Engine default — uses Preset M (fast transformer)" },
  { value: "m", label: "Preset M", tooltip: "Fast transformer model — NVIDIA's Performance default; crisp with low overhead" },
  { value: "l", label: "Preset L", tooltip: "Sharper transformer model — NVIDIA's Ultra Performance preset; slightly costlier" },
  { value: "k", label: "Preset K", tooltip: "Transformer model — NVIDIA's Quality default; best overall image stability" },
  { value: "j", label: "Preset J", tooltip: "Older transformer model — slightly less ghosting, can flicker more on fine detail" },
];

const SHARPEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default", tooltip: "Runtime default sharpening" },
  { value: "off", label: "Off", tooltip: "No post-upscale sharpening" },
  { value: "0.1", label: "0.1", tooltip: "Very light sharpening" },
  { value: "0.2", label: "0.2", tooltip: "Subtle sharpening (recommended if image looks soft)" },
  { value: "0.3", label: "0.3", tooltip: "Mild sharpening" },
  { value: "0.5", label: "0.5", tooltip: "Medium sharpening" },
  { value: "0.7", label: "0.7", tooltip: "Strong sharpening" },
  { value: "1", label: "1.0", tooltip: "Maximum sharpening" },
];

const TEX_BIAS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto", tooltip: "Automatically adjusts mip LOD bias for the active render scale (recommended)" },
  { value: "default", label: "Default", tooltip: "Uses settings.ini value" },
  { value: "0", label: "0 (Raw)", tooltip: "Raw title mip bias with no upscaler adjustment" },
  { value: "0.25", label: "0.25", tooltip: "Slightly softer textures to reduce shimmer" },
  { value: "0.5", label: "0.50", tooltip: "Moderate positive mip bias" },
  { value: "0.75", label: "0.75", tooltip: "Stronger anti-moire bias" },
  { value: "1", label: "1.00", tooltip: "Maximum softness bias" },
];

const RR_PRESET_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (E / F)", tooltip: "Selects Preset E for Quality/Balanced and Preset F for Performance/Ultra Perf" },
  { value: "d", label: "Preset D", tooltip: "Ray Reconstruction transformer model D" },
  { value: "e", label: "Preset E", tooltip: "Ray Reconstruction transformer model E (quality-oriented)" },
  { value: "f", label: "Preset F", tooltip: "Ray Reconstruction transformer model F (performance-oriented)" },
];

const RR_SCALE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Follow Upscaler", tooltip: "Uses the same render scale as Upscaler Mode" },
  { value: "native", label: "Native (100%)", tooltip: "Full native Ray Reconstruction" },
  { value: "quality", label: "Quality (67%)", tooltip: "67% RR render scale" },
  { value: "balanced", label: "Balanced (58%)", tooltip: "58% RR render scale" },
  { value: "performance", label: "Performance (50%)", tooltip: "50% RR render scale" },
  { value: "ultra performance", label: "Ultra Perf (33%)", tooltip: "33% RR render scale" },
];

const RR_BLEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Game Denoiser)", tooltip: "Keeps the game's filtered opaque RT denoiser to prevent 1-spp specular boil" },
  { value: "off", label: "Off (Game Denoiser)", tooltip: "Explicitly keeps the game's denoiser active" },
  { value: "0.5", label: "Half Cap (0.5)", tooltip: "Caps temporal blending at 0.5 for faster lighting response" },
  { value: "0", label: "Bypass (Raw 1-Frame)", tooltip: "Feeds raw 1-frame RT directly into Ray Reconstruction (experimental)" },
];

const FG_OPTS: ChoiceOption[] = [
  { value: "default", label: "Menu Default", tooltip: "Leaves frame generation to the in-game F10 menu" },
  { value: "off", label: "Off", tooltip: "Disables frame generation (lowest input latency & VRAM usage)" },
  { value: "2x", label: "2×", tooltip: "Generates 1 interpolated frame per rendered frame" },
  { value: "3x", label: "3×", tooltip: "Multi-Frame Gen (2 generated frames per rendered frame)" },
  { value: "4x", label: "4×", tooltip: "Multi-Frame Gen (3 generated frames per rendered frame)" },
  { value: "5x", label: "5×", tooltip: "Multi-Frame Gen (MVFG / supported hardware)" },
  { value: "6x", label: "6×", tooltip: "Maximum Multi-Frame Gen multiplier" },
];

const FG_GEN_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto", tooltip: "DLSS / Streamline on NVIDIA, FSR on AMD" },
  { value: "dlss", label: "NVIDIA DLSS", tooltip: "NVIDIA DLSS Frame Generation via Streamline" },
  { value: "skodar", label: "Skodar (NVIDIA)", tooltip: "Uses Skodar's Streamline swap chain & HUD-less frame (restart required)" },
  { value: "fsr", label: "AMD FSR", tooltip: "AMD FSR Frame Generation (2×)" },
  { value: "mvfg", label: "MVFG (Universal)", tooltip: "Runtime's built-in motion-vector frame generator (any GPU, up to 6×)" },
];

const REFLEX_OPTS: ChoiceOption[] = [
  { value: "default", label: "Menu Default", tooltip: "Follows settings.ini" },
  { value: "off", label: "Off", tooltip: "Disables NVIDIA Reflex low-latency pacing" },
  { value: "on", label: "On", tooltip: "Minimizes render queue latency on NVIDIA GPUs" },
  { value: "boost", label: "On + Boost", tooltip: "Reflex On plus keeps GPU clocks boosted for lowest possible input lag" },
];

const FG_TARGET_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Fixed)", tooltip: "Always uses the fixed Frame Generation multiplier above" },
  { value: "auto", label: "Auto (FPS Cap)", tooltip: "Dynamically adjusts DLSS FG multiplier up to your frame rate cap" },
  { value: "60", label: "60 FPS", tooltip: "Dynamic target: 60 FPS" },
  { value: "90", label: "90 FPS", tooltip: "Dynamic target: 90 FPS" },
  { value: "120", label: "120 FPS", tooltip: "Dynamic target: 120 FPS" },
  { value: "144", label: "144 FPS", tooltip: "Dynamic target: 144 FPS" },
  { value: "165", label: "165 FPS", tooltip: "Dynamic target: 165 FPS" },
  { value: "240", label: "240 FPS", tooltip: "Dynamic target: 240 FPS" },
  { value: "360", label: "360 FPS", tooltip: "Dynamic target: 360 FPS" },
];

const FG_MIN_FPS_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "Always keeps the requested FG multiplier" },
  { value: "30", label: "30 FPS", tooltip: "Lowers FG multiplier if base FPS would dip below 30" },
  { value: "40", label: "40 FPS", tooltip: "Protects a 40 FPS minimum base rate" },
  { value: "45", label: "45 FPS", tooltip: "Protects a 45 FPS minimum base rate" },
  { value: "50", label: "50 FPS", tooltip: "Protects a 50 FPS minimum base rate" },
  { value: "60", label: "60 FPS", tooltip: "Protects a 60 FPS minimum base rate for crisp input feel" },
  { value: "80", label: "80 FPS", tooltip: "Protects an 80 FPS minimum base rate" },
  { value: "100", label: "100 FPS", tooltip: "Protects a 100 FPS minimum base rate" },
  { value: "120", label: "120 FPS", tooltip: "Protects a 120 FPS minimum base rate" },
];

const FG_HUDLESS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto", tooltip: "On everywhere except FSR FG (avoids a known RX 9000 cutscene crash)" },
  { value: "on", label: "On", tooltip: "Generates frames from HUD-less buffer so reticles & minimap stay razor-sharp" },
  { value: "off", label: "Off", tooltip: "Disables HUD-less masking" },
];

const HDR_NITS_OPTS: ChoiceOption[] = [
  { value: "display", label: "Windows Peak", tooltip: "Uses your Windows HDR Calibration reported peak luminance" },
  { value: "400", label: "400 nits", tooltip: "DisplayHDR 400 laptops & monitors" },
  { value: "600", label: "600 nits", tooltip: "DisplayHDR 600 panels" },
  { value: "800", label: "800 nits", tooltip: "Mid-range OLED / Mini-LED displays" },
  { value: "1000", label: "1000 nits", tooltip: "High-brightness OLED / HDR1000 monitors" },
  { value: "1500", label: "1500 nits", tooltip: "Flagship Mini-LED / QD-OLED" },
  { value: "2000", label: "2000 nits", tooltip: "Extreme HDR peak" },
];

const HDR_TONEMAP_OPTS: ChoiceOption[] = [
  { value: "renodrt", label: "RenoDRT", tooltip: "Reference highlight-preserving HDR tone mapper (recommended)" },
  { value: "renodx", label: "RenoDX", tooltip: "Full RenoDX shader grading & highlight restoration pipeline" },
  { value: "aces", label: "ACES", tooltip: "Filmic ACES curve with higher contrast" },
  { value: "dice", label: "DICE", tooltip: "Smooth shoulder roll-off curve" },
  { value: "reinhard", label: "Reinhard", tooltip: "Soft natural highlight compression" },
  { value: "psychov", label: "PsychoV", tooltip: "Perceptual PsychoV tone mapper" },
  { value: "game", label: "Game Native", tooltip: "Keeps the title's own HDR curve" },
  { value: "off", label: "Off", tooltip: "Leaves the HDR output untouched" },
];

export function DisplayPanel({
  cfg,
  monitors,
  search,
  modifiedOnly,
  updateSettings,
}: Props) {
  const s = cfg.settings;
  const base = getProfileBaseline(cfg.activeProfile);
  const upscalerLc = s.upscaler.toLowerCase();
  const isDlss = upscalerLc === "dlss" || upscalerLc === "dlss-rr" || upscalerLc === "default";
  const isRr = upscalerLc === "dlss-rr";

  const monitorOpts: ChoiceOption[] = [
    { value: "primary", label: "Primary Display", tooltip: "Launches on Windows' main display" },
    ...monitors.map((m) => ({
      value: m.deviceName,
      label: m.label,
      tooltip: `Launch on ${m.deviceName} (${m.width}×${m.height})`,
    })),
  ];

  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...text: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...text);

  return (
    <div className="space-y-5">
      {/* Card 1: Display, Window & Sync */}
      <SectionCard
        title="Display, Window & Sync"
        description="Output resolution, monitor placement, frame-rate pacing, and swap-chain behavior."
        badge="Window & Pacing"
      >
        {show("resolution", "Resolution", "1080p 1440p 4k monitor output") && (
          <SettingRow
            label="Output Resolution"
            description="Target backbuffer and window size. Render resolution scales from this when an upscaler is active."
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
            description="Controls whether the game window runs borderless, windowed, or exclusive fullscreen."
            isModified={diff("displayMode")}
            defaultLabel={base.displayMode}
            onReset={() =>
              updateSettings({
                displayMode: base.displayMode,
                borderless: base.displayMode === "borderless",
              })
            }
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

        {show("monitor", "Target Monitor", "display screen multi-monitor") && (
          <SettingRow
            label="Target Monitor"
            description="Select which connected display the game opens on."
            isModified={diff("monitor")}
            defaultLabel={base.monitor}
            onReset={() => updateSettings({ monitor: base.monitor })}
          >
            <ChoicePills
              value={s.monitor || "primary"}
              defaultValue={base.monitor}
              options={monitorOpts}
              onChange={(v) => updateSettings({ monitor: v })}
            />
          </SettingRow>
        )}

        {show("fpsCap", "Frame Rate Cap", "fps limit 30 60 120 unlimited") && (
          <SettingRow
            label="Frame Rate Cap"
            description="Sets the title's target frame interval and game clock step. Unlimited is best for mouse & keyboard."
            f10Live
            isModified={diff("fpsCap")}
            defaultLabel={base.fpsCap}
            onReset={() => updateSettings({ fpsCap: base.fpsCap })}
          >
            <ChoicePills
              value={s.fpsCap === "0" ? "unlimited" : s.fpsCap}
              defaultValue={base.fpsCap}
              options={FPS_CAP_OPTS}
              onChange={(v) => updateSettings({ fpsCap: v })}
            />
          </SettingRow>
        )}

        {show("vsync", "VSync", "vertical sync tear") && (
          <SettingRow
            label="VSync (Swap Chain)"
            description="Explicit Present VSync (LARP_VSYNC). Leave at Default/Off when using G-Sync or FreeSync."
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

        {show("noTearing", "Swap-Chain Tearing", "no_tearing vrr flicker") && (
          <SettingRow
            label="Swap-Chain Tearing"
            description="Controls DXGI tearing flag (LARP_NO_TEARING). Disable tearing if VRR flickers or borderless drops signal."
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

        {show("backgroundFps", "Background FPS", "unfocused alt-tab throttle") && (
          <SettingRow
            label="Background FPS Cap"
            description="Caps rendering rate while the game window is unfocused or alt-tabbed (LARP_UNFOCUSED_FPS)."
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
      </SectionCard>

      {/* Card 2: Upscaling & DLSS */}
      <SectionCard
        title="Upscaling & DLSS"
        description="Super Resolution upscaler, transformer presets (M / L / K / J), sharpening, mip bias, and Ray Reconstruction."
        badge="Super Resolution"
      >
        {show("upscaler", "Upscaler", "dlss fsr xess ray reconstruction native") && (
          <SettingRow
            label="Upscaler"
            description="Replaces the console title's internal scaler with NVIDIA DLSS, DLSS Ray Reconstruction, AMD FSR, or Intel XeSS."
            f10Live
            isModified={diff("upscaler")}
            defaultLabel={base.upscaler}
            onReset={() => updateSettings({ upscaler: base.upscaler })}
          >
            <ChoicePills
              value={upscalerLc === "native" ? "off" : upscalerLc}
              defaultValue={base.upscaler}
              options={UPSCALER_OPTS}
              onChange={(v) => updateSettings({ upscaler: v })}
            />
          </SettingRow>
        )}

        {show("upscalerMode", "Upscaler Mode", "quality balanced performance dlaa native") && (
          <SettingRow
            label="Upscaler Mode (Render Scale)"
            description="Internal render resolution ratio before upscaling. Lower modes save substantial GPU time and VRAM."
            f10Live
            isModified={diff("upscalerMode")}
            defaultLabel={base.upscalerMode}
            onReset={() => updateSettings({ upscalerMode: base.upscalerMode })}
          >
            <ChoicePills
              value={s.upscalerMode}
              defaultValue={base.upscalerMode}
              options={UPSCALER_MODE_OPTS}
              onChange={(v) => updateSettings({ upscalerMode: v })}
            />
          </SettingRow>
        )}

        {show("dlssPreset", "DLSS Model Preset", "preset m l k j transformer") && (
          <SettingRow
            label="DLSS Model Preset"
            description="Selects NVIDIA's DLSS Super Resolution transformer model (LARP_DLSS_PRESET). K is NVIDIA's Quality default; M is its Performance default."
            isModified={diff("dlssPreset")}
            defaultLabel={base.dlssPreset.toUpperCase()}
            onReset={() => updateSettings({ dlssPreset: base.dlssPreset })}
            dimmed={!isDlss}
          >
            <ChoicePills
              disabled={!isDlss}
              value={s.dlssPreset.toLowerCase()}
              defaultValue={base.dlssPreset}
              options={DLSS_PRESET_OPTS}
              onChange={(v) => updateSettings({ dlssPreset: v })}
            />
          </SettingRow>
        )}

        {show("upscalerSharpening", "Upscaler Sharpening", "nis rcas sharpness") && (
          <SettingRow
            label="Upscaler Sharpening"
            description="Post-upscale sharpening pass (NVIDIA Image Scaling under DLSS, RCAS under FSR)."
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

        {show("textureBias", "Texture Sharpness Mip Bias", "lod mip moire") && (
          <SettingRow
            label="Texture Sharpness Mip Bias"
            description="Adjusts texture mip selection for the upscaler render scale. Auto keeps road and foliage textures sharp without shimmering."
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

        {show("rrPreset", "RR Model Preset", "ray reconstruction d e f") && (
          <SettingRow
            label="Ray Reconstruction Preset"
            description="DLSS Ray Reconstruction transformer model (active when Upscaler is set to DLSS Ray Reconstruction)."
            f10Live
            isModified={diff("rrPreset")}
            defaultLabel={base.rrPreset}
            onReset={() => updateSettings({ rrPreset: base.rrPreset })}
            dimmed={!isRr}
          >
            <ChoicePills
              value={s.rrPreset.toLowerCase()}
              defaultValue={base.rrPreset}
              options={RR_PRESET_OPTS}
              onChange={(v) => updateSettings({ rrPreset: v })}
            />
          </SettingRow>
        )}

        {show("rrMode", "RR Render Scale", "ray reconstruction scale") && (
          <SettingRow
            label="Ray Reconstruction Render Scale"
            description="Independent internal render scale while DLSS Ray Reconstruction is active."
            f10Live
            isModified={diff("rrMode")}
            defaultLabel={base.rrMode}
            onReset={() => updateSettings({ rrMode: base.rrMode })}
            dimmed={!isRr}
          >
            <ChoicePills
              value={s.rrMode}
              defaultValue={base.rrMode}
              options={RR_SCALE_OPTS}
              onChange={(v) => updateSettings({ rrMode: v })}
            />
          </SettingRow>
        )}

        {show("rrRtBlend", "RR Opaque Denoiser Bypass", "ray reconstruction denoiser boil") && (
          <SettingRow
            label="RR Opaque Denoiser Bypass"
            description="Keep Auto/Off to preserve the game's filtered RT denoiser and avoid 1-spp specular boil; 0 or 0.5 are experimental."
            isModified={diff("rrRtBlend")}
            defaultLabel={base.rrRtBlend}
            onReset={() => updateSettings({ rrRtBlend: base.rrRtBlend })}
            dimmed={!isRr}
          >
            <ChoicePills
              value={s.rrRtBlend}
              defaultValue={base.rrRtBlend}
              options={RR_BLEND_OPTS}
              onChange={(v) => updateSettings({ rrRtBlend: v })}
            />
          </SettingRow>
        )}
      </SectionCard>

      {/* Card 3: Frame Generation & Low Latency */}
      <SectionCard
        title="Frame Generation & Low Latency"
        description="Interpolated frame generation, dynamic multipliers, NVIDIA Reflex, and experimental Reflex 2 Frame Warp."
        badge="FG & Reflex"
      >
        {show("frameGen", "Frame Generation", "2x 3x 4x 5x 6x fg mfg") && (
          <SettingRow
            label="Frame Generation"
            description="Generates intermediate frames between rendered frames. Requires DLSS, FSR, or MVFG."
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

        {show("frameGenerator", "Frame Generator", "dlss skodar fsr mvfg") && (
          <SettingRow
            label="Frame Generator Backend"
            description="Selects which frame generation engine runs when Frame Generation is enabled."
            f10Live
            isModified={diff("frameGenerator")}
            defaultLabel={base.frameGenerator}
            onReset={() => updateSettings({ frameGenerator: base.frameGenerator })}
          >
            <ChoicePills
              value={s.frameGenerator}
              defaultValue={base.frameGenerator}
              options={FG_GEN_OPTS}
              onChange={(v) => updateSettings({ frameGenerator: v })}
            />
          </SettingRow>
        )}

        {show("reflex", "NVIDIA Reflex", "low latency boost") && (
          <SettingRow
            label="NVIDIA Reflex (Low Latency)"
            description="Starts each frame's simulation as late as possible to minimize input latency on NVIDIA GPUs."
            f10Live
            isModified={diff("reflex")}
            defaultLabel={base.reflex}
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

        {show("fgTarget", "Dynamic FG Target", "dynamic frame gen fps") && (
          <SettingRow
            label="Dynamic Frame Generation Target (DLSS)"
            description="Automatically adjusts the DLSS FG multiplier to hit your target FPS instead of locking a fixed multiplier."
            isModified={diff("fgTarget")}
            defaultLabel={base.fgTarget}
            onReset={() => updateSettings({ fgTarget: base.fgTarget })}
          >
            <ChoicePills
              value={s.fgTarget}
              defaultValue={base.fgTarget}
              options={FG_TARGET_OPTS}
              onChange={(v) => updateSettings({ fgTarget: v })}
            />
          </SettingRow>
        )}

        {show("fgMinFps", "FG Minimum Base FPS", "min fps floor latency") && (
          <SettingRow
            label="FG Minimum Base FPS"
            description="Lowers the active FG multiplier if needed so the game itself never renders below this real base frame rate."
            isModified={diff("fgMinFps")}
            defaultLabel={base.fgMinFps}
            onReset={() => updateSettings({ fgMinFps: base.fgMinFps })}
          >
            <ChoicePills
              value={s.fgMinFps}
              defaultValue={base.fgMinFps}
              options={FG_MIN_FPS_OPTS}
              onChange={(v) => updateSettings({ fgMinFps: v })}
            />
          </SettingRow>
        )}

        {show("fgHudless", "HUD Mask", "hudless reticle minimap") && (
          <SettingRow
            label="HUD Mask for Frame Generation"
            description="Separates the HUD from generated frames so crosshairs, text, and minimap don't smear or ghost."
            isModified={diff("fgHudless")}
            defaultLabel={base.fgHudless}
            onReset={() => updateSettings({ fgHudless: base.fgHudless })}
          >
            <ChoicePills
              value={s.fgHudless}
              defaultValue={base.fgHudless}
              options={FG_HUDLESS_OPTS}
              onChange={(v) => updateSettings({ fgHudless: v })}
            />
          </SettingRow>
        )}

        {show("streamline", "NVIDIA Streamline Backend", "sl.interposer") && (
          <ToggleSettingRow
            label="NVIDIA Streamline Backend"
            description="Routes DLSS Frame Generation through NVIDIA's Streamline interposer when installed in bin\\streamline."
            checked={s.streamline}
            defaultValue={base.streamline}
            onChange={(v) => updateSettings({ streamline: v })}
          />
        )}

        {show("mfgUnlocker", "MFG Unlocker", "rtx 20 30 40 multi frame gen") && (
          <ToggleSettingRow
            label="MFG Unlocker (RTX 20 / 30 / 40)"
            description="Enables Multi-Frame Gen unlock on RTX 40 (RTX 20/30 also require a DLL in bin\\mfg). Auto-selects DLSS + Streamline."
            checked={s.mfgUnlocker}
            defaultValue={base.mfgUnlocker}
            onChange={(v) =>
              updateSettings({
                mfgUnlocker: v,
                ...(v ? { streamline: true, frameGenerator: "dlss" } : {}),
              })
            }
          />
        )}

        {show("frameWarp", "Reflex 2 Frame Warp", "experimental latewarp") && (
          <ToggleSettingRow
            label="Reflex 2 Frame Warp (Experimental)"
            description="Very experimental — warps the camera right before native present. Can stutter or crash with FG; automatically uses the native backend."
            checked={s.frameWarp}
            defaultValue={base.frameWarp}
            onChange={(v) => updateSettings({ frameWarp: v })}
          />
        )}
      </SectionCard>

      {/* Card 4: Native HDR10 */}
      <SectionCard
        title="Native HDR10"
        description="HDR10 swap-chain output and RenoDRT / RenoDX tone mapping. Zero overhead when HDR10 is Off."
        badge={s.hdr ? "HDR Active" : "HDR Off"}
        dimmed={!s.hdr}
      >
        {show("hdr", "Native HDR10 Output", "hdr10 wide gamut") && (
          <ToggleSettingRow
            label="Native HDR10 Output"
            description="Enables 10-bit HDR10 output and unlocks the title's internal HDR menu."
            checked={s.hdr}
            defaultValue={base.hdr}
            onChange={(v) => updateSettings({ hdr: v })}
          />
        )}

        {show("hdrAuto", "Auto-Toggle Windows HDR", "hdrauto") && (
          <ToggleSettingRow
            label="Auto-Toggle Windows HDR"
            description="Automatically switches Windows HDR on when launching and restores SDR on exit."
            checked={s.hdrAuto}
            defaultValue={base.hdrAuto}
            onChange={(v) => updateSettings({ hdrAuto: v })}
            dimmed={!s.hdr}
          />
        )}

        {show("hdrPaperWhite", "HDR Paper White", "nits brightness") && (
          <SliderSettingRow
            label="HDR Paper White (UI & Scene Reference)"
            description="Target white luminance in nits (150–250 typical; 203 is ITU reference)."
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

        {show("hdrMaxNits", "HDR Peak Brightness", "nits max luminance") && (
          <SettingRow
            label="HDR Peak Brightness"
            description="Maximum highlight brightness the tone mapper targets."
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

        {show("hdrTonemap", "HDR Tonemapper", "renodrt renodx aces dice") && (
          <SettingRow
            label="HDR Tonemapper"
            description="Tone-mapping curve applied before the HUD in HDR10 mode."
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
      </SectionCard>
    </div>
  );
}
