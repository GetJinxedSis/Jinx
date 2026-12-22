import { useEffect, useState, useCallback, useMemo, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Play,
  Minus,
  X,
  Image as ImageIcon,
  ShieldCheck,
  AlertTriangle,
  Wrench,
  FileArchive,
  Trash2,
  FolderOpen,
  RefreshCw,
  Gamepad2,
  Monitor,
  Sun,
  Cpu,
  CheckCircle2,
  ArrowUpRight,
  Download,
  Sparkles,
  SlidersHorizontal,
  Keyboard,
  RotateCcw,
  Upload,
  Search,
  Filter,
  FileUp,
  FileDown,
  Zap,
  Save,
  GitFork,
  Plus,
  GripVertical,
  Pencil,
  Check,
  Camera,
  Package,
  HardDrive,
  Activity,
  Terminal,
  CloudDownload,
  Laptop,
} from "lucide-react";
import {
  ControlsConfig,
  GameSettingsIni,
  JinxConfig,
  ModEntry,
  MonitorInfo,
  ParsedIniPreset,
  RuntimeComponent,
  RuntimeSettings,
  ActiveSaveSummary,
  SaveBackup,
  SaveImportResult,
  SaveScanResult,
  SyncFromIniResult,
  SystemStatus,
  TelemetrySample,
  TelemetrySummary,
  TrimAction,
  UpdateInfo,
  UpdateProgress,
  RuntimeProgress,
  UserPreset,
  VramEstimate,
  CrashDiagnosis,
  ViseItem,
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
import { GameSettingsPanel } from "./components/GameSettingsPanel";
import { ControlsPanel } from "./components/ControlsPanel";
import { SystemHealthCard } from "./components/SystemHealthCard";
import { ScreenshotsPanel } from "./components/ScreenshotsPanel";
import { SavesPanel } from "./components/SavesPanel";
import { DisplaySyncPanel, UpscalingPanel } from "./components/DisplayPanel";
import {
  ConsoleRtPanel,
  InputAudioPanel,
  PerfEnvPanel,
  StartupPanel,
} from "./components/ConfigurePanels";
import { PresetImportModal } from "./components/PresetImportModal";
import { PresetExportModal } from "./components/PresetExportModal";
import { VramFitBar } from "./components/VramFitBar";
import { CrashCard } from "./components/CrashCard";
import { CrashReporterModal, type CrashBundleInfo } from "./components/CrashReporterModal";
import { UpdatesPanel } from "./components/UpdatesPanel";

type TabId = "play" | "configure" | "telemetry" | "library" | "settings";
type ConfigSection =
  | "visuals"
  | "ingame"
  | "display"
  | "upscaling"
  | "startup"
  | "input"
  | "keybinds"
  | "memory";

function SparklineChart({
  title,
  unit,
  samples,
  accessor,
  color,
  higherIsBetter,
}: {
  title: string;
  unit: string;
  samples: TelemetrySample[];
  accessor: (s: TelemetrySample) => number | null;
  color: string;
  higherIsBetter?: boolean;
}) {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const points = useMemo(() => {
    return samples
      .map((s, i) => ({ i, v: accessor(s) }))
      .filter((p): p is { i: number; v: number } => p.v !== null && Number.isFinite(p.v));
  }, [samples, accessor]);

  if (points.length < 2) {
    return (
      <div className="noir-panel rounded-2xl p-5 flex flex-col justify-between h-[185px]">
        <div className="text-[11.5px] uppercase tracking-[0.14em] text-[#A39A8E]">{title}</div>
        <div className="text-[12.5px] text-[#787066] text-center my-auto">
          Run Jinx to populate live {title.toLowerCase()} samples from play.log.
        </div>
      </div>
    );
  }

  const values = points.map((p) => p.v);
  const min = Math.min(...values);
  const max = Math.max(...values);
  const avg = values.reduce((a, b) => a + b, 0) / values.length;
  const span = Math.max(max - min, 0.5);
  const padMin = Math.max(0, min - span * 0.12);
  const padMax = max + span * 0.12;
  const padSpan = Math.max(padMax - padMin, 0.5);

  const W = 420;
  const H = 96;
  const coords = points.map((p, idx) => {
    const x = (idx / (points.length - 1)) * W;
    const y = H - ((p.v - padMin) / padSpan) * (H - 8) - 4;
    return { x, y, v: p.v };
  });

  const linePath = coords
    .map((c, idx) => `${idx === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`)
    .join(" ");
  const areaPath = `${linePath} L ${W} ${H} L 0 ${H} Z`;
  const active = hoverIdx !== null ? coords[hoverIdx] : coords[coords.length - 1];
  const gradId = `grad-${title.replace(/[^a-z0-9]/gi, "")}`;

  return (
    <div className="noir-panel rounded-2xl p-5 flex flex-col justify-between">
      <div className="flex items-start justify-between">
        <div>
          <div className="text-[11px] uppercase tracking-[0.14em] text-[#A39A8E] font-medium">
            {title}
          </div>
          <div className="text-2xl font-semibold text-[#F5F1EB] font-mono mt-1">
            {active.v.toFixed(1)}
            <span className="text-[12px] text-[#A39A8E] ml-1">{unit}</span>
          </div>
        </div>
        <div className="text-right font-mono text-[11px] text-[#8E8579] space-y-0.5">
          <div>avg {avg.toFixed(1)}</div>
          <div>
            {higherIsBetter ? "peak" : "min"} {(higherIsBetter ? max : min).toFixed(1)} ·{" "}
            {higherIsBetter ? "low" : "max"} {(higherIsBetter ? min : max).toFixed(1)}
          </div>
        </div>
      </div>

      <svg
        viewBox={`0 0 ${W} ${H}`}
        className="w-full h-[96px] mt-3 overflow-visible"
        onMouseLeave={() => setHoverIdx(null)}
        onMouseMove={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const frac = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
          setHoverIdx(Math.round(frac * (coords.length - 1)));
        }}
      >
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.32" />
            <stop offset="100%" stopColor={color} stopOpacity="0.0" />
          </linearGradient>
        </defs>
        <path d={areaPath} fill={`url(#${gradId})`} />
        <path d={linePath} fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" />
        <circle cx={active.x} cy={active.y} r="3.8" fill={color} stroke="#0B0A09" strokeWidth="2" />
      </svg>
    </div>
  );
}

export default function App() {
  const [tab, setTab] = useState<TabId>("play");
  const [cfgSec, setCfgSec] = useState<ConfigSection>("visuals");
  const [telView, setTelView] = useState<"charts" | "log">("charts");
  const [libSec, setLibSec] = useState<"saves" | "mods" | "screenshots">("saves");
  const [setSec, setSetSec] = useState<"health" | "dlls" | "updates" | "paths">("health");
  const [cfg, setCfg] = useState<JinxConfig | null>(null);
  const [draftSettings, setDraftSettings] = useState<RuntimeSettings>(DEFAULT_RUNTIME_SETTINGS);
  const [savedGs, setSavedGs] = useState<GameSettingsIni>(DEFAULT_GAME_SETTINGS);
  const [draftGs, setDraftGs] = useState<GameSettingsIni>(DEFAULT_GAME_SETTINGS);

  const [heroUrl, setHeroUrl] = useState<string | null>(null);
  const [status, setStatus] = useState<SystemStatus | null>(null);
  const [telemetry, setTelemetry] = useState<TelemetrySummary | null>(null);
  const [mods, setMods] = useState<ModEntry[]>([]);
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
  const [viseItems, setViseItems] = useState<ViseItem[]>([]);
  const [toasts, setToasts] = useState<{ id: number; text: string; kind: "ok" | "err" }[]>([]);
  const toastIdRef = useRef(1);
  const [consoleOut, setConsoleOut] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [envKey, setEnvKey] = useState("");
  const [envVal, setEnvVal] = useState("");
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [cfgSearch, setCfgSearch] = useState("");
  const [modifiedOnly, setModifiedOnly] = useState(false);

  // Preset Save-As & Import Modal state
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

  // Two-way sync from settings.ini (pulls live in-game F10 edits into launcher)
  const syncFromIni = useCallback(
    async (targetCfg: JinxConfig, silent = true) => {
      try {
        const res = await invoke<SyncFromIniResult>("sync_from_settings_ini", { cfg: targetCfg });
        setSavedGs(res.gameSettings);
        setDraftGs(res.gameSettings);

        if (res.found && Object.keys(res.runtimePatch).length > 0) {
          let changed = false;
          const nextSettings: RuntimeSettings = { ...targetCfg.settings };
          for (const [k, v] of Object.entries(res.runtimePatch)) {
            const key = k as keyof RuntimeSettings;
            if (nextSettings[key] !== v) {
              (nextSettings as unknown as Record<string, unknown>)[key] = v;
              changed = true;
            }
          }
          if (changed) {
            const updated: JinxConfig = { ...targetCfg, settings: nextSettings };
            setCfg(updated);
            setDraftSettings(nextSettings);
            await invoke("save_config", { cfg: updated }).catch(() => {});
            if (!silent) {
              notify("Synced latest in-game F10 changes from settings.ini");
            }
            return updated;
          } else if (!silent) {
            notify("Pulled latest settings.ini");
          }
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
          cpuName:
            prev && !prev.cpuName.startsWith("Detecting") ? prev.cpuName : quick.cpuName,
          gpuName:
            prev && !prev.gpuName.startsWith("Detecting") ? prev.gpuName : quick.gpuName,
          runtimeSha256Short:
            prev && prev.runtimeSha256Short !== "…"
              ? prev.runtimeSha256Short
              : quick.runtimeSha256Short,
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

    invoke<RuntimeComponent[]>("get_runtime_components", { cfg: c })
      .then(setComponents)
      .catch(() => {});
    invoke<ModEntry[]>("list_mods", { cfg: c }).then(setMods).catch(() => {});
    invoke<SaveBackup[]>("list_save_backups", { cfg: c })
      .then(setBackups)
      .catch(() => {});
    invoke<ActiveSaveSummary>("get_active_save_summary", { cfg: c })
      .then(setActiveSave)
      .catch(() => {});
    setScanningSaves(true);
    invoke<SaveScanResult>("scan_discovered_saves", { cfg: c })
      .then((res) => {
        setSaveScan(res);
        setActiveSave(res.active);
      })
      .catch(() => {})
      .finally(() => setScanningSaves(false));
    invoke<TelemetrySummary>("get_play_log_summary", { cfg: c })
      .then(setTelemetry)
      .catch(() => {});
    invoke<SystemStatus>("get_status", { cfg: c }).then(setStatus).catch(() => {});
    invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg: c }).then(setCrashDiag).catch(() => {});
    invoke<CrashBundleInfo | null>("get_latest_crash_bundle", { cfg: c }).then(setLatestCrashBundle).catch(() => {});
    invoke<ViseItem[]>("list_vise_items", { cfg: c }).then(setViseItems).catch(() => {});
  }, []);

  const cfgRef = useRef<JinxConfig | null>(null);
  cfgRef.current = cfg;

  useEffect(() => {
    let unlistenRelaunch: (() => void) | null = null;
    let unlistenCrash: (() => void) | null = null;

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
        invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg: current })
          .then(setCrashDiag)
          .catch(() => {});
      }
      notify(`Crash captured (${bundle.exceptionCode}) — bundle ready to export.`, "err");
    }).then((fn) => {
      unlistenCrash = fn;
    });

    return () => {
      if (unlistenRelaunch) unlistenRelaunch();
      if (unlistenCrash) unlistenCrash();
    };
  }, [notify, syncFromIni]);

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
          notify(
            `Found ${res.sources.length} save source${res.sources.length === 1 ? "" : "s"} in ${res.scannedMs} ms`
          );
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
      invoke<UpdateInfo>("check_for_update", { cfg: normalized })
        .then(setLatestUpdate)
        .catch(() => {});
      invoke<UpdateInfo[]>("list_releases", { cfg: normalized })
        .then(setReleaseHistory)
        .catch(() => {});
    });
    invoke<MonitorInfo[]>("list_monitors")
      .then(setMonitors)
      .catch(() => {});
  }, [refreshData, syncFromIni]);

  // Re-sync from settings.ini whenever the launcher window regains focus (if no unsaved edits)
  useEffect(() => {
    const onFocus = () => {
      if (cfgRef.current) {
        invoke<ActiveSaveSummary>("get_active_save_summary", { cfg: cfgRef.current })
          .then(setActiveSave)
          .catch(() => {});
        if (dirtyRef.current === 0) {
          syncFromIni(cfgRef.current, true);
        }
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

  // Switch preset: applies ONLY Visuals & Console Target; preserves ALL PC/Rig preferences!
  const activatePreset = useCallback(
    async (presetId: string) => {
      if (!cfg) return;
      const target = findPresetById(cfg, presetId);
      if (!target) return;

      const { nextSettings, nextGs, resetExtraKeys } = applyVisualsToState(
        cfg.settings,
        savedGs,
        target.visuals
      );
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
        await invoke("save_game_settings", {
          cfg: nextCfg,
          settings: nextGs,
          resetExtraKeys,
        });
        notify(`Switched to "${target.name}" (PC/Display/Upscaler prefs preserved)`);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, savedGs, notify]
  );

  // Apply staged changes: forks into Custom if visual preset keys changed; otherwise saves Rig only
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
            presetOverrides: {
              ...(cfg.presetOverrides ?? {}),
              [current.id]: visuals,
            },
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
          cfg.activeProfile === "custom"
            ? (cfg.customBaseProfile ?? "series-x")
            : cfg.activeProfile;
        nextCfg = {
          ...nextCfg,
          activeProfile: "custom",
          customBaseProfile: baseForCustom,
        };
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
        await invoke("save_game_settings", {
          cfg: nextCfg,
          settings: draftGs,
          resetExtraKeys,
        });
        notify(toastMsg);
      } catch (e) {
        notify(String(e), "err");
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
      const tempCfg: JinxConfig = {
        ...cfg,
        presetOverrides: nextOverrides,
        presetRenames: nextRenames,
      };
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
          await invoke("save_game_settings", {
            cfg: nextCfg,
            settings: nextGs,
            resetExtraKeys,
          });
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
      const remaining = (cfg.userPresets ?? []).filter(
        (p) => p.id !== presetId && p.name !== presetName
      );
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
          await invoke("save_game_settings", {
            cfg: nextCfg,
            settings: nextGs,
            resetExtraKeys,
          });
        }
        if (opts.importBindings && Object.keys(parsedImport.bindings).length > 0) {
          const curCtrl = await invoke<ControlsConfig>("load_controls_ini", { cfg: nextCfg });
          const mergedCtrl: ControlsConfig = {
            ...curCtrl,
            bindings: { ...curCtrl.bindings, ...parsedImport.bindings },
          };
          await invoke("save_controls_ini", { cfg: nextCfg, controls: mergedCtrl });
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
        await updateCfg((p) => ({
          ...p,
          presetRenames: { ...(p.presetRenames ?? {}), [presetId]: clean },
        }));
      } else {
        await updateCfg((p) => ({
          ...p,
          userPresets: (p.userPresets ?? []).map((u) =>
            u.id === presetId || `user:${slugifyPresetId(u.name)}` === presetId
              ? { ...u, name: clean }
              : u
          ),
        }));
      }
      notify(`Renamed preset to "${clean}"`);
    },
    [cfg, updateCfg, notify]
  );

  const handleExportIni = useCallback(() => {
    setShowExportModal(true);
  }, []);

  const handleConfirmExportIni = useCallback(
    async (opts: {
      name: string;
      includeVisuals: boolean;
      includeRig: boolean;
      includeBindings: boolean;
    }) => {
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
    if (dirtyDiff.total > 0) {
      notify("You have unsaved changes in Configure — Apply or Discard them first.", "err");
      setTab("configure");
      return;
    }
    setBusy("launch");
    try {
      const msg = await invoke<string>("launch_game", { cfg });
      notify(msg, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setBusy(null);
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
      const msg = await invoke<string>("download_component", { cfg, id });
      notify(msg || `Installed ${name}`);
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
      const msg = await invoke<string>("install_recommended_components", { cfg });
      notify(msg);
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
    let unsubUpd: (() => void) | undefined;
    let unsubRt: (() => void) | undefined;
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
    return () => {
      unsubUpd?.();
      unsubRt?.();
    };
  }, []);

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
        const msg = await invoke<string>("install_update", {
          cfg: c,
          tag: rel.latestVersion,
          assetUrl: rel.assetUrl,
          assetName: rel.assetName,
          checksumsUrl: rel.checksumsUrl,
        });
        notify(msg);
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
      const msg = await invoke<string>("import_components_from_dir", { cfg });
      notify(msg);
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

  const activeTitle =
    cfg?.activeProfile === "custom"
      ? "Custom"
      : activePresetObj?.name ?? "Series X";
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

  const ready = Boolean(status?.gameReady && status?.runtimeReady);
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

  const PRESET_NAV: [ConfigSection, string, typeof Sun][] = [
    ["visuals", "Console & RT", Sun],
    ["ingame", "In-Game Quality", SlidersHorizontal],
  ];
  const RIG_NAV: [ConfigSection, string, typeof Monitor][] = [
    ["display", "Display & HDR", Monitor],
    ["upscaling", "Upscaling & FG", Zap],
    ["startup", "Startup & DLC", Sparkles],
    ["input", "Input & Audio", Gamepad2],
    ["keybinds", "Keybinds", Keyboard],
    ["memory", "Perf & Env", ShieldCheck],
  ];

  return (
    <div className="relative h-screen w-screen overflow-hidden bg-[#0B0A09] text-[#F5F1EB] flex flex-col border border-[#F5E8D0]/10">
      {/* Full-bleed Hero Artwork or Warm Noir Architectural Backdrop */}
      <div className="pointer-events-none fixed inset-0">
        {heroUrl ? (
          <img
            src={heroUrl}
            alt=""
            className={`w-full h-full object-cover transition-all duration-500 ${
              tab === "play" ? "opacity-55 scale-[1.01]" : "opacity-15 blur-xl scale-105"
            }`}
          />
        ) : (
          <div className="w-full h-full subtle-grain bg-[radial-gradient(ellipse_70%_55%_at_75%_18%,rgba(228,184,106,0.16),transparent_60%),radial-gradient(ellipse_55%_45%_at_18%_82%,rgba(162,102,42,0.11),transparent_65%)]" />
        )}
        <div className="noir-hero-scrim absolute inset-0" />
      </div>

      {/* Minimal Floating Top Navigation Bar */}
      <header
        data-tauri-drag-region
        className="noir-topbar relative z-30 h-14 px-6 flex items-center justify-between border-b border-[#F5E8D0]/[0.08] shrink-0"
      >
        <div data-tauri-drag-region className="flex items-center gap-3">
          <div className="w-2.5 h-2.5 rounded-full bg-gradient-to-br from-[#F3D59B] to-[#B9822E] shadow-[0_0_12px_rgba(228,184,106,0.65)]" />
          <span className="text-[14px] font-semibold tracking-[0.26em] text-[#F5F1EB]">JINX</span>
          <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-[#F5E8D0]/[0.06] border border-[#F5E8D0]/10 text-[#A39A8E]">
            v0.4.0
          </span>
        </div>

        <nav className="flex items-center gap-1">
          {(
            [
              ["play", "Play"],
              ["configure", "Configure"],
              ["telemetry", "Telemetry"],
              ["library", "Library"],
              ["settings", "Settings"],
            ] as [TabId, string][]
          ).map(([id, label]) => {
            const active = tab === id;
            return (
              <button
                key={id}
                onClick={() => setTab(id)}
                className={`relative px-4 py-2 text-[13px] font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
                  active ? "text-[#F5F1EB]" : "text-[#9C9387] hover:text-[#E7DFD3]"
                }`}
              >
                <span>{label}</span>
                {id === "configure" && dirtyDiff.total > 0 && (
                  <span
                    title={`${dirtyDiff.total} unsaved change${dirtyDiff.total > 1 ? "s" : ""}`}
                    className="px-1.5 py-0.2 rounded-full text-[10px] font-mono bg-[#E4B86A] text-[#0B0A09] font-semibold"
                  >
                    {dirtyDiff.total}
                  </span>
                )}
                {active && (
                  <span className="absolute left-3 right-3 -bottom-[11px] h-[2px] bg-gradient-to-r from-transparent via-[#E4B86A] to-transparent" />
                )}
              </button>
            );
          })}
        </nav>

        <div className="flex items-center gap-2">
          {latestUpdate?.updateAvailable && (
            <button
              type="button"
              onClick={() => {
                setTab("settings");
                setSetSec("updates");
              }}
              className="px-2.5 py-1 rounded-full text-[11px] font-mono bg-[#E4B86A]/20 hover:bg-[#E4B86A]/30 border border-[#E4B86A]/50 text-[#F3D59B] flex items-center gap-1 cursor-pointer"
            >
              <CloudDownload className="w-3 h-3" /> {latestUpdate.latestVersion} Ready
            </button>
          )}
          {status && (
            <div className="hidden md:flex items-center gap-2 text-[11px] text-[#A39A8E] px-3 py-1 rounded-full bg-[#F5E8D0]/[0.04] border border-[#F5E8D0]/[0.08]">
              <Cpu className="w-3.5 h-3.5 text-[#E4B86A]" />
              <span className="truncate max-w-[210px]">{status.gpuName}</span>
            </div>
          )}
          <button
            onClick={() => win.minimize()}
            className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A39A8E] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/10 transition-colors cursor-pointer"
          >
            <Minus className="w-4 h-4" />
          </button>
          <button
            onClick={() => win.close()}
            className="w-8 h-8 rounded-lg flex items-center justify-center text-[#A39A8E] hover:text-white hover:bg-rose-600/80 transition-colors cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>
      </header>

      {/* Main Content Stage */}
      <main className="relative z-10 flex-1 overflow-hidden">
        {!cfg ? (
          <div className="h-full flex items-center justify-center text-[#A39A8E] text-sm">
            Loading Jinx...
          </div>
        ) : tab === "play" ? (
          /* ART-FORWARD CINEMATIC HERO HUB */
          <div className="h-full flex flex-col justify-between px-9 py-7">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <span
                  className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium border backdrop-blur-md ${
                    ready
                      ? "bg-emerald-500/10 border-emerald-400/25 text-emerald-300"
                      : "bg-amber-500/10 border-amber-400/30 text-amber-300"
                  }`}
                >
                  {ready ? (
                    <CheckCircle2 className="w-3.5 h-3.5" />
                  ) : (
                    <AlertTriangle className="w-3.5 h-3.5" />
                  )}
                  {ready ? `${status?.runtimeExeName} · Ready` : "Configure paths in Settings"}
                </span>
                {missingRequiredDlls.length > 0 && (
                  <button
                    onClick={() => setTab("settings")}
                    className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium bg-amber-500/15 border border-amber-400/35 text-amber-200 hover:bg-amber-500/25 backdrop-blur-md transition-colors cursor-pointer"
                  >
                    <Download className="w-3.5 h-3.5" />
                    Install {missingRequiredDlls.length} Required DLL
                    {missingRequiredDlls.length > 1 ? "s" : ""}
                  </button>
                )}
                {telemetry?.fpsEstimate && (
                  <button
                    onClick={() => setTab("telemetry")}
                    className="inline-flex items-center gap-2 px-3 py-1 rounded-full text-[11.5px] font-mono bg-[#14120F]/75 border border-[#E4B86A]/25 text-[#E4B86A] hover:border-[#E4B86A]/55 backdrop-blur-md transition-colors cursor-pointer"
                  >
                    <span>Last: {telemetry.fpsEstimate.toFixed(1)} FPS</span>
                    <span className="text-[#A39A8E]">·</span>
                    <span>{telemetry.gapMs?.toFixed(1)} ms</span>
                    <ArrowUpRight className="w-3 h-3" />
                  </button>
                )}
                {activeSave?.hasSaves ? (
                  <button
                    onClick={() => {
                      setTab("library");
                      setLibSec("saves");
                    }}
                    title={`Active Save · ${activeSave.bestMission} (${activeSave.maxCompletionPct}%) · ${activeSave.slotCount} slots · ${activeSave.latestFormatted}`}
                    className="inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] bg-[#14120F]/75 border border-[#F5E8D0]/15 hover:border-[#E4B86A]/50 text-[#E7DFD3] backdrop-blur-md transition-colors cursor-pointer max-w-[280px]"
                  >
                    <Save className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
                    <span className="truncate">{activeSave.bestMission}</span>
                    <span className="text-[#8E8579]">·</span>
                    <span className="font-mono text-[#E4B86A] shrink-0">
                      {activeSave.maxCompletionPct}%
                    </span>
                    {saveScan?.hasBetterExternal && (
                      <span
                        title="A newer or further-progressed save was found on this PC"
                        className="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0"
                      />
                    )}
                  </button>
                ) : recommendedExternalSave ? (
                  <div className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11.5px] bg-[#241C12]/90 border border-[#E4B86A]/45 text-[#F3D59B] backdrop-blur-md">
                    <Sparkles className="w-3.5 h-3.5 text-[#E4B86A] shrink-0" />
                    <span className="truncate max-w-[200px]">
                      Save found: {recommendedExternalSave.bestSlot?.displayMission ?? recommendedExternalSave.sourceLabel} ({recommendedExternalSave.maxCompletionPct}%)
                    </span>
                    <button
                      type="button"
                      disabled={quickImportingSave}
                      onClick={handleQuickImportBestSave}
                      className="px-2 py-0.5 rounded-full bg-[#E4B86A] text-[#0B0A09] text-[10.5px] font-semibold hover:bg-[#ECC57C] cursor-pointer disabled:opacity-50"
                    >
                      {quickImportingSave ? "Importing..." : "Use Best"}
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setTab("library");
                        setLibSec("saves");
                      }}
                      className="text-[10.5px] text-[#C8BFB3] hover:text-white px-1 cursor-pointer"
                    >
                      All
                    </button>
                  </div>
                ) : null}
              </div>

              <button
                onClick={handlePickHero}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] text-[#C8BFB3] hover:text-[#F5F1EB] bg-[#14120F]/70 border border-[#F5E8D0]/12 hover:border-[#E4B86A]/40 backdrop-blur-md transition-colors cursor-pointer"
              >
                <ImageIcon className="w-3.5 h-3.5 text-[#E4B86A]" />
                {heroUrl ? "Change Backdrop" : "Set Hero Artwork"}
              </button>
            </div>

            <div className="space-y-5">
              <div className="flex items-end justify-between gap-8">
                <div className="space-y-2 max-w-[640px]">
                  <div className="text-[11px] font-mono uppercase tracking-[0.2em] text-[#E4B86A]">
                    {activeTag} · {cfg.settings.consoleTarget.toUpperCase()} ·{" "}
                    {cfg.settings.resolution === "default" ? "AUTO RES" : cfg.settings.resolution} ·{" "}
                    {cfg.settings.upscaler.toUpperCase()} ·{" "}
                    {cfg.settings.fpsCap === "menu" ? "MENU FPS" : `${cfg.settings.fpsCap} FPS`}
                  </div>
                  <h1 className="text-[44px] leading-[1.04] font-semibold tracking-tight text-[#F5F1EB]">
                    {activeTitle}
                  </h1>
                  <p className="text-[13.5px] text-[#B8AFA3] leading-relaxed">{activeSummary}</p>
                </div>

                <div className="flex flex-col items-end gap-3 shrink-0">
                  <button
                    disabled={!ready || busy === "launch"}
                    onClick={handleLaunch}
                    className="gold-cta disabled:opacity-40 disabled:cursor-not-allowed px-10 py-4 rounded-xl text-[15px] font-semibold tracking-wide flex items-center gap-2.5 cursor-pointer"
                  >
                    <Play className="w-4 h-4 fill-[#0B0A09]" />
                    {busy === "launch" ? "LAUNCHING..." : "PLAY"}
                  </button>
                  <label className="flex items-center gap-2 text-[12px] text-[#A39A8E] cursor-pointer">
                    <input
                      type="checkbox"
                      checked={cfg.autoExitOnLaunch}
                      onChange={(e) =>
                        updateCfg((p) => ({ ...p, autoExitOnLaunch: e.target.checked }))
                      }
                      className="accent-[#E4B86A]"
                    />
                    Auto-exit on launch (0 MB in-game)
                  </label>
                </div>
              </div>

              <VramFitBar
                estimate={vramFit}
                onApplyTrim={handleApplyTrim}
                canUndoTrim={trimUndoSettings !== null}
                onUndoTrim={() => {
                  if (trimUndoSettings) {
                    setDraftSettings(trimUndoSettings);
                    setTrimUndoSettings(null);
                    notify("Restored settings before VRAM trim");
                  }
                }}
              />

              {/* Unified Preset Dock (Shipped + User + Imported + Custom Fork) */}
              <div className="space-y-2 pt-1">
                <div className="flex items-center justify-between px-0.5">
                  <span className="text-[10.5px] font-mono uppercase tracking-[0.18em] text-[#8E8579]">
                    Visual &amp; Console Presets · Your PC/DLSS/Monitor settings stay untouched
                  </span>
                  <button
                    type="button"
                    onClick={handleStartImportIni}
                    className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-lg text-[11px] text-[#F3D59B] bg-[#191510]/85 border border-[#E4B86A]/30 hover:bg-[#241E16] cursor-pointer transition-colors"
                  >
                    <Plus className="w-3 h-3" /> Import .ini Preset
                  </button>
                </div>

                <div className="flex items-stretch gap-2.5 overflow-x-auto pb-1">
                  {allPresets.map((prof) => {
                    const selected = cfg.activeProfile === prof.id;
                    const isDragTarget = dragOverId === prof.id && dragPresetId && dragPresetId !== prof.id;
                    const isRenaming = renamingId === prof.id;
                    return (
                      <div
                        key={prof.id}
                        draggable={!isRenaming}
                        onDragStart={(e) => {
                          setDragPresetId(prof.id);
                          e.dataTransfer.effectAllowed = "move";
                        }}
                        onDragOver={(e) => {
                          e.preventDefault();
                          if (dragOverId !== prof.id) setDragOverId(prof.id);
                        }}
                        onDragLeave={() => {
                          if (dragOverId === prof.id) setDragOverId(null);
                        }}
                        onDrop={(e) => {
                          e.preventDefault();
                          if (dragPresetId) reorderPresets(dragPresetId, prof.id);
                          setDragPresetId(null);
                          setDragOverId(null);
                        }}
                        onDragEnd={() => {
                          setDragPresetId(null);
                          setDragOverId(null);
                        }}
                        onClick={() => {
                          if (!isRenaming) activatePreset(prof.id);
                        }}
                        className={`group relative min-w-[152px] max-w-[192px] flex-1 rounded-xl p-3 transition-all cursor-pointer backdrop-blur-xl ${
                          isDragTarget
                            ? "ring-2 ring-[#E4B86A] scale-[1.02] bg-[#262018]"
                            : selected
                              ? "bg-[#231E18]/92 border border-[#E4B86A]/70 shadow-[0_8px_24px_-8px_rgba(228,184,106,0.35)]"
                              : "bg-[#14120F]/72 border border-[#F5E8D0]/[0.09] hover:border-[#F5E8D0]/25 hover:bg-[#1B1814]/82"
                        } ${dragPresetId === prof.id ? "opacity-55" : ""}`}
                      >
                        <div className="flex items-center justify-between gap-1">
                          <div className="flex items-center gap-1 min-w-0 flex-1">
                            <GripVertical
                              className="w-3 h-3 text-[#6E675D] opacity-0 group-hover:opacity-100 cursor-grab shrink-0 transition-opacity"
                            />
                            {isRenaming ? (
                              <input
                                type="text"
                                autoFocus
                                value={renameText}
                                onClick={(e) => e.stopPropagation()}
                                onChange={(e) => setRenameText(e.target.value)}
                                onKeyDown={(e) => {
                                  if (e.key === "Enter") {
                                    commitRenamePreset(prof.id, prof.isBuiltin, renameText);
                                  } else if (e.key === "Escape") {
                                    setRenamingId(null);
                                  }
                                }}
                                onBlur={() => commitRenamePreset(prof.id, prof.isBuiltin, renameText)}
                                className="w-full px-1.5 py-0.5 rounded bg-[#0C0B09] border border-[#E4B86A]/60 text-[12px] text-[#F5F1EB] focus:outline-none"
                              />
                            ) : (
                              <span
                                className={`text-[13px] font-semibold truncate ${
                                  selected ? "text-[#F3D59B]" : "text-[#F5F1EB]"
                                }`}
                              >
                                {prof.name}
                              </span>
                            )}
                          </div>
                          <div className="flex items-center gap-0.5 shrink-0">
                            {isRenaming ? (
                              <button
                                type="button"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  commitRenamePreset(prof.id, prof.isBuiltin, renameText);
                                }}
                                className="p-0.5 rounded text-emerald-300 hover:bg-emerald-500/20 cursor-pointer"
                              >
                                <Check className="w-3 h-3" />
                              </button>
                            ) : (
                              <button
                                type="button"
                                title="Rename preset"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  setRenamingId(prof.id);
                                  setRenameText(prof.name);
                                }}
                                className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#8E8579] hover:text-[#F3D59B] cursor-pointer transition-opacity"
                              >
                                <Pencil className="w-2.5 h-2.5" />
                              </button>
                            )}
                            {prof.isBuiltin && prof.isEdited && (
                              <button
                                type="button"
                                title="Restore factory defaults"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  restoreBuiltinFactory(prof.id);
                                }}
                                className="p-0.5 rounded text-[#E4B86A] hover:bg-[#E4B86A]/20 cursor-pointer"
                              >
                                <RotateCcw className="w-3 h-3" />
                              </button>
                            )}
                            {!prof.isBuiltin && (
                              <button
                                type="button"
                                title={`Delete "${prof.name}"`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  deleteUserPreset(prof.id, prof.name);
                                }}
                                className="opacity-0 group-hover:opacity-100 p-0.5 rounded text-[#8E8579] hover:text-rose-300 cursor-pointer transition-opacity"
                              >
                                <X className="w-3 h-3" />
                              </button>
                            )}
                          </div>
                        </div>
                        <div className="flex items-center justify-between gap-1.5 mt-1 pl-4">
                          <span className="text-[10px] font-mono text-[#8E8579] truncate">
                            {prof.vram}
                          </span>
                          <span className="text-[9.5px] font-mono uppercase text-[#A39A8E]">
                            {prof.visuals.consoleTarget === "series-s" ? "S" : "X"}
                            {prof.isEdited ? " · Edited" : !prof.isBuiltin ? " · User" : ""}
                          </span>
                        </div>
                      </div>
                    );
                  })}

                  {cfg.activeProfile === "custom" && (
                    <div className="min-w-[148px] max-w-[185px] flex-1 rounded-xl p-3 bg-[#231E18]/92 border border-[#E4B86A]/70 shadow-[0_8px_24px_-8px_rgba(228,184,106,0.35)]">
                      <div className="flex items-center justify-between gap-1">
                        <span className="text-[13px] font-semibold text-[#F3D59B] truncate">
                          Custom
                        </span>
                        <GitFork className="w-3 h-3 text-[#E4B86A] shrink-0" />
                      </div>
                      <div className="text-[10px] font-mono text-[#A39A8E] mt-1 truncate">
                        {customBaseObj ? `From ${customBaseObj.name}` : "Forked"}
                      </div>
                    </div>
                  )}
                </div>
              </div>
            </div>
          </div>
        ) : tab === "configure" ? (
          /* COMPACT 2-COLUMN RUNTIME CONFIGURATOR WITH STICKY SIDEBAR & DIRTY BAR */
          <div className="h-full flex overflow-hidden">
            {/* Left Sidebar Navigation */}
            <aside className="w-[230px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 flex flex-col justify-between p-3.5 overflow-y-auto">
              <div className="space-y-5">
                {/* Active Preset Mini Card */}
                <div className="rounded-xl p-3 bg-[#181511] border border-[#E4B86A]/25 space-y-2">
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-[9.5px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
                      Active Preset
                    </span>
                    {activePresetObj?.isBuiltin && activePresetObj.isEdited && (
                      <button
                        type="button"
                        onClick={() => restoreBuiltinFactory(activePresetObj.id)}
                        title="Restore factory defaults"
                        className="text-[10px] text-[#E4B86A] hover:underline flex items-center gap-0.5 cursor-pointer"
                      >
                        <RotateCcw className="w-2.5 h-2.5" /> Factory
                      </button>
                    )}
                  </div>
                  <div className="text-[13.5px] font-semibold text-[#F5F1EB] truncate">
                    {activeTitle}
                  </div>
                  <div className="flex items-center gap-1.5 pt-0.5">
                    <button
                      type="button"
                      onClick={handleStartImportIni}
                      className="flex-1 px-2 py-1 rounded-md bg-[#0E0D0B] hover:bg-[#231E18] border border-[#F5E8D0]/12 text-[11px] text-[#D7CFC4] flex items-center justify-center gap-1 cursor-pointer"
                    >
                      <FileUp className="w-3 h-3 text-[#E4B86A]" /> Import
                    </button>
                    <button
                      type="button"
                      onClick={handleExportIni}
                      className="flex-1 px-2 py-1 rounded-md bg-[#0E0D0B] hover:bg-[#231E18] border border-[#F5E8D0]/12 text-[11px] text-[#D7CFC4] flex items-center justify-center gap-1 cursor-pointer"
                    >
                      <FileDown className="w-3 h-3 text-[#E4B86A]" /> Export
                    </button>
                  </div>
                </div>

                {/* Group 1: Visual Preset Sections */}
                <div className="space-y-1">
                  <div className="px-2.5 pb-1 flex items-center gap-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
                    <span className="w-1.5 h-1.5 rounded-full bg-[#E4B86A]" />
                    Visual Preset
                  </div>
                  {PRESET_NAV.map(([sec, label, Icon]) => {
                    const active = cfgSec === sec;
                    const count = modCounts ? modCounts[sec] : 0;
                    return (
                      <button
                        key={sec}
                        onClick={() => setCfgSec(sec)}
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                          active
                            ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                            : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <Icon className="w-3.5 h-3.5 shrink-0" />
                          <span className="truncate">{label}</span>
                        </span>
                        {count > 0 && (
                          <span
                            className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                              active
                                ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                                : "bg-[#E4B86A]/20 text-[#F3D59B]"
                            }`}
                          >
                            {count}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>

                {/* Group 2: PC / Rig Preferences */}
                <div className="space-y-1">
                  <div className="px-2.5 pb-1 flex items-center gap-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-emerald-300/90">
                    <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                    PC / Rig Prefs
                  </div>
                  {RIG_NAV.map(([sec, label, Icon]) => {
                    const active = cfgSec === sec;
                    const count = modCounts ? modCounts[sec] : 0;
                    return (
                      <button
                        key={sec}
                        onClick={() => setCfgSec(sec)}
                        className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                          active
                            ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                            : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                        }`}
                      >
                        <span className="flex items-center gap-2 truncate">
                          <Icon className="w-3.5 h-3.5 shrink-0" />
                          <span className="truncate">{label}</span>
                        </span>
                        {count > 0 && (
                          <span
                            className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                              active
                                ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                                : "bg-emerald-500/15 text-emerald-300"
                            }`}
                          >
                            {count}
                          </span>
                        )}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="pt-3 border-t border-[#F5E8D0]/[0.07] text-[10.5px] text-[#7D756A] leading-snug px-1">
                <span className="text-[#E4B86A]">Gold</span> sections switch with presets.{" "}
                <span className="text-emerald-300">Green</span> sections stay locked to your PC.
              </div>
            </aside>

            {/* Right Pane: Sticky Filter Bar + Scrollable Settings + Floating Dirty Bar */}
            <div className="relative flex-1 flex flex-col overflow-hidden">
              <div className="px-6 py-3 border-b border-[#F5E8D0]/[0.08] bg-[#12100E]/80 backdrop-blur-md flex items-center justify-between gap-3 shrink-0">
                <div className="relative flex-1 max-w-sm">
                  <Search className="w-3.5 h-3.5 text-[#8E8579] absolute left-3 top-1/2 -translate-y-1/2" />
                  <input
                    type="text"
                    placeholder="Filter settings (dlss, shadow, hdr, console)..."
                    value={cfgSearch}
                    onChange={(e) => setCfgSearch(e.target.value)}
                    className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-[#0C0B09] border border-[#F5E8D0]/12 text-[12px] text-[#F5F1EB] focus:border-[#E4B86A] focus:outline-none"
                  />
                  {cfgSearch && (
                    <button
                      type="button"
                      onClick={() => setCfgSearch("")}
                      className="absolute right-2 top-1/2 -translate-y-1/2 text-[#8E8579] hover:text-[#F5F1EB] cursor-pointer"
                    >
                      <X className="w-3.5 h-3.5" />
                    </button>
                  )}
                </div>

                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => setModifiedOnly((v) => !v)}
                    className={`px-3 py-1.5 rounded-lg text-[11.5px] font-medium border flex items-center gap-1.5 transition-colors cursor-pointer ${
                      modifiedOnly
                        ? "bg-[#E4B86A] text-[#0B0A09] border-[#E4B86A] font-semibold"
                        : "bg-[#0C0B09] text-[#C8BFB3] border-[#F5E8D0]/12 hover:border-[#E4B86A]/40"
                    }`}
                  >
                    <Filter className="w-3 h-3" />
                    Modified Only{modCounts && modCounts.total > 0 ? ` (${modCounts.total})` : ""}
                  </button>
                  <button
                    type="button"
                    onClick={() => syncFromIni(cfg, false)}
                    title="Pull live in-game F10 changes from settings.ini"
                    className="px-2.5 py-1.5 rounded-lg bg-[#0C0B09] hover:bg-[#1C1814] border border-[#F5E8D0]/12 text-[11.5px] text-[#C8BFB3] flex items-center gap-1.5 cursor-pointer"
                  >
                    <RefreshCw className="w-3 h-3 text-emerald-300" /> Sync F10
                  </button>
                </div>
              </div>

              <div className="flex-1 overflow-y-auto px-6 py-5 pb-24">
                <div className="max-w-[820px] mx-auto">
                  {cfgSec === "visuals" && (
                    <ConsoleRtPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                    />
                  )}

                  {cfgSec === "ingame" && (
                    <GameSettingsPanel
                      gs={draftGs}
                      baseline={baseGs}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      onChangeGs={patchDraftGs}
                      onReloadIni={() => syncFromIni(cfg, false)}
                    />
                  )}

                  {cfgSec === "display" && (
                    <DisplaySyncPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      monitors={monitors}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                    />
                  )}

                  {cfgSec === "upscaling" && (
                    <UpscalingPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                      mfgDllInstalled={mfgDllInstalled}
                      mfgInstalling={downloadingId === "mfg_unlocker"}
                      onInstallMfg={() => handleDownloadComponent("mfg_unlocker", "MFG Unlocker")}
                      latewarpDllInstalled={latewarpDllInstalled}
                      latewarpInstalling={downloadingId === "dlss_latewarp"}
                      onInstallLatewarp={() =>
                        handleDownloadComponent("dlss_latewarp", "NVIDIA Reflex 2 Frame Warp")
                      }
                    />
                  )}

                  {cfgSec === "startup" && (
                    <StartupPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                    />
                  )}

                  {cfgSec === "input" && (
                    <InputAudioPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                    />
                  )}

                  {cfgSec === "keybinds" && <ControlsPanel cfg={cfg} notify={notify} />}

                  {cfgSec === "memory" && (
                    <PerfEnvPanel
                      settings={draftSettings}
                      baseline={baseSettings}
                      search={cfgSearch}
                      modifiedOnly={modifiedOnly}
                      updateSettings={patchDraftSettings}
                      envKey={envKey}
                      envVal={envVal}
                      setEnvKey={setEnvKey}
                      setEnvVal={setEnvVal}
                    />
                  )}
                </div>
              </div>

              {/* Floating Staged Dirty Bar */}
              {dirtyDiff.total > 0 && (
                <div className="absolute bottom-4 left-6 right-6 z-30">
                  <div className="max-w-[820px] mx-auto rounded-xl px-4 py-3 bg-[#1B1611]/95 backdrop-blur-xl border border-[#E4B86A]/55 shadow-[0_14px_36px_-8px_rgba(0,0,0,0.85)] flex flex-wrap items-center justify-between gap-3">
                    <div className="flex items-center gap-2.5 text-[12.5px]">
                      <span className="w-2 h-2 rounded-full bg-[#E4B86A] animate-pulse" />
                      <span className="font-medium text-[#F5F1EB]">
                        {dirtyDiff.total} unsaved change{dirtyDiff.total > 1 ? "s" : ""}
                      </span>
                      <span className="text-[11px] font-mono text-[#A39A8E]">
                        {[
                          dirtyDiff.visualCount > 0 ? `${dirtyDiff.visualCount} preset` : "",
                          dirtyDiff.rigCount > 0 ? `${dirtyDiff.rigCount} rig` : "",
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                    </div>

                    {showSaveAs ? (
                      <div className="flex items-center gap-2">
                        <input
                          type="text"
                          autoFocus
                          placeholder="New preset name..."
                          value={saveAsName}
                          onChange={(e) => setSaveAsName(e.target.value)}
                          onKeyDown={(e) => {
                            if (e.key === "Enter" && saveAsName.trim()) {
                              applyStagedChanges("save-new", saveAsName);
                            } else if (e.key === "Escape") {
                              setShowSaveAs(false);
                            }
                          }}
                          className="w-44 px-2.5 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#E4B86A]/45 text-[12px] text-[#F5F1EB] focus:outline-none"
                        />
                        <button
                          type="button"
                          disabled={!saveAsName.trim()}
                          onClick={() => applyStagedChanges("save-new", saveAsName)}
                          className="gold-cta disabled:opacity-40 px-3.5 py-1.5 rounded-lg text-[12px] font-semibold cursor-pointer"
                        >
                          Save
                        </button>
                        <button
                          type="button"
                          onClick={() => setShowSaveAs(false)}
                          className="px-2.5 py-1.5 rounded-lg bg-[#14120F] border border-[#F5E8D0]/12 text-[12px] text-[#A39A8E] cursor-pointer"
                        >
                          Cancel
                        </button>
                      </div>
                    ) : (
                      <div className="flex items-center gap-2 flex-wrap">
                        <button
                          type="button"
                          onClick={discardStagedChanges}
                          className="px-3 py-1.5 rounded-lg bg-[#14120F] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[12px] text-[#C8BFB3] cursor-pointer"
                        >
                          Discard
                        </button>

                        {dirtyDiff.visualCount > 0 ? (
                          <>
                            <button
                              type="button"
                              onClick={() => {
                                setSaveAsName("");
                                setShowSaveAs(true);
                              }}
                              className="px-3 py-1.5 rounded-lg bg-[#14120F] hover:bg-[#24201B] border border-[#E4B86A]/35 text-[12px] text-[#F3D59B] flex items-center gap-1 cursor-pointer"
                            >
                              <Plus className="w-3.5 h-3.5" /> Save as New
                            </button>
                            {cfg.activeProfile !== "custom" && (
                              <button
                                type="button"
                                onClick={() => applyStagedChanges("overwrite-active")}
                                className="px-3 py-1.5 rounded-lg bg-[#E4B86A]/20 hover:bg-[#E4B86A]/30 border border-[#E4B86A]/50 text-[12px] text-[#F3D59B] font-medium flex items-center gap-1 cursor-pointer"
                              >
                                <Save className="w-3.5 h-3.5" /> Update &ldquo;{activeTitle}&rdquo;
                              </button>
                            )}
                            <button
                              type="button"
                              onClick={() => applyStagedChanges("fork-or-rig")}
                              className="gold-cta px-4 py-1.5 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                            >
                              <GitFork className="w-3.5 h-3.5" />
                              {cfg.activeProfile === "custom" ? "Apply" : "Apply as Custom"}
                            </button>
                          </>
                        ) : (
                          <button
                            type="button"
                            onClick={() => applyStagedChanges("fork-or-rig")}
                            className="gold-cta px-4 py-1.5 rounded-lg text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer"
                          >
                            <Save className="w-3.5 h-3.5" /> Apply Rig Changes
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                </div>
              )}
            </div>
          </div>
        ) : tab === "telemetry" ? (
          /* TELEMETRY COCKPIT: STICKY LEFT SIDEBAR + FULL-HEIGHT CHARTS/LOG STAGE */
          <div className="h-full flex overflow-hidden">
            <aside className="w-[260px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 p-3.5 flex flex-col justify-between overflow-y-auto">
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-2">
                  {[
                    {
                      label: "Last FPS",
                      val: telemetry?.fpsEstimate ? telemetry.fpsEstimate.toFixed(1) : "—",
                      accent: "text-[#F3D59B]",
                    },
                    {
                      label: "Gap (ms)",
                      val: telemetry?.gapMs ? telemetry.gapMs.toFixed(1) : "—",
                      accent: "text-[#F5F1EB]",
                    },
                    {
                      label: "Submit",
                      val: telemetry?.submitSpanMs ? `${telemetry.submitSpanMs.toFixed(1)}ms` : "—",
                      accent: "text-emerald-300",
                    },
                    {
                      label: "VRAM",
                      val: telemetry?.vramText ?? "—",
                      accent: "text-[#D7CFC4]",
                    },
                  ].map((kpi) => (
                    <div
                      key={kpi.label}
                      className="rounded-xl px-3 py-2.5 bg-[#181511] border border-[#F5E8D0]/[0.08]"
                    >
                      <div className="text-[9.5px] font-mono uppercase tracking-wider text-[#8E8579]">
                        {kpi.label}
                      </div>
                      <div className={`text-[15px] font-semibold font-mono mt-0.5 truncate ${kpi.accent}`}>
                        {kpi.val}
                      </div>
                    </div>
                  ))}
                </div>

                <div className="space-y-1">
                  <div className="px-2 pb-1 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
                    View
                  </div>
                  <button
                    onClick={() => setTelView("charts")}
                    className={`w-full flex items-center gap-2 px-2.5 py-2 rounded-lg text-[12.5px] font-medium cursor-pointer ${
                      telView === "charts"
                        ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                        : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                    }`}
                  >
                    <Activity className="w-3.5 h-3.5" /> Performance Charts
                  </button>
                  <button
                    onClick={() => setTelView("log")}
                    className={`w-full flex items-center gap-2 px-2.5 py-2 rounded-lg text-[12.5px] font-medium cursor-pointer ${
                      telView === "log"
                        ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                        : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                    }`}
                  >
                    <Terminal className="w-3.5 h-3.5" /> play.log Tail
                  </button>
                </div>

                <div className="space-y-1.5">
                  <div className="px-2 pb-0.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#A39A8E]">
                    Maintenance Tools
                  </div>
                  <button
                    disabled={busy !== null}
                    onClick={() =>
                      runTool("NVIDIA Heap 2048 MB", () => invoke("run_nv_profile", { cfg, mb: 2048 }))
                    }
                    className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center justify-between cursor-pointer"
                  >
                    <span className="text-[12px] text-[#EFEAE2] flex items-center gap-2">
                      <Wrench className="w-3.5 h-3.5 text-[#E4B86A]" /> NV Heap 2048 MB
                    </span>
                    <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                      UAC
                    </span>
                  </button>
                  <button
                    disabled={busy !== null}
                    onClick={() =>
                      runTool("NVIDIA Heap 1024 MB", () => invoke("run_nv_profile", { cfg, mb: 1024 }))
                    }
                    className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center justify-between cursor-pointer"
                  >
                    <span className="text-[12px] text-[#EFEAE2] flex items-center gap-2">
                      <Wrench className="w-3.5 h-3.5 text-[#E4B86A]" /> NV Heap 1024 MB
                    </span>
                    <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                      UAC
                    </span>
                  </button>
                  <button
                    disabled={busy !== null}
                    onClick={() => runTool("Bundle Logs", () => invoke("run_zip_logs", { cfg }))}
                    className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-left flex items-center gap-2 text-[12px] text-[#EFEAE2] cursor-pointer"
                  >
                    <FileArchive className="w-3.5 h-3.5 text-emerald-400" /> Zip Anonymized Logs
                  </button>
                  <button
                    disabled={busy !== null}
                    onClick={() =>
                      runTool("Clear Cache", () => invoke("clear_shader_cache", { cfg }), true)
                    }
                    className="w-full px-3 py-2 rounded-lg bg-[#161411] hover:bg-rose-950/35 border border-[#F5E8D0]/10 hover:border-rose-400/35 text-left flex items-center justify-between text-[12px] text-[#EFEAE2] cursor-pointer"
                  >
                    <span className="flex items-center gap-2">
                      <Trash2 className="w-3.5 h-3.5 text-rose-400" /> Clear Cache
                    </span>
                    <span className="text-[10.5px] font-mono text-[#8E8579]">
                      {status?.cacheSizeMb.toFixed(0) ?? 0} MB
                    </span>
                  </button>
                </div>
              </div>

              <div className="pt-3 border-t border-[#F5E8D0]/[0.07] flex gap-1.5">
                <button
                  onClick={() => refreshData(cfg)}
                  className="flex-1 px-2.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11px] text-[#E7DFD3] flex items-center justify-center gap-1 cursor-pointer"
                >
                  <RefreshCw className="w-3 h-3 text-[#E4B86A]" /> Refresh
                </button>
                <button
                  onClick={() => invoke("open_folder", { cfg, kind: "logs" })}
                  className="flex-1 px-2.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11px] text-[#E7DFD3] flex items-center justify-center gap-1 cursor-pointer"
                >
                  <FolderOpen className="w-3 h-3 text-[#E4B86A]" /> Logs Dir
                </button>
              </div>
            </aside>

            <div className="flex-1 flex flex-col overflow-hidden p-5 gap-3.5">
              <CrashCard
                diagnosis={crashDiag}
                copying={copyingDiag}
                onCopyDiagnostics={handleCopyDiagnostics}
                onRefresh={() => {
                  invoke<CrashDiagnosis>("get_crash_diagnosis", { cfg }).then(setCrashDiag);
                  invoke<CrashBundleInfo | null>("get_latest_crash_bundle", { cfg }).then(setLatestCrashBundle);
                }}
              />
              {latestCrashBundle && (
                <div className="rounded-xl bg-[#191412] border border-[#E4B86A]/25 px-4 py-2.5 flex items-center justify-between gap-3 shrink-0">
                  <div className="text-[12px] min-w-0">
                    <span className="text-[#E4B86A] font-semibold">Latest Crash Bundle:</span>{" "}
                    <span className="font-mono text-[#F5F1EB]">{latestCrashBundle.exceptionCode}</span>{" "}
                    <span className="text-[#9C9388] truncate">· {latestCrashBundle.faultSite}</span>
                  </div>
                  <button
                    onClick={() => setActiveCrashBundle(latestCrashBundle)}
                    className="gold-cta px-3 py-1.5 rounded-lg text-[11.5px] font-semibold shrink-0 cursor-pointer"
                  >
                    Open Crash Reporter
                  </button>
                </div>
              )}
              {consoleOut && (
                <div className="relative rounded-xl bg-[#0A0908] border border-[#E4B86A]/30 px-3.5 py-2.5 text-[11.5px] font-mono text-[#E4B86A] flex items-start justify-between gap-3 shrink-0">
                  <pre className="whitespace-pre-wrap max-h-20 overflow-y-auto flex-1">{consoleOut}</pre>
                  <button
                    onClick={() => setConsoleOut("")}
                    className="text-[#8E8579] hover:text-[#F5F1EB] cursor-pointer shrink-0"
                  >
                    <X className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}

              {telView === "charts" ? (
                <div className="flex-1 grid grid-cols-2 grid-rows-2 gap-3.5 min-h-0">
                  <SparklineChart
                    title="Framerate"
                    unit="FPS"
                    samples={telemetry?.samples ?? []}
                    accessor={(s) => s.fps}
                    color="#E4B86A"
                    higherIsBetter
                  />
                  <SparklineChart
                    title="Frametime (gap)"
                    unit="ms"
                    samples={telemetry?.samples ?? []}
                    accessor={(s) => s.gapMs}
                    color="#D97757"
                  />
                  <SparklineChart
                    title="CPU Recording (submit_span)"
                    unit="ms"
                    samples={telemetry?.samples ?? []}
                    accessor={(s) => s.submitSpanMs}
                    color="#A6C48A"
                  />
                  <SparklineChart
                    title="Submit-Thread Peak (max_submit)"
                    unit="ms"
                    samples={telemetry?.samples ?? []}
                    accessor={(s) => s.maxSubmitMs}
                    color="#E5A93C"
                  />
                </div>
              ) : (
                <div className="noir-panel rounded-xl overflow-hidden flex flex-col flex-1 min-h-0">
                  <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between shrink-0">
                    <span className="text-[13.5px] font-semibold text-[#FBF7F0]">
                      play.log Tail
                    </span>
                    <span className="text-[11px] font-mono text-[#8E8579] truncate max-w-md">
                      {telemetry?.logPath || "No play.log yet"}
                    </span>
                  </div>
                  <pre className="p-4 flex-1 overflow-y-auto bg-[#0A0908]/75 text-[11.5px] font-mono text-[#C8BFB3] whitespace-pre-wrap leading-relaxed">
                    {telemetry?.found ? telemetry.tailLines.join("\n") : "No play.log found yet."}
                  </pre>
                </div>
              )}
            </div>
          </div>
        ) : tab === "library" ? (
          /* LIBRARY: LEFT SIDEBAR + FULL-HEIGHT SAVES / MODS / SCREENSHOTS STAGE */
          <div className="h-full flex overflow-hidden">
            <aside className="w-[225px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 p-3.5 flex flex-col justify-between">
              <div className="space-y-1">
                <div className="px-2.5 pb-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
                  Library
                </div>
                {(
                  [
                    ["saves", "Saves & Finder", FileArchive, saveScan ? saveScan.sources.filter((s) => s.category !== "backup").length : backups.length],
                    ["mods", "Mods Manager", Package, mods.length],
                    ["screenshots", "Screenshots", Camera, null],
                  ] as const
                ).map(([id, label, Icon, count]) => {
                  const active = libSec === id;
                  return (
                    <button
                      key={id}
                      onClick={() => setLibSec(id)}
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
                      {count !== null && (
                        <span
                          className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                            active
                              ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                              : "bg-[#F5E8D0]/[0.08] text-[#A39A8E]"
                          }`}
                        >
                          {count}
                        </span>
                      )}
                    </button>
                  );
                })}
              </div>

              <div className="pt-3 border-t border-[#F5E8D0]/[0.07] space-y-1.5">
                <button
                  onClick={() => invoke("open_folder", { cfg, kind: "backups" })}
                  className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Backups
                </button>
                <button
                  onClick={() => invoke("open_folder", { cfg, kind: "screenshots" })}
                  className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Captures
                </button>
              </div>
            </aside>

            <div className="flex-1 overflow-hidden p-5">
              {libSec === "saves" ? (
                <SavesPanel
                  cfg={cfg}
                  saveScan={saveScan}
                  scanning={scanningSaves}
                  backups={backups}
                  onRescan={(silent) => rescanSaves(silent ?? false)}
                  onImportComplete={(res) => {
                    setSaveScan(res.scan);
                    setActiveSave(res.scan.active);
                    setBackups(res.backups);
                  }}
                  onBackupsChange={setBackups}
                  onNotify={notify}
                />
              ) : libSec === "mods" ? (
                <div className="h-full overflow-y-auto space-y-4">
                <div className="noir-panel rounded-xl overflow-hidden flex flex-col">
                  <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between shrink-0">
                    <div>
                      <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
                        Mods Manager ({mods.length})
                      </h2>
                      <p className="text-[11.5px] text-[#9E9589]">
                        Toggle DLL/ASI plugins inside bin\mods\ without deleting files.
                      </p>
                    </div>
                    <button
                      onClick={() => invoke("open_folder", { cfg, kind: "runtime" })}
                      className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#E4B86A] flex items-center gap-1.5 cursor-pointer"
                    >
                      <FolderOpen className="w-3.5 h-3.5" /> Open Runtime Folder
                    </button>
                  </div>
                  <div className="p-4 flex-1 overflow-y-auto">
                    {mods.length === 0 ? (
                      <div className="h-full flex items-center justify-center text-[12.5px] text-[#8E8579]">
                        No mods detected in bin\mods\.
                      </div>
                    ) : (
                      <div className="space-y-2">
                        {mods.map((m) => (
                          <div
                            key={m.name}
                            className="flex items-center justify-between px-4 py-2.5 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]"
                          >
                            <div className="truncate pr-2">
                              <div className="text-[12.5px] font-mono text-[#F5F1EB] truncate">
                                {m.name}
                              </div>
                              <div className="text-[11px] text-[#8E8579]">{m.sizeKb} KB</div>
                            </div>
                            <button
                              onClick={async () => {
                                try {
                                  const next = await invoke<ModEntry[]>("toggle_mod", {
                                    cfg,
                                    name: m.name,
                                  });
                                  setMods(next);
                                } catch (e) {
                                  notify(String(e), "err");
                                }
                              }}
                              className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
                                m.enabled
                                  ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                                  : "bg-[#1A1714] border border-[#F5E8D0]/10 text-[#8E8579]"
                              }`}
                            >
                              {m.enabled ? "Enabled" : "Disabled"}
                            </button>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                </div>
                {viseItems.length > 0 && (
                  <div className="noir-panel rounded-xl overflow-hidden">
                    <div className="px-5 py-2.5 border-b border-[#F5E8D0]/[0.1] bg-[#161310] flex items-center justify-between">
                      <span className="text-[13px] font-semibold text-[#F5F1EB]">
                        VISE Plugins &amp; Scripts ({viseItems.length})
                      </span>
                      <span className="text-[10.5px] font-mono text-[#8E8579]">bin\vise\</span>
                    </div>
                    <div className="divide-y divide-[#F5E8D0]/[0.05]">
                      {viseItems.map((v) => (
                        <div
                          key={`${v.kind}-${v.name}`}
                          className="flex items-center justify-between px-5 py-2"
                        >
                          <div className="min-w-0">
                            <div className="text-[12px] font-mono text-[#F5F1EB] truncate">
                              {v.name}
                            </div>
                            <div className="text-[10.5px] text-[#8E8579]">
                              {v.kind} · {v.sizeKb} KB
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
                                : "bg-[#1A1714] border border-[#F5E8D0]/10 text-[#8E8579]"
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
              ) : (
                <ScreenshotsPanel cfg={cfg} notify={notify} />
              )}
            </div>
          </div>
        ) : (
          /* SETTINGS: LEFT SIDEBAR + FULL-HEIGHT HEALTH / DLLS / PATHS STAGE */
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
                            onClick={handleInstallRecommended}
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
                          onClick={handleImportLocalDlls}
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
                                onClick={() => handleDownloadComponent(comp.id, comp.name)}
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
                    onCheck={handleCheckUpdates}
                    onInstall={handleInstallUpdate}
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
                            onClick={() => handlePickFolder(row.key)}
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
                            onClick={() => updateCfg((p) => ({ ...p, heroImagePath: "" }), true)}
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
        )}
      </main>

      {/* Preset .ini Import Modal */}
      {parsedImport && (
        <PresetImportModal
          parsed={parsedImport}
          onClose={() => setParsedImport(null)}
          onConfirm={handleConfirmImportIni}
        />
      )}

      {/* Preset .ini Export Modal */}
      {showExportModal && (
        <PresetExportModal
          defaultName={activeTitle === "Custom" ? "Jinx Custom Preset" : activeTitle}
          onClose={() => setShowExportModal(false)}
          onConfirm={handleConfirmExportIni}
        />
      )}

      <CrashReporterModal
        bundle={activeCrashBundle}
        onClose={() => setActiveCrashBundle(null)}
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
            notify(`Exported crash bundle zip`, "ok");
            return zipPath;
          } catch (e) {
            notify(String(e), "err");
            return null;
          }
        }}
      />

      {/* Top-Right Dismissible Toast Stack (never covers Dirty Bar or Play controls) */}
      {toasts.length > 0 && (
        <div className="fixed top-16 right-5 z-50 flex flex-col items-end gap-2 pointer-events-none max-w-sm">
          {toasts.map((t) => (
            <div
              key={t.id}
              className={`pointer-events-auto flex items-center gap-2.5 px-3.5 py-2 rounded-xl text-[12px] font-medium backdrop-blur-xl border shadow-xl ${
                t.kind === "err"
                  ? "bg-rose-950/90 border-rose-400/45 text-rose-200"
                  : "bg-[#1E1A14]/92 border-[#E4B86A]/45 text-[#F3D59B]"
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
