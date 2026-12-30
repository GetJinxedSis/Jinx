import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, Copy, Search, ShieldAlert, Terminal, X } from "lucide-react";
import { JinxConfig, LaunchPlan } from "../types";

interface LaunchPreviewModalProps {
  open: boolean;
  cfg: JinxConfig;
  onClose: () => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

export function LaunchPreviewModal({ open, cfg, onClose, notify }: LaunchPreviewModalProps) {
  const [safeMode, setSafeMode] = useState(false);
  const [plan, setPlan] = useState<LaunchPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [envFilter, setEnvFilter] = useState("");
  const [layerFilter, setLayerFilter] = useState<"all" | "setting" | "custom" | "core">("all");
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    let alive = true;
    setLoading(true);
    setError(null);
    invoke<LaunchPlan>("preview_launch_plan", { cfg, safeMode })
      .then((res) => {
        if (alive) setPlan(res);
      })
      .catch((e) => {
        if (alive) setError(String(e));
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, [open, cfg, safeMode]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  const filteredEnv = useMemo(() => {
    if (!plan) return [];
    const q = envFilter.trim().toLowerCase();
    return plan.env.filter((entry) => {
      if (layerFilter !== "all" && entry.layer !== layerFilter) return false;
      if (!q) return true;
      return entry.key.toLowerCase().includes(q) || entry.value.toLowerCase().includes(q);
    });
  }, [plan, envFilter, layerFilter]);

  if (!open) return null;

  const copyText = async (key: string, text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopiedKey(key);
      notify(`Copied ${label}`);
      setTimeout(() => setCopiedKey(null), 1800);
    } catch (e) {
      notify(String(e), "err");
    }
  };

  const buildMarkdown = () => {
    if (!plan) return "";
    const cli = plan.args.length > 0 ? `${plan.runtimeExe} ${plan.args.join(" ")}` : plan.runtimeExe;
    const envLines = plan.env
      .filter((e) => e.layer !== "core")
      .map((e) => `- \`${e.key}=${e.value}\` *(${e.layer})*`)
      .join("\n");
    const iniLines = plan.iniUpdates
      .map((i) => `- \`[${i.section}] ${i.key} = ${i.value}\``)
      .join("\n");
    return [
      `### Jinx Launch Plan (${plan.safeMode ? "Safe Mode" : "Normal"})`,
      `**CLI:** \`${cli}\``,
      "",
      "**Active Settings & Custom Env Overrides:**",
      envLines || "_None (all defaults)_",
      "",
      "**Synced `settings.ini` Keys:**",
      iniLines || "_None_",
    ].join("\n");
  };

  const layerCounts = plan
    ? {
        all: plan.env.length,
        custom: plan.env.filter((e) => e.layer === "custom").length,
        setting: plan.env.filter((e) => e.layer === "setting").length,
        core: plan.env.filter((e) => e.layer === "core").length,
      }
    : { all: 0, custom: 0, setting: 0, core: 0 };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-md p-5"
      onClick={onClose}
    >
      <div
        className="carbon-panel rounded-2xl w-full max-w-4xl max-h-[86vh] flex flex-col overflow-hidden border border-[var(--accent-border)]"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="px-5 py-3.5 border-b border-white/[0.1] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <Terminal className="w-4 h-4 text-[var(--accent)]" />
            <div>
              <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
                Effective Launch Preview
              </h2>
              <p className="text-[11.5px] text-[#A1A1AA]">
                {cfg.settings.engineMode === "native"
                  ? "Direct native executable launch, resolved JINX_NATIVE_* / DARNER_* env variables, and settings.ini sync."
                  : "Exact CLI args, resolved LARP_* env variables, and settings.ini sync from your current draft."}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <div className="inline-flex rounded-lg p-0.5 bg-[#0C0C10] border border-white/[0.12]">
              <button
                type="button"
                onClick={() => setSafeMode(false)}
                className={`px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer ${
                  !safeMode ? "bg-[#F4F4F6] text-[#09090B] font-semibold" : "text-[#A1A1AA] hover:text-[#F4F4F6]"
                }`}
              >
                Normal
              </button>
              <button
                type="button"
                onClick={() => setSafeMode(true)}
                className={`px-2.5 py-1 rounded-md text-[11px] font-medium flex items-center gap-1 cursor-pointer ${
                  safeMode ? "bg-amber-400 text-[#09090B] font-semibold" : "text-[#A1A1AA] hover:text-[#F4F4F6]"
                }`}
              >
                <ShieldAlert className="w-3 h-3" /> Safe Mode
              </button>
            </div>
            <button
              type="button"
              onClick={onClose}
              className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A1A1AA] hover:text-white hover:bg-white/10 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Body */}
        <div className="flex-1 overflow-y-auto p-5 space-y-4">
          {loading ? (
            <div className="text-center py-12 text-[12.5px] text-[#A1A1AA]">
              Resolving effective launch plan...
            </div>
          ) : error ? (
            <div className="p-4 rounded-xl bg-rose-950/40 border border-rose-400/35 text-[12px] text-rose-200">
              {error}
            </div>
          ) : plan ? (
            <>
              {/* 1. Command Line */}
              <div className="carbon-surface-1 rounded-xl p-3.5 space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[10.5px] font-mono uppercase tracking-[0.16em] text-[var(--accent)]">
                    Command Line
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      copyText(
                        "cli",
                        plan.args.length > 0
                          ? `"${plan.runtimeExe}" ${plan.args.join(" ")}`
                          : `"${plan.runtimeExe}"`,
                        "CLI arguments"
                      )
                    }
                    className="px-2 py-1 rounded-md bg-[#16161C] hover:bg-[#24242E] border border-white/[0.12] text-[11px] text-[#D4D4D8] flex items-center gap-1 cursor-pointer"
                  >
                    {copiedKey === "cli" ? <Check className="w-3 h-3 text-emerald-400" /> : <Copy className="w-3 h-3 text-[var(--accent)]" />}
                    Copy CLI
                  </button>
                </div>
                <pre className="text-[11.5px] font-mono text-[#E4E4E7] bg-[#08080A] rounded-lg p-2.5 overflow-x-auto whitespace-pre-wrap break-all border border-white/[0.06]">
                  {plan.args.length > 0 ? `${plan.runtimeExe} ${plan.args.join(" ")}` : plan.runtimeExe}
                </pre>
                {plan.args.length === 0 && (
                  <div className="text-[10.5px] font-mono text-[#71717A]">
                    Args: <span className="text-[#A1A1AA]">(none — direct native executable)</span>
                  </div>
                )}
                {plan.workingDir && (
                  <div className="text-[10.5px] font-mono text-[#71717A]">
                    Working Dir: <span className="text-[#A1A1AA]">{plan.workingDir}</span>
                  </div>
                )}
              </div>

              {/* 2. Effective Environment */}
              <div className="carbon-surface-1 rounded-xl p-3.5 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="text-[10.5px] font-mono uppercase tracking-[0.16em] text-[var(--accent)]">
                    Effective Environment ({filteredEnv.length} / {plan.env.length})
                  </span>
                  <div className="flex items-center gap-2 flex-wrap">
                    <div className="inline-flex rounded-lg p-0.5 bg-[#08080A] border border-white/10 text-[10.5px] font-mono">
                      {(["all", "custom", "setting", "core"] as const).map((lf) => (
                        <button
                          key={lf}
                          type="button"
                          onClick={() => setLayerFilter(lf)}
                          className={`px-2 py-0.5 rounded cursor-pointer capitalize ${
                            layerFilter === lf
                              ? "bg-[#F4F4F6] text-[#09090B] font-semibold"
                              : "text-[#A1A1AA] hover:text-[#F4F4F6]"
                          }`}
                        >
                          {lf} ({layerCounts[lf]})
                        </button>
                      ))}
                    </div>
                    <div className="relative">
                      <Search className="w-3 h-3 text-[#71717A] absolute left-2.5 top-1/2 -translate-y-1/2" />
                      <input
                        type="text"
                        value={envFilter}
                        onChange={(e) => setEnvFilter(e.target.value)}
                        placeholder={
                          cfg.settings.engineMode === "native" ? "Filter JINX_NATIVE_..." : "Filter LARP_..."
                        }
                        className="pl-7 pr-2.5 py-1 rounded-lg bg-[#08080A] border border-white/[0.12] text-[11px] font-mono text-[#F4F4F6] w-44 focus:outline-none focus:border-[var(--accent)]"
                      />
                    </div>
                  </div>
                </div>

                <div className="max-h-56 overflow-y-auto rounded-lg bg-[#08080A] border border-white/[0.06] divide-y divide-white/[0.04]">
                  {filteredEnv.map((entry) => {
                    const badgeClass =
                      entry.layer === "custom"
                        ? "bg-[var(--accent-soft)] text-[var(--accent-hi)] border-[var(--accent-border)]"
                        : entry.layer === "setting"
                          ? "bg-emerald-500/15 text-emerald-300 border-emerald-400/30"
                          : "bg-white/[0.06] text-[#71717A] border-white/10";
                    return (
                      <div
                        key={entry.key}
                        className="px-3 py-1.5 flex items-center justify-between gap-3 text-[11.5px] font-mono"
                      >
                        <div className="min-w-0 flex items-center gap-2">
                          <span className={`text-[9.5px] uppercase px-1.5 py-0.2 rounded border shrink-0 ${badgeClass}`}>
                            {entry.layer}
                          </span>
                          <span className="text-[var(--accent-hi)] truncate">{entry.key}</span>
                        </div>
                        <span className="text-[#D4D4D8] truncate max-w-[55%]" title={entry.value}>
                          {entry.value}
                        </span>
                      </div>
                    );
                  })}
                  {filteredEnv.length === 0 && (
                    <div className="px-3 py-4 text-center text-[11.5px] text-[#71717A]">
                      No environment entries match this filter.
                    </div>
                  )}
                </div>
              </div>

              {/* 3. settings.ini Sync Delta */}
              <div className="carbon-surface-1 rounded-xl p-3.5 space-y-2">
                <span className="text-[10.5px] font-mono uppercase tracking-[0.16em] text-emerald-300">
                  F10 / settings.ini Sync Keys ({plan.iniUpdates.length})
                </span>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-1.5 max-h-44 overflow-y-auto">
                  {plan.iniUpdates.map((item) => (
                    <div
                      key={`${item.section}.${item.key}`}
                      className="px-2.5 py-1 rounded-md bg-[#08080A] border border-white/[0.06] text-[11px] font-mono flex items-center justify-between gap-2 min-w-0"
                    >
                      <span className="text-[#A1A1AA] truncate">
                        <span className="text-[#71717A]">[{item.section}]</span> {item.key}
                      </span>
                      <span className="text-[#E4E4E7] shrink-0">{item.value}</span>
                    </div>
                  ))}
                </div>
              </div>
            </>
          ) : null}
        </div>

        {/* Footer */}
        <div className="px-5 py-3 border-t border-white/[0.08] bg-[#101014] flex flex-wrap items-center justify-between gap-2">
          <span className="text-[11px] text-[#71717A]">
            Preview reflects your active draft — custom overrides always take highest priority.
          </span>
          <div className="flex items-center gap-2">
            {plan && (
              <>
                <button
                  type="button"
                  onClick={() => copyText("ps", plan.powershellSnippet, "PowerShell launch script")}
                  className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#E4E4E7] flex items-center gap-1.5 cursor-pointer"
                >
                  {copiedKey === "ps" ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5 text-[var(--accent)]" />}
                  Copy PowerShell
                </button>
                <button
                  type="button"
                  onClick={() => copyText("md", buildMarkdown(), "Markdown launch summary")}
                  className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#E4E4E7] flex items-center gap-1.5 cursor-pointer"
                >
                  {copiedKey === "md" ? <Check className="w-3.5 h-3.5 text-emerald-400" /> : <Copy className="w-3.5 h-3.5 text-[var(--accent)]" />}
                  Copy Markdown
                </button>
              </>
            )}
            <button
              type="button"
              onClick={onClose}
              className="carbon-cta px-4 py-1.5 rounded-lg text-[12px] font-semibold cursor-pointer"
            >
              Done
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
