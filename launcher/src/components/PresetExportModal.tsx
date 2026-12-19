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
      <div className="noir-panel w-full max-w-md rounded-2xl border border-[#E4B86A]/35 overflow-hidden shadow-2xl">
        <div className="px-6 py-4 border-b border-[#F5E8D0]/10 flex items-center justify-between bg-[#191510]">
          <div className="flex items-center gap-2.5">
            <FileDown className="w-4 h-4 text-[#E4B86A]" />
            <h3 className="text-[15px] font-semibold text-[#F5F1EB]">Export Preset (.ini)</h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded-lg text-[#8E8579] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/10 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-6 space-y-4">
          <div>
            <label className="block text-[11px] uppercase tracking-wider text-[#A39A8E] mb-1">
              Export Name
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="w-full px-3 py-2 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[13px] text-[#F5F1EB] focus:border-[#E4B86A] focus:outline-none"
            />
          </div>

          <div className="space-y-2">
            <div className="text-[11px] uppercase tracking-wider text-[#A39A8E]">
              Setting Groups to Include
            </div>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0F0E0C] border border-[#E4B86A]/25 hover:border-[#E4B86A]/45 cursor-pointer">
              <input
                type="checkbox"
                checked={includeVisuals}
                onChange={(e) => setIncludeVisuals(e.target.checked)}
                className="mt-0.5 accent-[#E4B86A]"
              />
              <div className="text-[12px]">
                <div className="text-[#F3D59B] font-medium flex items-center gap-1.5">
                  <Sparkles className="w-3.5 h-3.5" />
                  Visuals &amp; Console Target
                </div>
                <div className="text-[#8E8579] text-[11px] mt-0.5">
                  Console target (X/S), RT overrides, engine quality tiers, and extra visual cvars.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/10 hover:border-[#F5E8D0]/22 cursor-pointer">
              <input
                type="checkbox"
                checked={includeRig}
                onChange={(e) => setIncludeRig(e.target.checked)}
                className="mt-0.5 accent-[#E4B86A]"
              />
              <div className="text-[12px]">
                <div className="text-[#F5F1EB] font-medium flex items-center gap-1.5">
                  <Monitor className="w-3.5 h-3.5 text-emerald-300" />
                  PC / Display / Upscaler / Rig Preferences
                </div>
                <div className="text-[#8E8579] text-[11px] mt-0.5">
                  Resolution, FPS cap, DLSS/FSR/FG, Reflex, HDR, startup movies, and CPU/thread tuning.
                </div>
              </div>
            </label>

            <label className="flex items-start gap-2.5 p-3 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/10 hover:border-[#F5E8D0]/22 cursor-pointer">
              <input
                type="checkbox"
                checked={includeBindings}
                onChange={(e) => setIncludeBindings(e.target.checked)}
                className="mt-0.5 accent-[#E4B86A]"
              />
              <div className="text-[12px]">
                <div className="text-[#F5F1EB] font-medium flex items-center gap-1.5">
                  <Keyboard className="w-3.5 h-3.5 text-emerald-300" />
                  Keyboard &amp; Mouse Keybinds
                </div>
                <div className="text-[#8E8579] text-[11px] mt-0.5">
                  Sensitivity, invert Y, and custom key mappings from controls.ini.
                </div>
              </div>
            </label>
          </div>
        </div>

        <div className="px-6 py-3.5 border-t border-[#F5E8D0]/10 bg-[#12100E] flex items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={onClose}
            className="px-4 py-2 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[12px] text-[#C8BFB3] cursor-pointer"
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
            className="gold-cta disabled:opacity-40 px-5 py-2 rounded-lg text-[12.5px] font-semibold cursor-pointer"
          >
            Choose File &amp; Export
          </button>
        </div>
      </div>
    </div>
  );
}
