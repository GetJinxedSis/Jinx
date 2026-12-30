import { useEffect, useState, useCallback, useMemo, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getVersion } from "@tauri-apps/api/app";
import { X } from "lucide-react";
import {
  ActiveSaveSummary,
  ActiveSessionInfo,
  BenchmarkRun,
  ControlsConfig,
  CrashDiagnosis,
  GameSettingsIni,
  GpuRecommendation,
  JinxConfig,
  LiveSessionMetrics,
  LiveTelemetryDelta,
  ModEntry,
  MonitorInfo,
  NativeProgressEvent,
  NativeStatus,
  ParsedIniPreset,
  RuntimeComponent,
  RuntimeProgress,
  RuntimeSettings,
  SaveBackup,
  SaveImportResult,
  SaveScanResult,
  SyncFromIniResult,
  SystemStatus,
  TelemetrySummary,
  TrimAction,
  UiThemeId,
  UpdateInfo,
  UpdateProgress,
  UserPreset,
  ViseItem,
  VramEstimate,
} from "./types";
import {
  applyVisualsToState,
  computeDirtyDiff,
  computeModifiedCounts,
  DEFAULT_GAME_SETTINGS,
  DEFAULT_RUNTIME_SETTINGS,
  extractVisualsFromState,
  findPresetById,
  getAllPresets,
  getPresetBaselineGameSettings,
  getPresetBaselineSettings,
  slugifyPresetId,
} from "./presets";
import { TopBar, type TabId } from "./components/TopBar";
import { PlayStage } from "./components/PlayStage";
import { ConfigureStage, type ConfigSection } from "./components/ConfigureStage";
import { TelemetryStage, type TelemetryView } from "./components/TelemetryStage";
import { LibraryStage } from "./components/LibraryStage";
import { SettingsStage } from "./components/SettingsStage";
import { PresetImportModal } from "./components/PresetImportModal";
import { PresetExportModal } from "./components/PresetExportModal";
import { LaunchPreviewModal } from "./components/LaunchPreviewModal";
import { CrashReporterModal, type CrashBundleInfo } from "./components/CrashReporterModal";
import { CommandPalette, type CommandItem } from "./components/CommandPalette";
import { computeSettingConflicts } from "./components/ConflictBanner";

const EMPTY_LIVE_METRICS: LiveSessionMetrics = {
  fps: null,
  gapMs: null,
  gpuBusyPct: null,
  prepMs: null,
  drawsPerFrame: null,
  presentP95Ms: null,
  vramUsedMb: null,
  vramBudgetMb: null,
  vramText: null,
};

function formatDuration(sec: number): string {
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export default function App() {
  const [tab, setTab] = useState<TabId>("play");
  const [cfgSec, setCfgSec] = useState<ConfigSection>("visuals");
  const [telView, setTelView] = useState<TelemetryView>("charts");
  const [libSec, setLibSec] = useState<"saves" | "mods" | "screenshots">("saves");
  const [setSec, setSetSec] = useState<"health" | "dlls" | "updates">("health");
  const [appVersion, setAppVersion] = useState("0.7.0");
  const [isMaximized, setIsMaximized] = useState(false);
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [launchPreviewOpen, setLaunchPreviewOpen] = useState(false);

  const [session, setSession] = useState<ActiveSessionInfo>({
    running: false,
    pid: null,
    startedUnix: 0,
    safeMode: false,
  });
  const [sessionElapsedSec, setSessionElapsedSec] = useState(0);
  const [liveMetrics, setLiveMetrics] = useState<LiveSessionMetrics>(EMPTY_LIVE_METRICS);

  const [cfg, setCfg] = useState<JinxConfig | null>(null);
  const [draftSettings, setDraftSettings] = useState<RuntimeSettings>(DEFAULT_RUNTIME_SETTINGS);
  const [savedGs, setSavedGs] = useState<GameSettingsIni>(DEFAULT_GAME_SETTINGS);
  const [draftGs, setDraftGs] = useState<GameSettingsIni>(DEFAULT_GAME_SETTINGS);

  const [heroUrl, setHeroUrl] = useState<string | null>(null);
  const [status, setStatus] = useState<SystemStatus | null>(null);
  const [nativeStatus, setNativeStatus] = useState<NativeStatus | null>(null);
  const [nativeProgress, setNativeProgress] = useState<NativeProgressEvent | null>(null);
  const [preparingNative, setPreparingNative] = useState(false);
  const [telemetry, setTelemetry] = useState<TelemetrySummary | null>(null);
  const [benchmarks, setBenchmarks] = useState<BenchmarkRun[]>([]);
  const [mods, setMods] = useState<ModEntry[]>([]);
  const [viseItems, setViseItems] = useState<ViseItem[]>([]);
  const [backups, setBackups] = useState<SaveBackup[]>([]);
  const [activeSave, setActiveSave] = useState<ActiveSaveSummary | null>(null);
  const [saveScan, setSaveScan] = useState<SaveScanResult | null>(null);
  const [scanningSaves, setScanningSaves] = useState(false);
  const [quickImportingSave, setQuickImportingSave] = useState(false);
  const [components, setComponents] = useState<RuntimeComponent[]>([]);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [rtProgress, setRtProgress] = useState<RuntimeProgress | null>(null);
  const [vramFit, setVramFit] = useState<VramEstimate | null>(null);
  const [trimUndoSettings, setTrimUndoSettings] = useState<RuntimeSettings | null>(null);
  const [crashDiag, setCrashDiag] = useState<CrashDiagnosis | null>(null);
  const [activeCrashBundle, setActiveCrashBundle] = useState<CrashBundleInfo | null>(null);
  const [latestCrashBundle, setLatestCrashBundle] = useState<CrashBundleInfo | null>(null);
  const [copyingDiag, setCopyingDiag] = useState(false);
  const [latestUpdate, setLatestUpdate] = useState<UpdateInfo | null>(null);
  const [releaseHistory, setReleaseHistory] = useState<UpdateInfo[]>([]);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [installingTag, setInstallingTag] = useState<string | null>(null);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgress | null>(null);
  const [toasts, setToasts] = useState<{ id: number; text: string; kind: "ok" | "err" }[]>([]);
  const toastIdRef = useRef(1);
  const [consoleOut, setConsoleOut] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [envKey, setEnvKey] = useState("");
  const [envVal, setEnvVal] = useState("");
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [cfgSearch, setCfgSearch] = useState("");
  const [modifiedOnly, setModifiedOnly] = useState(false);

  const [showSaveAs, setShowSaveAs] = useState(false);
  const [saveAsName, setSaveAsName] = useState("");
  const [parsedImport, setParsedImport] = useState<ParsedIniPreset | null>(null);
  const [showExportModal, setShowExportModal] = useState(false);
  const [dragPresetId, setDragPresetId] = useState<string | null>(null);
  const [dragOverId, setDragOverId] = useState<string | null>(null);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");

  const notify = useCallback((text: string, kind: "ok" | "err" = "ok") => {
    const id = toastIdRef.current++;
    setToasts((prev) => [...prev.slice(-2), { id, text, kind }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3800);
  }, []);

  const dirtyDiff = useMemo(
    () =>
      cfg
        ? computeDirtyDiff(draftSettings, cfg.settings, draftGs, savedGs)
        : { visualCount: 0, rigCount: 0, total: 0 },
    [cfg, draftSettings, draftGs, savedGs]
  );

  const dirtyRef = useRef(0);
  dirtyRef.current = dirtyDiff.total;

  const modCounts = useMemo(
    () => (cfg ? computeModifiedCounts(cfg, draftSettings, draftGs) : null),
    [cfg, draftSettings, draftGs]
  );

  const allPresets = useMemo(() => (cfg ? getAllPresets(cfg) : []), [cfg]);
  const baseSettings = useMemo(
    () => (cfg ? getPresetBaselineSettings(cfg, cfg.activeProfile) : DEFAULT_RUNTIME_SETTINGS),
    [cfg]
  );
  const baseGs = useMemo(
    () => (cfg ? getPresetBaselineGameSettings(cfg, cfg.activeProfile) : DEFAULT_GAME_SETTINGS),
    [cfg]
  );

  const syncFromIni = useCallback(
    async (targetCfg: JinxConfig, silent = true) => {
      try {
        const res = await invoke<SyncFromIniResult>("sync_from_settings_ini", { cfg: targetCfg });
        setSavedGs(res.gameSettings);
        setDraftGs(res.gameSettings);
        let nextCfg = targetCfg;
        let changed = false;
        let settingsChanged = false;
        const nextSettings: RuntimeSettings = { ...targetCfg.settings };
        if (res.found && Object.keys(res.runtimePatch).length > 0) {
          for (const [k, v] of Object.entries(res.runtimePatch)) {
            const key = k as keyof RuntimeSettings;
            if (nextSettings[key] !== v) {
              (nextSettings as unknown as Record<string, unknown>)[key] = v;
              changed = true;
              settingsChanged = true;
            }
          }
        }
        if (res.uiTheme && (targetCfg.uiTheme || "obsidian-ice") !== res.uiTheme) {
          nextCfg = { ...nextCfg, uiTheme: res.uiTheme };
          changed = true;
        }
        if (changed) {
          const updated: JinxConfig = settingsChanged ? { ...nextCfg, settings: nextSettings } : nextCfg;
          setCfg(updated);
          if (settingsChanged) setDraftSettings(nextSettings);
          await invoke("save_config", { cfg: updated }).catch(() => {});
          if (!silent) notify("Synced latest in-game F10 changes from settings.ini");
          return updated;
        } else if (!silent) {
          notify(res.found ? "settings.ini is already in sync" : "settings.ini not created yet");
        }
      } catch (e) {
        if (!silent) notify(String(e), "err");
      }
      return targetCfg;
    },
    [notify]
  );

  const refreshData = useCallback((c: JinxConfig) => {
    invoke<SystemStatus>("get_quick_status", { cfg: c })
      .then((quick) =>
        setStatus((prev) => ({
          ...quick,
          cpuName: prev && !prev.cpuName.startsWith("Detecting") ? prev.cpuName : quick.cpuName,
          gpuName: prev && !prev.gpuName.startsWith("Detecting") ? prev.gpuName : quick.gpuName,
          runtimeSha256Short:
            prev && prev.runtimeSha256Short !== "…" ? prev.runtimeSha256Short : quick.runtimeSha256Short,
          cacheSizeMb: prev ? prev.cacheSizeMb : quick.cacheSizeMb,
        }))
      )
      .catch(() => {});

    if (c.heroImagePath) {
      invoke<string | null>("read_hero_data_url", { path: c.heroImagePath })
        .then(setHeroUrl)
        .catch(() => setHeroUrl(null));
    } else {
      setHeroUrl(null);
    }

    invoke<RuntimeComponent[]>("get_runtime_components", { cfg: c }).then(setComponents).catch(() => {});
    invoke<ModEntry[]>("list_mods", { cfg: c }).then(setMods).catch(() => {});
    invoke<SaveBackup[]>("list_save_backups", { cfg: c }).then(setBackups).catch(() => {});
    invoke<ActiveSaveSummary>("get_active_save_summary", { cfg: c }).then(setActiveSave).catch(() => {});
    setScanningSaves(true);
    invoke<SaveScanResult>("scan_discovered_saves", { cfg: c })
      .then((res) => {
        setSaveScan(res);
        setActiveSave(res.active);
      })
      .catch(() => {})
      .finally(() => setScanningSaves(false));
    invoke<TelemetrySummary>("get_play_log_summary", { cfg: c }).then(setTelemetry).catch(() => {});
    invoke<SystemStatus>("get_status", { cfg: c }).then(setStatus).catch(() => {});
    invoke<NativeStatus>("get_native_status", { runtimeDir: c.runtimeDir, gameDir: c.gameDir })
      .then(setNativeStatus)
      .catch(() => {});
    invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg: c }).then(setCrashDiag).catch(() => {});
    invoke<CrashBundleInfo | null>("get_latest_crash_bundle", { cfg: c }).then(setLatestCrashBundle).catch(() => {});
    invoke<ViseItem[]>("list_vise_items", { cfg: c }).then(setViseItems).catch(() => {});
    invoke<BenchmarkRun[]>("list_benchmark_runs", { cfg: c }).then(setBenchmarks).catch(() => {});
  }, []);

  const cfgRef = useRef<JinxConfig | null>(null);
  cfgRef.current = cfg;

  useEffect(() => {
    let unlistenRelaunch: (() => void) | null = null;
    let unlistenCrash: (() => void) | null = null;
    let unlistenStarted: (() => void) | null = null;
    let unlistenExited: (() => void) | null = null;
    let unlistenLiveTel: (() => void) | null = null;
    let unlistenIniChanged: (() => void) | null = null;

    listen("jinx-relaunch-requested", async () => {
      const current = cfgRef.current;
      if (!current) return;
      notify("Syncing in-game F10 changes & relaunching...", "ok");
      const updated = await syncFromIni(current, true);
      try {
        await new Promise((r) => setTimeout(r, 350));
        const msg = await invoke<string>("launch_game", { cfg: updated });
        notify(msg, "ok");
      } catch (e) {
        notify(`Relaunch failed: ${String(e)}`, "err");
      }
    }).then((fn) => {
      unlistenRelaunch = fn;
    });

    listen<CrashBundleInfo>("jinx-crash-detected", (event) => {
      const bundle = event.payload;
      setLatestCrashBundle(bundle);
      setActiveCrashBundle(bundle);
      const current = cfgRef.current;
      if (current) {
        invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg: current }).then(setCrashDiag).catch(() => {});
      }
      notify(`Crash captured (${bundle.exceptionCode}) — bundle ready to export.`, "err");
    }).then((fn) => {
      unlistenCrash = fn;
    });

    listen<ActiveSessionInfo>("jinx-game-started", (ev) => {
      setSession(ev.payload);
      setSessionElapsedSec(0);
      setLiveMetrics(EMPTY_LIVE_METRICS);
    }).then((fn) => {
      unlistenStarted = fn;
    });

    listen<{ pid: number; exitCode: number }>("jinx-game-exited", () => {
      setSession({ running: false, pid: null, startedUnix: 0, safeMode: false });
      setLiveMetrics(EMPTY_LIVE_METRICS);
      const current = cfgRef.current;
      if (current) {
        invoke<BenchmarkRun[]>("list_benchmark_runs", { cfg: current }).then(setBenchmarks).catch(() => {});
        invoke<TelemetrySummary>("get_play_log_summary", { cfg: current }).then(setTelemetry).catch(() => {});
      }
    }).then((fn) => {
      unlistenExited = fn;
    });

    listen<LiveTelemetryDelta>("jinx-live-telemetry", (ev) => {
      const d = ev.payload;
      setLiveMetrics((prev) => ({
        fps: d.fpsEstimate ?? prev.fps,
        gapMs: d.gapMs ?? prev.gapMs,
        gpuBusyPct: d.gpuBusyPct ?? prev.gpuBusyPct,
        prepMs: d.prepMs ?? prev.prepMs,
        drawsPerFrame: d.drawsPerFrame ?? prev.drawsPerFrame,
        presentP95Ms: d.presentP95Ms ?? prev.presentP95Ms,
        vramUsedMb: d.vramUsedMb ?? prev.vramUsedMb,
        vramBudgetMb: d.vramBudgetMb ?? prev.vramBudgetMb,
        vramText: d.vramText ?? prev.vramText,
      }));
      setTelemetry((prev) => {
        const base: TelemetrySummary = prev ?? {
          found: true,
          logPath: "",
          fpsEstimate: null,
          gapMs: null,
          submitSpanMs: null,
          maxSubmitMs: null,
          vramText: null,
          samples: [],
          tailLines: [],
        };
        return {
          ...base,
          found: true,
          fpsEstimate: d.fpsEstimate ?? base.fpsEstimate,
          gapMs: d.gapMs ?? base.gapMs,
          submitSpanMs: d.submitSpanMs ?? base.submitSpanMs,
          maxSubmitMs: d.maxSubmitMs ?? base.maxSubmitMs,
          vramText: d.vramText ?? base.vramText,
          samples: [...base.samples, ...d.newSamples].slice(-60),
          tailLines: [...base.tailLines, ...d.newLines].slice(-60),
        };
      });
    }).then((fn) => {
      unlistenLiveTel = fn;
    });

    listen("jinx-settings-ini-changed", () => {
      const current = cfgRef.current;
      if (current && dirtyRef.current === 0) syncFromIni(current, true);
    }).then((fn) => {
      unlistenIniChanged = fn;
    });

    return () => {
      unlistenRelaunch?.();
      unlistenCrash?.();
      unlistenStarted?.();
      unlistenExited?.();
      unlistenLiveTel?.();
      unlistenIniChanged?.();
    };
  }, [notify, syncFromIni]);

  useEffect(() => {
    const currentWin = getCurrentWindow();
    let disposed = false;
    let unlistenResize: (() => void) | null = null;
    const syncMax = () => {
      currentWin
        .isMaximized()
        .then((val) => {
          if (!disposed) setIsMaximized(val);
        })
        .catch(() => {});
    };
    syncMax();
    currentWin
      .onResized(syncMax)
      .then((fn) => {
        if (disposed) fn();
        else unlistenResize = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlistenResize?.();
    };
  }, []);

  useEffect(() => {
    getVersion().then(setAppVersion).catch(() => {});
    invoke<ActiveSessionInfo>("get_active_session").then(setSession).catch(() => {});
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  useEffect(() => {
    if (!session.running || !session.startedUnix) {
      setSessionElapsedSec(0);
      return;
    }
    const tick = () => setSessionElapsedSec(Math.max(0, Math.floor(Date.now() / 1000) - session.startedUnix));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, [session.running, session.startedUnix]);

  const rescanSaves = useCallback(
    async (silent = true) => {
      const c = cfgRef.current;
      if (!c) return;
      setScanningSaves(true);
      try {
        const res = await invoke<SaveScanResult>("scan_discovered_saves", { cfg: c });
        setSaveScan(res);
        setActiveSave(res.active);
        if (!silent) {
          notify(`Found ${res.sources.length} save source${res.sources.length === 1 ? "" : "s"} in ${res.scannedMs} ms`);
        }
      } catch (e) {
        if (!silent) notify(String(e), "err");
      } finally {
        setScanningSaves(false);
      }
    },
    [notify]
  );

  const recommendedExternalSave = useMemo(
    () => saveScan?.sources.find((s) => s.isRecommended) ?? null,
    [saveScan]
  );

  const handleQuickImportBestSave = useCallback(async () => {
    const c = cfgRef.current;
    if (!c || !recommendedExternalSave) return;
    setQuickImportingSave(true);
    try {
      const res = await invoke<SaveImportResult>("import_discovered_save", {
        cfg: c,
        savesUserDir: recommendedExternalSave.savesUserDir,
        storageDir: recommendedExternalSave.storageDir,
        sourceLabel: recommendedExternalSave.sourceLabel,
        includeStorage: recommendedExternalSave.hasStorage,
      });
      setSaveScan(res.scan);
      setActiveSave(res.scan.active);
      setBackups(res.backups);
      notify(res.message);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setQuickImportingSave(false);
    }
  }, [recommendedExternalSave, notify]);

  useEffect(() => {
    invoke<JinxConfig>("load_config").then((loaded) => {
      const normalized: JinxConfig = {
        ...loaded,
        uiTheme: loaded.uiTheme || "obsidian-ice",
        settings: { ...DEFAULT_RUNTIME_SETTINGS, ...loaded.settings },
        userPresets: loaded.userPresets ?? [],
        presetOverrides: loaded.presetOverrides ?? {},
        presetOrder: loaded.presetOrder ?? [],
        presetRenames: loaded.presetRenames ?? {},
      };
      setCfg(normalized);
      setDraftSettings(normalized.settings);
      refreshData(normalized);
      syncFromIni(normalized, true);
      invoke<UpdateInfo>("check_for_update", { cfg: normalized }).then(setLatestUpdate).catch(() => {});
      invoke<UpdateInfo[]>("list_releases", { cfg: normalized }).then(setReleaseHistory).catch(() => {});
    });
    invoke<MonitorInfo[]>("list_monitors").then(setMonitors).catch(() => {});
  }, [refreshData, syncFromIni]);

  useEffect(() => {
    document.documentElement.dataset.theme = cfg?.uiTheme || "obsidian-ice";
  }, [cfg?.uiTheme]);

  useEffect(() => {
    const onFocus = () => {
      if (cfgRef.current) {
        invoke<ActiveSaveSummary>("get_active_save_summary", { cfg: cfgRef.current }).then(setActiveSave).catch(() => {});
        if (dirtyRef.current === 0) syncFromIni(cfgRef.current, true);
      }
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [syncFromIni]);

  const updateCfg = useCallback(
    async (updater: (prev: JinxConfig) => JinxConfig, refresh = false) => {
      if (!cfg) return;
      const next = updater(cfg);
      setCfg(next);
      setDraftSettings(next.settings);
      try {
        await invoke("save_config", { cfg: next });
        if (refresh) refreshData(next);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, notify, refreshData]
  );

  const handleChangeTheme = useCallback(
    async (theme: UiThemeId) => {
      if (!cfg) return;
      const next: JinxConfig = { ...cfg, uiTheme: theme };
      setCfg(next);
      try {
        await invoke("save_config", { cfg: next });
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, notify]
  );

  const activatePreset = useCallback(
    async (presetId: string) => {
      if (!cfg) return;
      const target = findPresetById(cfg, presetId);
      if (!target) return;
      const { nextSettings, nextGs, resetExtraKeys } = applyVisualsToState(cfg.settings, savedGs, target.visuals);
      const nextCfg: JinxConfig = {
        ...cfg,
        activeProfile: target.id,
        customBaseProfile: null,
        settings: nextSettings,
      };
      setCfg(nextCfg);
      setDraftSettings(nextSettings);
      setSavedGs(nextGs);
      setDraftGs(nextGs);
      setShowSaveAs(false);
      try {
        await invoke("save_config", { cfg: nextCfg });
        await invoke("save_game_settings", { cfg: nextCfg, settings: nextGs, resetExtraKeys });
        notify(`Switched to "${target.name}" (PC/Display/Upscaler prefs preserved)`);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, savedGs, notify]
  );

  const applyStagedChanges = useCallback(
    async (mode: "fork-or-rig" | "overwrite-active" | "save-new", newName?: string) => {
      if (!cfg) return;
      const visualsChanged = dirtyDiff.visualCount > 0;
      const prevExtraKeys = Object.keys(savedGs.extraCvars ?? {});
      const resetExtraKeys = prevExtraKeys.filter((k) => !(k in (draftGs.extraCvars ?? {})));
      let nextCfg: JinxConfig = {
        ...cfg,
        settings: { ...draftSettings, extraEnv: { ...draftSettings.extraEnv } },
      };
      let toastMsg = "Applied PC / Rig preferences";

      if (mode === "save-new" && newName && newName.trim()) {
        const cleanName = newName.trim();
        const id = `user:${slugifyPresetId(cleanName)}`;
        const visuals = extractVisualsFromState(draftSettings, draftGs);
        const newPreset: UserPreset = {
          id,
          name: cleanName,
          tag: visuals.consoleTarget === "series-s" ? "SERIES-S" : "CUSTOM",
          summary: "Custom visual & console preset.",
          vram: "Custom",
          visuals,
        };
        nextCfg = {
          ...nextCfg,
          activeProfile: id,
          customBaseProfile: null,
          userPresets: [
            ...(cfg.userPresets ?? []).filter((p) => p.id !== id && p.name !== cleanName),
            newPreset,
          ],
        };
        toastMsg = `Saved & activated new preset "${cleanName}"`;
      } else if (mode === "overwrite-active" && cfg.activeProfile !== "custom") {
        const current = findPresetById(cfg, cfg.activeProfile);
        const visuals = extractVisualsFromState(draftSettings, draftGs);
        if (current?.isBuiltin) {
          nextCfg = {
            ...nextCfg,
            presetOverrides: { ...(cfg.presetOverrides ?? {}), [current.id]: visuals },
          };
          toastMsg = `Updated "${current.name}" preset (factory default still restorable)`;
        } else if (current) {
          nextCfg = {
            ...nextCfg,
            userPresets: (cfg.userPresets ?? []).map((p) =>
              p.id === current.id || p.name === current.name ? { ...p, visuals } : p
            ),
          };
          toastMsg = `Updated preset "${current.name}"`;
        }
      } else if (visualsChanged) {
        const baseForCustom =
          cfg.activeProfile === "custom" ? (cfg.customBaseProfile ?? "series-x") : cfg.activeProfile;
        nextCfg = { ...nextCfg, activeProfile: "custom", customBaseProfile: baseForCustom };
        toastMsg =
          dirtyDiff.rigCount > 0
            ? "Forked visual changes to Custom & applied Rig preferences"
            : "Forked visual changes into Custom profile";
      }

      setCfg(nextCfg);
      setDraftSettings(nextCfg.settings);
      setSavedGs(draftGs);
      setShowSaveAs(false);
      setSaveAsName("");

      try {
        await invoke("save_config", { cfg: nextCfg });
        await invoke("save_game_settings", { cfg: nextCfg, settings: draftGs, resetExtraKeys });
        notify(toastMsg);
        return nextCfg;
      } catch (e) {
        notify(String(e), "err");
        return null;
      }
    },
    [cfg, draftSettings, draftGs, savedGs, dirtyDiff, notify]
  );

  const discardStagedChanges = useCallback(() => {
    if (!cfg) return;
    setDraftSettings(cfg.settings);
    setDraftGs(savedGs);
    setShowSaveAs(false);
    setSaveAsName("");
    notify("Discarded unsaved changes");
  }, [cfg, savedGs, notify]);

  const restoreBuiltinFactory = useCallback(
    async (presetId: string) => {
      if (!cfg) return;
      const nextOverrides = { ...(cfg.presetOverrides ?? {}) };
      delete nextOverrides[presetId];
      const nextRenames = { ...(cfg.presetRenames ?? {}) };
      delete nextRenames[presetId];
      const tempCfg: JinxConfig = { ...cfg, presetOverrides: nextOverrides, presetRenames: nextRenames };
      const factoryPreset = findPresetById(tempCfg, presetId);
      if (!factoryPreset) return;

      let nextCfg = tempCfg;
      let nextGs = savedGs;
      let resetExtraKeys: string[] = [];
      if (cfg.activeProfile === presetId) {
        const applied = applyVisualsToState(cfg.settings, savedGs, factoryPreset.visuals);
        nextCfg = { ...tempCfg, settings: applied.nextSettings };
        nextGs = applied.nextGs;
        resetExtraKeys = applied.resetExtraKeys;
        setDraftSettings(applied.nextSettings);
        setSavedGs(nextGs);
        setDraftGs(nextGs);
      }

      setCfg(nextCfg);
      try {
        await invoke("save_config", { cfg: nextCfg });
        if (cfg.activeProfile === presetId) {
          await invoke("save_game_settings", { cfg: nextCfg, settings: nextGs, resetExtraKeys });
        }
        notify(`Restored "${factoryPreset.name}" to factory defaults`);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, savedGs, notify]
  );

  const deleteUserPreset = useCallback(
    async (presetId: string, presetName: string) => {
      if (!cfg) return;
      const remaining = (cfg.userPresets ?? []).filter((p) => p.id !== presetId && p.name !== presetName);
      const nextCfg: JinxConfig = {
        ...cfg,
        activeProfile: cfg.activeProfile === presetId ? "custom" : cfg.activeProfile,
        userPresets: remaining,
      };
      setCfg(nextCfg);
      try {
        await invoke("save_config", { cfg: nextCfg });
        notify(`Deleted preset "${presetName}"`);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, notify]
  );

  const handleStartImportIni = useCallback(async () => {
    try {
      const path = await invoke<string | null>("pick_preset_ini_file");
      if (!path) return;
      const parsed = await invoke<ParsedIniPreset>("parse_preset_ini", { path });
      setParsedImport(parsed);
    } catch (e) {
      notify(String(e), "err");
    }
  }, [notify]);

  const handleConfirmImportIni = useCallback(
    async (opts: {
      name: string;
      tag: string;
      vram: string;
      activateNow: boolean;
      importRig: boolean;
      importBindings: boolean;
    }) => {
      if (!cfg || !parsedImport) return;
      const id = `user:${slugifyPresetId(opts.name)}`;
      const newPreset: UserPreset = {
        id,
        name: opts.name,
        tag: opts.tag,
        summary: `Imported from ${parsedImport.filePath.split(/[\\/]/).pop() ?? "preset.ini"}.`,
        vram: opts.vram,
        visuals: parsedImport.visuals,
      };
      let nextSettings: RuntimeSettings = { ...cfg.settings };
      if (opts.importRig) {
        for (const [k, v] of Object.entries(parsedImport.rigSettings)) {
          (nextSettings as unknown as Record<string, unknown>)[k] = v;
        }
      }
      let nextGs = savedGs;
      let resetExtraKeys: string[] = [];
      let nextActiveProfile = cfg.activeProfile;
      let nextCustomBase = cfg.customBaseProfile;
      if (opts.activateNow) {
        const applied = applyVisualsToState(nextSettings, savedGs, newPreset.visuals);
        nextSettings = applied.nextSettings;
        nextGs = applied.nextGs;
        resetExtraKeys = applied.resetExtraKeys;
        nextActiveProfile = id;
        nextCustomBase = null;
      }
      const nextCfg: JinxConfig = {
        ...cfg,
        activeProfile: nextActiveProfile,
        customBaseProfile: nextCustomBase,
        settings: nextSettings,
        userPresets: [
          ...(cfg.userPresets ?? []).filter((p) => p.id !== id && p.name !== opts.name),
          newPreset,
        ],
      };
      setCfg(nextCfg);
      setDraftSettings(nextSettings);
      if (opts.activateNow) {
        setSavedGs(nextGs);
        setDraftGs(nextGs);
      }
      setParsedImport(null);
      try {
        await invoke("save_config", { cfg: nextCfg });
        if (opts.activateNow) {
          await invoke("save_game_settings", { cfg: nextCfg, settings: nextGs, resetExtraKeys });
        }
        if (opts.importBindings && Object.keys(parsedImport.bindings).length > 0) {
          const curCtrl = await invoke<ControlsConfig>("load_controls_ini", { cfg: nextCfg });
          await invoke("save_controls_ini", {
            cfg: nextCfg,
            controls: { ...curCtrl, bindings: { ...curCtrl.bindings, ...parsedImport.bindings } },
          });
        }
        notify(`Imported preset "${opts.name}"`);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, parsedImport, savedGs, notify]
  );

  const reorderPresets = useCallback(
    async (fromId: string, toId: string) => {
      if (!cfg || fromId === toId) return;
      const ids = allPresets.map((p) => p.id);
      const fromIdx = ids.indexOf(fromId);
      const toIdx = ids.indexOf(toId);
      if (fromIdx === -1 || toIdx === -1) return;
      ids.splice(fromIdx, 1);
      ids.splice(toIdx, 0, fromId);
      await updateCfg((p) => ({ ...p, presetOrder: ids }));
    },
    [cfg, allPresets, updateCfg]
  );

  const commitRenamePreset = useCallback(
    async (presetId: string, isBuiltin: boolean, rawName: string) => {
      const clean = rawName.trim();
      setRenamingId(null);
      if (!cfg || !clean) return;
      if (isBuiltin) {
        await updateCfg((p) => ({ ...p, presetRenames: { ...(p.presetRenames ?? {}), [presetId]: clean } }));
      } else {
        await updateCfg((p) => ({
          ...p,
          userPresets: (p.userPresets ?? []).map((u) =>
            u.id === presetId || `user:${slugifyPresetId(u.name)}` === presetId ? { ...u, name: clean } : u
          ),
        }));
      }
      notify(`Renamed preset to "${clean}"`);
    },
    [cfg, updateCfg, notify]
  );

  const handleConfirmExportIni = useCallback(
    async (opts: { name: string; includeVisuals: boolean; includeRig: boolean; includeBindings: boolean }) => {
      if (!cfg) return;
      setShowExportModal(false);
      const visuals = extractVisualsFromState(draftSettings, draftGs);
      try {
        const msg = await invoke<string>("export_preset_ini", {
          cfg: { ...cfg, settings: draftSettings },
          presetName: opts.name,
          visuals,
          includeVisuals: opts.includeVisuals,
          includeRig: opts.includeRig,
          includeBindings: opts.includeBindings,
        });
        notify(msg);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, draftSettings, draftGs, notify]
  );

  const handleLaunch = async () => {
    if (!cfg) return;
    let launchCfg: JinxConfig | null = cfg;
    if (dirtyDiff.total > 0) {
      launchCfg = (await applyStagedChanges("fork-or-rig")) ?? null;
      if (!launchCfg) return;
    }
    setBusy("launch");
    try {
      const msg = await invoke<string>("launch_game", { cfg: launchCfg });
      notify(msg, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const handleLaunchSafeMode = async () => {
    if (!cfg) return;
    setBusy("launch");
    try {
      const msg = await invoke<string>("launch_game_safe_mode", { cfg });
      notify(msg, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const handleFocusGame = async () => {
    try {
      notify(await invoke<string>("focus_game_window"), "ok");
    } catch (e) {
      notify(String(e), "err");
    }
  };

  const handleStopGame = async () => {
    setBusy("stop");
    try {
      notify(await invoke<string>("stop_game_process"), "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const handleAutoTuneGpu = async () => {
    if (!cfg) return;
    try {
      const rec = await invoke<GpuRecommendation>("recommend_gpu_settings");
      const nextSettings: RuntimeSettings = {
        ...draftSettings,
        ...(rec.settingsPatch as Partial<RuntimeSettings>),
      };
      const nextCfg: JinxConfig = {
        ...cfg,
        activeProfile: rec.profileId,
        customBaseProfile: null,
        settings: nextSettings,
      };
      setCfg(nextCfg);
      setDraftSettings(nextSettings);
      await invoke("save_config", { cfg: nextCfg });
      notify(`Auto-tuned for ${rec.gpuName} (${rec.tierLabel})`);
    } catch (e) {
      notify(String(e), "err");
    }
  };

  const handlePickFolder = async (which: "gameDir" | "runtimeDir") => {
    const title =
      which === "gameDir"
        ? "Select Game Folder (containing game_scarlett_master.exe)"
        : "Select Runtime Folder (containing bin\\jinx.exe or bin\\larp.exe)";
    const picked = await invoke<string | null>("pick_folder", { title });
    if (picked) {
      await updateCfg((p) => ({ ...p, [which]: picked }), true);
      notify(`Updated ${which === "gameDir" ? "Game" : "Runtime"} Directory`);
    }
  };

  const handlePickHero = async () => {
    const picked = await invoke<string | null>("pick_hero_image");
    if (picked) {
      await updateCfg((p) => ({ ...p, heroImagePath: picked }), true);
      notify("Hero wallpaper updated");
    }
  };

  const runTool = async (label: string, fn: () => Promise<string>, refresh = false) => {
    if (!cfg) return;
    setBusy(label);
    try {
      const out = await fn();
      setConsoleOut(out || `${label} completed.`);
      notify(`${label} finished`);
      if (refresh) refreshData(cfg);
    } catch (e) {
      setConsoleOut(String(e));
      notify(String(e), "err");
    } finally {
      setBusy(null);
    }
  };

  const handleDownloadComponent = async (id: string, name: string) => {
    if (!cfg) return;
    setDownloadingId(id);
    try {
      notify((await invoke<string>("download_component", { cfg, id })) || `Installed ${name}`);
      refreshData(cfg);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setDownloadingId(null);
    }
  };

  const handleInstallRecommended = async () => {
    if (!cfg) return;
    setDownloadingId("recommended");
    try {
      notify(await invoke<string>("install_recommended_components", { cfg }));
      refreshData(cfg);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setDownloadingId(null);
      setRtProgress(null);
    }
  };

  useEffect(() => {
    if (!cfg) return;
    invoke<VramEstimate>("estimate_vram_fit", {
      cfg: { ...cfg, settings: draftSettings },
      gameSettings: draftGs,
    })
      .then(setVramFit)
      .catch(() => {});
  }, [cfg, draftSettings, draftGs]);

  useEffect(() => {
    if (!cfg || cfg.settings.engineMode !== "native") return;
    invoke<NativeStatus>("get_native_status", { runtimeDir: cfg.runtimeDir, gameDir: cfg.gameDir })
      .then(setNativeStatus)
      .catch(() => {});
  }, [cfg?.settings.engineMode, cfg?.runtimeDir, cfg?.gameDir]);

  useEffect(() => {
    let unsubUpd: (() => void) | undefined;
    let unsubRt: (() => void) | undefined;
    let unsubNative: (() => void) | undefined;
    listen<UpdateProgress>("update-progress", (ev) => setUpdateProgress(ev.payload))
      .then((fn) => {
        unsubUpd = fn;
      })
      .catch(() => {});
    listen<RuntimeProgress>("runtime-progress", (ev) => {
      setRtProgress(ev.payload.stage === "done" ? null : ev.payload);
    })
      .then((fn) => {
        unsubRt = fn;
      })
      .catch(() => {});
    listen<NativeProgressEvent>("jinx-native-progress", (ev) => {
      setNativeProgress(ev.payload.step === "done" ? null : ev.payload);
    })
      .then((fn) => {
        unsubNative = fn;
      })
      .catch(() => {});
    return () => {
      unsubUpd?.();
      unsubRt?.();
      unsubNative?.();
    };
  }, []);

  const handlePrepareNative = useCallback(async () => {
    const c = cfgRef.current;
    if (!c) return;
    setPreparingNative(true);
    setNativeProgress({ step: "sidecars", done: 0, total: 1, message: "Starting native pack build..." });
    try {
      const updated = await invoke<NativeStatus>("prepare_native_runtime", {
        runtimeDir: c.runtimeDir,
        gameDir: c.gameDir,
        buildRaw: true,
      });
      setNativeStatus(updated);
      notify(
        updated.readyToPlay
          ? `Native pack ready (render.pack ${updated.packSizeMb.toFixed(0)} MB)`
          : "Native build finished, check missing items."
      );
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setPreparingNative(false);
      setNativeProgress(null);
    }
  }, [notify]);

  const handleCheckUpdates = useCallback(async () => {
    const c = cfgRef.current;
    if (!c) return;
    setCheckingUpdates(true);
    try {
      const [info, list] = await Promise.all([
        invoke<UpdateInfo>("check_for_update", { cfg: c }),
        invoke<UpdateInfo[]>("list_releases", { cfg: c }).catch(() => []),
      ]);
      setLatestUpdate(info);
      setReleaseHistory(list);
      notify(
        info.updateAvailable
          ? `Update ${info.latestVersion} available (${info.source})`
          : `Up to date (${info.currentVersion} · ${info.source})`
      );
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setCheckingUpdates(false);
    }
  }, [notify]);

  const handleInstallUpdate = useCallback(
    async (rel: UpdateInfo) => {
      const c = cfgRef.current;
      if (!c || !rel.assetUrl || !rel.assetName) return;
      setInstallingTag(rel.latestVersion);
      setUpdateProgress({
        stage: "starting",
        message: `Preparing ${rel.latestVersion}...`,
        bytes: 0,
        total: rel.assetSize,
      });
      try {
        notify(
          await invoke<string>("install_update", {
            cfg: c,
            tag: rel.latestVersion,
            assetUrl: rel.assetUrl,
            assetName: rel.assetName,
            checksumsUrl: rel.checksumsUrl,
          })
        );
        refreshData(c);
      } catch (e) {
        notify(String(e), "err");
      } finally {
        setInstallingTag(null);
      }
    },
    [notify, refreshData]
  );

  const handleApplyTrim = useCallback(
    (act: TrimAction) => {
      setTrimUndoSettings(draftSettings);
      if (act.key === "frameWarp") {
        setDraftSettings((prev) => ({ ...prev, frameWarp: act.value === "true" }));
      } else {
        setDraftSettings((prev) => ({ ...prev, [act.key]: act.value }));
      }
      notify(`Applied: ${act.label}`);
    },
    [draftSettings, notify]
  );

  const handleCopyDiagnostics = useCallback(async () => {
    const c = cfgRef.current;
    if (!c) return;
    setCopyingDiag(true);
    try {
      const report = await invoke<string>("build_redacted_diagnostics", { cfg: c });
      await navigator.clipboard.writeText(report);
      notify("Copied redacted diagnostics report to clipboard");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setCopyingDiag(false);
    }
  }, [notify]);

  const handleImportLocalDlls = async () => {
    if (!cfg) return;
    setDownloadingId("import");
    try {
      notify(await invoke<string>("import_components_from_dir", { cfg }));
      refreshData(cfg);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setDownloadingId(null);
    }
  };

  const win = getCurrentWindow();
  const activePresetObj = cfg ? findPresetById(cfg, cfg.activeProfile) : undefined;
  const customBaseObj =
    cfg && cfg.activeProfile === "custom" && cfg.customBaseProfile
      ? findPresetById(cfg, cfg.customBaseProfile)
      : undefined;

  const activeTitle = cfg?.activeProfile === "custom" ? "Custom" : activePresetObj?.name ?? "Series X";
  const activeTag =
    cfg?.activeProfile === "custom"
      ? customBaseObj
        ? `FORKED · ${customBaseObj.name.toUpperCase()}`
        : "CUSTOM"
      : activePresetObj?.tag ?? "SERIES-X";
  const activeSummary =
    cfg?.activeProfile === "custom"
      ? customBaseObj
        ? `Custom visual tweaks forked from ${customBaseObj.name}. Save as a preset anytime in Configure.`
        : "Custom visual & console configuration."
      : activePresetObj?.summary ?? "";

  const ready =
    cfg?.settings.engineMode === "native"
      ? Boolean(status?.gameReady && nativeStatus?.readyToPlay)
      : Boolean(status?.gameReady && status?.runtimeReady);
  const missingRequiredDlls = components.filter((c) => c.required && !c.verified);
  const pendingRecommendedDlls = components.filter((c) => c.recommended && !c.verified);
  const mfgDllInstalled = components.find((c) => c.id === "mfg_unlocker")?.installed ?? true;
  const latewarpDllInstalled = components.find((c) => c.id === "dlss_latewarp")?.installed ?? false;

  const patchDraftSettings = useCallback((patch: Partial<RuntimeSettings>) => {
    setDraftSettings((prev) => ({ ...prev, ...patch }));
  }, []);

  const patchDraftGs = useCallback((patch: Partial<GameSettingsIni>) => {
    setDraftGs((prev) => ({ ...prev, ...patch }));
  }, []);

  const settingConflicts = useMemo(() => computeSettingConflicts(draftSettings), [draftSettings]);

  const navigate = useCallback((targetTab: TabId, sub?: string) => {
    setTab(targetTab);
    if (targetTab === "telemetry" && sub) setTelView(sub as TelemetryView);
    if (targetTab === "library" && sub) setLibSec(sub as "saves" | "mods" | "screenshots");
    if (targetTab === "settings" && sub) setSetSec(sub as "health" | "dlls" | "updates");
    if (targetTab === "configure" && sub) setCfgSec(sub as ConfigSection);
  }, []);

  const commandItems = useMemo<CommandItem[]>(() => {
    const list: CommandItem[] = [];
    if (session.running) {
      list.push(
        {
          id: "focus-game",
          label: "Focus Running Game Window",
          subtitle: `PID ${session.pid} · ${formatDuration(sessionElapsedSec)}`,
          category: "Action",
          keywords: "play game window bring front",
          run: () => handleFocusGame(),
        },
        {
          id: "stop-game",
          label: "Stop Running Game Process",
          subtitle: "Sends clean WM_CLOSE before terminating",
          category: "Action",
          keywords: "kill close quit exit",
          run: () => handleStopGame(),
        }
      );
    } else if (ready) {
      list.push(
        {
          id: "launch-game",
          label: dirtyDiff.total > 0 ? "Apply Changes & Launch Jinx" : "Launch Jinx",
          subtitle: `${activeTitle} · ${cfg?.settings.consoleTarget.toUpperCase()}`,
          category: "Action",
          keywords: "play start run",
          run: () => handleLaunch(),
        },
        {
          id: "launch-safe-mode",
          label: "Launch in Safe Mode (Single-Boot)",
          subtitle: "Disables RT Ultra / FG / VISE, trims VRAM by 512 MB, enables DRED",
          category: "Action",
          keywords: "crash troubleshoot recovery",
          run: () => handleLaunchSafeMode(),
        }
      );
    }
    list.push(
      {
        id: "preview-launch-plan",
        label: "Preview Effective Launch Plan (CLI & LARP_* Env)",
        subtitle: "Inspect exact command line, env layers, and settings.ini sync",
        category: "Action",
        keywords: "cli env preview powershell flags",
        run: () => setLaunchPreviewOpen(true),
      },
      {
        id: "recommend-gpu",
        label: "Recommend Settings for My GPU (Auto-Tune)",
        subtitle: status?.gpuName || "Detect via DXGI and calibrate tier",
        category: "Action",
        keywords: "optimize vram preset hardware dxgi",
        run: () => handleAutoTuneGpu(),
      }
    );
    for (const p of allPresets) {
      list.push({
        id: `preset-${p.id}`,
        label: `Switch Preset: ${p.name}`,
        subtitle: `${p.vram} · ${p.visuals.consoleTarget.toUpperCase()}`,
        category: "Preset",
        keywords: `${p.tag} ${p.summary}`,
        run: () => activatePreset(p.id),
      });
    }
    const secLinks: [ConfigSection, string, string][] = [
      ["visuals", "Console & RT Settings", "series x s rt ultra probes view distance lod"],
      ["ingame", "In-Game Quality (settings.ini)", "shadows reflections gi texture detail motion blur taa"],
      ["display", "Display, Window & HDR", "resolution monitor borderless vsync hdr paper white nits"],
      ["upscaling", "Upscaling, DLSS & Frame Generation", "dlss fsr xess fg mip bias rr blend movie gate pause idle reflex"],
      ["world", "World, Camera & Fixes", "aniso hair water weather rain dof vignette hud scale exposure gamma language"],
      ["startup", "Startup, Movies & DLC", "skip intro bink vise overlay dlc keep awake first person fov"],
      ["input", "Input, DualSense & Audio", "mouse gamepad triggers haptics prompts stereo reverb"],
      ["keybinds", "Keybinds & Controls", "bindings rdr2 sensitivity rebind"],
      ["memory", "Performance, VRAM Budgets & Env", "ui half stream card budget awake dstorage tight copies extra env"],
    ];
    for (const [sec, title, kw] of secLinks) {
      list.push({
        id: `cfg-${sec}`,
        label: title,
        subtitle: "Configure",
        category: "Setting",
        keywords: kw,
        run: () => navigate("configure", sec),
      });
    }
    list.push(
      {
        id: "nav-telemetry-charts",
        label: "Open Telemetry Analyzer & Draw Buckets",
        category: "Navigate",
        keywords: "fps frametime p95 gpu busy prep graph play.log",
        run: () => navigate("telemetry", "charts"),
      },
      {
        id: "nav-telemetry-compare",
        label: "Compare Play Logs (A/B Session Diff)",
        category: "Navigate",
        keywords: "compare diff play-1.log markdown buckets",
        run: () => navigate("telemetry", "compare"),
      },
      {
        id: "nav-telemetry-bench",
        label: "Open F12 Benchmark Comparator",
        category: "Navigate",
        keywords: "compare benchmark csv json lows hitches",
        run: () => navigate("telemetry", "bench"),
      },
      {
        id: "nav-saves",
        label: "Open Saves & Smart Save Finder",
        category: "Navigate",
        keywords: "backup import restore",
        run: () => navigate("library", "saves"),
      },
      {
        id: "nav-settings-health",
        label: "Open System Health, Cache Inspector & DLLs",
        category: "Navigate",
        keywords: "defender pagefile nvidia heap viccert cache dlls updates",
        run: () => navigate("settings", "health"),
      }
    );
    if (cfg) {
      for (const [kind, label] of [
        ["logs", "Open Logs Folder"],
        ["runtime", "Open Runtime Folder"],
        ["game", "Open Game Folder"],
        ["screenshots", "Open Screenshots Folder"],
      ] as const) {
        list.push({
          id: `folder-${kind}`,
          label,
          category: "Action",
          keywords: "explorer directory path",
          run: () => {
            invoke("open_folder", { cfg, kind }).catch(() => {});
          },
        });
      }
    }
    return list;
  }, [session, sessionElapsedSec, ready, dirtyDiff.total, activeTitle, cfg, status, allPresets, activatePreset, navigate]);

  const effectiveDraftCfg = useMemo(
    () => (cfg ? { ...cfg, settings: draftSettings } : null),
    [cfg, draftSettings]
  );

  return (
    <div
      className={`relative h-screen w-screen overflow-hidden bg-[var(--bg-void)] text-[#F4F4F6] flex flex-col ${
        isMaximized ? "border-0" : "border border-white/[0.09]"
      }`}
    >
      {/* Full-bleed Hero Artwork or Jinx Carbon Procedural Backdrop */}
      <div className="pointer-events-none fixed inset-0">
        {heroUrl ? (
          <img
            src={heroUrl}
            alt=""
            className={`w-full h-full object-cover transition-all duration-500 ${
              tab === "play" ? "opacity-50 scale-[1.01]" : "opacity-12 blur-xl scale-105"
            }`}
          />
        ) : (
          <div className="w-full h-full carbon-mesh-bg" />
        )}
        <div className="carbon-hero-scrim absolute inset-0" />
      </div>

      <TopBar
        tab={tab}
        setTab={setTab}
        appVersion={appVersion}
        session={session}
        sessionElapsedSec={sessionElapsedSec}
        telemetry={telemetry}
        liveMetrics={liveMetrics}
        dirtyCount={dirtyDiff.total}
        latestUpdate={latestUpdate}
        status={status}
        isMaximized={isMaximized}
        uiTheme={cfg?.uiTheme || "obsidian-ice"}
        onChangeTheme={handleChangeTheme}
        onOpenPalette={() => setPaletteOpen(true)}
        onJumpUpdates={() => navigate("settings", "updates")}
        onMinimize={() => win.minimize()}
        onToggleMaximize={() => win.toggleMaximize().catch(() => {})}
        onClose={() => win.close()}
      />

      <main className="relative z-10 flex-1 overflow-hidden">
        {!cfg ? (
          <div className="h-full flex items-center justify-center text-[#A1A1AA] text-sm">
            Loading Jinx...
          </div>
        ) : tab === "play" ? (
          <PlayStage
            cfg={cfg}
            status={status}
            ready={ready}
            heroUrl={heroUrl}
            session={session}
            sessionElapsedSec={sessionElapsedSec}
            liveMetrics={liveMetrics}
            telemetry={telemetry}
            activeSave={activeSave}
            hasBetterExternalSave={Boolean(saveScan?.hasBetterExternal)}
            recommendedExternalSave={recommendedExternalSave}
            quickImportingSave={quickImportingSave}
            missingRequiredDlls={missingRequiredDlls}
            mods={mods}
            viseItems={viseItems}
            vramFit={vramFit}
            canUndoTrim={trimUndoSettings !== null}
            dirtyTotal={dirtyDiff.total}
            busy={busy}
            activeTitle={activeTitle}
            activeTag={activeTag}
            activeSummary={activeSummary}
            allPresets={allPresets}
            customBaseObj={customBaseObj}
            dragPresetId={dragPresetId}
            dragOverId={dragOverId}
            renamingId={renamingId}
            renameText={renameText}
            setDragPresetId={setDragPresetId}
            setDragOverId={setDragOverId}
            setRenamingId={setRenamingId}
            setRenameText={setRenameText}
            onNavigate={navigate}
            onLaunch={handleLaunch}
            onLaunchSafeMode={handleLaunchSafeMode}
            onOpenLaunchPreview={() => setLaunchPreviewOpen(true)}
            onFocusGame={handleFocusGame}
            onStopGame={handleStopGame}
            onToggleAutoExit={(checked) => updateCfg((p) => ({ ...p, autoExitOnLaunch: checked }))}
            nativeStatus={nativeStatus}
            nativeProgress={nativeProgress}
            preparingNative={preparingNative}
            onSetEngineMode={(mode) => {
              updateCfg((p) => ({ ...p, settings: { ...p.settings, engineMode: mode } }));
              if (mode === "native") {
                invoke<NativeStatus>("get_native_status", {
                  runtimeDir: cfg.runtimeDir,
                  gameDir: cfg.gameDir,
                })
                  .then(setNativeStatus)
                  .catch(() => {});
              }
            }}
            onToggleNativeNoMods={(checked) =>
              updateCfg((p) => ({ ...p, settings: { ...p.settings, nativeNoMods: checked } }))
            }
            onPrepareNative={handlePrepareNative}
            onPickHero={handlePickHero}
            onQuickImportBestSave={handleQuickImportBestSave}
            onApplyTrim={handleApplyTrim}
            onUndoTrim={() => {
              if (trimUndoSettings) {
                setDraftSettings(trimUndoSettings);
                setTrimUndoSettings(null);
                notify("Restored settings before VRAM trim");
              }
            }}
            onAutoTuneGpu={handleAutoTuneGpu}
            onStartImportIni={handleStartImportIni}
            onActivatePreset={activatePreset}
            onReorderPresets={reorderPresets}
            onCommitRenamePreset={commitRenamePreset}
            onRestoreBuiltinFactory={restoreBuiltinFactory}
            onDeleteUserPreset={deleteUserPreset}
          />
        ) : tab === "configure" ? (
          <ConfigureStage
            cfg={cfg}
            cfgSec={cfgSec}
            setCfgSec={setCfgSec}
            cfgSearch={cfgSearch}
            setCfgSearch={setCfgSearch}
            modifiedOnly={modifiedOnly}
            setModifiedOnly={setModifiedOnly}
            activeTitle={activeTitle}
            activePresetObj={activePresetObj}
            draftSettings={draftSettings}
            baseSettings={baseSettings}
            draftGs={draftGs}
            baseGs={baseGs}
            monitors={monitors}
            modCounts={modCounts}
            dirtyDiff={dirtyDiff}
            settingConflicts={settingConflicts}
            mfgDllInstalled={mfgDllInstalled}
            latewarpDllInstalled={latewarpDllInstalled}
            downloadingId={downloadingId}
            envKey={envKey}
            envVal={envVal}
            setEnvKey={setEnvKey}
            setEnvVal={setEnvVal}
            showSaveAs={showSaveAs}
            setShowSaveAs={setShowSaveAs}
            saveAsName={saveAsName}
            setSaveAsName={setSaveAsName}
            patchDraftSettings={patchDraftSettings}
            patchDraftGs={patchDraftGs}
            onSyncFromIni={() => syncFromIni(cfg, false)}
            onStartImportIni={handleStartImportIni}
            onExportIni={() => setShowExportModal(true)}
            onRestoreBuiltinFactory={restoreBuiltinFactory}
            onApplyStaged={applyStagedChanges}
            onDiscardStaged={discardStagedChanges}
            onDownloadComponent={handleDownloadComponent}
            onOpenLaunchPreview={() => setLaunchPreviewOpen(true)}
            notify={notify}
          />
        ) : tab === "telemetry" ? (
          <TelemetryStage
            cfg={cfg}
            status={status}
            session={session}
            telemetry={telemetry}
            liveMetrics={liveMetrics}
            benchmarks={benchmarks}
            telView={telView}
            setTelView={setTelView}
            crashDiag={crashDiag}
            latestCrashBundle={latestCrashBundle}
            copyingDiag={copyingDiag}
            consoleOut={consoleOut}
            setConsoleOut={setConsoleOut}
            busy={busy}
            runTool={runTool}
            onCopyDiagnostics={handleCopyDiagnostics}
            onOpenCrashModal={setActiveCrashBundle}
            onRefreshAll={() => refreshData(cfg)}
            onRefreshBenchmarks={() => {
              invoke<BenchmarkRun[]>("list_benchmark_runs", { cfg }).then(setBenchmarks).catch(() => {});
            }}
            onDeleteBenchmark={async (id) => {
              try {
                const next = await invoke<BenchmarkRun[]>("delete_benchmark_run", { cfg, id });
                setBenchmarks(next);
                notify("Deleted benchmark run");
              } catch (e) {
                notify(String(e), "err");
              }
            }}
            onRefreshCrash={() => {
              invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg }).then(setCrashDiag);
              invoke<CrashBundleInfo | null>("get_latest_crash_bundle", { cfg }).then(setLatestCrashBundle);
            }}
          />
        ) : tab === "library" ? (
          <LibraryStage
            cfg={cfg}
            libSec={libSec}
            setLibSec={setLibSec}
            saveScan={saveScan}
            scanningSaves={scanningSaves}
            backups={backups}
            mods={mods}
            setMods={setMods}
            viseItems={viseItems}
            setViseItems={setViseItems}
            onRescanSaves={(silent) => rescanSaves(silent ?? false)}
            onImportComplete={(res) => {
              setSaveScan(res.scan);
              setActiveSave(res.scan.active);
              setBackups(res.backups);
            }}
            onBackupsChange={setBackups}
            notify={notify}
          />
        ) : (
          <SettingsStage
            cfg={cfg}
            status={status}
            setSec={setSec}
            setSetSec={setSetSec}
            components={components}
            setComponents={setComponents}
            missingRequiredDlls={missingRequiredDlls}
            pendingRecommendedDlls={pendingRecommendedDlls}
            downloadingId={downloadingId}
            rtProgress={rtProgress}
            latestUpdate={latestUpdate}
            releaseHistory={releaseHistory}
            checkingUpdates={checkingUpdates}
            installingTag={installingTag}
            updateProgress={updateProgress}
            heroUrl={heroUrl}
            onDownloadComponent={handleDownloadComponent}
            onInstallRecommended={handleInstallRecommended}
            onImportLocalDlls={handleImportLocalDlls}
            onCheckUpdates={handleCheckUpdates}
            onInstallUpdate={handleInstallUpdate}
            onPickFolder={handlePickFolder}
            onResetHero={() => updateCfg((p) => ({ ...p, heroImagePath: "" }), true)}
            notify={notify}
          />
        )}
      </main>

      {effectiveDraftCfg && (
        <LaunchPreviewModal
          open={launchPreviewOpen}
          cfg={effectiveDraftCfg}
          onClose={() => setLaunchPreviewOpen(false)}
          notify={notify}
        />
      )}

      {parsedImport && (
        <PresetImportModal
          parsed={parsedImport}
          onClose={() => setParsedImport(null)}
          onConfirm={handleConfirmImportIni}
        />
      )}

      {showExportModal && (
        <PresetExportModal
          defaultName={activeTitle === "Custom" ? "Jinx Custom Preset" : activeTitle}
          onClose={() => setShowExportModal(false)}
          onConfirm={handleConfirmExportIni}
        />
      )}

      <CommandPalette open={paletteOpen} items={commandItems} onClose={() => setPaletteOpen(false)} />

      <CrashReporterModal
        bundle={activeCrashBundle}
        onClose={() => setActiveCrashBundle(null)}
        onSafeModeRelaunch={handleLaunchSafeMode}
        onOpenFolder={(path) => {
          invoke("open_crash_folder", { path }).catch((e) => notify(String(e), "err"));
        }}
        onExportZip={async (bundleDir, includeMinidump) => {
          if (!cfg) return null;
          try {
            const zipPath = await invoke<string>("export_crash_bundle_zip", {
              cfg,
              bundleDir,
              includeMinidump,
            });
            notify("Exported crash bundle zip", "ok");
            return zipPath;
          } catch (e) {
            notify(String(e), "err");
            return null;
          }
        }}
      />

      {toasts.length > 0 && (
        <div className="fixed top-16 right-5 z-50 flex flex-col items-end gap-2 pointer-events-none max-w-sm">
          {toasts.map((t) => (
            <div
              key={t.id}
              className={`pointer-events-auto flex items-center gap-2.5 px-3.5 py-2 rounded-xl text-[12px] font-medium backdrop-blur-xl border shadow-xl ${
                t.kind === "err"
                  ? "bg-rose-950/92 border-rose-400/40 text-rose-200"
                  : "bg-[#15151A]/94 border-[var(--accent-border)] text-[#F4F4F6]"
              }`}
            >
              <span className="leading-snug">{t.text}</span>
              <button
                type="button"
                onClick={() => setToasts((prev) => prev.filter((x) => x.id !== t.id))}
                className="p-0.5 rounded opacity-65 hover:opacity-100 cursor-pointer shrink-0"
              >
                <X className="w-3.5 h-3.5" />
              </button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
