import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw, Save } from "lucide-react";
import { GameSettingsIni, JinxConfig } from "../types";

interface Props {
  cfg: JinxConfig;
  syncVersion?: number;
  notify: (text: string, kind?: "ok" | "err") => void;
}

const QUALITY_OPTS = [
  ["default", "Title Default"],
  ["low", "Low"],
  ["medium", "Medium"],
  ["high", "High"],
  ["ultra", "Ultra"],
];

export function GameSettingsPanel({ cfg, syncVersion = 0, notify }: Props) {
  const [gs, setGs] = useState<GameSettingsIni | null>(null);
  const [saving, setSaving] = useState(false);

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

  const handleSave = async (next?: GameSettingsIni, silent = false) => {
    const target = next ?? gs;
    if (!target) return;
    setSaving(true);
    try {
      const msg = await invoke<string>("save_game_settings", { cfg, settings: target });
      if (!silent) notify(msg, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setSaving(false);
    }
  };

  if (!gs) {
    return (
      <div className="noir-panel rounded-2xl p-6 text-[13px] text-[#8E8579]">
        Loading in-game settings.ini...
      </div>
    );
  }

  const sel = (
    label: string,
    key: keyof GameSettingsIni,
    options: string[][]
  ) => (
    <label className="space-y-1.5">
      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
        {label}
      </span>
      <select
        value={String(gs[key])}
        onChange={(e) => {
          const next = { ...gs, [key]: e.target.value };
          setGs(next);
          handleSave(next, true);
        }}
        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
      >
        {options.map(([val, text]) => (
          <option key={val} value={val}>
            {text}
          </option>
        ))}
      </select>
    </label>
  );

  return (
    <div className="space-y-4">
      <div className="noir-panel rounded-2xl p-6 space-y-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-[14px] font-semibold">
              In-Game Graphics & HUD (settings.ini)
            </h3>
            <p className="text-[12px] text-[#A39A8E] font-mono truncate max-w-[540px] mt-0.5">
              {gs.found ? gs.filePath : `Will create ${gs.filePath} on save`}
            </p>
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              onClick={load}
              className="px-3 py-2 rounded-xl bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[12px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
            >
              <RefreshCw className="w-3.5 h-3.5" /> Reload
            </button>
            <button
              disabled={saving}
              onClick={() => handleSave()}
              className="px-4 py-2 rounded-xl bg-[#E4B86A] text-[#0B0A09] font-semibold text-[12px] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" />
              {saving ? "Saving..." : "Save to settings.ini"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-3 gap-4">
          {sel("Motion Blur", "motionBlur", [
            ["default", "Title Default"],
            ["off", "Off"],
            ["on", "On"],
          ])}
          {sel("Motion Blur Strength", "motionBlurScale", [
            ["default", "Title Default (1.0×)"],
            ["0.25", "0.25× (Subtle)"],
            ["0.5", "0.50×"],
            ["0.75", "0.75×"],
            ["1", "1.00×"],
            ["1.5", "1.50×"],
            ["2", "2.00×"],
          ])}
          {sel("Temporal Anti-Aliasing (TAA)", "taa", [
            ["default", "Title Default"],
            ["0", "Off (0)"],
            ["1", "Standard (1)"],
            ["2", "High (2)"],
          ])}
          {sel("Texture Detail (VRAM Saver)", "textureDetail", [
            ["default", "Title Default"],
            ["full", "Full Resolution"],
            ["1 level down", "1 Level Down (-75% Near VRAM)"],
            ["2 levels down", "2 Levels Down (Lowest VRAM)"],
          ])}
          {sel("Ultrawide HUD Placement", "hudPlacement", [
            ["default", "Title Default"],
            ["centered", "Centered (16:9 Safe)"],
            ["screen edges", "Screen Edges"],
          ])}
          {sel("HUD Scale", "hudScale", [
            ["default", "Title Default"],
            ["50%", "50%"],
            ["75%", "75%"],
            ["100%", "100%"],
            ["125%", "125%"],
            ["150%", "150%"],
          ])}
          {sel("Exposure Offset (EV)", "exposure", [
            ["default", "Default (0.0 EV)"],
            ["-1.0", "-1.0 EV"],
            ["-0.5", "-0.5 EV"],
            ["-0.25", "-0.25 EV"],
            ["0.0", "0.0 EV"],
            ["+0.25", "+0.25 EV"],
            ["+0.5", "+0.5 EV"],
            ["+1.0", "+1.0 EV"],
          ])}
          {sel("Picture Gamma", "gamma", [
            ["default", "Title Default (15 / 2.4)"],
            ["10", "10 (Brighter)"],
            ["12", "12"],
            ["15", "15 (Default)"],
            ["18", "18"],
            ["20", "20 (Darker)"],
          ])}
          {sel("Overlay & Menu Language", "language", [
            ["default", "Auto / English"],
            ["en", "English"],
            ["de", "Deutsch"],
            ["es", "Español"],
            ["fr", "Français"],
            ["pl", "Polski"],
            ["pt-BR", "Português (BR)"],
            ["ru", "Русский"],
            ["tr", "Türkçe"],
            ["zh-CN", "简体中文"],
            ["zh-TW", "繁體中文"],
          ])}
        </div>
      </div>

      <div className="noir-panel rounded-2xl p-6 space-y-4">
        <div>
          <h3 className="text-[14px] font-semibold">Engine Quality Tiers</h3>
          <p className="text-[12px] text-[#A39A8E] mt-0.5">
            Maps directly to the console title's internal quality cvars (also editable live in-game via F10).
          </p>
        </div>
        <div className="grid grid-cols-4 gap-4">
          {sel("Sun Shadows", "directionalShadowQuality", QUALITY_OPTS)}
          {sel("Local Shadows", "localShadowQuality", QUALITY_OPTS)}
          {sel("Global Illumination", "globalIlluminationQuality", QUALITY_OPTS)}
          {sel("Lighting", "lightingQuality", QUALITY_OPTS)}
          {sel("Reflections", "reflectionQuality", QUALITY_OPTS)}
          {sel("Mirrors", "mirrorQuality", QUALITY_OPTS)}
          {sel("Particles", "particleQuality", QUALITY_OPTS)}
          {sel("Subsurface Scatter", "subsurfaceScatterQuality", QUALITY_OPTS)}
        </div>
      </div>
    </div>
  );
}
