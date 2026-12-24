import { invoke } from "@tauri-apps/api/core";
import { CloudDownload, Download, FolderOpen, HardDrive, Laptop, ShieldCheck } from "lucide-react";
import {
  JinxConfig,
  RuntimeComponent,
  RuntimeProgress,
  SystemStatus,
  UpdateInfo,
  UpdateProgress,
} from "../types";
import { SystemHealthCard } from "./SystemHealthCard";
import { UpdatesPanel } from "./UpdatesPanel";

interface SettingsStageProps {
  cfg: JinxConfig;
  status: SystemStatus | null;
  setSec: "health" | "dlls" | "updates" | "paths";
  setSetSec: (v: "health" | "dlls" | "updates" | "paths") => void;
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
  return (
    <div className="h-full flex overflow-hidden">
      <aside className="w-[225px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 p-3.5 flex flex-col justify-between">
        <div className="space-y-1">
          <div className="px-2.5 pb-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
            System &amp; Setup
          </div>
          {(
            [
              ["health", "System Health", ShieldCheck, 0],
              ["dlls", "Runtime DLLs", Download, missingRequiredDlls.length],
              ["updates", "Updates", CloudDownload, latestUpdate?.updateAvailable ? 1 : 0],
              ["paths", "Paths & Build", HardDrive, 0],
            ] as const
          ).map(([id, label, Icon, badgeCount]) => {
            const active = setSec === id;
            return (
              <button
                key={id}
                onClick={() => setSetSec(id)}
                className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                    : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                }`}
              >
                <span className="flex items-center gap-2">
                  <Icon className="w-3.5 h-3.5" />
                  <span>{label}</span>
                </span>
                {badgeCount > 0 && (
                  <span className="px-1.5 py-0.2 rounded-full text-[10px] font-mono bg-amber-500/25 text-amber-200 border border-amber-400/40">
                    {badgeCount}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        <div className="pt-3 border-t border-[#F5E8D0]/[0.07] space-y-1 text-[11px] font-mono text-[#8E8579] px-1">
          <div className="truncate text-[#C8BFB3]">{status?.runtimeExeName ?? "jinx.exe"}</div>
          <div>SHA #{status?.runtimeSha256Short ?? "—"}</div>
        </div>
      </aside>

      <div className="flex-1 overflow-y-auto p-5">
        <div className="max-w-[840px] mx-auto">
          {setSec === "health" ? (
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
          ) : setSec === "dlls" ? (
            <div className="noir-panel rounded-xl overflow-hidden">
              <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
                    Third-Party Runtime DLLs
                  </h2>
                  <p className="text-[11.5px] text-[#9E9589]">
                    SHA-256 verified installers for D3D12 Agility 1.620.2, SDL3, DLSS 310.9.16, Reflex 2 Latewarp 310.7, Streamline 2.14.16, MFG-Unlocker 1.7.3, FSR 2.4, and Intel XeSS 3.0.2.
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  {pendingRecommendedDlls.length > 0 && (
                    <button
                      disabled={downloadingId !== null}
                      onClick={onInstallRecommended}
                      className="px-3 py-1.5 rounded-lg bg-[#E4B86A] text-[#0B0A09] text-[11.5px] font-semibold disabled:opacity-45 cursor-pointer"
                    >
                      {downloadingId === "recommended"
                        ? "Installing..."
                        : `Install Recommended (${pendingRecommendedDlls.length})`}
                    </button>
                  )}
                  <button
                    disabled={downloadingId !== null}
                    onClick={() =>
                      invoke<RuntimeComponent[]>("get_runtime_components", { cfg })
                        .then((next) => {
                          setComponents(next);
                          notify("Verified local runtime SHA-256 digests");
                        })
                        .catch((e) => notify(String(e), "err"))
                    }
                    className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/15 text-[11.5px] text-[#E7DFD3] disabled:opacity-45 cursor-pointer"
                  >
                    Verify All
                  </button>
                  <button
                    disabled={downloadingId !== null}
                    onClick={onImportLocalDlls}
                    className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/15 text-[11.5px] text-[#E7DFD3] disabled:opacity-45 cursor-pointer"
                  >
                    Import Local bin/
                  </button>
                </div>
              </div>
              {rtProgress && (
                <div className="px-5 py-2.5 bg-[#0E0D0B] border-b border-[#E4B86A]/25 space-y-1.5">
                  <div className="flex items-center justify-between text-[11px] font-mono text-[#F3D59B]">
                    <span>{rtProgress.message}</span>
                    <span>
                      {rtProgress.total && rtProgress.total > 0
                        ? `${Math.min(100, Math.round((rtProgress.bytes / rtProgress.total) * 100))}%`
                        : `${(rtProgress.bytes / (1024 * 1024)).toFixed(1)} MB`}
                    </span>
                  </div>
                  <div className="h-1.5 w-full rounded-full bg-[#1C1814] overflow-hidden">
                    <div
                      className="h-full bg-[#E4B86A] transition-all duration-150"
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

              <div className="divide-y divide-[#F5E8D0]/[0.05]">
                {components.map((comp) => {
                  const isBusy = downloadingId === comp.id;
                  return (
                    <div
                      key={comp.id}
                      className="flex items-center justify-between gap-4 px-5 py-2.5 hover:bg-[#F5E8D0]/[0.02]"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-[13px] font-medium text-[#EFEAE2]">
                            {comp.name}
                          </span>
                          <span
                            className={`text-[9.5px] font-mono px-1.5 py-0.2 rounded ${
                              comp.required
                                ? "bg-[#E4B86A]/18 text-[#E4B86A]"
                                : "bg-[#F5E8D0]/[0.06] text-[#8E8579]"
                            }`}
                          >
                            {comp.required ? "REQUIRED" : "OPTIONAL"}
                          </span>
                        </div>
                        <div className="text-[11px] font-mono text-[#8E8579] mt-0.5">
                          {comp.detail} · {comp.sourceLabel}
                        </div>
                        {comp.mismatchedFiles.length > 0 && (
                          <div className="text-[10.5px] font-mono text-amber-300/90 mt-0.5">
                            SHA-256 differs: {comp.mismatchedFiles.join(", ")}
                          </div>
                        )}
                        {comp.missingFiles.length > 0 && (
                          <div className="text-[10.5px] font-mono text-[#8E8579] mt-0.5">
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
                                : "text-[#8E8579]"
                          }`}
                        >
                          {comp.status === "verified"
                            ? "SHA-256 OK"
                            : comp.status === "installed"
                              ? "Needs Repair"
                              : "Missing"}
                        </span>
                        <button
                          disabled={downloadingId !== null}
                          onClick={() => onDownloadComponent(comp.id, comp.name)}
                          className="px-3 py-1 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#F5E8D0]/15 text-[11.5px] text-[#F5F1EB] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
                        >
                          <Download className="w-3 h-3 text-[#E4B86A]" />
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
          ) : setSec === "updates" ? (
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
            <div className="noir-panel rounded-xl overflow-hidden">
              <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F]">
                <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
                  Directories &amp; Build Identity
                </h2>
                <p className="text-[11.5px] text-[#9E9589]">
                  Game and runtime folder bindings, hardware identity, and quick folder access.
                </p>
              </div>

              <div className="p-5 space-y-3">
                {[
                  { label: "Game Directory", key: "gameDir" as const, val: cfg.gameDir },
                  { label: "Runtime Directory", key: "runtimeDir" as const, val: cfg.runtimeDir },
                ].map((row) => (
                  <div
                    key={row.key}
                    className="flex items-center justify-between gap-4 px-4 py-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]"
                  >
                    <div className="min-w-0">
                      <div className="text-[10.5px] font-mono uppercase tracking-wider text-[#8E8579]">
                        {row.label}
                      </div>
                      <div className="text-[12.5px] font-mono text-[#F5F1EB] truncate mt-0.5">
                        {row.val || "Not configured"}
                      </div>
                    </div>
                    <button
                      onClick={() => onPickFolder(row.key)}
                      className="px-3.5 py-1.5 rounded-lg bg-[#1D1A16] hover:bg-[#27221D] border border-[#F5E8D0]/15 text-[11.5px] font-medium shrink-0 cursor-pointer"
                    >
                      Browse...
                    </button>
                  </div>
                ))}

                <div className="grid grid-cols-2 gap-3 text-[12px] px-4 py-3 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]">
                  <div className="truncate">
                    <span className="text-[#8E8579]">CPU: </span>
                    <span>{status?.cpuName}</span>
                  </div>
                  <div>
                    <span className="text-[#8E8579]">Runtime SHA-256: </span>
                    <span className="font-mono text-[#E4B86A]">
                      #{status?.runtimeSha256Short}
                    </span>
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
                      onClick={() => invoke("open_folder", { cfg, kind: b.kind })}
                      className="px-3 py-1.5 rounded-lg bg-[#161411] hover:bg-[#1E1B17] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" />
                      {b.label}
                    </button>
                  ))}
                  <button
                    onClick={async () => {
                      try {
                        const msg = await invoke<string>("create_desktop_shortcut");
                        notify(msg);
                      } catch (e) {
                        notify(String(e), "err");
                      }
                    }}
                    className="px-3 py-1.5 rounded-lg bg-[#161411] hover:bg-[#1E1B17] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
                  >
                    <Laptop className="w-3.5 h-3.5 text-[#E4B86A]" /> Create Desktop Shortcut
                  </button>
                  {heroUrl && (
                    <button
                      onClick={onResetHero}
                      className="px-3 py-1.5 rounded-lg bg-[#161411] hover:bg-rose-950/50 border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] cursor-pointer"
                    >
                      Reset Hero Backdrop
                    </button>
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
