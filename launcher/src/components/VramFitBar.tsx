import { AlertTriangle, CheckCircle2, Cpu, Sparkles, Undo2 } from "lucide-react";
import { TrimAction, VramEstimate } from "../types";

interface Props {
  estimate: VramEstimate | null;
  onApplyTrim: (action: TrimAction) => void;
  canUndoTrim?: boolean;
  onUndoTrim?: () => void;
  compact?: boolean;
}

export function VramFitBar({
  estimate,
  onApplyTrim,
  canUndoTrim,
  onUndoTrim,
  compact = false,
}: Props) {
  if (!estimate) return null;

  const totalCap = Math.max(estimate.budgetGb * 1.15, estimate.estimatedGb, 1);
  const verdictTone =
    estimate.verdict === "over"
      ? {
          badge: "bg-rose-500/15 text-rose-300 border-rose-400/35",
          label: "Over Budget",
          Icon: AlertTriangle,
        }
      : estimate.verdict === "tight"
        ? {
            badge: "bg-amber-500/15 text-amber-300 border-amber-400/35",
            label: "Tight Fit",
            Icon: Sparkles,
          }
        : {
            badge: "bg-emerald-500/12 text-emerald-300 border-emerald-400/30",
            label: "Fits Budget",
            Icon: CheckCircle2,
          };

  const segColor = (kind: string) => {
    if (kind === "experimental") return "bg-amber-400";
    if (kind === "feature") return "bg-indigo-400";
    return "bg-[var(--accent)]";
  };

  return (
    <div className={`carbon-panel rounded-xl ${compact ? "p-3 space-y-2" : "p-4 space-y-3"}`}>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <Cpu className={`${compact ? "w-3.5 h-3.5" : "w-4 h-4"} text-[var(--accent)] shrink-0`} />
          <span className={`${compact ? "text-[12.5px]" : "text-[13px]"} font-semibold text-[#F4F4F6] shrink-0`}>
            VRAM Budget Fit
          </span>
          <span className={`${compact ? "text-[10.5px]" : "text-[11px]"} font-mono text-[#71717A] truncate`}>
            {estimate.gpuVendor.toUpperCase()} {estimate.gpuArch !== "unknown" ? `· ${estimate.gpuArch.toUpperCase()}` : ""} · {estimate.totalVramGb.toFixed(1)} GB Card
          </span>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          {canUndoTrim && onUndoTrim && (
            <button
              type="button"
              onClick={onUndoTrim}
              className="px-2.5 py-1 rounded-lg bg-[#15151A] hover:bg-[#1D1D24] border border-white/[0.11] text-[11px] text-[#E4E4E7] flex items-center gap-1 cursor-pointer transition-colors"
            >
              <Undo2 className="w-3 h-3 text-[var(--accent)]" /> Undo Trim
            </button>
          )}
          <span
            className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11px] font-mono tabular-nums border ${verdictTone.badge}`}
          >
            <verdictTone.Icon className="w-3 h-3" />
            {verdictTone.label} · {estimate.estimatedGb.toFixed(2)} / {estimate.budgetGb.toFixed(2)} GB
          </span>
        </div>
      </div>

      {/* Stacked Segment Bar */}
      <div className={compact ? "space-y-1.5" : "space-y-2"}>
        <div
          className={`${compact ? "h-1.5" : "h-2.5"} w-full rounded-full bg-[#0C0C10] border border-white/[0.08] overflow-hidden flex`}
        >
          {estimate.segments.map((seg) => {
            const pct = Math.max(1.5, Math.min(100, (seg.gb / totalCap) * 100));
            return (
              <div
                key={seg.id}
                title={`${seg.label}: ${seg.gb.toFixed(2)} GB`}
                style={{ width: `${pct}%` }}
                className={`${segColor(seg.kind)} h-full border-r border-[#08080A]/60 last:border-r-0`}
              />
            );
          })}
        </div>
        <div
          className={`flex flex-wrap font-mono tabular-nums text-[#A1A1AA] ${
            compact ? "gap-x-3 gap-y-0.5 text-[10px]" : "gap-x-4 gap-y-1 text-[10.5px]"
          }`}
        >
          {estimate.segments.map((seg) => (
            <span
              key={seg.id}
              title={`${seg.label}: ${seg.gb.toFixed(2)}G`}
              className={`inline-flex items-center ${compact ? "gap-1 max-w-[180px]" : "gap-1.5"}`}
            >
              <span
                className={`${compact ? "w-1.5 h-1.5" : "w-2 h-2"} rounded-full shrink-0 ${segColor(seg.kind)}`}
              />
              <span className={compact ? "truncate" : undefined}>
                {seg.label}: {seg.gb.toFixed(2)}G
              </span>
            </span>
          ))}
        </div>
      </div>

      {estimate.reasons.map((r, i) => (
        <p key={i} className={`${compact ? "text-[11px]" : "text-[11.5px]"} text-[#A1A1AA]`}>
          {r}
        </p>
      ))}

      {estimate.trimActions.length > 0 && (
        <div className="flex flex-wrap gap-2 pt-0.5">
          {estimate.trimActions.map((act, i) => (
            <button
              key={i}
              type="button"
              onClick={() => onApplyTrim(act)}
              className="px-2.5 py-1 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] border border-white/[0.12] hover:border-[var(--accent-border)] text-[11px] font-medium text-[#E4E4E7] hover:text-[#F4F4F6] cursor-pointer transition-colors"
            >
              {act.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
