import { useEffect, useRef, useState } from "react";
import {
  Check,
  CloudDownload,
  Command as CommandIcon,
  Cpu,
  Maximize2,
  Minimize2,
  Minus,
  Palette,
  X,
} from "lucide-react";
import {
  ActiveSessionInfo,
  LiveSessionMetrics,
  SystemStatus,
  TelemetrySummary,
  UiThemeId,
  UpdateInfo,
} from "../types";

export type TabId = "play" | "configure" | "telemetry" | "library" | "settings";

const THEMES: readonly { id: UiThemeId; label: string; swatch: string }[] = [
  { id: "obsidian-ice", label: "Obsidian Ice", swatch: "#38BDF8" },
  { id: "vice-crimson", label: "Vice Crimson", swatch: "#F43F5E" },
  { id: "tactical-amber", label: "Tactical Amber", swatch: "#F59E0B" },
];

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
  uiTheme: UiThemeId;
  onChangeTheme: (theme: UiThemeId) => void;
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
  uiTheme,
  onChangeTheme,
  onOpenPalette,
  onJumpUpdates,
  onMinimize,
  onToggleMaximize,
  onClose,
}: TopBarProps) {
  const [themeMenuOpen, setThemeMenuOpen] = useState(false);
  const themeMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!themeMenuOpen) return;
    const onDown = (e: MouseEvent) => {
      if (themeMenuRef.current && !themeMenuRef.current.contains(e.target as Node)) {
        setThemeMenuOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setThemeMenuOpen(false);
    };
    window.addEventListener("mousedown", onDown);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", onDown);
      window.removeEventListener("keydown", onKey);
    };
  }, [themeMenuOpen]);

  const liveFps = liveMetrics.fps ?? telemetry?.fpsEstimate ?? null;
  const liveVram =
    liveMetrics.vramUsedMb && liveMetrics.vramBudgetMb
      ? `${liveMetrics.vramUsedMb}/${liveMetrics.vramBudgetMb}M`
      : liveMetrics.vramText ?? telemetry?.vramText ?? null;

  return (
    <header
      data-tauri-drag-region
      className="carbon-topbar relative z-30 h-[52px] px-4 sm:px-5 flex items-center justify-between border-b border-white/[0.07] shrink-0"
    >
      <div data-tauri-drag-region className="flex items-center gap-2.5 min-w-0">
        <span
          className="w-2.5 h-2.5 rotate-45 rounded-[2px] shrink-0 transition-colors"
          style={{
            background: "var(--accent)",
            boxShadow: "0 0 12px var(--accent-glow)",
          }}
        />
        <span className="text-[13.5px] font-semibold tracking-[0.22em] text-[#F4F4F6]">JINX</span>
        <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.045] border border-white/[0.08] text-[#A1A1AA]">
          v{appVersion}
        </span>
        {session.running && (
          <button
            type="button"
            onClick={() => setTab("telemetry")}
            title="Live Jinx session — click to view live telemetry"
            className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[10.5px] font-mono bg-emerald-500/12 hover:bg-emerald-500/20 border border-emerald-400/30 text-emerald-300 cursor-pointer transition-colors"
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

      <nav className="flex items-center gap-0.5 h-full">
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
              className={`relative h-full px-3.5 text-[12.5px] font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
                active ? "text-[#F4F4F6]" : "text-[#A1A1AA] hover:text-[#F4F4F6]"
              }`}
            >
              <span>{label}</span>
              {id === "configure" && dirtyCount > 0 && (
                <span
                  title={`${dirtyCount} unsaved change${dirtyCount > 1 ? "s" : ""}`}
                  className="px-1.5 py-0.2 rounded-full text-[10px] font-mono bg-[var(--accent)] text-[var(--cta-ink)] font-semibold"
                >
                  {dirtyCount}
                </span>
              )}
              {active && (
                <span className="absolute left-2.5 right-2.5 bottom-0 h-[2px] rounded-t-full bg-[var(--accent)]" />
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
          className="hidden lg:inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] font-mono text-[#A1A1AA] hover:text-[#F4F4F6] bg-white/[0.035] hover:bg-white/[0.07] border border-white/[0.08] cursor-pointer transition-colors"
        >
          <CommandIcon className="w-3 h-3 text-[var(--accent)]" />
          <span>Ctrl+K</span>
        </button>

        {/* Compact Theme Switcher */}
        <div ref={themeMenuRef} className="relative">
          <button
            type="button"
            onClick={() => setThemeMenuOpen((v) => !v)}
            title="Switch UI Theme (synced with F10 overlay)"
            aria-haspopup="menu"
            aria-expanded={themeMenuOpen}
            className="inline-flex items-center gap-1.5 px-2 py-1 rounded-lg text-[11px] text-[#A1A1AA] hover:text-[#F4F4F6] bg-white/[0.035] hover:bg-white/[0.07] border border-white/[0.08] cursor-pointer transition-colors"
          >
            <Palette className="w-3.5 h-3.5 text-[var(--accent)]" />
            <span
              className="w-2 h-2 rounded-full"
              style={{ backgroundColor: THEMES.find((t) => t.id === uiTheme)?.swatch ?? "#38BDF8" }}
            />
          </button>

          {themeMenuOpen && (
            <div
              role="menu"
              className="absolute right-0 mt-2 w-44 rounded-xl bg-[#15151A]/96 backdrop-blur-xl border border-white/[0.11] shadow-[0_18px_40px_-10px_rgba(0,0,0,0.85)] p-1.5 z-50"
            >
              <div className="px-2 py-1 text-[9.5px] font-mono uppercase tracking-[0.16em] text-[#71717A]">
                Carbon Theme
              </div>
              {THEMES.map((t) => {
                const selected = uiTheme === t.id;
                return (
                  <button
                    key={t.id}
                    type="button"
                    role="menuitemradio"
                    aria-checked={selected}
                    onClick={() => {
                      onChangeTheme(t.id);
                      setThemeMenuOpen(false);
                    }}
                    className={`w-full flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg text-[12px] transition-colors cursor-pointer ${
                      selected
                        ? "bg-white/[0.08] text-[#F4F4F6] font-medium"
                        : "text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.045]"
                    }`}
                  >
                    <span className="flex items-center gap-2 min-w-0">
                      <span
                        className="w-2.5 h-2.5 rounded-full shrink-0"
                        style={{ backgroundColor: t.swatch }}
                      />
                      <span className="truncate">{t.label}</span>
                    </span>
                    {selected && <Check className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />}
                  </button>
                );
              })}
            </div>
          )}
        </div>

        {latestUpdate?.updateAvailable && (
          <button
            type="button"
            onClick={onJumpUpdates}
            className="px-2.5 py-1 rounded-lg text-[11px] font-mono bg-[var(--accent-soft)] hover:brightness-110 border border-[var(--accent-border)] text-[var(--accent-hi)] flex items-center gap-1 cursor-pointer transition-all"
          >
            <CloudDownload className="w-3 h-3" /> {latestUpdate.latestVersion}
          </button>
        )}
        {status && (
          <div className="hidden xl:flex items-center gap-1.5 text-[11px] text-[#A1A1AA] px-2.5 py-1 rounded-lg bg-white/[0.03] border border-white/[0.07]">
            <Cpu className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
            <span className="truncate max-w-[180px]">{status.gpuName}</span>
          </div>
        )}
        <div className="flex items-center pl-1 ml-0.5 border-l border-white/[0.07]">
          <button
            type="button"
            onClick={onMinimize}
            title="Minimize"
            className="w-8 h-8 rounded-md flex items-center justify-center text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.07] transition-colors cursor-pointer"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={onToggleMaximize}
            title={isMaximized ? "Restore" : "Maximize"}
            className="w-8 h-8 rounded-md flex items-center justify-center text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.07] transition-colors cursor-pointer"
          >
            {isMaximized ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />}
          </button>
          <button
            type="button"
            onClick={onClose}
            title="Close"
            className="w-8 h-8 rounded-md flex items-center justify-center text-[#A1A1AA] hover:text-white hover:bg-rose-600/85 transition-colors cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
}
