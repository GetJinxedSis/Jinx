import { useState } from "react";
import { FileDown, X, Sparkles, Monitor, Keyboard } from "lucide-react";

interface Props {
  defaultName: string;
  onClose: () => void;
  onConfirm: (opts: {
    name: string;
    includeVisuals: boolean;
    includeRig: boolean;
    includeBindings: boolean;
  }) => void;
}

export function PresetExportModal({ defaultName, onClose, onConfirm }: Props) {
  const [name, setName] = useState(defaultName || "Jinx Preset");
  const [includeVisuals, setIncludeVisuals] = useState(true);
  const [includeRig, setIncludeRig] = useState(false);
  const [includeBindings, setIncludeBindings] = useState(false);

  const canExport = Boolean(name.trim() && (includeVisuals || includeRig || includeBindings));

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
      <div className="carbon-panel w-full max-w-md rounded-2xl border border-[var(--accent-border)] overflow-hidden shadow-2xl">
        <div className="px-6 py-4 border-b border-white/10 flex items-center justify-between bg-[#16161C]">
          <div className="flex items-center gap-2.5">
            <FileDown className="w-4 h-4 text-[var(--accent)]" />
            <h3 className="text-[15px] font-semibold text-[#F4F4F6]">Export Preset (.ini)</h3>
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
          <div>
            <label className="block text-[11px] uppercase tracking-wider text-[#A1A1AA] mb-1">
              Export Name
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="w-full px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/15 text-[13px] text-[#F4F4F6] focus:border-[var(--accent)] focus:outline-none"
            />
          </div>

          <div className="space-y-2">
            <div className="text-[11px] uppercase tracking-wider text-[#A1A1AA]">
              Setting Groups to Include
            </div>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0C0C10] border border-[var(--accent-border)] hover:border-[var(--accent-border)] cursor-pointer">
              <input
                type="checkbox"
                checked={includeVisuals}
                onChange={(e) => setIncludeVisuals(e.target.checked)}
                className="mt-0.5 accent-[var(--accent)]"
              />
              <div className="text-[12px]">
                <div className="text-[var(--accent-hi)] font-medium flex items-center gap-1.5">
                  <Sparkles className="w-3.5 h-3.5" />
                  Visuals &amp; Console Target
                </div>
                <div className="text-[#71717A] text-[11px] mt-0.5">
                  Console target (X/S), RT overrides, engine quality tiers, and extra visual cvars.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0C0C10] border border-white/10 hover:border-white/[0.22] cursor-pointer">
              <input
                type="checkbox"
                checked={includeRig}
                onChange={(e) => setIncludeRig(e.target.checked)}
                className="mt-0.5 accent-[var(--accent)]"
              />
              <div className="text-[12px]">
                <div className="text-[#F4F4F6] font-medium flex items-center gap-1.5">
                  <Monitor className="w-3.5 h-3.5 text-emerald-300" />
                  PC / Display / Upscaler / Rig Preferences
                </div>
                <div className="text-[#71717A] text-[11px] mt-0.5">
                  Resolution, FPS cap, DLSS/FSR/FG, Reflex, HDR, startup movies, and CPU/thread tuning.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0C0C10] border border-white/10 hover:border-white/[0.22] cursor-pointer">
              <input
                type="checkbox"
                checked={includeBindings}
                onChange={(e) => setIncludeBindings(e.target.checked)}
                className="mt-0.5 accent-[var(--accent)]"
              />
              <div className="text-[12px]">
                <div className="text-[#F4F4F6] font-medium flex items-center gap-1.5">
                  <Keyboard className="w-3.5 h-3.5 text-emerald-300" />
                  Keyboard &amp; Mouse Keybinds
                </div>
                <div className="text-[#71717A] text-[11px] mt-0.5">
                  Sensitivity, invert Y, and custom key mappings from controls.ini.
                </div>
              </div>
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
            disabled={!canExport}
            onClick={() =>
              onConfirm({
                name: name.trim(),
                includeVisuals,
                includeRig,
                includeBindings,
              })
            }
            className="carbon-cta disabled:opacity-40 px-5 py-2 rounded-lg text-[12.5px] font-semibold cursor-pointer"
          >
            Choose File &amp; Export
          </button>
        </div>
      </div>
    </div>
  );
}
