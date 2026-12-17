import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import { GameSettingsIni, JinxConfig } from "../types";
import { getGameSettingsBaseline } from "../presets";
import {
  ChoiceOption,
  ChoicePills,
  matchesSettingFilter,
  SectionCard,
  SettingRow,
} from "./SettingControls";

interface Props {
  cfg: JinxConfig;
  syncVersion?: number;
  search: string;
  modifiedOnly: boolean;
  onModifiedCountChange?: (count: number) => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

const QUALITY_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default", tooltip: "Leaves the console title's own quality level unchanged" },
  { value: "low", label: "Low", tooltip: "Lowest GPU cost" },
  { value: "medium", label: "Medium", tooltip: "Balanced console-tier quality" },
  { value: "high", label: "High", tooltip: "Enhanced visual detail (PS5 Pro tier)" },
  { value: "ultra", label: "Ultra", tooltip: "Maximum fidelity (High-End PC tier)" },
];

const TRACKED_KEYS: (keyof GameSettingsIni)[] = [
  "motionBlur",
  "motionBlurScale",
  "taa",
  "textureDetail",
  "hudPlacement",
  "hudScale",
  "exposure",
  "gamma",
  "language",
  "directionalShadowQuality",
  "localShadowQuality",
  "globalIlluminationQuality",
  "lightingQuality",
  "reflectionQuality",
  "mirrorQuality",
  "particleQuality",
  "subsurfaceScatterQuality",
];

export function GameSettingsPanel({
  cfg,
  syncVersion = 0,
  search,
  modifiedOnly,
  onModifiedCountChange,
  notify,
}: Props) {
  const [gs, setGs] = useState<GameSettingsIni | null>(null);
  const base = getGameSettingsBaseline(cfg.activeProfile);

  const load = async () => {
    try {
      const data = await invoke<GameSettingsIni>("load_game_settings", { cfg });
      setGs(data);
    } catch (e) {
      notify(String(e), "err");
    }
  };

  useEffect(() => {
    load();
  }, [cfg.runtimeDir, syncVersion]);

  useEffect(() => {
    if (!gs || !onModifiedCountChange) return;
    const count = TRACKED_KEYS.filter(
      (k) => String(gs[k]).toLowerCase() !== String(base[k]).toLowerCase()
    ).length;
    onModifiedCountChange(count);
  }, [gs, cfg.activeProfile, onModifiedCountChange]);

  const updateKey = async (key: keyof GameSettingsIni, value: string) => {
    if (!gs) return;
    const next = { ...gs, [key]: value };
    setGs(next);
    try {
      await invoke<string>("save_game_settings", { cfg, settings: next });
    } catch (e) {
      notify(String(e), "err");
    }
  };

  if (!gs) {
    return (
      <div className="noir-panel rounded-2xl p-6 text-[13px] text-[#8E8579]">
        Loading in-game settings.ini...
      </div>
    );
  }

  const row = (
    key: keyof GameSettingsIni,
    label: string,
    description: string,
    options: ChoiceOption[]
  ) => {
    const cur = String(gs[key]);
    const def = String(base[key]);
    const isMod = cur.toLowerCase() !== def.toLowerCase();
    if (!matchesSettingFilter(search, modifiedOnly, isMod, label, description, key)) {
      return null;
    }
    return (
      <SettingRow
        key={key}
        label={label}
        description={description}
        f10Live
        isModified={isMod}
        defaultLabel={def}
        onReset={() => updateKey(key, def)}
      >
        <ChoicePills
          value={cur}
          defaultValue={def}
          options={options}
          onChange={(v) => updateKey(key, v)}
        />
      </SettingRow>
    );
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between px-1">
        <span className="text-[11.5px] font-mono text-[#8E8579] truncate">
          {gs.found ? `Live file: ${gs.filePath}` : `Will create ${gs.filePath} on first change`}
        </span>
        <button
          onClick={load}
          className="px-3 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
        >
          <RefreshCw className="w-3 h-3" /> Reload settings.ini
        </button>
      </div>

      <SectionCard
        title="Picture, HUD & Post-Processing (settings.ini)"
        description="Auto-saved directly to settings.ini — every change takes effect immediately and stays editable live in-game via F10."
        badge="Auto-Saved · F10 Live"
      >
        {row("motionBlur", "Motion Blur", "Toggles the title's camera and per-object motion blur.", [
          { value: "default", label: "Default", tooltip: "Title default" },
          { value: "off", label: "Off", tooltip: "Disables motion blur for cleaner panning" },
          { value: "on", label: "On", tooltip: "Enables cinematic motion blur" },
        ])}

        {row("motionBlurScale", "Motion Blur Strength", "Multiplier on the title's motion blur streak length.", [
          { value: "default", label: "Default", tooltip: "Title default (1.0×)" },
          { value: "0.25", label: "0.25×", tooltip: "Very subtle blur" },
          { value: "0.5", label: "0.50×", tooltip: "Half-strength blur" },
          { value: "0.75", label: "0.75×", tooltip: "Moderate blur" },
          { value: "1", label: "1.00×", tooltip: "Standard blur" },
          { value: "1.5", label: "1.50×", tooltip: "Stronger blur" },
          { value: "2", label: "2.00×", tooltip: "Maximum blur" },
        ])}

        {row("taa", "Temporal Anti-Aliasing (TAA)", "Title's own TAA pass. Leave at Default when using DLSS or FSR.", [
          { value: "default", label: "Default", tooltip: "Recommended when DLSS/FSR handles anti-aliasing" },
          { value: "0", label: "Off (0)", tooltip: "Disables title TAA" },
          { value: "1", label: "Standard (1)", tooltip: "Standard TAA" },
          { value: "2", label: "High (2)", tooltip: "Stronger temporal smoothing" },
        ])}

        {row("textureDetail", "Texture Detail (VRAM Saver)", "Drops streamed textures by 1–2 mip levels to cut near-texture VRAM by ~75% per step.", [
          { value: "default", label: "Default", tooltip: "Full console texture streaming" },
          { value: "full", label: "Full", tooltip: "Forces full-resolution textures" },
          { value: "1 level down", label: "1 Level Down", tooltip: "Cuts near-texture VRAM ~75% (useful if 6 GB VRAM spikes)" },
          { value: "2 levels down", label: "2 Levels Down", tooltip: "Lowest texture VRAM footprint" },
        ])}

        {row("hudPlacement", "Ultrawide HUD Placement", "Radar and HUD anchor positioning on 21:9 / 32:9 monitors.", [
          { value: "default", label: "Default", tooltip: "Title default placement" },
          { value: "centered", label: "Centered (16:9)", tooltip: "Keeps radar & HUD inside the center 16:9 zone" },
          { value: "screen edges", label: "Screen Edges", tooltip: "Pushes HUD all the way to ultrawide edges" },
        ])}

        {row("hudScale", "HUD Scale", "Scales the radar and HUD anchored at the bottom-left.", [
          { value: "default", label: "Default", tooltip: "Title default size" },
          { value: "50%", label: "50%", tooltip: "Compact HUD" },
          { value: "75%", label: "75%", tooltip: "Smaller HUD" },
          { value: "100%", label: "100%", tooltip: "Standard HUD" },
          { value: "125%", label: "125%", tooltip: "Larger HUD" },
          { value: "150%", label: "150%", tooltip: "Largest HUD (great for couch/4K)" },
        ])}

        {row("exposure", "Exposure Offset (EV)", "Live brightness offset in stops (-1.0 to +1.0 EV).", [
          { value: "default", label: "Default", tooltip: "0.0 EV neutral" },
          { value: "-1.0", label: "-1.0", tooltip: "Noticeably darker" },
          { value: "-0.5", label: "-0.5", tooltip: "Slightly darker" },
          { value: "-0.25", label: "-0.25", tooltip: "Subtle darkening" },
          { value: "0.0", label: "0.0", tooltip: "Neutral" },
          { value: "+0.25", label: "+0.25", tooltip: "Subtle lift" },
          { value: "+0.5", label: "+0.5", tooltip: "Slightly brighter" },
          { value: "+1.0", label: "+1.0", tooltip: "Noticeably brighter" },
        ])}

        {row("gamma", "Picture Gamma", "Display gamma curve (15 = 2.4 title default; lower is brighter).", [
          { value: "default", label: "Default (15)", tooltip: "Title's 2.4 gamma baseline" },
          { value: "10", label: "10 (Brighter)", tooltip: "Lifts dark midtones" },
          { value: "12", label: "12", tooltip: "Slightly brighter" },
          { value: "15", label: "15", tooltip: "Standard 2.4" },
          { value: "18", label: "18", tooltip: "Slightly darker" },
          { value: "20", label: "20 (Darker)", tooltip: "Deeper shadows" },
        ])}

        {row("language", "Overlay & Menu Language", "Language for the F9/F10 overlay and runtime advisor.", [
          { value: "default", label: "Auto", tooltip: "Follows system locale" },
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

      <SectionCard
        title="Engine Quality Tiers"
        description="Maps directly to the console title's internal graphics quality cvars."
        badge="F10 Live"
      >
        {row("directionalShadowQuality", "Sun Shadows", "Resolution and crispness of directional sunlight shadows.", QUALITY_OPTS)}
        {row("localShadowQuality", "Local Shadows", "Quality of point and spotlight shadows (headlights, streetlamps).", QUALITY_OPTS)}
        {row("globalIlluminationQuality", "Global Illumination", "Bounce lighting quality and probe density.", QUALITY_OPTS)}
        {row("lightingQuality", "Lighting Quality", "Overall scene lighting complexity.", QUALITY_OPTS)}
        {row("reflectionQuality", "Reflections", "Screen-space and ray-traced reflection quality.", QUALITY_OPTS)}
        {row("mirrorQuality", "Mirrors", "Vehicle and interior mirror reflection detail.", QUALITY_OPTS)}
        {row("particleQuality", "Particles", "Smoke, water spray, sparks, and explosion density.", QUALITY_OPTS)}
        {row("subsurfaceScatterQuality", "Subsurface Scattering", "Skin and foliage light transmission quality.", QUALITY_OPTS)}
      </SectionCard>
    </div>
  );
}
