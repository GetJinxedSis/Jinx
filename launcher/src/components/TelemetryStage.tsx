import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Activity,
  ArrowRightLeft,
  FileArchive,
  FolderOpen,
  RefreshCw,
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
      .map((s, i) => ({ i, v: accessor(s) }))
      .filter((p): p is { i: number; v: number } => p.v !== null && Number.isFinite(p.v));
  }, [samples, accessor]);

  if (points.length < 2) {
    return (
      <div className="noir-panel rounded-2xl p-5 flex flex-col justify-between h-[185px]">
        <div className="text-[11.5px] uppercase tracking-[0.14em] text-[#A39A8E]">{title}</div>
        <div className="text-[12.5px] text-[#787066] text-center my-auto">
          Run Jinx to populate live {title.toLowerCase()} samples from play.log.
        </div>
      </div>
    );
  }

  const values = points.map((p) => p.v);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const avg = values.reduce((a, b) => a + b, 0) / values.length;
  const span = Math.max(max - min, 0.5);
  const padMin = Math.max(0, min - span * 0.12);
  const padMax = max + span * 0.12;
  const padSpan = Math.max(padMax - padMin, 0.5);

  const W = 420;
  const H = 96;
  const coords = points.map((p, idx) => {
    const x = (idx / (points.length - 1)) * W;
    const y = H - ((p.v - padMin) / padSpan) * (H - 8) - 4;
    return { x, y, v: p.v };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(" ");
  const areaPath = `${linePath} L ${W} ${H} L 0 ${H} Z`;
  const active = hoverIdx !== null ? coords[hoverIdx] : coords[coords.length - 1];
  const gradId = `grad-${title.replace(/[^a-z0-9]/gi, "")}`;

  return (
    <div className="noir-panel rounded-2xl p-5 flex flex-col justify-between">
      <div className="flex items-start justify-between">
        <div>
          <div className="text-[11px] uppercase tracking-[0.14em] text-[#A39A8E] font-medium">
            {title}
          </div>
          <div className="text-2xl font-semibold text-[#F5F1EB] font-mono mt-1">
            {active.v.toFixed(1)}
            <span className="text-[12px] text-[#A39A8E] ml-1">{unit}</span>
          </div>
        </div>
        <div className="text-right font-mono text-[11px] text-[#8E8579] space-y-0.5">
          <div>avg {avg.toFixed(1)}</div>
          <div>
            {higherIsBetter ? "peak" : "min"} {(higherIsBetter ? max : min).toFixed(1)} ·{" "}
            {higherIsBetter ? "low" : "max"} {(higherIsBetter ? min : max).toFixed(1)}
          </div>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[96px] mt-3 overflow-visible"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const frac = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(frac * (coords.length - 1)));
        }}
      >
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.32" />
            <stop offset="100%" stopColor={color} stopOpacity="0.0" />
          </linearGradient>
        </defs>
        <path d={areaPath} fill={`url(#${gradId})`} />
        <path d={linePath} fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" />
        <circle cx={active.x} cy={active.y} r="3.8" fill={color} stroke="#0B0A09" strokeWidth="2" />
      </svg>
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
                label: "Submit",
                val: telemetry?.submitSpanMs ? `${telemetry.submitSpanMs.toFixed(1)}ms` : "—",
                accent: "text-emerald-300",
              },
              {
                label: "VRAM",
                val: telemetry?.vramText ?? "—",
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
              <Activity className="w-3.5 h-3.5" /> Performance Charts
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
                <ArrowRightLeft className="w-3.5 h-3.5" /> F12 Benchmarks (A/B)
              </span>
              {benchmarks.length > 0 && (
                <span
                  className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                    telView === "bench"
                      ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                      : "bg-[#F5E8D0]/[0.08] text-[#A39A8E]"
                  }`}
                >
                  {benchmarks.length}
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
              <Terminal className="w-3.5 h-3.5" /> play.log Tail
            </button>
          </div>

          <div className="space-y-1.5">
            <div className="px-2 pb-0.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#A39A8E]">
              Maintenance Tools
            </div>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("NVIDIA Heap 2048 MB", () => invoke("run_nv_profile", { cfg, mb: 2048 }))
              }
              className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center justify-between cursor-pointer"
            >
              <span className="text-[12px] text-[#EFEAE2] flex items-center gap-2">
                <Wrench className="w-3.5 h-3.5 text-[#E4B86A]" /> NV Heap 2048 MB
              </span>
              <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                UAC
              </span>
            </button>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("NVIDIA Heap 1024 MB", () => invoke("run_nv_profile", { cfg, mb: 1024 }))
              }
              className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center justify-between cursor-pointer"
            >
              <span className="text-[12px] text-[#EFEAE2] flex items-center gap-2">
                <Wrench className="w-3.5 h-3.5 text-[#E4B86A]" /> NV Heap 1024 MB
              </span>
              <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                UAC
              </span>
            </button>
            <button
              disabled={busy !== null}
              onClick={() => runTool("Bundle Logs", () => invoke("run_zip_logs", { cfg }))}
              className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center gap-2 text-[12px] text-[#EFEAE2] cursor-pointer"
            >
              <FileArchive className="w-3.5 h-3.5 text-emerald-400" /> Zip Anonymized Logs
            </button>
            <button
              disabled={busy !== null}
              onClick={() =>
                runTool("Clear Cache", () => invoke("clear_shader_cache", { cfg }), true)
              }
              className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-rose-950/35 border border-[#F5E8D0]/10 hover:border-rose-400/35 text-left flex items-center justify-between text-[12px] text-[#EFEAE2] cursor-pointer"
            >
              <span className="flex items-center gap-2">
                <Trash2 className="w-3.5 h-3.5 text-rose-400" /> Clear Cache
              </span>
              <span className="text-[10.5px] font-mono text-[#8E8579]">
                {status?.cacheSizeMb.toFixed(0) ?? 0} MB
              </span>
            </button>
          </div>
        </div>

        <div className="pt-3 border-t border-[#F5E8D0]/[0.07] flex gap-1.5">
          <button
            onClick={onRefreshAll}
            className="flex-1 px-2.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11px] text-[#E7DFD3] flex items-center justify-center gap-1 cursor-pointer"
          >
            <RefreshCw className="w-3 h-3 text-[#E4B86A]" /> Refresh
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "logs" })}
            className="flex-1 px-2.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11px] text-[#E7DFD3] flex items-center justify-center gap-1 cursor-pointer"
          >
            <FolderOpen className="w-3 h-3 text-[#E4B86A]" /> Logs Dir
          </button>
        </div>
      </aside>

      <div className="flex-1 flex flex-col overflow-hidden p-5 gap-3.5">
        <CrashCard
          diagnosis={crashDiag}
          copying={copyingDiag}
          onCopyDiagnostics={onCopyDiagnostics}
          onRefresh={onRefreshCrash}
        />
        {latestCrashBundle && (
          <div className="rounded-xl bg-[#191412] border border-[#E4B86A]/25 px-4 py-2.5 flex items-center justify-between gap-3 shrink-0">
            <div className="text-[12px] min-w-0">
              <span className="text-[#E4B86A] font-semibold">Latest Crash Bundle:</span>{" "}
              <span className="font-mono text-[#F5F1EB]">{latestCrashBundle.exceptionCode}</span>{" "}
              <span className="text-[#9C9388] truncate">· {latestCrashBundle.faultSite}</span>
            </div>
            <button
              onClick={() => onOpenCrashModal(latestCrashBundle)}
              className="gold-cta px-3 py-1.5 rounded-lg text-[11.5px] font-semibold shrink-0 cursor-pointer"
            >
              Open Crash Reporter
            </button>
          </div>
        )}
        {consoleOut && (
          <div className="relative rounded-xl bg-[#0A0908] border border-[#E4B86A]/30 px-3.5 py-2.5 text-[11.5px] font-mono text-[#E4B86A] flex items-start justify-between gap-3 shrink-0">
            <pre className="whitespace-pre-wrap max-h-20 overflow-y-auto flex-1">{consoleOut}</pre>
            <button
              onClick={() => setConsoleOut("")}
              className="text-[#8E8579] hover:text-[#F5F1EB] cursor-pointer shrink-0"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </div>
        )}

        {telView === "charts" ? (
          <div className="flex-1 grid grid-cols-2 grid-rows-2 gap-3.5 min-h-0">
            <SparklineChart
              title="Framerate"
              unit="FPS"
              samples={telemetry?.samples ?? []}
              accessor={(s) => s.fps}
              color="#E4B86A"
              higherIsBetter
            />
            <SparklineChart
              title="Frametime (gap)"
              unit="ms"
              samples={telemetry?.samples ?? []}
              accessor={(s) => s.gapMs}
              color="#D97757"
            />
            <SparklineChart
              title="CPU Recording (submit_span)"
              unit="ms"
              samples={telemetry?.samples ?? []}
              accessor={(s) => s.submitSpanMs}
              color="#A6C48A"
            />
            <SparklineChart
              title="Submit-Thread Peak (max_submit)"
              unit="ms"
              samples={telemetry?.samples ?? []}
              accessor={(s) => s.maxSubmitMs}
              color="#E5A93C"
            />
          </div>
        ) : telView === "bench" ? (
          <BenchmarkCompare
            runs={benchmarks}
            onRefresh={onRefreshBenchmarks}
            onDelete={onDeleteBenchmark}
          />
        ) : (
          <div className="noir-panel rounded-xl overflow-hidden flex flex-col flex-1 min-h-0">
            <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between shrink-0">
              <span className="text-[13.5px] font-semibold text-[#FBF7F0]">play.log Tail</span>
              <span className="text-[11px] font-mono text-[#8E8579] truncate max-w-md">
                {telemetry?.logPath || "No play.log yet"}
              </span>
            </div>
            <pre className="p-4 flex-1 overflow-y-auto bg-[#0A0908]/75 text-[11.5px] font-mono text-[#C8BFB3] whitespace-pre-wrap leading-relaxed">
              {telemetry?.found ? telemetry.tailLines.join("\n") : "No play.log found yet."}
            </pre>
          </div>
        )}
      </div>
    </div>
  );
}
