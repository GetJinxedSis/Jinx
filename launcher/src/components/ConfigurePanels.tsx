import { AlertTriangle, Plus, Trash2 } from "lucide-react";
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

const RR_BLEND_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto (Game Denoiser)" },
  { value: "off", label: "Off (Game Denoiser)" },
  { value: "0.5", label: "Half Cap (0.5)" },
  { value: "0", label: "Bypass (Raw 1-Frame)" },
];

const PROMPTS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto" },
  { value: "xbox", label: "Xbox" },
  { value: "playstation", label: "PS5" },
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
  { value: "default", label: "Default" },
  { value: "low", label: "40 ms" },
  { value: "medium", label: "80 ms" },
  { value: "high", label: "120 ms" },
];

const COMPILE_THREADS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (RAM-Safe)" },
  { value: "low", label: "Low (25%)" },
  { value: "medium", label: "Medium (50%)" },
  { value: "6", label: "6 Threads" },
  { value: "8", label: "8 Threads" },
  { value: "high", label: "High (75%)" },
  { value: "max", label: "Max (All)" },
];

const CPU_CORES_OPTS: ChoiceOption[] = [
  { value: "fast", label: "Fast (Hybrid)" },
  { value: "free", label: "Free (OS)" },
  { value: "title", label: "Title" },
];

const PIPE_WAIT_OPTS: ChoiceOption[] = [
  { value: "full", label: "Full" },
  { value: "8", label: "8 ms" },
  { value: "16", label: "16 ms" },
  { value: "32", label: "32 ms" },
];

const VRAM_LIMIT_OPTS: ChoiceOption[] = [
  { value: "menu", label: "In-Game Menu" },
  { value: "off", label: "Off" },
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

        {show("weatherFix", "Weather Fix", "atmosphere rain clouds") && (
          <ToggleSettingRow
            label="Weather & Atmosphere Fix"
            description="Volumetric weather and rain shader translation fixes."
            checked={s.weatherFix}
            defaultValue={base.weatherFix}
            onChange={(v) => updateSettings({ weatherFix: v })}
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
            description="Disable to remove darkened screen borders in SDR and HDR."
            checked={s.darkEdges}
            defaultValue={base.darkEdges}
            onChange={(v) => updateSettings({ darkEdges: v })}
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
      </SectionCard>

      <SectionCard
        title="Owned Add-Ons & DLC (LARP_OWNED)"
        description="Opt-in store entitlements — only activates content already in your game files."
        scope="rig"
        badge="Opt-In DLC"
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
      </SectionCard>

      <SectionCard
        title="Audio Engine"
        description="WASAPI buffer sizing, thread priority, and DSP reverb."
        scope="rig"
        badge="WASAPI"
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

  return (
    <div className="space-y-5">
      <SectionCard
        title="Shader Compilation, CPU & Diagnostics"
        description="Pipeline worker concurrency, hybrid CPU core placement, and GPU crash telemetry."
        scope="rig"
        badge="Engine Tuning"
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

      {show("extraEnv", "Custom LARP_* Environment Overrides", "env variable") && (
        <SectionCard
          title="Custom LARP_* Environment Overrides"
          description="Applied last at launch — overrides any matching launcher or settings.ini value."
          scope="rig"
          badge={`${Object.keys(s.extraEnv ?? {}).length} Active`}
          collapsible
          defaultCollapsed={Object.keys(s.extraEnv ?? {}).length === 0}
        >
          <div className="p-4 space-y-2.5">
            <div className="flex gap-2">
              <input
                placeholder="LARP_..."
                value={envKey}
                onChange={(e) => setEnvKey(e.target.value)}
                className="flex-1 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono"
              />
              <input
                placeholder="Value"
                value={envVal}
                onChange={(e) => setEnvVal(e.target.value)}
                className="w-40 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono"
              />
              <button
                type="button"
                onClick={() => {
                  if (!envKey.trim()) return;
                  updateSettings({
                    extraEnv: { ...s.extraEnv, [envKey.trim()]: envVal.trim() },
                  });
                  setEnvKey("");
                  setEnvVal("");
                }}
                className="px-3.5 py-1.5 rounded-lg bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12px] font-medium flex items-center gap-1 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" /> Add
              </button>
            </div>
            {Object.entries(s.extraEnv ?? {}).length > 0 && (
              <div className="space-y-1">
                {Object.entries(s.extraEnv).map(([k, v]) => (
                  <div
                    key={k}
                    className="flex items-center justify-between px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#E4B86A]/20 text-[11.5px] font-mono"
                  >
                    <div>
                      <span className="text-[#F3D59B]">{k}</span>
                      <span className="text-[#8E8579]"> = </span>
                      <span className="text-[#F5F1EB]">{v}</span>
                    </div>
                    <button
                      type="button"
                      onClick={() => {
                        const next = { ...s.extraEnv };
                        delete next[k];
                        updateSettings({ extraEnv: next });
                      }}
                      className="text-[#8E8579] hover:text-rose-300 cursor-pointer"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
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
