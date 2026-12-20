import { AlertTriangle, CheckCircle2, Cpu, Sparkles, Undo2 } from "lucide-react";
import { TrimAction, VramEstimate } from "../types";

interface Props {
  estimate: VramEstimate | null;
  onApplyTrim: (action: TrimAction) => void;
  canUndoTrim?: boolean;
  onUndoTrim?: () => void;
}

export function VramFitBar({ estimate, onApplyTrim, canUndoTrim, onUndoTrim }: Props) {
  if (!estimate) return null;

  const totalCap = Math.max(estimate.budgetGb * 1.15, estimate.estimatedGb, 1);
  const verdictTone =
    estimate.verdict === "over"
      ? {
          badge: "bg-rose-500/15 text-rose-300 border-rose-400/40",
          label: "Over Budget",
          Icon: AlertTriangle,
        }
      : estimate.verdict === "tight"
        ? {
            badge: "bg-amber-500/15 text-amber-300 border-amber-400/40",
            label: "Tight Fit",
            Icon: Sparkles,
          }
        : {
            badge: "bg-emerald-500/15 text-emerald-300 border-emerald-400/35",
            label: "Fits Budget",
            Icon: CheckCircle2,
          };

  const segColor = (kind: string) => {
    if (kind === "experimental") return "bg-amber-400";
    if (kind === "feature") return "bg-sky-400";
    return "bg-[#E4B86A]";
  };

  return (
    <div className="noir-panel rounded-xl p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <Cpu className="w-4 h-4 text-[#E4B86A]" />
          <span className="text-[13px] font-semibold text-[#F5F1EB]">VRAM Budget Fit</span>
          <span className="text-[11px] font-mono text-[#8E8579]">
            {estimate.gpuVendor.toUpperCase()} {estimate.gpuArch !== "unknown" ? `· ${estimate.gpuArch.toUpperCase()}` : ""} · {estimate.totalVramGb.toFixed(1)} GB Card
          </span>
        </div>
        <div className="flex items-center gap-2">
          {canUndoTrim && onUndoTrim && (
            <button
              type="button"
              onClick={onUndoTrim}
              className="px-2.5 py-1 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#F5E8D0]/15 text-[11px] text-[#E7DFD3] flex items-center gap-1 cursor-pointer"
            >
              <Undo2 className="w-3 h-3 text-[#E4B86A]" /> Undo Trim
            </button>
          )}
          <span
            className={`inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full text-[11px] font-mono border ${verdictTone.badge}`}
          >
            <verdictTone.Icon className="w-3 h-3" />
            {verdictTone.label} · {estimate.estimatedGb.toFixed(2)} / {estimate.budgetGb.toFixed(2)} GB
          </span>
        </div>
      </div>

      {/* Stacked Segment Bar */}
      <div className="space-y-1.5">
        <div className="h-3 w-full rounded-full bg-[#0A0908] border border-[#F5E8D0]/10 overflow-hidden flex">
          {estimate.segments.map((seg) => {
            const pct = Math.max(1.5, Math.min(100, (seg.gb / totalCap) * 100));
            return (
              <div
                key={seg.id}
                title={`${seg.label}: ${seg.gb.toFixed(2)} GB`}
                style={{ width: `${pct}%` }}
                className={`${segColor(seg.kind)} h-full border-r border-[#0A0908]/50 last:border-r-0`}
              />
            );
          })}
        </div>
        <div className="flex flex-wrap gap-x-4 gap-y-1 text-[10.5px] font-mono text-[#A39A8E]">
          {estimate.segments.map((seg) => (
            <span key={seg.id} className="inline-flex items-center gap-1.5">
              <span className={`w-2 h-2 rounded-full ${segColor(seg.kind)}`} />
              {seg.label}: {seg.gb.toFixed(2)}G
            </span>
          ))}
        </div>
      </div>

      {estimate.reasons.map((r, i) => (
        <p key={i} className="text-[11.5px] text-[#C8BFB3]">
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
              className="px-2.5 py-1 rounded-lg bg-[#E4B86A]/15 hover:bg-[#E4B86A]/25 border border-[#E4B86A]/40 text-[11px] font-medium text-[#F3D59B] cursor-pointer"
            >
              {act.label}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
