import { useState } from "react";
import { ArrowLeftRight, Check, Copy } from "lucide-react";
import { TelemetryRunSummary } from "../types";

interface RunCompareViewProps {
  runs: TelemetryRunSummary[];
  runA: string;
  runB: string;
  setRunA: (name: string) => void;
  setRunB: (name: string) => void;
  gameplayOnly: boolean;
}

interface MetricRow {
  label: string;
  unit: string;
  decimals: number;
  higherBetter: boolean;
  a: number | null;
  b: number | null;
}

function fmt(val: number | null, decimals: number, unit = ""): string {
  if (val === null || !Number.isFinite(val)) return "—";
  return `${val.toFixed(decimals)}${unit}`;
}

function deltaTone(delta: number | null, higherBetter: boolean): string {
  if (delta === null || Math.abs(delta) < 1e-4) return "text-[#A1A1AA]";
  return (higherBetter ? delta > 0 : delta < 0) ? "text-emerald-300" : "text-rose-300";
}

export function RunCompareView({
  runs,
  runA,
  runB,
  setRunA,
  setRunB,
  gameplayOnly,
}: RunCompareViewProps) {
  const [copiedMd, setCopiedMd] = useState(false);

  if (runs.length < 2) {
    return (
      <div className="carbon-panel rounded-xl p-6 text-center space-y-1.5">
        <div className="text-[14px] font-semibold text-[#F4F4F6]">A/B Session Comparison</div>
        <p className="text-[12px] text-[#71717A]">
          Play at least two sessions so <span className="font-mono text-[#A1A1AA]">play.log</span> and{" "}
          <span className="font-mono text-[#A1A1AA]">play-1.log</span> are available in{" "}
          <span className="font-mono text-[#A1A1AA]">runtime\logs\</span>.
        </p>
      </div>
    );
  }

  const selA = runs.find((r) => r.fileName === runA) ?? runs[0];
  const selB = runs.find((r) => r.fileName === runB) ?? runs[1];

  const rows: MetricRow[] = [
    {
      label: "Gameplay FPS (med)",
      unit: " fps",
      decimals: 1,
      higherBetter: true,
      a: selA.frameFpsMedGameplay ?? (gameplayOnly ? selA.avgFpsGameplay : selA.avgFps) ?? null,
      b: selB.frameFpsMedGameplay ?? (gameplayOnly ? selB.avgFpsGameplay : selB.avgFps) ?? null,
    },
    {
      label: "Frametime (med)",
      unit: " ms",
      decimals: 1,
      higherBetter: false,
      a: selA.frameMsMedGameplay ?? (gameplayOnly ? selA.avgGapMsGameplay : selA.avgGapMs) ?? null,
      b: selB.frameMsMedGameplay ?? (gameplayOnly ? selB.avgGapMsGameplay : selB.avgGapMs) ?? null,
    },
    {
      label: "Frametime (p90)",
      unit: " ms",
      decimals: 1,
      higherBetter: false,
      a: selA.frameMsP90Gameplay ?? null,
      b: selB.frameMsP90Gameplay ?? null,
    },
    { label: "Present Pacing p50", unit: " ms", decimals: 1, higherBetter: false, a: selA.presentP50Ms ?? null, b: selB.presentP50Ms ?? null },
    { label: "Present Pacing p95", unit: " ms", decimals: 1, higherBetter: false, a: selA.presentP95Ms ?? null, b: selB.presentP95Ms ?? null },
    { label: "Present Pacing p99", unit: " ms", decimals: 1, higherBetter: false, a: selA.presentP99Ms ?? null, b: selB.presentP99Ms ?? null },
    { label: "Present Jitter (med)", unit: " ms", decimals: 2, higherBetter: false, a: selA.presentJitterP50Ms ?? null, b: selB.presentJitterP50Ms ?? null },
    { label: "GPU Active (med)", unit: "%", decimals: 0, higherBetter: true, a: selA.gpuBusyMedPct ?? null, b: selB.gpuBusyMedPct ?? null },
    { label: "GPU Idle (med)", unit: " ms", decimals: 1, higherBetter: false, a: selA.gpuIdleMedMs ?? null, b: selB.gpuIdleMedMs ?? null },
    { label: "GPU Idle Behind Us", unit: " ms", decimals: 2, higherBetter: false, a: selA.gpuBehindUsMedMs ?? null, b: selB.gpuBehindUsMedMs ?? null },
    { label: "Submit Prep (med)", unit: " ms", decimals: 2, higherBetter: false, a: selA.prepMsMedGameplay ?? null, b: selB.prepMsMedGameplay ?? null },
    { label: "Submit Prep (p90)", unit: " ms", decimals: 2, higherBetter: false, a: selA.prepMsP90Gameplay ?? null, b: selB.prepMsP90Gameplay ?? null },
    { label: "Flight to_phases (med)", unit: " ms", decimals: 1, higherBetter: false, a: selA.flightToPhasesMedMs ?? null, b: selB.flightToPhasesMedMs ?? null },
    { label: "Flight submit_span (med)", unit: " ms", decimals: 1, higherBetter: false, a: selA.flightSubmitSpanMedMs ?? selA.avgSubmitSpanMsGameplay ?? null, b: selB.flightSubmitSpanMedMs ?? selB.avgSubmitSpanMsGameplay ?? null },
    {
      label: "DXGI Local VRAM (med)",
      unit: " MB",
      decimals: 0,
      higherBetter: false,
      a: selA.dxgiLocalMedGameplayMb ?? selA.dxgiLocalAvgGameplayMb ?? selA.dxgiLocalAvgMb ?? null,
      b: selB.dxgiLocalMedGameplayMb ?? selB.dxgiLocalAvgGameplayMb ?? selB.dxgiLocalAvgMb ?? null,
    },
    {
      label: "DXGI Local VRAM (peak)",
      unit: " MB",
      decimals: 0,
      higherBetter: false,
      a: (gameplayOnly ? selA.dxgiLocalPeakGameplayMb : selA.dxgiLocalPeakMb) ?? selA.dxgiLocalPeakMb ?? null,
      b: (gameplayOnly ? selB.dxgiLocalPeakGameplayMb : selB.dxgiLocalPeakMb) ?? selB.dxgiLocalPeakMb ?? null,
    },
    {
      label: "Unnamed / Driver Card (med)",
      unit: " MB",
      decimals: 0,
      higherBetter: false,
      a: selA.unnamedCardMedGameplayMb ?? selA.lastCensus?.unnamedCardMb ?? null,
      b: selB.unnamedCardMedGameplayMb ?? selB.lastCensus?.unnamedCardMb ?? null,
    },
    { label: "OVER_BUDGET Census Ticks", unit: "", decimals: 0, higherBetter: false, a: selA.overBudgetCount, b: selB.overBudgetCount },
    { label: "DirectStorage Slow Reads", unit: "", decimals: 0, higherBetter: false, a: selA.dstorageSlowReads ?? 0, b: selB.dstorageSlowReads ?? 0 },
    { label: "Streamline Slow/Multi Warns", unit: "", decimals: 0, higherBetter: false, a: selA.streamlineSlowFrameWarns ?? 0, b: selB.streamlineSlowFrameWarns ?? 0 },
  ];

  const bucketIds = [
    { id: "light", label: "0.5k–2.5k" },
    { id: "medium", label: "2.5k–5k" },
    { id: "heavy", label: "5k–7.5k" },
    { id: "extreme", label: "7.5k+" },
  ];
  const bucketRows = bucketIds
    .map((meta) => ({
      ...meta,
      a: selA.drawBuckets?.find((b) => b.id === meta.id) ?? null,
      b: selB.drawBuckets?.find((b) => b.id === meta.id) ?? null,
    }))
    .filter((r) => r.a !== null || r.b !== null);

  const copyMarkdownDiff = async () => {
    const lines: string[] = [
      `### Jinx A/B Session Diff: \`${selA.fileName}\` (Candidate) vs \`${selB.fileName}\` (Baseline)`,
      "",
      `| Metric | ${selB.fileName} (Base) | ${selA.fileName} (New) | Delta (New − Base) |`,
      `|---|---:|---:|---:|`,
    ];
    for (const r of rows) {
      if (r.a === null && r.b === null) continue;
      const d = r.a !== null && r.b !== null ? r.a - r.b : null;
      const dStr = d !== null ? `${d > 0 ? "+" : ""}${d.toFixed(r.decimals)}${r.unit}` : "—";
      lines.push(`| ${r.label} | ${fmt(r.b, r.decimals, r.unit)} | ${fmt(r.a, r.decimals, r.unit)} | ${dStr} |`);
    }
    if (bucketRows.length > 0) {
      lines.push(
        "",
        "#### Draw-Density Buckets",
        `| Draws/Frame | Base FPS (n) | New FPS (n) | FPS Delta | Base Prep | New Prep |`,
        `|---|---:|---:|---:|---:|---:|`
      );
      for (const br of bucketRows) {
        const dFps = br.a && br.b ? br.a.fpsMed - br.b.fpsMed : null;
        lines.push(
          `| ${br.label} | ${br.b ? `${br.b.fpsMed.toFixed(1)} (${br.b.windows})` : "—"} | ${br.a ? `${br.a.fpsMed.toFixed(1)} (${br.a.windows})` : "—"} | ${dFps !== null ? `${dFps > 0 ? "+" : ""}${dFps.toFixed(1)}` : "—"} | ${br.b ? `${br.b.prepMedMs.toFixed(2)} ms` : "—"} | ${br.a ? `${br.a.prepMedMs.toFixed(2)} ms` : "—"} |`
        );
      }
    }
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      setCopiedMd(true);
      setTimeout(() => setCopiedMd(false), 1800);
    } catch {
      // ignore
    }
  };

  const headlineCards = [rows[0], rows[1], rows[7], rows[10], rows[14]];

  return (
    <div className="space-y-4">
      <div className="carbon-panel rounded-xl px-5 py-3.5 flex flex-wrap items-center justify-between gap-3 border-l-[3px] border-l-[var(--accent)]">
        <div>
          <h3 className="text-[14px] font-semibold text-[#F4F4F6]">A/B Session Diff Analyzer</h3>
          <p className="text-[11.5px] text-[#A1A1AA]">
            Delta shows Candidate (<span className="font-mono text-[var(--accent-hi)]">{selA.fileName}</span>) minus Baseline (
            <span className="font-mono text-[#A1A1AA]">{selB.fileName}</span>).
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-[11.5px] font-mono">
          <label className="flex items-center gap-1.5 text-[#A1A1AA]">
            <span>Base:</span>
            <select
              value={selB.fileName}
              onChange={(e) => setRunB(e.target.value)}
              className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-white/15 text-[#F4F4F6] cursor-pointer"
            >
              {runs.map((r) => (
                <option key={`b-${r.fileName}`} value={r.fileName}>
                  {r.fileName} ({r.durationLabel ?? r.modified.slice(11)})
                </option>
              ))}
            </select>
          </label>

          <button
            type="button"
            title="Swap Baseline and Candidate"
            onClick={() => {
              setRunA(selB.fileName);
              setRunB(selA.fileName);
            }}
            className="p-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/[0.12] text-[var(--accent)] cursor-pointer"
          >
            <ArrowLeftRight className="w-3.5 h-3.5" />
          </button>

          <label className="flex items-center gap-1.5 text-[var(--accent-hi)]">
            <span>New:</span>
            <select
              value={selA.fileName}
              onChange={(e) => setRunA(e.target.value)}
              className="px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-[var(--accent-border)] text-[var(--accent-hi)] cursor-pointer"
            >
              {runs.map((r) => (
                <option key={`a-${r.fileName}`} value={r.fileName}>
                  {r.fileName} ({r.durationLabel ?? r.modified.slice(11)})
                </option>
              ))}
            </select>
          </label>

          <button
            type="button"
            onClick={copyMarkdownDiff}
            className="px-3 py-1.5 rounded-lg bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)] font-sans font-medium flex items-center gap-1.5 cursor-pointer"
          >
            {copiedMd ? <Check className="w-3.5 h-3.5 text-emerald-300" /> : <Copy className="w-3.5 h-3.5" />}
            {copiedMd ? "Copied Markdown!" : "Copy Markdown Diff"}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-2 lg:grid-cols-5 gap-2.5">
        {headlineCards.map((r) => {
          const d = r.a !== null && r.b !== null ? r.a - r.b : null;
          const pct = d !== null && r.b && Math.abs(r.b) > 0.01 ? (d / r.b) * 100 : null;
          return (
            <div key={r.label} className="carbon-kpi rounded-xl px-3.5 py-2.5 space-y-0.5">
              <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#71717A] truncate">
                {r.label}
              </div>
              <div className="text-[16px] font-mono font-semibold text-[#F4F4F6]">
                {fmt(r.a, r.decimals, r.unit)}
              </div>
              <div className={`text-[11px] font-mono ${deltaTone(d, r.higherBetter)}`}>
                {d !== null
                  ? `${d > 0 ? "+" : ""}${d.toFixed(r.decimals)}${r.unit}${
                      pct !== null ? ` (${pct > 0 ? "+" : ""}${pct.toFixed(1)}%)` : ""
                    }`
                  : `base ${fmt(r.b, r.decimals, r.unit)}`}
              </div>
            </div>
          );
        })}
      </div>

      {bucketRows.length > 0 && (
        <div className="carbon-panel rounded-xl overflow-hidden">
          <div className="px-5 py-2.5 border-b border-white/[0.1] bg-[#121217] flex items-center justify-between">
            <span className="text-[12.5px] font-semibold text-[#F4F4F6]">
              Draw-Density Bucket Comparison
            </span>
            <span className="text-[10.5px] font-mono text-[#71717A]">
              Apples-to-apples performance by scene complexity
            </span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-[11.5px] font-mono tabular-nums">
              <thead>
                <tr className="border-b border-white/[0.08] text-[#71717A] text-left">
                  <th className="px-5 py-2">Draws/Frame</th>
                  <th className="px-3 py-2">Base FPS (n)</th>
                  <th className="px-3 py-2">New FPS (n)</th>
                  <th className="px-3 py-2 text-right">FPS Δ</th>
                  <th className="px-3 py-2 text-right">ms Med Δ</th>
                  <th className="px-3 py-2 text-right">Prep Med Δ</th>
                  <th className="px-5 py-2 text-right">GPU% Δ</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-white/[0.05]">
                {bucketRows.map((br) => {
                  const dFps = br.a && br.b ? br.a.fpsMed - br.b.fpsMed : null;
                  const dMs = br.a && br.b ? br.a.msMed - br.b.msMed : null;
                  const dPrep = br.a && br.b ? br.a.prepMedMs - br.b.prepMedMs : null;
                  const dGpu =
                    br.a?.gpuBusyMedPct != null && br.b?.gpuBusyMedPct != null
                      ? br.a.gpuBusyMedPct - br.b.gpuBusyMedPct
                      : null;
                  return (
                    <tr key={br.id} className="hover:bg-white/[0.02]">
                      <td className="px-5 py-1.5 text-[var(--accent-hi)] font-semibold">{br.label}</td>
                      <td className="px-3 py-1.5 text-[#A1A1AA]">
                        {br.b ? `${br.b.fpsMed.toFixed(1)} (${br.b.windows})` : "—"}
                      </td>
                      <td className="px-3 py-1.5 text-[#F4F4F6]">
                        {br.a ? `${br.a.fpsMed.toFixed(1)} (${br.a.windows})` : "—"}
                      </td>
                      <td className={`px-3 py-1.5 text-right ${deltaTone(dFps, true)}`}>
                        {dFps !== null ? `${dFps > 0 ? "+" : ""}${dFps.toFixed(1)}` : "—"}
                      </td>
                      <td className={`px-3 py-1.5 text-right ${deltaTone(dMs, false)}`}>
                        {dMs !== null ? `${dMs > 0 ? "+" : ""}${dMs.toFixed(1)} ms` : "—"}
                      </td>
                      <td className={`px-3 py-1.5 text-right ${deltaTone(dPrep, false)}`}>
                        {dPrep !== null ? `${dPrep > 0 ? "+" : ""}${dPrep.toFixed(2)} ms` : "—"}
                      </td>
                      <td className={`px-5 py-1.5 text-right ${deltaTone(dGpu, true)}`}>
                        {dGpu !== null ? `${dGpu > 0 ? "+" : ""}${dGpu.toFixed(0)}%` : "—"}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      <div className="carbon-panel rounded-xl overflow-hidden">
        <div className="px-5 py-2.5 border-b border-white/[0.1] bg-[#121217] text-[12.5px] font-semibold text-[#F4F4F6]">
          Full Telemetry Diff
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-[11.5px] font-mono tabular-nums">
            <thead>
              <tr className="border-b border-white/[0.08] text-[#71717A] text-left">
                <th className="px-5 py-2">Metric</th>
                <th className="px-3 py-2">{selB.fileName} (Base)</th>
                <th className="px-3 py-2">{selA.fileName} (New)</th>
                <th className="px-5 py-2 text-right">Delta (New − Base)</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.05]">
              {rows.map((row) => {
                const delta = row.a !== null && row.b !== null ? row.a - row.b : null;
                return (
                  <tr key={row.label} className="hover:bg-white/[0.02]">
                    <td className="px-5 py-1.5 text-[#D4D4D8] font-sans">{row.label}</td>
                    <td className="px-3 py-1.5 text-[#A1A1AA]">{fmt(row.b, row.decimals, row.unit)}</td>
                    <td className="px-3 py-1.5 text-[#F4F4F6]">{fmt(row.a, row.decimals, row.unit)}</td>
                    <td className={`px-5 py-1.5 text-right ${deltaTone(delta, row.higherBetter)}`}>
                      {delta !== null ? `${delta > 0 ? "+" : ""}${delta.toFixed(row.decimals)}${row.unit}` : "—"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
