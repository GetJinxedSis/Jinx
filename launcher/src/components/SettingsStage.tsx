import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  CloudDownload,
  Database,
  Download,
  FolderOpen,
  Laptop,
  Lock,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import {
  CacheInspection,
  JinxConfig,
  RuntimeComponent,
  RuntimeProgress,
  SystemStatus,
  UpdateInfo,
  UpdateProgress,
} from "../types";
import { SubNavBar } from "./SubNavBar";
import { SystemHealthCard } from "./SystemHealthCard";
import { UpdatesPanel } from "./UpdatesPanel";

interface SettingsStageProps {
  cfg: JinxConfig;
  status: SystemStatus | null;
  setSec: "health" | "dlls" | "updates";
  setSetSec: (v: "health" | "dlls" | "updates") => void;
  components: RuntimeComponent[];
  setComponents: (c: RuntimeComponent[]) => void;
  missingRequiredDlls: RuntimeComponent[];
  pendingRecommendedDlls: RuntimeComponent[];
  downloadingId: string | null;
  rtProgress: RuntimeProgress | null;
  latestUpdate: UpdateInfo | null;
  releaseHistory: UpdateInfo[];
  checkingUpdates: boolean;
  installingTag: string | null;
  updateProgress: UpdateProgress | null;
  heroUrl: string | null;
  onDownloadComponent: (id: string, name: string) => void;
  onInstallRecommended: () => void;
  onImportLocalDlls: () => void;
  onCheckUpdates: () => void;
  onInstallUpdate: (rel: UpdateInfo) => void;
  onPickFolder: (which: "gameDir" | "runtimeDir") => void;
  onResetHero: () => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

export function SettingsStage({
  cfg,
  status,
  setSec,
  setSetSec,
  components,
  setComponents,
  missingRequiredDlls,
  pendingRecommendedDlls,
  downloadingId,
  rtProgress,
  latestUpdate,
  releaseHistory,
  checkingUpdates,
  installingTag,
  updateProgress,
  heroUrl,
  onDownloadComponent,
  onInstallRecommended,
  onImportLocalDlls,
  onCheckUpdates,
  onInstallUpdate,
  onPickFolder,
  onResetHero,
  notify,
}: SettingsStageProps) {
  const activeSec: "health" | "dlls" | "updates" =
    setSec === "dlls" || setSec === "updates" ? setSec : "health";

  const [cacheInfo, setCacheInfo] = useState<CacheInspection | null>(null);
  const [cacheLoading, setCacheLoading] = useState(false);

  const refreshCache = async () => {
    setCacheLoading(true);
    try {
      const info = await invoke<CacheInspection>("inspect_cache_state", { cfg });
      setCacheInfo(info);
    } catch {
      // ignore
    } finally {
      setCacheLoading(false);
    }
  };

  useEffect(() => {
    if (activeSec === "health" && cfg.runtimeDir) {
      refreshCache();
    }
  }, [activeSec, cfg.runtimeDir]);

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <SubNavBar
        items={[
          { id: "health", label: "Health & Rig", icon: ShieldCheck },
          {
            id: "dlls",
            label: "Runtime DLLs",
            icon: Download,
            badge: missingRequiredDlls.length > 0 ? missingRequiredDlls.length : null,
            badgeTone: "amber",
          },
          {
            id: "updates",
            label: "Updates",
            icon: CloudDownload,
            badge: latestUpdate?.updateAvailable ? 1 : null,
            badgeTone: "gold",
          },
        ]}
        activeId={activeSec}
        onChange={setSetSec}
        rightSlot={
          <span className="text-[11px] font-mono text-[#A1A1AA] px-2.5 py-1 rounded-lg bg-[#0C0C10] border border-white/10">
            {status?.runtimeExeName ?? "jinx.exe"} · #{status?.runtimeSha256Short ?? "—"}
          </span>
        }
      />

      <div className="flex-1 overflow-y-auto px-5 sm:px-6 py-4">
        <div className="max-w-[1280px] mx-auto w-full">
          {activeSec === "dlls" ? (
            <div className="carbon-panel rounded-xl overflow-hidden">
              <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex flex-wrap items-center justify-between gap-4">
                <div>
                  <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
                    Third-Party Runtime DLLs
                  </h2>
                  <p className="text-[11.5px] text-[#A1A1AA]">
                    SHA-256 verified installers for D3D12 Agility 1.620.2, SDL3, DLSS 310.9.16, Reflex 2 Latewarp 310.7, Streamline 2.14.16, MFG-Unlocker 1.7.3, FSR 2.4, and Intel XeSS 3.0.2.
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0 flex-wrap">
                  {pendingRecommendedDlls.length > 0 && (
                    <button
                      type="button"
                      disabled={downloadingId !== null}
                      onClick={onInstallRecommended}
                      className="px-3 py-1.5 rounded-lg bg-[var(--accent)] text-[var(--cta-ink)] text-[11.5px] font-semibold disabled:opacity-45 cursor-pointer"
                    >
                      {downloadingId === "recommended"
                        ? "Installing..."
                        : `Install Recommended (${pendingRecommendedDlls.length})`}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={downloadingId !== null}
                    onClick={() =>
                      invoke<RuntimeComponent[]>("get_runtime_components", { cfg })
                        .then((next) => {
                          setComponents(next);
                          notify("Verified local runtime SHA-256 digests");
                        })
                        .catch((e) => notify(String(e), "err"))
                    }
                    className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/15 text-[11.5px] text-[#E4E4E7] disabled:opacity-45 cursor-pointer"
                  >
                    Verify All
                  </button>
                  <button
                    type="button"
                    disabled={downloadingId !== null}
                    onClick={onImportLocalDlls}
                    className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/15 text-[11.5px] text-[#E4E4E7] disabled:opacity-45 cursor-pointer"
                  >
                    Import Local bin/
                  </button>
                </div>
              </div>
              {rtProgress && (
                <div className="px-5 py-2.5 bg-[#0C0C10] border-b border-[var(--accent-border)] space-y-1.5">
                  <div className="flex items-center justify-between text-[11px] font-mono text-[var(--accent-hi)]">
                    <span>{rtProgress.message}</span>
                    <span>
                      {rtProgress.total && rtProgress.total > 0
                        ? `${Math.min(100, Math.round((rtProgress.bytes / rtProgress.total) * 100))}%`
                        : `${(rtProgress.bytes / (1024 * 1024)).toFixed(1)} MB`}
                    </span>
                  </div>
                  <div className="h-1.5 w-full rounded-full bg-[#16161C] overflow-hidden">
                    <div
                      className="h-full bg-[var(--accent)] transition-all duration-150"
                      style={{
                        width:
                          rtProgress.total && rtProgress.total > 0
                            ? `${Math.min(100, Math.round((rtProgress.bytes / rtProgress.total) * 100))}%`
                            : "45%",
                      }}
                    />
                  </div>
                </div>
              )}

              <div className="grid grid-cols-1 xl:grid-cols-2 divide-y xl:divide-y-0 xl:gap-px xl:bg-white/[0.06]">
                {components.map((comp) => {
                  const isBusy = downloadingId === comp.id;
                  return (
                    <div
                      key={comp.id}
                      className="flex items-center justify-between gap-4 px-5 py-2.5 bg-[#101014] hover:bg-[#16161C] min-w-0"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-[13px] font-medium text-[#E4E4E7] truncate">
                            {comp.name}
                          </span>
                          <span
                            className={`text-[9.5px] font-mono px-1.5 py-0.2 rounded shrink-0 ${
                              comp.required
                                ? "bg-[var(--accent-soft)] text-[var(--accent)]"
                                : "bg-white/[0.06] text-[#71717A]"
                            }`}
                          >
                            {comp.required ? "REQUIRED" : "OPTIONAL"}
                          </span>
                        </div>
                        <div className="text-[11px] font-mono text-[#71717A] mt-0.5 truncate">
                          {comp.detail} · {comp.sourceLabel}
                        </div>
                        {comp.mismatchedFiles.length > 0 && (
                          <div className="text-[10.5px] font-mono text-amber-300/90 mt-0.5">
                            SHA-256 differs: {comp.mismatchedFiles.join(", ")}
                          </div>
                        )}
                        {comp.missingFiles.length > 0 && (
                          <div className="text-[10.5px] font-mono text-[#71717A] mt-0.5">
                            Missing: {comp.missingFiles.join(", ")}
                          </div>
                        )}
                      </div>
                      <div className="flex items-center gap-2.5 shrink-0">
                        <span
                          className={`text-[11px] font-mono ${
                            comp.status === "verified"
                              ? "text-emerald-400"
                              : comp.status === "installed"
                                ? "text-amber-300"
                                : "text-[#71717A]"
                          }`}
                        >
                          {comp.status === "verified"
                            ? "SHA-256 OK"
                            : comp.status === "installed"
                              ? "Needs Repair"
                              : "Missing"}
                        </span>
                        <button
                          type="button"
                          disabled={downloadingId !== null}
                          onClick={() => onDownloadComponent(comp.id, comp.name)}
                          className="px-3 py-1 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-white/15 text-[11.5px] text-[#F4F4F6] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
                        >
                          <Download className="w-3 h-3 text-[var(--accent)]" />
                          {isBusy
                            ? "Downloading..."
                            : comp.status === "verified"
                              ? "Reinstall"
                              : comp.status === "installed"
                                ? "Repair"
                                : "Install"}
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          ) : activeSec === "updates" ? (
            <UpdatesPanel
              latest={latestUpdate}
              releases={releaseHistory}
              checking={checkingUpdates}
              installingTag={installingTag}
              progress={updateProgress}
              onCheck={onCheckUpdates}
              onInstall={onInstallUpdate}
            />
          ) : (
            <div className="grid grid-cols-1 xl:grid-cols-[minmax(0,1.45fr)_minmax(340px,1fr)] gap-4 items-start">
              <div className="min-w-0">
                <SystemHealthCard
                  cfg={cfg}
                  onFixNvHeap={async (mb) => {
                    try {
                      const res = await invoke<string>("run_nv_profile", { cfg, mb });
                      notify(res);
                    } catch (e) {
                      notify(String(e), "err");
                    }
                  }}
                  onAddDefenderExclusion={async () => {
                    try {
                      const res = await invoke<string>("add_defender_exclusion", { cfg });
                      notify(res);
                    } catch (e) {
                      notify(String(e), "err");
                    }
                  }}
                  onFixPagefile={async () => {
                    try {
                      const res = await invoke<string>("fix_pagefile");
                      notify(res);
                    } catch (e) {
                      notify(String(e), "err");
                    }
                  }}
                  onGrantLargePages={async () => {
                    try {
                      const res = await invoke<string>("grant_large_pages");
                      notify(res);
                    } catch (e) {
                      notify(String(e), "err");
                    }
                  }}
                  onSetWddmVramBudget={async (mode) => {
                    try {
                      const res = await invoke<string>("set_wddm_vram_budget", { mode });
                      notify(res);
                      return true;
                    } catch (e) {
                      notify(String(e), "err");
                      return false;
                    }
                  }}
                />
              </div>

              <div className="space-y-4 min-w-0">
                <div className="carbon-panel rounded-xl overflow-hidden">
                  <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014]">
                    <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
                      Directories &amp; Build Identity
                    </h2>
                    <p className="text-[11.5px] text-[#A1A1AA]">
                      Game and runtime folder bindings, hardware identity, and quick folder access.
                    </p>
                  </div>

                  <div className="p-4 space-y-3">
                    {[
                      { label: "Game Directory", key: "gameDir" as const, val: cfg.gameDir },
                      { label: "Runtime Directory", key: "runtimeDir" as const, val: cfg.runtimeDir },
                    ].map((row) => (
                      <div
                        key={row.key}
                        className="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]"
                      >
                        <div className="min-w-0">
                          <div className="text-[10.5px] font-mono uppercase tracking-wider text-[#71717A]">
                            {row.label}
                          </div>
                          <div className="text-[12px] font-mono text-[#F4F4F6] truncate mt-0.5" title={row.val || undefined}>
                            {row.val || "Not configured"}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => onPickFolder(row.key)}
                          className="px-3 py-1.5 rounded-lg bg-[#191920] hover:bg-[#24242E] border border-white/15 text-[11.5px] font-medium shrink-0 cursor-pointer"
                        >
                          Browse...
                        </button>
                      </div>
                    ))}

                    <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-1 gap-2 text-[12px] px-3.5 py-2.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]">
                      <div className="truncate">
                        <span className="text-[#71717A]">CPU: </span>
                        <span>{status?.cpuName}</span>
                      </div>
                      <div>
                        <span className="text-[#71717A]">Runtime SHA-256: </span>
                        <span className="font-mono text-[var(--accent)]">#{status?.runtimeSha256Short}</span>
                      </div>
                    </div>

                    <div className="flex flex-wrap gap-2 pt-1">
                      {[
                        { label: "Open Runtime", kind: "runtime" },
                        { label: "Open Game", kind: "game" },
                        { label: "Open Logs", kind: "logs" },
                        { label: "Open Config (jinx.json)", kind: "config" },
                      ].map((b) => (
                        <button
                          key={b.kind}
                          type="button"
                          onClick={() => invoke("open_folder", { cfg, kind: b.kind })}
                          className="px-3 py-1.5 rounded-lg bg-[#131318] hover:bg-[#191920] border border-white/10 text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
                        >
                          <FolderOpen className="w-3.5 h-3.5 text-[var(--accent)]" />
                          {b.label}
                        </button>
                      ))}
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            const msg = await invoke<string>("create_desktop_shortcut");
                            notify(msg);
                          } catch (e) {
                            notify(String(e), "err");
                          }
                        }}
                        className="px-3 py-1.5 rounded-lg bg-[#131318] hover:bg-[#191920] border border-white/10 text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
                      >
                        <Laptop className="w-3.5 h-3.5 text-[var(--accent)]" /> Create Desktop Shortcut
                      </button>
                      {heroUrl && (
                        <button
                          type="button"
                          onClick={onResetHero}
                          className="px-3 py-1.5 rounded-lg bg-[#131318] hover:bg-rose-950/50 border border-white/10 text-[11.5px] text-[#D4D4D8] cursor-pointer"
                        >
                          Reset Hero Backdrop
                        </button>
                      )}
                    </div>
                  </div>
                </div>

                {/* Read-Only Cache & VICCERT2 Inspector */}
                <div className="carbon-panel rounded-xl overflow-hidden">
                  <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-emerald-400/75 bg-gradient-to-r from-[#121A15] via-[#121217] to-[#101014] flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <Database className="w-4 h-4 text-emerald-300 shrink-0" />
                      <div className="min-w-0">
                        <h2 className="text-[14px] font-semibold text-[#F4F4F6]">
                          Cache &amp; VICCERT2 Inspector
                        </h2>
                        <p className="text-[11px] text-[#A1A1AA] truncate">
                          Read-only breakdown · {cacheInfo ? `${cacheInfo.totalSizeMb.toFixed(1)} MB total` : "Inspecting..."}
                        </p>
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={cacheLoading}
                      onClick={refreshCache}
                      className="px-2.5 py-1 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11px] text-[#D4D4D8] flex items-center gap-1 cursor-pointer shrink-0"
                    >
                      <RefreshCw className={`w-3 h-3 text-[var(--accent)] ${cacheLoading ? "animate-spin" : ""}`} />
                      Scan
                    </button>
                  </div>

                  <div className="p-4 space-y-2.5">
                    {cacheInfo ? (
                      <>
                        <div className="space-y-1.5">
                          {cacheInfo.folders.map((f) => (
                            <div
                              key={f.id}
                              title={f.note}
                              className="px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/[0.07] flex items-center justify-between gap-3"
                            >
                              <div className="min-w-0">
                                <div className="flex items-center gap-1.5">
                                  <span className="text-[12px] font-medium text-[#E4E4E7] truncate">{f.label}</span>
                                  {f.protected && (
                                    <span className="inline-flex items-center gap-0.5 text-[9.5px] font-mono px-1.5 py-0.2 rounded bg-emerald-500/12 border border-emerald-400/25 text-emerald-300 shrink-0">
                                      <Lock className="w-2.5 h-2.5" /> Protected
                                    </span>
                                  )}
                                </div>
                                <div className="text-[10.5px] font-mono text-[#71717A]">
                                  {f.exists ? `${f.fileCount.toLocaleString()} files` : "Not created yet"}
                                </div>
                              </div>
                              <span className="text-[12px] font-mono text-[var(--accent-hi)] shrink-0 tabular-nums">
                                {f.sizeMb.toFixed(1)} MB
                              </span>
                            </div>
                          ))}
                        </div>

                        <div className="px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/[0.07] text-[11px] font-mono space-y-1">
                          <div className="flex items-center justify-between text-[#A1A1AA]">
                            <span>Pipeline manifests:</span>
                            <span className="text-[#E4E4E7]">
                              {cacheInfo.hasCreatedPipelines ? "created-pipelines.bin OK" : "no pipelines.bin"}
                              {cacheInfo.hasCreatedShaders ? " · shaders.bin OK" : ""}
                            </span>
                          </div>
                          <div className="text-[#71717A] truncate" title={cacheInfo.viccertSummary ?? undefined}>
                            <span className="text-[#A1A1AA]">VICCERT2: </span>
                            {cacheInfo.viccertSummary
                              ? cacheInfo.viccertSummary
                              : cacheInfo.viccertPath
                                ? `Found at ${cacheInfo.viccertPath}`
                                : "No translations.viccert detected"}
                          </div>
                        </div>
                      </>
                    ) : (
                      <div className="text-[11.5px] text-[#71717A]">Scanning runtime cache directories...</div>
                    )}
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
