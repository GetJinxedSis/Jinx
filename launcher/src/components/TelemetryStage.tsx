import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  ArrowRightLeft,
  Check,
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
  SystemStatus,
  TelemetrySample,
  TelemetrySummary,
} from "../types";
import { CrashCard } from "./CrashCard";
import { type CrashBundleInfo } from "./CrashReporterModal";
import { BenchmarkCompare } from "./BenchmarkCompare";

interface VramCensus {
  dxgiLocalMb: number;
  dxgiBudgetMb: number;
  dxgiSharedMb: number;
  dxgiSharedBudgetMb: number;
  layerCardMb: number;
  unnamedCardMb: number;
  freeCardMb: number;
  streamedTexturesMb: number;
  geometryPiecesMb: number;
  textureObjectsMb: number;
  aliasPoolMb: number;
  titleCopiesMb: number;
  fedGraphicsHeapMb: number;
  rayTracingMb: number;
  bindScratchMb: number;
  sharpeningMb: number;
  frameGenerationMb: number;
  rtDsMb: number;
  uavMb: number;
  srvMb: number;
  twinMb: number;
  texheapPooledMb: number;
  texheapTakenMb: number;
  texheapFragMb: number;
  texheapEmptyMb: number;
  keptMipsMb: number;
  retiredWait: number;
}

interface VramSeriesPoint {
  index: number;
  label: string;
  usedMb: number;
  budgetMb: number;
  sharedMb: number;
  overBudget: boolean;
  refusalSpike: boolean;
  isGameplay: boolean;
}

interface PerfSeriesPoint {
  index: number;
  label: string;
  fps: number;
  gapMs: number;
  submitSpanMs: number | null;
  maxSubmitMs: number | null;
  isGameplay: boolean;
}

interface TelemetryRunSummary {
  fileName: string;
  filePath: string;
  modified: string;
  sizeKb: number;
  lineCount: number;
  durationLabel: string | null;
  gameplayStartLabel: string | null;
  introCensusCount: number;
  gameplayCensusCount: number;
  introPerfCount: number;
  gameplayPerfCount: number;
  dxgiBudgetMb: number | null;
  dxgiLocalAvgMb: number | null;
  dxgiLocalPeakMb: number | null;
  dxgiLocalAvgGameplayMb: number | null;
  dxgiLocalPeakGameplayMb: number | null;
  dxgiLocalLastMb: number | null;
  dxgiSharedLastMb: number | null;
  dxgiSharedBudgetMb: number | null;
  streamBudgetFromMb: number | null;
  streamBudgetToMb: number | null;
  streamUsedLastMb: number | null;
  streamCpuMb: number | null;
  streamGpuMb: number | null;
  streamOtherMb: number | null;
  overBudgetCount: number;
  compactionRefusedCount: number;
  streamRefusals: number;
  streamRefusalMb: number;
  avgFps: number | null;
  minFps: number | null;
  avgFpsGameplay: number | null;
  minFpsGameplay: number | null;
  avgGapMs: number | null;
  avgSubmitSpanMs: number | null;
  avgMaxSubmitMs: number | null;
  lastCensus: VramCensus | null;
  vramSeries: VramSeriesPoint[];
  perfSeries: PerfSeriesPoint[];
  viseVersion: string | null;
  viseWarnCount: number;
  viseErrorCount: number;
}

interface TelemetryLogResponse {
  source: string;
  path: string;
  found: boolean;
  totalLines: number;
  lines: string[];
}

type LogFilter = "all" | "warn" | "vram" | "refusal" | "vise";

function SparklineChart({
  title,
  unit,
  samples,
  accessor,
  color,
  higherIsBetter,
}: {
  title: string;
  unit: string;
  samples: TelemetrySample[];
  accessor: (s: TelemetrySample) => number | null;
  color: string;
  higherIsBetter?: boolean;
}) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const points = useMemo(() => {
    return samples
      .map((s, i) => ({ i: s.index || i + 1, v: accessor(s) }))
      .filter((p): p is { i: number; v: number } => p.v !== null && Number.isFinite(p.v));
  }, [samples, accessor]);

  if (points.length < 2) {
    return (
      <div className="noir-panel rounded-2xl p-4 flex flex-col justify-between h-[168px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A39A8E]">{title}</div>
        <div className="text-[12px] text-[#787066] text-center my-auto">
          Run Jinx to populate live {title.toLowerCase()} samples from play.log.
        </div>
      </div>
    );
  }

  const values = points.map((p) => p.v);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const avg = values.reduce((a, b) => a + b, 0) / values.length;
  const lastVal = values[values.length - 1];
  const span = Math.max(max - min, 0.5);
  const padMin = Math.max(0, min - span * 0.12);
  const padMax = max + span * 0.12;
  const padSpan = Math.max(padMax - padMin, 0.5);

  const W = 420;
  const H = 82;
  const coords = points.map((p, idx) => {
    const x = (idx / (points.length - 1)) * W;
    const y = H - ((p.v - padMin) / padSpan) * (H - 8) - 4;
    return { x, y, v: p.v, sample: p.i };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(" ");
  const areaPath = `${linePath} L ${W} ${H} L 0 ${H} Z`;
  const hovered = hoverIdx !== null ? coords[hoverIdx] : null;
  const headlineVal = hovered ? hovered.v : avg;
  const gradId = `grad-${title.replace(/[^a-z0-9]/gi, "")}`;

  return (
    <div className="noir-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A39A8E] font-medium">
            <span>{title}</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-[#F5E8D0]/[0.07] text-[#C8BFB3]">
              {hovered ? `sample #${hovered.sample}` : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold text-[#F5F1EB] font-mono mt-0.5 tabular-nums">
            {headlineVal.toFixed(1)}
            <span className="text-[12px] text-[#A39A8E] ml-1">{unit}</span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#8E8579] space-y-0.5">
          <div>
            {higherIsBetter ? "min" : "min"} {min.toFixed(1)} · peak {max.toFixed(1)}
          </div>
          <div>last {lastVal.toFixed(1)}</div>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[82px] mt-2 overflow-visible cursor-crosshair"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(rel * (coords.length - 1)));
        }}
      >
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.28" />
            <stop offset="100%" stopColor={color} stopOpacity="0.01" />
          </linearGradient>
        </defs>
        <path d={areaPath} fill={`url(#${gradId})`} />
        <path d={linePath} fill="none" stroke={color} strokeWidth="2" strokeLinejoin="round" />
        {hovered && (
          <>
            <line
              x1={hovered.x}
              x2={hovered.x}
              y1={0}
              y2={H}
              stroke="#F5E8D0"
              strokeOpacity="0.22"
              strokeDasharray="3 3"
            />
            <circle cx={hovered.x} cy={hovered.y} r="4" fill={color} stroke="#0B0A09" strokeWidth="1.5" />
          </>
        )}
      </svg>
    </div>
  );
}

function VramTimelineChart({ series, showIntroShade }: { series: VramSeriesPoint[]; showIntroShade?: boolean }) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  if (series.length < 2) {
    return (
      <div className="noir-panel rounded-2xl p-4 flex flex-col justify-between h-[168px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A39A8E]">
          DXGI Local VRAM vs Budget
        </div>
        <div className="text-[12px] text-[#787066] text-center my-auto">
          No vram_census samples found in play.log yet.
        </div>
      </div>
    );
  }

  const maxBudget = Math.max(...series.map((p) => p.budgetMb), 1);
  const maxUsed = Math.max(...series.map((p) => p.usedMb), 1);
  const avgUsed = series.reduce((a, b) => a + b.usedMb, 0) / series.length;
  const lastPt = series[series.length - 1];
  const yMax = Math.max(maxBudget, maxUsed) * 1.08;

  const W = 520;
  const H = 88;
  const coords = series.map((p, idx) => {
    const x = (idx / (series.length - 1)) * W;
    const y = H - (p.usedMb / yMax) * (H - 8) - 4;
    const yBud = H - (p.budgetMb / yMax) * (H - 8) - 4;
    return { x, y, yBud, pt: p };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(" ");
  const budgetPath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.yBud.toFixed(1)}`)
    .join(" ");
  const areaPath = `${linePath} L ${W} ${H} L 0 ${H} Z`;
  const hovered = hoverIdx !== null ? coords[hoverIdx] : null;
  const headlineUsed = hovered ? hovered.pt.usedMb : avgUsed;
  const headlineBudget = hovered ? hovered.pt.budgetMb : lastPt.budgetMb;

  return (
    <div className="noir-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A39A8E] font-medium">
            <span>DXGI Local VRAM vs Budget</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-[#F5E8D0]/[0.07] text-[#C8BFB3]">
              {hovered ? hovered.pt.label : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold text-[#F5F1EB] font-mono mt-0.5 tabular-nums">
            {headlineUsed.toFixed(0)}
            <span className="text-[12px] text-[#A39A8E] ml-1">/ {headlineBudget} MB</span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#8E8579] space-y-0.5">
          <div>peak {maxUsed} MB</div>
          <div>last {lastPt.usedMb} MB · shared {hovered ? hovered.pt.sharedMb : lastPt.sharedMb} MB</div>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[88px] mt-2 overflow-visible cursor-crosshair"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(rel * (coords.length - 1)));
        }}
      >
        <defs>
          <linearGradient id="grad-dxgi-vram" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="#E4B86A" stopOpacity="0.28" />
            <stop offset="100%" stopColor="#E4B86A" stopOpacity="0.02" />
          </linearGradient>
        </defs>
        {showIntroShade && (() => { const firstGp = coords.find((c) => c.pt.isGameplay); return firstGp && firstGp.x > 0 ? <rect x={0} y={0} width={firstGp.x} height={H} fill="#F5E8D0" fillOpacity="0.06" /> : null; })()}
        <path d={areaPath} fill="url(#grad-dxgi-vram)" />
        <path
          d={budgetPath}
          fill="none"
          stroke="#F87171"
          strokeOpacity="0.6"
          strokeWidth="1.25"
          strokeDasharray="4 4"
        />
        <path d={linePath} fill="none" stroke="#E4B86A" strokeWidth="2" strokeLinejoin="round" />
        {coords.map((c, idx) =>
          c.pt.overBudget ? (
            <circle key={`ob-${idx}`} cx={c.x} cy={c.y} r="3.5" fill="#F87171" />
          ) : c.pt.refusalSpike ? (
            <circle key={`rf-${idx}`} cx={c.x} cy={c.y} r="3" fill="#FBBF24" />
          ) : null
        )}
        {hovered && (
          <>
            <line
              x1={hovered.x}
              x2={hovered.x}
              y1={0}
              y2={H}
              stroke="#F5E8D0"
              strokeOpacity="0.22"
              strokeDasharray="3 3"
            />
            <circle cx={hovered.x} cy={hovered.y} r="4.5" fill="#E4B86A" stroke="#0B0A09" strokeWidth="1.5" />
          </>
        )}
      </svg>
    </div>
  );
}

function VramBreakdownBar({ census }: { census: VramCensus }) {
  const segments = [
    { label: "Streamed Tex", mb: census.streamedTexturesMb, color: "bg-[#E4B86A]" },
    { label: "Geom Pieces", mb: census.geometryPiecesMb, color: "bg-sky-400" },
    { label: "Tex Objects", mb: census.textureObjectsMb, color: "bg-emerald-400" },
    { label: "Alias Pool", mb: census.aliasPoolMb, color: "bg-teal-400" },
    { label: "Title Copies", mb: census.titleCopiesMb, color: "bg-indigo-400" },
    { label: "Fed Heap", mb: census.fedGraphicsHeapMb, color: "bg-violet-400" },
    { label: "RT/FG/Sharp", mb: census.rayTracingMb + census.frameGenerationMb + census.sharpeningMb, color: "bg-amber-400" },
    { label: "Unnamed/Driver", mb: census.unnamedCardMb, color: "bg-rose-400/80" },
  ].filter((s) => s.mb > 0);

  const total = Math.max(
    census.dxgiBudgetMb,
    segments.reduce((a, b) => a + b.mb, 0),
    1
  );

  return (
    <div className="noir-panel rounded-xl p-4 space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[12.5px] font-semibold text-[#F5F1EB]">
          VRAM Breakdown (Latest Census)
        </span>
        <span className="text-[11px] font-mono text-[#A39A8E]">
          rt_ds={census.rtDsMb}MB · texheap frag={census.texheapFragMb}MB · empty={census.texheapEmptyMb}MB · kept_mips={census.keptMipsMb}MB · retired_wait={census.retiredWait}
        </span>
      </div>
      <div className="h-3 w-full rounded-full bg-[#0A0908] border border-[#F5E8D0]/10 overflow-hidden flex">
        {segments.map((seg) => {
          const pct = Math.max(1.2, (seg.mb / total) * 100);
          return (
            <div
              key={seg.label}
              title={`${seg.label}: ${seg.mb} MB`}
              style={{ width: `${pct}%` }}
              className={`${seg.color} h-full border-r border-[#0A0908]/50 last:border-r-0`}
            />
          );
        })}
      </div>
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-[10.5px] font-mono text-[#A39A8E]">
        {segments.map((seg) => (
          <span key={seg.label} className="inline-flex items-center gap-1.5">
            <span className={`w-2 h-2 rounded-full ${seg.color}`} />
            {seg.label}: {seg.mb}M
          </span>
        ))}
      </div>
    </div>
  );
}

interface TelemetryStageProps {
  cfg: JinxConfig;
  status: SystemStatus | null;
  session: ActiveSessionInfo;
  telemetry: TelemetrySummary | null;
  benchmarks: BenchmarkRun[];
  telView: "charts" | "log" | "bench";
  setTelView: (v: "charts" | "log" | "bench") => void;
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
  const [runA, setRunA] = useState<string>("play.log");
  const [runB, setRunB] = useState<string>("play-1.log");
  const [copiedSummary, setCopiedSummary] = useState(false);
  const [gameplayOnly, setGameplayOnly] = useState(true);

  const [logSource, setLogSource] = useState<string>("play.log");
  const [logResp, setLogResp] = useState<TelemetryLogResponse | null>(null);
  const [logFilter, setLogFilter] = useState<LogFilter>("all");
  const [logSearch, setLogSearch] = useState("");

  const fetchRuns = async () => {
    try {
      const data = await invoke<TelemetryRunSummary[]>("get_telemetry_runs", { cfg });
      setRuns(data);
      if (data.length > 0 && !data.some((r) => r.fileName === runA)) {
        setRunA(data[0].fileName);
      }
      if (data.length > 1 && !data.some((r) => r.fileName === runB)) {
        setRunB(data[1].fileName);
      }
    } catch {
      // keep existing state on transient error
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
    if (telView === "log") {
      fetchLog(logSource);
    }
  }, [telView, logSource, cfg.runtimeDir]);

  const latestRun = runs[0] ?? null;
  const hasGameplaySlice = (latestRun?.gameplayCensusCount ?? 0) > 0;
  const activeGameplayOnly = gameplayOnly && hasGameplaySlice;

  const displayedVramSeries = useMemo(() => {
    const raw = latestRun?.vramSeries ?? [];
    if (!activeGameplayOnly) return raw;
    const gp = raw.filter((p) => p.isGameplay);
    return gp.length >= 2 ? gp : raw;
  }, [latestRun, activeGameplayOnly]);

  const displayedPerfSamples: TelemetrySample[] = useMemo(() => {
    const raw = latestRun?.perfSeries ?? [];
    if (raw.length >= 2) {
      const filtered = activeGameplayOnly ? raw.filter((p) => p.isGameplay) : raw;
      const use = filtered.length >= 2 ? filtered : raw;
      return use.map((p, idx) => ({
        index: idx + 1,
        fps: p.fps,
        gapMs: p.gapMs,
        submitSpanMs: p.submitSpanMs,
        maxSubmitMs: p.maxSubmitMs,
      }));
    }
    return telemetry?.samples ?? [];
  }, [latestRun, activeGameplayOnly, telemetry]);

  const summaryAvgDxgi = activeGameplayOnly
    ? latestRun?.dxgiLocalAvgGameplayMb ?? latestRun?.dxgiLocalAvgMb ?? null
    : latestRun?.dxgiLocalAvgMb ?? null;
  const summaryPeakDxgi = activeGameplayOnly
    ? latestRun?.dxgiLocalPeakGameplayMb ?? latestRun?.dxgiLocalPeakMb ?? null
    : latestRun?.dxgiLocalPeakMb ?? null;
  const selA = runs.find((r) => r.fileName === runA) ?? runs[0] ?? null;
  const selB = runs.find((r) => r.fileName === runB) ?? runs[1] ?? null;

  const filteredLines = useMemo(() => {
    const src = logResp?.lines ?? telemetry?.tailLines ?? [];
    const q = logSearch.trim().toLowerCase();
    return src.filter((line) => {
      const lc = line.toLowerCase();
      if (logFilter === "warn" && !(lc.includes("warn") || lc.includes("error") || lc.includes("fatal") || lc.includes("panic"))) {
        return false;
      }
      if (logFilter === "vram" && !(lc.includes("vram") || lc.includes("dxgi") || lc.includes("budget") || lc.includes("texheap") || lc.includes("card memory"))) {
        return false;
      }
      if (logFilter === "refusal" && !(lc.includes("refusal") || lc.includes("over_budget") || lc.includes("compaction refused"))) {
        return false;
      }
      if (logFilter === "vise" && !(lc.includes("vise") || lc.includes("emote") || lc.includes("plugin") || lc.includes("script"))) {
        return false;
      }
      if (q && !lc.includes(q)) return false;
      return true;
    });
  }, [logResp, telemetry, logFilter, logSearch]);

  const copyRunSummary = async () => {
    if (!latestRun) return;
    const c = latestRun.lastCensus;
    const md = [
      `### Jinx Run Summary (${latestRun.fileName}, ${activeGameplayOnly ? "Gameplay only" : "Full session"})`,
      `- **Modified:** ${latestRun.modified}${latestRun.durationLabel ? ` (${latestRun.durationLabel})` : ""}`,
      `- **DXGI Local:** avg ${summaryAvgDxgi?.toFixed(0) ?? "-"} MB / peak ${summaryPeakDxgi ?? "-"} MB / budget ${latestRun.dxgiBudgetMb ?? "-"} MB`,
      `- **Pressure:** OVER_BUDGET=${latestRun.overBudgetCount}, compaction_refused=${latestRun.compactionRefusedCount}, stream_refusals=${latestRun.streamRefusals} (${latestRun.streamRefusalMb.toFixed(1)} MB)`,
      `- **Stream Pool:** ${latestRun.streamBudgetFromMb ?? "-"} → ${latestRun.streamBudgetToMb ?? "-"} MB`,
      c ? `- **Pools:** streamed=${c.streamedTexturesMb}MB, geom=${c.geometryPiecesMb}MB, rt_ds=${c.rtDsMb}MB, unnamed=${c.unnamedCardMb}MB, kept_mips=${c.keptMipsMb}MB, frag=${c.texheapFragMb}MB` : null,
      `- **VISE:** ${latestRun.viseVersion ?? "n/a"} (warns=${latestRun.viseWarnCount}, errs=${latestRun.viseErrorCount})`,
    ]
      .filter(Boolean)
      .join("\n");
    try {
      await navigator.clipboard.writeText(md);
      setCopiedSummary(true);
      setTimeout(() => setCopiedSummary(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  const diffRows = selA && selB ? [
    { label: "DXGI Budget (MB)", a: selA.dxgiBudgetMb, b: selB.dxgiBudgetMb, higherBetter: true },
    { label: "DXGI Local Avg (MB)", a: activeGameplayOnly ? (selA.dxgiLocalAvgGameplayMb ?? selA.dxgiLocalAvgMb) : selA.dxgiLocalAvgMb, b: activeGameplayOnly ? (selB.dxgiLocalAvgGameplayMb ?? selB.dxgiLocalAvgMb) : selB.dxgiLocalAvgMb, higherBetter: false },
    { label: "DXGI Local Peak (MB)", a: activeGameplayOnly ? (selA.dxgiLocalPeakGameplayMb ?? selA.dxgiLocalPeakMb) : selA.dxgiLocalPeakMb, b: activeGameplayOnly ? (selB.dxgiLocalPeakGameplayMb ?? selB.dxgiLocalPeakMb) : selB.dxgiLocalPeakMb, higherBetter: false },
    { label: "Unnamed / Driver (MB)", a: selA.lastCensus?.unnamedCardMb ?? null, b: selB.lastCensus?.unnamedCardMb ?? null, higherBetter: false },
    { label: "rt_ds Targets (MB)", a: selA.lastCensus?.rtDsMb ?? null, b: selB.lastCensus?.rtDsMb ?? null, higherBetter: false },
    { label: "kept_mips (MB)", a: selA.lastCensus?.keptMipsMb ?? null, b: selB.lastCensus?.keptMipsMb ?? null, higherBetter: false },
    { label: "texheap frag (MB)", a: selA.lastCensus?.texheapFragMb ?? null, b: selB.lastCensus?.texheapFragMb ?? null, higherBetter: false },
    { label: "Stream Refusals", a: selA.streamRefusals, b: selB.streamRefusals, higherBetter: false },
    { label: "OVER_BUDGET", a: selA.overBudgetCount, b: selB.overBudgetCount, higherBetter: false },
    { label: "Compaction Refused", a: selA.compactionRefusedCount, b: selB.compactionRefusedCount, higherBetter: false },
    { label: "Avg FPS", a: activeGameplayOnly ? (selA.avgFpsGameplay ?? selA.avgFps) : selA.avgFps, b: activeGameplayOnly ? (selB.avgFpsGameplay ?? selB.avgFps) : selB.avgFps, higherBetter: true },
  ] : [];

  return (
    <div className="h-full flex overflow-hidden">
      <aside className="w-[260px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 p-3.5 flex flex-col justify-between overflow-y-auto">
        <div className="space-y-4">
          {session.running && (
            <div className="rounded-xl px-3 py-2 bg-emerald-500/12 border border-emerald-400/35 flex items-center justify-between text-[11px] font-mono text-emerald-300">
              <span className="flex items-center gap-1.5">
                <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
                LIVE STREAMING
              </span>
              <span>PID {session.pid}</span>
            </div>
          )}

          <div className="grid grid-cols-2 gap-2">
            {[
              {
                label: "Last FPS",
                val: telemetry?.fpsEstimate ? telemetry.fpsEstimate.toFixed(1) : "—",
                accent: "text-[#F3D59B]",
              },
              {
                label: "Gap (ms)",
                val: telemetry?.gapMs ? telemetry.gapMs.toFixed(1) : "—",
                accent: "text-[#F5F1EB]",
              },
              {
                label: "DXGI Peak",
                val: latestRun?.dxgiLocalPeakMb ? `${latestRun.dxgiLocalPeakMb}M` : "—",
                accent: "text-emerald-300",
              },
              {
                label: "Budget",
                val: latestRun?.dxgiBudgetMb ? `${latestRun.dxgiBudgetMb}M` : telemetry?.vramText ?? "—",
                accent: "text-[#D7CFC4]",
              },
            ].map((kpi) => (
              <div
                key={kpi.label}
                className="rounded-xl px-3 py-2.5 bg-[#181511] border border-[#F5E8D0]/[0.08]"
              >
                <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#8E8579]">
                  {kpi.label}
                </div>
                <div className={`text-[15px] font-semibold font-mono mt-0.5 truncate ${kpi.accent}`}>
                  {kpi.val}
                </div>
              </div>
            ))}
          </div>

          <div className="space-y-1">
            <div className="px-2 pb-1 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
              View
            </div>
            <button
              onClick={() => setTelView("charts")}
              className={`w-full flex items-center gap-2 px-2.5 py-2 rounded-lg text-[12.5px] font-medium cursor-pointer ${
                telView === "charts"
                  ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                  : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
              }`}
            >
              <Activity className="w-3.5 h-3.5" /> Performance &amp; VRAM
            </button>
            <button
              onClick={() => setTelView("bench")}
              className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium cursor-pointer ${
                telView === "bench"
                  ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                  : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
              }`}
            >
              <span className="flex items-center gap-2">
                <ArrowRightLeft className="w-3.5 h-3.5" /> Bench &amp; Diff
              </span>
              {benchmarks.length + runs.length > 0 && (
                <span
                  className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                    telView === "bench"
                      ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                      : "bg-[#F5E8D0]/[0.08] text-[#A39A8E]"
                  }`}
                >
                  {runs.length}
                </span>
              )}
            </button>
            <button
              onClick={() => setTelView("log")}
              className={`w-full flex items-center gap-2 px-2.5 py-2 rounded-lg text-[12.5px] font-medium cursor-pointer ${
                telView === "log"
                  ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                  : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
              }`}
            >
              <Terminal className="w-3.5 h-3.5" /> Log Explorer
            </button>
          </div>

          <div className="space-y-1.5 pt-2 border-t border-[#F5E8D0]/[0.07]">
            <div className="px-2 pb-1 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
              Quick Tools
            </div>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("NVIDIA Heap 2048 MB", () => invoke("run_nv_profile", { cfg, mb: 2048 }))
              }
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#E7DFD3] flex items-center justify-between cursor-pointer disabled:opacity-45"
            >
              <span className="flex items-center gap-1.5">
                <Wrench className="w-3 h-3 text-[#E4B86A]" /> NV Heap 2048M
              </span>
              <span className="text-[10px] font-mono text-[#8E8579]">10GB+</span>
            </button>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("NVIDIA Heap 1024 MB", () => invoke("run_nv_profile", { cfg, mb: 1024 }))
              }
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#E7DFD3] flex items-center justify-between cursor-pointer disabled:opacity-45"
            >
              <span className="flex items-center gap-1.5">
                <Wrench className="w-3 h-3 text-[#E4B86A]" /> NV Heap 1024M
              </span>
              <span className="text-[10px] font-mono text-[#8E8579]">&lt;9.5GB</span>
            </button>
            <button
              disabled={busy !== null}
              onClick={() => runTool("Bundle Logs", () => invoke("run_zip_logs", { cfg }))}
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#E7DFD3] flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
            >
              <FileArchive className="w-3 h-3 text-[#E4B86A]" /> Bundle Logs (.zip)
            </button>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("Clear Cache", () => invoke("clear_shader_cache", { cfg }), true)
              }
              className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-rose-400/20 text-[11.5px] text-rose-200 flex items-center justify-between cursor-pointer disabled:opacity-45"
            >
              <span className="flex items-center gap-1.5">
                <Trash2 className="w-3 h-3" /> Clear Cache
              </span>
              <span className="text-[10px] font-mono text-rose-300/70">
                {status ? `${status.cacheSizeMb}M` : ""}
              </span>
            </button>
          </div>
        </div>

        <div className="pt-3 border-t border-[#F5E8D0]/[0.07] space-y-1.5">
          <button
            onClick={() => {
              onRefreshAll();
              fetchRuns();
              if (telView === "log") fetchLog(logSource);
            }}
            className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
          >
            <RefreshCw className="w-3.5 h-3.5 text-[#E4B86A]" /> Refresh Telemetry
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "logs" })}
            className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Logs Folder
          </button>
        </div>
      </aside>

      <div className="flex-1 overflow-y-auto p-5 flex flex-col gap-3.5">
        <CrashCard
          diagnosis={crashDiag}
          copying={copyingDiag}
          onCopy={onCopyDiagnostics}
          onRefresh={onRefreshCrash}
        />
        {latestCrashBundle && (
          <div className="rounded-xl px-4 py-2.5 bg-[#1B1611] border border-[#E4B86A]/35 flex items-center justify-between gap-3 shrink-0">
            <div className="text-[12px] text-[#E7DFD3] truncate">
              <span className="text-[#E4B86A] font-semibold">Latest Crash Bundle:</span>{" "}
              <span className="font-mono text-[#F5F1EB]">{latestCrashBundle.exceptionCode}</span>{" "}
              <span className="text-[#9C9388] truncate">· {latestCrashBundle.faultSite}</span>
            </div>
            <button
              onClick={() => onOpenCrashModal(latestCrashBundle)}
              className="shrink-0 px-3 py-1 rounded-lg bg-[#E4B86A] text-[#0B0A09] font-semibold text-[11.5px] cursor-pointer"
            >
              Open Crash Reporter
            </button>
          </div>
        )}
        {consoleOut && (
          <div className="rounded-xl px-3.5 py-2 bg-[#161411] border border-[#F5E8D0]/10 flex items-start justify-between gap-3 shrink-0">
            <pre className="text-[11px] font-mono text-[#D7CFC4] whitespace-pre-wrap max-h-24 overflow-y-auto">
              {consoleOut}
            </pre>
            <button
              onClick={() => setConsoleOut("")}
              className="text-[#8E8579] hover:text-[#F5F1EB] cursor-pointer"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {telView === "charts" ? (
          <div className="space-y-3.5">
            {/* Last-Run Summary Card */}
            {latestRun && (
              <div className="noir-panel rounded-xl px-4 py-3 flex flex-wrap items-center justify-between gap-3 border-l-[3px] border-l-[#E4B86A]">
                <div className="space-y-1 min-w-0">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-[13px] font-semibold text-[#FBF7F0]">
                      Last Run ({latestRun.fileName})
                    </span>
                    <span className="text-[10.5px] font-mono text-[#8E8579]">
                      {latestRun.modified}
                      {latestRun.durationLabel ? ` · ${latestRun.durationLabel}` : ""}
                    </span>
                    {activeGameplayOnly && (latestRun.introCensusCount > 0 || latestRun.introPerfCount > 0) && (
                      <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-[#F5E8D0]/[0.07] text-[#C8BFB3]">
                        excluded {latestRun.introCensusCount} intro census{latestRun.introPerfCount > 0 ? ` · ${latestRun.introPerfCount} perf` : ""}
                      </span>
                    )}
                    <span
                      className={`px-2 py-0.5 rounded-full text-[10px] font-mono border ${
                        latestRun.overBudgetCount > 0 || latestRun.compactionRefusedCount > 0
                          ? "bg-rose-500/15 border-rose-400/35 text-rose-300"
                          : "bg-emerald-500/15 border-emerald-400/30 text-emerald-300"
                      }`}
                    >
                      OVER_BUDGET: {latestRun.overBudgetCount} · Compaction Refused: {latestRun.compactionRefusedCount}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11px] font-mono text-[#C8BFB3]">
                    <span>
                      DXGI: avg {summaryAvgDxgi?.toFixed(0) ?? "-"} / peak {summaryPeakDxgi ?? "-"} /{" "}
                      <span className="text-[#E4B86A]">{latestRun.dxgiBudgetMb ?? "-"} MB</span>
                    </span>
                    <span>
                      Stream Pool: {latestRun.streamBudgetToMb ?? "-"} MB
                      {latestRun.streamBudgetFromMb ? ` (from ${latestRun.streamBudgetFromMb})` : ""}
                    </span>
                    <span>
                      Refusals: {latestRun.streamRefusals.toLocaleString()} ({latestRun.streamRefusalMb.toFixed(1)} MB)
                    </span>
                    {latestRun.viseVersion && (
                      <span>
                        VISE {latestRun.viseVersion} ({latestRun.viseWarnCount}W / {latestRun.viseErrorCount}E)
                      </span>
                    )}
                  </div>
                </div>
                <div className="flex items-center gap-2 shrink-0 flex-wrap">
                  {hasGameplaySlice && (
                    <div className="flex items-center rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/12 p-0.5 text-[10.5px] font-mono">
                      <button type="button" onClick={() => setGameplayOnly(true)} className={`px-2 py-1 rounded cursor-pointer ${gameplayOnly ? "bg-[#E4B86A] text-[#0B0A09] font-semibold" : "text-[#9E9589] hover:text-[#F5F1EB]"}`}>Gameplay only</button>
                      <button type="button" onClick={() => setGameplayOnly(false)} className={`px-2 py-1 rounded cursor-pointer ${!gameplayOnly ? "bg-[#E4B86A] text-[#0B0A09] font-semibold" : "text-[#9E9589] hover:text-[#F5F1EB]"}`}>Full session</button>
                    </div>
                  )}
                  <button
                  type="button"
                  onClick={copyRunSummary}
                  className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/15 text-[11.5px] text-[#E4B86A] flex items-center gap-1.5 cursor-pointer shrink-0"
                >
                  {copiedSummary ? <Check className="w-3.5 h-3.5 text-emerald-300" /> : <Copy className="w-3.5 h-3.5" />}
                  {copiedSummary ? "Copied!" : "Copy Run Summary"}
                </button>
                </div>
              </div>
            )}

            {latestRun?.lastCensus && <VramBreakdownBar census={latestRun.lastCensus} />}

            <VramTimelineChart series={displayedVramSeries} showIntroShade={!activeGameplayOnly && hasGameplaySlice} />

            <div className="grid grid-cols-2 gap-3.5">
              <SparklineChart
                title="Framerate"
                unit="FPS"
                samples={displayedPerfSamples}
                accessor={(s) => s.fps}
                color="#E4B86A"
                higherIsBetter
              />
              <SparklineChart
                title="Frametime (gap)"
                unit="ms"
                samples={displayedPerfSamples}
                accessor={(s) => s.gapMs}
                color="#D97757"
              />
              <SparklineChart
                title="CPU Recording (submit_span)"
                unit="ms"
                samples={displayedPerfSamples}
                accessor={(s) => s.submitSpanMs}
                color="#A6C48A"
              />
              <SparklineChart
                title="Submit-Thread Peak (max_submit)"
                unit="ms"
                samples={displayedPerfSamples}
                accessor={(s) => s.maxSubmitMs}
                color="#E5A93C"
              />
            </div>
          </div>
        ) : telView === "bench" ? (
          <div className="space-y-4">
            {/* Automatic Run-to-Run A/B Diff */}
            <div className="noir-panel rounded-xl overflow-hidden">
              <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.1] bg-[#161310] flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h3 className="text-[13.5px] font-semibold text-[#FBF7F0]">
                    Automatic Run-to-Run A/B Diff
                  </h3>
                  <p className="text-[11px] text-[#9E9589]">
                    Compare any two detected play*.log files without manual F12 benchmarks.
                  </p>
                </div>
                {runs.length >= 2 && (
                  <div className="flex items-center gap-2 text-[11.5px] font-mono">
                    <select
                      value={selA?.fileName ?? ""}
                      onChange={(e) => setRunA(e.target.value)}
                      className="px-2.5 py-1 rounded bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[#F5F1EB]"
                    >
                      {runs.map((r) => (
                        <option key={r.fileName} value={r.fileName}>
                          {r.fileName} ({r.modified.slice(11)})
                        </option>
                      ))}
                    </select>
                    <span className="text-[#8E8579]">vs</span>
                    <select
                      value={selB?.fileName ?? ""}
                      onChange={(e) => setRunB(e.target.value)}
                      className="px-2.5 py-1 rounded bg-[#0E0D0B] border border-[#F5E8D0]/15 text-[#F5F1EB]"
                    >
                      {runs.map((r) => (
                        <option key={r.fileName} value={r.fileName}>
                          {r.fileName} ({r.modified.slice(11)})
                        </option>
                      ))}
                    </select>
                  </div>
                )}
              </div>
              {runs.length < 2 ? (
                <div className="px-5 py-4 text-[12px] text-[#8E8579]">
                  Need at least 2 play*.log files in runtime\logs\ to compare runs.
                </div>
              ) : (
                <div className="overflow-x-auto">
                  <table className="w-full text-[11.5px] font-mono">
                    <thead>
                      <tr className="border-b border-[#F5E8D0]/[0.08] text-[#8E8579] text-left">
                        <th className="px-5 py-2">Metric</th>
                        <th className="px-3 py-2">{selA?.fileName}</th>
                        <th className="px-3 py-2">{selB?.fileName}</th>
                        <th className="px-5 py-2 text-right">Delta (A − B)</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-[#F5E8D0]/[0.05]">
                      {diffRows.map((row) => {
                        const hasBoth = row.a !== null && row.b !== null;
                        const delta = hasBoth ? (row.a as number) - (row.b as number) : null;
                        const good =
                          delta === null || delta === 0
                            ? "text-[#9E9589]"
                            : (row.higherBetter ? delta > 0 : delta < 0)
                              ? "text-emerald-300"
                              : "text-rose-300";
                        return (
                          <tr key={row.label} className="hover:bg-[#F5E8D0]/[0.02]">
                            <td className="px-5 py-1.5 text-[#D7CFC4] font-sans">{row.label}</td>
                            <td className="px-3 py-1.5 text-[#F5F1EB]">
                              {row.a !== null ? Number(row.a).toFixed(row.label.includes("FPS") ? 1 : 0) : "—"}
                            </td>
                            <td className="px-3 py-1.5 text-[#B8AFA3]">
                              {row.b !== null ? Number(row.b).toFixed(row.label.includes("FPS") ? 1 : 0) : "—"}
                            </td>
                            <td className={`px-5 py-1.5 text-right ${good}`}>
                              {delta !== null
                                ? `${delta > 0 ? "+" : ""}${delta.toFixed(row.label.includes("FPS") ? 1 : 0)}`
                                : "—"}
                            </td>
                          </tr>
                        );
                      })}
                    </tbody>
                  </table>
                </div>
              )}
            </div>

            <BenchmarkCompare
              runs={benchmarks}
              onRefresh={onRefreshBenchmarks}
              onDelete={onDeleteBenchmark}
            />
          </div>
        ) : (
          <div className="noir-panel rounded-xl overflow-hidden flex flex-col flex-1 min-h-[420px]">
            <div className="px-4 py-2.5 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex flex-wrap items-center justify-between gap-2 shrink-0">
              <div className="flex items-center gap-1.5 flex-wrap">
                {["play.log", "play-1.log", "play-2.log", "vise.log"].map((src) => (
                  <button
                    key={src}
                    type="button"
                    onClick={() => setLogSource(src)}
                    className={`px-2.5 py-1 rounded text-[11px] font-mono cursor-pointer ${
                      logSource === src
                        ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                        : "bg-[#0E0D0B] text-[#B8AFA3] border border-[#F5E8D0]/10 hover:text-[#F5F1EB]"
                    }`}
                  >
                    {src}
                  </button>
                ))}
              </div>
              <div className="flex items-center gap-2 flex-wrap">
                <div className="relative">
                  <Search className="w-3 h-3 text-[#8E8579] absolute left-2 top-1/2 -translate-y-1/2" />
                  <input
                    value={logSearch}
                    onChange={(e) => setLogSearch(e.target.value)}
                    placeholder="Filter text..."
                    className="pl-6 pr-2 py-1 rounded bg-[#0E0D0B] border border-[#F5E8D0]/12 text-[11px] font-mono text-[#F5F1EB] w-36 focus:outline-none focus:border-[#E4B86A]/50"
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
                        ? "bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#E4B86A]"
                        : "bg-[#0E0D0B] border border-[#F5E8D0]/10 text-[#9E9589]"
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            <div className="px-4 py-1 bg-[#110F0D] border-b border-[#F5E8D0]/[0.06] text-[10.5px] font-mono text-[#8E8579] flex justify-between">
              <span className="truncate">{logResp?.path || telemetry?.logPath || logSource}</span>
              <span>
                showing {filteredLines.length} of {logResp?.lines.length ?? 0} tail lines ({logResp?.totalLines ?? 0} total)
              </span>
            </div>
            <pre className="p-4 flex-1 overflow-y-auto bg-[#0A0908]/75 text-[11px] font-mono text-[#C8BFB3] whitespace-pre-wrap leading-relaxed">
              {filteredLines.length > 0
                ? filteredLines.join("\n")
                : "No matching log lines."}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
}
