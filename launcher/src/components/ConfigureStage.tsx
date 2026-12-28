import {
  FileDown,
  FileUp,
  Filter,
  Gamepad2,
  GitFork,
  Keyboard,
  Monitor,
  Plus,
  RefreshCw,
  RotateCcw,
  Save,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
  Sun,
  Terminal,
  Wrench,
  X,
  Zap,
} from "lucide-react";
import {
  GameSettingsIni,
  JinxConfig,
  MonitorInfo,
  RuntimeSettings,
  UnifiedPreset,
} from "../types";
import { DirtyDiffSummary, SectionModifiedCounts } from "../presets";
import { ConflictBanner, SettingConflict } from "./ConflictBanner";
import {
  ConsoleRtPanel,
  InputAudioPanel,
  PerfEnvPanel,
  StartupPanel,
  WorldFixesPanel,
} from "./ConfigurePanels";
import { ControlsPanel } from "./ControlsPanel";
import { DisplaySyncPanel, UpscalingPanel } from "./DisplayPanel";
import { GameSettingsPanel } from "./GameSettingsPanel";

export type ConfigSection =
  | "visuals"
  | "ingame"
  | "display"
  | "upscaling"
  | "world"
  | "startup"
  | "input"
  | "keybinds"
  | "memory";

interface ConfigureStageProps {
  cfg: JinxConfig;
  cfgSec: ConfigSection;
  setCfgSec: (sec: ConfigSection) => void;
  cfgSearch: string;
  setCfgSearch: (v: string) => void;
  modifiedOnly: boolean;
  setModifiedOnly: (fn: (prev: boolean) => boolean) => void;
  activeTitle: string;
  activePresetObj: UnifiedPreset | undefined;
  draftSettings: RuntimeSettings;
  baseSettings: RuntimeSettings;
  draftGs: GameSettingsIni;
  baseGs: GameSettingsIni;
  monitors: MonitorInfo[];
  modCounts: SectionModifiedCounts | null;
  dirtyDiff: DirtyDiffSummary;
  settingConflicts: SettingConflict[];
  mfgDllInstalled: boolean;
  latewarpDllInstalled: boolean;
  downloadingId: string | null;
  envKey: string;
  envVal: string;
  setEnvKey: (v: string) => void;
  setEnvVal: (v: string) => void;
  showSaveAs: boolean;
  setShowSaveAs: (v: boolean) => void;
  saveAsName: string;
  setSaveAsName: (v: string) => void;
  patchDraftSettings: (patch: Partial<RuntimeSettings>) => void;
  patchDraftGs: (patch: Partial<GameSettingsIni>) => void;
  onSyncFromIni: () => void;
  onStartImportIni: () => void;
  onExportIni: () => void;
  onRestoreBuiltinFactory: (id: string) => void;
  onApplyStaged: (mode: "fork-or-rig" | "overwrite-active" | "save-new", newName?: string) => void;
  onDiscardStaged: () => void;
  onDownloadComponent: (id: string, name: string) => void;
  onOpenLaunchPreview: () => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

const PRESET_NAV: [ConfigSection, string, typeof Sun][] = [
  ["visuals", "Console & RT", Sun],
  ["ingame", "In-Game Quality", SlidersHorizontal],
];

const RIG_NAV: [ConfigSection, string, typeof Monitor][] = [
  ["display", "Display & HDR", Monitor],
  ["upscaling", "Upscaling & FG", Zap],
  ["world", "World & Fixes", Wrench],
  ["startup", "Startup & DLC", Sparkles],
  ["input", "Input & Audio", Gamepad2],
  ["keybinds", "Keybinds", Keyboard],
  ["memory", "Perf & Env", ShieldCheck],
];

export function ConfigureStage({
  cfg,
  cfgSec,
  setCfgSec,
  cfgSearch,
  setCfgSearch,
  modifiedOnly,
  setModifiedOnly,
  activeTitle,
  activePresetObj,
  draftSettings,
  baseSettings,
  draftGs,
  baseGs,
  monitors,
  modCounts,
  dirtyDiff,
  settingConflicts,
  mfgDllInstalled,
  latewarpDllInstalled,
  downloadingId,
  envKey,
  envVal,
  setEnvKey,
  setEnvVal,
  showSaveAs,
  setShowSaveAs,
  saveAsName,
  setSaveAsName,
  patchDraftSettings,
  patchDraftGs,
  onSyncFromIni,
  onStartImportIni,
  onExportIni,
  onRestoreBuiltinFactory,
  onApplyStaged,
  onDiscardStaged,
  onDownloadComponent,
  onOpenLaunchPreview,
  notify,
}: ConfigureStageProps) {
  return (
    <div className="h-full flex overflow-hidden">
      {/* Left Sidebar Navigation */}
      <aside className="w-[204px] shrink-0 border-r border-[#F5E8D0]/[0.085] bg-[#110F0D]/88 flex flex-col justify-between p-3 overflow-y-auto">
        <div className="space-y-5">
          {/* Active Preset Mini Card */}
          <div className="rounded-xl p-3 bg-[#181511] border border-[#E4B86A]/25 space-y-2">
            <div className="flex items-center justify-between gap-1">
              <span className="text-[9.5px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
                Active Preset
              </span>
              {activePresetObj?.isBuiltin && activePresetObj.isEdited && (
                <button
                  type="button"
                  onClick={() => onRestoreBuiltinFactory(activePresetObj.id)}
                  title="Restore factory defaults"
                  className="text-[10px] text-[#E4B86A] hover:underline flex items-center gap-0.5 cursor-pointer"
                >
                  <RotateCcw className="w-2.5 h-2.5" /> Factory
                </button>
              )}
            </div>
            <div className="text-[13.5px] font-semibold text-[#FBF7F0] truncate">{activeTitle}</div>
            <div className="flex items-center gap-1.5 pt-0.5">
              <button
                type="button"
                onClick={onStartImportIni}
                className="flex-1 px-2 py-1 rounded-md bg-[#0E0D0B] hover:bg-[#231E18] border border-[#F5E8D0]/12 text-[11px] text-[#D7CFC4] flex items-center justify-center gap-1 cursor-pointer"
              >
                <FileUp className="w-3 h-3 text-[#E4B86A]" /> Import
              </button>
              <button
                type="button"
                onClick={onExportIni}
                className="flex-1 px-2 py-1 rounded-md bg-[#0E0D0B] hover:bg-[#231E18] border border-[#F5E8D0]/12 text-[11px] text-[#D7CFC4] flex items-center justify-center gap-1 cursor-pointer"
              >
                <FileDown className="w-3 h-3 text-[#E4B86A]" /> Export
              </button>
            </div>
          </div>

          {/* Group 1: Visual Preset Sections */}
          <div className="space-y-1">
            <div className="px-2.5 pb-1 flex items-center gap-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
              <span className="w-1.5 h-1.5 rounded-full bg-[#E4B86A]" />
              Visual Preset
            </div>
            {PRESET_NAV.map(([sec, label, Icon]) => {
              const active = cfgSec === sec;
              const count = modCounts ? modCounts[sec] : 0;
              return (
                <button
                  key={sec}
                  type="button"
                  onClick={() => setCfgSec(sec)}
                  className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                    active
                      ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                      : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                  }`}
                >
                  <span className="flex items-center gap-2 truncate">
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span className="truncate">{label}</span>
                  </span>
                  {count > 0 && (
                    <span
                      className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                        active ? "bg-[#0B0A09]/20 text-[#0B0A09]" : "bg-[#E4B86A]/20 text-[#F3D59B]"
                      }`}
                    >
                      {count}
                    </span>
                  )}
                </button>
              );
            })}
          </div>

          {/* Group 2: PC / Rig Preferences */}
          <div className="space-y-1">
            <div className="px-2.5 pb-1 flex items-center gap-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-emerald-300/90">
              <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
              PC / Rig Prefs
            </div>
            {RIG_NAV.map(([sec, label, Icon]) => {
              const active = cfgSec === sec;
              const count = modCounts ? modCounts[sec] : 0;
              return (
                <button
                  key={sec}
                  type="button"
                  onClick={() => setCfgSec(sec)}
                  className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                    active
                      ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                      : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                  }`}
                >
                  <span className="flex items-center gap-2 truncate">
                    <Icon className="w-3.5 h-3.5 shrink-0" />
                    <span className="truncate">{label}</span>
                  </span>
                  {count > 0 && (
                    <span
                      className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                        active ? "bg-[#0B0A09]/20 text-[#0B0A09]" : "bg-emerald-500/15 text-emerald-300"
                      }`}
                    >
                      {count}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div className="pt-3 border-t border-[#F5E8D0]/[0.07] text-[10.5px] text-[#7D756A] leading-snug px-1">
          <span className="text-[#E4B86A]">Gold</span> sections switch with presets.{" "}
          <span className="text-emerald-300">Green</span> sections stay locked to your PC.
        </div>
      </aside>

      {/* Right Pane: Sticky Filter Bar + Scrollable Settings + Floating Dirty Bar */}
      <div className="relative flex-1 flex flex-col overflow-hidden">
        <div className="px-6 py-3 border-b border-[#F5E8D0]/[0.08] bg-[#12100E]/82 backdrop-blur-md shrink-0">
          <div className="max-w-[1280px] mx-auto w-full flex flex-wrap items-center justify-between gap-3">
            <div className="relative flex-1 min-w-[200px] max-w-sm">
              <Search className="w-3.5 h-3.5 text-[#8E8579] absolute left-3 top-1/2 -translate-y-1/2" />
              <input
                type="text"
                placeholder="Filter settings (dlss, aniso, mip, idle, stereo)..."
                value={cfgSearch}
                onChange={(e) => setCfgSearch(e.target.value)}
                className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-[#0C0B09] border border-[#F5E8D0]/12 text-[12px] text-[#F5F1EB] focus:border-[#E4B86A] focus:outline-none"
              />
              {cfgSearch && (
                <button
                  type="button"
                  onClick={() => setCfgSearch("")}
                  className="absolute right-2 top-1/2 -translate-y-1/2 text-[#8E8579] hover:text-[#F5F1EB] cursor-pointer"
                >
                  <X className="w-3.5 h-3.5" />
                </button>
              )}
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <button
                type="button"
                onClick={() => setModifiedOnly((v) => !v)}
                className={`px-3 py-1.5 rounded-lg text-[11.5px] font-medium border flex items-center gap-1.5 transition-colors cursor-pointer ${
                  modifiedOnly
                    ? "bg-[#E4B86A] text-[#0B0A09] border-[#E4B86A] font-semibold"
                    : "bg-[#0C0B09] text-[#C8BFB3] border-[#F5E8D0]/12 hover:border-[#E4B86A]/40"
                }`}
              >
                <Filter className="w-3 h-3" />
                Modified Only{modCounts && modCounts.total > 0 ? ` (${modCounts.total})` : ""}
              </button>
              <button
                type="button"
                onClick={onSyncFromIni}
                title="Pull live in-game F10 changes from settings.ini"
                className="px-2.5 py-1.5 rounded-lg bg-[#0C0B09] hover:bg-[#1C1814] border border-[#F5E8D0]/12 text-[11.5px] text-[#C8BFB3] flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className="w-3 h-3 text-emerald-300" /> Sync F10
              </button>
              <button
                type="button"
                onClick={onOpenLaunchPreview}
                title="Preview exact CLI args, LARP_* env variables, and settings.ini sync"
                className="px-2.5 py-1.5 rounded-lg bg-[#0C0B09] hover:bg-[#1C1814] border border-[#E4B86A]/30 text-[11.5px] text-[#F3D59B] flex items-center gap-1.5 cursor-pointer"
              >
                <Terminal className="w-3 h-3 text-[#E4B86A]" /> Launch Preview
              </button>
            </div>
          </div>
        </div>

        <div className="flex-1 overflow-y-auto px-6 py-5 pb-24">
          <div className="@container max-w-[1280px] mx-auto w-full space-y-4">
            <ConflictBanner conflicts={settingConflicts} section={cfgSec} />

            {cfgSec === "visuals" && (
              <ConsoleRtPanel
                settings={draftSettings}
                baseline={baseSettings}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
              />
            )}

            {cfgSec === "ingame" && (
              <GameSettingsPanel
                gs={draftGs}
                baseline={baseGs}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                onChangeGs={patchDraftGs}
                onReloadIni={onSyncFromIni}
              />
            )}

            {cfgSec === "display" && (
              <DisplaySyncPanel
                settings={draftSettings}
                baseline={baseSettings}
                monitors={monitors}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
              />
            )}

            {cfgSec === "upscaling" && (
              <UpscalingPanel
                settings={draftSettings}
                baseline={baseSettings}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
                mfgDllInstalled={mfgDllInstalled}
                mfgInstalling={downloadingId === "mfg_unlocker"}
                onInstallMfg={() => onDownloadComponent("mfg_unlocker", "MFG Unlocker")}
                latewarpDllInstalled={latewarpDllInstalled}
                latewarpInstalling={downloadingId === "dlss_latewarp"}
                onInstallLatewarp={() =>
                  onDownloadComponent("dlss_latewarp", "NVIDIA Reflex 2 Frame Warp")
                }
              />
            )}

            {cfgSec === "world" && (
              <WorldFixesPanel
                settings={draftSettings}
                baseline={baseSettings}
                gs={draftGs}
                baseGs={baseGs}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
                onChangeGs={patchDraftGs}
              />
            )}

            {cfgSec === "startup" && (
              <StartupPanel
                settings={draftSettings}
                baseline={baseSettings}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
              />
            )}

            {cfgSec === "input" && (
              <InputAudioPanel
                settings={draftSettings}
                baseline={baseSettings}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
              />
            )}

            {cfgSec === "keybinds" && <ControlsPanel cfg={cfg} notify={notify} />}

            {cfgSec === "memory" && (
              <PerfEnvPanel
                settings={draftSettings}
                baseline={baseSettings}
                search={cfgSearch}
                modifiedOnly={modifiedOnly}
                updateSettings={patchDraftSettings}
                envKey={envKey}
                envVal={envVal}
                setEnvKey={setEnvKey}
                setEnvVal={setEnvVal}
              />
            )}
          </div>
        </div>

        {/* Floating Staged Dirty Bar */}
        {dirtyDiff.total > 0 && (
          <div className="absolute bottom-4 left-6 right-6 z-30">
            <div className="max-w-[1280px] mx-auto rounded-xl px-4 py-3 bg-[#1B1611]/95 backdrop-blur-xl border border-[#E4B86A]/55 shadow-[0_14px_36px_-8px_rgba(0,0,0,0.85)] flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 text-[12.5px]">
                <span className="w-2 h-2 rounded-full bg-[#E4B86A] animate-pulse" />
                <span className="font-medium text-[#F5F1EB]">
                  {dirtyDiff.total} unsaved change{dirtyDiff.total > 1 ? "s" : ""}
                </span>
                <span className="text-[11px] font-mono text-[#A39A8E]">
                  {[
                    dirtyDiff.visualCount > 0 ? `${dirtyDiff.visualCount} preset` : "",
                    dirtyDiff.rigCount > 0 ? `${dirtyDiff.rigCount} rig` : "",
                  ]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>

              {showSaveAs ? (
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    autoFocus
                    placeholder="New preset name..."
                    value={saveAsName}
                    onChange={(e) => setSaveAsName(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && saveAsName.trim()) {
                        onApplyStaged("save-new", saveAsName);
                      } else if (e.key === "Escape") {
                        setShowSaveAs(false);
                      }
                    }}
                    className="w-44 px-2.5 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#E4B86A]/45 text-[12px] text-[#F5F1EB] focus:outline-none"
                  />
                  <button
                    type="button"
                    disabled={!saveAsName.trim()}
                    onClick={() => onApplyStaged("save-new", saveAsName)}
                    className="gold-cta disabled:opacity-40 px-3.5 py-1.5 rounded-lg text-[12px] font-semibold cursor-pointer"
                  >
                    Save
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowSaveAs(false)}
                    className="px-2.5 py-1.5 rounded-lg bg-[#14120F] border border-[#F5E8D0]/12 text-[12px] text-[#A39A8E] cursor-pointer"
                  >
                    Cancel
                  </button>
                </div>
              ) : (
                <div className="flex items-center gap-2 flex-wrap">
                  <button
                    type="button"
                    onClick={onDiscardStaged}
                    className="px-3 py-1.5 rounded-lg bg-[#14120F] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[12px] text-[#C8BFB3] cursor-pointer"
                  >
                    Discard
                  </button>

                  {dirtyDiff.visualCount > 0 ? (
                    <>
                      <button
                        type="button"
                        onClick={() => {
                          setSaveAsName("");
                          setShowSaveAs(true);
                        }}
                        className="px-3 py-1.5 rounded-lg bg-[#14120F] hover:bg-[#24201B] border border-[#E4B86A]/35 text-[12px] text-[#F3D59B] flex items-center gap-1 cursor-pointer"
                      >
                        <Plus className="w-3.5 h-3.5" /> Save as New
                      </button>
                      {cfg.activeProfile !== "custom" && (
                        <button
                          type="button"
                          onClick={() => onApplyStaged("overwrite-active")}
                          className="px-3 py-1.5 rounded-lg bg-[#E4B86A]/20 hover:bg-[#E4B86A]/30 border border-[#E4B86A]/50 text-[12px] text-[#F3D59B] font-medium flex items-center gap-1 cursor-pointer"
                        >
                          <Save className="w-3.5 h-3.5" /> Update &ldquo;{activeTitle}&rdquo;
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => onApplyStaged("fork-or-rig")}
                        className="gold-cta px-4 py-1.5 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                      >
                        <GitFork className="w-3.5 h-3.5" />
                        {cfg.activeProfile === "custom" ? "Apply" : "Apply as Custom"}
                      </button>
                    </>
                  ) : (
                    <button
                      type="button"
                      onClick={() => onApplyStaged("fork-or-rig")}
                      className="gold-cta px-4 py-1.5 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                    >
                      <Save className="w-3.5 h-3.5" /> Apply Rig Changes
                    </button>
                  )}
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
