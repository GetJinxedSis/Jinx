import { useState } from "react";
import { AlertTriangle, ClipboardPaste, Copy, Plus, RotateCcw, Trash2 } from "lucide-react";
import { RuntimeSettings } from "../types";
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
  { value: "off", label: "Off (Default)" },
  { value: "auto", label: "Auto (Crisp)" },
  { value: "crisp", label: "Crisp" },
  { value: "max", label: "Max" },
  { value: "raw", label: "Raw" },
  { value: "rr", label: "RR Tuned" },
];

const RT_EXP_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off (Default)" },
  { value: "default", label: "Auto (>8GB)" },
  { value: "on", label: "Force On" },
];

const RT_PROBES_OPTS: ChoiceOption[] = [
  { value: "8", label: "8" },
  { value: "16", label: "16" },
  { value: "32", label: "32 (Default)" },
];

const RR_BLEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Game Denoiser / Default)" },
  { value: "off", label: "Off (Game Denoiser)" },
  { value: "0.5", label: "Half Cap (0.5)" },
  { value: "0", label: "Bypass (Raw 1-Frame)" },
];

const WEATHER_MODE_OPTS: ChoiceOption[] = [
  { value: "fix", label: "Fix (Default)", tooltip: "Community seasonal weather-transition fix (LARP_WEATHER=fix)" },
  { value: "varied", label: "Varied (Beer 0.13)", tooltip: "Dynamic varied weather cycles independent of story chapter (LARP_WEATHER=varied)" },
  { value: "off", label: "Off (Stock)", tooltip: "Uses the game's unmodified chapter-locked weather (LARP_WEATHER=off)" },
];

const WEATHER_VARIANCE_OPTS: ChoiceOption[] = [
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High (Default)" },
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
  { value: "game", label: "Game Controlled" },
  { value: "off", label: "Off" },
  { value: "white", label: "White" },
  { value: "blue", label: "PlayStation Blue" },
  { value: "amber", label: "Warm Amber" },
];

const AUDIO_BUF_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Title Asked)", tooltip: "Leaves shared-mode WASAPI buffer size untouched (LARP_AUDIO_DEVICE_MS unset)" },
  { value: "low", label: "40 ms" },
  { value: "medium", label: "80 ms" },
  { value: "high", label: "120 ms" },
];

const COMPILE_THREADS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Auto RAM-Safe)" },
  { value: "low", label: "Low (25%)" },
  { value: "medium", label: "Medium (50%)" },
  { value: "6", label: "6 Threads" },
  { value: "8", label: "8 Threads" },
  { value: "high", label: "High (75%)" },
  { value: "max", label: "Max (All)" },
];

const CPU_CORES_OPTS: ChoiceOption[] = [
  { value: "fast", label: "Fast (Auto Hybrid)", tooltip: "Auto-selects free on 2-tier Intel hybrid CPUs (P+E cores) and fast P-core placement elsewhere" },
  { value: "tiers", label: "Tiers (Explicit P/E)", tooltip: "Explicit 2-tier P-core / E-core affinity scheduling (LARP_CORES=tiers)" },
  { value: "free", label: "Free (OS)" },
  { value: "title", label: "Title" },
];

const FP_FOV_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default (Game)" },
  { value: "70", label: "70?" },
  { value: "80", label: "80?" },
  { value: "90", label: "90?" },
  { value: "100", label: "100?" },
  { value: "110", label: "110?" },
  { value: "120", label: "120?" },
];

const DS_PS5_FEEL_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Sony VID)", tooltip: "Activates PS5 haptics/triggers only for Sony VID 0x054C pads ? preserves Xbox controller rumble" },
  { value: "on", label: "Force On" },
  { value: "off", label: "Off" },
];

const PIPE_WAIT_OPTS: ChoiceOption[] = [
  { value: "full", label: "Full (Default)" },
  { value: "8", label: "8 ms" },
  { value: "16", label: "16 ms" },
  { value: "32", label: "32 ms" },
];

const VRAM_LIMIT_OPTS: ChoiceOption[] = [
  { value: "menu", label: "Default (Auto Budget)", tooltip: "Uses Jinx's automatic VRAM budget for your GPU" },
  { value: "off", label: "Off (Unlimited)" },
  { value: "90", label: "90%" },
  { value: "85", label: "85%" },
  { value: "80", label: "80%" },
  { value: "75", label: "75%" },
  { value: "70", label: "70%" },
  { value: "60", label: "60%" },
  { value: "50", label: "50%" },
];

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
        description="Core hardware profile passed to Jinx (--console) and ray-tracing shader overrides. Saved inside presets."
        scope="preset"
        badge="Console & RT"
        layout="grid"
      >
        {show("consoleTarget", "Console Target", "series-x series-s xbox profile") && (
          <SettingRow
            label="Console Target (--console)"
            description="Selects the console asset/streaming tier independently of your preset name."
            isModified={diff("consoleTarget")}
            defaultLabel={base.consoleTarget}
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

        {show("rtUltra", "RT Ultra Mode", "ray tracing crisp max raw rr") && (
          <SettingRow
            label="RT Ultra Mode"
            description="Overrides BVH & ray-traced reflection/GI quality (heavy above Off)."
            isModified={diff("rtUltra")}
            defaultLabel={base.rtUltra}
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
            isModified={diff("rtExperimental")}
            defaultLabel={base.rtExperimental}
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

        {show("rtProbes", "RT Q3 Probes", "global illumination probes") && (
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

        {show("rrRtBlend", "RR RT Temporal Blend", "ray reconstruction denoiser") && (
          <SettingRow
            label="RR RT Temporal Blend"
            description="Controls temporal RT blending when DLSS Ray Reconstruction is active."
            isModified={diff("rrRtBlend")}
            defaultLabel={base.rrRtBlend}
            onReset={() => updateSettings({ rrRtBlend: base.rrRtBlend })}
          >
            <ChoicePills
              value={s.rrRtBlend}
              defaultValue={base.rrRtBlend}
              options={RR_BLEND_OPTS}
              forceSelect
              onChange={(v) => updateSettings({ rrRtBlend: v })}
            />
          </SettingRow>
        )}
      </SectionCard>

      <SectionCard
        title="World Detail & Shader Visuals"
        description="Draw distance, texture filtering, shader accuracy fixes, and post-processing toggles."
        scope="preset"
        badge="Visuals"
        layout="grid"
      >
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

        {show("aniso16", "16x Anisotropic Filtering", "textures road sharp") && (
          <ToggleSettingRow
            label="16× Anisotropic Filtering"
            description="Crisp roads and ground textures at oblique angles."
            checked={s.aniso16}
            defaultValue={base.aniso16}
            onChange={(v) => updateSettings({ aniso16: v })}
          />
        )}

        {show("hairShadows", "Hair Tile Shadows", "shader fix") && (
          <ToggleSettingRow
            label="Hair Tile Shadows"
            description="D3D12 hair-shadow shader translation accuracy fix."
            checked={s.hairShadows}
            defaultValue={base.hairShadows}
            onChange={(v) => updateSettings({ hairShadows: v })}
          />
        )}

        {show("waterDisturberOrder", "Water Disturber Ordering", "foam ripple LARP_WATER_DISTURBER_ORDER") && (
          <ToggleSettingRow
            label="Water Disturber Ordering"
            description="Fixes per-frame water foam/ripple disturber rotation order on build 1.0.2.1 (LARP_WATER_DISTURBER_ORDER)."
            checked={s.waterDisturberOrder}
            defaultValue={base.waterDisturberOrder}
            onChange={(v) => updateSettings({ waterDisturberOrder: v })}
          />
        )}

        {show("uiHalf", "Half-Size UI Targets", "interface memory LARP_UI_HALF") && (
          <SettingRow
            label="Half-Size UI Targets (LARP_UI_HALF)"
            description="Allows half-size host copies of 1080p shared interface targets to trim memory."
            isModified={diff("uiHalf")}
            defaultLabel={base.uiHalf}
            onReset={() => updateSettings({ uiHalf: base.uiHalf })}
          >
            <ChoicePills
              value={s.uiHalf}
              defaultValue={base.uiHalf}
              options={[
                { value: "default", label: "Default" },
                { value: "off", label: "Off" },
                { value: "on", label: "On" },
              ]}
              onChange={(v) => updateSettings({ uiHalf: v })}
            />
          </SettingRow>
        )}

        {show("weatherMode", "Weather Mode", "weather fix varied beer atmosphere clouds") && (
          <SettingRow
            label="Weather System (LARP_WEATHER)"
            description="Choose seasonal transition fixes, Beer 0.13 varied dynamic weather, or stock chapter-locked weather."
            isModified={diff("weatherMode") || diff("weatherFix")}
            defaultLabel={base.weatherMode}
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

        {(s.weatherMode === "varied") && show("weatherVariance", "Weather Variance", "storms rain frequency") && (
          <SettingRow
            label="Varied Weather Variance (LARP_WEATHER_VARIANCE)"
            description="Controls how often varied weather shifts between fair spells, rain, and storms."
            isModified={diff("weatherVariance")}
            defaultLabel={base.weatherVariance}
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
            isModified={diff("movies")}
            defaultLabel={base.movies}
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
            isModified={diff("firstPersonFov")}
            defaultLabel={base.firstPersonFov}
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
              className="w-[240px] px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[12px] font-mono text-[#F5F1EB] focus:border-[#E4B86A] focus:outline-none"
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
            isModified={diff("prompts")}
            defaultLabel={base.prompts}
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
            description="Automatically switches live button prompts and input priority between KB+M, Xbox, PlayStation, and Steam controllers."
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
            isModified={diff("dsTriggerStrength")}
            defaultLabel={base.dsTriggerStrength}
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
            defaultLabel={base.dsTriggerRumble}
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
            isModified={diff("dsLightbar")}
            defaultLabel={base.dsLightbar}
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
            isModified={diff("dsPs5Feel")}
            defaultLabel={base.dsPs5Feel}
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
        description="WASAPI buffer sizing, thread priority, and DSP reverb."
        scope="rig"
        badge="WASAPI"
        layout="grid"
      >
        {show("audioBuffer", "WASAPI Audio Buffer", "crackle latency 40 80 120") && (
          <SettingRow
            label="WASAPI Audio Buffer"
            description="Raise to 80–120 ms if audio crackles during shader compile."
            isModified={diff("audioBuffer")}
            defaultLabel={base.audioBuffer}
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
      </SectionCard>
    </div>
  );
}


interface AdvancedFlagSpec {
  key: string;
  desc: string;
  defaultLabel: string;
  options: { value: string; label: string }[];
}

interface AdvancedFlagGroup {
  title: string;
  subtitle: string;
  flags: AdvancedFlagSpec[];
}

const ADVANCED_FLAG_GROUPS: AdvancedFlagGroup[] = [
  {
    title: "CPU Layer & Title Remake",
    subtitle: "Default ON — click 0 to disable or check for parity",
    flags: [
      { key: "LARP_RECOMP_TUPDATE_OPT", desc: "Recomp tupdate prefetch optimization", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE", desc: "Master switch for native Rust render-layer remake", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_FILL", desc: "Native descriptor table fill replacement", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_BIND", desc: "Native buffer bind & shape cache", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_DIRECT", desc: "Direct GPU command-list state bridge", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_ADDRESS", desc: "Fast address-only buffer recording", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_MATERIAL", desc: "Native material binding path", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_REMAKE_WORDS", desc: "Gather table words directly during fill", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "GPU Bind & Descriptor Fast Paths",
    subtitle: "Default ON — recording & descriptor optimizations",
    flags: [
      { key: "LARP_BIND_PLAN", desc: "Precomputed per-PSO stage bind steps", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_HOST_DEDUPE", desc: "OMSetRenderTargets host deduplication", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_VIEWS", desc: "Fast plain-view descriptor classification", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_PLACED", desc: "Plain-view path for placed textures/buffers", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLAIN_TARGETS", desc: "Skip redundant target tracking on plain reads/writes", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "reads", label: "reads" }, { value: "writes", label: "writes" }, { value: "0", label: "0" }] },
      { key: "LARP_PORT_FILL", desc: "Ported fill words without per-list walk", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_ONCE_WIDE", desc: "Wider once-view cache for descriptor slots", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_BUFFER_SEQ_ISOLATE", desc: "Keep buffer find caches valid across texture changes", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_TABLE_NATIVE", desc: "Per-frame native view word buffers (~54 MB VRAM)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "v0.8.1 Engine, RT & CPU Hot Paths",
    subtitle: "Default ON ? NVAPI RT VRAM savings, AVX2 occlusion, Intel SSE4a & descriptor/heap speedups",
    flags: [
      { key: "LARP_RT_NVAPI_NATIVE", desc: "Native NVAPI op98 RT triangle-vertex fetch (NVIDIA)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RT_NVAPI_ELIDE_COPIES", desc: "Elide BLAS positions pool copies under NVAPI op98 (-42% RT VRAM)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RECOMP_OCCLUSION", desc: "AVX2+FMA / AVX-512 CPreScanGraph software occlusion", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_PATCH_INSERTQ", desc: "Patch faulting console SSE4a insertq with SSE2 thunk on Intel CPUs", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_TEXHEAP_FAST_SEARCH", desc: "Narrow D3D12MA TLSF worst-case free-list search on fragmented pools", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_MIPS_READ_POOL", desc: "Pool mip streaming read buffers outside the handles lock", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CONST_RAW_SRV_CACHE", desc: "Per-list deduplication cache for constant raw SRV descriptors", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DESC_BATCH_32", desc: "Batched 32-slot seqlock descriptor record reads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_PLACED_WORDS_FAST", desc: "Single-hash zero-clone placed descriptor word resolution", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_COMMIT_GIVE_BACK", desc: "Emergency synchronous VRAM reclaim + single retry on E_OUTOFMEMORY", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_D16_BIAS", desc: "Scale 16-bit depth bias (D16_S8 -> D24) to fix headlight shadow ripples", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WATER_DISTURBER_ORDER", desc: "Per-frame water disturber foam/ripple ordering fix (#217)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CUBE_ARRAYS", desc: "Cube-array sampling fix for distant lamps past ~80 m (#248)", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RT_DROP_UNBUILT", desc: "Drop RT dispatches naming an unbuilt TLAS (auto ON on AMD/Intel, OFF on NVIDIA)", defaultLabel: "Auto", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_HOST_BOUNDED_REAP", desc: "Bounded background COM completion reaper off submit/present threads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WAVEC_OPT", desc: "Wave C Bucket D shader IR optimizer passes (ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_FAST_FP", desc: "Fast-math float flags in shader codegen (full on NVIDIA, off on AMD)", defaultLabel: "Auto (NV full)", options: [{ value: "full", label: "full" }, { value: "safe", label: "safe" }, { value: "off", label: "off" }] },
      { key: "LARP_FLM3_FAST", desc: "Depth-3 finite-taint legacy-mul pruning in shaders (ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_WAVE_FAST_SKIP", desc: "Dynamic waveAnyTrue fast-skip branches in shaders (ON on NVIDIA, OFF on AMD)", defaultLabel: "Auto (NV ON)", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_F1_FAST_SCAN", desc: "Fast shader constant/resource pre-scan", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_RR_RAW_TITLE", desc: "Beer RR title hook mode when LARP_RR_RAW is armed/on", defaultLabel: "beer", options: [{ value: "beer", label: "beer" }, { value: "hooks", label: "hooks" }, { value: "full", label: "full" }] },
    ],
  },
  {
    title: "Audio DSP & Subrender Scheduler",
    subtitle: "Default ON — async SIMD audio & wake optimizations",
    flags: [
      { key: "LARP_DSP_AHEAD", desc: "Async convolution reverb helper thread", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_CONV_SIMD", desc: "8-wide SIMD audio convolution", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_AUDIO_HELPER", desc: "Run audio helper threads as Pro Audio MMCSS", defaultLabel: "fast", options: [{ value: "fast", label: "fast" }, { value: "0", label: "off" }] },
      { key: "LARP_DSP_SILENCE_SKIP", desc: "Skip silent convolution reverb partitions", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_AUDIO_MIXER_DEMOTE", desc: "Keep audio mixer priority below render threads", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SUBRENDER_UNLOCK_WAKE", desc: "Fire subrender worker wakes after mutex unlock", defaultLabel: "ON", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Parallel Deferred Recording (Opt-In)",
    subtitle: "Default OFF — experimental worker count & core placement tuning",
    flags: [
      { key: "LARP_DEFER", desc: "Record command lists as notes & translate in parallel", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_DEFER_WORKERS", desc: "Deferred translator worker thread count", defaultLabel: "Auto (4)", options: [{ value: "2", label: "2" }, { value: "3", label: "3" }, { value: "4", label: "4" }, { value: "6", label: "6" }] },
      { key: "LARP_XLATE_PLACE", desc: "Hybrid CPU placement for defer translators", defaultLabel: "OFF", options: [{ value: "slow-first", label: "slow-first" }, { value: "0", label: "off" }] },
      { key: "LARP_REPLAY", desc: "Replay lock mode for deferred command lists", defaultLabel: "default", options: [{ value: "lean", label: "lean" }] },
      { key: "LARP_NOTE_WORDS", desc: "Record gathered table words into deferred notes", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_EXEC_HELP", desc: "Submit thread helps translate queued lists while waiting", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_EXEC_ORDER", desc: "Prioritize executing lists to front of translator queue", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
  {
    title: "Experimental Native Flat & LPT (Opt-In)",
    subtitle: "Default OFF — experimental A/B flags",
    flags: [
      { key: "LARP_FLAT_NATIVE", desc: "Bind flat descriptor tables from native words", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "check", label: "check" }, { value: "0", label: "0" }] },
      { key: "LARP_FLAT_MEMO", desc: "Memoize repeated flat table copies per list", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_SUBRENDER_LPT", desc: "Alternative subrender LPT scheduler", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_LPT_HEAD_FIRST", desc: "Pop oldest queued subrender task first", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
      { key: "LARP_LPT_EARLY_WAKE", desc: "Wake subrender workers on batch first task", defaultLabel: "OFF", options: [{ value: "1", label: "1" }, { value: "0", label: "0" }] },
    ],
  },
];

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
        description="Pipeline worker concurrency, hybrid CPU core placement, and GPU crash telemetry."
        scope="rig"
        badge="Engine Tuning"
        layout="grid"
      >
        {show("compileThreads", "Shader Compile Threads", "preload threads workers") && (
          <SettingRow
            label="Shader Compile Threads"
            description="Worker threads building D3D12 pipelines (Auto is RAM-safe)."
            isModified={diff("compileThreads")}
            defaultLabel={base.compileThreads}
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
            isModified={diff("cpuCores")}
            defaultLabel={base.cpuCores}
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
            isModified={diff("pipelineWait")}
            defaultLabel={base.pipelineWait}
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
        description="6 GB GPUs must keep the auto stream floor ≥ 2,576 MB to avoid blurry textures."
        scope="rig"
        badge="Floor ≥ 2,576 MB"
      >
        {show("vramLimit", "VRAM Cap", "card budget percent") && (
          <SettingRow
            label="VRAM Cap (%)"
            description="Holds kept textures and pools under a % of GPU VRAM."
            f10Live
            isModified={diff("vramLimit")}
            defaultLabel={base.vramLimit}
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
                className="w-[140px] px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[12.5px] font-mono text-[#F5F1EB] text-right focus:border-[#E4B86A] focus:outline-none"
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
              className="w-[140px] px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[12.5px] font-mono text-[#F5F1EB] text-right focus:border-[#E4B86A] focus:outline-none"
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
            <div className="flex items-center justify-between gap-2 pb-1">
              <span className="text-[11px] text-[#8E8579]">
                Default-ON flags run automatically even with no overrides set.
              </span>
              <button
                type="button"
                disabled={advOverrideCount === 0}
                onClick={resetAdvancedFlagsToDefaults}
                className="px-2.5 py-1 rounded-lg bg-[#0E0D0B] border border-[#E4B86A]/35 text-[#F3D59B] hover:bg-[#E4B86A]/15 disabled:opacity-35 text-[11px] font-medium flex items-center gap-1.5 cursor-pointer"
              >
                <RotateCcw className="w-3 h-3" /> Reset Flags to Defaults
              </button>
            </div>
            {ADVANCED_FLAG_GROUPS.map((group) => (
              <div key={group.title} className="space-y-2">
                <div className="flex items-baseline justify-between border-b border-[#F5E8D0]/10 pb-1">
                  <span className="text-[12px] font-semibold tracking-wide text-[#F3D59B]">{group.title}</span>
                  <span className="text-[10.5px] text-[#8E8579]">{group.subtitle}</span>
                </div>
                <div className="grid grid-cols-1 @3xl:grid-cols-2 gap-1.5">
                  {group.flags.map((flag) => {
                    const current = (s.extraEnv ?? {})[flag.key];
                    const isOverridden = current !== undefined;
                    return (
                      <div
                        key={flag.key}
                        className={`flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 rounded-lg border text-[11.5px] ${
                          isOverridden
                            ? "bg-[#E4B86A]/8 border-[#E4B86A]/35"
                            : "bg-[#0E0D0B] border-[#F5E8D0]/10"
                        }`}
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-[#F5F1EB]">{flag.key}</span>
                            <span className="text-[10px] px-1.5 py-0.5 rounded bg-[#F5E8D0]/8 text-[#A69C8E] font-mono">
                              Default: {flag.defaultLabel}
                            </span>
                          </div>
                          <div className="text-[10.5px] text-[#8E8579] truncate">{flag.desc}</div>
                        </div>
                        <div className="flex items-center gap-1 shrink-0">
                          <button
                            type="button"
                            onClick={() => setEnvOverride(flag.key, null)}
                            className={`px-2 py-0.5 rounded text-[11px] font-mono border cursor-pointer transition ${
                              !isOverridden
                                ? "bg-[#E4B86A]/20 border-[#E4B86A]/50 text-[#F3D59B]"
                                : "bg-[#0E0D0B] border-[#F5E8D0]/12 text-[#8E8579] hover:text-[#F5F1EB]"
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
                                    ? "bg-[#E4B86A]/25 border-[#E4B86A]/65 text-[#F3D59B] font-semibold"
                                    : "bg-[#0E0D0B] border-[#F5E8D0]/12 text-[#B8AEA0] hover:border-[#E4B86A]/35 hover:text-[#F5F1EB]"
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
            ))}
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
                className="flex-1 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono"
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
                className="w-40 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono"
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
                className="px-3.5 py-1.5 rounded-lg bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12px] font-medium flex items-center gap-1 cursor-pointer"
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
                className="w-full px-3 py-2 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[11.5px] font-mono text-[#F5F1EB] placeholder:text-[#8E8579]/70 focus:border-[#E4B86A] focus:outline-none resize-y"
              />
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={!bulkText.trim()}
                    onClick={() => applyBulkText(bulkText)}
                    className="px-3 py-1 rounded-lg bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 disabled:opacity-40 text-[11.5px] font-medium flex items-center gap-1.5 cursor-pointer"
                  >
                    <ClipboardPaste className="w-3.5 h-3.5" /> Apply Pasted Flags
                  </button>
                  {bulkNote && <span className="text-[11px] text-[#E4B86A] font-mono">{bulkNote}</span>}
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
                      className="px-2.5 py-1 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[#B8AEA0] hover:text-[#F5F1EB] text-[11px] flex items-center gap-1 cursor-pointer"
                    >
                      <Copy className="w-3 h-3" /> {copiedEnv ? "Copied" : "Copy Active"}
                    </button>
                    <button
                      type="button"
                      onClick={() => updateSettings({ extraEnv: { ...(base.extraEnv ?? {}) }, disabledExtraEnv: {} })}
                      className="px-2.5 py-1 rounded-lg bg-[#0E0D0B] border border-rose-400/25 text-rose-300/80 hover:text-rose-200 hover:border-rose-400/45 text-[11px] flex items-center gap-1 cursor-pointer"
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
                        ? "bg-[#0E0D0B] border-[#E4B86A]/25"
                        : "bg-[#0E0D0B]/60 border-[#F5E8D0]/8 opacity-65"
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
                            ? "bg-[#E4B86A]/35 border-[#E4B86A]/65"
                            : "bg-[#1B1916] border-[#F5E8D0]/15"
                        }`}
                      >
                        <span
                          className={`inline-block h-2.5 w-2.5 rounded-full transition-transform ${
                            enabled ? "translate-x-3.5 bg-[#F3D59B]" : "translate-x-0.5 bg-[#8E8579]"
                          }`}
                        />
                      </button>
                      <span className={`truncate ${enabled ? "text-[#F3D59B]" : "text-[#8E8579] line-through"}`}>
                        {k}
                      </span>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className="text-[#8E8579]">=</span>
                      <input
                        value={v}
                        onChange={(e) => setEnvValueKeepState(k, e.target.value, enabled)}
                        className="w-36 px-2 py-0.5 rounded bg-[#161411] border border-[#F5E8D0]/15 text-[#F5F1EB] text-[11.5px] font-mono focus:border-[#E4B86A] focus:outline-none"
                      />
                      <button
                        type="button"
                        onClick={() => setEnvOverride(k, null)}
                        title={`Delete ${k}`}
                        className="text-[#8E8579] hover:text-rose-300 cursor-pointer"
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
