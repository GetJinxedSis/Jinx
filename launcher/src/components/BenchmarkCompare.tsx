import { useEffect, useState } from "react";
import { ArrowRightLeft, RefreshCw, Trash2 } from "lucide-react";
import { BenchmarkRun } from "../types";

interface Props {
  runs: BenchmarkRun[];
  onRefresh: () => void;
  onDelete: (id: string) => void;
}

function fmtDate(unix: number): string {
  if (!unix) return "—";
  try {
    return new Date(unix * 1000).toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  } catch {
    return String(unix);
  }
}

function deltaBadge(a: number, b: number, higherIsBetter: boolean, unit = "") {
  if (!Number.isFinite(a) || !Number.isFinite(b) || Math.abs(a) < 1e-4) {
    return <span className="text-[#7C7368]">—</span>;
  }
  const diff = b - a;
  const pct = (diff / Math.abs(a)) * 100;
  const good = higherIsBetter ? diff >= 0 : diff <= 0;
  const neutral = Math.abs(pct) < 1.0;
  const cls = neutral
    ? "text-[#A39A8E] bg-[#F5E8D0]/[0.06]"
    : good
      ? "text-emerald-300 bg-emerald-500/15 border border-emerald-400/25"
      : "text-rose-300 bg-rose-500/15 border border-rose-400/25";
  const sign = diff > 0 ? "+" : "";
  return (
    <span className={`px-2 py-0.5 rounded font-mono text-[11px] ${cls}`}>
      {sign}
      {diff.toFixed(1)}
      {unit} ({sign}
      {pct.toFixed(1)}%)
    </span>
  );
}

export function BenchmarkCompare({ runs, onRefresh, onDelete }: Props) {
  const [runAId, setRunAId] = useState<string>("");
  const [runBId, setRunBId] = useState<string>("");

  useEffect(() => {
    if (runs.length > 0 && !runs.some((r) => r.id === runAId)) {
      setRunAId(runs[Math.min(1, runs.length - 1)].id);
    }
    if (runs.length > 0 && !runs.some((r) => r.id === runBId)) {
      setRunBId(runs[0].id);
    }
  }, [runs, runAId, runBId]);

  const runA = runs.find((r) => r.id === runAId) ?? null;
  const runB = runs.find((r) => r.id === runBId) ?? null;

  if (runs.length === 0) {
    return (
      <div className="noir-panel rounded-xl px-5 py-4 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3.5 min-w-0">
          <div className="w-9 h-9 rounded-lg bg-[#E4B86A]/10 border border-[#E4B86A]/25 flex items-center justify-center shrink-0">
            <ArrowRightLeft className="w-4 h-4 text-[#E4B86A]" />
          </div>
          <div className="min-w-0">
            <div className="text-[13.5px] font-semibold text-[#F5F1EB]">
              No Saved F12 Benchmarks Yet
            </div>
            <p className="text-[12px] text-[#9E9589] leading-relaxed mt-0.5">
              Press <kbd className="px-1.5 py-0.5 rounded bg-[#1D1915] border border-[#E4B86A]/35 text-[#F3D59B] font-mono text-[11px]">F12</kbd>{" "}
              in-game (or click <strong>Timed Benchmark</strong> inside the F10 drawer) to record a 30-second frametime &amp; VRAM run into{" "}
              <code className="text-[#E4B86A]">logs/benchmarks/</code>.
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={onRefresh}
          className="px-3.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/15 text-[12px] text-[#F5F1EB] flex items-center gap-1.5 shrink-0 cursor-pointer"
        >
          <RefreshCw className="w-3.5 h-3.5 text-[#E4B86A]" /> Check Again
        </button>
      </div>
    );
  }

  // Dual overlaid sparkline SVG
  const renderOverlayGraph = () => {
    const aPts = runA?.sparklineMs ?? [];
    const bPts = runB?.sparklineMs ?? [];
    const all = [...aPts, ...bPts].filter((v) => Number.isFinite(v));
    if (all.length < 2) return null;
    const maxV = Math.max(...all, 33.3);
    const W = 640;
    const H = 110;
    const toPath = (pts: number[]) =>
      pts
        .map((v, i) => {
          const x = (i / Math.max(pts.length - 1, 1)) * W;
          const y = H - (v / maxV) * (H - 12) - 6;
          return `${i === 0 ? "M" : "L"} ${x.toFixed(1)} ${y.toFixed(1)}`;
        })
        .join(" ");
    const y60 = H - (16.667 / maxV) * (H - 12) - 6;

    return (
      <div className="noir-panel rounded-xl p-4 space-y-2">
        <div className="flex items-center justify-between text-[11px] font-mono">
          <span className="uppercase tracking-[0.14em] text-[#A39A8E]">
            Frametime Overlay (lower is smoother)
          </span>
          <div className="flex items-center gap-4">
            <span className="flex items-center gap-1.5 text-[#A39A8E]">
              <span className="w-3 h-0.5 bg-[#7DD3FC] inline-block" /> Run A (Baseline)
            </span>
            <span className="flex items-center gap-1.5 text-[#F3D59B]">
              <span className="w-3 h-0.5 bg-[#E4B86A] inline-block" /> Run B (Candidate)
            </span>
          </div>
        </div>
        <svg viewBox={`0 0 ${W} ${H}`} className="w-full h-[110px]">
          <line x1="0" y1={y60} x2={W} y2={y60} stroke="#E4B86A" strokeOpacity="0.2" strokeDasharray="4 4" />
          {aPts.length >= 2 && (
            <path d={toPath(aPts)} fill="none" stroke="#7DD3FC" strokeWidth="1.8" strokeOpacity="0.85" />
          )}
          {bPts.length >= 2 && runB?.id !== runA?.id && (
            <path d={toPath(bPts)} fill="none" stroke="#E4B86A" strokeWidth="2.0" />
          )}
        </svg>
      </div>
    );
  };

  return (
    <div className="flex-1 flex flex-col gap-3.5 overflow-y-auto pr-1">
      {/* Run Selectors */}
      <div className="noir-panel rounded-xl p-4 grid grid-cols-1 md:grid-cols-2 gap-3">
        {[
          { label: "Run A (Baseline)", accent: "text-sky-300", val: runAId, set: setRunAId, run: runA },
          { label: "Run B (Candidate)", accent: "text-[#E4B86A]", val: runBId, set: setRunBId, run: runB },
        ].map((slot) => (
          <div key={slot.label} className="space-y-1.5">
            <div className="flex items-center justify-between">
              <span className={`text-[10.5px] font-mono uppercase tracking-[0.14em] ${slot.accent}`}>
                {slot.label}
              </span>
              {slot.run && (
                <button
                  type="button"
                  title="Delete this benchmark capture"
                  onClick={() => onDelete(slot.run!.id)}
                  className="text-[#8E8579] hover:text-rose-300 p-1 cursor-pointer"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              )}
            </div>
            <select
              value={slot.val}
              onChange={(e) => slot.set(e.target.value)}
              className="w-full px-3 py-2 rounded-lg bg-[#0D0C0A] border border-[#F5E8D0]/15 text-[12px] text-[#F5F1EB] font-mono focus:border-[#E4B86A] focus:outline-none cursor-pointer"
            >
              {runs.map((r) => (
                <option key={r.id} value={r.id} className="bg-[#14120F]">
                  {fmtDate(r.startedUnix)} · {r.avgFps.toFixed(1)} FPS · {r.badge} ({r.durationSecs.toFixed(0)}s)
                </option>
              ))}
            </select>
          </div>
        ))}
      </div>

      {renderOverlayGraph()}

      {runA && runB && (
        <div className="noir-panel rounded-xl overflow-hidden">
          <table className="w-full text-left border-collapse">
            <thead>
              <tr className="border-b border-[#F5E8D0]/10 bg-[#181512] text-[10.5px] font-mono uppercase tracking-wider text-[#9E9589]">
                <th className="px-4 py-2.5">Metric</th>
                <th className="px-4 py-2.5 text-sky-300">Run A ({runA.badge})</th>
                <th className="px-4 py-2.5 text-[#E4B86A]">Run B ({runB.badge})</th>
                <th className="px-4 py-2.5">Delta (B vs A)</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#F5E8D0]/[0.06] text-[12.5px] font-mono">
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">Average FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.avgFps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.avgFps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.avgFps, runB.avgFps, true)}</td>
              </tr>
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">1% Low FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.low1Fps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.low1Fps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.low1Fps, runB.low1Fps, true)}</td>
              </tr>
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">0.1% Low FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.low01Fps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.low01Fps.toFixed(1)} FPS</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.low01Fps, runB.low01Fps, true)}</td>
              </tr>
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">Avg Frametime</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.avgMs.toFixed(2)} ms</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.avgMs.toFixed(2)} ms</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.avgMs, runB.avgMs, false, "ms")}</td>
              </tr>
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">Hitches (&gt;1.5× med)</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.hitchCount}</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.hitchCount}</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.hitchCount, runB.hitchCount, false)}</td>
              </tr>
              <tr>
                <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">Peak DXGI VRAM</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runA.peakVramMb} MB</td>
                <td className="px-4 py-2.5 text-[#F5F1EB]">{runB.peakVramMb} MB</td>
                <td className="px-4 py-2.5">{deltaBadge(runA.peakVramMb, runB.peakVramMb, false, "MB")}</td>
              </tr>
              {(runA.avgTempC !== null || runB.avgTempC !== null) && (
                <tr>
                  <td className="px-4 py-2.5 text-[#C8BFB3] font-sans">Avg GPU Temp / Power</td>
                  <td className="px-4 py-2.5 text-[#F5F1EB]">
                    {runA.avgTempC ? `${runA.avgTempC.toFixed(0)}°C` : "—"}
                    {runA.avgPowerW ? ` · ${runA.avgPowerW.toFixed(0)}W` : ""}
                  </td>
                  <td className="px-4 py-2.5 text-[#F5F1EB]">
                    {runB.avgTempC ? `${runB.avgTempC.toFixed(0)}°C` : "—"}
                    {runB.avgPowerW ? ` · ${runB.avgPowerW.toFixed(0)}W` : ""}
                  </td>
                  <td className="px-4 py-2.5 text-[#8E8579]">NVML</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
