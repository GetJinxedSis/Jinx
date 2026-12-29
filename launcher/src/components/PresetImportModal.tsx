import { useState } from "react";
import { FileUp, X, Sparkles, Monitor, Keyboard } from "lucide-react";
import { ParsedIniPreset } from "../types";

interface Props {
  parsed: ParsedIniPreset;
  onClose: () => void;
  onConfirm: (opts: {
    name: string;
    tag: string;
    vram: string;
    activateNow: boolean;
    importRig: boolean;
    importBindings: boolean;
  }) => void;
}

export function PresetImportModal({ parsed, onClose, onConfirm }: Props) {
  const [name, setName] = useState(parsed.suggestedName || "Imported Preset");
  const [tag, setTag] = useState("IMPORTED");
  const [vram, setVram] = useState("Custom");
  const [activateNow, setActivateNow] = useState(true);
  const [importRig, setImportRig] = useState(false);
  const [importBindings, setImportBindings] = useState(false);

  const consoleLabel = parsed.visuals.consoleTarget === "series-s" ? "Series S" : "Series X";

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="carbon-panel w-full max-w-lg rounded-2xl border border-[var(--accent-border)] overflow-hidden shadow-2xl">
        <div className="px-6 py-4 border-b border-white/10 flex items-center justify-between bg-[#16161C]">
          <div className="flex items-center gap-2.5">
            <FileUp className="w-4 h-4 text-[var(--accent)]" />
            <h3 className="text-[15px] font-semibold text-[#F4F4F6]">Import Preset (.ini / .toml / .txt)</h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded-lg text-[#71717A] hover:text-[#F4F4F6] hover:bg-white/10 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-6 space-y-4">
          <div className="text-[11.5px] font-mono text-[#71717A] truncate">
            Source: {parsed.filePath}
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <label className="block text-[11px] uppercase tracking-wider text-[#A1A1AA] mb-1">
                Preset Name
              </label>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                className="w-full px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/15 text-[13px] text-[#F4F4F6] focus:border-[var(--accent)] focus:outline-none"
              />
            </div>
            <div>
              <label className="block text-[11px] uppercase tracking-wider text-[#A1A1AA] mb-1">
                VRAM Badge
              </label>
              <input
                type="text"
                value={vram}
                onChange={(e) => setVram(e.target.value)}
                placeholder="e.g. 8–12 GB"
                className="w-full px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/15 text-[13px] text-[#F4F4F6] focus:border-[var(--accent)] focus:outline-none"
              />
            </div>
          </div>

          <div className="rounded-xl bg-[#101014] border border-[var(--accent-border)] p-3.5 space-y-1.5">
            <div className="flex items-center gap-2 text-[12.5px] font-medium text-[var(--accent-hi)]">
              <Sparkles className="w-3.5 h-3.5" />
              Included by default: Visuals &amp; Console Target
            </div>
            <div className="text-[11.5px] text-[#A1A1AA]">
              Console Target: <span className="text-[#F4F4F6] font-mono">{consoleLabel}</span> ·{" "}
              <span className="text-[#F4F4F6] font-mono">{parsed.visualCvarCount}</span> engine
              visual cvars + RT &amp; shader overrides. Your PC/DLSS/Monitor settings stay protected.
            </div>
          </div>

          {parsed.unsupportedKeys && parsed.unsupportedKeys.length > 0 && (
            <div className="rounded-xl bg-amber-950/25 border border-amber-400/25 p-3 space-y-1">
              <div className="text-[11.5px] font-medium text-amber-200">
                Skipped {parsed.unsupportedKeys.length} unsupported / external-launcher keys
              </div>
              <div className="text-[10.5px] font-mono text-amber-200/75 max-h-20 overflow-y-auto break-words">
                {parsed.unsupportedKeys.join(", ")}
              </div>
            </div>
          )}

          <div className="space-y-2">
            {parsed.rigSettingCount > 0 && (
              <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0C0C10] border border-white/10 hover:border-white/[0.22] cursor-pointer">
                <input
                  type="checkbox"
                  checked={importRig}
                  onChange={(e) => setImportRig(e.target.checked)}
                  className="mt-0.5 accent-[var(--accent)]"
                />
                <div className="text-[12px]">
                  <div className="text-[#F4F4F6] font-medium flex items-center gap-1.5">
                    <Monitor className="w-3.5 h-3.5 text-emerald-300" />
                    Also import {parsed.rigSettingCount} PC / Display / Upscaler settings
                  </div>
                  <div className="text-[#71717A] text-[11px] mt-0.5">
                    Overwrites your global DLSS/Upscaler, FPS cap, HDR, DualSense, or audio prefs.
                  </div>
                </div>
              </label>
            )}

            {parsed.bindingCount > 0 && (
              <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0C0C10] border border-white/10 hover:border-white/[0.22] cursor-pointer">
                <input
                  type="checkbox"
                  checked={importBindings}
                  onChange={(e) => setImportBindings(e.target.checked)}
                  className="mt-0.5 accent-[var(--accent)]"
                />
                <div className="text-[12px]">
                  <div className="text-[#F4F4F6] font-medium flex items-center gap-1.5">
                    <Keyboard className="w-3.5 h-3.5 text-emerald-300" />
                    Also import {parsed.bindingCount} keybinds from this .ini
                  </div>
                  <div className="text-[#71717A] text-[11px] mt-0.5">
                    Updates your keyboard &amp; mouse sensitivity / bindings in controls.ini.
                  </div>
                </div>
              </label>
            )}

            <label className="flex items-center gap-2 text-[12px] text-[#A1A1AA] pt-1 cursor-pointer">
              <input
                type="checkbox"
                checked={activateNow}
                onChange={(e) => setActivateNow(e.target.checked)}
                className="accent-[var(--accent)]"
              />
              Activate this preset immediately after importing
            </label>
          </div>
        </div>

        <div className="px-6 py-3.5 border-t border-white/10 bg-[#101014] flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-[#16161C] hover:bg-[#1D1D24] border border-white/[0.12] text-[12px] text-[#A1A1AA] cursor-pointer"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={!name.trim()}
            onClick={() =>
              onConfirm({
                name: name.trim(),
                tag: tag.trim() || "IMPORTED",
                vram: vram.trim() || "Custom",
                activateNow,
                importRig,
                importBindings,
              })
            }
            className="carbon-cta disabled:opacity-40 px-5 py-2 rounded-lg text-[12.5px] font-semibold cursor-pointer"
          >
            Import Preset
          </button>
        </div>
      </div>
    </div>
  );
}
