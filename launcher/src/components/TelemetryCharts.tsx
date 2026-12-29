import { useMemo, useState } from "react";
import {
  PerfSeriesPoint,
  TelemetrySample,
  VramCensus,
  VramSeriesPoint,
} from "../types";

export function SparklineChart({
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
      <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between h-[168px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A1A1AA]">{title}</div>
        <div className="text-[12px] text-[#71717A] text-center my-auto">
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
    <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A1A1AA] font-medium">
            <span>{title}</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-white/[0.06] border border-white/[0.08] text-[#A1A1AA]">
              {hovered ? `sample #${hovered.sample}` : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold text-[#F4F4F6] font-mono mt-0.5 tabular-nums">
            {headlineVal.toFixed(1)}
            <span className="text-[12px] text-[#A1A1AA] ml-1">{unit}</span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#71717A] space-y-0.5">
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
        <line x1={0} x2={W} y1={H * 0.25} y2={H * 0.25} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.5} y2={H * 0.5} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.75} y2={H * 0.75} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <path d={areaPath} fill={`url(#${gradId})`} />
        <path d={linePath} fill="none" stroke={color} strokeWidth="2" strokeLinejoin="round" />
        {hovered && (
          <>
            <line x1={hovered.x} x2={hovered.x} y1={0} y2={H} stroke="rgba(255,255,255,0.22)" strokeDasharray="3 3" />
            <circle cx={hovered.x} cy={hovered.y} r="4" fill={color} stroke="#08080A" strokeWidth="1.5" />
          </>
        )}
      </svg>
    </div>
  );
}

export function PresentPacingChart({
  series,
  showIntroShade,
}: {
  series: PerfSeriesPoint[];
  showIntroShade?: boolean;
}) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  if (series.length < 2) {
    return (
      <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between h-[188px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A1A1AA]">
          Frametime &amp; Present P95 Envelope
        </div>
        <div className="text-[12px] text-[#71717A] text-center my-auto">
          Run Jinx to populate frametime &amp; present pacing samples from play.log.
        </div>
      </div>
    );
  }

  const allVals = series.flatMap((p) =>
    [p.gapMs, p.presentP95Ms ?? null].filter((v): v is number => v !== null && Number.isFinite(v))
  );
  const minVal = Math.max(0, Math.min(...allVals) * 0.85);
  const maxVal = Math.max(...allVals, 16.7) * 1.08;
  const span = Math.max(maxVal - minVal, 5);
  const avgMs = series.reduce((a, b) => a + b.gapMs, 0) / series.length;
  const avgFps = avgMs > 0 ? 1000 / avgMs : 0;

  const W = 520;
  const H = 96;
  const coords = series.map((pt, idx) => {
    const x = (idx / (series.length - 1)) * W;
    const yMs = H - ((pt.gapMs - minVal) / span) * (H - 8) - 4;
    const yP95 = pt.presentP95Ms != null ? H - ((pt.presentP95Ms - minVal) / span) * (H - 8) - 4 : null;
    return { x, yMs, yP95, pt };
  });

  const msPath = coords.map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.yMs.toFixed(1)}`).join(" ");
  const areaPath = `${msPath} L ${W} ${H} L 0 ${H} Z`;
  const p95Segments = coords
    .filter((c) => c.yP95 !== null)
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${(c.yP95 as number).toFixed(1)}`)
    .join(" ");

  const hovered = hoverIdx !== null ? coords[hoverIdx] : null;
  const displayMs = hovered ? hovered.pt.gapMs : avgMs;
  const displayFps = hovered ? hovered.pt.fps : avgFps;

  return (
    <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A1A1AA] font-medium">
            <span>Frametime &amp; Present P95</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-white/[0.06] border border-white/[0.08] text-[#A1A1AA]">
              {hovered ? hovered.pt.label : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold text-[#F4F4F6] font-mono mt-0.5 tabular-nums">
            {displayMs.toFixed(1)}
            <span className="text-[12px] text-[#A1A1AA] ml-1">ms</span>
            <span className="text-[13px] text-[var(--accent-hi)] ml-2">({displayFps.toFixed(1)} FPS)</span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#71717A] space-y-0.5 tabular-nums">
          {hovered ? (
            <>
              <div>
                {hovered.pt.presentP95Ms != null ? `p95 ${hovered.pt.presentP95Ms.toFixed(1)} ms` : "p95 —"}
                {hovered.pt.jitterMs != null ? ` · jit ${hovered.pt.jitterMs.toFixed(1)} ms` : ""}
              </div>
              <div>{hovered.pt.draws != null ? `${hovered.pt.draws.toLocaleString()} draws/f` : "—"}</div>
            </>
          ) : (
            <>
              <div className="flex items-center justify-end gap-2">
                <span className="inline-flex items-center gap-1 text-[var(--accent-hi)]">
                  <span className="w-2 h-0.5 bg-[var(--accent)]" /> ms
                </span>
                {p95Segments && (
                  <span className="inline-flex items-center gap-1 text-rose-300">
                    <span className="w-2 h-0.5 bg-[#FB7185]" /> p95
                  </span>
                )}
              </div>
              <div>{series.length} windows</div>
            </>
          )}
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[96px] mt-2 overflow-visible cursor-crosshair"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(rel * (coords.length - 1)));
        }}
      >
        <defs>
          <linearGradient id="grad-pacing-ms" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.24" />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity="0.01" />
          </linearGradient>
        </defs>
        <line x1={0} x2={W} y1={H * 0.25} y2={H * 0.25} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.5} y2={H * 0.5} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.75} y2={H * 0.75} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        {showIntroShade &&
          (() => {
            const firstGp = coords.find((c) => c.pt.isGameplay);
            return firstGp && firstGp.x > 0 ? (
              <rect x={0} y={0} width={firstGp.x} height={H} fill="rgba(255,255,255,0.04)" />
            ) : null;
          })()}
        <path d={areaPath} fill="url(#grad-pacing-ms)" />
        {p95Segments && (
          <path d={p95Segments} fill="none" stroke="#FB7185" strokeOpacity="0.75" strokeWidth="1.35" strokeDasharray="4 3" />
        )}
        <path d={msPath} fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" />
        {hovered && (
          <>
            <line x1={hovered.x} x2={hovered.x} y1={0} y2={H} stroke="rgba(255,255,255,0.22)" strokeDasharray="3 3" />
            <circle cx={hovered.x} cy={hovered.yMs} r="4" fill="var(--accent)" stroke="#08080A" strokeWidth="1.5" />
            {hovered.yP95 !== null && (
              <circle cx={hovered.x} cy={hovered.yP95} r="3.5" fill="#FB7185" stroke="#08080A" strokeWidth="1.2" />
            )}
          </>
        )}
      </svg>
    </div>
  );
}

export function GpuBusyPrepChart({ series }: { series: PerfSeriesPoint[] }) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);
  const valid = useMemo(() => series.filter((p) => p.gpuBusyPct != null || p.prepMs != null), [series]);

  if (valid.length < 2) {
    return (
      <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between h-[188px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A1A1AA]">
          GPU Busy % &amp; Submit Prep (ms)
        </div>
        <div className="text-[12px] text-[#71717A] text-center my-auto">
          No frame-summary GPU busy / prep lines found in this log yet.
        </div>
      </div>
    );
  }

  const busyVals = valid.map((p) => p.gpuBusyPct).filter((v): v is number => v != null);
  const prepVals = valid.map((p) => p.prepMs).filter((v): v is number => v != null);
  const avgBusy = busyVals.length > 0 ? busyVals.reduce((a, b) => a + b, 0) / busyVals.length : null;
  const avgPrep = prepVals.length > 0 ? prepVals.reduce((a, b) => a + b, 0) / prepVals.length : null;
  const maxPrep = Math.max(...prepVals, 10) * 1.15;

  const W = 520;
  const H = 96;
  const coords = valid.map((pt, idx) => {
    const x = (idx / (valid.length - 1)) * W;
    const yBusy = pt.gpuBusyPct != null ? H - (Math.min(100, Math.max(0, pt.gpuBusyPct)) / 100) * (H - 8) - 4 : null;
    const yPrep = pt.prepMs != null ? H - (pt.prepMs / maxPrep) * (H - 8) - 4 : null;
    return { x, yBusy, yPrep, pt };
  });

  const busyPath = coords
    .filter((c) => c.yBusy !== null)
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${(c.yBusy as number).toFixed(1)}`)
    .join(" ");
  const prepPath = coords
    .filter((c) => c.yPrep !== null)
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${(c.yPrep as number).toFixed(1)}`)
    .join(" ");

  const hovered = hoverIdx !== null ? coords[hoverIdx] : null;
  const headlineBusy = hovered ? hovered.pt.gpuBusyPct : avgBusy;
  const headlinePrep = hovered ? hovered.pt.prepMs : avgPrep;

  return (
    <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A1A1AA] font-medium">
            <span>GPU Busy % &amp; Submit Prep</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-white/[0.06] border border-white/[0.08] text-[#A1A1AA]">
              {hovered ? hovered.pt.label : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold font-mono mt-0.5 tabular-nums flex items-baseline gap-2.5">
            <span className="text-[#34D399]">{headlineBusy != null ? `${headlineBusy.toFixed(0)}%` : "—"}</span>
            <span className="text-[14px] text-[#38BDF8]">
              {headlinePrep != null ? `${headlinePrep.toFixed(1)} ms prep` : ""}
            </span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#71717A] space-y-0.5 tabular-nums">
          <div className="flex items-center justify-end gap-2">
            <span className="inline-flex items-center gap-1 text-[#34D399]">
              <span className="w-2 h-0.5 bg-[#34D399]" /> GPU%
            </span>
            <span className="inline-flex items-center gap-1 text-[#38BDF8]">
              <span className="w-2 h-0.5 bg-[#38BDF8]" /> prep
            </span>
          </div>
          <div>
            {hovered?.pt.draws != null
              ? `${hovered.pt.draws.toLocaleString()} draws/f`
              : `peak prep ${Math.max(...prepVals, 0).toFixed(1)} ms`}
          </div>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[96px] mt-2 overflow-visible cursor-crosshair"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const rel = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(rel * (coords.length - 1)));
        }}
      >
        <line x1={0} x2={W} y1={H * 0.25} y2={H * 0.25} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.5} y2={H * 0.5} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.75} y2={H * 0.75} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        {busyPath && <path d={busyPath} fill="none" stroke="#34D399" strokeWidth="2" strokeLinejoin="round" />}
        {prepPath && <path d={prepPath} fill="none" stroke="#38BDF8" strokeWidth="1.75" strokeLinejoin="round" />}
        {hovered && (
          <>
            <line x1={hovered.x} x2={hovered.x} y1={0} y2={H} stroke="rgba(255,255,255,0.22)" strokeDasharray="3 3" />
            {hovered.yBusy !== null && (
              <circle cx={hovered.x} cy={hovered.yBusy} r="4" fill="#34D399" stroke="#08080A" strokeWidth="1.5" />
            )}
            {hovered.yPrep !== null && (
              <circle cx={hovered.x} cy={hovered.yPrep} r="3.5" fill="#38BDF8" stroke="#08080A" strokeWidth="1.5" />
            )}
          </>
        )}
      </svg>
    </div>
  );
}

export function VramTimelineChart({
  series,
  showIntroShade,
}: {
  series: VramSeriesPoint[];
  showIntroShade?: boolean;
}) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  if (series.length < 2) {
    return (
      <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between h-[168px]">
        <div className="text-[11px] uppercase tracking-[0.14em] text-[#A1A1AA]">
          DXGI Local VRAM vs Budget
        </div>
        <div className="text-[12px] text-[#71717A] text-center my-auto">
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

  const linePath = coords.map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(" ");
  const budgetPath = coords.map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.yBud.toFixed(1)}`).join(" ");
  const areaPath = `${linePath} L ${W} ${H} L 0 ${H} Z`;
  const hovered = hoverIdx !== null ? coords[hoverIdx] : null;
  const headlineUsed = hovered ? hovered.pt.usedMb : avgUsed;
  const headlineBudget = hovered ? hovered.pt.budgetMb : lastPt.budgetMb;

  return (
    <div className="carbon-panel rounded-2xl p-4 flex flex-col justify-between">
      <div className="flex items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-1.5 text-[10.5px] uppercase tracking-[0.14em] text-[#A1A1AA] font-medium">
            <span>DXGI Local VRAM vs Budget</span>
            <span className="font-mono text-[9.5px] px-1.5 py-0.2 rounded bg-white/[0.06] border border-white/[0.08] text-[#A1A1AA]">
              {hovered ? hovered.pt.label : "avg"}
            </span>
          </div>
          <div className="text-2xl font-semibold text-[#F4F4F6] font-mono mt-0.5 tabular-nums">
            {headlineUsed.toFixed(0)}
            <span className="text-[12px] text-[#A1A1AA] ml-1">/ {headlineBudget} MB</span>
          </div>
        </div>
        <div className="text-right font-mono text-[10.5px] text-[#71717A] space-y-0.5 tabular-nums">
          <div>peak {maxUsed} MB</div>
          <div>
            last {lastPt.usedMb} MB · shared {hovered ? hovered.pt.sharedMb : lastPt.sharedMb} MB
          </div>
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
            <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.26" />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity="0.02" />
          </linearGradient>
        </defs>
        <line x1={0} x2={W} y1={H * 0.25} y2={H * 0.25} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.5} y2={H * 0.5} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        <line x1={0} x2={W} y1={H * 0.75} y2={H * 0.75} stroke="rgba(255,255,255,0.06)" strokeDasharray="3 4" />
        {showIntroShade &&
          (() => {
            const firstGp = coords.find((c) => c.pt.isGameplay);
            return firstGp && firstGp.x > 0 ? (
              <rect x={0} y={0} width={firstGp.x} height={H} fill="rgba(255,255,255,0.04)" />
            ) : null;
          })()}
        <path d={areaPath} fill="url(#grad-dxgi-vram)" />
        <path d={budgetPath} fill="none" stroke="#FB7185" strokeOpacity="0.65" strokeWidth="1.25" strokeDasharray="4 4" />
        <path d={linePath} fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" />
        {coords.map((c, idx) =>
          c.pt.overBudget ? (
            <circle key={`ob-${idx}`} cx={c.x} cy={c.y} r="3.5" fill="#FB7185" />
          ) : c.pt.refusalSpike ? (
            <circle key={`rf-${idx}`} cx={c.x} cy={c.y} r="3" fill="#FBBF24" />
          ) : null
        )}
        {hovered && (
          <>
            <line x1={hovered.x} x2={hovered.x} y1={0} y2={H} stroke="rgba(255,255,255,0.22)" strokeDasharray="3 3" />
            <circle cx={hovered.x} cy={hovered.y} r="4.5" fill="var(--accent)" stroke="#08080A" strokeWidth="1.5" />
          </>
        )}
      </svg>
    </div>
  );
}

export function VramBreakdownBar({ census }: { census: VramCensus }) {
  const segments = [
    { label: "Streamed Tex", mb: census.streamedTexturesMb, color: "bg-[var(--accent)]" },
    { label: "Geom Pieces", mb: census.geometryPiecesMb, color: "bg-indigo-400" },
    { label: "Tex Objects", mb: census.textureObjectsMb, color: "bg-emerald-400" },
    { label: "Alias Pool", mb: census.aliasPoolMb, color: "bg-teal-400" },
    { label: "Title Copies", mb: census.titleCopiesMb, color: "bg-purple-400" },
    { label: "Fed Heap", mb: census.fedGraphicsHeapMb, color: "bg-violet-400" },
    { label: "RT/FG/Sharp", mb: census.rayTracingMb + census.frameGenerationMb + census.sharpeningMb, color: "bg-amber-400" },
    { label: "Unnamed/Driver", mb: census.unnamedCardMb, color: "bg-rose-400/80" },
  ].filter((s) => s.mb > 0);

  const total = Math.max(census.dxgiBudgetMb, segments.reduce((a, b) => a + b.mb, 0), 1);

  return (
    <div className="carbon-panel rounded-xl p-4 space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[12.5px] font-semibold text-[#F4F4F6]">
          VRAM Breakdown (Latest Census)
        </span>
        <span className="text-[11px] font-mono text-[#A1A1AA]">
          rt_ds={census.rtDsMb}MB · texheap frag={census.texheapFragMb}MB · empty={census.texheapEmptyMb}MB · kept_mips={census.keptMipsMb}MB · retired_wait={census.retiredWait}
        </span>
      </div>
      <div className="h-3 w-full rounded-full bg-[#0C0C10] border border-white/[0.08] overflow-hidden flex">
        {segments.map((seg) => {
          const pct = Math.max(1.2, (seg.mb / total) * 100);
          return (
            <div
              key={seg.label}
              title={`${seg.label}: ${seg.mb} MB`}
              style={{ width: `${pct}%` }}
              className={`${seg.color} h-full border-r border-[#08080A]/60 last:border-r-0`}
            />
          );
        })}
      </div>
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-[10.5px] font-mono text-[#A1A1AA]">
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
