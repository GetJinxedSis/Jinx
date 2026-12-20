import { AlertOctagon, Copy, RefreshCw } from "lucide-react";
import { CrashDiagnosis } from "../types";

interface Props {
  diagnosis: CrashDiagnosis | null;
  onCopyDiagnostics: () => void;
  onRefresh: () => void;
  copying?: boolean;
}

export function CrashCard({ diagnosis, onCopyDiagnostics, onRefresh, copying }: Props) {
  if (!diagnosis || !diagnosis.detected) return null;

  return (
    <div className="noir-panel rounded-xl border border-rose-400/35 overflow-hidden">
      <div className="px-5 py-3 border-b border-rose-400/20 bg-gradient-to-r from-[#2B1414] via-[#1C1212] to-[#14120F] flex items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 min-w-0">
          <AlertOctagon className="w-4 h-4 text-rose-400 shrink-0" />
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h3 className="text-[13.5px] font-semibold text-rose-100 truncate">
                Last Session: {diagnosis.title}
              </h3>
              <span className="text-[10px] font-mono uppercase px-1.5 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-400/30">
                {diagnosis.confidence}
              </span>
              {diagnosis.exitCodeHex && (
                <span className="text-[10px] font-mono text-rose-300/90">
                  {diagnosis.exitCodeHex}
                </span>
              )}
            </div>
            <p className="text-[11.5px] text-rose-200/75 truncate">
              {diagnosis.likelyCause}
              {diagnosis.faultingModule
                ? ` · ${diagnosis.faultingModule}${diagnosis.faultingOffset ? `+${diagnosis.faultingOffset}` : ""}`
                : ""}
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={onRefresh}
            className="px-2.5 py-1.5 rounded-lg bg-[#1A1414] hover:bg-[#261B1B] border border-rose-400/25 text-[11px] text-rose-200 flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className="w-3 h-3" /> Re-Scan
          </button>
          <button
            type="button"
            disabled={copying}
            onClick={onCopyDiagnostics}
            className="px-3 py-1.5 rounded-lg bg-rose-500/20 hover:bg-rose-500/30 border border-rose-400/45 text-[11px] font-semibold text-rose-100 flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            <Copy className="w-3 h-3" /> {copying ? "Copying..." : "Copy Redacted Report"}
          </button>
        </div>
      </div>

      <div className="p-4 space-y-3">
        {diagnosis.nextSteps.length > 0 && (
          <ul className="space-y-1 text-[12px] text-[#E7DFD3] list-disc list-inside">
            {diagnosis.nextSteps.map((step, i) => (
              <li key={i}>{step}</li>
            ))}
          </ul>
        )}
        {diagnosis.logExcerpt.length > 0 && (
          <pre className="rounded-lg bg-[#090807] border border-[#F5E8D0]/10 p-3 text-[10.5px] font-mono text-[#C8BFB3] overflow-x-auto max-h-36">
            {diagnosis.logExcerpt.join("\n")}
          </pre>
        )}
      </div>
    </div>
  );
}
