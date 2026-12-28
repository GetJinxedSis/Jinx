import {
  CloudDownload,
  Command as CommandIcon,
  Cpu,
  Maximize2,
  Minimize2,
  Minus,
  X,
} from "lucide-react";
import {
  ActiveSessionInfo,
  LiveSessionMetrics,
  SystemStatus,
  TelemetrySummary,
  UpdateInfo,
} from "../types";

export type TabId = "play" | "configure" | "telemetry" | "library" | "settings";

interface TopBarProps {
  tab: TabId;
  setTab: (t: TabId) => void;
  appVersion: string;
  session: ActiveSessionInfo;
  sessionElapsedSec: number;
  telemetry: TelemetrySummary | null;
  liveMetrics: LiveSessionMetrics;
  dirtyCount: number;
  latestUpdate: UpdateInfo | null;
  status: SystemStatus | null;
  isMaximized: boolean;
  onOpenPalette: () => void;
  onJumpUpdates: () => void;
  onMinimize: () => void;
  onToggleMaximize: () => void;
  onClose: () => void;
}

function formatDuration(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export function TopBar({
  tab,
  setTab,
  appVersion,
  session,
  sessionElapsedSec,
  telemetry,
  liveMetrics,
  dirtyCount,
  latestUpdate,
  status,
  isMaximized,
  onOpenPalette,
  onJumpUpdates,
  onMinimize,
  onToggleMaximize,
  onClose,
}: TopBarProps) {
  const liveFps = liveMetrics.fps ?? telemetry?.fpsEstimate ?? null;
  const liveVram =
    liveMetrics.vramUsedMb && liveMetrics.vramBudgetMb
      ? `${liveMetrics.vramUsedMb}/${liveMetrics.vramBudgetMb}M`
      : liveMetrics.vramText ?? telemetry?.vramText ?? null;

  return (
    <header
      data-tauri-drag-region
      className="noir-topbar relative z-30 h-14 px-5 flex items-center justify-between border-b border-[#F5E8D0]/[0.085] shrink-0"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5 min-w-0">
        <div className="w-2.5 h-2.5 rounded-full bg-gradient-to-br from-[#F5D9A3] to-[#B8812D] shadow-[0_0_12px_rgba(228,184,106,0.68)] shrink-0" />
        <span className="text-[14px] font-semibold tracking-[0.26em] text-[#FBF7F0]">JINX</span>
        <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-[#F5E8D0]/[0.06] border border-[#F5E8D0]/10 text-[#A39A8E]">
          v{appVersion}
        </span>
        {session.running && (
          <button
            type="button"
            onClick={() => setTab("telemetry")}
            title="Live Jinx session — click to view live telemetry"
            className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10.5px] font-mono bg-emerald-500/15 hover:bg-emerald-500/22 border border-emerald-400/35 text-emerald-300 cursor-pointer transition-colors"
          >
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse" />
            <span>
              {session.safeMode ? "SAFE" : "LIVE"} {formatDuration(sessionElapsedSec)}
            </span>
            {liveFps !== null && <span>· {liveFps.toFixed(0)} FPS</span>}
            {liveMetrics.gpuBusyPct !== null && (
              <span className="hidden md:inline">· {liveMetrics.gpuBusyPct.toFixed(0)}% GPU</span>
            )}
            {liveVram && <span className="hidden lg:inline">· {liveVram}</span>}
          </button>
        )}
      </div>

      <nav className="flex items-center gap-0.5">
        {(
          [
            ["play", "Play"],
            ["configure", "Configure"],
            ["telemetry", "Telemetry"],
            ["library", "Library"],
            ["settings", "Settings"],
          ] as [TabId, string][]
        ).map(([id, label]) => {
          const active = tab === id;
          return (
            <button
              key={id}
              type="button"
              onClick={() => setTab(id)}
              className={`relative px-3.5 py-2 text-[13px] font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
                active ? "text-[#FBF7F0]" : "text-[#9C9387] hover:text-[#E7DFD3]"
              }`}
            >
              <span>{label}</span>
              {id === "configure" && dirtyCount > 0 && (
                <span
                  title={`${dirtyCount} unsaved change${dirtyCount > 1 ? "s" : ""}`}
                  className="px-1.5 py-0.2 rounded-full text-[10px] font-mono bg-[#E4B86A] text-[#0B0A09] font-semibold"
                >
                  {dirtyCount}
                </span>
              )}
              {active && (
                <span className="absolute left-3 right-3 -bottom-[11px] h-[2px] bg-gradient-to-r from-transparent via-[#E4B86A] to-transparent" />
              )}
            </button>
          );
        })}
      </nav>

      <div className="flex items-center gap-1.5">
        <button
          type="button"
          onClick={onOpenPalette}
          title="Command Palette (Ctrl+K)"
          className="hidden lg:inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-mono text-[#A39A8E] hover:text-[#F5F1EB] bg-[#F5E8D0]/[0.045] hover:bg-[#F5E8D0]/[0.09] border border-[#F5E8D0]/[0.09] cursor-pointer transition-colors"
        >
          <CommandIcon className="w-3 h-3 text-[#E4B86A]" />
          <span>Ctrl+K</span>
        </button>
        {latestUpdate?.updateAvailable && (
          <button
            type="button"
            onClick={onJumpUpdates}
            className="px-2.5 py-1 rounded-full text-[11px] font-mono bg-[#E4B86A]/20 hover:bg-[#E4B86A]/30 border border-[#E4B86A]/50 text-[#F3D59B] flex items-center gap-1 cursor-pointer transition-colors"
          >
            <CloudDownload className="w-3 h-3" /> {latestUpdate.latestVersion}
          </button>
        )}
        {status && (
          <div className="hidden xl:flex items-center gap-2 text-[11px] text-[#A39A8E] px-3 py-1 rounded-full bg-[#F5E8D0]/[0.04] border border-[#F5E8D0]/[0.08]">
            <Cpu className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
            <span className="truncate max-w-[195px]">{status.gpuName}</span>
          </div>
        )}
        <button
          type="button"
          onClick={onMinimize}
          title="Minimize"
          className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A39A8E] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/10 transition-colors cursor-pointer"
        >
          <Minus className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={onToggleMaximize}
          title={isMaximized ? "Restore" : "Maximize"}
          className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A39A8E] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/10 transition-colors cursor-pointer"
        >
          {isMaximized ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
        </button>
        <button
          type="button"
          onClick={onClose}
          title="Close"
          className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A39A8E] hover:text-white hover:bg-rose-600/80 transition-colors cursor-pointer"
        >
          <X className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
}
