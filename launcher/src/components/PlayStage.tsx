import {
  Activity,
  AlertTriangle,
  ArrowUpRight,
  Check,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  GitFork,
  GripVertical,
  Image as ImageIcon,
  Pencil,
  Play,
  Plus,
  RotateCcw,
  Save,
  ShieldAlert,
  SlidersHorizontal,
  Sparkles,
  Square,
  Terminal,
  Wand2,
  X,
} from "lucide-react";
import {
  ActiveSaveSummary,
  ActiveSessionInfo,
  DiscoveredSaveSource,
  JinxConfig,
  LiveSessionMetrics,
  ModEntry,
  RuntimeComponent,
  SystemStatus,
  TelemetrySummary,
  TrimAction,
  UnifiedPreset,
  ViseItem,
  VramEstimate,
} from "../types";
import { VramFitBar } from "./VramFitBar";
import { type TabId } from "./TopBar";

interface PlayStageProps {
  cfg: JinxConfig;
  status: SystemStatus | null;
  ready: boolean;
  heroUrl: string | null;
  session: ActiveSessionInfo;
  sessionElapsedSec: number;
  liveMetrics: LiveSessionMetrics;
  telemetry: TelemetrySummary | null;
  activeSave: ActiveSaveSummary | null;
  hasBetterExternalSave: boolean;
  recommendedExternalSave: DiscoveredSaveSource | null;
  quickImportingSave: boolean;
  missingRequiredDlls: RuntimeComponent[];
  mods: ModEntry[];
  viseItems: ViseItem[];
  vramFit: VramEstimate | null;
  canUndoTrim: boolean;
  dirtyTotal: number;
  busy: string | null;
  activeTitle: string;
  activeTag: string;
  activeSummary: string;
  allPresets: UnifiedPreset[];
  customBaseObj: UnifiedPreset | undefined;
  dragPresetId: string | null;
  dragOverId: string | null;
  renamingId: string | null;
  renameText: string;
  setDragPresetId: (id: string | null) => void;
  setDragOverId: (id: string | null) => void;
  setRenamingId: (id: string | null) => void;
  setRenameText: (val: string) => void;
  onNavigate: (tab: TabId, sub?: string) => void;
  onLaunch: () => void;
  onLaunchSafeMode: () => void;
  onOpenLaunchPreview: () => void;
  onFocusGame: () => void;
  onStopGame: () => void;
  onToggleAutoExit: (checked: boolean) => void;
  onPickHero: () => void;
  onQuickImportBestSave: () => void;
  onApplyTrim: (action: TrimAction) => void;
  onUndoTrim: () => void;
  onAutoTuneGpu: () => void;
  onStartImportIni: () => void;
  onActivatePreset: (id: string) => void;
  onReorderPresets: (fromId: string, toId: string) => void;
  onCommitRenamePreset: (id: string, isBuiltin: boolean, name: string) => void;
  onRestoreBuiltinFactory: (id: string) => void;
  onDeleteUserPreset: (id: string, name: string) => void;
}

function formatDuration(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function PlayStage({
  cfg,
  status,
  ready,
  heroUrl,
  session,
  sessionElapsedSec,
  liveMetrics,
  telemetry,
  activeSave,
  hasBetterExternalSave,
  recommendedExternalSave,
  quickImportingSave,
  missingRequiredDlls,
  mods,
  viseItems,
  vramFit,
  canUndoTrim,
  dirtyTotal,
  busy,
  activeTitle,
  activeTag,
  activeSummary,
  allPresets,
  customBaseObj,
  dragPresetId,
  dragOverId,
  renamingId,
  renameText,
  setDragPresetId,
  setDragOverId,
  setRenamingId,
  setRenameText,
  onNavigate,
  onLaunch,
  onLaunchSafeMode,
  onOpenLaunchPreview,
  onFocusGame,
  onStopGame,
  onToggleAutoExit,
  onPickHero,
  onQuickImportBestSave,
  onApplyTrim,
  onUndoTrim,
  onAutoTuneGpu,
  onStartImportIni,
  onActivatePreset,
  onReorderPresets,
  onCommitRenamePreset,
  onRestoreBuiltinFactory,
  onDeleteUserPreset,
}: PlayStageProps) {
  const s = cfg.settings;
  const specLine = [
    activeTag,
    s.consoleTarget.toUpperCase(),
    s.resolution === "default" ? "AUTO RES" : s.resolution.toUpperCase(),
    s.upscaler.toUpperCase(),
    s.frameGen && s.frameGen !== "off" && s.frameGen !== "default"
      ? `FG ${s.frameGen.toUpperCase()}`
      : null,
    s.fpsCap === "menu" ? "MENU FPS" : `${s.fpsCap} FPS`,
  ]
    .filter(Boolean)
    .join(" · ");

  const renderPrimaryActions = (alignEnd = false) => (
    <div className={`flex flex-col ${alignEnd ? "items-end" : "items-start"} gap-2.5`}>
      <div className="flex flex-wrap items-center gap-2.5">
        {session.running ? (
          <>
            <button
              type="button"
              onClick={onFocusGame}
              className="gold-cta px-6 py-3.5 rounded-xl text-[14px] font-semibold tracking-wide flex items-center gap-2 cursor-pointer"
            >
              <ExternalLink className="w-4 h-4" />
              FOCUS ({formatDuration(sessionElapsedSec)})
            </button>
            <button
              type="button"
              disabled={busy === "stop"}
              onClick={onStopGame}
              className="px-4 py-3.5 rounded-xl bg-rose-950/70 hover:bg-rose-900/80 border border-rose-400/40 text-rose-200 text-[13.5px] font-semibold flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              {busy === "stop" ? "STOPPING..." : "STOP"}
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              disabled={!ready || busy === "launch"}
              onClick={onLaunch}
              className="gold-cta disabled:opacity-40 disabled:cursor-not-allowed px-8 py-3.5 rounded-xl text-[15px] font-semibold tracking-wide flex items-center gap-2.5 cursor-pointer"
            >
              <Play className="w-4 h-4 fill-[#0B0A09]" />
              {busy === "launch"
                ? "LAUNCHING..."
                : dirtyTotal > 0
                  ? `APPLY & LAUNCH (${dirtyTotal})`
                  : "PLAY"}
            </button>
            <button
              type="button"
              onClick={onOpenLaunchPreview}
              title="Inspect exact CLI args, resolved LARP_* env variables, and settings.ini sync"
              className="px-3.5 py-3.5 rounded-xl noir-surface-2 hover:border-[#E4B86A]/45 text-[#E7DFD3] hover:text-[#FBF7F0] text-[12.5px] font-medium flex items-center gap-1.5 cursor-pointer transition-colors"
            >
              <Terminal className="w-4 h-4 text-[#E4B86A]" />
              <span className="hidden sm:inline">Preview</span>
            </button>
          </>
        )}
      </div>

      <label className="flex items-center gap-2 text-[12px] text-[#A39A8E] cursor-pointer">
        <input
          type="checkbox"
          checked={cfg.autoExitOnLaunch}
          onChange={(e) => onToggleAutoExit(e.target.checked)}
          className="accent-[#E4B86A]"
        />
        Auto-exit on launch (0 MB in-game)
      </label>
    </div>
  );

  return (
    <div className="h-full overflow-y-auto px-6 sm:px-8 py-5">
      <div className="max-w-[1280px] mx-auto min-h-full flex flex-col justify-between gap-5">
        {/* Top Status Rail */}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <span
              className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium border backdrop-blur-md ${
                ready
                  ? "bg-emerald-500/10 border-emerald-400/25 text-emerald-300"
                  : "bg-amber-500/10 border-amber-400/30 text-amber-300"
              }`}
            >
              {ready ? <CheckCircle2 className="w-3.5 h-3.5" /> : <AlertTriangle className="w-3.5 h-3.5" />}
              {ready ? `${status?.runtimeExeName} · Ready` : "Configure paths in Settings"}
            </span>

            {missingRequiredDlls.length > 0 && (
              <button
                type="button"
                onClick={() => onNavigate("settings", "dlls")}
                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium bg-amber-500/15 border border-amber-400/35 text-amber-200 hover:bg-amber-500/25 backdrop-blur-md transition-colors cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                Install {missingRequiredDlls.length} Required DLL{missingRequiredDlls.length > 1 ? "s" : ""}
              </button>
            )}

            {telemetry?.fpsEstimate && !session.running && (
              <button
                type="button"
                onClick={() => onNavigate("telemetry", "charts")}
                className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-[11.5px] font-mono noir-pill text-[#E4B86A] hover:border-[#E4B86A]/55 transition-colors cursor-pointer"
              >
                <span>Last: {telemetry.fpsEstimate.toFixed(1)} FPS</span>
                <span className="text-[#8E8579]">·</span>
                <span>{telemetry.gapMs?.toFixed(1)} ms</span>
                <ArrowUpRight className="w-3 h-3" />
              </button>
            )}

            {activeSave?.hasSaves ? (
              <button
                type="button"
                onClick={() => onNavigate("library", "saves")}
                title={`Active Save · ${activeSave.bestMission} (${activeSave.maxCompletionPct}%) · ${activeSave.slotCount} slots · ${activeSave.latestFormatted}`}
                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] noir-pill hover:border-[#E4B86A]/50 text-[#E7DFD3] transition-colors cursor-pointer max-w-[280px]"
              >
                <Save className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
                <span className="truncate">{activeSave.bestMission}</span>
                <span className="text-[#8E8579]">·</span>
                <span className="font-mono text-[#E4B86A] shrink-0">{activeSave.maxCompletionPct}%</span>
                {hasBetterExternalSave && (
                  <span
                    title="A newer or further-progressed save was found on this PC"
                    className="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0"
                  />
                )}
              </button>
            ) : recommendedExternalSave ? (
              <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11.5px] bg-[#241C12]/90 border border-[#E4B86A]/45 text-[#F3D59B] backdrop-blur-md">
                <Sparkles className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
                <span className="truncate max-w-[200px]">
                  Save found: {recommendedExternalSave.bestSlot?.displayMission ?? recommendedExternalSave.sourceLabel} (
                  {recommendedExternalSave.maxCompletionPct}%)
                </span>
                <button
                  type="button"
                  disabled={quickImportingSave}
                  onClick={onQuickImportBestSave}
                  className="px-2 py-0.5 rounded-full bg-[#E4B86A] text-[#0B0A09] text-[10.5px] font-semibold hover:bg-[#ECC57C] cursor-pointer disabled:opacity-50"
                >
                  {quickImportingSave ? "Importing..." : "Use Best"}
                </button>
                <button
                  type="button"
                  onClick={() => onNavigate("library", "saves")}
                  className="text-[10.5px] text-[#C8BFB3] hover:text-white px-1 cursor-pointer"
                >
                  All
                </button>
              </div>
            ) : null}
          </div>

          <button
            type="button"
            onClick={onPickHero}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] text-[#C8BFB3] hover:text-[#F5F1EB] noir-pill hover:border-[#E4B86A]/40 transition-colors cursor-pointer"
          >
            <ImageIcon className="w-3.5 h-3.5 text-[#E4B86A]" />
            {heroUrl ? "Change Backdrop" : "Set Hero Artwork"}
          </button>
        </div>

        {/* Live Session HUD Banner when game is running */}
        {session.running && (
          <div className="noir-panel rounded-2xl px-4 py-3 border-emerald-400/35 bg-gradient-to-r from-emerald-950/30 via-[#161411]/90 to-[#14120F]/90 flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-4 min-w-0">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                <span className="text-[12px] font-mono uppercase tracking-[0.14em] text-emerald-300 font-semibold">
                  {session.safeMode ? "Safe Session" : "Live Session"} · {formatDuration(sessionElapsedSec)}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-3 text-[12px] font-mono tabular-nums text-[#EFEAE2]">
                <span>
                  <span className="text-[#8E8579]">FPS </span>
                  <span className="text-[#F3D59B] font-semibold">
                    {(liveMetrics.fps ?? telemetry?.fpsEstimate)?.toFixed(1) ?? "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#8E8579]">GPU </span>
                  <span className="text-emerald-300">
                    {liveMetrics.gpuBusyPct != null ? `${liveMetrics.gpuBusyPct.toFixed(0)}%` : "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#8E8579]">Prep </span>
                  <span>{liveMetrics.prepMs != null ? `${liveMetrics.prepMs.toFixed(1)} ms` : "—"}</span>
                </span>
                <span>
                  <span className="text-[#8E8579]">Draws </span>
                  <span>
                    {liveMetrics.drawsPerFrame != null ? liveMetrics.drawsPerFrame.toLocaleString() : "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#8E8579]">VRAM </span>
                  <span className="text-[#E4B86A]">
                    {liveMetrics.vramUsedMb && liveMetrics.vramBudgetMb
                      ? `${liveMetrics.vramUsedMb} / ${liveMetrics.vramBudgetMb} MB`
                      : liveMetrics.vramText ?? telemetry?.vramText ?? "—"}
                  </span>
                </span>
              </div>
            </div>
            <button
              type="button"
              onClick={() => onNavigate("telemetry", "charts")}
              className="px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-400/35 text-[11.5px] font-medium text-emerald-200 flex items-center gap-1.5 cursor-pointer"
            >
              <Activity className="w-3.5 h-3.5" /> Live Telemetry
            </button>
          </div>
        )}

        {/* Main Center Stage */}
        {!heroUrl ? (
          <div className="grid grid-cols-1 lg:grid-cols-[minmax(0,1fr)_360px] gap-6 items-end my-auto py-2">
            <div className="space-y-4 min-w-0">
              <div className="space-y-2 max-w-[680px]">
                <div className="text-[11px] font-mono uppercase tracking-[0.2em] text-[#E4B86A]">
                  {specLine}
                </div>
                <h1 className="text-[40px] sm:text-[48px] leading-[1.03] font-semibold tracking-tight text-[#FBF7F0]">
                  {activeTitle}
                </h1>
                <p className="text-[13.5px] text-[#B8AFA3] leading-relaxed">{activeSummary}</p>
              </div>
              <div className="pt-1">{renderPrimaryActions(false)}</div>
            </div>

            {/* Right Column: Rig & Session Snapshot */}
            <aside className="noir-panel rounded-2xl p-4 space-y-3 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-mono uppercase tracking-[0.18em] text-[#E4B86A]">
                  Rig &amp; Session
                </span>
                <div className="flex items-center gap-1.5">
                  {!session.running && ready && (
                    <button
                      type="button"
                      onClick={onLaunchSafeMode}
                      title="Launch Safe Mode (RT/FG/VISE off, -512 MB VRAM, DRED on)"
                      className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-[10.5px] text-amber-200 hover:bg-amber-500/15 bg-[#0C0B09]/70 border border-amber-400/25 transition-colors cursor-pointer"
                    >
                      <ShieldAlert className="w-3 h-3 text-amber-300" />
                      Safe
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => onNavigate("configure")}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-[#C8BFB3] hover:text-[#F5F1EB] bg-[#F5E8D0]/[0.04] hover:bg-[#F5E8D0]/[0.09] border border-[#F5E8D0]/10 transition-colors cursor-pointer"
                  >
                    <SlidersHorizontal className="w-3 h-3 text-[#E4B86A]" />
                    Configure
                  </button>
                </div>
              </div>

              {/* Hardware & Runtime Identity */}
              <div className="noir-surface-1 rounded-xl p-3 space-y-1.5">
                <div className="flex items-center gap-2 min-w-0">
                  <Cpu className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
                  <span className="text-[12.5px] font-medium text-[#F5F1EB] truncate">
                    {status?.gpuName || "Detecting GPU..."}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 text-[10.5px] font-mono text-[#8E8579]">
                  <span className="truncate">{status?.runtimeExeName || "Runtime not detected"}</span>
                  <span className="shrink-0 text-[#A39A8E]">
                    {status?.runtimeSha256Short ? `#${status.runtimeSha256Short}` : "—"}
                    {status && status.cacheSizeMb > 0 ? ` · ${status.cacheSizeMb.toFixed(0)}M cache` : ""}
                  </span>
                </div>
              </div>

              {/* Active Save Mini-Block */}
              {activeSave?.hasSaves ? (
                <button
                  type="button"
                  onClick={() => onNavigate("library", "saves")}
                  className="w-full text-left noir-surface-1 hover:bg-[#191511]/90 hover:border-[#E4B86A]/40 rounded-xl p-3 space-y-2 transition-colors cursor-pointer"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[#E7DFD3] min-w-0">
                      <Save className="w-3 h-3 text-[#E4B86A] shrink-0" />
                      <span className="truncate">{activeSave.bestMission}</span>
                    </span>
                    <span className="text-[11px] font-mono text-[#E4B86A] shrink-0">
                      {activeSave.maxCompletionPct}%
                    </span>
                  </div>
                  <div className="h-1.5 w-full rounded-full bg-[#1C1814] overflow-hidden">
                    <div
                      className="h-full rounded-full bg-gradient-to-r from-[#B9822E] to-[#F3D59B]"
                      style={{ width: `${Math.max(2, Math.min(100, activeSave.maxCompletionPct))}%` }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-[10px] font-mono text-[#8E8579]">
                    <span>
                      {activeSave.slotCount} slot{activeSave.slotCount === 1 ? "" : "s"}
                    </span>
                    <span className="inline-flex items-center gap-0.5 text-[#A39A8E]">
                      Saves <ArrowUpRight className="w-2.5 h-2.5" />
                    </span>
                  </div>
                </button>
              ) : recommendedExternalSave ? (
                <button
                  type="button"
                  onClick={() => onNavigate("library", "saves")}
                  className="w-full text-left rounded-xl bg-[#241C12]/70 hover:bg-[#2E2316]/85 border border-[#E4B86A]/35 p-3 space-y-1 transition-colors cursor-pointer"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[#F3D59B] min-w-0">
                      <Sparkles className="w-3 h-3 text-[#E4B86A] shrink-0" />
                      <span className="truncate">External save found</span>
                    </span>
                    <span className="text-[10.5px] font-mono text-[#E4B86A] shrink-0">
                      {recommendedExternalSave.maxCompletionPct}%
                    </span>
                  </div>
                  <div className="text-[10.5px] text-[#C8BFB3] truncate">
                    {recommendedExternalSave.bestSlot?.displayMission ?? recommendedExternalSave.sourceLabel}
                  </div>
                </button>
              ) : (
                <div className="noir-surface-1 rounded-xl p-3 flex items-center justify-between gap-2 text-[11px] text-[#8E8579]">
                  <span className="inline-flex items-center gap-1.5">
                    <Save className="w-3 h-3 text-[#6E675D]" />
                    No active saves yet
                  </span>
                  <button
                    type="button"
                    onClick={() => onNavigate("library", "saves")}
                    className="text-[10.5px] font-mono text-[#A39A8E] hover:text-[#F3D59B] cursor-pointer"
                  >
                    Manage
                  </button>
                </div>
              )}

              {/* Last Telemetry & Mods Mini-Grid */}
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => onNavigate("telemetry", "charts")}
                  className="text-left noir-kpi rounded-xl p-2.5 space-y-0.5 cursor-pointer min-w-0"
                >
                  <div className="text-[9.5px] font-mono uppercase tracking-[0.12em] text-[#8E8579]">
                    Last Telemetry
                  </div>
                  {telemetry?.fpsEstimate ? (
                    <>
                      <div className="text-[13px] font-mono font-semibold text-[#F5F1EB] truncate">
                        {telemetry.fpsEstimate.toFixed(1)} FPS
                      </div>
                      <div className="text-[10px] font-mono text-[#E4B86A] truncate">
                        {telemetry.gapMs != null ? `${telemetry.gapMs.toFixed(1)} ms gap` : "View charts"}
                      </div>
                    </>
                  ) : (
                    <>
                      <div className="text-[12px] font-medium text-[#C8BFB3]">No run yet</div>
                      <div className="text-[10px] font-mono text-[#8E8579]">Open analyzer</div>
                    </>
                  )}
                </button>

                <button
                  type="button"
                  onClick={() => onNavigate("library", "mods")}
                  className="text-left noir-kpi rounded-xl p-2.5 space-y-0.5 cursor-pointer min-w-0"
                >
                  <div className="text-[9.5px] font-mono uppercase tracking-[0.12em] text-[#8E8579]">
                    Mods &amp; VISE
                  </div>
                  <div className="text-[12px] font-mono font-semibold text-[#F5F1EB] truncate">
                    {mods.filter((m) => m.enabled).length} loaders
                  </div>
                  <div className="text-[10px] font-mono text-[#A39A8E] truncate">
                    {viseItems.filter((v) => v.enabled).length} VISE enabled
                  </div>
                </button>
              </div>
            </aside>
          </div>
        ) : (
          <div className="flex-1 min-h-[120px]" />
        )}

        {/* Bottom Dock: Optional Hero Title + VRAM Fit + Preset Dock */}
        <div className="space-y-4">
          {heroUrl && (
            <div className="flex flex-wrap items-end justify-between gap-6">
              <div className="space-y-2 max-w-[640px] min-w-0">
                <div className="text-[11px] font-mono uppercase tracking-[0.2em] text-[#E4B86A]">
                  {specLine}
                </div>
                <h1 className="text-[40px] sm:text-[46px] leading-[1.04] font-semibold tracking-tight text-[#FBF7F0]">
                  {activeTitle}
                </h1>
                <p className="text-[13.5px] text-[#B8AFA3] leading-relaxed">{activeSummary}</p>
              </div>
              <div className="shrink-0">{renderPrimaryActions(true)}</div>
            </div>
          )}

          <VramFitBar
            compact
            estimate={vramFit}
            onApplyTrim={onApplyTrim}
            canUndoTrim={canUndoTrim}
            onUndoTrim={onUndoTrim}
          />

          {/* Unified Draggable Preset Dock */}
          <div className="space-y-2 pt-1">
            <div className="flex flex-wrap items-center justify-between gap-2 px-0.5">
              <span className="text-[10.5px] font-mono uppercase tracking-[0.18em] text-[#8E8579]">
                Visual &amp; Console Presets · Your PC/DLSS/Monitor settings stay untouched
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={onAutoTuneGpu}
                  title="Detect GPU via DXGI and apply calibrated console target, upscaler, and VRAM settings"
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-emerald-300 bg-emerald-500/12 border border-emerald-400/30 hover:bg-emerald-500/20 cursor-pointer transition-colors"
                >
                  <Wand2 className="w-3 h-3" /> Recommend for My GPU
                </button>
                <button
                  type="button"
                  onClick={onStartImportIni}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-[#F3D59B] bg-[#191510]/85 border border-[#E4B86A]/30 hover:bg-[#241E16] cursor-pointer transition-colors"
                >
                  <Plus className="w-3 h-3" /> Import Preset
                </button>
              </div>
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 xl:grid-cols-6 gap-2.5">
              {allPresets.map((prof) => {
                const selected = cfg.activeProfile === prof.id;
                const isDragTarget = dragOverId === prof.id && dragPresetId && dragPresetId !== prof.id;
                const isRenaming = renamingId === prof.id;
                return (
                  <div
                    key={prof.id}
                    draggable={!isRenaming}
                    onDragStart={(e) => {
                      setDragPresetId(prof.id);
                      e.dataTransfer.effectAllowed = "move";
                    }}
                    onDragOver={(e) => {
                      e.preventDefault();
                      if (dragOverId !== prof.id) setDragOverId(prof.id);
                    }}
                    onDragLeave={() => {
                      if (dragOverId === prof.id) setDragOverId(null);
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      if (dragPresetId) onReorderPresets(dragPresetId, prof.id);
                      setDragPresetId(null);
                      setDragOverId(null);
                    }}
                    onDragEnd={() => {
                      setDragPresetId(null);
                      setDragOverId(null);
                    }}
                    onClick={() => {
                      if (!isRenaming) onActivatePreset(prof.id);
                    }}
                    className={`group relative min-w-0 rounded-xl p-3 transition-all cursor-pointer backdrop-blur-xl ${
                      isDragTarget
                        ? "ring-2 ring-[#E4B86A] scale-[1.02] bg-[#262018]"
                        : selected
                          ? "bg-[#231E18]/92 border border-[#E4B86A]/70 shadow-[0_8px_24px_-8px_rgba(228,184,106,0.35)]"
                          : "bg-[#14120F]/72 border border-[#F5E8D0]/[0.09] hover:border-[#F5E8D0]/25 hover:bg-[#1B1814]/82"
                    } ${dragPresetId === prof.id ? "opacity-55" : ""}`}
                  >
                    <div className="flex items-center justify-between gap-1">
                      <div className="flex items-center gap-1 min-w-0 flex-1">
                        <GripVertical className="w-3 h-3 text-[#6E675D] opacity-0 group-hover:opacity-100 cursor-grab shrink-0 transition-opacity" />
                        {isRenaming ? (
                          <input
                            type="text"
                            autoFocus
                            value={renameText}
                            onClick={(e) => e.stopPropagation()}
                            onChange={(e) => setRenameText(e.target.value)}
                            onKeyDown={(e) => {
                              if (e.key === "Enter") {
                                onCommitRenamePreset(prof.id, prof.isBuiltin, renameText);
                              } else if (e.key === "Escape") {
                                setRenamingId(null);
                              }
                            }}
                            onBlur={() => onCommitRenamePreset(prof.id, prof.isBuiltin, renameText)}
                            className="w-full px-1.5 py-0.5 rounded bg-[#0C0B09] border border-[#E4B86A]/60 text-[12px] text-[#F5F1EB] focus:outline-none"
                          />
                        ) : (
                          <span
                            className={`text-[13px] font-semibold truncate ${
                              selected ? "text-[#F3D59B]" : "text-[#F5F1EB]"
                            }`}
                          >
                            {prof.name}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-0.5 shrink-0">
                        {isRenaming ? (
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onCommitRenamePreset(prof.id, prof.isBuiltin, renameText);
                            }}
                            className="p-0.5 rounded text-emerald-300 hover:bg-emerald-500/20 cursor-pointer"
                          >
                            <Check className="w-3 h-3" />
                          </button>
                        ) : (
                          <button
                            type="button"
                            title="Rename preset"
                            onClick={(e) => {
                              e.stopPropagation();
                              setRenamingId(prof.id);
                              setRenameText(prof.name);
                            }}
                            className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#8E8579] hover:text-[#F3D59B] cursor-pointer transition-opacity"
                          >
                            <Pencil className="w-2.5 h-2.5" />
                          </button>
                        )}
                        {prof.isBuiltin && prof.isEdited && (
                          <button
                            type="button"
                            title="Restore factory defaults"
                            onClick={(e) => {
                              e.stopPropagation();
                              onRestoreBuiltinFactory(prof.id);
                            }}
                            className="p-0.5 rounded text-[#E4B86A] hover:bg-[#E4B86A]/20 cursor-pointer"
                          >
                            <RotateCcw className="w-3 h-3" />
                          </button>
                        )}
                        {!prof.isBuiltin && (
                          <button
                            type="button"
                            title={`Delete "${prof.name}"`}
                            onClick={(e) => {
                              e.stopPropagation();
                              onDeleteUserPreset(prof.id, prof.name);
                            }}
                            className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#8E8579] hover:text-rose-300 cursor-pointer transition-opacity"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        )}
                      </div>
                    </div>
                    <div className="flex items-center justify-between gap-1.5 mt-1 pl-4">
                      <span className="text-[10px] font-mono text-[#8E8579] truncate">{prof.vram}</span>
                      <span className="text-[9.5px] font-mono uppercase text-[#A39A8E]">
                        {prof.visuals.consoleTarget === "series-s" ? "S" : "X"}
                        {prof.isEdited ? " · Edited" : !prof.isBuiltin ? " · User" : ""}
                      </span>
                    </div>
                  </div>
                );
              })}

              {cfg.activeProfile === "custom" && (
                <div className="min-w-0 rounded-xl p-3 bg-[#231E18]/92 border border-[#E4B86A]/70 shadow-[0_8px_24px_-8px_rgba(228,184,106,0.35)]">
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[13px] font-semibold text-[#F3D59B] truncate">Custom</span>
                    <GitFork className="w-3 h-3 text-[#E4B86A] shrink-0" />
                  </div>
                  <div className="text-[10px] font-mono text-[#A39A8E] mt-1 truncate">
                    {customBaseObj ? `From ${customBaseObj.name}` : "Forked"}
                  </div>
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
