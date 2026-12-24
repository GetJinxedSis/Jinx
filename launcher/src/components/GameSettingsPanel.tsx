import { useState } from "react";
import { Plus, RefreshCw, Trash2 } from "lucide-react";
import { GameSettingsIni } from "../types";
import {
  ChoiceOption,
  ChoicePills,
  matchesSettingFilter,
  SectionCard,
  SettingRow,
} from "./SettingControls";

interface Props {
  gs: GameSettingsIni;
  baseline: GameSettingsIni;
  search: string;
  modifiedOnly: boolean;
  onChangeGs: (patch: Partial<GameSettingsIni>) => void;
  onReloadIni: () => void;
}

const QUALITY_OPTS: ChoiceOption[] = [
  { value: "default", label: "Default" },
  { value: "low", label: "Low" },
  { value: "medium", label: "Medium" },
  { value: "high", label: "High" },
  { value: "ultra", label: "Ultra" },
];

export function GameSettingsPanel({
  gs,
  baseline: base,
  search,
  modifiedOnly,
  onChangeGs,
  onReloadIni,
}: Props) {
  const [newCvarKey, setNewCvarKey] = useState("");
  const [newCvarVal, setNewCvarVal] = useState("");

  const row = (
    key: keyof GameSettingsIni,
    label: string,
    description: string,
    options: ChoiceOption[]
  ) => {
    const cur = String(gs[key] ?? "default");
    const def = String(base[key] ?? "default");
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

  const extraEntries = Object.entries(gs.extraCvars ?? {}).sort(([a], [b]) => a.localeCompare(b));

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between px-1">
        <span className="text-[11px] font-mono text-[#8E8579] truncate">
          {gs.found ? `Synced with ${gs.filePath}` : `Will create ${gs.filePath} on apply`}
        </span>
        <button
          type="button"
          onClick={onReloadIni}
          className="px-2.5 py-1 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer shrink-0"
        >
          <RefreshCw className="w-3 h-3" /> Pull from settings.ini
        </button>
      </div>

      <SectionCard
        title="Engine Quality Tiers"
        description="Lighting, GI, reflections, shadows, and particles — saved inside presets and synced live with F10."
        scope="preset"
        badge="F10 Live"
        layout="grid"
      >
        {row("lightingQuality", "Lighting Quality", "Overall scene lighting complexity.", QUALITY_OPTS)}
        {row("globalIlluminationQuality", "Global Illumination", "Bounce lighting quality and probe density.", QUALITY_OPTS)}
        {row("reflectionQuality", "Reflections", "Screen-space and ray-traced reflection quality.", QUALITY_OPTS)}
        {row("mirrorQuality", "Mirrors", "Vehicle and interior mirror reflection detail.", QUALITY_OPTS)}
        {row("directionalShadowQuality", "Sun Shadows", "Resolution and crispness of directional sunlight shadows.", QUALITY_OPTS)}
        {row("localShadowQuality", "Local Shadows", "Point and spotlight shadows (headlights, streetlamps).", QUALITY_OPTS)}
        {row("particleQuality", "Particles", "Smoke, water spray, sparks, and explosion density.", QUALITY_OPTS)}
        {row("subsurfaceScatterQuality", "Subsurface Scattering", "Skin and foliage light transmission quality.", QUALITY_OPTS)}
      </SectionCard>

      <SectionCard
        title="Post-Processing & Textures"
        description="Motion blur, TAA, and texture mip detail — saved inside presets."
        scope="preset"
        badge="F10 Live"
        layout="grid"
      >
        {row("textureDetail", "Texture Detail (VRAM Saver)", "Drops streamed textures by 1–2 mip levels (~75% VRAM cut per step).", [
          { value: "default", label: "Default (Full)" },
          { value: "full", label: "Full" },
          { value: "1 level down", label: "1 Level Down" },
          { value: "2 levels down", label: "2 Levels Down" },
        ])}

        {row("motionBlur", "Motion Blur", "Camera and per-object motion blur.", [
          { value: "default", label: "Default" },
          { value: "off", label: "Off" },
          { value: "on", label: "On" },
        ])}

        {row("motionBlurScale", "Motion Blur Strength", "Multiplier on motion blur streak length.", [
          { value: "default", label: "Default" },
          { value: "0.25", label: "0.25×" },
          { value: "0.5", label: "0.50×" },
          { value: "0.75", label: "0.75×" },
          { value: "1", label: "1.00×" },
          { value: "1.5", label: "1.50×" },
          { value: "2", label: "2.00×" },
        ])}

        {row("taa", "Temporal Anti-Aliasing (TAA)", "Leave at Default when using DLSS or FSR.", [
          { value: "default", label: "Default" },
          { value: "0", label: "Off (0)" },
          { value: "1", label: "Std (1)" },
          { value: "2", label: "High (2)" },
        ])}
      </SectionCard>

      <SectionCard
        title="Extra Engine Cvars (Imported / Advanced)"
        description="Additional settings.ini visual cvars (e.g. bvh_quality, volumetrics_quality, water_quality, tessellation) preserved by presets."
        scope="preset"
        badge={`${extraEntries.length} Active`}
        collapsible
        defaultCollapsed={extraEntries.length === 0}
      >
        <div className="p-4 space-y-3">
          <div className="flex gap-2">
            <input
              placeholder="cvar name (e.g. bvh_quality)"
              value={newCvarKey}
              onChange={(e) => setNewCvarKey(e.target.value)}
              className="flex-1 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono text-[#F5F1EB]"
            />
            <input
              placeholder="value (e.g. ultra)"
              value={newCvarVal}
              onChange={(e) => setNewCvarVal(e.target.value)}
              className="w-36 px-3 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[12px] font-mono text-[#F5F1EB]"
            />
            <button
              type="button"
              onClick={() => {
                const k = newCvarKey.trim().toLowerCase();
                const v = newCvarVal.trim();
                if (!k || !v) return;
                onChangeGs({ extraCvars: { ...(gs.extraCvars ?? {}), [k]: v } });
                setNewCvarKey("");
                setNewCvarVal("");
              }}
              className="px-3.5 py-1.5 rounded-lg bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12px] font-medium flex items-center gap-1 cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" /> Add
            </button>
          </div>
          {extraEntries.length > 0 && (
            <div className="grid grid-cols-1 @2xl:grid-cols-2 @4xl:grid-cols-3 gap-1.5 max-h-[240px] overflow-y-auto pr-1">
              {extraEntries.map(([k, v]) => (
                <div
                  key={k}
                  className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/10 text-[11.5px] font-mono"
                >
                  <div className="truncate">
                    <span className="text-[#D7CFC4]">{k}</span>
                    <span className="text-[#8E8579]"> = </span>
                    <span className="text-[#F3D59B]">{v}</span>
                  </div>
                  <button
                    type="button"
                    title="Reset cvar to default"
                    onClick={() => {
                      const next = { ...(gs.extraCvars ?? {}) };
                      delete next[k];
                      onChangeGs({ extraCvars: next });
                    }}
                    className="text-[#8E8579] hover:text-rose-300 cursor-pointer shrink-0"
                  >
                    <Trash2 className="w-3 h-3" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </SectionCard>

      <SectionCard
        title="HUD, Picture & Language"
        description="Personal UI and brightness preferences — never overwritten when switching presets."
        scope="rig"
        badge="F10 Live"
        layout="grid"
        collapsible
      >
        {row("hudPlacement", "Ultrawide HUD Placement", "Radar and HUD anchor positioning on 21:9 / 32:9 monitors.", [
          { value: "default", label: "Default (Centered)" },
          { value: "centered", label: "Centered" },
          { value: "screen edges", label: "Edges" },
        ])}

        {row("hudScale", "HUD Scale", "Scales the radar and HUD anchored at bottom-left.", [
          { value: "default", label: "Default (100%)" },
          { value: "50%", label: "50%" },
          { value: "75%", label: "75%" },
          { value: "100%", label: "100%" },
          { value: "125%", label: "125%" },
          { value: "150%", label: "150%" },
        ])}

        {row("exposure", "Exposure Offset (EV)", "Live brightness offset in stops (-1.0 to +1.0 EV).", [
          { value: "default", label: "Default (0.0 EV)" },
          { value: "-1.0", label: "-1.0" },
          { value: "-0.5", label: "-0.5" },
          { value: "-0.25", label: "-0.25" },
          { value: "0.0", label: "0.0" },
          { value: "+0.25", label: "+0.25" },
          { value: "+0.5", label: "+0.5" },
          { value: "+1.0", label: "+1.0" },
        ])}

        {row("gamma", "Picture Gamma", "Display gamma curve (15 = 2.4 default; lower is brighter).", [
          { value: "default", label: "Default (15 / 2.4)" },
          { value: "10", label: "10 (Brighter)" },
          { value: "12", label: "12" },
          { value: "15", label: "15 (2.4)" },
          { value: "18", label: "18" },
          { value: "20", label: "20 (Darker)" },
        ])}

        {row("language", "Overlay & Menu Language", "Language for the F9/F10 overlay.", [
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
