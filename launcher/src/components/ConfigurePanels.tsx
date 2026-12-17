import { AlertTriangle, Plus, Trash2 } from "lucide-react";
import { JinxConfig, RuntimeSettings } from "../types";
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

interface SharedProps {
  cfg: JinxConfig;
  search: string;
  modifiedOnly: boolean;
  updateSettings: (patch: Partial<RuntimeSettings>) => void;
}

const MOVIES_OPTS: ChoiceOption[] = [
  { value: "off", label: "Play All Movies", tooltip: "Plays all startup logos and Bink cutscenes normally" },
  { value: "intro", label: "Skip Intro Movie", tooltip: "Skips the opening intro video (LARP_SKIP_INTRO=1 — recommended)" },
  { value: "once", label: "Skip Bink Once", tooltip: "Skips the first Bink playback (LARP_SKIP_BINK=1)" },
  { value: "all", label: "Skip All Bink", tooltip: "Skips every Bink video file (LARP_SKIP_BINK=all)" },
];

const RT_ULTRA_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "Standard console ray tracing (recommended for 6–8 GB GPUs)" },
  { value: "auto", label: "Auto (Crisp)", tooltip: "Enhanced RT reflections & GI with balanced denoising" },
  { value: "crisp", label: "Crisp", tooltip: "Sharper ray-traced reflections with reduced blur" },
  { value: "max", label: "Max", tooltip: "Maximum RT fidelity (heavy GPU cost)" },
  { value: "raw", label: "Raw", tooltip: "Unfiltered RT output (for testing or Ray Reconstruction)" },
  { value: "rr", label: "RR Tuned", tooltip: "RT Ultra tuned specifically for DLSS Ray Reconstruction" },
];

const RT_EXP_OPTS: ChoiceOption[] = [
  { value: "off", label: "Off", tooltip: "Safe default — disables experimental Q2+/full-res Q3 passes" },
  { value: "default", label: "Auto (>8 GB NVIDIA)", tooltip: "Enables automatically on >8 GB NVIDIA cards, stays off on ≤8 GB" },
  { value: "on", label: "Force On", tooltip: "Forces experimental RT passes on" },
];

const RT_PROBES_OPTS: ChoiceOption[] = [
  { value: "8", label: "8 Probes", tooltip: "Fastest GI probe updates (lowest GPU overhead)" },
  { value: "16", label: "16 Probes", tooltip: "Lighter GI probe budget" },
  { value: "32", label: "32 Probes", tooltip: "Balanced default GI probe count" },
];

const PROMPTS_OPTS: ChoiceOption[] = [
  { value: "auto", label: "Auto-Detect", tooltip: "Matches whichever controller or keyboard is active" },
  { value: "xbox", label: "Xbox", tooltip: "Forces A / B / X / Y button icons" },
  { value: "playstation", label: "PlayStation", tooltip: "Forces Cross / Circle / Square / Triangle icons" },
  { value: "keys", label: "Keyboard & Mouse", tooltip: "Forces PC keyboard & mouse key icons" },
];

const DS_STRENGTH_OPTS: ChoiceOption[] = [
  { value: "strong", label: "Strong", tooltip: "Full PS5 adaptive trigger resistance" },
  { value: "medium", label: "Medium", tooltip: "Moderate trigger tension" },
  { value: "weak", label: "Weak", tooltip: "Light trigger tension" },
  { value: "off", label: "Off", tooltip: "Disables trigger resistance force" },
];

const DS_RUMBLE_OPTS: ChoiceOption[] = [
  { value: "vibration", label: "Vibration", tooltip: "Classic vibration feedback on triggers" },
  { value: "wall", label: "Resistance Wall", tooltip: "Crisp tactile trigger stop/wall sensation" },
];

const DS_LIGHTBAR_OPTS: ChoiceOption[] = [
  { value: "game", label: "Game Controlled", tooltip: "Reacts to in-game wanted level and events" },
  { value: "off", label: "Off", tooltip: "Turns DualSense LED off" },
  { value: "white", label: "White", tooltip: "Static white lightbar" },
  { value: "blue", label: "Blue", tooltip: "Static PlayStation blue lightbar" },
  { value: "amber", label: "Amber", tooltip: "Static warm amber gold lightbar" },
];

const AUDIO_BUF_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default", tooltip: "Standard WASAPI shared-mode buffer" },
  { value: "low", label: "Low (40 ms)", tooltip: "Lowest audio latency" },
  { value: "medium", label: "Medium (80 ms)", tooltip: "Balanced buffer" },
  { value: "high", label: "High (120 ms)", tooltip: "Prevents audio crackling under heavy CPU/shader load" },
];

const COMPILE_THREADS_OPTS: ChoiceOption[] = [
  { value: "default", label: "Auto (RAM-Safe)", tooltip: "Caps at 4 workers on ≤16 GB RAM, 6 on ≤24 GB, up to 24 on 32 GB+" },
  { value: "low", label: "Low (25%)", tooltip: "Uses 25% of logical CPU threads" },
  { value: "medium", label: "Medium (50%)", tooltip: "Uses 50% of logical CPU threads" },
  { value: "6", label: "6 Threads", tooltip: "Faster shader builds on 16 GB RAM (dynamic memory guard stays active)" },
  { value: "8", label: "8 Threads", tooltip: "Fast shader builds — ensure ≥24 GB Windows commit limit" },
  { value: "high", label: "High (75%)", tooltip: "75% of logical CPU threads" },
  { value: "max", label: "Max (All)", tooltip: "Uses all logical threads for fastest shader cache warmup" },
];

const CPU_CORES_OPTS: ChoiceOption[] = [
  { value: "fast", label: "Fast (Hybrid-Aware)", tooltip: "Keeps critical render threads on P-cores and background work off them" },
  { value: "free", label: "Free (OS Scheduler)", tooltip: "Lets Windows schedule all threads freely" },
  { value: "title", label: "Title Default", tooltip: "Uses the title's original thread layout" },
];

const PIPE_WAIT_OPTS: ChoiceOption[] = [
  { value: "full", label: "Full (Wait)", tooltip: "Waits for pipelines so objects never pop in missing (recommended)" },
  { value: "8", label: "8 ms", tooltip: "Skips draws if pipeline compile exceeds 8 ms in a frame" },
  { value: "16", label: "16 ms", tooltip: "16 ms per-frame shader wait cap" },
  { value: "32", label: "32 ms", tooltip: "32 ms per-frame shader wait cap" },
];

const VRAM_LIMIT_OPTS: ChoiceOption[] = [
  { value: "menu", label: "In-Game Menu", tooltip: "Follows settings.ini" },
  { value: "off", label: "Off", tooltip: "No artificial VRAM percentage ceiling" },
  { value: "90", label: "90%", tooltip: "Cap runtime pools at 90% of GPU VRAM" },
  { value: "85", label: "85%", tooltip: "Cap runtime pools at 85% of GPU VRAM" },
  { value: "80", label: "80%", tooltip: "Cap runtime pools at 80% of GPU VRAM" },
  { value: "75", label: "75%", tooltip: "Cap runtime pools at 75% of GPU VRAM" },
  { value: "70", label: "70%", tooltip: "Cap runtime pools at 70% of GPU VRAM" },
  { value: "60", label: "60%", tooltip: "Conservative 60% VRAM cap" },
  { value: "50", label: "50%", tooltip: "Strict 50% VRAM cap" },
];

export function StartupPanel({ cfg, search, modifiedOnly, updateSettings }: SharedProps) {
  const s = cfg.settings;
  const base = getProfileBaseline(cfg.activeProfile);
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Boot, Logos & Startup Movies"
        description="Skip legal screens, control Bink movie playback, and toggle runtime integrations."
        badge="Launch Flow"
      >
        {show("skipToIis", "Skip Boot Logos", "skipToIIS legal intro") && (
          <ToggleSettingRow
            label="Skip Boot Logos & Legal Screens (-skipToIIS)"
            description="Passes -skipToIIS to jump straight past startup logos to the interactive title screen."
            checked={s.skipToIis}
            defaultValue={base.skipToIis}
            onChange={(v) => updateSettings({ skipToIis: v })}
          />
        )}

        {show("movies", "Startup Movies", "bink skip intro video") && (
          <SettingRow
            label="Startup Movies & Bink Skip"
            description="Controls whether intro and Bink video cutscenes play or are bypassed at startup."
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
            label="In-Game Performance & Settings Overlay (F9 / F10)"
            description="Shows the live F9 frametime overlay and F10 in-game settings menu."
            checked={s.screenOverlay}
            defaultValue={base.screenOverlay}
            onChange={(v) => updateSettings({ screenOverlay: v })}
          />
        )}

        {show("vise", "VISE Integration", "mods loader") && (
          <ToggleSettingRow
            label="VISE Integration (LARP_VISE)"
            description="Enables VISE loader integration when present inside bin\\mods."
            checked={s.vise}
            defaultValue={base.vise}
            onChange={(v) => updateSettings({ vise: v })}
          />
        )}

        {show("firstPerson", "First-Person View", "f7 camera driving") && (
          <ToggleSettingRow
            label="Start in First-Person View (F7)"
            description="Starts on-foot and driving cameras in first-person mode (still toggleable live with F7 or F10)."
            f10Live
            checked={s.firstPerson}
            defaultValue={base.firstPerson}
            onChange={(v) => updateSettings({ firstPerson: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="Owned Add-Ons & DLC (LARP_OWNED)"
        description="Opt-in store entitlements — only activates content already present inside your game files."
        badge="Opt-In DLC"
      >
        {show("dlcUltimateEdition", "Ultimate Edition", "dlc 9PN4LLBR8RCH") && (
          <ToggleSettingRow
            label="Ultimate Edition Add-On"
            description="Activates Store Product ID 9PN4LLBR8RCH."
            checked={s.dlcUltimateEdition}
            defaultValue={base.dlcUltimateEdition}
            onChange={(v) => updateSettings({ dlcUltimateEdition: v })}
          />
        )}

        {show("dlcViceCityPack", "Vice City Pack", "dlc 9PLVSSH8849X") && (
          <ToggleSettingRow
            label="Vice City Pack"
            description="Activates Store Product ID 9PLVSSH8849X."
            checked={s.dlcViceCityPack}
            defaultValue={base.dlcViceCityPack}
            onChange={(v) => updateSettings({ dlcViceCityPack: v })}
          />
        )}

        {show("ownedAddons", "Additional Store Product IDs", "dlc custom owned") && (
          <SettingRow
            label="Additional Store Product IDs"
            description="Optional comma-separated Microsoft Store product IDs appended to LARP_OWNED."
            isModified={diff("ownedAddons")}
            defaultLabel="None"
            onReset={() => updateSettings({ ownedAddons: "" })}
          >
            <input
              type="text"
              placeholder="e.g. 9PN4LLBR8RCH, 9PLVSSH8849X"
              value={s.ownedAddons}
              onChange={(e) => updateSettings({ ownedAddons: e.target.value })}
              className="w-full max-w-lg px-3.5 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono text-[#F5F1EB]"
            />
          </SettingRow>
        )}
      </SectionCard>
    </div>
  );
}

export function VisualsPanel({ cfg, search, modifiedOnly, updateSettings }: SharedProps) {
  const s = cfg.settings;
  const base = getProfileBaseline(cfg.activeProfile);
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <SectionCard
      title="Ray Tracing & Runtime Visuals"
      description="Shader translation accuracy fixes, ray tracing overrides, post-process toggles, and draw distance."
      badge="RT & Shaders"
    >
      {show("rtUltra", "RT Ultra Mode", "ray tracing crisp max raw rr") && (
        <SettingRow
          label="RT Ultra Mode"
          description="Overrides BVH & ray-traced reflection/GI quality (LARP_RT_ULTRA). Heavy GPU cost above Off."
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
          description="Opt-in experimental Q2+ / full-res Q3 ray-query lighting passes (LARP_RT_EXPERIMENTAL)."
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
          label="RT Q3 Probes"
          description="Number of ray-traced GI probes updated per cycle (LARP_RT_Q3_PROBES)."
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

      {show("viewDistance", "View Distance", "lod object detail scale") && (
        <SliderSettingRow
          label="View Distance / Object Detail Scale"
          description="Scales world object LOD distance (LARP_LOD_SCALE_DEFAULT; 1.00× is the game's default)."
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
          description="Forces 16× AF for crisp roads and ground textures at oblique angles (virtually free on modern GPUs)."
          checked={s.aniso16}
          defaultValue={base.aniso16}
          onChange={(v) => updateSettings({ aniso16: v })}
        />
      )}

      {show("hairShadows", "Hair Tile Shadows", "shader fix") && (
        <ToggleSettingRow
          label="Hair Tile Shadows"
          description="Keeps the D3D12 hair-shadow shader translation accuracy fix enabled."
          checked={s.hairShadows}
          defaultValue={base.hairShadows}
          onChange={(v) => updateSettings({ hairShadows: v })}
        />
      )}

      {show("weatherFix", "Weather Fix", "atmosphere rain clouds") && (
        <ToggleSettingRow
          label="Weather & Atmosphere Fix"
          description="Keeps volumetric weather and rain shader translation fixes enabled."
          checked={s.weatherFix}
          defaultValue={base.weatherFix}
          onChange={(v) => updateSettings({ weatherFix: v })}
        />
      )}

      {show("depthOfField", "Depth of Field", "dof blur") && (
        <ToggleSettingRow
          label="Depth of Field"
          description="Disable to skip DoF post-process pipelines for sharper distant visuals."
          checked={s.depthOfField}
          defaultValue={base.depthOfField}
          onChange={(v) => updateSettings({ depthOfField: v })}
        />
      )}

      {show("darkEdges", "Screen Vignette", "dark edges corners") && (
        <ToggleSettingRow
          label="Screen Vignette (Dark Edges)"
          description="Disable to remove darkened screen borders in both SDR and HDR."
          checked={s.darkEdges}
          defaultValue={base.darkEdges}
          onChange={(v) => updateSettings({ darkEdges: v })}
        />
      )}
    </SectionCard>
  );
}

export function InputAudioPanel({ cfg, search, modifiedOnly, updateSettings }: SharedProps) {
  const s = cfg.settings;
  const base = getProfileBaseline(cfg.activeProfile);
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Input & DualSense Controller"
        description="Button prompts, mouse handling, and PlayStation 5 DualSense haptics & adaptive triggers."
        badge="Controls"
      >
        {show("prompts", "Button Prompts", "xbox playstation keyboard icons") && (
          <SettingRow
            label="Button Prompts"
            description="Chooses which on-screen button glyphs the game displays."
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
            label="Direct Mouse & Keyboard Mode (LARP_CONTROLS=mnk)"
            description="Forces native mouse/keyboard control profile immediately at startup."
            checked={s.darnerMouse}
            defaultValue={base.darnerMouse}
            onChange={(v) => updateSettings({ darnerMouse: v })}
          />
        )}

        {show("mouseConfine", "Confine Mouse", "cursor monitor lock") && (
          <ToggleSettingRow
            label="Confine Mouse to Game Window"
            description="Prevents the mouse cursor from slipping onto secondary monitors during play."
            checked={s.mouseConfine}
            defaultValue={base.mouseConfine}
            onChange={(v) => updateSettings({ mouseConfine: v })}
          />
        )}

        {show("dsTriggers", "DualSense Adaptive Triggers", "ps5 resistance") && (
          <ToggleSettingRow
            label="DualSense Adaptive Triggers"
            description="Enables native trigger resistance effects on PS5 DualSense controllers."
            checked={s.dsTriggers}
            defaultValue={base.dsTriggers}
            onChange={(v) => updateSettings({ dsTriggers: v })}
          />
        )}

        {show("dsTriggerStrength", "DualSense Trigger Strength", "strong medium weak") && (
          <SettingRow
            label="DualSense Trigger Strength"
            description="Overall stiffness of adaptive trigger effects."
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
            label="DualSense Trigger Rumble Style"
            description="Chooses between continuous vibration or a firm tactile wall on trigger pulls."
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
            label="DualSense Haptics"
            description="Enables HD haptic audio feedback on connected DualSense controllers."
            checked={s.dsHaptics}
            defaultValue={base.dsHaptics}
            onChange={(v) => updateSettings({ dsHaptics: v })}
          />
        )}

        {show("dsHapticsGain", "Haptics Gain", "db intensity") && (
          <SliderSettingRow
            label="DualSense Haptics Gain"
            description="Haptic feedback amplitude in dB (LARP_HAPTICS_GAIN_DB)."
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
            label="DualSense Lightbar"
            description="Controls the PS5 controller LED strip color."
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
        description="WASAPI buffer sizing, thread priority, and DSP reverb controls."
        badge="WASAPI"
      >
        {show("audioBuffer", "WASAPI Audio Buffer", "crackle latency 40 80 120") && (
          <SettingRow
            label="WASAPI Audio Buffer"
            description="Increase to 80–120 ms if audio crackles during heavy shader compilation."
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
            description="Keeps audio decode & mixing threads above background shader workers."
            checked={s.audioPriority}
            defaultValue={base.audioPriority}
            onChange={(v) => updateSettings({ audioPriority: v })}
          />
        )}

        {show("audioReverb", "Spatial Audio Reverb", "dsp cpu") && (
          <ToggleSettingRow
            label="Spatial Audio Reverb"
            description="Disable only if you want to shave minor CPU DSP overhead."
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
  cfg,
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
  const s = cfg.settings;
  const base = getProfileBaseline(cfg.activeProfile);
  const diff = <K extends keyof RuntimeSettings>(k: K) => isSettingDifferent(s, base, k);
  const show = <K extends keyof RuntimeSettings>(k: K, ...t: string[]) =>
    matchesSettingFilter(search, modifiedOnly, diff(k), ...t);

  return (
    <div className="space-y-5">
      <SectionCard
        title="Shader Compilation, CPU & Diagnostics"
        description="Controls shader build concurrency, hybrid CPU scheduling, and GPU crash telemetry."
        badge="Engine Tuning"
      >
        {show("compileThreads", "Shader Compile Threads", "preload threads workers") && (
          <SettingRow
            label="Shader Compile Threads (LARP_PRELOAD_THREADS)"
            description="Number of worker threads building D3D12 pipelines. Auto caps at 4 on 16 GB RAM; 6–8 speeds up warmup safely when pagefile is ≥24 GB."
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
            label="CPU Core Policy (LARP_CORES)"
            description="Controls how critical render threads vs. background helpers are placed across hybrid CPUs."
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
            label="Pipeline Wait Budget (LARP_PIPELINE_WAIT_MS)"
            description="How long a frame waits for an uncached shader before skipping the draw."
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
            description="Opt-in for Resizable BAR NVIDIA GPUs on Windows 10 / pre-24H2 where D3D12 GPU_UPLOAD is unavailable."
            f10Live
            checked={s.nvapiCvv}
            defaultValue={base.nvapiCvv}
            onChange={(v) => updateSettings({ nvapiCvv: v })}
          />
        )}

        {show("gpuDebug", "GPU Crash Diagnostics", "dred device removed") && (
          <ToggleSettingRow
            label="GPU Crash Diagnostics (D3D12 DRED)"
            description="Captures detailed GPU breadcrumbs if a Device Removed (0x887A0005) crash occurs. Slight overhead when on."
            checked={s.gpuDebug}
            defaultValue={base.gpuDebug}
            onChange={(v) => updateSettings({ gpuDebug: v })}
          />
        )}
      </SectionCard>

      <SectionCard
        title="VRAM & Streaming Guardrails"
        description="Streaming pool and GPU memory ceilings. 6 GB GPUs must keep the auto stream floor ≥ 2,576 MB."
        badge="6 GB Safe Floor: ≥ 2,576 MB"
      >
        {show("vramLimit", "VRAM Cap", "card budget percent") && (
          <SettingRow
            label="VRAM Cap (%)"
            description="Holds kept textures and runtime pools under a percentage of your GPU's VRAM."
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
            description="Leave blank for Auto (recommended). Values below 2,576 MB cause blurry textures while driving on 6 GB GPUs."
            isModified={diff("streamBudgetMb")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ streamBudgetMb: null })}
          >
            <div className="space-y-2.5 max-w-sm">
              <input
                type="number"
                placeholder="Auto (recommended ≥ 2576)"
                value={s.streamBudgetMb ?? ""}
                onChange={(e) =>
                  updateSettings({
                    streamBudgetMb: e.target.value ? Number(e.target.value) : null,
                  })
                }
                className="w-full px-3.5 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono text-[#F5F1EB]"
              />
              {s.streamBudgetMb !== null && s.streamBudgetMb < 2576 && (
                <div className="flex items-center gap-2 text-[12px] text-amber-300 bg-amber-500/10 border border-amber-400/30 rounded-xl px-3 py-2">
                  <AlertTriangle className="w-4 h-4 shrink-0" />
                  Below 2,576 MB can cause blurry streaming textures on 6 GB GPUs.
                </div>
              )}
            </div>
          </SettingRow>
        )}

        {show("cardBudgetMb", "Card VRAM Budget", "mb vram") && (
          <SettingRow
            label="Card VRAM Budget Override (MB)"
            description="Leave blank to auto-detect your GPU's physical VRAM."
            isModified={diff("cardBudgetMb")}
            defaultLabel="Auto"
            onReset={() => updateSettings({ cardBudgetMb: null })}
          >
            <input
              type="number"
              placeholder="Auto (detect GPU VRAM)"
              value={s.cardBudgetMb ?? ""}
              onChange={(e) =>
                updateSettings({
                  cardBudgetMb: e.target.value ? Number(e.target.value) : null,
                })
              }
              className="w-full max-w-sm px-3.5 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono text-[#F5F1EB]"
            />
          </SettingRow>
        )}
      </SectionCard>

      {show("extraEnv", "Custom LARP_* Environment Overrides", "env variable") && (
        <SectionCard
          title="Custom LARP_* Environment Overrides"
          description="Applied last at launch — overrides any matching launcher or settings.ini value."
          badge={`${Object.keys(s.extraEnv ?? {}).length} Active`}
        >
          <div className="p-6 space-y-3">
            <div className="flex gap-2">
              <input
                placeholder="LARP_..."
                value={envKey}
                onChange={(e) => setEnvKey(e.target.value)}
                className="flex-1 px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[12.5px] font-mono"
              />
              <input
                placeholder="Value"
                value={envVal}
                onChange={(e) => setEnvVal(e.target.value)}
                className="w-44 px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[12.5px] font-mono"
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
                className="px-4 py-2 rounded-xl bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12.5px] font-medium flex items-center gap-1.5 cursor-pointer"
              >
                <Plus className="w-3.5 h-3.5" /> Add
              </button>
            </div>
            {Object.entries(s.extraEnv ?? {}).length > 0 && (
              <div className="space-y-1.5 pt-1">
                {Object.entries(s.extraEnv).map(([k, v]) => (
                  <div
                    key={k}
                    className="flex items-center justify-between px-3.5 py-2 rounded-xl bg-[#0F0E0C] border border-[#E4B86A]/25 text-[12px] font-mono"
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
