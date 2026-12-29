import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  PackagePlus,
  RefreshCw,
  RotateCcw,
  Shield,
  ShieldAlert,
  Trash2,
  X,
} from "lucide-react";
import { JinxConfig, ModEntry, ViseItem } from "../types";

interface ViseStatus {
  installed: boolean;
  version: string | null;
  abi: string | null;
  targetBuild: string | null;
  viseLoaderPresent: boolean;
  viseLoaderEnabled: boolean;
  strayProxies: string[];
  latestBackup: string | null;
  backupCount: number;
  viseRoot: string;
}

interface ViseUpdateInfo {
  installedVersion: string | null;
  latestVersion: string;
  updateAvailable: boolean;
  releaseName: string;
  releaseUrl: string;
  publishedAt: string;
  notes: string;
  assetUrl: string | null;
  assetName: string | null;
  assetSize: number | null;
  checksumsUrl: string | null;
  requiredAbiHint: string | null;
  targetBuildHint: string | null;
}

interface ViseUpdateResult {
  status: ViseStatus;
  previousVersion: string | null;
  installedVersion: string | null;
  backupName: string | null;
  sha256Verified: boolean;
  skippedFiles: string[];
  preservedFiles: string[];
}

interface ModZipRouteSummary {
  target: string;
  count: number;
  totalMb: number;
}

interface ModZipPreview {
  zipPath: string;
  modId: string;
  modName: string;
  totalFiles: number;
  totalMb: number;
  strippedWrapper: string | null;
  routes: ModZipRouteSummary[];
  duplicateFiles: string[];
  blockedFiles: string[];
  requiredVise: string | null;
  requiredAbi: string | null;
  installedVise: string | null;
  installedAbi: string | null;
  abiMismatch: boolean;
  warnings: string[];
}

interface ModInstallResult {
  modId: string;
  installedCount: number;
  skippedDuplicates: number;
  blockedFiles: string[];
  installedDisabled: boolean;
  manifestPath: string;
  warnings: string[];
}

interface InstalledModSummary {
  modId: string;
  sourceZip: string;
  installedAt: string;
  requiredVise: string | null;
  requiredAbi: string | null;
  fileCount: number;
  entrypointCount: number;
  enabledCount: number;
  disabledCount: number;
  missingCount: number;
  totalMb: number;
  state: "enabled" | "disabled" | "partial" | "no-entrypoints" | string;
}

interface ModUninstallResult {
  modId: string;
  deletedCount: number;
  skippedShared: number;
  skippedProtected: number;
  prunedDirs: number;
}

interface ModsPanelProps {
  cfg: JinxConfig;
  mods: ModEntry[];
  setMods: (m: ModEntry[]) => void;
  viseItems: ViseItem[];
  setViseItems: (v: ViseItem[]) => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

function isCoreLoader(name: string): boolean {
  const base = name.toLowerCase().replace(/\.disabled$/, "");
  return base === "vise_loader.dll";
}

export function ModsPanel({
  cfg,
  mods,
  setMods,
  viseItems,
  setViseItems,
  notify,
}: ModsPanelProps) {
  const [viseStatus, setViseStatus] = useState<ViseStatus | null>(null);
  const [updateInfo, setUpdateInfo] = useState<ViseUpdateInfo | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updatingVise, setUpdatingVise] = useState(false);
  const [rollingBack, setRollingBack] = useState(false);
  const [lastUpdateNote, setLastUpdateNote] = useState<string | null>(null);

  const [preview, setPreview] = useState<ModZipPreview | null>(null);
  const [previewingZip, setPreviewingZip] = useState(false);
  const [installingZip, setInstallingZip] = useState(false);
  const [skipDuplicates, setSkipDuplicates] = useState(true);
  const [installDisabled, setInstallDisabled] = useState(false);
  const [installedMods, setInstalledMods] = useState<InstalledModSummary[]>([]);
  const [confirmUninstallId, setConfirmUninstallId] = useState<string | null>(null);
  const [busyModId, setBusyModId] = useState<string | null>(null);

  const refreshViseAndItems = async () => {
    try {
      const [st, items, inst] = await Promise.all([
        invoke<ViseStatus>("inspect_vise", { cfg }),
        invoke<ViseItem[]>("list_vise_items", { cfg }),
        invoke<InstalledModSummary[]>("list_installed_mods", { cfg }),
      ]);
      setViseStatus(st);
      setViseItems(items);
      setInstalledMods(inst);
    } catch {
      // ignore transient startup failure
    }
  };

  useEffect(() => {
    refreshViseAndItems();
  }, [cfg.runtimeDir]);

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setLastUpdateNote(null);
    try {
      const info = await invoke<ViseUpdateInfo>("check_vise_update", { cfg });
      setUpdateInfo(info);
      if (info.updateAvailable) {
        notify(`VISE ${info.latestVersion} is available (installed ${info.installedVersion ?? "none"}).`, "ok");
      } else {
        notify(`VISE is up to date (${info.installedVersion ?? info.latestVersion}).`, "ok");
      }
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleUpdateVise = async () => {
    if (!updateInfo?.assetUrl || !updateInfo.assetName) {
      notify("No Windows x64 VISE bundle asset found in release.", "err");
      return;
    }
    setUpdatingVise(true);
    setLastUpdateNote(null);
    try {
      const res = await invoke<ViseUpdateResult>("update_vise", {
        cfg,
        downloadUrl: updateInfo.assetUrl,
        assetName: updateInfo.assetName,
        checksumsUrl: updateInfo.checksumsUrl,
        expectedVersion: updateInfo.latestVersion,
      });
      setViseStatus(res.status);
      const items = await invoke<ViseItem[]>("list_vise_items", { cfg });
      setViseItems(items);
      setUpdateInfo((prev) => (prev ? { ...prev, updateAvailable: false, installedVersion: res.installedVersion } : null));
      const parts = [
        `Updated VISE ${res.previousVersion ?? "none"} → ${res.installedVersion ?? updateInfo.latestVersion}`,
        res.sha256Verified ? "SHA-256 verified" : "SHA-256 unavailable",
        res.skippedFiles.length > 0 ? `skipped ${res.skippedFiles.join(", ")} (vise_loader.dll active)` : null,
        res.preservedFiles.length > 0 ? `preserved ${res.preservedFiles.length} user file(s)` : null,
      ].filter(Boolean);
      const msg = parts.join(" · ");
      setLastUpdateNote(msg);
      notify(msg, "ok");
    } catch (e) {
      notify(String(e), "err");
      await refreshViseAndItems();
    } finally {
      setUpdatingVise(false);
    }
  };

  const handleRollback = async () => {
    if (!viseStatus?.latestBackup) return;
    setRollingBack(true);
    try {
      const next = await invoke<ViseStatus>("rollback_vise", {
        cfg,
        backupName: viseStatus.latestBackup,
      });
      setViseStatus(next);
      const items = await invoke<ViseItem[]>("list_vise_items", { cfg });
      setViseItems(items);
      notify(`Rolled back VISE to ${next.version ?? viseStatus.latestBackup}.`, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setRollingBack(false);
    }
  };

  const handlePickAndPreviewZip = async () => {
    setPreviewingZip(true);
    try {
      const zipPath = await invoke<string | null>("pick_mod_zip");
      if (!zipPath) return;
      const pv = await invoke<ModZipPreview>("preview_mod_zip", { cfg, zipPath });
      setPreview(pv);
      setSkipDuplicates(pv.duplicateFiles.length > 0);
      setInstallDisabled(pv.abiMismatch);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setPreviewingZip(false);
    }
  };

  const handleConfirmInstallZip = async () => {
    if (!preview) return;
    setInstallingZip(true);
    try {
      const res = await invoke<ModInstallResult>("install_mod_zip", {
        cfg,
        zipPath: preview.zipPath,
        skipDuplicates,
        installDisabled,
      });
      await refreshViseAndItems();
      setPreview(null);
      notify(
        `Installed ${res.modId}: ${res.installedCount} file(s)` +
          (res.skippedDuplicates > 0 ? `, skipped ${res.skippedDuplicates} duplicate(s)` : "") +
          (res.installedDisabled ? " (staged disabled)" : ""),
        "ok"
      );
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setInstallingZip(false);
    }
  };

  return (
    <div className="h-full overflow-y-auto space-y-4">
      {/* VISE Status & Updater Card */}
      <div className="carbon-panel rounded-xl overflow-hidden">
        <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex flex-wrap items-center justify-between gap-3">
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
                VISE Script &amp; Plugin Framework
              </h2>
              {viseStatus?.installed ? (
                <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)]">
                  v{viseStatus.version ?? "?"} · ABI {viseStatus.abi ?? "?"}
                </span>
              ) : (
                <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-amber-500/15 border border-amber-400/30 text-amber-300">
                  Not installed
                </span>
              )}
              {viseStatus?.viseLoaderEnabled && (
                <span className="px-2 py-0.5 rounded-full text-[10px] font-mono bg-emerald-500/15 border border-emerald-400/30 text-emerald-300 flex items-center gap-1">
                  <Shield className="w-2.5 h-2.5" /> vise_loader.dll active
                </span>
              )}
            </div>
            <p className="text-[11px] text-[#A1A1AA] mt-0.5">
              Source: letilav0/VISE · Target build {viseStatus?.targetBuild ?? "1.0.2.1"} · Skips xinput1_4.dll automatically while Jinx&apos;s loader is active.
            </p>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              onClick={handleCheckUpdate}
              disabled={checkingUpdate || updatingVise}
              className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${checkingUpdate ? "animate-spin" : ""}`} />
              {checkingUpdate ? "Checking..." : "Check VISE Update"}
            </button>
            {updateInfo?.updateAvailable && (
              <button
                onClick={handleUpdateVise}
                disabled={updatingVise}
                className="px-3 py-1.5 rounded-lg bg-[var(--accent)] hover:brightness-110 text-[var(--cta-ink)] font-semibold text-[11.5px] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
              >
                <Download className="w-3.5 h-3.5" />
                {updatingVise ? "Updating..." : `Update to ${updateInfo.latestVersion}`}
              </button>
            )}
            {viseStatus?.latestBackup && (
              <button
                onClick={handleRollback}
                disabled={rollingBack || updatingVise}
                title={`Restore ${viseStatus.latestBackup}`}
                className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
              >
                <RotateCcw className="w-3.5 h-3.5 text-[var(--accent)]" />
                {rollingBack ? "Rolling back..." : `Rollback (${viseStatus.backupCount})`}
              </button>
            )}
            <button
              onClick={handlePickAndPreviewZip}
              disabled={previewingZip || installingZip}
              className="px-3 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#24242E] border border-[var(--accent-border)] text-[11.5px] text-[#F4F4F6] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
            >
              <PackagePlus className="w-3.5 h-3.5 text-[var(--accent)]" />
              {previewingZip ? "Scanning..." : "Install Mod Zip"}
            </button>
          </div>
        </div>

        {/* Stray Proxy Collision Warning */}
        {viseStatus && viseStatus.strayProxies.length > 0 && (
          <div className="px-5 py-2.5 bg-amber-500/10 border-b border-amber-400/20 flex items-center gap-2.5 text-[11.5px] text-amber-200">
            <ShieldAlert className="w-4 h-4 shrink-0 text-amber-300" />
            <span>
              Proxy DLL collision warning in <span className="font-mono">bin\</span>:{" "}
              <span className="font-mono font-semibold">{viseStatus.strayProxies.join(", ")}</span>.
              {viseStatus.viseLoaderEnabled
                ? " Remove duplicate proxy DLLs to avoid double-loading alongside vise_loader.dll."
                : " Verify this proxy is intended."}
            </span>
          </div>
        )}

        {lastUpdateNote && (
          <div className="px-5 py-2 bg-emerald-500/10 border-b border-emerald-400/20 flex items-center gap-2 text-[11.5px] text-emerald-200">
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0 text-emerald-300" />
            <span>{lastUpdateNote}</span>
          </div>
        )}

        {updateInfo && (
          <div className="px-5 py-2.5 text-[11.5px] text-[#A1A1AA] flex flex-wrap items-center justify-between gap-2">
            <span>
              Latest release: <span className="font-mono text-[#F4F4F6]">{updateInfo.latestVersion}</span>
              {updateInfo.assetName && (
                <> · <span className="font-mono">{updateInfo.assetName}</span></>
              )}
              {updateInfo.assetSize ? ` (${(updateInfo.assetSize / (1024 * 1024)).toFixed(1)} MB)` : ""}
              {updateInfo.checksumsUrl ? " · SHA256SUMS.txt available" : " · No checksums file"}
            </span>
            <span className="text-[#71717A]">
              {updateInfo.updateAvailable ? "Update ready" : "Already up to date"}
            </span>
          </div>
        )}
      </div>

      {/* Mod Zip Preview Confirmation Card */}
      {preview && (
        <div className="carbon-panel rounded-xl overflow-hidden border border-[var(--accent-border)]">
          <div className="px-5 py-3 border-b border-white/10 bg-[#1D1D24] flex items-center justify-between">
            <div>
              <h3 className="text-[13.5px] font-semibold text-[#F4F4F6]">
                Preview Mod Install: {preview.modName}
              </h3>
              <p className="text-[11px] text-[#A1A1AA]">
                {preview.totalFiles} files · {preview.totalMb.toFixed(1)} MB
                {preview.strippedWrapper ? ` · Stripped wrapper dir: ${preview.strippedWrapper}\\` : ""}
              </p>
            </div>
            <button
              onClick={() => setPreview(null)}
              className="p-1 rounded hover:bg-white/10 text-[#A1A1AA] cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>

          <div className="p-4 space-y-3">
            {preview.warnings.length > 0 && (
              <div className="space-y-1.5">
                {preview.warnings.map((w, idx) => (
                  <div
                    key={idx}
                    className={`px-3 py-2 rounded-lg text-[11.5px] flex items-start gap-2 border ${
                      preview.abiMismatch && w.includes("requires VISE")
                        ? "bg-red-500/10 border-red-400/25 text-red-200"
                        : "bg-amber-500/10 border-amber-400/25 text-amber-200"
                    }`}
                  >
                    <AlertTriangle className="w-3.5 h-3.5 shrink-0 mt-0.5" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>
            )}

            <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
              {preview.routes.map((r) => (
                <div
                  key={r.target}
                  className="px-3 py-2 rounded-lg bg-[#0C0C10] border border-white/[0.08] flex items-center justify-between text-[11.5px]"
                >
                  <span className="font-mono text-[var(--accent)] truncate">{r.target}</span>
                  <span className="text-[#A1A1AA] shrink-0 ml-2">
                    {r.count} files · {r.totalMb.toFixed(1)} MB
                  </span>
                </div>
              ))}
            </div>

            {preview.blockedFiles.length > 0 && (
              <div className="text-[11px] text-[#A1A1AA]">
                Blocked core/proxy files:{" "}
                <span className="font-mono text-amber-300">{preview.blockedFiles.join(", ")}</span>
              </div>
            )}

            <div className="flex flex-wrap items-center gap-4 pt-1 text-[11.5px] text-[#D4D4D8]">
              {preview.duplicateFiles.length > 0 && (
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={skipDuplicates}
                    onChange={(e) => setSkipDuplicates(e.target.checked)}
                    className="accent-[var(--accent)]"
                  />
                  Skip {preview.duplicateFiles.length} duplicate file(s) outside scripts\
                </label>
              )}
              <label className="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={installDisabled}
                  onChange={(e) => setInstallDisabled(e.target.checked)}
                  className="accent-[var(--accent)]"
                />
                Stage plugins/scripts disabled (.disabled)
              </label>
            </div>

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                onClick={() => setPreview(null)}
                className="px-3 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[#A1A1AA] cursor-pointer"
              >
                Cancel
              </button>
              <button
                onClick={handleConfirmInstallZip}
                disabled={installingZip}
                className="px-3.5 py-1.5 rounded-lg bg-[var(--accent)] hover:brightness-110 text-[var(--cta-ink)] font-semibold text-[11.5px] cursor-pointer disabled:opacity-50"
              >
                {installingZip
                  ? "Installing..."
                  : installDisabled
                    ? "Stage Disabled"
                    : "Confirm Install"}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 2-Column Responsive Layout: Installed Mods | Native Loaders + VISE Items */}
      <div className="grid grid-cols-1 xl:grid-cols-2 gap-4 items-start">
        {/* Installed Mod Packages (.jinx-mods manifests) */}
        <div className="carbon-panel rounded-xl overflow-hidden min-w-0">
        <div className="px-5 py-2.5 border-b border-white/[0.1] bg-[#121217] flex items-center justify-between">
          <div>
            <span className="text-[13px] font-semibold text-[#F4F4F6]">
              Installed Mods ({installedMods.length})
            </span>
            <p className="text-[10.5px] text-[#71717A]">
              Managed packages with whole-mod enable/disable and clean uninstall.
            </p>
          </div>
          <span className="text-[10.5px] font-mono text-[#71717A]">bin\vise\.jinx-mods\</span>
        </div>
        {installedMods.length === 0 ? (
          <div className="px-5 py-4 text-[12px] text-[#71717A]">
            No manifest-tracked mods installed yet. Use &quot;Install Mod Zip&quot; above to add a package.
          </div>
        ) : (
          <div className="divide-y divide-white/[0.06]">
            {installedMods.map((mod) => {
              const isBusy = busyModId === mod.modId;
              const confirming = confirmUninstallId === mod.modId;
              const isEnabled = mod.state === "enabled";
              const isPartial = mod.state === "partial";
              return (
                <div
                  key={mod.modId}
                  className="px-5 py-3 flex flex-col gap-2"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[12.5px] font-mono text-[#F4F4F6] font-medium truncate">
                          {mod.modId}
                        </span>
                        <span
                          className={`px-1.5 py-0.5 rounded text-[9.5px] font-mono uppercase ${
                            isEnabled
                              ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                              : isPartial
                                ? "bg-amber-500/15 border border-amber-400/30 text-amber-300"
                                : "bg-[#16161C] border border-white/10 text-[#A1A1AA]"
                          }`}
                        >
                          {mod.state}
                        </span>
                        {mod.requiredVise && (
                          <span className="text-[10px] font-mono text-[var(--accent)]">
                            req VISE {mod.requiredVise}+
                          </span>
                        )}
                      </div>
                      <div className="text-[10.5px] text-[#71717A] mt-0.5">
                        {mod.sourceZip} · {mod.fileCount} files · {mod.totalMb.toFixed(1)} MB
                        {mod.entrypointCount > 0 && (
                          <> · {mod.enabledCount}/{mod.entrypointCount} entrypoints enabled</>
                        )}
                        {mod.missingCount > 0 && (
                          <span className="text-amber-300"> · {mod.missingCount} missing</span>
                        )}
                      </div>
                    </div>

                    <div className="flex items-center gap-2 shrink-0">
                      {mod.entrypointCount > 0 && (
                        <button
                          disabled={isBusy}
                          onClick={async () => {
                            setBusyModId(mod.modId);
                            try {
                              const next = await invoke<InstalledModSummary[]>("toggle_installed_mod", {
                                cfg,
                                modId: mod.modId,
                                enable: !isEnabled,
                              });
                              setInstalledMods(next);
                              const items = await invoke<ViseItem[]>("list_vise_items", { cfg });
                              setViseItems(items);
                              notify(
                                `${!isEnabled ? "Enabled" : "Disabled"} ${mod.modId}.`,
                                "ok"
                              );
                            } catch (e) {
                              notify(String(e), "err");
                            } finally {
                              setBusyModId(null);
                            }
                          }}
                          className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer disabled:opacity-50 ${
                            isEnabled
                              ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                              : "bg-[#16161C] border border-white/[0.12] text-[#D4D4D8] hover:border-[var(--accent-border)]"
                          }`}
                        >
                          {isEnabled ? "Disable" : "Enable"}
                        </button>
                      )}
                      {!confirming && (
                        <button
                          disabled={isBusy}
                          onClick={() => setConfirmUninstallId(mod.modId)}
                          className="px-2.5 py-1 rounded-lg bg-[#16161C] hover:bg-red-500/15 border border-white/10 hover:border-red-400/35 text-[11px] text-[#A1A1AA] hover:text-red-200 flex items-center gap-1 cursor-pointer disabled:opacity-50"
                        >
                          <Trash2 className="w-3 h-3" /> Uninstall
                        </button>
                      )}
                    </div>
                  </div>

                  {confirming && (
                    <div className="px-3 py-2 rounded-lg bg-red-500/10 border border-red-400/25 flex flex-wrap items-center justify-between gap-2 text-[11.5px] text-red-200">
                      <span>
                        Remove <span className="font-mono font-semibold">{mod.modId}</span> and delete{" "}
                        <span className="font-semibold">{mod.fileCount}</span> tracked file(s)? Shared and protected files are skipped.
                      </span>
                      <div className="flex items-center gap-2">
                        <button
                          disabled={isBusy}
                          onClick={() => setConfirmUninstallId(null)}
                          className="px-2.5 py-1 rounded bg-[#131318] border border-white/[0.12] text-[#D4D4D8] cursor-pointer"
                        >
                          Cancel
                        </button>
                        <button
                          disabled={isBusy}
                          onClick={async () => {
                            setBusyModId(mod.modId);
                            try {
                              const res = await invoke<ModUninstallResult>("uninstall_mod", {
                                cfg,
                                modId: mod.modId,
                              });
                              setConfirmUninstallId(null);
                              await refreshViseAndItems();
                              notify(
                                `Uninstalled ${res.modId}: deleted ${res.deletedCount} file(s)` +
                                  (res.prunedDirs > 0 ? `, pruned ${res.prunedDirs} empty dir(s)` : "") +
                                  (res.skippedShared > 0 ? `, kept ${res.skippedShared} shared` : ""),
                                "ok"
                              );
                            } catch (e) {
                              notify(String(e), "err");
                            } finally {
                              setBusyModId(null);
                            }
                          }}
                          className="px-2.5 py-1 rounded bg-red-500/80 hover:bg-red-500 text-white font-semibold cursor-pointer disabled:opacity-50"
                        >
                          {isBusy ? "Removing..." : "Confirm Uninstall"}
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>

        {/* Right Column: Native Loaders + VISE Plugins & Scripts */}
        <div className="space-y-4 min-w-0">
          {/* bin\mods\ Native Loaders */}
          <div className="carbon-panel rounded-xl overflow-hidden flex flex-col">
        <div className="px-5 py-3 border-b border-white/[0.1] bg-[#121217] flex items-center justify-between shrink-0">
          <div>
            <h3 className="text-[13.5px] font-semibold text-[#F4F4F6]">
              Native Loaders &amp; bin\mods\ ({mods.length})
            </h3>
            <p className="text-[11px] text-[#A1A1AA]">
              Toggle DLL/ASI plugins inside bin\mods\ without deleting files.
            </p>
          </div>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "runtime" })}
            className="px-3 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[var(--accent)] flex items-center gap-1.5 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5" /> Open Runtime Folder
          </button>
        </div>
        <div className="p-4">
          {mods.length === 0 ? (
            <div className="py-4 text-center text-[12px] text-[#71717A]">
              No mods detected in bin\mods\.
            </div>
          ) : (
            <div className="space-y-2">
              {mods.map((m) => {
                const core = isCoreLoader(m.name);
                return (
                  <div
                    key={m.name}
                    className="flex items-center justify-between px-4 py-2.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]"
                  >
                    <div className="truncate pr-2 flex items-center gap-2">
                      <div className="truncate">
                        <div className="text-[12.5px] font-mono text-[#F4F4F6] truncate flex items-center gap-2">
                          <span>{m.name}</span>
                          {core && (
                            <span className="px-1.5 py-0.5 rounded text-[9.5px] font-sans font-semibold uppercase tracking-wide bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)]">
                              Core Loader
                            </span>
                          )}
                        </div>
                        <div className="text-[11px] text-[#71717A]">{m.sizeKb} KB</div>
                      </div>
                    </div>
                    <button
                      onClick={async () => {
                        if (
                          core &&
                          m.enabled &&
                          !window.confirm(
                            "Disable vise_loader.dll? This stops Jinx from loading VISE plugins and scripts on launch."
                          )
                        ) {
                          return;
                        }
                        try {
                          const next = await invoke<ModEntry[]>("toggle_mod", {
                            cfg,
                            name: m.name,
                          });
                          setMods(next);
                          await refreshViseAndItems();
                        } catch (e) {
                          notify(String(e), "err");
                        }
                      }}
                      className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
                        m.enabled
                          ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                          : "bg-[#16161C] border border-white/10 text-[#71717A]"
                      }`}
                    >
                      {m.enabled ? "Enabled" : "Disabled"}
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* VISE Plugins & Scripts */}
      {viseItems.length > 0 && (
        <div className="carbon-panel rounded-xl overflow-hidden">
          <div className="px-5 py-2.5 border-b border-white/[0.1] bg-[#121217] flex items-center justify-between">
            <span className="text-[13px] font-semibold text-[#F4F4F6]">
              VISE Plugins, Scripts &amp; Packages ({viseItems.length})
            </span>
            <span className="text-[10.5px] font-mono text-[#71717A]">bin\vise\</span>
          </div>
          <div className="divide-y divide-white/[0.05]">
            {viseItems.map((v) => (
              <div
                key={`${v.kind}-${v.name}`}
                className="flex items-center justify-between px-5 py-2"
              >
                <div className="min-w-0">
                  <div className="text-[12px] font-mono text-[#F4F4F6] truncate flex items-center gap-2">
                    <span className="truncate">{v.displayName ?? v.name}</span>
                    {v.version && (
                      <span className="px-1.5 py-0.5 rounded text-[9.5px] font-sans bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent)]">
                        v{v.version}
                      </span>
                    )}
                  </div>
                  <div className="text-[10.5px] text-[#71717A]">
                    {v.kind}{v.displayName ? ` (${v.name})` : ""} · {v.sizeKb} KB
                  </div>
                </div>
                <button
                  onClick={async () => {
                    try {
                      const next = await invoke<ViseItem[]>("toggle_vise_item", {
                        cfg,
                        kind: v.kind,
                        name: v.name,
                      });
                      setViseItems(next);
                    } catch (e) {
                      notify(String(e), "err");
                    }
                  }}
                  className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
                    v.enabled
                      ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                      : "bg-[#16161C] border border-white/10 text-[#71717A]"
                  }`}
                >
                  {v.enabled ? "Enabled" : "Disabled"}
                </button>
              </div>
            ))}
          </div>
        </div>
      )}
        </div>
      </div>
    </div>
  );
}
