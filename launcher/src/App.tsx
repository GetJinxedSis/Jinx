import { useEffect, useState, useCallback, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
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
  Plus,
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
  Bookmark,
} from "lucide-react";
import {
  GameSettingsIni,
  JinxConfig,
  ModEntry,
  MonitorInfo,
  PROFILE_PRESETS,
  PROFILES,
  RuntimeComponent,
  SaveBackup,
  SystemStatus,
  TelemetrySample,
  TelemetrySummary,
} from "./types";
import { GameSettingsPanel } from "./components/GameSettingsPanel";
import { ControlsPanel } from "./components/ControlsPanel";
import { SystemHealthCard } from "./components/SystemHealthCard";
import { ScreenshotsPanel } from "./components/ScreenshotsPanel";

type TabId = "play" | "configure" | "telemetry" | "library" | "settings";
type ConfigSection = "startup" | "display" | "visuals" | "ingame" | "input" | "keybinds" | "memory";

function NoirToggle({
  checked,
  onChange,
  label,
  hint,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  hint?: string;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="flex items-center justify-between gap-4 w-full text-left py-2.5 px-3 rounded-xl hover:bg-[#F5E8D0]/[0.04] transition-colors cursor-pointer"
    >
      <div>
        <div className="text-[13px] font-medium text-[#F5F1EB]">{label}</div>
        {hint && <div className="text-[11.5px] text-[#A39A8E] mt-0.5">{hint}</div>}
      </div>
      <div
        className={`w-10 h-5.5 rounded-full p-0.5 transition-colors flex items-center shrink-0 ${
          checked
            ? "bg-gradient-to-r from-[#E4B86A] to-[#C28D38]"
            : "bg-[#26221E] border border-[#F5E8D0]/10"
        }`}
      >
        <div
          className={`w-4.5 h-4.5 rounded-full transition-transform ${
            checked ? "translate-x-4.5 bg-[#0B0A09]" : "translate-x-0 bg-[#A39A8E]"
          }`}
        />
      </div>
    </button>
  );
}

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
  const [cfgSec, setCfgSec] = useState<ConfigSection>("startup");
  const [cfg, setCfg] = useState<JinxConfig | null>(null);
  const [heroUrl, setHeroUrl] = useState<string | null>(null);
  const [status, setStatus] = useState<SystemStatus | null>(null);
  const [telemetry, setTelemetry] = useState<TelemetrySummary | null>(null);
  const [mods, setMods] = useState<ModEntry[]>([]);
  const [backups, setBackups] = useState<SaveBackup[]>([]);
  const [components, setComponents] = useState<RuntimeComponent[]>([]);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [toast, setToast] = useState<{ text: string; kind: "ok" | "err" } | null>(null);
  const [consoleOut, setConsoleOut] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [envKey, setEnvKey] = useState("");
  const [envVal, setEnvVal] = useState("");
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [presetName, setPresetName] = useState("");
  const [settingsSyncVer, setSettingsSyncVer] = useState(0);

  const notify = useCallback((text: string, kind: "ok" | "err" = "ok") => {
    setToast({ text, kind });
    setTimeout(() => setToast((cur) => (cur?.text === text ? null : cur)), 4500);
  }, []);

  const refreshData = useCallback((c: JinxConfig) => {
    // 1. Instant (<1ms) path & readiness check so Play unlocks immediately
    invoke<SystemStatus>("get_quick_status", { cfg: c })
      .then((quick) =>
        setStatus((prev) => ({
          ...quick,
          // Preserve already-detected hardware/hash/cache if we're refreshing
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

    // 2. Hero wallpaper loads independently without waiting on CIM or cache scan
    if (c.heroImagePath) {
      invoke<string | null>("read_hero_data_url", { path: c.heroImagePath })
        .then(setHeroUrl)
        .catch(() => setHeroUrl(null));
    } else {
      setHeroUrl(null);
    }

    // 3. Fast filesystem lists load independently
    invoke<RuntimeComponent[]>("get_runtime_components", { cfg: c })
      .then(setComponents)
      .catch(() => {});
    invoke<ModEntry[]>("list_mods", { cfg: c }).then(setMods).catch(() => {});
    invoke<SaveBackup[]>("list_save_backups", { cfg: c })
      .then(setBackups)
      .catch(() => {});
    invoke<TelemetrySummary>("get_play_log_summary", { cfg: c })
      .then(setTelemetry)
      .catch(() => {});

    // 4. Full status (hardware names, SHA-256, cache folder size) finishes in background
    invoke<SystemStatus>("get_status", { cfg: c }).then(setStatus).catch(() => {});
  }, []);

  useEffect(() => {
    // Load jinx.json alone first (<1ms) so UI, paths & settings appear on frame 1
    invoke<JinxConfig>("load_config").then((loaded) => {
      setCfg(loaded);
      refreshData(loaded);
    });
    // Enumerate displays asynchronously in background without blocking startup
    invoke<MonitorInfo[]>("list_monitors")
      .then(setMonitors)
      .catch(() => {});
  }, [refreshData]);

  const updateCfg = useCallback(
    async (updater: (prev: JinxConfig) => JinxConfig, refresh = false) => {
      if (!cfg) return;
      const next = updater(cfg);
      setCfg(next);
      try {
        await invoke("save_config", { cfg: next });
        if (refresh) await refreshData(next);
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, notify, refreshData]
  );

  const applyProfilePreset = useCallback(
    async (profId: string) => {
      if (!cfg) return;
      const preset = PROFILE_PRESETS[profId];
      const profLabel = PROFILES.find((p) => p.id === profId)?.name ?? profId;
      const next: JinxConfig = {
        ...cfg,
        activeProfile: profId,
        settings: preset
          ? { ...cfg.settings, ...preset.settings }
          : { ...cfg.settings },
      };
      setCfg(next);
      try {
        await invoke("save_config", { cfg: next });
        if (preset?.gameSettings) {
          const curGs = await invoke<GameSettingsIni>("load_game_settings", { cfg: next });
          const mergedGs: GameSettingsIni = { ...curGs, ...preset.gameSettings };
          await invoke("save_game_settings", { cfg: next, settings: mergedGs });
          setSettingsSyncVer((v) => v + 1);
        }
        notify(
          preset
            ? `Applied "${profLabel}" base preset — tweak any setting in Configure (auto-saved)`
            : `Switched to Custom profile (kept your current settings)`
        );
      } catch (e) {
        notify(String(e), "err");
      }
    },
    [cfg, notify]
  );

  const handleLaunch = async () => {
    if (!cfg) return;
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
      if (refresh) await refreshData(cfg);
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
      await refreshData(cfg);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setDownloadingId(null);
    }
  };

  const handleInstallRequired = async () => {
    if (!cfg) return;
    const missing = components.filter((c) => c.required && !c.installed);
    for (const comp of missing) {
      await handleDownloadComponent(comp.id, comp.name);
    }
  };

  const handleImportLocalDlls = async () => {
    if (!cfg) return;
    setDownloadingId("import");
    try {
      const msg = await invoke<string>("import_components_from_dir", { cfg });
      notify(msg);
      await refreshData(cfg);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setDownloadingId(null);
    }
  };

  const win = getCurrentWindow();
  const activeProfile = PROFILES.find((p) => p.id === cfg?.activeProfile) ?? PROFILES[0];
  const ready = Boolean(status?.gameReady && status?.runtimeReady);
  const missingRequiredDlls = components.filter((c) => c.required && !c.installed);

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
            v0.1.0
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
                className={`relative px-4 py-2 text-[13px] font-medium transition-colors cursor-pointer ${
                  active ? "text-[#F5F1EB]" : "text-[#9C9387] hover:text-[#E7DFD3]"
                }`}
              >
                {label}
                {active && (
                  <span className="absolute left-3 right-3 -bottom-[11px] h-[2px] bg-gradient-to-r from-transparent via-[#E4B86A] to-transparent" />
                )}
              </button>
            );
          })}
        </nav>

        <div className="flex items-center gap-2">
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
      <main className="relative z-10 flex-1 overflow-y-auto">
        {!cfg ? (
          <div className="h-full flex items-center justify-center text-[#A39A8E] text-sm">
            Loading Jinx...
          </div>
        ) : tab === "play" ? (
          /* ART-FORWARD CINEMATIC HERO HUB */
          <div className="h-full flex flex-col justify-between px-9 py-7">
            {/* Top utility row over hero */}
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
              </div>

              <button
                onClick={handlePickHero}
                className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-full text-[11.5px] text-[#C8BFB3] hover:text-[#F5F1EB] bg-[#14120F]/70 border border-[#F5E8D0]/12 hover:border-[#E4B86A]/40 backdrop-blur-md transition-colors cursor-pointer"
              >
                <ImageIcon className="w-3.5 h-3.5 text-[#E4B86A]" />
                {heroUrl ? "Change Backdrop" : "Set Hero Artwork"}
              </button>
            </div>

            {/* Bottom-anchored Cinematic Title + Play CTA + Profile Dock */}
            <div className="space-y-6">
              <div className="flex items-end justify-between gap-8">
                <div className="space-y-2.5 max-w-[600px]">
                  <div className="text-[11px] font-mono uppercase tracking-[0.22em] text-[#E4B86A]">
                    Jinx Runtime · {activeProfile.tag} · {cfg.settings.resolution === "default" ? "AUTO RES" : cfg.settings.resolution} · {cfg.settings.upscaler.toUpperCase()} · {cfg.settings.fpsCap === "menu" ? "MENU FPS" : `${cfg.settings.fpsCap} FPS`}
                  </div>
                  <h1 className="text-[46px] leading-[1.04] font-semibold tracking-tight text-[#F5F1EB]">
                    {activeProfile.name}
                  </h1>
                  <p className="text-[14px] text-[#B8AFA3] leading-relaxed">
                    {activeProfile.summary}
                  </p>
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

              {/* Horizontal Profile Dock */}
              <div className="grid grid-cols-6 gap-2.5 pt-2">
                {PROFILES.map((prof) => {
                  const selected = cfg.activeProfile === prof.id;
                  return (
                    <button
                      key={prof.id}
                      onClick={() => applyProfilePreset(prof.id)}
                      className={`text-left rounded-xl p-3.5 transition-all cursor-pointer backdrop-blur-xl ${
                        selected
                          ? "bg-[#231E18]/90 border border-[#E4B86A]/65 shadow-[0_8px_24px_-8px_rgba(228,184,106,0.3)]"
                          : "bg-[#14120F]/70 border border-[#F5E8D0]/[0.08] hover:border-[#F5E8D0]/22 hover:bg-[#1B1814]/80"
                      }`}
                    >
                      <div className="flex items-center justify-between gap-1">
                        <span
                          className={`text-[13px] font-semibold truncate ${
                            selected ? "text-[#F3D59B]" : "text-[#F5F1EB]"
                          }`}
                        >
                          {prof.name}
                        </span>
                      </div>
                      <div className="text-[10.5px] font-mono text-[#8E8579] mt-1">
                        {prof.vram}
                      </div>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        ) : tab === "configure" ? (
          /* DEEP RUNTIME CONFIGURATOR */
          <div className="max-w-[980px] mx-auto px-8 py-6 space-y-5">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-xl font-semibold text-[#F5F1EB]">Runtime Configurator</h2>
                <p className="text-[12.5px] text-[#A39A8E]">
                  Stored in jinx.json and translated cleanly to runtime flags & LARP_* variables at launch.
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-1 p-1 rounded-xl bg-[#14120F]/90 border border-[#F5E8D0]/10">
                {(
                  [
                    ["startup", "Startup & DLC", Sparkles],
                    ["display", "Display", Monitor],
                    ["visuals", "RT & Visuals", Sun],
                    ["ingame", "In-Game", SlidersHorizontal],
                    ["input", "Input & Audio", Gamepad2],
                    ["keybinds", "Keybinds", Keyboard],
                    ["memory", "Perf & Env", ShieldCheck],
                  ] as [ConfigSection, string, typeof Monitor][]
                ).map(([sec, label, Icon]) => (
                  <button
                    key={sec}
                    onClick={() => setCfgSec(sec)}
                    className={`flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-[11.5px] font-medium transition-colors cursor-pointer ${
                      cfgSec === sec
                        ? "bg-[#E4B86A] text-[#0B0A09]"
                        : "text-[#A39A8E] hover:text-[#F5F1EB]"
                    }`}
                  >
                    <Icon className="w-3.5 h-3.5" />
                    {label}
                  </button>
                ))}
              </div>
            </div>

            {/* Custom User Presets Bar */}
            <div className="noir-panel rounded-2xl px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2 flex-wrap">
                <span className="text-[11px] uppercase tracking-wider text-[#A39A8E] flex items-center gap-1.5 mr-1">
                  <Bookmark className="w-3.5 h-3.5 text-[#E4B86A]" /> Presets
                </span>
                {(cfg.userPresets ?? []).length === 0 ? (
                  <span className="text-[12px] text-[#8E8579]">
                    Save your current configuration as a reusable preset.
                  </span>
                ) : (
                  (cfg.userPresets ?? []).map((pr) => (
                    <div
                      key={pr.name}
                      className="flex items-center gap-1 rounded-lg bg-[#0F0E0C] border border-[#F5E8D0]/12 pl-2.5 pr-1 py-1"
                    >
                      <button
                        type="button"
                        onClick={() => {
                          updateCfg((p) => ({
                            ...p,
                            activeProfile: pr.activeProfile,
                            settings: { ...p.settings, ...pr.settings },
                          }));
                          notify(`Loaded preset "${pr.name}"`);
                        }}
                        className="text-[12px] text-[#F3D59B] hover:underline cursor-pointer"
                      >
                        {pr.name}
                      </button>
                      <button
                        type="button"
                        title="Delete preset"
                        onClick={() => {
                          updateCfg((p) => ({
                            ...p,
                            userPresets: (p.userPresets ?? []).filter((x) => x.name !== pr.name),
                          }));
                          notify(`Deleted preset "${pr.name}"`);
                        }}
                        className="p-0.5 text-[#8E8579] hover:text-rose-300 cursor-pointer"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    </div>
                  ))
                )}
              </div>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  placeholder="New preset name..."
                  value={presetName}
                  onChange={(e) => setPresetName(e.target.value)}
                  className="w-40 px-2.5 py-1.5 rounded-lg bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[12px] text-[#F5F1EB]"
                />
                <button
                  type="button"
                  onClick={() => {
                    const name = presetName.trim();
                    if (!name) return;
                    updateCfg((p) => ({
                      ...p,
                      userPresets: [
                        ...(p.userPresets ?? []).filter((x) => x.name !== name),
                        {
                          name,
                          activeProfile: p.activeProfile,
                          settings: { ...p.settings, extraEnv: { ...p.settings.extraEnv } },
                        },
                      ],
                    }));
                    setPresetName("");
                    notify(`Saved preset "${name}"`);
                  }}
                  className="px-3 py-1.5 rounded-lg bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12px] font-medium cursor-pointer"
                >
                  Save Preset
                </button>
                {PROFILE_PRESETS[cfg.activeProfile] && (
                  <button
                    type="button"
                    onClick={() => applyProfilePreset(cfg.activeProfile)}
                    className="px-2.5 py-1.5 rounded-lg bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#D7CFC4] flex items-center gap-1 cursor-pointer"
                  >
                    <RotateCcw className="w-3 h-3 text-[#E4B86A]" />
                    Reset to {activeProfile.name}
                  </button>
                )}
              </div>
            </div>

            {cfgSec === "ingame" && (
              <GameSettingsPanel
                cfg={cfg}
                syncVersion={settingsSyncVer}
                notify={notify}
              />
            )}
            {cfgSec === "keybinds" && <ControlsPanel cfg={cfg} notify={notify} />}

            {cfgSec === "startup" && (
              <div className="space-y-4">
                <div className="noir-panel rounded-2xl p-6 space-y-5">
                  <div>
                    <h3 className="text-[14px] font-semibold">Boot, Logos & Startup Movies</h3>
                    <p className="text-[12px] text-[#A39A8E] mt-0.5">
                      Control boot logo skipping and Bink movie playback when launching the title.
                    </p>
                  </div>
                  <div className="divide-y divide-[#F5E8D0]/[0.06]">
                    <NoirToggle
                      checked={cfg.settings.skipToIis}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, skipToIis: v } }))
                      }
                      label="Skip Boot Logos & Legal Screens (-skipToIIS)"
                      hint="Jumps straight past startup logos to the title screen (recommended)"
                    />
                    <NoirToggle
                      checked={cfg.settings.screenOverlay}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, screenOverlay: v } }))
                      }
                      label="In-Game Performance & Settings Overlay (F9 / F10)"
                      hint="Disable to hide the runtime HUD and in-game settings menu"
                    />
                    <NoirToggle
                      checked={cfg.settings.vise}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, vise: v } }))
                      }
                      label="VISE Integration (LARP_VISE)"
                      hint="Enables VISE loader integration when present in bin\\mods"
                    />
                    <NoirToggle
                      checked={cfg.settings.firstPerson}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, firstPerson: v } }))
                      }
                      label="Start in First-Person View (F7)"
                      hint="Opt-in first-person camera on foot and driving (toggleable live with F7)"
                    />
                  </div>
                  <div className="pt-2 border-t border-[#F5E8D0]/[0.08]">
                    <label className="space-y-1.5 block max-w-md">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        Startup Movies / Bink Skip
                      </span>
                      <select
                        value={cfg.settings.movies}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, movies: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                      >
                        <option value="off">Play All Movies</option>
                        <option value="intro">Skip Intro Movie (Recommended)</option>
                        <option value="once">Skip Bink Movies Once (LARP_SKIP_BINK=1)</option>
                        <option value="all">Skip All Bink Movies (LARP_SKIP_BINK=all)</option>
                      </select>
                    </label>
                  </div>
                </div>

                <div className="noir-panel rounded-2xl p-6 space-y-4">
                  <div className="flex items-center justify-between">
                    <div>
                      <h3 className="text-[14px] font-semibold">Owned Add-Ons & DLC (LARP_OWNED)</h3>
                      <p className="text-[12px] text-[#A39A8E] mt-0.5">
                        Opt-in entitlements — only activates content already present in your game files.
                      </p>
                    </div>
                    <span className="text-[11px] font-mono px-2.5 py-1 rounded-full bg-[#E4B86A]/10 border border-[#E4B86A]/25 text-[#F3D59B]">
                      Opt-in
                    </span>
                  </div>
                  <div className="divide-y divide-[#F5E8D0]/[0.06]">
                    <NoirToggle
                      checked={cfg.settings.dlcUltimateEdition}
                      onChange={(v) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, dlcUltimateEdition: v },
                        }))
                      }
                      label="Ultimate Edition Add-On"
                      hint="Store ID: 9PN4LLBR8RCH"
                    />
                    <NoirToggle
                      checked={cfg.settings.dlcViceCityPack}
                      onChange={(v) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, dlcViceCityPack: v },
                        }))
                      }
                      label="Vice City Pack"
                      hint="Store ID: 9PLVSSH8849X"
                    />
                  </div>
                  <label className="space-y-1.5 block pt-2 border-t border-[#F5E8D0]/[0.08]">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Additional Store Product IDs (comma-separated)
                    </span>
                    <input
                      type="text"
                      placeholder="e.g. 9PN4LLBR8RCH, 9PLVSSH8849X"
                      value={cfg.settings.ownedAddons}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, ownedAddons: e.target.value },
                        }))
                      }
                      className="w-full px-3.5 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono text-[#F5F1EB]"
                    />
                  </label>
                </div>
              </div>
            )}

            {cfgSec === "display" && (
              <div className="noir-panel rounded-2xl p-6 space-y-5">
                <div className="grid grid-cols-3 gap-4">
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Resolution
                    </span>
                    <select
                      value={cfg.settings.resolution}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, resolution: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">Display Default</option>
                      <option value="monitor">Selected Monitor Native</option>
                      <option value="1280x720">1280 × 720 (720p)</option>
                      <option value="1664x936">1664 × 936 (936p)</option>
                      <option value="1920x1080">1920 × 1080 (1080p)</option>
                      <option value="2560x1440">2560 × 1440 (1440p)</option>
                      <option value="3440x1440">3440 × 1440 (Ultrawide)</option>
                      <option value="3840x2160">3840 × 2160 (4K)</option>
                      <option value="5120x1440">5120 × 1440 (Super UW)</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Display Mode
                    </span>
                    <select
                      value={cfg.settings.displayMode}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: {
                            ...p.settings,
                            displayMode: e.target.value,
                            borderless: e.target.value === "borderless",
                          },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="borderless">Borderless Fullscreen</option>
                      <option value="windowed">Windowed</option>
                      <option value="fullscreen">Exclusive Fullscreen</option>
                      <option value="default">In-Game Menu Default</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Target Monitor
                    </span>
                    <select
                      value={cfg.settings.monitor || "primary"}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, monitor: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="primary">Primary Display</option>
                      {monitors.map((m) => (
                        <option key={m.deviceName} value={m.deviceName}>
                          {m.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Frame Rate Cap
                    </span>
                    <select
                      value={cfg.settings.fpsCap}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, fpsCap: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="menu">In-Game Menu</option>
                      <option value="30">30 FPS</option>
                      <option value="40">40 FPS</option>
                      <option value="60">60 FPS</option>
                      <option value="120">120 FPS</option>
                      <option value="240">240 FPS</option>
                      <option value="unlimited">Unlimited</option>
                    </select>
                  </label>
                </div>

                <div className="grid grid-cols-3 gap-4">
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Upscaler
                    </span>
                    <select
                      value={cfg.settings.upscaler}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, upscaler: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">In-Game Menu Default</option>
                      <option value="dlss">NVIDIA DLSS</option>
                      <option value="dlss-rr">NVIDIA DLSS Ray Reconstruction</option>
                      <option value="fsr">AMD FSR</option>
                      <option value="xess">Intel XeSS</option>
                      <option value="off">Native (Off)</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Upscaler Mode
                    </span>
                    <select
                      value={cfg.settings.upscalerMode}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, upscalerMode: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">In-Game Menu Default</option>
                      <option value="native">Native AA (100%)</option>
                      <option value="ultra quality">Ultra Quality (77%)</option>
                      <option value="quality">Quality (67%)</option>
                      <option value="balanced">Balanced (58%)</option>
                      <option value="performance">Performance (50%)</option>
                      <option value="ultra performance">Ultra Performance (33%)</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      DLSS Preset
                    </span>
                    <select
                      value={cfg.settings.dlssPreset.toLowerCase()}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, dlssPreset: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="k">Preset K (Transformer — Recommended)</option>
                      <option value="j">Preset J (Transformer)</option>
                      <option value="e">Preset E</option>
                      <option value="d">Preset D</option>
                      <option value="c">Preset C</option>
                      <option value="default">Driver Default</option>
                    </select>
                  </label>
                </div>

                <div className="grid grid-cols-3 gap-4">
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Frame Generation
                    </span>
                    <select
                      value={cfg.settings.frameGen}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, frameGen: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="off">Off</option>
                      <option value="2x">2× Frame Generation</option>
                      <option value="3x">3× Multi-Frame Gen</option>
                      <option value="4x">4× Multi-Frame Gen</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Frame Generator
                    </span>
                    <select
                      value={cfg.settings.frameGenerator}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, frameGenerator: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">Auto</option>
                      <option value="dlss">NVIDIA DLSS FG</option>
                      <option value="fsr">AMD FSR FG</option>
                      <option value="mvfg">MVFG (Universal)</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      NVIDIA Reflex / Frame Warp
                    </span>
                    <select
                      value={cfg.settings.reflex}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, reflex: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">In-Game Menu Default</option>
                      <option value="off">Off</option>
                      <option value="on">Reflex On</option>
                      <option value="boost">Reflex On + Boost</option>
                    </select>
                  </label>
                </div>

                <div className="grid grid-cols-3 gap-4">
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      VSync
                    </span>
                    <select
                      value={cfg.settings.vsync}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, vsync: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">Default</option>
                      <option value="off">Force Off</option>
                      <option value="on">Force On</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Background FPS Cap
                    </span>
                    <select
                      value={cfg.settings.backgroundFps}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, backgroundFps: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="default">Default</option>
                      <option value="off">Uncapped in Background</option>
                      <option value="15">15 FPS</option>
                      <option value="30">30 FPS</option>
                      <option value="60">60 FPS</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Reflex 2 Frame Warp
                    </span>
                    <select
                      value={cfg.settings.reflex2}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, reflex2: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
                    >
                      <option value="off">Off</option>
                      <option value="native">Native Backend</option>
                      <option value="ngx">NGX Backend</option>
                    </select>
                  </label>
                </div>

                <div className="divide-y divide-[#F5E8D0]/[0.06]">
                  <NoirToggle
                    checked={cfg.settings.streamline}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, streamline: v } }))
                    }
                    label="NVIDIA Streamline Backend"
                    hint="Uses Streamline interposer for DLSS Frame Generation when installed"
                  />
                  <NoirToggle
                    checked={cfg.settings.hdr}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, hdr: v } }))
                    }
                    label="Native HDR10 Output"
                    hint="Zero performance overhead when disabled"
                  />
                </div>

                {cfg.settings.hdr && (
                  <div className="space-y-4 pt-3 border-t border-[#F5E8D0]/[0.08]">
                    <NoirToggle
                      checked={cfg.settings.hdrAuto}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, hdrAuto: v } }))
                      }
                      label="Auto-Toggle Windows HDR"
                      hint="Switches Windows HDR on for gameplay and restores it on exit"
                    />
                    <div className="grid grid-cols-3 gap-4">
                      <label className="space-y-1.5">
                        <span className="text-[12px] text-[#A39A8E]">
                          HDR Paper White ({cfg.settings.hdrPaperWhite} nits)
                        </span>
                        <input
                          type="range"
                          min={80}
                          max={400}
                          step={10}
                          value={cfg.settings.hdrPaperWhite}
                          onChange={(e) =>
                            updateCfg((p) => ({
                              ...p,
                              settings: { ...p.settings, hdrPaperWhite: Number(e.target.value) },
                            }))
                          }
                          className="w-full accent-[#E4B86A]"
                        />
                      </label>
                      <label className="space-y-1.5">
                        <span className="text-[12px] text-[#A39A8E]">HDR Peak Brightness</span>
                        <select
                          value={cfg.settings.hdrMaxNits}
                          onChange={(e) =>
                            updateCfg((p) => ({
                              ...p,
                              settings: { ...p.settings, hdrMaxNits: e.target.value },
                            }))
                          }
                          className="w-full px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                        >
                          <option value="display">Windows Display Peak</option>
                          <option value="400">400 nits</option>
                          <option value="600">600 nits</option>
                          <option value="800">800 nits</option>
                          <option value="1000">1000 nits</option>
                          <option value="1500">1500 nits</option>
                          <option value="2000">2000 nits</option>
                        </select>
                      </label>
                      <label className="space-y-1.5">
                        <span className="text-[12px] text-[#A39A8E]">HDR Tonemapper</span>
                        <select
                          value={cfg.settings.hdrTonemap}
                          onChange={(e) =>
                            updateCfg((p) => ({
                              ...p,
                              settings: { ...p.settings, hdrTonemap: e.target.value },
                            }))
                          }
                          className="w-full px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                        >
                          <option value="renodrt">RenoDRT (Recommended)</option>
                          <option value="renodx">RenoDX</option>
                          <option value="aces">ACES</option>
                          <option value="dice">DICE</option>
                          <option value="reinhard">Reinhard</option>
                          <option value="psychov">PsychoV</option>
                          <option value="game">Game Native</option>
                          <option value="off">Off</option>
                        </select>
                      </label>
                    </div>
                  </div>
                )}
              </div>
            )}

            {cfgSec === "visuals" && (
              <div className="noir-panel rounded-2xl p-6 space-y-5">
                <div className="grid grid-cols-3 gap-4">
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      RT Ultra Mode
                    </span>
                    <select
                      value={cfg.settings.rtUltra}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, rtUltra: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                    >
                      <option value="off">Off (Default)</option>
                      <option value="auto">Auto (Crisp)</option>
                      <option value="crisp">Crisp</option>
                      <option value="max">Max</option>
                      <option value="raw">Raw</option>
                      <option value="rr">Ray Reconstruction</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      Experimental RT Passes
                    </span>
                    <select
                      value={cfg.settings.rtExperimental}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, rtExperimental: e.target.value },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                    >
                      <option value="off">Off (Safe Default)</option>
                      <option value="default">Auto (&gt;8 GB NVIDIA)</option>
                      <option value="on">Force On</option>
                    </select>
                  </label>
                  <label className="space-y-1.5">
                    <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                      RT Q3 Probes
                    </span>
                    <select
                      value={cfg.settings.rtProbes}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, rtProbes: Number(e.target.value) },
                        }))
                      }
                      className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                    >
                      <option value={8}>8 Probes (Fastest)</option>
                      <option value={16}>16 Probes (Light)</option>
                      <option value={32}>32 Probes (Balanced)</option>
                    </select>
                  </label>
                </div>

                <div className="divide-y divide-[#F5E8D0]/[0.06]">
                  <NoirToggle
                    checked={cfg.settings.aniso16}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, aniso16: v } }))
                    }
                    label="16× Anisotropic Filtering"
                    hint="Crisper ground and road textures at oblique angles"
                  />
                  <NoirToggle
                    checked={cfg.settings.hairShadows}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, hairShadows: v } }))
                    }
                    label="Hair Tile Shadows"
                    hint="Keeps D3D12 hair shadow shader accuracy fix enabled"
                  />
                  <NoirToggle
                    checked={cfg.settings.weatherFix}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, weatherFix: v } }))
                    }
                    label="Weather & Atmosphere Fix"
                    hint="Keeps volumetric weather translation fixes enabled"
                  />
                  <NoirToggle
                    checked={cfg.settings.depthOfField}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, depthOfField: v } }))
                    }
                    label="Depth of Field"
                    hint="Disable to skip DoF post-process pipelines for sharper distant visuals"
                  />
                  <NoirToggle
                    checked={cfg.settings.darkEdges}
                    onChange={(v) =>
                      updateCfg((p) => ({ ...p, settings: { ...p.settings, darkEdges: v } }))
                    }
                    label="Screen Vignette (Dark Edges)"
                    hint="Disable to remove darkened corners in both SDR and HDR"
                  />
                </div>
                <div className="pt-2 border-t border-[#F5E8D0]/[0.08]">
                  <label className="space-y-1.5 block max-w-md">
                    <span className="text-[12px] text-[#A39A8E]">
                      View Distance / Object Detail Scale ({cfg.settings.viewDistance.toFixed(2)}×)
                    </span>
                    <input
                      type="range"
                      min={0.75}
                      max={1.5}
                      step={0.05}
                      value={cfg.settings.viewDistance}
                      onChange={(e) =>
                        updateCfg((p) => ({
                          ...p,
                          settings: { ...p.settings, viewDistance: Number(e.target.value) },
                        }))
                      }
                      className="w-full accent-[#E4B86A]"
                    />
                  </label>
                </div>
              </div>
            )}

            {cfgSec === "input" && (
              <div className="space-y-4">
                <div className="noir-panel rounded-2xl p-6 space-y-5">
                  <div className="grid grid-cols-3 gap-4">
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        Button Prompts
                      </span>
                      <select
                        value={cfg.settings.prompts === "kbm" ? "keys" : cfg.settings.prompts}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, prompts: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="auto">Auto-Detect</option>
                        <option value="xbox">Xbox</option>
                        <option value="playstation">PlayStation</option>
                        <option value="keys">Keyboard & Mouse</option>
                      </select>
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        DualSense Trigger Strength
                      </span>
                      <select
                        value={cfg.settings.dsTriggerStrength}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, dsTriggerStrength: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="strong">Strong</option>
                        <option value="medium">Medium</option>
                        <option value="weak">Weak</option>
                        <option value="off">Off</option>
                      </select>
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        Trigger Rumble Style
                      </span>
                      <select
                        value={cfg.settings.dsTriggerRumble}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, dsTriggerRumble: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="vibration">Vibration (Default)</option>
                        <option value="wall">Resistance Wall</option>
                      </select>
                    </label>
                  </div>
                  <div className="divide-y divide-[#F5E8D0]/[0.06]">
                    <NoirToggle
                      checked={cfg.settings.darnerMouse}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, darnerMouse: v } }))
                      }
                      label="Direct Mouse & Keyboard Mode (LARP_CONTROLS=mnk)"
                      hint="Forces native mouse/keyboard control profile at startup"
                    />
                    <NoirToggle
                      checked={cfg.settings.mouseConfine}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, mouseConfine: v } }))
                      }
                      label="Confine Mouse to Game Window"
                      hint="Prevents cursor from drifting onto secondary monitors"
                    />
                    <NoirToggle
                      checked={cfg.settings.dsTriggers}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, dsTriggers: v } }))
                      }
                      label="DualSense Adaptive Triggers"
                      hint="Enables native resistance effects on PS5 controllers"
                    />
                    <NoirToggle
                      checked={cfg.settings.dsHaptics}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, dsHaptics: v } }))
                      }
                      label="DualSense Haptics"
                      hint={`Gain: ${cfg.settings.dsHapticsGain} dB`}
                    />
                  </div>
                  {cfg.settings.dsHaptics && (
                    <label className="block space-y-1.5 pt-1">
                      <span className="text-[12px] text-[#A39A8E]">
                        Haptics Gain ({cfg.settings.dsHapticsGain} dB)
                      </span>
                      <input
                        type="range"
                        min={0}
                        max={40}
                        step={2}
                        value={cfg.settings.dsHapticsGain}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, dsHapticsGain: Number(e.target.value) },
                          }))
                        }
                        className="w-full accent-[#E4B86A]"
                      />
                    </label>
                  )}
                </div>

                <div className="noir-panel rounded-2xl p-6 space-y-4">
                  <h3 className="text-[14px] font-semibold">Audio Engine</h3>
                  <div className="grid grid-cols-2 gap-4">
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        WASAPI Audio Buffer
                      </span>
                      <select
                        value={cfg.settings.audioBuffer}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, audioBuffer: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="default">Default</option>
                        <option value="low">Low (40 ms)</option>
                        <option value="medium">Medium (80 ms)</option>
                        <option value="high">High (120 ms — Anti-Crackle)</option>
                      </select>
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        DualSense Lightbar
                      </span>
                      <select
                        value={cfg.settings.dsLightbar}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, dsLightbar: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="game">Game Controlled</option>
                        <option value="off">Off</option>
                        <option value="white">White</option>
                        <option value="blue">Blue</option>
                        <option value="amber">Amber</option>
                      </select>
                    </label>
                  </div>
                  <div className="divide-y divide-[#F5E8D0]/[0.06]">
                    <NoirToggle
                      checked={cfg.settings.audioPriority}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, audioPriority: v } }))
                      }
                      label="Audio Thread Priority Boost"
                      hint="Keeps audio decode & mixing above background shader compilation"
                    />
                    <NoirToggle
                      checked={cfg.settings.audioReverb}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, audioReverb: v } }))
                      }
                      label="Spatial Audio Reverb"
                      hint="Disable to reduce CPU audio DSP overhead"
                    />
                  </div>
                </div>
              </div>
            )}

            {cfgSec === "memory" && (
              <div className="space-y-4">
                <div className="noir-panel rounded-2xl p-6 space-y-4">
                  <div className="flex items-center justify-between">
                    <h3 className="text-[14px] font-semibold">Shader Compilation, CPU & Stability</h3>
                    <span className="text-[11px] font-mono px-2.5 py-1 rounded-full bg-[#E4B86A]/10 border border-[#E4B86A]/25 text-[#F3D59B]">
                      Engine Tuning
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-4">
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        Shader Compile Threads
                      </span>
                      <select
                        value={cfg.settings.compileThreads}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, compileThreads: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="default">Auto (RAM-Safe Default)</option>
                        <option value="low">Low (25% CPU)</option>
                        <option value="medium">Medium (50% CPU)</option>
                        <option value="6">6 Threads</option>
                        <option value="8">8 Threads</option>
                        <option value="high">High (75% CPU)</option>
                        <option value="max">Max (All Threads)</option>
                      </select>
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        CPU Core Policy
                      </span>
                      <select
                        value={cfg.settings.cpuCores}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, cpuCores: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="fast">Fast (Hybrid-Aware Default)</option>
                        <option value="free">Free (OS Scheduler)</option>
                        <option value="title">Title Default</option>
                      </select>
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
                        Pipeline Wait Budget
                      </span>
                      <select
                        value={cfg.settings.pipelineWait}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, pipelineWait: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="full">Full (Wait for Shaders)</option>
                        <option value="8">8 ms Max Wait</option>
                        <option value="16">16 ms Max Wait</option>
                        <option value="32">32 ms Max Wait</option>
                      </select>
                    </label>
                  </div>
                  <div className="divide-y divide-[#F5E8D0]/[0.06]">
                    <NoirToggle
                      checked={cfg.settings.nvapiCvv}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, nvapiCvv: v } }))
                      }
                      label="NVAPI CPU-Visible VRAM (LARP_CVV)"
                      hint="Opt-in for Resizable BAR NVIDIA GPUs on Windows 10 / pre-24H2"
                    />
                    <NoirToggle
                      checked={cfg.settings.gpuDebug}
                      onChange={(v) =>
                        updateCfg((p) => ({ ...p, settings: { ...p.settings, gpuDebug: v } }))
                      }
                      label="GPU Crash Diagnostics (D3D12 DRED)"
                      hint="Captures detailed GPU breadcrumb logs if a Device Removed crash occurs"
                    />
                  </div>
                </div>

                <div className="noir-panel rounded-2xl p-6 space-y-4">
                  <div className="flex items-center justify-between">
                    <h3 className="text-[14px] font-semibold">VRAM & Streaming Guardrails</h3>
                    <span className="text-[11px] font-mono px-2.5 py-1 rounded-full bg-emerald-500/10 border border-emerald-400/25 text-emerald-300">
                      6 GB Safe Floor: ≥ 2,576 MB
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-4">
                    <label className="space-y-1.5">
                      <span className="text-[12px] text-[#A39A8E]">Stream Budget (MB)</span>
                      <input
                        type="number"
                        placeholder="Auto (≥ 2576)"
                        value={cfg.settings.streamBudgetMb ?? ""}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: {
                              ...p.settings,
                              streamBudgetMb: e.target.value ? Number(e.target.value) : null,
                            },
                          }))
                        }
                        className="w-full px-3.5 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono"
                      />
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[12px] text-[#A39A8E]">Card VRAM Budget (MB)</span>
                      <input
                        type="number"
                        placeholder="Auto (detect)"
                        value={cfg.settings.cardBudgetMb ?? ""}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: {
                              ...p.settings,
                              cardBudgetMb: e.target.value ? Number(e.target.value) : null,
                            },
                          }))
                        }
                        className="w-full px-3.5 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] font-mono"
                      />
                    </label>
                    <label className="space-y-1.5">
                      <span className="text-[12px] text-[#A39A8E]">VRAM Cap (%)</span>
                      <select
                        value={cfg.settings.vramLimit}
                        onChange={(e) =>
                          updateCfg((p) => ({
                            ...p,
                            settings: { ...p.settings, vramLimit: e.target.value },
                          }))
                        }
                        className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                      >
                        <option value="menu">In-Game Menu</option>
                        <option value="off">Off</option>
                        <option value="90">90%</option>
                        <option value="85">85%</option>
                        <option value="80">80%</option>
                        <option value="75">75%</option>
                        <option value="70">70%</option>
                        <option value="65">65%</option>
                        <option value="60">60%</option>
                        <option value="55">55%</option>
                        <option value="50">50%</option>
                      </select>
                    </label>
                  </div>
                  {cfg.settings.streamBudgetMb !== null && cfg.settings.streamBudgetMb < 2576 && (
                    <div className="flex items-center gap-2 text-[12px] text-amber-300 bg-amber-500/10 border border-amber-400/30 rounded-xl px-3.5 py-2.5">
                      <AlertTriangle className="w-4 h-4 shrink-0" />
                      Stream budget below 2,576 MB can cause blurry streaming textures during driving on 6 GB GPUs.
                    </div>
                  )}
                </div>

                <div className="noir-panel rounded-2xl p-6 space-y-3">
                  <h3 className="text-[14px] font-semibold">Custom LARP_* Environment Overrides</h3>
                  <div className="flex gap-2">
                    <input
                      placeholder="LARP_..."
                      value={envKey}
                      onChange={(e) => setEnvKey(e.target.value)}
                      className="flex-1 px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[12.5px] font-mono"
                    />
                    <input
                      placeholder="Value"
                      value={envVal}
                      onChange={(e) => setEnvVal(e.target.value)}
                      className="w-40 px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[12.5px] font-mono"
                    />
                    <button
                      onClick={() => {
                        if (!envKey.trim()) return;
                        updateCfg((p) => ({
                          ...p,
                          settings: {
                            ...p.settings,
                            extraEnv: { ...p.settings.extraEnv, [envKey.trim()]: envVal.trim() },
                          },
                        }));
                        setEnvKey("");
                        setEnvVal("");
                      }}
                      className="px-4 py-2 rounded-xl bg-[#E4B86A]/20 border border-[#E4B86A]/45 text-[#F3D59B] hover:bg-[#E4B86A]/30 text-[12.5px] font-medium flex items-center gap-1.5 cursor-pointer"
                    >
                      <Plus className="w-3.5 h-3.5" /> Add
                    </button>
                  </div>
                  {Object.entries(cfg.settings.extraEnv).map(([k, v]) => (
                    <div
                      key={k}
                      className="flex items-center justify-between px-3.5 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08] font-mono text-[12px]"
                    >
                      <span>
                        <span className="text-[#E4B86A]">{k}</span>
                        <span className="text-[#787066]"> = </span>
                        <span>{v}</span>
                      </span>
                      <button
                        onClick={() =>
                          updateCfg((p) => {
                            const copy = { ...p.settings.extraEnv };
                            delete copy[k];
                            return { ...p, settings: { ...p.settings, extraEnv: copy } };
                          })
                        }
                        className="text-[#787066] hover:text-rose-400 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : tab === "telemetry" ? (
          /* INTERACTIVE TELEMETRY CHARTS & DIAGNOSTICS */
          <div className="max-w-[1040px] mx-auto px-8 py-6 space-y-5">
            <div className="flex items-center justify-between">
              <div>
                <h2 className="text-xl font-semibold text-[#F5F1EB]">
                  Session Telemetry & Diagnostics
                </h2>
                <p className="text-[12.5px] text-[#A39A8E]">
                  Hover any chart to inspect per-window measurements from{" "}
                  <span className="font-mono text-[#E4B86A]">play.log</span>.
                </p>
              </div>
              <button
                onClick={() => refreshData(cfg)}
                className="px-3.5 py-2 rounded-xl bg-[#1A1714] border border-[#F5E8D0]/12 hover:border-[#E4B86A]/45 text-[12px] text-[#E7DFD3] flex items-center gap-1.5 cursor-pointer"
              >
                <RefreshCw className="w-3.5 h-3.5 text-[#E4B86A]" /> Refresh Log
              </button>
            </div>

            {/* Interactive SVG Charts */}
            <div className="grid grid-cols-2 gap-4">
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

            {/* Maintenance Actions */}
            <div className="noir-panel rounded-2xl p-5 space-y-3.5">
              <div className="grid grid-cols-4 gap-3">
                <button
                  disabled={busy !== null}
                  onClick={() =>
                    runTool("NVIDIA Heap 2048 MB", () => invoke("run_nv_profile", { cfg, mb: 2048 }))
                  }
                  className="p-3.5 rounded-xl bg-[#14120F] border border-[#F5E8D0]/10 hover:border-[#E4B86A]/45 text-left cursor-pointer"
                >
                  <div className="flex items-center justify-between mb-2">
                    <Wrench className="w-4 h-4 text-[#E4B86A]" />
                    <span className="inline-flex items-center gap-1 text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                      <ShieldCheck className="w-3 h-3" /> ADMIN
                    </span>
                  </div>
                  <div className="text-[12.5px] font-medium">NV Heap · 2048 MB</div>
                  <div className="text-[11px] text-[#8E8579]">12 GB+ GPUs · Prompts UAC</div>
                </button>
                <button
                  disabled={busy !== null}
                  onClick={() =>
                    runTool("NVIDIA Heap 1024 MB", () => invoke("run_nv_profile", { cfg, mb: 1024 }))
                  }
                  className="p-3.5 rounded-xl bg-[#14120F] border border-[#F5E8D0]/10 hover:border-[#E4B86A]/45 text-left cursor-pointer"
                >
                  <div className="flex items-center justify-between mb-2">
                    <Wrench className="w-4 h-4 text-[#E4B86A]" />
                    <span className="inline-flex items-center gap-1 text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A]">
                      <ShieldCheck className="w-3 h-3" /> ADMIN
                    </span>
                  </div>
                  <div className="text-[12.5px] font-medium">NV Heap · 1024 MB</div>
                  <div className="text-[11px] text-[#8E8579]">6–8 GB GPUs · Prompts UAC</div>
                </button>
                <button
                  disabled={busy !== null}
                  onClick={() => runTool("Bundle Logs", () => invoke("run_zip_logs", { cfg }))}
                  className="p-3.5 rounded-xl bg-[#14120F] border border-[#F5E8D0]/10 hover:border-[#E4B86A]/45 text-left cursor-pointer"
                >
                  <FileArchive className="w-4 h-4 text-emerald-400 mb-2" />
                  <div className="text-[12.5px] font-medium">Zip Logs</div>
                  <div className="text-[11px] text-[#8E8579]">Anonymized bundle</div>
                </button>
                <button
                  disabled={busy !== null}
                  onClick={() =>
                    runTool("Clear Cache", () => invoke("clear_shader_cache", { cfg }), true)
                  }
                  className="p-3.5 rounded-xl bg-[#14120F] border border-[#F5E8D0]/10 hover:border-rose-400/45 text-left cursor-pointer"
                >
                  <Trash2 className="w-4 h-4 text-rose-400 mb-2" />
                  <div className="text-[12.5px] font-medium">
                    Clear Cache ({status?.cacheSizeMb.toFixed(0) ?? 0} MB)
                  </div>
                  <div className="text-[11px] text-[#8E8579]">Rebuild shaders</div>
                </button>
              </div>
              {consoleOut && (
                <pre className="p-3.5 rounded-xl bg-[#0A0908] border border-[#F5E8D0]/10 text-[11.5px] font-mono text-[#E4B86A] whitespace-pre-wrap max-h-32 overflow-y-auto">
                  {consoleOut}
                </pre>
              )}
            </div>

            <div className="noir-panel rounded-2xl p-5 space-y-2.5">
              <div className="flex items-center justify-between">
                <span className="text-[12px] uppercase tracking-wider text-[#A39A8E]">
                  play.log Tail
                </span>
                <button
                  onClick={() => invoke("open_folder", { cfg, kind: "logs" })}
                  className="text-[12px] text-[#E4B86A] hover:underline flex items-center gap-1 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" /> Open Logs Folder
                </button>
              </div>
              <pre className="p-3.5 rounded-xl bg-[#0A0908] border border-[#F5E8D0]/[0.08] text-[11px] font-mono text-[#B8AFA3] whitespace-pre-wrap max-h-48 overflow-y-auto leading-relaxed">
                {telemetry?.found
                  ? telemetry.tailLines.join("\n")
                  : "No play.log found yet."}
              </pre>
            </div>
          </div>
        ) : tab === "library" ? (
          <div className="max-w-[980px] mx-auto px-8 py-6 space-y-5">
            <div className="grid grid-cols-2 gap-5">
              <div className="noir-panel rounded-2xl p-6 space-y-4">
                <div className="flex items-center justify-between gap-2">
                  <h2 className="text-[15px] font-semibold">Save Backups ({backups.length})</h2>
                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={async () => {
                        try {
                          const picked = await invoke<string | null>("pick_folder", {
                            title: "Select folder containing saves (runtime root or data/)",
                          });
                          if (!picked) return;
                          const [list, msg] = await invoke<[SaveBackup[], string]>(
                            "import_saves_from_dir",
                            { cfg, sourceDir: picked }
                          );
                          setBackups(list);
                          notify(msg);
                        } catch (e) {
                          notify(String(e), "err");
                        }
                      }}
                      className="px-2.5 py-1.5 rounded-lg bg-[#1D1A16] hover:bg-[#27221D] border border-[#F5E8D0]/15 text-[12px] text-[#E7DFD3] flex items-center gap-1 cursor-pointer"
                    >
                      <Upload className="w-3.5 h-3.5 text-[#E4B86A]" /> Import
                    </button>
                    <button
                      onClick={async () => {
                        try {
                          const list = await invoke<SaveBackup[]>("create_save_backup", { cfg });
                          setBackups(list);
                          notify("Save snapshot created");
                        } catch (e) {
                          notify(String(e), "err");
                        }
                      }}
                      className="px-3 py-1.5 rounded-lg bg-[#E4B86A] text-[#0B0A09] text-[12px] font-semibold cursor-pointer"
                    >
                      + Backup
                    </button>
                  </div>
                </div>
                {backups.length === 0 ? (
                  <p className="text-[12.5px] text-[#8E8579] py-8 text-center">
                    No backups yet. Create a timestamped snapshot or import saves from another folder.
                  </p>
                ) : (
                  <div className="space-y-2 max-h-80 overflow-y-auto pr-1">
                    {backups.map((b) => (
                      <div
                        key={b.name}
                        className="flex items-center justify-between gap-2 px-3.5 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]"
                      >
                        <div className="min-w-0">
                          <div className="text-[12.5px] font-mono text-[#F5F1EB] truncate">
                            {b.name}
                          </div>
                          <div className="text-[11px] text-[#8E8579]">
                            {b.created} · {b.sizeMb.toFixed(1)} MB
                          </div>
                        </div>
                        <div className="flex items-center gap-1.5 shrink-0">
                          <button
                            title="Restore this backup (creates a safety snapshot of current saves first)"
                            onClick={async () => {
                              try {
                                const list = await invoke<SaveBackup[]>("restore_save_backup", {
                                  cfg,
                                  name: b.name,
                                });
                                setBackups(list);
                                notify(`Restored "${b.name}" (previous saves backed up)`);
                              } catch (e) {
                                notify(String(e), "err");
                              }
                            }}
                            className="px-2.5 py-1 rounded-lg bg-[#E4B86A]/15 hover:bg-[#E4B86A]/25 border border-[#E4B86A]/35 text-[#F3D59B] text-[11px] font-medium flex items-center gap-1 cursor-pointer"
                          >
                            <RotateCcw className="w-3 h-3" /> Restore
                          </button>
                          <button
                            title="Delete backup"
                            onClick={async () => {
                              try {
                                const list = await invoke<SaveBackup[]>("delete_save_backup", {
                                  cfg,
                                  name: b.name,
                                });
                                setBackups(list);
                                notify(`Deleted "${b.name}"`);
                              } catch (e) {
                                notify(String(e), "err");
                              }
                            }}
                            className="p-1.5 rounded-lg text-[#8E8579] hover:text-rose-300 hover:bg-rose-950/40 cursor-pointer"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        </div>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              <div className="noir-panel rounded-2xl p-6 space-y-4">
                <div className="flex items-center justify-between">
                  <h2 className="text-[15px] font-semibold">Mods ({mods.length})</h2>
                  <button
                    onClick={() => invoke("open_folder", { cfg, kind: "runtime" })}
                    className="text-[12px] text-[#E4B86A] hover:underline flex items-center gap-1 cursor-pointer"
                  >
                    <FolderOpen className="w-3.5 h-3.5" /> Open Folder
                  </button>
                </div>
                {mods.length === 0 ? (
                  <p className="text-[12.5px] text-[#8E8579] py-8 text-center">
                    No mods detected in bin\mods\.
                  </p>
                ) : (
                  <div className="space-y-2 max-h-80 overflow-y-auto">
                    {mods.map((m) => (
                      <div
                        key={m.name}
                        className="flex items-center justify-between px-3.5 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]"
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
                          className={`px-2.5 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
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

            <ScreenshotsPanel cfg={cfg} notify={notify} />
          </div>
        ) : (
          <div className="max-w-[880px] mx-auto px-8 py-6 space-y-5">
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
            />
            <div className="noir-panel rounded-2xl p-6 space-y-4">
              <h2 className="text-[16px] font-semibold">Directories & Build Identity</h2>
              {[
                { label: "Game Directory", key: "gameDir" as const, val: cfg.gameDir },
                { label: "Runtime Directory", key: "runtimeDir" as const, val: cfg.runtimeDir },
              ].map((row) => (
                <div
                  key={row.key}
                  className="flex items-center justify-between gap-4 p-4 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]"
                >
                  <div className="min-w-0">
                    <div className="text-[11.5px] uppercase tracking-wider text-[#8E8579]">
                      {row.label}
                    </div>
                    <div className="text-[13px] font-mono text-[#F5F1EB] truncate mt-0.5">
                      {row.val || "Not configured"}
                    </div>
                  </div>
                  <button
                    onClick={() => handlePickFolder(row.key)}
                    className="px-4 py-2 rounded-xl bg-[#1D1A16] hover:bg-[#27221D] border border-[#F5E8D0]/15 text-[12px] font-medium shrink-0 cursor-pointer"
                  >
                    Browse...
                  </button>
                </div>
              ))}

              <div className="grid grid-cols-2 gap-3 text-[12px] p-4 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]">
                <div>
                  <span className="text-[#8E8579]">CPU: </span>
                  <span>{status?.cpuName}</span>
                </div>
                <div>
                  <span className="text-[#8E8579]">Runtime SHA-256: </span>
                  <span className="font-mono text-[#E4B86A]">#{status?.runtimeSha256Short}</span>
                </div>
              </div>

              <div className="flex flex-wrap gap-2.5 pt-1">
                {[
                  { label: "Open Runtime", kind: "runtime" },
                  { label: "Open Game", kind: "game" },
                  { label: "Open Logs", kind: "logs" },
                  { label: "Open Config (jinx.json)", kind: "config" },
                ].map((b) => (
                  <button
                    key={b.kind}
                    onClick={() => invoke("open_folder", { cfg, kind: b.kind })}
                    className="px-3.5 py-2 rounded-xl bg-[#161411] hover:bg-[#1E1B17] border border-[#F5E8D0]/10 text-[12px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" />
                    {b.label}
                  </button>
                ))}
                {heroUrl && (
                  <button
                    onClick={() => updateCfg((p) => ({ ...p, heroImagePath: "" }), true)}
                    className="px-3.5 py-2 rounded-xl bg-[#161411] hover:bg-rose-950/50 border border-[#F5E8D0]/10 text-[12px] text-[#D7CFC4] cursor-pointer"
                  >
                    Reset Hero Backdrop
                  </button>
                )}
              </div>
            </div>

            {/* Third-Party Runtime Components Downloader */}
            <div className="noir-panel rounded-2xl p-6 space-y-4">
              <div className="flex items-center justify-between gap-4">
                <div>
                  <h2 className="text-[16px] font-semibold">Third-Party Runtime DLLs</h2>
                  <p className="text-[12px] text-[#A39A8E]">
                    Download official Microsoft, SDL3, NVIDIA, and AMD runtime DLLs directly from upstream, or import from an existing local folder.
                  </p>
                </div>
                <div className="flex items-center gap-2 shrink-0">
                  {missingRequiredDlls.length > 0 && (
                    <button
                      disabled={downloadingId !== null}
                      onClick={handleInstallRequired}
                      className="px-3.5 py-2 rounded-xl bg-[#E4B86A] text-[#0B0A09] text-[12px] font-semibold disabled:opacity-45 cursor-pointer"
                    >
                      Install Required
                    </button>
                  )}
                  <button
                    disabled={downloadingId !== null}
                    onClick={handleImportLocalDlls}
                    className="px-3.5 py-2 rounded-xl bg-[#1D1A16] hover:bg-[#27221D] border border-[#F5E8D0]/15 text-[12px] text-[#E7DFD3] disabled:opacity-45 cursor-pointer"
                  >
                    Import Local bin/
                  </button>
                </div>
              </div>

              <div className="space-y-2">
                {components.map((comp) => {
                  const isBusy = downloadingId === comp.id;
                  return (
                    <div
                      key={comp.id}
                      className="flex items-center justify-between gap-4 px-4 py-3 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-2">
                          <span className="text-[13px] font-medium text-[#F5F1EB]">
                            {comp.name}
                          </span>
                          <span
                            className={`text-[10px] font-mono px-1.5 py-0.5 rounded ${
                              comp.required
                                ? "bg-[#E4B86A]/15 text-[#E4B86A]"
                                : "bg-[#F5E8D0]/[0.06] text-[#8E8579]"
                            }`}
                          >
                            {comp.required ? "REQUIRED" : "OPTIONAL"}
                          </span>
                        </div>
                        <div className="text-[11.5px] font-mono text-[#8E8579] mt-0.5">
                          {comp.detail} · {comp.sourceLabel}
                        </div>
                      </div>
                      <div className="flex items-center gap-2.5 shrink-0">
                        <span
                          className={`text-[11.5px] font-medium ${
                            comp.installed ? "text-emerald-400" : "text-amber-300"
                          }`}
                        >
                          {comp.installed ? "Installed" : "Missing"}
                        </span>
                        <button
                          disabled={downloadingId !== null}
                          onClick={() => handleDownloadComponent(comp.id, comp.name)}
                          className="px-3 py-1.5 rounded-lg bg-[#1D1A16] hover:bg-[#2A251F] border border-[#F5E8D0]/15 text-[12px] text-[#F5F1EB] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
                        >
                          <Download className="w-3.5 h-3.5 text-[#E4B86A]" />
                          {isBusy ? "Downloading..." : comp.installed ? "Reinstall" : "Download"}
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        )}
      </main>

      {/* Floating Noir Toast */}
      {toast && (
        <div
          className={`fixed bottom-5 right-5 z-50 px-4 py-2.5 rounded-xl text-[12.5px] font-medium backdrop-blur-xl border shadow-2xl ${
            toast.kind === "err"
              ? "bg-rose-950/85 border-rose-400/40 text-rose-200"
              : "bg-[#1E1A14]/90 border-[#E4B86A]/45 text-[#F3D59B]"
          }`}
        >
          {toast.text}
        </div>
      )}
    </div>
  );
}
