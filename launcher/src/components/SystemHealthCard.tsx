import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Activity, AlertTriangle, CheckCircle2, Cpu, RefreshCw, RotateCcw, Shield, ShieldCheck } from "lucide-react";
import { JinxConfig, SystemHealth } from "../types";

export type WddmVramPreset = "default" | "balanced" | "aggressive" | "ultra";

interface Props {
  cfg: JinxConfig;
  onFixNvHeap: (mb: number) => void;
  onAddDefenderExclusion?: () => void;
  onFixPagefile?: () => Promise<void> | void;
  onGrantLargePages?: () => Promise<void> | void;
  onSetWddmVramBudget?: (mode: WddmVramPreset) => Promise<boolean> | void;
}

export function SystemHealthCard({
  cfg,
  onFixNvHeap,
  onAddDefenderExclusion,
  onFixPagefile,
  onGrantLargePages,
  onSetWddmVramBudget,
}: Props) {
  const [health, setHealth] = useState<SystemHealth | null>(null);
  const [loading, setLoading] = useState(false);
  const [wddmBusy, setWddmBusy] = useState(false);
  const [wddmChangedInSession, setWddmChangedInSession] = useState(false);
  const [showUltraModal, setShowUltraModal] = useState(false);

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

  const applyWddmPreset = async (mode: WddmVramPreset) => {
    if (!onSetWddmVramBudget || wddmBusy) return;
    setWddmBusy(true);
    try {
      const ok = await onSetWddmVramBudget(mode);
      if (ok !== false) {
        setWddmChangedInSession(true);
      }
      await refresh();
    } finally {
      setWddmBusy(false);
    }
  };

  const heapTarget = health?.nvShaderHeapTargetMb || 1024;
  const heapNeedsFix =
    health?.nvShaderHeapMb !== null &&
    health?.nvShaderHeapMb !== undefined &&
    health.nvShaderHeapMb < heapTarget;
  const wddmRebootPending = Boolean(health?.wddmVramRebootPending || wddmChangedInSession);

  return (
    <div className="carbon-panel rounded-xl overflow-hidden">
      <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex items-center justify-between">
        <div className="flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 text-[var(--accent)]" />
          <div>
            <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">Pre-Flight System Health</h2>
            <p className="text-[11.5px] text-[#A1A1AA]">
              Hardware, commit limit, cache disk space, and live NVIDIA DRS shader heap.
            </p>
          </div>
        </div>
        <button
          onClick={refresh}
          disabled={loading}
          className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
        >
          <RefreshCw className={`w-3.5 h-3.5 text-[var(--accent)] ${loading ? "animate-spin" : ""}`} />
          Re-Check
        </button>
      </div>

      <div className="p-5 space-y-3.5">
        {health ? (
          <>
            <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-5 gap-2.5">
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">GPU VRAM</div>
                <div className="text-[14.5px] font-mono text-[#F4F4F6] mt-0.5">
                  {health.vramGb > 0 ? `${health.vramGb.toFixed(1)} GB` : "Auto"}
                </div>
                <div
                  className="text-[10px] font-mono text-[#71717A] truncate"
                  title={
                    health.vramBudgetMb
                      ? `Live DXGI local budget: ${health.vramBudgetMb} MiB (${health.driverVersion !== "Unknown" ? `Drv ${health.driverVersion}` : health.gpuVendor})`
                      : undefined
                  }
                >
                  {health.vramBudgetMb
                    ? `Budget ${(health.vramBudgetMb / 1024).toFixed(2)} GB`
                    : health.driverVersion !== "Unknown"
                      ? `Drv ${health.driverVersion}`
                      : health.gpuVendor}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">System RAM</div>
                <div className="text-[14.5px] font-mono text-[#F4F4F6] mt-0.5">{health.ramTotalGb.toFixed(1)} GB</div>
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">Effective Commit</div>
                {(() => {
                  const eff = health.effectiveCommitGb && health.effectiveCommitGb > health.commitLimitGb
                    ? health.effectiveCommitGb
                    : health.commitLimitGb;
                  const growth = health.pagefileGrowthGb ?? 0;
                  return (
                    <>
                      <div className={`text-[14.5px] font-mono mt-0.5 ${eff > 0 && eff < 24 ? "text-amber-300" : "text-emerald-400"}`}>
                        {eff.toFixed(1)} GB
                      </div>
                      <div
                        className="text-[10px] font-mono text-[#71717A] truncate"
                        title={`Current commit limit: ${health.commitLimitGb.toFixed(1)} GB + ${growth.toFixed(1)} GB growable pagefile`}
                      >
                        {growth >= 0.5
                          ? `${health.commitLimitGb.toFixed(1)} + ${growth.toFixed(0)}G growth`
                          : "Static pagefile"}
                      </div>
                    </>
                  );
                })()}
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">HAGS</div>
                <div className={`text-[14.5px] font-mono mt-0.5 ${health.hagsEnabled ? "text-emerald-400" : "text-amber-300"}`}>
                  {health.hagsEnabled ? "ON" : "OFF"}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">Runtime</div>
                <div className="text-[14px] font-mono mt-0.5 flex items-center gap-1.5">
                  <Activity className={`w-3.5 h-3.5 ${health.gameRunning ? "text-emerald-400" : "text-[#71717A]"}`} />
                  <span className={health.gameRunning ? "text-emerald-300" : "text-[#A1A1AA]"}>
                    {health.gameRunning ? "Running" : "Idle"}
                  </span>
                </div>
                <div className="text-[10px] font-mono text-[#71717A]">{health.cacheFreeGb.toFixed(0)} GB free</div>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">VBS / HVCI</div>
                <div
                  className={`text-[13px] font-mono mt-0.5 ${
                    health.hvciEnabled || health.vbsEnabled ? "text-amber-300" : "text-emerald-400"
                  }`}
                >
                  {health.hvciEnabled ? "HVCI ON" : health.vbsEnabled ? "VBS ON" : "OFF (Fast)"}
                </div>
                <div className="text-[10px] font-mono text-[#71717A]">Memory Integrity</div>
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">Power Plan</div>
                <div
                  className={`text-[13px] font-mono mt-0.5 truncate ${
                    health.powerSaverActive ? "text-amber-300" : "text-emerald-400"
                  }`}
                  title={health.powerPlanName}
                >
                  {health.powerPlanName}
                </div>
                <div className="text-[10px] font-mono text-[#71717A]">
                  {health.powerSaverActive ? "Throttled" : "OK"}
                </div>
              </div>
              <div className="p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[10px] font-mono uppercase tracking-wider text-[#71717A]">2 MiB Large Pages</div>
                <div
                  className={`text-[13px] font-mono mt-0.5 truncate ${
                    health.largePagesGranted ? "text-emerald-400" : "text-[#D4D4D8]"
                  }`}
                  title={health.largePagesStatus}
                >
                  {health.largePagesGranted ? "Granted" : "Standard"}
                </div>
                <div className="text-[10px] font-mono text-[#71717A] truncate" title={health.largePagesStatus}>
                  {health.largePagesStatus}
                </div>
              </div>
            </div>

            <div className="flex items-center justify-between gap-4 p-3.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
              <div>
                <div className="text-[10.5px] font-mono uppercase tracking-wider text-[#71717A]">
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
                  className="px-3 py-1.5 rounded-lg bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)] text-[11.5px] font-medium cursor-pointer"
                >
                  1024 MB (Admin)
                </button>
                <button
                  onClick={() => onFixNvHeap(2048)}
                  className="px-3 py-1.5 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] text-[11.5px] font-semibold cursor-pointer"
                >
                  2048 MB (Admin)
                </button>
              </div>
            </div>

            {onSetWddmVramBudget && health.wddmVramEligible && (
              <div className="p-3.5 rounded-xl bg-[#0C0C10] border border-white/[0.08] space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <Cpu className="w-3.5 h-3.5 text-[var(--accent)] shrink-0" />
                      <span className="text-[10.5px] font-mono uppercase tracking-wider text-[#71717A]">
                        Windows WDDM VRAM Reservation (dxgmms2)
                      </span>
                      {wddmRebootPending && (
                        <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-amber-500/15 text-amber-300 border border-amber-400/35">
                          Reboot required
                        </span>
                      )}
                    </div>
                    <div
                      className={`text-[13px] font-mono mt-0.5 ${
                        wddmRebootPending
                          ? "text-amber-300"
                          : health.wddmVramMode === "default"
                            ? "text-[#D4D4D8]"
                            : "text-emerald-400"
                      }`}
                    >
                      {health.wddmVramStatus}
                    </div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    <button
                      type="button"
                      disabled={wddmBusy}
                      onClick={() => applyWddmPreset("balanced")}
                      title="Sets 4% fragmentation / 2% cap (max 256 / 128 MiB). Safe default for single-GPU desktops and laptops (+350-415 MiB typical)."
                      className={`px-3 py-1.5 rounded-lg text-[11.5px] font-medium cursor-pointer disabled:opacity-45 ${
                        health.wddmVramMode === "balanced"
                          ? "bg-emerald-500/20 border border-emerald-400/45 text-emerald-200"
                          : "bg-[var(--accent)] text-[var(--cta-ink)] font-semibold"
                      }`}
                    >
                      {health.wddmVramMode === "balanced" ? "Balanced 4/2 (Active)" : "Balanced 4/2 (Admin)"}
                    </button>
                    <button
                      type="button"
                      disabled={wddmBusy}
                      onClick={() => applyWddmPreset("aggressive")}
                      title="Sets 2% fragmentation / 1% cap (max 128 / 64 MiB). Best for dual-GPU/Optimus laptops or minimal overlays; single-GPU desktops with heavy browser/Discord overlays should prefer Balanced."
                      className={`px-3 py-1.5 rounded-lg text-[11.5px] font-medium cursor-pointer disabled:opacity-45 ${
                        health.wddmVramMode === "aggressive"
                          ? "bg-emerald-500/20 border border-emerald-400/45 text-emerald-200"
                          : "bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)]"
                      }`}
                    >
                      {health.wddmVramMode === "aggressive" ? "Aggressive 2/1 (Active)" : "Aggressive 2/1 (Admin)"}
                    </button>
                    <button
                      type="button"
                      disabled={wddmBusy}
                      onClick={() => setShowUltraModal(true)}
                      title="Experimental 1% / 0% preset (max 64 / 0 MiB). Not recommended as default; opens confirmation warning."
                      className={`px-3 py-1.5 rounded-lg text-[11.5px] font-medium cursor-pointer disabled:opacity-45 flex items-center gap-1.5 ${
                        health.wddmVramMode === "ultra"
                          ? "bg-amber-500/20 border border-red-400/55 text-amber-200"
                          : "bg-red-500/10 hover:bg-red-500/20 border border-dashed border-red-400/45 text-red-200"
                      }`}
                    >
                      <AlertTriangle className="w-3 h-3 text-amber-300" />
                      {health.wddmVramMode === "ultra" ? "Ultra 1/0 (Active · Exp.)" : "Ultra (Experimental)"}
                    </button>
                    {health.wddmVramMode !== "default" && (
                      <button
                        type="button"
                        disabled={wddmBusy}
                        onClick={() => applyWddmPreset("default")}
                        title="Deletes the four MemoryManager DWORDs to restore stock Windows 10% / 5% reservation."
                        className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
                      >
                        <RotateCcw className="w-3 h-3 text-[var(--accent)]" />
                        Revert Default
                      </button>
                    )}
                  </div>
                </div>
                <p className="text-[11px] text-[#A1A1AA] leading-relaxed">
                  Reclaims OS-reserved VRAM under{" "}
                  <span className="font-mono text-[#A1A1AA]">
                    HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers\MemoryManager
                  </span>{" "}
                  (reboot required). <span className="text-[#D4D4D8]">Balanced (4%/2%)</span> is recommended for most PCs;{" "}
                  <span className="text-[#D4D4D8]">Aggressive (2%/1%)</span> leaves a smaller DWM cushion and is best for Optimus/dual-GPU laptops or minimal overlays. <span className="text-red-300/90">Ultra (1%/0%)</span> is experimental and not recommended as a default.
                </p>
              </div>
            )}

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {onFixPagefile && (
                <div className="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                  <div className="text-[11.5px] text-[#A1A1AA]">
                    <span className="font-mono text-[var(--accent)]">Pagefile</span> — top up Windows commit limit to 32 GB (16–32 GB pagefile).
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      await onFixPagefile();
                      refresh();
                    }}
                    className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] shrink-0 cursor-pointer"
                  >
                    Fix Pagefile (Admin)
                  </button>
                </div>
              )}
              {onGrantLargePages && (
                <div className="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                  <div className="text-[11.5px] text-[#A1A1AA]">
                    <span className="font-mono text-[var(--accent)]">SeLockMemoryPrivilege</span> — enable 2 MiB Large Pages for lower TLB misses.
                  </div>
                  <button
                    type="button"
                    onClick={async () => {
                      await onGrantLargePages();
                      refresh();
                    }}
                    className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] shrink-0 cursor-pointer"
                  >
                    Grant Large Pages (Admin)
                  </button>
                </div>
              )}
            </div>

            {onAddDefenderExclusion && (
              <div className="flex items-center justify-between gap-4 p-3 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                <div className="text-[11.5px] text-[#A1A1AA]">
                  <span className="font-mono text-[var(--accent)]">cache\pipelines</span> Defender exclusion speeds up first-time shader compilation.
                </div>
                <button
                  type="button"
                  onClick={onAddDefenderExclusion}
                  className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] flex items-center gap-1.5 shrink-0 cursor-pointer"
                >
                  <Shield className="w-3.5 h-3.5 text-[var(--accent)]" /> Exclude Cache (Admin)
                </button>
              </div>
            )}
            {health.driverWarning && (
              <div className="flex items-start gap-2.5 text-[12px] text-amber-200 bg-amber-500/12 border border-amber-400/40 rounded-xl px-3.5 py-2.5">
                <AlertTriangle className="w-4 h-4 text-amber-300 shrink-0 mt-0.5" />
                <div>
                  <span className="font-semibold text-amber-200">Proactive Driver Advisory: </span>
                  {health.driverWarning}
                </div>
              </div>
            )}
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
          <div className="text-[12.5px] text-[#71717A]">Checking hardware &amp; driver state...</div>
        )}
      </div>
      {showUltraModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
          role="dialog"
          aria-modal="true"
          aria-labelledby="ultra-wddm-title"
        >
          <div className="w-full max-w-md rounded-2xl border border-red-400/35 bg-[#101014] shadow-2xl overflow-hidden">
            <div className="px-5 py-3.5 border-b border-white/10 bg-gradient-to-r from-[#1E1416] via-[#181416] to-[#101014] flex items-center gap-2.5">
              <AlertTriangle className="w-4 h-4 text-amber-300 shrink-0" />
              <div>
                <h3 id="ultra-wddm-title" className="text-[14px] font-semibold text-[#F4F4F6]">
                  Ultra WDDM Preset (Experimental)
                </h3>
                <p className="text-[10.5px] font-mono uppercase tracking-[0.12em] text-red-300">
                  Not recommended as default · 1% / 0% (max 64 / 0 MiB)
                </p>
              </div>
            </div>
            <div className="p-5 space-y-3 text-[12px] text-[#D4D4D8] leading-relaxed">
              <ul className="space-y-2 list-disc pl-4">
                <li>
                  {health && health.vramDedicatedMb > 0 ? (() => {
                    const vram = health.vramDedicatedMb;
                    const aggRes = Math.min(vram * 0.02, 128) + Math.min(vram * 0.01, 64);
                    const ultraRes = Math.min(vram * 0.01, 64);
                    const gainMb = Math.max(0, Math.round(aggRes - ultraRes));
                    return (
                      <>
                        Reclaims only <span className="text-[#F4F4F6] font-semibold">~{gainMb} MiB more</span> than Aggressive (2%/1%) on your {vram.toLocaleString()} MiB GPU.
                      </>
                    );
                  })() : (
                    <>
                      Reclaims only <span className="text-[#F4F4F6] font-semibold">~79 MiB more</span> than Aggressive (2%/1%) on a 4 GB card.
                    </>
                  )}
                </li>
                <li>
                  Meant for tight <span className="text-[#F4F4F6]">4 GB / dual-GPU (Optimus) laptops</span> where the iGPU drives desktop DWM; it may destabilize compositing on single-GPU setups.
                </li>
                <li>
                  Some Windows <span className="font-mono text-[var(--accent)]">dxgmms2.sys</span> builds ignore <span className="font-mono">0</span> values—verify the live budget after reboot and revert to Balanced, Aggressive, or Default if anything acts up.
                </li>
              </ul>
              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setShowUltraModal(false)}
                  className="px-3.5 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={wddmBusy}
                  onClick={async () => {
                    setShowUltraModal(false);
                    await applyWddmPreset("ultra");
                  }}
                  className="px-3.5 py-1.5 rounded-lg bg-red-500/80 hover:bg-red-500 text-white font-semibold text-[11.5px] cursor-pointer disabled:opacity-45"
                >
                  Apply Ultra (Admin)
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
