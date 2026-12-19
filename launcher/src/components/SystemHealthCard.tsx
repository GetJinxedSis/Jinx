import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Activity, AlertTriangle, CheckCircle2, RefreshCw, ShieldCheck } from "lucide-react";
import { JinxConfig, SystemHealth } from "../types";

interface Props {
  cfg: JinxConfig;
  onFixNvHeap: (mb: number) => void;
}

export function SystemHealthCard({ cfg, onFixNvHeap }: Props) {
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [loading, setLoading] = useState(false);

  const refresh = async () => {
    setLoading(true);
    try {
      const h = await invoke<SystemHealth>("get_system_health", { cfg });
      setHealth(h);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    refresh();
  }, [cfg.runtimeDir]);

  const heapNeedsFix =
    health?.nvShaderHeapMb !== null &&
    health?.nvShaderHeapMb !== undefined &&
    health.nvShaderHeapMb < 1024;

  return (
    <div className="noir-panel rounded-xl overflow-hidden">
      <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between">
        <div className="flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 text-[#E4B86A]" />
          <div>
            <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">Pre-Flight System Health</h2>
            <p className="text-[11.5px] text-[#9E9589]">
              Hardware, commit limit, cache disk space, and live NVIDIA DRS shader heap.
            </p>
          </div>
        </div>
        <button
          onClick={refresh}
          disabled={loading}
          className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
        >
          <RefreshCw className={`w-3.5 h-3.5 text-[#E4B86A] ${loading ? "animate-spin" : ""}`} />
          Re-Check
        </button>
      </div>

      <div className="p-5 space-y-3.5">
        {health ? (
          <>
            <div className="grid grid-cols-4 gap-3">
              <div className="p-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#8E8579]">
                  System RAM
                </div>
                <div className="text-[15px] font-mono text-[#F5F1EB] mt-0.5">
                  {health.ramTotalGb.toFixed(1)} GB
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#8E8579]">
                  Commit Limit
                </div>
                <div
                  className={`text-[15px] font-mono mt-0.5 ${
                    health.commitLimitGb > 0 && health.commitLimitGb < 24
                      ? "text-amber-300"
                      : "text-emerald-400"
                  }`}
                >
                  {health.commitLimitGb.toFixed(1)} GB
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#8E8579]">
                  Drive Free
                </div>
                <div
                  className={`text-[15px] font-mono mt-0.5 ${
                    health.cacheFreeGb > 0 && health.cacheFreeGb < 10
                      ? "text-amber-300"
                      : "text-[#F5F1EB]"
                  }`}
                >
                  {health.cacheFreeGb.toFixed(1)} GB
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#8E8579]">
                  Runtime
                </div>
                <div className="text-[14px] font-mono mt-0.5 flex items-center gap-1.5">
                  <Activity
                    className={`w-3.5 h-3.5 ${
                      health.gameRunning ? "text-emerald-400" : "text-[#8E8579]"
                    }`}
                  />
                  <span className={health.gameRunning ? "text-emerald-300" : "text-[#A39A8E]"}>
                    {health.gameRunning ? "Running" : "Idle"}
                  </span>
                </div>
              </div>
            </div>

            <div className="flex items-center justify-between gap-4 p-3.5 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
              <div>
                <div className="text-[10.5px] font-mono uppercase tracking-wider text-[#8E8579]">
                  Live NVIDIA Shader Heap (DRS 0x001ABC0F)
                </div>
                <div
                  className={`text-[13px] font-mono mt-0.5 ${
                    heapNeedsFix ? "text-amber-300" : "text-emerald-400"
                  }`}
                >
                  {health.nvShaderHeapStatus}
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={() => onFixNvHeap(1024)}
                  className="px-3 py-1.5 rounded-lg bg-[#E4B86A]/15 hover:bg-[#E4B86A]/25 border border-[#E4B86A]/40 text-[#F3D59B] text-[11.5px] font-medium cursor-pointer"
                >
                  1024 MB (Admin)
                </button>
                <button
                  onClick={() => onFixNvHeap(2048)}
                  className="px-3 py-1.5 rounded-lg bg-[#E4B86A] text-[#0B0A09] text-[11.5px] font-semibold cursor-pointer"
                >
                  2048 MB (Admin)
                </button>
              </div>
            </div>

            {health.warnings.length === 0 ? (
              <div className="flex items-center gap-2 text-[12px] text-emerald-300 bg-emerald-500/10 border border-emerald-400/25 rounded-xl px-3.5 py-2.5">
                <CheckCircle2 className="w-4 h-4 shrink-0" />
                All pre-flight checks passed — ready for launch.
              </div>
            ) : (
              <div className="space-y-2">
                {health.warnings.map((w, i) => (
                  <div
                    key={i}
                    className="flex items-center gap-2 text-[12px] text-amber-300 bg-amber-500/10 border border-amber-400/30 rounded-xl px-3.5 py-2.5"
                  >
                    <AlertTriangle className="w-4 h-4 shrink-0" />
                    {w}
                  </div>
                ))}
              </div>
            )}
          </>
        ) : (
          <div className="text-[12.5px] text-[#8E8579]">Checking hardware &amp; driver state...</div>
        )}
      </div>
    </div>
  );
}
