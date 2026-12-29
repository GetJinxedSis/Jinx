import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  ArrowRightLeft,
  BarChart3,
  Check,
  ChevronDown,
  Copy,
  FileArchive,
  FolderOpen,
  RefreshCw,
  Search,
  Terminal,
  Trash2,
  Wrench,
  X,
} from "lucide-react";
import {
  ActiveSessionInfo,
  BenchmarkRun,
  CrashDiagnosis,
  JinxConfig,
  LiveSessionMetrics,
  SystemStatus,
  TelemetryLogResponse,
  TelemetryRunSummary,
  TelemetrySample,
  TelemetrySummary,
} from "../types";
import { CrashCard } from "./CrashCard";
import { type CrashBundleInfo } from "./CrashReporterModal";
import { BenchmarkCompare } from "./BenchmarkCompare";
import { RunCompareView } from "./RunCompareView";
import { SubNavBar } from "./SubNavBar";
import {
  GpuBusyPrepChart,
  PresentPacingChart,
  SparklineChart,
  VramBreakdownBar,
  VramTimelineChart,
} from "./TelemetryCharts";

export type TelemetryView = "charts" | "compare" | "log" | "bench";
type LogFilter = "all" | "warn" | "vram" | "refusal" | "vise";

interface TelemetryStageProps {
  cfg: JinxConfig;
  status: SystemStatus | null;
  session: ActiveSessionInfo;
  telemetry: TelemetrySummary | null;
  liveMetrics?: LiveSessionMetrics;
  benchmarks: BenchmarkRun[];
  telView: TelemetryView;
  setTelView: (v: TelemetryView) => void;
  crashDiag: CrashDiagnosis | null;
  latestCrashBundle: CrashBundleInfo | null;
  copyingDiag: boolean;
  consoleOut: string;
  setConsoleOut: (s: string) => void;
  busy: string | null;
  runTool: (label: string, fn: () => Promise<string>, refresh?: boolean) => Promise<void>;
  onCopyDiagnostics: () => void;
  onOpenCrashModal: (bundle: CrashBundleInfo) => void;
  onRefreshAll: () => void;
  onRefreshBenchmarks: () => void;
  onDeleteBenchmark: (id: string) => void;
  onRefreshCrash: () => void;
}

export function TelemetryStage({
  cfg,
  status,
  session,
  telemetry,
  liveMetrics,
  benchmarks,
  telView,
  setTelView,
  crashDiag,
  latestCrashBundle,
  copyingDiag,
  consoleOut,
  setConsoleOut,
  busy,
  runTool,
  onCopyDiagnostics,
  onOpenCrashModal,
  onRefreshAll,
  onRefreshBenchmarks,
  onDeleteBenchmark,
  onRefreshCrash,
}: TelemetryStageProps) {
  const [runs, setRuns] = useState<TelemetryRunSummary[]>([]);
  const [selectedRunName, setSelectedRunName] = useState<string>("play.log");
  const [runA, setRunA] = useState<string>("play.log");
  const [runB, setRunB] = useState<string>("play-1.log");
  const [copiedSummary, setCopiedSummary] = useState(false);
  const [gameplayOnly, setGameplayOnly] = useState(true);

  const [logSource, setLogSource] = useState<string>("play.log");
  const [logResp, setLogResp] = useState<TelemetryLogResponse | null>(null);
  const [logFilter, setLogFilter] = useState<LogFilter>("all");
  const [logSearch, setLogSearch] = useState("");
  const [toolsOpen, setToolsOpen] = useState(false);
  const toolsRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!toolsOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (toolsRef.current && !toolsRef.current.contains(e.target as Node)) setToolsOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setToolsOpen(false);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [toolsOpen]);

  const fetchRuns = async () => {
    try {
      const data = await invoke<TelemetryRunSummary[]>("get_telemetry_runs", { cfg });
      setRuns(data);
      if (data.length > 0 && !data.some((r) => r.fileName === selectedRunName)) {
        setSelectedRunName(data[0].fileName);
      }
      if (data.length > 0 && !data.some((r) => r.fileName === runA)) {
        setRunA(data[0].fileName);
      }
      if (data.length > 1 && !data.some((r) => r.fileName === runB)) {
        setRunB(data[1].fileName);
      }
    } catch {
      // keep existing
    }
  };

  const fetchLog = async (src: string) => {
    try {
      const resp = await invoke<TelemetryLogResponse>("get_telemetry_log_tail", {
        cfg,
        source: src,
        maxLines: 400,
      });
      setLogResp(resp);
    } catch {
      setLogResp(null);
    }
  };

  useEffect(() => {
    fetchRuns();
  }, [cfg.runtimeDir]);

  useEffect(() => {
    if (telView === "log") fetchLog(logSource);
  }, [telView, logSource, cfg.runtimeDir]);

  const activeRun = runs.find((r) => r.fileName === selectedRunName) ?? runs[0] ?? null;
  const hasGameplaySlice =
    (activeRun?.gameplayCensusCount ?? 0) > 0 || (activeRun?.gameplayPerfCount ?? 0) > 0;
  const activeGameplayOnly = gameplayOnly && hasGameplaySlice;

  const displayedVramSeries = useMemo(() => {
    const raw = activeRun?.vramSeries ?? [];
    if (!activeGameplayOnly) return raw;
    const gp = raw.filter((p) => p.isGameplay);
    return gp.length >= 2 ? gp : raw;
  }, [activeRun, activeGameplayOnly]);

  const displayedPerfSeries = useMemo(() => {
    const raw = activeRun?.perfSeries ?? [];
    if (!activeGameplayOnly) return raw;
    const gp = raw.filter((p) => p.isGameplay);
    return gp.length >= 2 ? gp : raw;
  }, [activeRun, activeGameplayOnly]);

  const displayedLegacySamples: TelemetrySample[] = useMemo(() => {
    if (displayedPerfSeries.length >= 2) {
      return displayedPerfSeries.map((p, idx) => ({
        index: idx + 1,
        fps: p.fps,
        gapMs: p.gapMs,
        submitSpanMs: p.submitSpanMs,
        maxSubmitMs: p.maxSubmitMs,
      }));
    }
    return telemetry?.samples ?? [];
  }, [displayedPerfSeries, telemetry]);

  const summaryMedDxgi = activeGameplayOnly
    ? activeRun?.dxgiLocalMedGameplayMb ?? activeRun?.dxgiLocalAvgGameplayMb ?? activeRun?.dxgiLocalAvgMb ?? null
    : activeRun?.dxgiLocalAvgMb ?? null;
  const summaryPeakDxgi = activeGameplayOnly
    ? activeRun?.dxgiLocalPeakGameplayMb ?? activeRun?.dxgiLocalPeakMb ?? null
    : activeRun?.dxgiLocalPeakMb ?? null;

  const filteredLines = useMemo(() => {
    const src = logResp?.lines ?? telemetry?.tailLines ?? [];
    const q = logSearch.trim().toLowerCase();
    return src.filter((line) => {
      const lc = line.toLowerCase();
      if (logFilter === "warn" && !(lc.includes("warn") || lc.includes("error") || lc.includes("fatal") || lc.includes("panic"))) return false;
      if (logFilter === "vram" && !(lc.includes("vram") || lc.includes("dxgi") || lc.includes("budget") || lc.includes("texheap") || lc.includes("card memory"))) return false;
      if (logFilter === "refusal" && !(lc.includes("refusal") || lc.includes("over_budget") || lc.includes("compaction refused"))) return false;
      if (logFilter === "vise" && !(lc.includes("vise") || lc.includes("emote") || lc.includes("plugin") || lc.includes("script"))) return false;
      if (q && !lc.includes(q)) return false;
      return true;
    });
  }, [logResp, telemetry, logFilter, logSearch]);

  const copyRunSummary = async () => {
    if (!activeRun) return;
    const c = activeRun.lastCensus;
    const md = [
      `### Jinx Run Summary (${activeRun.fileName}, ${activeGameplayOnly ? "Gameplay" : "Full"})`,
      `- **Modified:** ${activeRun.modified}${activeRun.durationLabel ? ` (${activeRun.durationLabel})` : ""}`,
      `- **Framerate / Frame:** med ${activeRun.frameFpsMedGameplay?.toFixed(1) ?? activeRun.avgFpsGameplay?.toFixed(1) ?? "-"} fps (${activeRun.frameMsMedGameplay?.toFixed(1) ?? "-"} ms med, p90 ${activeRun.frameMsP90Gameplay?.toFixed(1) ?? "-"} ms, prep ${activeRun.prepMsMedGameplay?.toFixed(2) ?? "-"} ms)`,
      `- **Presents:** p50 ${activeRun.presentP50Ms?.toFixed(1) ?? "-"} / p95 ${activeRun.presentP95Ms?.toFixed(1) ?? "-"} / p99 ${activeRun.presentP99Ms?.toFixed(1) ?? "-"} ms (jitter ${activeRun.presentJitterP50Ms?.toFixed(2) ?? "-"} ms)`,
      `- **GPU Active:** ${activeRun.gpuBusyMedPct?.toFixed(0) ?? "-"}% (idle ${activeRun.gpuIdleMedMs?.toFixed(1) ?? "-"} ms, behind_us ${activeRun.gpuBehindUsMedMs?.toFixed(2) ?? "-"} ms)`,
      `- **Flight:** to_phases ${activeRun.flightToPhasesMedMs?.toFixed(1) ?? "-"} ms, submit_span ${activeRun.flightSubmitSpanMedMs?.toFixed(1) ?? "-"} ms`,
      `- **DXGI Local:** med ${summaryMedDxgi?.toFixed(0) ?? "-"} MB / peak ${summaryPeakDxgi ?? "-"} MB / budget ${activeRun.dxgiBudgetMb ?? "-"} MB (OVER_BUDGET=${activeRun.overBudgetCount}, unnamed=${activeRun.unnamedCardMedGameplayMb ?? c?.unnamedCardMb ?? "-"} MB)`,
      `- **Subsystems:** submit_ahead=${activeRun.submitAheadActive ? `ON (detach ${activeRun.submitAheadDetachMs?.toFixed(2) ?? "-"}ms, drain ${activeRun.submitAheadDrainMs?.toFixed(2) ?? "-"}ms)` : "—"}, dstorage_slow=${activeRun.dstorageSlowReads ?? 0}, reclaim=${activeRun.residencyReclaimCycles ?? 0} cycles (${activeRun.residencyReclaimMb ?? 0} MB), sl_warns=${activeRun.streamlineSlowFrameWarns ?? 0}`,
    ].join("\n");
    try {
      await navigator.clipboard.writeText(md);
      setCopiedSummary(true);
      setTimeout(() => setCopiedSummary(false), 1800);
    } catch {
      // ignore
    }
  };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <div className="relative z-20 shrink-0">
        <SubNavBar
          items={[
            { id: "charts", label: "Overview & Charts", icon: Activity },
            {
              id: "compare",
              label: "A/B Session Diff",
              icon: ArrowRightLeft,
              badge: runs.length >= 2 ? runs.length : null,
              badgeTone: "gold",
            },
            { id: "log", label: "Logs & Console", icon: Terminal },
            {
              id: "bench",
              label: "F12 Benchmarks",
              icon: BarChart3,
              badge: benchmarks.length > 0 ? benchmarks.length : null,
            },
          ]}
          activeId={telView}
          onChange={setTelView}
          rightSlot={
            <>
              {session.running && (
                <span className="px-2.5 py-1 rounded-full bg-emerald-500/12 border border-emerald-400/35 flex items-center gap-1.5 text-[11px] font-mono text-emerald-300">
                  <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 animate-pulse" />
                  LIVE · PID {session.pid}
                </span>
              )}
              <button
                type="button"
                onClick={() => {
                  onRefreshAll();
                  fetchRuns();
                  if (telView === "log") fetchLog(logSource);
                }}
                className="px-2.5 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/10 text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5 text-[var(--accent)]" />
                Refresh
              </button>
              <button
                type="button"
                onClick={() => invoke("open_folder", { cfg, kind: "logs" })}
                className="px-2.5 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/10 text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
              >
                <FolderOpen className="w-3.5 h-3.5 text-[var(--accent)]" />
                Open Logs
              </button>
              <div className="relative" ref={toolsRef}>
                <button
                  type="button"
                  aria-expanded={toolsOpen}
                  aria-haspopup="menu"
                  onClick={() => setToolsOpen((v) => !v)}
                  className="px-2.5 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/10 text-[11.5px] text-[#E4E4E7] flex items-center gap-1.5 cursor-pointer"
                >
                  <Wrench className="w-3.5 h-3.5 text-[var(--accent)]" />
                  Tools
                  <ChevronDown className={`w-3 h-3 text-[#A1A1AA] transition-transform ${toolsOpen ? "rotate-180" : ""}`} />
                </button>
                {toolsOpen && (
                  <div
                    role="menu"
                    className="absolute right-0 top-full mt-1.5 w-60 rounded-xl bg-[#121217] border border-white/15 shadow-2xl p-1.5 z-40 space-y-1"
                  >
                    <button
                      type="button"
                      role="menuitem"
                      disabled={busy !== null}
                      onClick={() => {
                        setToolsOpen(false);
                        runTool("Bundle Logs", () => invoke("run_zip_logs", { cfg }));
                      }}
                      className="w-full px-2.5 py-2 rounded-lg hover:bg-[#1D1D24] text-[11.5px] text-[#E4E4E7] flex items-center gap-2 cursor-pointer disabled:opacity-45"
                    >
                      <FileArchive className="w-3.5 h-3.5 text-[var(--accent)]" />
                      <span>Bundle Logs (.zip)</span>
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      disabled={busy !== null}
                      onClick={() => {
                        setToolsOpen(false);
                        runTool("Clear Compiled Cache", () => invoke("clear_shader_cache", { cfg }), true);
                      }}
                      className="w-full px-2.5 py-2 rounded-lg hover:bg-[#1D1D24] text-[11.5px] text-rose-200 flex items-center justify-between cursor-pointer disabled:opacity-45"
                    >
                      <span className="flex items-center gap-2">
                        <Trash2 className="w-3.5 h-3.5" />
                        <span>Clear Compiled Cache</span>
                      </span>
                      <span className="text-[10px] font-mono text-rose-300/75">
                        {status ? `${status.cacheSizeMb.toFixed(0)}M` : ""}
                      </span>
                    </button>
                  </div>
                )}
              </div>
            </>
          }
        />
      </div>

      <div className="flex-1 overflow-y-auto px-5 sm:px-6 py-4">
        <div className={`max-w-[1280px] mx-auto w-full flex flex-col gap-3.5 ${telView === "log" ? "h-full" : ""}`}>
          <CrashCard
            diagnosis={crashDiag}
            copying={copyingDiag}
            onCopyDiagnostics={onCopyDiagnostics}
            onRefresh={onRefreshCrash}
          />
          {latestCrashBundle && (
            <div className="rounded-xl px-4 py-2.5 bg-[#16161C] border border-[var(--accent-border)] flex items-center justify-between gap-3 shrink-0">
              <div className="text-[12px] text-[#E4E4E7] truncate">
                <span className="text-[var(--accent)] font-semibold">Latest Crash Bundle:</span>{" "}
                <span className="font-mono text-[#F4F4F6]">{latestCrashBundle.exceptionCode}</span>{" "}
                <span className="text-[#A1A1AA] truncate">· {latestCrashBundle.faultSite}</span>
              </div>
              <button
                type="button"
                onClick={() => onOpenCrashModal(latestCrashBundle)}
                className="shrink-0 px-3 py-1 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] font-semibold text-[11.5px] cursor-pointer"
              >
                Open Crash Reporter
              </button>
            </div>
          )}
          {consoleOut && (
            <div className="rounded-xl px-3.5 py-2 bg-[#131318] border border-white/10 flex items-start justify-between gap-3 shrink-0">
              <pre className="text-[11px] font-mono text-[#D4D4D8] whitespace-pre-wrap max-h-24 overflow-y-auto">
                {consoleOut}
              </pre>
              <button type="button" onClick={() => setConsoleOut("")} className="text-[#71717A] hover:text-[#F4F4F6] cursor-pointer">
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          )}

          {telView === "charts" ? (
            <div className="space-y-3.5">
              {session.running && liveMetrics && (
                <div className="carbon-panel rounded-xl px-4 py-2.5 border-emerald-400/35 bg-emerald-950/20 flex flex-wrap items-center justify-between gap-3 text-[12px] font-mono tabular-nums">
                  <span className="inline-flex items-center gap-2 text-emerald-300 font-semibold">
                    <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                    LIVE STREAM
                  </span>
                  <div className="flex flex-wrap items-center gap-4 text-[#E4E4E7]">
                    <span>FPS: <strong className="text-[var(--accent-hi)]">{liveMetrics.fps?.toFixed(1) ?? "—"}</strong></span>
                    <span>GPU: <strong className="text-emerald-300">{liveMetrics.gpuBusyPct != null ? `${liveMetrics.gpuBusyPct.toFixed(0)}%` : "—"}</strong></span>
                    <span>Prep: <strong>{liveMetrics.prepMs != null ? `${liveMetrics.prepMs.toFixed(1)} ms` : "—"}</strong></span>
                    <span>P95: <strong>{liveMetrics.presentP95Ms != null ? `${liveMetrics.presentP95Ms.toFixed(1)} ms` : "—"}</strong></span>
                    <span>Draws: <strong>{liveMetrics.drawsPerFrame?.toLocaleString() ?? "—"}</strong></span>
                    <span>VRAM: <strong className="text-[var(--accent)]">{liveMetrics.vramUsedMb && liveMetrics.vramBudgetMb ? `${liveMetrics.vramUsedMb}/${liveMetrics.vramBudgetMb} MB` : liveMetrics.vramText ?? "—"}</strong></span>
                  </div>
                </div>
              )}

              {activeRun && (
                <div className="carbon-panel rounded-xl px-4 py-3 flex flex-wrap items-center justify-between gap-3 border-l-[3px] border-l-[var(--accent)]">
                  <div className="flex flex-wrap items-center gap-2.5 min-w-0">
                    <select
                      value={activeRun.fileName}
                      onChange={(e) => setSelectedRunName(e.target.value)}
                      className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-[var(--accent-border)] text-[12px] font-mono text-[var(--accent-hi)] cursor-pointer"
                    >
                      {runs.map((r) => (
                        <option key={r.fileName} value={r.fileName}>
                          {r.fileName} · {r.modified}
                        </option>
                      ))}
                    </select>
                    {activeRun.durationLabel && (
                      <span className="text-[11px] font-mono text-[#A1A1AA]">{activeRun.durationLabel}</span>
                    )}
                    {activeRun.gameplayStartLabel && (
                      <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-white/[0.06] text-[#A1A1AA]">
                        3D @ {activeRun.gameplayStartLabel}
                      </span>
                    )}
                    <span
                      className={`px-2 py-0.5 rounded-full text-[10px] font-mono border ${
                        activeRun.overBudgetCount > 0 || activeRun.compactionRefusedCount > 0
                          ? "bg-rose-500/15 border-rose-400/35 text-rose-300"
                          : "bg-emerald-500/15 border-emerald-400/30 text-emerald-300"
                      }`}
                    >
                      OVER_BUDGET: {activeRun.overBudgetCount} · Refusals: {activeRun.streamRefusals.toLocaleString()}
                    </span>
                  </div>

                  <div className="flex items-center gap-2 flex-wrap">
                    {hasGameplaySlice && (
                      <div className="flex items-center rounded-lg bg-[#0C0C10] border border-white/[0.12] p-0.5 text-[10.5px] font-mono">
                        <button
                          type="button"
                          onClick={() => setGameplayOnly(true)}
                          className={`px-2 py-1 rounded cursor-pointer ${
                            gameplayOnly ? "bg-[#F4F4F6] text-[#09090B] font-semibold" : "text-[#A1A1AA] hover:text-[#F4F4F6]"
                          }`}
                        >
                          Gameplay
                        </button>
                        <button
                          type="button"
                          onClick={() => setGameplayOnly(false)}
                          className={`px-2 py-1 rounded cursor-pointer ${
                            !gameplayOnly ? "bg-[#F4F4F6] text-[#09090B] font-semibold" : "text-[#A1A1AA] hover:text-[#F4F4F6]"
                          }`}
                        >
                          Full
                        </button>
                      </div>
                    )}
                    <button
                      type="button"
                      onClick={copyRunSummary}
                      className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/15 text-[11.5px] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer"
                    >
                      {copiedSummary ? <Check className="w-3.5 h-3.5 text-emerald-300" /> : <Copy className="w-3.5 h-3.5" />}
                      {copiedSummary ? "Copied!" : "Copy Summary"}
                    </button>
                  </div>
                </div>
              )}

              {/* 6-Card Engineering KPI Strip */}
              <div className="grid grid-cols-2 lg:grid-cols-3 xl:grid-cols-6 gap-2.5">
                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">Gameplay FPS</div>
                  <div className="text-[17px] font-semibold font-mono text-[var(--accent-hi)] mt-0.5">
                    {(activeRun?.frameFpsMedGameplay ?? activeRun?.avgFpsGameplay ?? telemetry?.fpsEstimate)?.toFixed(1) ?? "—"}
                    <span className="text-[11px] text-[#71717A] ml-1">fps</span>
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    {activeRun?.frameMsMedGameplay != null
                      ? `${activeRun.frameMsMedGameplay.toFixed(1)} ms · p90 ${activeRun.frameMsP90Gameplay?.toFixed(1) ?? "—"}`
                      : telemetry?.gapMs != null
                        ? `${telemetry.gapMs.toFixed(1)} ms gap`
                        : "—"}
                  </div>
                </div>

                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">Present Pacing</div>
                  <div className="text-[17px] font-semibold font-mono text-[#F4F4F6] mt-0.5">
                    {activeRun?.presentP50Ms != null ? `${activeRun.presentP50Ms.toFixed(1)}` : "—"}
                    <span className="text-[11px] text-[#71717A] ml-1">ms p50</span>
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    p95 {activeRun?.presentP95Ms?.toFixed(1) ?? "—"} · p99 {activeRun?.presentP99Ms?.toFixed(1) ?? "—"} · jit {activeRun?.presentJitterP50Ms?.toFixed(1) ?? "—"}
                  </div>
                </div>

                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">GPU Active</div>
                  <div className="text-[17px] font-semibold font-mono text-emerald-300 mt-0.5">
                    {activeRun?.gpuBusyMedPct != null ? `${activeRun.gpuBusyMedPct.toFixed(0)}%` : "—"}
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    idle {activeRun?.gpuIdleMedMs?.toFixed(1) ?? "—"}ms · behind {activeRun?.gpuBehindUsMedMs?.toFixed(1) ?? "—"}ms
                  </div>
                </div>

                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">CPU Prep &amp; Flight</div>
                  <div className="text-[17px] font-semibold font-mono text-[#F4F4F6] mt-0.5">
                    {activeRun?.prepMsMedGameplay != null ? `${activeRun.prepMsMedGameplay.toFixed(1)}` : "—"}
                    <span className="text-[11px] text-[#71717A] ml-1">ms prep</span>
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    to_ph {activeRun?.flightToPhasesMedMs?.toFixed(1) ?? "—"} · span {activeRun?.flightSubmitSpanMedMs?.toFixed(1) ?? "—"}
                  </div>
                </div>

                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">DXGI Local VRAM</div>
                  <div className="text-[17px] font-semibold font-mono text-[var(--accent)] mt-0.5">
                    {summaryMedDxgi != null ? `${summaryMedDxgi.toFixed(0)}` : "—"}
                    <span className="text-[11px] text-[#71717A] ml-1">/ {activeRun?.dxgiBudgetMb ?? "—"}M</span>
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    peak {summaryPeakDxgi ?? "—"}M · unnamed {activeRun?.unnamedCardMedGameplayMb ?? activeRun?.lastCensus?.unnamedCardMb ?? "—"}M
                  </div>
                </div>

                <div className="carbon-kpi rounded-xl px-3.5 py-2.5">
                  <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A]">Submit-Ahead &amp; I/O</div>
                  <div className="text-[15px] font-semibold font-mono text-[#E4E4E7] mt-0.5 truncate">
                    {activeRun?.submitAheadActive ? `drain ${activeRun.submitAheadDrainMs?.toFixed(2) ?? "—"} ms` : "Sync / N/A"}
                  </div>
                  <div className="text-[10px] font-mono text-[#A1A1AA] truncate">
                    DS slow: {activeRun?.dstorageSlowReads ?? 0} · SL warns: {activeRun?.streamlineSlowFrameWarns ?? 0}
                  </div>
                </div>
              </div>

              {activeRun && (
                <div className="flex flex-wrap items-center gap-2 text-[10.5px] font-mono">
                  {activeRun.submitAheadActive && (
                    <span className="px-2.5 py-1 rounded-lg bg-emerald-500/10 border border-emerald-400/25 text-emerald-300">
                      Submit-Ahead: {activeRun.submitAheadSubmitsAvg?.toFixed(1)} sub/f · detach {activeRun.submitAheadDetachMs?.toFixed(2)}ms · worker {activeRun.submitAheadWorkerMs?.toFixed(1)}ms · drain {activeRun.submitAheadDrainMs?.toFixed(2)}ms
                    </span>
                  )}
                  <span
                    className={`px-2.5 py-1 rounded-lg border ${
                      (activeRun.dstorageSlowReads ?? 0) > 0
                        ? "bg-amber-500/10 border-amber-400/30 text-amber-200"
                        : "bg-[#101014] border-white/10 text-[#A1A1AA]"
                    }`}
                  >
                    DirectStorage Slow Reads: {activeRun.dstorageSlowReads ?? 0}
                    {activeRun.dstorageLongestWaitMs != null ? ` (max ${activeRun.dstorageLongestWaitMs.toFixed(1)} ms)` : ""}
                  </span>
                  {(activeRun.residencyReclaimCycles ?? 0) > 0 && (
                    <span className="px-2.5 py-1 rounded-lg bg-sky-500/10 border border-sky-400/25 text-sky-200">
                      Residency Reclaim: {activeRun.residencyReclaimCycles} cycles ({activeRun.residencyReclaimMb} MB)
                    </span>
                  )}
                  {activeRun.commitGrowthInfo && (
                    <span className="px-2.5 py-1 rounded-lg bg-[#101014] border border-white/10 text-[#A1A1AA]">
                      Commit Guard: {activeRun.commitGrowthInfo}
                    </span>
                  )}
                  {((activeRun.streamlineSlowFrameWarns ?? 0) > 0 || (activeRun.streamlineOomWarns ?? 0) > 0) && (
                    <span className="px-2.5 py-1 rounded-lg bg-amber-500/12 border border-amber-400/35 text-amber-200">
                      Streamline: {activeRun.streamlineSlowFrameWarns ?? 0} slow/multi · {activeRun.streamlineOomWarns ?? 0} OOM warns
                    </span>
                  )}
                  {activeRun.viseVersion && (
                    <span className="px-2.5 py-1 rounded-lg bg-[#101014] border border-white/10 text-[#A1A1AA]">
                      VISE {activeRun.viseVersion} ({activeRun.viseWarnCount}W / {activeRun.viseErrorCount}E)
                    </span>
                  )}
                </div>
              )}

              <div className="grid grid-cols-1 xl:grid-cols-2 gap-3.5">
                <PresentPacingChart series={displayedPerfSeries} showIntroShade={!activeGameplayOnly && hasGameplaySlice} />
                <GpuBusyPrepChart series={displayedPerfSeries} />
              </div>

              {activeRun?.drawBuckets && activeRun.drawBuckets.length > 0 && (
                <div className="carbon-panel rounded-xl overflow-hidden">
                  <div className="px-5 py-2.5 border-b border-white/[0.1] bg-[#121217] flex items-center justify-between">
                    <span className="text-[12.5px] font-semibold text-[#F4F4F6]">
                      Performance by Draw Density ({activeRun.fileName})
                    </span>
                    <span className="text-[10.5px] font-mono text-[#71717A]">
                      Medians &amp; p90 across steady 5 s windows
                    </span>
                  </div>
                  <div className="overflow-x-auto">
                    <table className="w-full text-[11.5px] font-mono tabular-nums">
                      <thead>
                        <tr className="border-b border-white/[0.08] text-[#71717A] text-left">
                          <th className="px-5 py-2">Scene Density (Draws/f)</th>
                          <th className="px-3 py-2 text-right">Windows</th>
                          <th className="px-3 py-2 text-right">FPS Med</th>
                          <th className="px-3 py-2 text-right">Frame Med</th>
                          <th className="px-3 py-2 text-right">Frame p90</th>
                          <th className="px-3 py-2 text-right">Prep Med</th>
                          <th className="px-3 py-2 text-right">Prep p90</th>
                          <th className="px-5 py-2 text-right">GPU Busy</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-white/[0.05]">
                        {activeRun.drawBuckets.map((b) => (
                          <tr key={b.id} className="hover:bg-white/[0.02]">
                            <td className="px-5 py-1.5 text-[var(--accent-hi)] font-semibold">{b.label}</td>
                            <td className="px-3 py-1.5 text-right text-[#A1A1AA]">{b.windows}</td>
                            <td className="px-3 py-1.5 text-right text-[#F4F4F6] font-semibold">{b.fpsMed.toFixed(1)}</td>
                            <td className="px-3 py-1.5 text-right text-[#D4D4D8]">{b.msMed.toFixed(1)} ms</td>
                            <td className="px-3 py-1.5 text-right text-[#A1A1AA]">{b.msP90.toFixed(1)} ms</td>
                            <td className="px-3 py-1.5 text-right text-[var(--accent)]">{b.prepMedMs.toFixed(2)} ms</td>
                            <td className="px-3 py-1.5 text-right text-[#A1A1AA]">{b.prepP90Ms.toFixed(2)} ms</td>
                            <td className="px-5 py-1.5 text-right text-emerald-300">
                              {b.gpuBusyMedPct != null ? `${b.gpuBusyMedPct.toFixed(0)}%` : "—"}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}

              <VramTimelineChart series={displayedVramSeries} showIntroShade={!activeGameplayOnly && hasGameplaySlice} />
              {activeRun?.lastCensus && <VramBreakdownBar census={activeRun.lastCensus} />}

              <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
                <SparklineChart title="CPU Recording (submit_span)" unit="ms" samples={displayedLegacySamples} accessor={(s) => s.submitSpanMs} color="#34D399" />
                <SparklineChart title="Submit-Thread Peak (max_submit)" unit="ms" samples={displayedLegacySamples} accessor={(s) => s.maxSubmitMs} color="#FBBF24" />
              </div>
            </div>
          ) : telView === "compare" ? (
            <RunCompareView runs={runs} runA={runA} runB={runB} setRunA={setRunA} setRunB={setRunB} gameplayOnly={gameplayOnly} />
          ) : telView === "bench" ? (
            <BenchmarkCompare runs={benchmarks} onRefresh={onRefreshBenchmarks} onDelete={onDeleteBenchmark} />
          ) : (
            <div className="carbon-panel rounded-xl overflow-hidden flex flex-col flex-1 min-h-[420px]">
              <div className="px-4 py-2.5 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex flex-wrap items-center justify-between gap-2 shrink-0">
                <div className="flex items-center gap-1.5 flex-wrap">
                  {["play.log", "play-1.log", "play-2.log", "play-3.log", "vise.log"].map((src) => (
                    <button
                      key={src}
                      type="button"
                      onClick={() => setLogSource(src)}
                      className={`px-2.5 py-1 rounded text-[11px] font-mono cursor-pointer ${
                        logSource === src
                          ? "bg-[#F4F4F6] text-[#09090B] font-semibold"
                          : "bg-[#0C0C10] text-[#A1A1AA] border border-white/10 hover:text-[#F4F4F6]"
                      }`}
                    >
                      {src}
                    </button>
                  ))}
                </div>
                <div className="flex items-center gap-2 flex-wrap">
                  <div className="relative">
                    <Search className="w-3 h-3 text-[#71717A] absolute left-2 top-1/2 -translate-y-1/2" />
                    <input
                      value={logSearch}
                      onChange={(e) => setLogSearch(e.target.value)}
                      placeholder="Filter text..."
                      className="pl-6 pr-2 py-1 rounded bg-[#0C0C10] border border-white/[0.12] text-[11px] font-mono text-[#F4F4F6] w-36 focus:outline-none focus:border-[var(--accent-border)]"
                    />
                  </div>
                  {(
                    [
                      ["all", "All"],
                      ["warn", "Warn/Err"],
                      ["vram", "VRAM"],
                      ["refusal", "Refusals"],
                      ["vise", "VISE/Mods"],
                    ] as const
                  ).map(([id, label]) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setLogFilter(id)}
                      className={`px-2 py-1 rounded text-[10.5px] cursor-pointer ${
                        logFilter === id
                          ? "bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)]"
                          : "bg-[#0C0C10] border border-white/10 text-[#A1A1AA]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
              <div className="px-4 py-1 bg-[#101014] border-b border-white/[0.06] text-[10.5px] font-mono text-[#71717A] flex justify-between">
                <span className="truncate">{logResp?.path || telemetry?.logPath || logSource}</span>
                <span>
                  showing {filteredLines.length} of {logResp?.lines.length ?? 0} tail lines ({logResp?.totalLines ?? 0} total)
                </span>
              </div>
              <pre className="p-4 flex-1 overflow-y-auto bg-[#08080A]/75 text-[11px] font-mono text-[#A1A1AA] whitespace-pre-wrap leading-relaxed">
                {filteredLines.length > 0 ? filteredLines.join("\n") : "No matching log lines."}
              </pre>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
