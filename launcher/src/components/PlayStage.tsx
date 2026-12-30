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
  Loader2,
  Package,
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
  NativeProgressEvent,
  NativeStatus,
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
  nativeStatus: NativeStatus | null;
  nativeProgress: NativeProgressEvent | null;
  preparingNative: boolean;
  onSetEngineMode: (mode: "classic" | "native") => void;
  onToggleNativeNoMods: (checked: boolean) => void;
  onPrepareNative: () => void;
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
  nativeStatus,
  nativeProgress,
  preparingNative,
  onSetEngineMode,
  onToggleNativeNoMods,
  onPrepareNative,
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
  const isNative = s.engineMode === "native";
  const specLine = [
    isNative ? "NATIVE" : null,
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

  const nativePct =
    nativeProgress && nativeProgress.total > 0
      ? Math.max(0, Math.min(100, Math.round((nativeProgress.done / nativeProgress.total) * 100)))
      : null;

  const renderEngineControls = (alignEnd = false) => (
    <div className={`flex flex-col ${alignEnd ? "items-end" : "items-start"} gap-2 w-full max-w-[560px]`}>
      <div className={`flex flex-wrap items-center gap-2 ${alignEnd ? "justify-end" : "justify-start"}`}>
        <span className="text-[10.5px] font-mono uppercase tracking-[0.14em] text-[#71717A]">
          Engine
        </span>
        <div
          role="group"
          aria-label="Engine mode"
          className="inline-flex rounded-xl p-0.5 bg-[#0C0C10]/90 border border-white/[0.12] backdrop-blur-md"
        >
          <button
            type="button"
            disabled={session.running || preparingNative}
            onClick={() => onSetEngineMode("classic")}
            className={`px-3 py-1 rounded-lg text-[11.5px] font-medium transition-colors cursor-pointer disabled:opacity-50 ${
              !isNative
                ? "bg-[#F4F4F6] text-[#09090B] font-semibold"
                : "text-[#A1A1AA] hover:text-[#F4F4F6]"
            }`}
          >
            Classic (Larp)
          </button>
          <button
            type="button"
            disabled={session.running || preparingNative}
            onClick={() => onSetEngineMode("native")}
            className={`px-3 py-1 rounded-lg text-[11.5px] font-medium transition-colors cursor-pointer disabled:opacity-50 ${
              isNative
                ? "bg-[var(--accent)] text-[var(--cta-ink)] font-semibold"
                : "text-[#A1A1AA] hover:text-[#F4F4F6]"
            }`}
          >
            Native (Hustler)
          </button>
        </div>
      </div>

      {isNative && (
        <div className="w-full carbon-surface-1 rounded-xl p-3 space-y-2.5 text-left border border-white/[0.09]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1.5 min-w-0 text-[11.5px]">
              {nativeStatus?.readyToPlay ? (
                <>
                  <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                  <span className="font-mono text-emerald-300 truncate">
                    Ready · render.pack {nativeStatus.packSizeMb.toFixed(0)} MB
                    {nativeStatus.rawPackReady ? ` · raw ${nativeStatus.rawPackSizeMb.toFixed(0)} MB` : ""}
                    {nativeStatus.morePackReady ? " · more" : ""}
                  </span>
                </>
              ) : (
                <>
                  <AlertTriangle className="w-3.5 h-3.5 text-amber-300 shrink-0" />
                  <span className="text-amber-200 truncate">
                    Setup Needed:{" "}
                    {nativeStatus && nativeStatus.missingSummary.length > 0
                      ? nativeStatus.missingSummary.join(", ")
                      : "checking native runtime..."}
                  </span>
                </>
              )}
            </div>

            <button
              type="button"
              disabled={preparingNative || session.running || !status?.gameReady}
              onClick={onPrepareNative}
              className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg bg-[var(--accent-soft)] hover:bg-[var(--accent)] hover:text-[var(--cta-ink)] border border-[var(--accent-border)] text-[var(--accent-hi)] text-[11px] font-semibold transition-colors cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed shrink-0"
            >
              {preparingNative ? (
                <Loader2 className="w-3 h-3 animate-spin" />
              ) : (
                <Package className="w-3 h-3" />
              )}
              {preparingNative
                ? "Building..."
                : nativeStatus?.readyToPlay
                  ? "Update Native Pack"
                  : "Build Native Pack"}
            </button>
          </div>

          {preparingNative && nativeProgress && (
            <div className="space-y-1">
              <div className="flex items-center justify-between gap-2 text-[10.5px] font-mono text-[#A1A1AA]">
                <span className="truncate">{nativeProgress.message}</span>
                {nativePct !== null && (
                  <span className="text-[var(--accent-hi)] shrink-0">{nativePct}%</span>
                )}
              </div>
              <div className="h-1.5 w-full rounded-full bg-[#0C0C10] overflow-hidden">
                <div
                  className="h-full rounded-full transition-all duration-150"
                  style={{
                    width: `${nativePct ?? 20}%`,
                    background: "var(--accent)",
                  }}
                />
              </div>
            </div>
          )}

          <div className="flex flex-wrap items-center justify-between gap-2 pt-0.5 border-t border-white/[0.06]">
            <button
              type="button"
              role="switch"
              aria-checked={s.nativeNoMods}
              onClick={() => onToggleNativeNoMods(!s.nativeNoMods)}
              className="inline-flex items-center gap-2 text-[11px] text-[#D4D4D8] hover:text-[#F4F4F6] cursor-pointer transition-colors"
            >
              <span
                className={`relative w-7 h-[15px] rounded-full transition-colors border ${
                  s.nativeNoMods
                    ? "bg-[var(--accent)] border-transparent"
                    : "bg-[#0C0C10] border-white/[0.14]"
                }`}
              >
                <span
                  className={`absolute top-[1.5px] w-2.5 h-2.5 rounded-full transition-transform ${
                    s.nativeNoMods ? "left-[14px] bg-[#09090B]" : "left-[2px] bg-[#D4D4D8]"
                  }`}
                />
              </span>
              <span>Clean Mods (Recommended)</span>
            </button>
          </div>

          <p className="text-[10.5px] text-[#71717A] leading-snug">
            Native supports Hardware VRS Safe, 5-tier Jinx Carbon F9 HUD, GPU frosted glass, and UI theme sync; Classic Recomp toggles apply to Classic only.
          </p>
        </div>
      )}
    </div>
  );

  const renderPrimaryActions = (alignEnd = false) => (
    <div className={`flex flex-col ${alignEnd ? "items-end" : "items-start"} gap-3`}>
      <div className="flex flex-wrap items-center gap-2.5">
        {session.running ? (
          <>
            <button
              type="button"
              onClick={onFocusGame}
              className="carbon-cta px-6 py-3.5 rounded-xl text-[14px] font-semibold tracking-wide flex items-center gap-2 cursor-pointer"
            >
              <ExternalLink className="w-4 h-4" />
              FOCUS ({formatDuration(sessionElapsedSec)})
            </button>
            <button
              type="button"
              disabled={busy === "stop"}
              onClick={onStopGame}
              className="px-4 py-3.5 rounded-xl bg-rose-950/70 hover:bg-rose-900/80 border border-rose-400/35 text-rose-200 text-[13px] font-semibold flex items-center gap-1.5 cursor-pointer disabled:opacity-50 transition-colors"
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
              className="carbon-cta disabled:opacity-40 disabled:cursor-not-allowed px-8 py-3.5 rounded-xl text-[14.5px] font-semibold tracking-wide flex items-center gap-2.5 cursor-pointer"
            >
              <Play className="w-4 h-4 fill-current" />
              {busy === "launch"
                ? "LAUNCHING..."
                : dirtyTotal > 0
                  ? `APPLY & LAUNCH (${dirtyTotal})`
                  : "PLAY"}
            </button>
            <button
              type="button"
              onClick={onOpenLaunchPreview}
              title={
                isNative
                  ? "Inspect direct native executable path, JINX_NATIVE_* / DARNER_* env variables, and settings.ini sync"
                  : "Inspect exact CLI args, resolved LARP_* env variables, and settings.ini sync"
              }
              className="px-3.5 py-3.5 rounded-xl carbon-surface-2 hover:border-white/20 text-[#D4D4D8] hover:text-[#F4F4F6] text-[12.5px] font-medium flex items-center gap-1.5 cursor-pointer transition-colors"
            >
              <Terminal className="w-4 h-4 text-[var(--accent)]" />
              <span className="hidden sm:inline">Preview</span>
            </button>
          </>
        )}
      </div>

      <button
        type="button"
        role="switch"
        aria-checked={cfg.autoExitOnLaunch}
        onClick={() => onToggleAutoExit(!cfg.autoExitOnLaunch)}
        className="inline-flex items-center gap-2.5 text-[12px] text-[#A1A1AA] hover:text-[#F4F4F6] cursor-pointer transition-colors group"
      >
        <span
          className={`relative w-8 h-[18px] rounded-full transition-colors border ${
            cfg.autoExitOnLaunch
              ? "bg-[var(--accent)] border-transparent"
              : "bg-[#0C0C10] border-white/[0.14] group-hover:border-white/25"
          }`}
        >
          <span
            className={`absolute top-[2px] w-3 h-3 rounded-full shadow-sm transition-transform ${
              cfg.autoExitOnLaunch
                ? "left-[16px] bg-[#09090B]"
                : "left-[2px] bg-[#D4D4D8]"
            }`}
          />
        </span>
        <span>Auto-exit on launch (0 MB in-game)</span>
      </button>

      {renderEngineControls(alignEnd)}
    </div>
  );

  return (
    <div className="h-full overflow-y-auto px-6 sm:px-8 py-5">
      <div className="max-w-[1280px] mx-auto min-h-full flex flex-col justify-between gap-5">
        {/* Top Status Rail (de-duplicated: Save & Last Telemetry only appear here when sidebar is hidden) */}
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
              {ready
                ? `${isNative ? "jinx.exe (Native)" : status?.runtimeExeName} · Ready`
                : isNative
                  ? status?.gameReady
                    ? "Native Setup Needed"
                    : "Configure paths in Settings"
                  : "Configure paths in Settings"}
            </span>

            {missingRequiredDlls.length > 0 && (
              <button
                type="button"
                onClick={() => onNavigate("settings", "dlls")}
                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium bg-amber-500/15 border border-amber-400/35 text-amber-200 hover:bg-amber-500/22 backdrop-blur-md transition-colors cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                Install {missingRequiredDlls.length} Required DLL{missingRequiredDlls.length > 1 ? "s" : ""}
              </button>
            )}

            {heroUrl && telemetry?.fpsEstimate && !session.running && (
              <button
                type="button"
                onClick={() => onNavigate("telemetry", "charts")}
                className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-[11.5px] font-mono carbon-pill text-[var(--accent-hi)] hover:border-[var(--accent-border)] transition-colors cursor-pointer"
              >
                <span>Last: {telemetry.fpsEstimate.toFixed(1)} FPS</span>
                <span className="text-[#71717A]">·</span>
                <span>{telemetry.gapMs?.toFixed(1)} ms</span>
                <ArrowUpRight className="w-3 h-3" />
              </button>
            )}

            {heroUrl && activeSave?.hasSaves ? (
              <button
                type="button"
                onClick={() => onNavigate("library", "saves")}
                title={`Active Save · ${activeSave.bestMission} (${activeSave.maxCompletionPct}%) · ${activeSave.slotCount} slots · ${activeSave.latestFormatted}`}
                className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] carbon-pill hover:border-[var(--accent-border)] text-[#E4E4E7] transition-colors cursor-pointer max-w-[280px]"
              >
                <Save className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                <span className="truncate">{activeSave.bestMission}</span>
                <span className="text-[#71717A]">·</span>
                <span className="font-mono text-[var(--accent-hi)] shrink-0">{activeSave.maxCompletionPct}%</span>
                {hasBetterExternalSave && (
                  <span
                    title="A newer or further-progressed save was found on this PC"
                    className="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0"
                  />
                )}
              </button>
            ) : heroUrl && recommendedExternalSave ? (
              <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11.5px] bg-[#15151A]/90 border border-[var(--accent-border)] text-[#F4F4F6] backdrop-blur-md">
                <Sparkles className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                <span className="truncate max-w-[200px]">
                  Save found: {recommendedExternalSave.bestSlot?.displayMission ?? recommendedExternalSave.sourceLabel} (
                  {recommendedExternalSave.maxCompletionPct}%)
                </span>
                <button
                  type="button"
                  disabled={quickImportingSave}
                  onClick={onQuickImportBestSave}
                  className="px-2 py-0.5 rounded-full bg-[var(--accent)] text-[var(--cta-ink)] text-[10.5px] font-semibold hover:brightness-110 cursor-pointer disabled:opacity-50"
                >
                  {quickImportingSave ? "Importing..." : "Use Best"}
                </button>
                <button
                  type="button"
                  onClick={() => onNavigate("library", "saves")}
                  className="text-[10.5px] text-[#A1A1AA] hover:text-[#F4F4F6] px-1 cursor-pointer"
                >
                  All
                </button>
              </div>
            ) : null}
          </div>

          <button
            type="button"
            onClick={onPickHero}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] text-[#A1A1AA] hover:text-[#F4F4F6] carbon-pill hover:border-white/20 transition-colors cursor-pointer"
          >
            <ImageIcon className="w-3.5 h-3.5 text-[var(--accent)]" />
            {heroUrl ? "Change Backdrop" : "Set Hero Artwork"}
          </button>
        </div>

        {/* Live Session HUD Banner when game is running */}
        {session.running && (
          <div className="carbon-panel rounded-2xl px-4 py-3 border-emerald-400/30 bg-gradient-to-r from-emerald-950/30 via-[#15151A]/90 to-[#111115]/90 flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-4 min-w-0">
              <div className="flex items-center gap-2">
                <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                <span className="text-[12px] font-mono uppercase tracking-[0.14em] text-emerald-300 font-semibold">
                  {session.safeMode ? "Safe Session" : "Live Session"} · {formatDuration(sessionElapsedSec)}
                </span>
              </div>
              <div className="flex flex-wrap items-center gap-3 text-[12px] font-mono tabular-nums text-[#F4F4F6]">
                <span>
                  <span className="text-[#71717A]">FPS </span>
                  <span className="text-[var(--accent-hi)] font-semibold">
                    {(liveMetrics.fps ?? telemetry?.fpsEstimate)?.toFixed(1) ?? "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#71717A]">GPU </span>
                  <span className="text-emerald-300">
                    {liveMetrics.gpuBusyPct != null ? `${liveMetrics.gpuBusyPct.toFixed(0)}%` : "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#71717A]">Prep </span>
                  <span>{liveMetrics.prepMs != null ? `${liveMetrics.prepMs.toFixed(1)} ms` : "—"}</span>
                </span>
                <span>
                  <span className="text-[#71717A]">Draws </span>
                  <span>
                    {liveMetrics.drawsPerFrame != null ? liveMetrics.drawsPerFrame.toLocaleString() : "—"}
                  </span>
                </span>
                <span>
                  <span className="text-[#71717A]">VRAM </span>
                  <span className="text-[var(--accent)]">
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
              className="px-3 py-1.5 rounded-lg bg-emerald-500/15 hover:bg-emerald-500/22 border border-emerald-400/30 text-[11.5px] font-medium text-emerald-200 flex items-center gap-1.5 cursor-pointer transition-colors"
            >
              <Activity className="w-3.5 h-3.5" /> Live Telemetry
            </button>
          </div>
        )}

        {/* Main Center Stage */}
        {!heroUrl ? (
          <div className="grid grid-cols-1 lg:grid-cols-[minmax(0,1fr)_356px] gap-6 items-end my-auto py-2">
            <div className="space-y-4 min-w-0">
              <div className="space-y-2 max-w-[680px]">
                <div className="text-[11px] font-mono uppercase tracking-[0.2em] text-[var(--accent-hi)]">
                  {specLine}
                </div>
                <h1 className="text-[42px] sm:text-[50px] leading-[1.02] font-semibold tracking-[-0.03em] text-[#F4F4F6]">
                  {activeTitle}
                </h1>
                <p className="text-[13.5px] text-[#A1A1AA] leading-relaxed max-w-[560px]">{activeSummary}</p>
              </div>
              <div className="pt-1.5">{renderPrimaryActions(false)}</div>
            </div>

            {/* Right Column: Rig & Session Sidebar */}
            <aside className="carbon-panel rounded-2xl p-4 space-y-3 min-w-0">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[10.5px] font-mono uppercase tracking-[0.18em] text-[#A1A1AA]">
                  Rig &amp; Session
                </span>
                <div className="flex items-center gap-1.5">
                  {!session.running && ready && (
                    <button
                      type="button"
                      onClick={onLaunchSafeMode}
                      title="Launch Safe Mode (RT/FG/VISE off, -512 MB VRAM, DRED on)"
                      className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-[10.5px] text-amber-200 hover:bg-amber-500/15 bg-white/[0.03] border border-amber-400/25 transition-colors cursor-pointer"
                    >
                      <ShieldAlert className="w-3 h-3 text-amber-300" />
                      Safe
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => onNavigate("configure")}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-[#D4D4D8] hover:text-[#F4F4F6] bg-white/[0.04] hover:bg-white/[0.08] border border-white/[0.09] transition-colors cursor-pointer"
                  >
                    <SlidersHorizontal className="w-3 h-3 text-[var(--accent)]" />
                    Configure
                  </button>
                </div>
              </div>

              {/* Hardware & Runtime Identity */}
              <div className="carbon-surface-1 rounded-xl p-3 space-y-1.5">
                <div className="flex items-center gap-2 min-w-0">
                  <Cpu className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                  <span className="text-[12.5px] font-medium text-[#F4F4F6] truncate">
                    {status?.gpuName || "Detecting GPU..."}
                  </span>
                </div>
                <div className="flex items-center justify-between gap-2 text-[10.5px] font-mono text-[#71717A]">
                  <span className="truncate">{status?.runtimeExeName || "Runtime not detected"}</span>
                  <span className="shrink-0 text-[#A1A1AA]">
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
                  className="w-full text-left carbon-surface-1 hover:bg-[#191920] hover:border-[var(--accent-border)] rounded-xl p-3 space-y-2 transition-colors cursor-pointer"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[#F4F4F6] min-w-0">
                      <Save className="w-3 h-3 text-[var(--accent)] shrink-0" />
                      <span className="truncate">{activeSave.bestMission}</span>
                    </span>
                    <span className="text-[11px] font-mono text-[var(--accent-hi)] shrink-0 flex items-center gap-1.5">
                      {hasBetterExternalSave && (
                        <span
                          title="Newer or further-progressed save found on this PC"
                          className="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0"
                        />
                      )}
                      {activeSave.maxCompletionPct}%
                    </span>
                  </div>
                  <div className="h-1.5 w-full rounded-full bg-[#0C0C10] overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all"
                      style={{
                        width: `${Math.max(2, Math.min(100, activeSave.maxCompletionPct))}%`,
                        background: "var(--accent)",
                      }}
                    />
                  </div>
                  <div className="flex items-center justify-between text-[10px] font-mono text-[#71717A]">
                    <span>
                      {activeSave.slotCount} slot{activeSave.slotCount === 1 ? "" : "s"}
                    </span>
                    <span className="inline-flex items-center gap-0.5 text-[#A1A1AA]">
                      Saves <ArrowUpRight className="w-2.5 h-2.5" />
                    </span>
                  </div>
                </button>
              ) : recommendedExternalSave ? (
                <div className="w-full text-left rounded-xl bg-[#15151A]/90 border border-[var(--accent-border)] p-3 space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="inline-flex items-center gap-1.5 text-[11px] font-medium text-[#F4F4F6] min-w-0">
                      <Sparkles className="w-3 h-3 text-[var(--accent)] shrink-0" />
                      <span className="truncate">External save found</span>
                    </span>
                    <span className="text-[10.5px] font-mono text-[var(--accent-hi)] shrink-0">
                      {recommendedExternalSave.maxCompletionPct}%
                    </span>
                  </div>
                  <div className="text-[10.5px] text-[#A1A1AA] truncate">
                    {recommendedExternalSave.bestSlot?.displayMission ?? recommendedExternalSave.sourceLabel}
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      disabled={quickImportingSave}
                      onClick={onQuickImportBestSave}
                      className="px-2.5 py-1 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] text-[10.5px] font-semibold hover:brightness-110 cursor-pointer disabled:opacity-50"
                    >
                      {quickImportingSave ? "Importing..." : "Use Best"}
                    </button>
                    <button
                      type="button"
                      onClick={() => onNavigate("library", "saves")}
                      className="text-[10.5px] text-[#A1A1AA] hover:text-[#F4F4F6] cursor-pointer"
                    >
                      View all
                    </button>
                  </div>
                </div>
              ) : (
                <div className="carbon-surface-1 rounded-xl p-3 flex items-center justify-between gap-2 text-[11px] text-[#71717A]">
                  <span className="inline-flex items-center gap-1.5">
                    <Save className="w-3 h-3 text-[#52525B]" />
                    No active saves yet
                  </span>
                  <button
                    type="button"
                    onClick={() => onNavigate("library", "saves")}
                    className="text-[10.5px] font-mono text-[#A1A1AA] hover:text-[var(--accent-hi)] cursor-pointer"
                  >
                    Manage
                  </button>
                </div>
              )}

              {/* Last Telemetry & Mods 2-Column KPI Tiles */}
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => onNavigate("telemetry", "charts")}
                  className="text-left carbon-kpi rounded-xl p-2.5 space-y-0.5 cursor-pointer min-w-0"
                >
                  <div className="text-[9.5px] font-mono uppercase tracking-[0.12em] text-[#71717A]">
                    Last Telemetry
                  </div>
                  {telemetry?.fpsEstimate ? (
                    <>
                      <div className="text-[13.5px] font-mono font-semibold text-[#F4F4F6] truncate">
                        {telemetry.fpsEstimate.toFixed(1)} FPS
                      </div>
                      <div className="text-[10px] font-mono text-[var(--accent-hi)] truncate">
                        {telemetry.gapMs != null ? `${telemetry.gapMs.toFixed(1)} ms gap` : "View charts"}
                      </div>
                    </>
                  ) : (
                    <>
                      <div className="text-[12px] font-medium text-[#D4D4D8]">No run yet</div>
                      <div className="text-[10px] font-mono text-[#71717A]">Open analyzer</div>
                    </>
                  )}
                </button>

                <button
                  type="button"
                  onClick={() => onNavigate("library", "mods")}
                  className="text-left carbon-kpi rounded-xl p-2.5 space-y-0.5 cursor-pointer min-w-0"
                >
                  <div className="text-[9.5px] font-mono uppercase tracking-[0.12em] text-[#71717A]">
                    Mods &amp; VISE
                  </div>
                  <div className="text-[12.5px] font-mono font-semibold text-[#F4F4F6] truncate">
                    {mods.filter((m) => m.enabled).length} loaders
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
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
                <div className="text-[11px] font-mono uppercase tracking-[0.2em] text-[var(--accent-hi)]">
                  {specLine}
                </div>
                <h1 className="text-[42px] sm:text-[48px] leading-[1.03] font-semibold tracking-[-0.03em] text-[#F4F4F6]">
                  {activeTitle}
                </h1>
                <p className="text-[13.5px] text-[#A1A1AA] leading-relaxed">{activeSummary}</p>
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
              <span className="text-[10.5px] font-mono uppercase tracking-[0.18em] text-[#71717A]">
                Visual &amp; Console Presets · Your PC/DLSS/Monitor settings stay untouched
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={onAutoTuneGpu}
                  title="Detect GPU via DXGI and apply calibrated console target, upscaler, and VRAM settings"
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-emerald-300 bg-emerald-500/10 border border-emerald-400/25 hover:bg-emerald-500/18 cursor-pointer transition-colors"
                >
                  <Wand2 className="w-3 h-3" /> Recommend for My GPU
                </button>
                <button
                  type="button"
                  onClick={onStartImportIni}
                  className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-[#E4E4E7] bg-[#15151A]/85 border border-white/[0.1] hover:border-white/20 hover:bg-[#1D1D24] cursor-pointer transition-colors"
                >
                  <Plus className="w-3 h-3 text-[var(--accent)]" /> Import Preset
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
                    className={`group relative overflow-hidden min-w-0 rounded-xl p-3 transition-all cursor-pointer backdrop-blur-xl border ${
                      isDragTarget
                        ? "ring-2 ring-[var(--accent)] scale-[1.02] bg-[#1D1D24] border-[var(--accent-border)]"
                        : selected
                          ? "bg-[#191920]/95 border-[var(--accent-border)] shadow-[0_8px_24px_-12px_rgba(0,0,0,0.85)]"
                          : "bg-[#131318]/85 border-white/[0.08] hover:border-white/[0.18] hover:bg-[#191920]/90"
                    } ${dragPresetId === prof.id ? "opacity-55" : ""}`}
                  >
                    {selected && (
                      <span
                        className="absolute inset-x-0 top-0 h-[2px]"
                        style={{ background: "var(--accent)" }}
                      />
                    )}
                    <div className="flex items-center justify-between gap-1">
                      <div className="flex items-center gap-1 min-w-0 flex-1">
                        <GripVertical className="w-3 h-3 text-[#52525B] opacity-0 group-hover:opacity-100 cursor-grab shrink-0 transition-opacity" />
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
                            className="w-full px-1.5 py-0.5 rounded bg-[#0C0C10] border border-[var(--accent-border)] text-[12px] text-[#F4F4F6] focus:outline-none"
                          />
                        ) : (
                          <span
                            className={`text-[13px] font-semibold truncate ${
                              selected ? "text-[#F4F4F6]" : "text-[#E4E4E7]"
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
                            className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#71717A] hover:text-[#F4F4F6] cursor-pointer transition-opacity"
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
                            className="p-0.5 rounded text-[var(--accent-hi)] hover:bg-[var(--accent-soft)] cursor-pointer"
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
                            className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#71717A] hover:text-rose-300 cursor-pointer transition-opacity"
                          >
                            <X className="w-3 h-3" />
                          </button>
                        )}
                      </div>
                    </div>
                    <div className="flex items-center justify-between gap-1.5 mt-1 pl-4">
                      <span className="text-[10px] font-mono text-[#71717A] truncate">{prof.vram}</span>
                      <span className="text-[9.5px] font-mono uppercase text-[#A1A1AA]">
                        {prof.visuals.consoleTarget === "series-s" ? "S" : "X"}
                        {prof.isEdited ? " · Edited" : !prof.isBuiltin ? " · User" : ""}
                      </span>
                    </div>
                  </div>
                );
              })}

              {cfg.activeProfile === "custom" && (
                <div className="relative overflow-hidden min-w-0 rounded-xl p-3 bg-[#191920]/95 border border-[var(--accent-border)] shadow-[0_8px_24px_-12px_rgba(0,0,0,0.85)]">
                  <span
                    className="absolute inset-x-0 top-0 h-[2px]"
                    style={{ background: "var(--accent)" }}
                  />
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[13px] font-semibold text-[#F4F4F6] truncate">Custom</span>
                    <GitFork className="w-3 h-3 text-[var(--accent)] shrink-0" />
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] mt-1 truncate">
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
