import { GameSettingsIni, JinxConfig, PROFILE_PRESETS, RuntimeSettings } from "./types";

export const DEFAULT_RUNTIME_SETTINGS: RuntimeSettings = {
  skipToIis: true,
  movies: "intro",
  dlcUltimateEdition: false,
  dlcViceCityPack: false,
  ownedAddons: "",
  screenOverlay: true,
  vise: true,
  firstPerson: false,
  resolution: "default",
  monitor: "primary",
  displayMode: "borderless",
  fpsCap: "menu",
  vsync: "default",
  noTearing: "default",
  backgroundFps: "default",
  borderless: true,
  upscaler: "default",
  upscalerMode: "default",
  upscalerSharpening: "default",
  textureBias: "auto",
  dlssPreset: "default",
  rrMode: "default",
  rrPreset: "default",
  rrRtBlend: "auto",
  streamline: true,
  frameGen: "off",
  frameGenerator: "default",
  fgHudless: "auto",
  fgTarget: "off",
  fgMinFps: "off",
  mfgUnlocker: false,
  reflex: "default",
  frameWarp: false,
  hdr: false,
  hdrAuto: true,
  hdrPaperWhite: 150,
  hdrMaxNits: "display",
  hdrTonemap: "renodrt",
  rtUltra: "off",
  rtExperimental: "off",
  rtProbes: 32,
  viewDistance: 1.0,
  aniso16: true,
  hairShadows: true,
  weatherFix: true,
  depthOfField: true,
  darkEdges: true,
  prompts: "auto",
  darnerMouse: false,
  mouseConfine: true,
  dsTriggers: true,
  dsHaptics: true,
  dsHapticsGain: 20,
  dsLightbar: "game",
  dsTriggerStrength: "strong",
  dsTriggerRumble: "vibration",
  audioBuffer: "default",
  audioPriority: true,
  audioReverb: true,
  compileThreads: "default",
  cpuCores: "fast",
  pipelineWait: "full",
  vramLimit: "menu",
  nvapiCvv: false,
  gpuDebug: false,
  streamBudgetMb: null,
  cardBudgetMb: null,
  extraEnv: {},
};

export function getProfileBaseline(profileId: string): RuntimeSettings {
  const preset = PROFILE_PRESETS[profileId];
  return preset
    ? { ...DEFAULT_RUNTIME_SETTINGS, ...preset.settings }
    : { ...DEFAULT_RUNTIME_SETTINGS };
}

export function getGameSettingsBaseline(profileId: string): GameSettingsIni {
  const base: GameSettingsIni = {
    found: true,
    filePath: "",
    motionBlur: "default",
    motionBlurScale: "default",
    taa: "default",
    textureDetail: "default",
    hudPlacement: "default",
    hudScale: "default",
    exposure: "default",
    gamma: "default",
    directionalShadowQuality: "default",
    localShadowQuality: "default",
    globalIlluminationQuality: "default",
    lightingQuality: "default",
    reflectionQuality: "default",
    mirrorQuality: "default",
    particleQuality: "default",
    subsurfaceScatterQuality: "default",
    language: "default",
  };
  const preset = PROFILE_PRESETS[profileId]?.gameSettings;
  return preset ? { ...base, ...preset } : base;
}

function normVal(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "number") return Number.isInteger(v) ? String(v) : v.toFixed(2);
  if (typeof v === "string") return v.trim().toLowerCase();
  return String(v);
}

export function isSettingDifferent<K extends keyof RuntimeSettings>(
  current: RuntimeSettings,
  baseline: RuntimeSettings,
  key: K
): boolean {
  if (key === "extraEnv") {
    return Object.keys(current.extraEnv ?? {}).length > 0;
  }
  return normVal(current[key]) !== normVal(baseline[key]);
}

export const TAB_SETTING_KEYS: Record<
  "startup" | "display" | "visuals" | "input" | "memory",
  (keyof RuntimeSettings)[]
> = {
  startup: [
    "skipToIis",
    "movies",
    "screenOverlay",
    "vise",
    "firstPerson",
    "dlcUltimateEdition",
    "dlcViceCityPack",
    "ownedAddons",
  ],
  display: [
    "resolution",
    "displayMode",
    "monitor",
    "fpsCap",
    "vsync",
    "noTearing",
    "backgroundFps",
    "hdr",
    "hdrAuto",
    "hdrPaperWhite",
    "hdrMaxNits",
    "hdrTonemap",
    "upscaler",
    "upscalerMode",
    "dlssPreset",
    "upscalerSharpening",
    "textureBias",
    "rrPreset",
    "rrMode",
    "rrRtBlend",
    "frameGen",
    "frameGenerator",
    "reflex",
    "fgTarget",
    "fgMinFps",
    "fgHudless",
    "streamline",
    "mfgUnlocker",
    "frameWarp",
  ],
  visuals: [
    "rtUltra",
    "rtExperimental",
    "rtProbes",
    "viewDistance",
    "aniso16",
    "hairShadows",
    "weatherFix",
    "depthOfField",
    "darkEdges",
  ],
  input: [
    "prompts",
    "darnerMouse",
    "mouseConfine",
    "dsTriggers",
    "dsTriggerStrength",
    "dsTriggerRumble",
    "dsHaptics",
    "dsHapticsGain",
    "dsLightbar",
    "audioBuffer",
    "audioPriority",
    "audioReverb",
  ],
  memory: [
    "compileThreads",
    "cpuCores",
    "pipelineWait",
    "vramLimit",
    "nvapiCvv",
    "gpuDebug",
    "streamBudgetMb",
    "cardBudgetMb",
    "extraEnv",
  ],
};

export interface TabModifiedCounts {
  startup: number;
  display: number;
  visuals: number;
  ingame: number;
  input: number;
  keybinds: number;
  memory: number;
  total: number;
}

export function computeModifiedCounts(
  cfg: JinxConfig,
  ingameModified: number
): TabModifiedCounts {
  const base = getProfileBaseline(cfg.activeProfile);
  const count = (keys: (keyof RuntimeSettings)[]) =>
    keys.filter((k) => isSettingDifferent(cfg.settings, base, k)).length;

  const startup = count(TAB_SETTING_KEYS.startup);
  const display = count(TAB_SETTING_KEYS.display);
  const visuals = count(TAB_SETTING_KEYS.visuals);
  const input = count(TAB_SETTING_KEYS.input);
  const memory = count(TAB_SETTING_KEYS.memory);
  return {
    startup,
    display,
    visuals,
    ingame: ingameModified,
    input,
    keybinds: 0,
    memory,
    total: startup + display + visuals + ingameModified + input + memory,
  };
}
