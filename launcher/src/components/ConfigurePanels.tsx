import { useState } from "react";
import { AlertTriangle, ClipboardPaste, Copy, Plus, RotateCcw, Search, Trash2 } from "lucide-react";
import { GameSettingsIni, RuntimeSettings } from "../types";
import { isSettingDifferent } from "../presets";
import { ADVANCED_FLAG_GROUPS } from "../advancedFlags";
import {
  ChoiceOption,
  ChoicePills,
  matchesSettingFilter,
  SectionCard,
  SettingRow,
  SliderSettingRow,
  ToggleSettingRow,
} from "./SettingControls";

interface SharedProps {
  settings: RuntimeSettings;
  baseline: RuntimeSettings;
  search: string;
  modifiedOnly: boolean;
  updateSettings: (patch: Partial<RuntimeSettings>) => void;
}

const CONSOLE_TARGET_OPTS: ChoiceOption[] = [
  { value: "series-x", label: "Series X", tooltip: "Full console asset tier & streaming profile (--console series-x)" },
  { value: "series-s", label: "Series S", tooltip: "Lighter VRAM footprint & streaming profile (--console series-s)" },
];

const MOVIES_OPTS: ChoiceOption[] = [
  { value: "off", label: "Play All" },
  { value: "intro", label: "Skip Intro" },
  { value: "once", label: "Skip Once" },
  { value: "all", label: "Skip All" },
];

const RT_ULTRA_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off" },
  { value: "auto", label: "Auto (Crisp)" },
  { value: "crisp", label: "Crisp" },
  { value: "max", label: "Max" },
  { value: "raw", label: "Raw" },
  { value: "rr", label: "RR Tuned" },
];

const RT_EXP_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off" },
  { value: "default", label: "Auto (>8GB)" },
  { value: "on", label: "Force On" },
];

const RT_PROBES_OPTS: ChoiceOption[] = [
  { value: "8", label: "8" },
  { value: "16", label: "16" },
  { value: "32", label: "32" },
];

const WEATHER_MODE_OPTS: ChoiceOption[] = [
  { value: "fix", label: "Seasonal Fix", tooltip: "Community seasonal weather-transition fix (LARP_WEATHER=fix)" },
  { value: "varied", label: "Varied (Dynamic)", tooltip: "Dynamic varied weather cycles independent of story chapter (LARP_WEATHER=varied)" },
  { value: "off", label: "Stock", tooltip: "Uses the game's unmodified chapter-locked weather (LARP_WEATHER=off)" },
];

const WEATHER_VARIANCE_OPTS: ChoiceOption[] = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "extreme", label: "Extreme" },
];

const PROMPTS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Live)" },
  { value: "xbox", label: "Xbox" },
  { value: "playstation", label: "PS5" },
  { value: "steam", label: "Steam" },
  { value: "keys", label: "KB/M" },
];

const DS_STRENGTH_OPTS: ChoiceOption[] = [
  { value: "strong", label: "Strong" },
  { value: "medium", label: "Medium" },
  { value: "weak", label: "Weak" },
  { value: "off", label: "Off" },
];

const DS_RUMBLE_OPTS: ChoiceOption[] = [
  { value: "vibration", label: "Vibration" },
  { value: "wall", label: "Wall" },
];

const DS_LIGHTBAR_OPTS: ChoiceOption[] = [
  { value: "game", label: "Game" },
  { value: "off", label: "Off" },
  { value: "white", label: "White" },
  { value: "blue", label: "PS Blue" },
  { value: "amber", label: "Amber" },
];

const AUDIO_BUF_OPTS: ChoiceOption[] = [
  { value: "default", label: "Title Asked", tooltip: "Leaves shared-mode WASAPI buffer size untouched (LARP_AUDIO_DEVICE_MS unset)" },
  { value: "low", label: "40 ms", aliases: ["40"] },
  { value: "medium", label: "80 ms", aliases: ["80"] },
  { value: "high", label: "120 ms", aliases: ["120"] },
];

const COMPILE_THREADS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (RAM-Safe)" },
  { value: "low", label: "Low (25%)" },
  { value: "medium", label: "Med (50%)" },
  { value: "6", label: "6" },
  { value: "8", label: "8" },
  { value: "high", label: "High (75%)" },
  { value: "max", label: "Max" },
];

const CPU_CORES_OPTS: ChoiceOption[] = [
  { value: "fast", label: "Fast (Auto Hybrid)", tooltip: "Auto-selects free on 2-tier Intel hybrid CPUs (P+E cores) and fast P-core placement elsewhere" },
  { value: "tiers", label: "Tiers (P/E)", tooltip: "Explicit 2-tier P-core / E-core affinity scheduling (LARP_CORES=tiers)" },
  { value: "free", label: "Free (OS)" },
  { value: "title", label: "Title" },
];

const VRAM_MODE_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto", tooltip: "Selects Tight on <= 6 GB GPUs, Balanced on 7–10 GB, and Relaxed on > 10 GB" },
  { value: "balanced", label: "Balanced", tooltip: "Moderate proactive target offload, heap compaction, and RT scratch trimming" },
  { value: "tight", label: "Tight", tooltip: "Aggressive zero-visual-loss containment for <= 6 GB GPUs" },
  { value: "relaxed", label: "Relaxed", tooltip: "Upstream defaults for 12+ GB GPUs" },
];

const VRS_MODE_OPTS: ChoiceOption[] = [
  { value: "safe", label: "Safe (Default)", tooltip: "Hardware VRS on secondary/forward passes while keeping G-buffer passes at 1×1 (zero asphalt/foliage grain under 1080p DLSS-RR)" },
  { value: "2x1", label: "Steady 2×1", tooltip: "Adds non-alternating 2×1 G-buffer VRS for extra GPU savings (~3–5 ms on heavy scenes); slight leaf grain possible at 1080p Balanced" },
  { value: "full", label: "Full (1440p+)", tooltip: "Forwards all title Tier-1/2 VRS rates unmodified (best suited to 1440p/4K)" },
  { value: "off", label: "Off", tooltip: "Disables hardware Variable-Rate Shading completely (LARP_VRS=0)" },
];

const ANISO_LEVEL_OPTS: ChoiceOption[] = [
  { value: "default", label: "16× (Legacy)", tooltip: "Default: legacy LARP_ANISO_16=1 toggle" },
  { value: "off", label: "Off" },
  { value: "2", label: "2×", tooltip: "LARP_ANISO=2 — safe sampler-filtered AF" },
  { value: "4", label: "4×", tooltip: "LARP_ANISO=4 — safe sampler-filtered AF" },
  { value: "8", label: "8×", tooltip: "LARP_ANISO=8 — safe sampler-filtered AF" },
  { value: "16", label: "16× (Safe)", tooltip: "LARP_ANISO=16 — preserves point, flat-LOD, and reduction samplers" },
];

const CARD_AWAKE_OPTS: ChoiceOption[] = [
  { value: "default", label: "Boost + Load", tooltip: "Reflex boost behind menus + dark-screen micro-compute counter (eliminates 40–96 ms unpause hitches)" },
  { value: "boost", label: "Boost Only", tooltip: "LARP_CARD_AWAKE=boost — Reflex boost lift only" },
  { value: "load", label: "Load Only", tooltip: "LARP_CARD_AWAKE=load — dark-screen compute counter only" },
  { value: "off", label: "Off", aliases: ["0"], tooltip: "LARP_CARD_AWAKE=0 — lets GPU clocks drop freely on menus and dark screens" },
];

const UI_HALF_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto", tooltip: "Leaves LARP_UI_HALF at runtime default" },
  { value: "off", label: "Off", aliases: ["0"] },
  { value: "on", label: "On (-46 MB)", aliases: ["1"], tooltip: "Halves 4K UI RTV/DSV targets (-46 MB gameplay / -93 MB boot)" },
];

const FP_FOV_OPTS: ChoiceOption[] = [
  { value: "default", label: "Game" },
  { value: "70", label: "70°" },
  { value: "80", label: "80°" },
  { value: "90", label: "90°" },
  { value: "100", label: "100°" },
  { value: "110", label: "110°" },
  { value: "120", label: "120°" },
];

const DS_PS5_FEEL_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Sony VID)", tooltip: "Activates PS5 haptics/triggers only for Sony VID 0x054C pads — preserves Xbox controller rumble" },
  { value: "on", label: "Force On" },
  { value: "off", label: "Off" },
];

const PIPE_WAIT_OPTS: ChoiceOption[] = [
  { value: "full", label: "Full" },
  { value: "8", label: "8 ms" },
  { value: "16", label: "16 ms" },
  { value: "32", label: "32 ms" },
];

const VRAM_LIMIT_OPTS: ChoiceOption[] = [
  { value: "menu", label: "Auto", aliases: ["default"], tooltip: "Uses Jinx's automatic VRAM budget for your GPU" },
  { value: "off", label: "Off" },
  { value: "90", label: "90%" },
  { value: "85", label: "85%" },
  { value: "80", label: "80%" },
  { value: "75", label: "75%" },
  { value: "70", label: "70%" },
  { value: "60", label: "60%" },
  { value: "50", label: "50%" },
];

function labelForOpt(options: ChoiceOption[], rawVal: string): string {
  const lc = rawVal.trim().toLowerCase();
  const found = options.find(
    (o) => o.value.toLowerCase() === lc || o.aliases?.some((a) => a.toLowerCase() === lc)
  );
  return found ? found.label : rawVal;
}

export function ConsoleRtPanel({
  settings: s,
  baseline: base,
  search,
  modifiedOnly,
  updateSettings,
}: SharedProps) {
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Console Target & Ray Tracing"
        description="Core console hardware tier (--console), ray-tracing quality overrides, and world LOD scale. Saved inside presets."
        scope="preset"
        badge="Console & RT"
        layout="grid"
      >
        {show("consoleTarget", "Console Target", "series-x series-s xbox profile") && (
          <SettingRow
            label="Console Target (--console)"
            description="Selects the console asset & streaming tier independently of your preset name."
            isModified={diff("consoleTarget")}
            defaultLabel={labelForOpt(CONSOLE_TARGET_OPTS, base.consoleTarget)}
            onReset={() => updateSettings({ consoleTarget: base.consoleTarget })}
          >
            <ChoicePills
              value={s.consoleTarget}
              defaultValue={base.consoleTarget}
              options={CONSOLE_TARGET_OPTS}
              onChange={(v) => updateSettings({ consoleTarget: v })}
            />
          </SettingRow>
        )}

        {show("rtProbes", "RT GI Probes", "global illumination probes q3") && (
          <SettingRow
            label="RT GI Probes"
            description="Ray-traced global illumination probes updated per cycle."
            isModified={diff("rtProbes")}
            defaultLabel={String(base.rtProbes)}
            onReset={() => updateSettings({ rtProbes: base.rtProbes })}
          >
            <ChoicePills
              value={String(s.rtProbes)}
              defaultValue={String(base.rtProbes)}
              options={RT_PROBES_OPTS}
              onChange={(v) => updateSettings({ rtProbes: Number(v) })}
            />
          </SettingRow>
        )}

        {show("rtUltra", "RT Ultra Mode", "ray tracing crisp max raw rr") && (
          <SettingRow
            label="RT Ultra Mode"
            description="Overrides BVH & ray-traced reflection/GI quality (heavy above Off)."
            stacked
            isModified={diff("rtUltra")}
            defaultLabel={labelForOpt(RT_ULTRA_OPTS, base.rtUltra)}
            onReset={() => updateSettings({ rtUltra: base.rtUltra })}
          >
            <ChoicePills
              value={s.rtUltra}
              defaultValue={base.rtUltra}
              options={RT_ULTRA_OPTS}
              onChange={(v) => updateSettings({ rtUltra: v })}
            />
          </SettingRow>
        )}

        {show("rtExperimental", "Experimental RT Passes", "q2 q3 ray query") && (
          <SettingRow
            label="Experimental RT Passes"
            description="Opt-in Q2+ / full-res Q3 ray-query lighting passes."
            stacked
            isModified={diff("rtExperimental")}
            defaultLabel={labelForOpt(RT_EXP_OPTS, base.rtExperimental)}
            onReset={() => updateSettings({ rtExperimental: base.rtExperimental })}
          >
            <ChoicePills
              value={s.rtExperimental}
              defaultValue={base.rtExperimental}
              options={RT_EXP_OPTS}
              onChange={(v) => updateSettings({ rtExperimental: v })}
            />
          </SettingRow>
        )}

        {show("rtGiUltra", "Unlock Ultra GI", "global illumination fog LARP_RT_GI_ULTRA") && (
          <ToggleSettingRow
            label="Unlock Ultra GI (LARP_RT_GI_ULTRA)"
            description="Allows global_illumination_quality above High (off by default to prevent outdoor white fog)."
            f10Live
            checked={s.rtGiUltra}
            defaultValue={base.rtGiUltra}
            onChange={(v) => updateSettings({ rtGiUltra: v })}
          />
        )}

        {show("sunShadowsAboveMedium", "Sun Shadows Above Medium", "directional_shadow_quality night LARP_SUN_SHADOWS_ABOVE_MEDIUM") && (
          <ToggleSettingRow
            label="Sun Shadows Above Medium (LARP_SUN_SHADOWS_ABOVE_MEDIUM)"
            description="Releases the Medium safety clamp on directional_shadow_quality (local shadows may disappear at night above Medium)."
            f10Live
            checked={s.sunShadowsAboveMedium}
            defaultValue={base.sunShadowsAboveMedium}
            onChange={(v) => updateSettings({ sunShadowsAboveMedium: v })}
          />
        )}

        {show("viewDistance", "View Distance", "lod object detail scale") && (
          <SliderSettingRow
            label="View Distance / LOD Scale"
            description="Scales world object LOD distance (1.00× is console default)."
            value={s.viewDistance}
            defaultValue={base.viewDistance}
            min={0.75}
            max={1.5}
            step={0.05}
            formatValue={(v) => `${v.toFixed(2)}×`}
            onChange={(v) => updateSettings({ viewDistance: v })}
          />
        )}
      </SectionCard>
    </div>
  );
}

export function WorldFixesPanel({
  settings: s,
  baseline: base,
  gs,
  baseGs,
  search,
  modifiedOnly,
  updateSettings,
  onChangeGs,
}: SharedProps & {
  gs: GameSettingsIni;
  baseGs: GameSettingsIni;
  onChangeGs: (patch: Partial<GameSettingsIni>) => void;
}) {
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  const gsRow = (
    key: keyof GameSettingsIni,
    label: string,
    description: string,
    options: ChoiceOption[]
  ) => {
    const cur = String(gs[key] ?? "default");
    const def = String(baseGs[key] ?? "default");
    const curOpt = options.find(
      (o) =>
        o.value.toLowerCase() === cur.toLowerCase() ||
        o.aliases?.some((a) => a.toLowerCase() === cur.toLowerCase())
    );
    const defOpt = options.find(
      (o) =>
        o.value.toLowerCase() === def.toLowerCase() ||
        o.aliases?.some((a) => a.toLowerCase() === def.toLowerCase())
    );
    const isMod = (curOpt?.value ?? cur).toLowerCase() !== (defOpt?.value ?? def).toLowerCase();
    if (!matchesSettingFilter(search, modifiedOnly, isMod, label, description, key)) {
      return null;
    }
    return (
      <SettingRow
        key={key}
        label={label}
        description={description}
        f10Live
        stacked
        isModified={isMod}
        defaultLabel={labelForOpt(options, def)}
        onReset={() => onChangeGs({ [key]: def })}
      >
        <ChoicePills
          value={cur}
          defaultValue={def}
          options={options}
          onChange={(v) => onChangeGs({ [key]: v })}
        />
      </SettingRow>
    );
  };

  return (
    <div className="space-y-5">
      <SectionCard
        title="Rendering Fixes & Texture Filtering"
        description="Build 1.0.2.1 accuracy fixes and anisotropic filtering — stay locked to your PC when switching presets."
        scope="rig"
        badge="Fixes & AF"
        layout="grid"
      >
        {show("vrsMode", "Hardware Variable-Rate Shading", "vrs shading rate gpu safe 2x1 full grain asphalt foliage LARP_VRS") && (
          <SettingRow
            label="Hardware Variable-Rate Shading (LARP_VRS)"
            description="Safe mode protects G-buffer passes at 1×1 (eliminating sunlit asphalt & foliage noise under DLSS-RR) while keeping hardware VRS on non-G-buffer passes. Syncs with F10 overlay."
            stacked
            isModified={diff("vrsMode")}
            defaultLabel="Safe (Default)"
            onReset={() => updateSettings({ vrsMode: base.vrsMode })}
          >
            <ChoicePills
              value={s.vrsMode || "safe"}
              defaultValue={base.vrsMode}
              options={VRS_MODE_OPTS}
              onChange={(v) => updateSettings({ vrsMode: v })}
            />
          </SettingRow>
        )}

        {show("anisoLevel", "Anisotropic Filtering", "16x 8x 4x 2x aniso textures road sharp LARP_ANISO") && (
          <SettingRow
            label="Anisotropic Filtering (LARP_ANISO)"
            description="Sharpens oblique road & ground textures while preserving point, flat-LOD, and reduction samplers."
            stacked
            isModified={diff("anisoLevel")}
            defaultLabel="16× (Legacy)"
            onReset={() => updateSettings({ anisoLevel: base.anisoLevel, aniso16: base.aniso16 })}
          >
            <ChoicePills
              value={!s.anisoLevel || s.anisoLevel === "default" ? (s.aniso16 ? "default" : "off") : s.anisoLevel}
              defaultValue={base.anisoLevel}
              options={ANISO_LEVEL_OPTS}
              onChange={(v) =>
                updateSettings({
                  anisoLevel: v,
                  aniso16: v === "off" ? false : v === "16" || v === "default" ? true : s.aniso16,
                })
              }
            />
          </SettingRow>
        )}

        {show("hairShadows", "Hair Tile Shadows Fix", "shader fix") && (
          <ToggleSettingRow
            label="Hair Tile Shadows Fix"
            description="D3D12 hair-shadow shader translation accuracy fix."
            checked={s.hairShadows}
            defaultValue={base.hairShadows}
            onChange={(v) => updateSettings({ hairShadows: v })}
          />
        )}

        {show("waterDisturberOrder", "Water Disturber Ordering Fix", "foam ripple LARP_WATER_DISTURBER_ORDER") && (
          <ToggleSettingRow
            label="Water Disturber Ordering Fix"
            description="Fixes per-frame water foam/ripple disturber rotation order on build 1.0.2.1 (LARP_WATER_DISTURBER_ORDER)."
            checked={s.waterDisturberOrder}
            defaultValue={base.waterDisturberOrder}
            onChange={(v) => updateSettings({ waterDisturberOrder: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Weather & Atmosphere"
        description="Dynamic weather engine and free-roam rain restoration — never reset by visual presets."
        scope="rig"
        badge="Weather"
        layout="grid"
      >
        {show("weatherMode", "Weather System", "weather fix varied beer atmosphere clouds") && (
          <SettingRow
            label="Weather System (LARP_WEATHER)"
            description="Seasonal transition fix, Beer 0.13 dynamic varied weather, or unmodified chapter-locked weather."
            stacked
            isModified={diff("weatherMode") || diff("weatherFix")}
            defaultLabel="Seasonal Fix"
            onReset={() => updateSettings({ weatherMode: base.weatherMode, weatherFix: base.weatherFix })}
          >
            <ChoicePills
              value={s.weatherMode || (s.weatherFix ? "fix" : "off")}
              defaultValue={base.weatherMode}
              options={WEATHER_MODE_OPTS}
              onChange={(v) => updateSettings({ weatherMode: v, weatherFix: v !== "off" })}
            />
          </SettingRow>
        )}

        {s.weatherMode === "varied" &&
          show("weatherVariance", "Weather Variance", "storms rain frequency") && (
            <SettingRow
              label="Varied Weather Variance (LARP_WEATHER_VARIANCE)"
              description="How often varied weather shifts between fair spells, rain, and storms."
              stacked
              isModified={diff("weatherVariance")}
              defaultLabel="High"
              onReset={() => updateSettings({ weatherVariance: base.weatherVariance })}
            >
              <ChoicePills
                value={s.weatherVariance}
                defaultValue={base.weatherVariance}
                options={WEATHER_VARIANCE_OPTS}
                onChange={(v) => updateSettings({ weatherVariance: v })}
              />
            </SettingRow>
          )}

        {show("rainFix", "Free-Roam Rain Fix", "precipitation rain storm") && (
          <ToggleSettingRow
            label="Free-Roam Rain Fix"
            description="Restores missing free-roam rain precipitation on build 1.0.2.1 (LARP_RAIN_FIX)."
            f10Live
            checked={s.rainFix}
            defaultValue={base.rainFix}
            onChange={(v) => updateSettings({ rainFix: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Camera & Post-FX Preferences"
        description="Personal camera aesthetics (DoF and screen/ADS vignettes) — preserved across presets."
        scope="rig"
        badge="Post-FX"
        layout="grid"
      >
        {show("depthOfField", "Depth of Field", "dof blur") && (
          <ToggleSettingRow
            label="Depth of Field"
            description="Disable to skip DoF post-process pipelines for sharper distance."
            checked={s.depthOfField}
            defaultValue={base.depthOfField}
            onChange={(v) => updateSettings({ depthOfField: v })}
          />
        )}

        {show("darkEdges", "Screen Vignette", "dark edges corners") && (
          <ToggleSettingRow
            label="Screen Vignette (Dark Edges)"
            description="Disable to remove darkened screen borders live in both SDR and HDR."
            f10Live
            checked={s.darkEdges}
            defaultValue={base.darkEdges}
            onChange={(v) => updateSettings({ darkEdges: v })}
          />
        )}

        {show("aimVignette", "Aim / ADS Vignette", "scope zoom dark edges") && (
          <ToggleSettingRow
            label="Aim / ADS Vignette"
            description="Controls the separate darkening vignette when aiming down sights (LARP_AIM_VIGNETTE)."
            checked={s.aimVignette}
            defaultValue={base.aimVignette}
            onChange={(v) => updateSettings({ aimVignette: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="HUD, Picture & Language"
        description="Personal UI scale, ultrawide HUD anchor, brightness, and overlay language — synced live with F10."
        scope="rig"
        badge="F10 Live"
        layout="grid"
      >
        {gsRow("hudPlacement", "Ultrawide HUD Placement", "Radar and HUD anchor positioning on 21:9 / 32:9 monitors.", [
          { value: "default", label: "Centered", aliases: ["centered"] },
          { value: "screen edges", label: "Screen Edges" },
        ])}

        {gsRow("hudScale", "HUD Scale", "Scales the radar and HUD anchored at bottom-left.", [
          { value: "50%", label: "50%" },
          { value: "75%", label: "75%" },
          { value: "default", label: "100%", aliases: ["100%"] },
          { value: "125%", label: "125%" },
          { value: "150%", label: "150%" },
        ])}

        {gsRow("exposure", "Exposure Offset (EV)", "Live brightness offset in stops (-1.0 to +1.0 EV).", [
          { value: "-1.0", label: "-1.0" },
          { value: "-0.5", label: "-0.5" },
          { value: "-0.25", label: "-0.25" },
          { value: "default", label: "0.0 EV", aliases: ["0.0", "0"] },
          { value: "+0.25", label: "+0.25" },
          { value: "+0.5", label: "+0.5" },
          { value: "+1.0", label: "+1.0" },
        ])}

        {gsRow("gamma", "Picture Gamma", "Display gamma curve (15 = 2.4 default; lower is brighter).", [
          { value: "10", label: "10 (Bright)" },
          { value: "12", label: "12" },
          { value: "default", label: "15 (2.4)", aliases: ["15"] },
          { value: "18", label: "18" },
          { value: "20", label: "20 (Dark)" },
        ])}

        {gsRow("language", "Overlay & Menu Language", "Language for the F9/F10 overlay.", [
          { value: "default", label: "Auto (System)" },
          { value: "en", label: "English" },
          { value: "de", label: "Deutsch" },
          { value: "es", label: "Español" },
          { value: "fr", label: "Français" },
          { value: "pl", label: "Polski" },
          { value: "pt-BR", label: "PT-BR" },
          { value: "ru", label: "Русский" },
          { value: "tr", label: "Türkçe" },
          { value: "zh-CN", label: "简体中文" },
          { value: "zh-TW", label: "繁體中文" },
        ])}
      </SectionCard>
    </div>
  );
}

export function StartupPanel({
  settings: s,
  baseline: base,
  search,
  modifiedOnly,
  updateSettings,
}: SharedProps) {
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Boot, Logos & Startup Movies"
        description="Skip legal screens, control Bink playback, and toggle runtime integrations."
        scope="rig"
        badge="Launch Flow"
        layout="grid"
      >
        {show("skipToIis", "Skip Boot Logos", "skipToIIS legal intro") && (
          <ToggleSettingRow
            label="Skip Boot Logos (-skipToIIS)"
            description="Jumps past startup logos straight to the title screen."
            checked={s.skipToIis}
            defaultValue={base.skipToIis}
            onChange={(v) => updateSettings({ skipToIis: v })}
          />
        )}

        {show("movies", "Startup Movies", "bink skip intro video") && (
          <SettingRow
            label="Startup Movies & Bink Skip"
            description="Controls whether intro and Bink cutscenes play or skip."
            stacked
            isModified={diff("movies")}
            defaultLabel="Skip Intro"
            onReset={() => updateSettings({ movies: base.movies })}
          >
            <ChoicePills
              value={s.movies}
              defaultValue={base.movies}
              options={MOVIES_OPTS}
              onChange={(v) => updateSettings({ movies: v })}
            />
          </SettingRow>
        )}

        {show("screenOverlay", "In-Game Overlay", "f9 f10 hud performance") && (
          <ToggleSettingRow
            label="In-Game Overlay (F9 / F10)"
            description="Enables the live F9 frametime HUD and F10 settings menu."
            checked={s.screenOverlay}
            defaultValue={base.screenOverlay}
            onChange={(v) => updateSettings({ screenOverlay: v })}
          />
        )}

        {show("vise", "VISE Integration", "mods loader") && (
          <ToggleSettingRow
            label="VISE Integration (LARP_VISE)"
            description="Loads VISE mod integration when present in bin\\mods."
            checked={s.vise}
            defaultValue={base.vise}
            onChange={(v) => updateSettings({ vise: v })}
          />
        )}

        {show("keepAwake", "Prevent Display & System Sleep", "LARP_KEEP_AWAKE power request modern standby gamepad") && (
          <ToggleSettingRow
            label="Prevent Display & System Sleep (LARP_KEEP_AWAKE)"
            description="Holds a Windows PowerCreateRequest while the game runs so Modern Standby laptops stay awake during gamepad sessions."
            checked={s.keepAwake}
            defaultValue={base.keepAwake}
            onChange={(v) => updateSettings({ keepAwake: v })}
          />
        )}

        {show("firstPerson", "First-Person View", "f7 camera driving") && (
          <ToggleSettingRow
            label="Start in First-Person (F7)"
            description="Starts on-foot and driving cameras in first-person mode."
            f10Live
            checked={s.firstPerson}
            defaultValue={base.firstPerson}
            onChange={(v) => updateSettings({ firstPerson: v })}
          />
        )}

        {show("firstPersonFov", "First-Person FOV", "field of view 90 100 110") && (
          <SettingRow
            label="First-Person Base FOV (16:9)"
            description="Horizontal base field of view in first-person mode (zoom scales proportionally)."
            f10Live
            stacked
            isModified={diff("firstPersonFov")}
            defaultLabel="Game"
            onReset={() => updateSettings({ firstPersonFov: base.firstPersonFov })}
          >
            <ChoicePills
              value={s.firstPersonFov}
              defaultValue={base.firstPersonFov}
              options={FP_FOV_OPTS}
              onChange={(v) => updateSettings({ firstPersonFov: v })}
            />
          </SettingRow>
        )}
      </SectionCard>

      <SectionCard
        title="Owned Add-Ons & DLC (LARP_OWNED)"
        description="Opt-in store entitlements — only activates content already in your game files."
        scope="rig"
        badge="Opt-In DLC"
        layout="grid"
      >
        {show("dlcUltimateEdition", "Ultimate Edition", "dlc 9PN4LLBR8RCH") && (
          <ToggleSettingRow
            label="Ultimate Edition Add-On"
            description="Store Product ID 9PN4LLBR8RCH."
            checked={s.dlcUltimateEdition}
            defaultValue={base.dlcUltimateEdition}
            onChange={(v) => updateSettings({ dlcUltimateEdition: v })}
          />
        )}

        {show("dlcViceCityPack", "Vice City Pack", "dlc 9PLVSSH8849X") && (
          <ToggleSettingRow
            label="Vice City Pack"
            description="Store Product ID 9PLVSSH8849X."
            checked={s.dlcViceCityPack}
            defaultValue={base.dlcViceCityPack}
            onChange={(v) => updateSettings({ dlcViceCityPack: v })}
          />
        )}

        {show("ownedAddons", "Additional Store Product IDs", "dlc custom owned") && (
          <SettingRow
            label="Additional Store Product IDs"
            description="Comma-separated Microsoft Store IDs appended to LARP_OWNED."
            isModified={diff("ownedAddons")}
            defaultLabel="None"
            onReset={() => updateSettings({ ownedAddons: "" })}
            fullWidth
          >
            <input
              type="text"
              placeholder="e.g. 9PN4LLBR8RCH"
              value={s.ownedAddons}
              onChange={(e) => updateSettings({ ownedAddons: e.target.value })}
              className="w-[240px] px-3 py-1.5 rounded-lg bg-[#0C0C10] border border-white/15 text-[12px] font-mono text-[#F4F4F6] focus:border-[var(--accent)] focus:outline-none"
            />
          </SettingRow>
        )}
      </SectionCard>
    </div>
  );
}

export function InputAudioPanel({
  settings: s,
  baseline: base,
  search,
  modifiedOnly,
  updateSettings,
}: SharedProps) {
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Input & Mouse"
        description="On-screen glyphs and native mouse & keyboard handling."
        scope="rig"
        badge="Controls"
        layout="grid"
      >
        {show("prompts", "Button Prompts", "xbox playstation keyboard icons") && (
          <SettingRow
            label="Button Prompts"
            description="On-screen button glyphs displayed in-game."
            stacked
            isModified={diff("prompts")}
            defaultLabel="Auto (Live)"
            onReset={() => updateSettings({ prompts: base.prompts })}
          >
            <ChoicePills
              value={s.prompts === "kbm" ? "keys" : s.prompts}
              defaultValue={base.prompts}
              options={PROMPTS_OPTS}
              onChange={(v) => updateSettings({ prompts: v })}
            />
          </SettingRow>
        )}

        {show("darnerMouse", "Direct Mouse & Keyboard", "mnk controls") && (
          <ToggleSettingRow
            label="Direct Mouse & Keyboard (LARP_CONTROLS=mnk)"
            description="Forces native mouse/keyboard profile at startup."
            checked={s.darnerMouse}
            defaultValue={base.darnerMouse}
            onChange={(v) => updateSettings({ darnerMouse: v })}
          />
        )}

        {show("mixedInput", "Mixed-Input Prompt Switching", "live prompts gamepad keyboard mouse switch") && (
          <ToggleSettingRow
            label="Dynamic Mixed-Input Switching (LARP_MIXED_INPUT)"
            description="Automatically switches live button prompts between KB+M, Xbox, PlayStation, and Steam controllers."
            checked={s.mixedInput}
            defaultValue={base.mixedInput}
            onChange={(v) => updateSettings({ mixedInput: v })}
          />
        )}

        {show("mouseConfine", "Confine Mouse", "cursor monitor lock") && (
          <ToggleSettingRow
            label="Confine Mouse to Window"
            description="Prevents cursor from slipping onto secondary monitors."
            checked={s.mouseConfine}
            defaultValue={base.mouseConfine}
            onChange={(v) => updateSettings({ mouseConfine: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="DualSense Controller"
        description="PS5 adaptive triggers, HD haptics gain, and lightbar color."
        scope="rig"
        badge="PS5"
        layout="grid"
        collapsible
      >
        {show("dsTriggers", "DualSense Adaptive Triggers", "ps5 resistance") && (
          <ToggleSettingRow
            label="Adaptive Triggers"
            description="Native trigger resistance effects on PS5 DualSense."
            checked={s.dsTriggers}
            defaultValue={base.dsTriggers}
            onChange={(v) => updateSettings({ dsTriggers: v })}
          />
        )}

        {show("dsTriggerStrength", "Trigger Strength", "strong medium weak") && (
          <SettingRow
            label="Trigger Strength"
            description="Overall stiffness of adaptive trigger resistance."
            stacked
            isModified={diff("dsTriggerStrength")}
            defaultLabel="Strong"
            onReset={() => updateSettings({ dsTriggerStrength: base.dsTriggerStrength })}
            dimmed={!s.dsTriggers}
          >
            <ChoicePills
              value={s.dsTriggerStrength}
              defaultValue={base.dsTriggerStrength}
              options={DS_STRENGTH_OPTS}
              onChange={(v) => updateSettings({ dsTriggerStrength: v })}
            />
          </SettingRow>
        )}

        {show("dsTriggerRumble", "Trigger Rumble Style", "vibration wall") && (
          <SettingRow
            label="Trigger Rumble Style"
            description="Continuous vibration or crisp tactile resistance wall."
            isModified={diff("dsTriggerRumble")}
            defaultLabel="Vibration"
            onReset={() => updateSettings({ dsTriggerRumble: base.dsTriggerRumble })}
            dimmed={!s.dsTriggers}
          >
            <ChoicePills
              value={s.dsTriggerRumble}
              defaultValue={base.dsTriggerRumble}
              options={DS_RUMBLE_OPTS}
              onChange={(v) => updateSettings({ dsTriggerRumble: v })}
            />
          </SettingRow>
        )}

        {show("dsHaptics", "DualSense Haptics", "rumble audio haptics") && (
          <ToggleSettingRow
            label="HD Haptics"
            description="HD audio-driven haptic feedback on DualSense."
            checked={s.dsHaptics}
            defaultValue={base.dsHaptics}
            onChange={(v) => updateSettings({ dsHaptics: v })}
          />
        )}

        {show("dsHapticsGain", "Haptics Gain", "db intensity") && (
          <SliderSettingRow
            label="Haptics Gain"
            description="Feedback amplitude in dB (LARP_HAPTICS_GAIN_DB)."
            value={s.dsHapticsGain}
            defaultValue={base.dsHapticsGain}
            min={0}
            max={40}
            step={2}
            formatValue={(v) => `${v} dB`}
            onChange={(v) => updateSettings({ dsHapticsGain: v })}
            dimmed={!s.dsHaptics}
          />
        )}

        {show("dsLightbar", "DualSense Lightbar", "led color") && (
          <SettingRow
            label="Lightbar Color"
            description="Controller LED strip behavior."
            stacked
            isModified={diff("dsLightbar")}
            defaultLabel="Game"
            onReset={() => updateSettings({ dsLightbar: base.dsLightbar })}
          >
            <ChoicePills
              value={s.dsLightbar}
              defaultValue={base.dsLightbar}
              options={DS_LIGHTBAR_OPTS}
              onChange={(v) => updateSettings({ dsLightbar: v })}
            />
          </SettingRow>
        )}

        {show("dsTouchpadMap", "DualSense Touchpad Map", "touchpad pan pinch zoom map") && (
          <ToggleSettingRow
            label="DualSense Touchpad Map Pan & Pinch (LARP_DS_TOUCHPAD_MAP)"
            description="Single-finger pan and two-finger pinch zoom on the world map using the DualSense/DS4 touchpad."
            checked={s.dsTouchpadMap}
            defaultValue={base.dsTouchpadMap}
            onChange={(v) => updateSettings({ dsTouchpadMap: v })}
          />
        )}

        {show("dsPs5Feel", "DualSense PS5 Feel Gate", "xbox rumble sony vid") && (
          <SettingRow
            label="PS5 DualSense Feel Mode"
            description="Auto gates PS5 haptics/triggers to Sony VID 0x054C pads so Xbox controller rumble stays intact."
            stacked
            isModified={diff("dsPs5Feel")}
            defaultLabel="Auto (Sony VID)"
            onReset={() => updateSettings({ dsPs5Feel: base.dsPs5Feel })}
          >
            <ChoicePills
              value={s.dsPs5Feel}
              defaultValue={base.dsPs5Feel}
              options={DS_PS5_FEEL_OPTS}
              onChange={(v) => updateSettings({ dsPs5Feel: v })}
            />
          </SettingRow>
        )}
      </SectionCard>

      <SectionCard
        title="Audio Engine"
        description="WASAPI buffer sizing, thread priority, stereo fallback, and DSP reverb."
        scope="rig"
        badge="WASAPI"
        layout="grid"
      >
        {show("audioBuffer", "WASAPI Audio Buffer", "crackle latency 40 80 120") && (
          <SettingRow
            label="WASAPI Audio Buffer"
            description="Raise to 80–120 ms if audio crackles during shader compile."
            stacked
            isModified={diff("audioBuffer")}
            defaultLabel="Title Asked"
            onReset={() => updateSettings({ audioBuffer: base.audioBuffer })}
          >
            <ChoicePills
              value={s.audioBuffer}
              defaultValue={base.audioBuffer}
              options={AUDIO_BUF_OPTS}
              onChange={(v) => updateSettings({ audioBuffer: v })}
            />
          </SettingRow>
        )}

        {show("audioPriority", "Audio Thread Priority", "boost") && (
          <ToggleSettingRow
            label="Audio Thread Priority Boost"
            description="Keeps audio mixing above background shader workers."
            checked={s.audioPriority}
            defaultValue={base.audioPriority}
            onChange={(v) => updateSettings({ audioPriority: v })}
          />
        )}

        {show("audioReverb", "Spatial Audio Reverb", "dsp cpu") && (
          <ToggleSettingRow
            label="Spatial Audio Reverb"
            description="Disable only to shave minor CPU DSP overhead."
            checked={s.audioReverb}
            defaultValue={base.audioReverb}
            onChange={(v) => updateSettings({ audioReverb: v })}
          />
        )}

        {show("stereoAudio", "Stereo Audio Fallback", "LARP_STEREO_AUDIO realtek nahimic apo spatial") && (
          <ToggleSettingRow
            label="Stereo Audio Fallback (LARP_STEREO_AUDIO)"
            description="Declines ISpatialAudioClient so Realtek, Nahimic, and Equalizer APO setups route clean Windows stereo output."
            checked={s.stereoAudio}
            defaultValue={base.stereoAudio}
            onChange={(v) => updateSettings({ stereoAudio: v })}
          />
        )}
      </SectionCard>
    </div>
  );
}

function parseEnvBlock(raw: string): Record<string, string> {
  const parsed: Record<string, string> = {};
  for (const rawLine of raw.split(/\r?\n/)) {
    let line = rawLine.trim();
    if (!line || line.startsWith("#") || line.startsWith("//")) continue;
    line = line.replace(/^export\s+/i, "").replace(/^\$env:/i, "").trim();
    const eq = line.indexOf("=");
    if (eq <= 0) continue;
    const k = line.slice(0, eq).trim();
    let v = line.slice(eq + 1).trim();
    if ((v.startsWith('"') && v.endsWith('"')) || (v.startsWith("'") && v.endsWith("'"))) {
      v = v.slice(1, -1);
    }
    if (k) parsed[k] = v;
  }
  return parsed;
}

export function PerfEnvPanel({
  settings: s,
  baseline: base,
  search,
  modifiedOnly,
  updateSettings,
  envKey,
  envVal,
  setEnvKey,
  setEnvVal,
}: SharedProps & {
  envKey: string;
  envVal: string;
  setEnvKey: (v: string) => void;
  setEnvVal: (v: string) => void;
}) {
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  const [bulkText, setBulkText] = useState("");
  const [bulkNote, setBulkNote] = useState<string | null>(null);
  const [copiedEnv, setCopiedEnv] = useState(false);
  const [advSearch, setAdvSearch] = useState("");

  const setEnvOverride = (key: string, val: string | null) => {
    const next = { ...(s.extraEnv ?? {}) };
    const nextDisabled = { ...(s.disabledExtraEnv ?? {}) };
    if (val === null) {
      delete next[key];
      delete nextDisabled[key];
    } else {
      next[key] = val;
      delete nextDisabled[key];
    }
    updateSettings({ extraEnv: next, disabledExtraEnv: nextDisabled });
  };

  const setEnvValueKeepState = (key: string, val: string, enabled: boolean) => {
    if (enabled) {
      updateSettings({ extraEnv: { ...(s.extraEnv ?? {}), [key]: val } });
    } else {
      updateSettings({ disabledExtraEnv: { ...(s.disabledExtraEnv ?? {}), [key]: val } });
    }
  };

  const toggleEnvEnabled = (key: string, val: string, currentlyEnabled: boolean) => {
    const next = { ...(s.extraEnv ?? {}) };
    const nextDisabled = { ...(s.disabledExtraEnv ?? {}) };
    if (currentlyEnabled) {
      delete next[key];
      nextDisabled[key] = val;
    } else {
      delete nextDisabled[key];
      next[key] = val;
    }
    updateSettings({ extraEnv: next, disabledExtraEnv: nextDisabled });
  };

  const resetAdvancedFlagsToDefaults = () => {
    const next = { ...(s.extraEnv ?? {}) };
    const nextDisabled = { ...(s.disabledExtraEnv ?? {}) };
    for (const g of ADVANCED_FLAG_GROUPS) {
      for (const f of g.flags) {
        delete next[f.key];
        delete nextDisabled[f.key];
      }
    }
    updateSettings({ extraEnv: next, disabledExtraEnv: nextDisabled });
  };

  const applyBulkText = (text: string) => {
    const parsed = parseEnvBlock(text);
    const count = Object.keys(parsed).length;
    if (count === 0) {
      setBulkNote("No KEY=VALUE lines found");
      return;
    }
    const nextDisabled = { ...(s.disabledExtraEnv ?? {}) };
    for (const k of Object.keys(parsed)) {
      delete nextDisabled[k];
    }
    updateSettings({ extraEnv: { ...(s.extraEnv ?? {}), ...parsed }, disabledExtraEnv: nextDisabled });
    setBulkText("");
    setBulkNote(`Applied ${count} flag${count === 1 ? "" : "s"}`);
    window.setTimeout(() => setBulkNote(null), 2500);
  };

  const allEnvEntries: { key: string; value: string; enabled: boolean }[] = [
    ...Object.entries(s.extraEnv ?? {}).map(([key, value]) => ({ key, value, enabled: true })),
    ...Object.entries(s.disabledExtraEnv ?? {})
      .filter(([key]) => (s.extraEnv ?? {})[key] === undefined)
      .map(([key, value]) => ({ key, value, enabled: false })),
  ].sort((a, b) => a.key.localeCompare(b.key));
  const advOverrideCount = ADVANCED_FLAG_GROUPS.flatMap((g) => g.flags).filter(
    (f) => (s.extraEnv ?? {})[f.key] !== undefined || (s.disabledExtraEnv ?? {})[f.key] !== undefined
  ).length;

  return (
    <div className="space-y-5">
      <SectionCard
        title="Shader Compilation, CPU & Diagnostics"
        description="Pipeline worker concurrency, hybrid CPU core placement, storage priority, and GPU crash telemetry."
        scope="rig"
        badge="Engine Tuning"
        layout="grid"
      >
        {show("compileThreads", "Shader Compile Threads", "preload threads workers") && (
          <SettingRow
            label="Shader Compile Threads"
            description="Worker threads building D3D12 pipelines (Auto is RAM-safe)."
            stacked
            isModified={diff("compileThreads")}
            defaultLabel="Auto (RAM-Safe)"
            onReset={() => updateSettings({ compileThreads: base.compileThreads })}
          >
            <ChoicePills
              value={s.compileThreads}
              defaultValue={base.compileThreads}
              options={COMPILE_THREADS_OPTS}
              onChange={(v) => updateSettings({ compileThreads: v })}
            />
          </SettingRow>
        )}

        {show("cpuCores", "CPU Core Policy", "hybrid p-core e-core scheduler") && (
          <SettingRow
            label="CPU Core Policy"
            description="Places critical render threads on P-cores on hybrid CPUs."
            stacked
            isModified={diff("cpuCores")}
            defaultLabel="Fast (Auto Hybrid)"
            onReset={() => updateSettings({ cpuCores: base.cpuCores })}
          >
            <ChoicePills
              value={s.cpuCores}
              defaultValue={base.cpuCores}
              options={CPU_CORES_OPTS}
              onChange={(v) => updateSettings({ cpuCores: v })}
            />
          </SettingRow>
        )}

        {show("pipelineWait", "Pipeline Wait Budget", "stutter compile wait") && (
          <SettingRow
            label="Pipeline Wait Budget"
            description="How long a frame waits for an uncached shader before skipping."
            stacked
            isModified={diff("pipelineWait")}
            defaultLabel="Full"
            onReset={() => updateSettings({ pipelineWait: base.pipelineWait })}
          >
            <ChoicePills
              value={s.pipelineWait}
              defaultValue={base.pipelineWait}
              options={PIPE_WAIT_OPTS}
              onChange={(v) => updateSettings({ pipelineWait: v })}
            />
          </SettingRow>
        )}

        {show("cardAwake", "GPU Keep-Awake Behind Menus", "LARP_CARD_AWAKE boost load clocks unpause hitch") && (
          <SettingRow
            label="GPU Keep-Awake (LARP_CARD_AWAKE)"
            description="Prevents GPU clock ramp-down hitches behind pause menus and black loading screens."
            stacked
            isModified={diff("cardAwake")}
            defaultLabel="Boost + Load"
            onReset={() => updateSettings({ cardAwake: base.cardAwake })}
          >
            <ChoicePills
              value={s.cardAwake || "default"}
              defaultValue={base.cardAwake}
              options={CARD_AWAKE_OPTS}
              onChange={(v) => updateSettings({ cardAwake: v })}
            />
          </SettingRow>
        )}

        {show("nvapiCvv", "NVAPI CPU-Visible VRAM", "rebar cvv") && (
          <ToggleSettingRow
            label="NVAPI CPU-Visible VRAM (CVV)"
            description="Opt-in for Resizable BAR NVIDIA GPUs on Win10 / pre-24H2."
            f10Live
            checked={s.nvapiCvv}
            defaultValue={base.nvapiCvv}
            onChange={(v) => updateSettings({ nvapiCvv: v })}
          />
        )}

        {show("dstorageLowIoPrio", "DirectStorage Low Background I/O", "LARP_DSTORAGE_LOW_IO_PRIO ssd streaming") && (
          <ToggleSettingRow
            label="DirectStorage Low Background I/O (LARP_DSTORAGE_LOW_IO_PRIO)"
            description="Deprioritizes bulk background reads while keeping texture mips and realtime lanes at normal I/O priority."
            checked={s.dstorageLowIoPrio}
            defaultValue={base.dstorageLowIoPrio}
            onChange={(v) => updateSettings({ dstorageLowIoPrio: v })}
          />
        )}

        {show("tightCopies", "Tight Buffer Slab Alignment", "LARP_TIGHT_COPIES ownedslab 4kb alignment agility") && (
          <ToggleSettingRow
            label="Tight Buffer Slab Alignment (LARP_TIGHT_COPIES)"
            description="Opt-in 4 KiB tight buffer placement inside owned GPU buffer slabs on D3D12 Agility SDK 1.618+."
            checked={s.tightCopies}
            defaultValue={base.tightCopies}
            onChange={(v) => updateSettings({ tightCopies: v })}
          />
        )}

        {show("gpuDebug", "GPU Crash Diagnostics", "dred device removed") && (
          <ToggleSettingRow
            label="GPU Crash Diagnostics (DRED)"
            description="Captures GPU breadcrumbs on Device Removed crashes (slight overhead)."
            checked={s.gpuDebug}
            defaultValue={base.gpuDebug}
            onChange={(v) => updateSettings({ gpuDebug: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="VRAM & Streaming Guardrails"
        description="Hardware VRAM-saving controls — 6 GB GPUs must keep the auto stream floor ≥ 2,576 MB."
        scope="rig"
        badge="Floor ≥ 2,576 MB"
        layout="grid"
      >
        {show("uiHalf", "Half-Size UI Targets", "interface memory LARP_UI_HALF 6gb vram") && (
          <SettingRow
            label="Half-Size UI Targets (LARP_UI_HALF)"
            description="Halves 4K UI render/depth targets on 1080p/6 GB rigs (-46 MB gameplay / -93 MB boot)."
            stacked
            isModified={diff("uiHalf")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ uiHalf: base.uiHalf })}
          >
            <ChoicePills
              value={s.uiHalf}
              defaultValue={base.uiHalf}
              options={UI_HALF_OPTS}
              onChange={(v) => updateSettings({ uiHalf: v })}
            />
          </SettingRow>
        )}

        {show("vramLimit", "VRAM Cap", "card budget percent") && (
          <SettingRow
            label="VRAM Cap (%)"
            description="Holds kept textures and pools under a % of GPU VRAM."
            f10Live
            stacked
            isModified={diff("vramLimit")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ vramLimit: base.vramLimit })}
          >
            <ChoicePills
              value={s.vramLimit}
              defaultValue={base.vramLimit}
              options={VRAM_LIMIT_OPTS}
              onChange={(v) => updateSettings({ vramLimit: v })}
            />
          </SettingRow>
        )}

        {show("streamBudgetMb", "Stream Budget", "mb memory 2576") && (
          <SettingRow
            label="Stream Budget Override (MB)"
            description="Leave blank for Auto (recommended). Below 2,576 MB causes blurry textures on 6 GB."
            isModified={diff("streamBudgetMb")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ streamBudgetMb: null })}
          >
            <div className="flex flex-col items-end gap-1.5">
              <input
                type="number"
                placeholder="Auto"
                value={s.streamBudgetMb ?? ""}
                onChange={(e) =>
                  updateSettings({
                    streamBudgetMb: e.target.value ? Number(e.target.value) : null,
                  })
                }
                className="w-[140px] px-3 py-1.5 rounded-lg bg-[#0C0C10] border border-white/15 text-[12.5px] font-mono text-[#F4F4F6] text-right focus:border-[var(--accent)] focus:outline-none"
              />
              {s.streamBudgetMb !== null && s.streamBudgetMb < 2576 && (
                <div className="flex items-center gap-1 text-[11px] text-amber-300">
                  <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
                  Below 2,576 MB floor
                </div>
              )}
            </div>
          </SettingRow>
        )}

        {show("vramMode", "VRAM Control Mode", "vram mode auto balanced tight relaxed offload compact reserve settings.ini JINX_NATIVE_VRAM_MODE") && (
          <SettingRow
            label="VRAM Control Mode"
            description="Coordinates idle target offload, sparse buffer compaction, RT scratch trimming, and VRAM reserve. Auto selects Tight on <= 6 GB GPUs."
            stacked
            isModified={diff("vramMode")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ vramMode: base.vramMode })}
          >
            <ChoicePills
              value={s.vramMode || "auto"}
              defaultValue={base.vramMode}
              options={VRAM_MODE_OPTS}
              onChange={(v) => updateSettings({ vramMode: v })}
            />
          </SettingRow>
        )}

        {show("cardBudgetMb", "Card VRAM Budget", "mb vram") && (
          <SettingRow
            label="Card VRAM Override (MB)"
            description="Leave blank to auto-detect physical GPU VRAM."
            isModified={diff("cardBudgetMb")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ cardBudgetMb: null })}
          >
            <input
              type="number"
              placeholder="Auto"
              value={s.cardBudgetMb ?? ""}
              onChange={(e) =>
                updateSettings({
                  cardBudgetMb: e.target.value ? Number(e.target.value) : null,
                })
              }
              className="w-[140px] px-3 py-1.5 rounded-lg bg-[#0C0C10] border border-white/15 text-[12.5px] font-mono text-[#F4F4F6] text-right focus:border-[var(--accent)] focus:outline-none"
            />
          </SettingRow>
        )}
      </SectionCard>

      {show("extraEnv", "Advanced CPU & Runtime Flags", "remake defer bind plan native dsp lpt env") && (
        <SectionCard
          title="Advanced CPU & Runtime Flags"
          description="Toggle built-in CPU-layer, descriptor, audio DSP, and deferred-recording flags without editing files. Default-ON optimizations stay active unless overridden."
          scope="rig"
          badge={`${advOverrideCount} Overridden`}
          collapsible
          defaultCollapsed={true}
        >
          <div className="p-4 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2 pb-1">
              <div className="relative flex-1 min-w-[180px] max-w-xs">
                <Search className="w-3 h-3 text-[#71717A] absolute left-2.5 top-1/2 -translate-y-1/2" />
                <input
                  type="text"
                  value={advSearch}
                  onChange={(e) => setAdvSearch(e.target.value)}
                  placeholder="Search LARP_* flag or subsystem..."
                  className="w-full pl-7 pr-2.5 py-1 rounded-lg bg-[#0C0C10] border border-white/[0.12] text-[11px] font-mono text-[#F4F4F6] focus:border-[var(--accent)] focus:outline-none"
                />
              </div>
              <button
                type="button"
                disabled={advOverrideCount === 0}
                onClick={resetAdvancedFlagsToDefaults}
                className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-[var(--accent-border)] text-[var(--accent-hi)] hover:bg-[var(--accent-soft)] disabled:opacity-35 text-[11px] font-medium flex items-center gap-1.5 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" /> Reset Flags to Defaults
              </button>
            </div>
            {ADVANCED_FLAG_GROUPS.map((group) => {
              const q = (advSearch || search).trim().toLowerCase();
              const visibleFlags = q
                ? group.flags.filter(
                    (f) =>
                      f.key.toLowerCase().includes(q) ||
                      f.desc.toLowerCase().includes(q) ||
                      group.title.toLowerCase().includes(q)
                  )
                : group.flags;
              if (visibleFlags.length === 0) return null;
              return (
                <div key={group.title} className="space-y-2">
                  <div className="flex items-baseline justify-between border-b border-white/10 pb-1">
                    <span className="text-[12px] font-semibold tracking-wide text-[var(--accent-hi)]">{group.title}</span>
                    <span className="text-[10.5px] text-[#71717A]">{group.subtitle}</span>
                  </div>
                  <div className="grid grid-cols-1 @3xl:grid-cols-2 gap-1.5">
                    {visibleFlags.map((flag) => {
                      const current = (s.extraEnv ?? {})[flag.key];
                      const isOverridden = current !== undefined;
                      return (
                        <div
                          key={flag.key}
                          className={`flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 rounded-lg border text-[11.5px] ${
                            isOverridden
                              ? "bg-[var(--accent-soft)] border-[var(--accent-border)]"
                              : "bg-[#0C0C10] border-white/10"
                          }`}
                        >
                          <div className="min-w-0 flex-1">
                            <div className="flex items-center gap-2">
                              <span className="font-mono text-[#F4F4F6]">{flag.key}</span>
                              <span className="text-[10px] px-1.5 py-0.5 rounded bg-white/[0.08] text-[#A1A1AA] font-mono">
                                Default: {flag.defaultLabel}
                              </span>
                            </div>
                            <div className="text-[10.5px] text-[#71717A] truncate">{flag.desc}</div>
                          </div>
                          <div className="flex items-center gap-1 shrink-0">
                            <button
                              type="button"
                              onClick={() => setEnvOverride(flag.key, null)}
                              className={`px-2 py-0.5 rounded text-[11px] font-mono border cursor-pointer transition ${
                                !isOverridden
                                  ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]"
                                  : "bg-[#0C0C10] border-white/[0.12] text-[#71717A] hover:text-[#F4F4F6]"
                              }`}
                            >
                              Default
                            </button>
                            {flag.options.map((opt) => {
                              const active = isOverridden && current === opt.value;
                              return (
                                <button
                                  key={opt.value}
                                  type="button"
                                  onClick={() => setEnvOverride(flag.key, opt.value)}
                                  className={`px-2 py-0.5 rounded text-[11px] font-mono border cursor-pointer transition ${
                                    active
                                      ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)] font-semibold"
                                      : "bg-[#0C0C10] border-white/[0.12] text-[#A1A1AA] hover:border-[var(--accent-border)] hover:text-[#F4F4F6]"
                                  }`}
                                >
                                  {opt.label}
                                </button>
                              );
                            })}
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        </SectionCard>
      )}

      {show("extraEnv", "Custom LARP_* Environment Overrides", "env variable bulk paste") && (
        <SectionCard
          title="Custom LARP_* Environment Overrides"
          description="Applied last at launch — overrides any matching launcher or settings.ini value. Supports single edits or bulk KEY=VALUE paste."
          scope="rig"
          badge={`${Object.keys(s.extraEnv ?? {}).length} Active`}
          collapsible
          defaultCollapsed={Object.keys(s.extraEnv ?? {}).length === 0}
        >
          <div className="p-4 space-y-3">
            <div className="flex gap-2">
              <input
                placeholder="LARP_... (or paste KEY=VALUE lines)"
                value={envKey}
                onChange={(e) => setEnvKey(e.target.value)}
                onPaste={(e) => {
                  const text = e.clipboardData.getData("text");
                  if (text.includes("=") && (text.includes("\n") || text.includes("\r"))) {
                    e.preventDefault();
                    applyBulkText(text);
                  }
                }}
                className="flex-1 px-3 py-1.5 rounded-lg bg-[#0C0C10] border border-white/[0.12] text-[12px] font-mono"
              />
              <input
                placeholder="Value"
                value={envVal}
                onChange={(e) => setEnvVal(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && envKey.trim()) {
                    setEnvOverride(envKey.trim(), envVal.trim());
                    setEnvKey("");
                    setEnvVal("");
                  }
                }}
                className="w-40 px-3 py-1.5 rounded-lg bg-[#0C0C10] border border-white/[0.12] text-[12px] font-mono"
              />
              <button
                type="button"
                onClick={() => {
                  if (!envKey.trim()) return;
                  if (envKey.includes("=")) {
                    applyBulkText(envKey);
                    setEnvKey("");
                    setEnvVal("");
                    return;
                  }
                  setEnvOverride(envKey.trim(), envVal.trim());
                  setEnvKey("");
                  setEnvVal("");
                }}
                className="px-3.5 py-1.5 rounded-lg bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)] hover:bg-[var(--accent-soft)] text-[12px] font-medium flex items-center gap-1 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" /> Add
              </button>
            </div>

            <div className="space-y-1.5">
              <textarea
                rows={3}
                placeholder={"Bulk paste KEY=VALUE lines (one per line):\nLARP_BIND_PLAN=check\nLARP_REMAKE_WORDS=check\nLARP_DEFER=1"}
                value={bulkText}
                onChange={(e) => setBulkText(e.target.value)}
                className="w-full px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/[0.12] text-[11.5px] font-mono text-[#F4F4F6] placeholder:text-[#71717A]/70 focus:border-[var(--accent)] focus:outline-none resize-y"
              />
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={!bulkText.trim()}
                    onClick={() => applyBulkText(bulkText)}
                    className="px-3 py-1 rounded-lg bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)] hover:bg-[var(--accent-soft)] disabled:opacity-40 text-[11.5px] font-medium flex items-center gap-1.5 cursor-pointer"
                  >
                    <ClipboardPaste className="w-3.5 h-3.5" /> Apply Pasted Flags
                  </button>
                  {bulkNote && <span className="text-[11px] text-[var(--accent)] font-mono">{bulkNote}</span>}
                </div>
                {allEnvEntries.length > 0 && (
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => {
                        const block = Object.entries(s.extraEnv ?? {})
                          .map(([k, v]) => `${k}=${v}`)
                          .join("\n");
                        navigator.clipboard?.writeText(block);
                        setCopiedEnv(true);
                        window.setTimeout(() => setCopiedEnv(false), 1800);
                      }}
                      className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-white/15 text-[#A1A1AA] hover:text-[#F4F4F6] text-[11px] flex items-center gap-1 cursor-pointer"
                    >
                      <Copy className="w-3 h-3" /> {copiedEnv ? "Copied" : "Copy Active"}
                    </button>
                    <button
                      type="button"
                      onClick={() => updateSettings({ extraEnv: { ...(base.extraEnv ?? {}) }, disabledExtraEnv: {} })}
                      className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-rose-400/25 text-rose-300/80 hover:text-rose-200 hover:border-rose-400/45 text-[11px] flex items-center gap-1 cursor-pointer"
                    >
                      <RotateCcw className="w-3 h-3" /> Reset to Default
                    </button>
                  </div>
                )}
              </div>
            </div>

            {allEnvEntries.length > 0 && (
              <div className="space-y-1 pt-1">
                {allEnvEntries.map(({ key: k, value: v, enabled }) => (
                  <div
                    key={k}
                    className={`flex items-center justify-between gap-2 px-3 py-1.5 rounded-lg border text-[11.5px] font-mono transition ${
                      enabled
                        ? "bg-[#0C0C10] border-[var(--accent-border)]"
                        : "bg-[#0C0C10]/60 border-white/[0.08] opacity-65"
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0 flex-1">
                      <button
                        type="button"
                        role="switch"
                        aria-checked={enabled}
                        title={enabled ? `Disable ${k} without deleting` : `Re-enable ${k}`}
                        onClick={() => toggleEnvEnabled(k, v, enabled)}
                        className={`relative inline-flex h-4 w-7 shrink-0 items-center rounded-full border transition cursor-pointer ${
                          enabled
                            ? "bg-[var(--accent-soft)] border-[var(--accent-border)]"
                            : "bg-[#16161C] border-white/15"
                        }`}
                      >
                        <span
                          className={`inline-block h-2.5 w-2.5 rounded-full transition-transform ${
                            enabled ? "translate-x-3.5 bg-[var(--accent-hi)]" : "translate-x-0.5 bg-[#71717A]"
                          }`}
                        />
                      </button>
                      <span className={`truncate ${enabled ? "text-[var(--accent-hi)]" : "text-[#71717A] line-through"}`}>
                        {k}
                      </span>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className="text-[#71717A]">=</span>
                      <input
                        value={v}
                        onChange={(e) => setEnvValueKeepState(k, e.target.value, enabled)}
                        className="w-36 px-2 py-0.5 rounded bg-[#131318] border border-white/15 text-[#F4F4F6] text-[11.5px] font-mono focus:border-[var(--accent)] focus:outline-none"
                      />
                      <button
                        type="button"
                        onClick={() => setEnvOverride(k, null)}
                        title={`Delete ${k}`}
                        className="text-[#71717A] hover:text-rose-300 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </SectionCard>
      )}
    </div>
  );
}
