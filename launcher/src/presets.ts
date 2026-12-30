import {
  BUILTIN_PRESETS,
  GameSettingsIni,
  JinxConfig,
  PresetVisualPayload,
  RuntimeSettings,
  UnifiedPreset,
} from "./types";

export const DEFAULT_RUNTIME_SETTINGS: RuntimeSettings = {
  engineMode: "classic",
  nativeNoMods: true,
  consoleTarget: "series-x",
  skipToIis: true,
  movies: "intro",
  dlcUltimateEdition: false,
  dlcViceCityPack: false,
  ownedAddons: "",
  screenOverlay: true,
  vise: true,
  keepAwake: true,
  firstPerson: false,
  firstPersonFov: "default",
  resolution: "default",
  monitor: "primary",
  displayMode: "borderless",
  fpsCap: "menu",
  vsync: "default",
  noTearing: "default",
  backgroundFps: "default",
  borderless: true,
  noLetterbox: false,
  upscaler: "default",
  upscalerMode: "default",
  upscalerSharpening: "default",
  sharpenMode: "cas",
  textureBias: "auto",
  mipBias: "off",
  dlssPreset: "default",
  rrMode: "default",
  rrPreset: "default",
  rrRtBlend: "auto",
  dlssRrMask: "bias",
  rrSanitizeColor: true,
  beerRr: "off",
  sunRr: true,
  streamline: true,
  frameGen: "off",
  frameGenerator: "default",
  fgCamera: "projection",
  fgHudless: "auto",
  fgTarget: "off",
  fgMinFps: "off",
  movieGate: false,
  pauseIdleSecs: "off",
  pauseIdleFps: "5",
  mfgUnlocker: false,
  reflex: "default",
  frameWarp: false,
  frameWarpBackend: "auto",
  frameWarpMaxDeg: 1.9,
  hdr: false,
  hdrAuto: true,
  hdrPaperWhite: 150,
  hdrMaxNits: "display",
  hdrTonemap: "renodrt",
  hdrBrightness: 1.0,
  rtUltra: "off",
  rtExperimental: "off",
  rtGiUltra: false,
  sunShadowsAboveMedium: false,
  rtProbes: 32,
  viewDistance: 1.0,
  aniso16: true,
  anisoLevel: "default",
  hairShadows: true,
  waterDisturberOrder: true,
  vrsMode: "safe",
  uiHalf: "default",
  weatherFix: true,
  weatherMode: "fix",
  weatherVariance: "high",
  rainFix: true,
  depthOfField: true,
  darkEdges: true,
  aimVignette: true,
  prompts: "auto",
  mixedInput: true,
  dsTouchpadMap: true,
  darnerMouse: false,
  mouseConfine: true,
  dsTriggers: true,
  dsHaptics: true,
  dsHapticsGain: 20,
  dsLightbar: "game",
  dsTriggerStrength: "strong",
  dsTriggerRumble: "vibration",
  dsPs5Feel: "auto",
  audioBuffer: "default",
  audioPriority: true,
  audioReverb: true,
  stereoAudio: false,
  compileThreads: "default",
  cpuCores: "fast",
  pipelineWait: "full",
  cardAwake: "default",
  dstorageLowIoPrio: false,
  tightCopies: false,
  vramLimit: "menu",
  vramMode: "auto",
  nvapiCvv: false,
  gpuDebug: false,
  streamBudgetMb: null,
  cardBudgetMb: null,
  extraEnv: {},
  disabledExtraEnv: {},
};

export const DEFAULT_GAME_SETTINGS: GameSettingsIni = {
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
  extraCvars: {},
};

export const DEFAULT_VISUAL_PAYLOAD: PresetVisualPayload = {
  consoleTarget: "series-x",
  rtUltra: "off",
  rtExperimental: "off",
  rtGiUltra: false,
  sunShadowsAboveMedium: false,
  rtProbes: 32,
  viewDistance: 1.0,
  aniso16: true,
  anisoLevel: "default",
  hairShadows: true,
  waterDisturberOrder: true,
  weatherFix: true,
  depthOfField: true,
  darkEdges: true,
  rrRtBlend: "auto",
  gameSettings: {},
};

/**
 * RuntimeSettings keys owned by Visual Presets (fork into Custom when edited).
 * Strictly console quality, RT tier, and LOD scale — bug fixes, weather taste,
 * camera post-FX, AF, UI-half VRAM savings, and DLSS-RR options stay locked to PC Rig.
 */
export const PRESET_VISUAL_RUNTIME_KEYS: (keyof RuntimeSettings)[] = [
  "consoleTarget",
  "rtUltra",
  "rtExperimental",
  "rtGiUltra",
  "sunShadowsAboveMedium",
  "rtProbes",
  "viewDistance",
];

/** Mapping between GameSettingsIni camelCase fields (preset-scoped) and settings.ini snake_case keys. */
export const VISUAL_GAME_KEY_MAP: [keyof GameSettingsIni, string][] = [
  ["motionBlur", "motion_blur"],
  ["motionBlurScale", "motion_blur_scale"],
  ["taa", "taa"],
  ["textureDetail", "texture_detail"],
  ["directionalShadowQuality", "directional_shadow_quality"],
  ["localShadowQuality", "local_shadow_quality"],
  ["globalIlluminationQuality", "global_illumination_quality"],
  ["lightingQuality", "lighting_quality"],
  ["reflectionQuality", "reflection_quality"],
  ["mirrorQuality", "mirror_quality"],
  ["particleQuality", "particle_quality"],
  ["subsurfaceScatterQuality", "subsurface_scatter_quality"],
];

/** GameSettingsIni fields owned by PC / Rig Preferences (untouched by presets). */
export const RIG_GAME_KEYS: (keyof GameSettingsIni)[] = [
  "hudPlacement",
  "hudScale",
  "exposure",
  "gamma",
  "language",
];

export const TAB_SETTING_KEYS: Record<
  "visuals" | "display" | "upscaling" | "world" | "startup" | "input" | "memory",
  (keyof RuntimeSettings)[]
> = {
  visuals: [
    "consoleTarget",
    "rtUltra",
    "rtExperimental",
    "rtGiUltra",
    "sunShadowsAboveMedium",
    "rtProbes",
    "viewDistance",
  ],
  display: [
    "resolution",
    "displayMode",
    "monitor",
    "fpsCap",
    "vsync",
    "noTearing",
    "backgroundFps",
    "noLetterbox",
    "hdr",
    "hdrAuto",
    "hdrPaperWhite",
    "hdrMaxNits",
    "hdrTonemap",
    "hdrBrightness",
  ],
  upscaling: [
    "upscaler",
    "upscalerMode",
    "dlssPreset",
    "upscalerSharpening",
    "sharpenMode",
    "textureBias",
    "mipBias",
    "rrPreset",
    "rrMode",
    "rrRtBlend",
    "dlssRrMask",
    "rrSanitizeColor",
    "beerRr",
    "sunRr",
    "frameGen",
    "frameGenerator",
    "reflex",
    "fgCamera",
    "fgTarget",
    "fgMinFps",
    "fgHudless",
    "movieGate",
    "pauseIdleSecs",
    "pauseIdleFps",
    "streamline",
    "mfgUnlocker",
    "frameWarp",
    "frameWarpBackend",
    "frameWarpMaxDeg",
  ],
  world: [
    "vrsMode",
    "anisoLevel",
    "hairShadows",
    "waterDisturberOrder",
    "weatherMode",
    "weatherVariance",
    "rainFix",
    "depthOfField",
    "darkEdges",
    "aimVignette",
  ],
  startup: [
    "skipToIis",
    "movies",
    "screenOverlay",
    "vise",
    "keepAwake",
    "firstPerson",
    "firstPersonFov",
    "dlcUltimateEdition",
    "dlcViceCityPack",
    "ownedAddons",
  ],
  input: [
    "prompts",
    "mixedInput",
    "dsTouchpadMap",
    "darnerMouse",
    "mouseConfine",
    "dsTriggers",
    "dsTriggerStrength",
    "dsTriggerRumble",
    "dsHaptics",
    "dsHapticsGain",
    "dsLightbar",
    "dsPs5Feel",
    "audioBuffer",
    "audioPriority",
    "audioReverb",
    "stereoAudio",
  ],
  memory: [
    "compileThreads",
    "cpuCores",
    "pipelineWait",
    "cardAwake",
    "dstorageLowIoPrio",
    "tightCopies",
    "uiHalf",
    "vramLimit",
    "nvapiCvv",
    "gpuDebug",
    "streamBudgetMb",
    "vramMode",
    "cardBudgetMb",
    "extraEnv",
  ],
};

export function normVal(v: unknown): string {
  if (v === null || v === undefined) return "";
  if (typeof v === "number") return Number.isInteger(v) ? String(v) : v.toFixed(2);
  if (typeof v === "string") return v.trim().toLowerCase();
  return String(v);
}

/** Canonicalizes alias values (like "default" vs "off") so UI modified dots & badges never disagree. */
function canonicalSettingVal(key: keyof RuntimeSettings, v: unknown): string {
  const n = normVal(v);
  switch (key) {
    case "displayMode":
      return n === "default" || n === "" ? "borderless" : n;
    case "fpsCap":
      if (n === "0") return "unlimited";
      if (n === "default" || n === "") return "menu";
      return n;
    case "vsync":
    case "upscalerSharpening":
    case "frameGen":
      return n === "off" || n === "" ? "default" : n;
    case "noTearing":
      return n === "off" || n === "" ? "default" : n;
    case "backgroundFps":
      return n === "off" || n === "0" || n === "" ? "default" : n;
    case "upscaler":
      return n === "native" ? "off" : n;
    case "rrRtBlend":
      return n === "off" || n === "" ? "auto" : n;
    case "reflex":
      return n === "on" || n === "" ? "default" : n;
    case "fgHudless":
      return n === "on" || n === "" ? "auto" : n;
    case "audioBuffer":
      if (n === "40") return "low";
      if (n === "80") return "medium";
      if (n === "120") return "high";
      return n || "default";
    case "cardAwake":
      return n === "0" ? "off" : n || "default";
    case "vrsMode":
      if (n === "0" || n === "false" || n === "no") return "off";
      if (n === "steady") return "2x1";
      if (n === "1" || n === "on" || n === "default" || n === "") return "safe";
      return n;
    case "uiHalf":
      if (n === "0") return "off";
      if (n === "1") return "on";
      return n || "default";
    case "vramLimit":
      if (n === "default" || n === "") return "menu";
      return n.endsWith("%") ? n.slice(0, -1) : n;
    case "vramMode":
      if (n === "balanced" || n === "tight" || n === "relaxed") return n;
      return "auto";
    case "prompts":
      return n === "kbm" ? "keys" : n || "auto";
    default:
      return n;
  }
}

export function canonicalGameVal(key: keyof GameSettingsIni, v: unknown): string {
  const n = normVal(v);
  switch (key) {
    case "textureDetail":
      return n === "full" || n === "" ? "default" : n;
    case "hudPlacement":
      return n === "centered" || n === "" ? "default" : n;
    case "hudScale":
      return n === "100%" || n === "" ? "default" : n;
    case "exposure":
      return n === "0.0" || n === "0" || n === "+0.0" || n === "" ? "default" : n;
    case "gamma":
      return n === "15" || n === "" ? "default" : n;
    default:
      return n || "default";
  }
}

export function isSettingDifferent<K extends keyof RuntimeSettings>(
  current: RuntimeSettings,
  baseline: RuntimeSettings,
  key: K
): boolean {
  if (key === "extraEnv") {
    const a = current.extraEnv ?? {};
    const b = baseline.extraEnv ?? {};
    const keysA = Object.keys(a);
    const keysB = Object.keys(b);
    if (keysA.length !== keysB.length) return true;
    return keysA.some((k) => a[k] !== b[k]);
  }
  if (key === "anisoLevel") {
    const effA =
      !current.anisoLevel || current.anisoLevel === "default"
        ? current.aniso16
          ? "default"
          : "off"
        : normVal(current.anisoLevel);
    const effB =
      !baseline.anisoLevel || baseline.anisoLevel === "default"
        ? baseline.aniso16
          ? "default"
          : "off"
        : normVal(baseline.anisoLevel);
    return effA !== effB;
  }
  return canonicalSettingVal(key, current[key]) !== canonicalSettingVal(key, baseline[key]);
}

export function getAllPresets(cfg: JinxConfig): UnifiedPreset[] {
  const overrides = cfg.presetOverrides ?? {};
  const renames = cfg.presetRenames ?? {};
  const builtins: UnifiedPreset[] = BUILTIN_PRESETS.map((b) => {
    const ov = overrides[b.id];
    const renamed = renames[b.id];
    return {
      id: b.id,
      name: renamed && renamed.trim() ? renamed.trim() : b.name,
      tag: b.tag,
      summary: b.summary,
      vram: b.vram,
      isBuiltin: true,
      isEdited: Boolean(ov || (renamed && renamed.trim() && renamed.trim() !== b.name)),
      visuals: ov ?? b.visuals,
    };
  });

  const users: UnifiedPreset[] = (cfg.userPresets ?? []).map((u) => {
    const id = u.id && u.id.trim() ? u.id : `user:${slugifyPresetId(u.name)}`;
    const visuals: PresetVisualPayload = u.visuals
      ? { ...DEFAULT_VISUAL_PAYLOAD, ...u.visuals, gameSettings: { ...(u.visuals.gameSettings ?? {}) } }
      : u.settings
        ? {
            consoleTarget: u.settings.consoleTarget ?? "series-x",
            rtUltra: u.settings.rtUltra ?? "off",
            rtExperimental: u.settings.rtExperimental ?? "off",
            rtGiUltra: u.settings.rtGiUltra ?? false,
            sunShadowsAboveMedium: u.settings.sunShadowsAboveMedium ?? false,
            rtProbes: u.settings.rtProbes ?? 32,
            viewDistance: u.settings.viewDistance ?? 1.0,
            aniso16: u.settings.aniso16 ?? true,
            anisoLevel: u.settings.anisoLevel ?? "default",
            hairShadows: u.settings.hairShadows ?? true,
            waterDisturberOrder: u.settings.waterDisturberOrder ?? true,
            weatherFix: u.settings.weatherFix ?? true,
            depthOfField: u.settings.depthOfField ?? true,
            darkEdges: u.settings.darkEdges ?? true,
            rrRtBlend: u.settings.rrRtBlend ?? "auto",
            gameSettings: {},
          }
        : { ...DEFAULT_VISUAL_PAYLOAD };
    return {
      id,
      name: u.name,
      tag: u.tag || "USER",
      summary: u.summary || "Custom visual & console preset.",
      vram: u.vram || "Custom",
      isBuiltin: false,
      isEdited: false,
      visuals,
    };
  });

  const combined = [...builtins, ...users];
  const order = cfg.presetOrder ?? [];
  if (order.length === 0) return combined;
  const rank = new Map(order.map((id, idx) => [id, idx]));
  return combined.sort((a, b) => {
    const ra = rank.has(a.id) ? rank.get(a.id)! : 9999;
    const rb = rank.has(b.id) ? rank.get(b.id)! : 9999;
    return ra - rb;
  });
}

export function slugifyPresetId(name: string): string {
  return (
    name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "") || "preset"
  );
}

export function findPresetById(cfg: JinxConfig, id: string): UnifiedPreset | undefined {
  return getAllPresets(cfg).find((p) => p.id === id);
}

export function getPresetBaselineSettings(cfg: JinxConfig, profileId: string): RuntimeSettings {
  const baseId = profileId === "custom" ? (cfg.customBaseProfile ?? "series-x") : profileId;
  const preset = findPresetById(cfg, baseId);
  if (!preset) return { ...DEFAULT_RUNTIME_SETTINGS };
  const v = preset.visuals;
  return {
    ...DEFAULT_RUNTIME_SETTINGS,
    consoleTarget: v.consoleTarget,
    rtUltra: v.rtUltra,
    rtExperimental: v.rtExperimental,
    rtGiUltra: v.rtGiUltra,
    sunShadowsAboveMedium: v.sunShadowsAboveMedium,
    rtProbes: v.rtProbes,
    viewDistance: v.viewDistance,
  };
}

export function getPresetBaselineGameSettings(cfg: JinxConfig, profileId: string): GameSettingsIni {
  const baseId = profileId === "custom" ? (cfg.customBaseProfile ?? "series-x") : profileId;
  const preset = findPresetById(cfg, baseId);
  const gs: GameSettingsIni = { ...DEFAULT_GAME_SETTINGS, extraCvars: {} };
  if (!preset) return gs;

  const namedSnake = new Set(VISUAL_GAME_KEY_MAP.map(([, snake]) => snake));
  for (const [camel, snake] of VISUAL_GAME_KEY_MAP) {
    const val = preset.visuals.gameSettings[snake];
    if (val) {
      (gs as unknown as Record<string, unknown>)[camel] = val;
    }
  }
  for (const [k, v] of Object.entries(preset.visuals.gameSettings ?? {})) {
    const klc = k.toLowerCase();
    if (!namedSnake.has(klc) && v.toLowerCase() !== "default") {
      gs.extraCvars[klc] = v;
    }
  }
  return gs;
}

export function extractVisualsFromState(
  settings: RuntimeSettings,
  gs: GameSettingsIni
): PresetVisualPayload {
  const gameSettings: Record<string, string> = {};
  for (const [camel, snake] of VISUAL_GAME_KEY_MAP) {
    const val = String(gs[camel] ?? "default").trim();
    if (val && val.toLowerCase() !== "default") {
      gameSettings[snake] = val;
    }
  }
  for (const [k, v] of Object.entries(gs.extraCvars ?? {})) {
    const klc = k.trim().toLowerCase();
    const val = v.trim();
    if (klc && val && val.toLowerCase() !== "default") {
      gameSettings[klc] = val;
    }
  }
  return {
    consoleTarget: settings.consoleTarget || "series-x",
    rtUltra: settings.rtUltra,
    rtExperimental: settings.rtExperimental,
    rtGiUltra: settings.rtGiUltra,
    sunShadowsAboveMedium: settings.sunShadowsAboveMedium,
    rtProbes: settings.rtProbes,
    viewDistance: settings.viewDistance,
    aniso16: settings.aniso16,
    anisoLevel: settings.anisoLevel || "default",
    hairShadows: settings.hairShadows,
    waterDisturberOrder: settings.waterDisturberOrder,
    weatherFix: settings.weatherFix,
    depthOfField: settings.depthOfField,
    darkEdges: settings.darkEdges,
    rrRtBlend: settings.rrRtBlend,
    gameSettings,
  };
}

/**
 * Applies ONLY Console Target, RT, LOD, and Engine Quality cvars from a preset.
 * Leaves ALL PC / Rig Preferences (display, upscaler, FG, HDR, world/weather, fixes, post-FX taste, input, audio, perf, HUD) untouched!
 */
export function applyVisualsToState(
  currentSettings: RuntimeSettings,
  currentGs: GameSettingsIni,
  visuals: PresetVisualPayload
): {
  nextSettings: RuntimeSettings;
  nextGs: GameSettingsIni;
  resetExtraKeys: string[];
} {
  const nextSettings: RuntimeSettings = {
    ...currentSettings,
    consoleTarget: visuals.consoleTarget || "series-x",
    rtUltra: visuals.rtUltra ?? "off",
    rtExperimental: visuals.rtExperimental ?? "off",
    rtGiUltra: visuals.rtGiUltra ?? false,
    sunShadowsAboveMedium: visuals.sunShadowsAboveMedium ?? false,
    rtProbes: visuals.rtProbes ?? 32,
    viewDistance: visuals.viewDistance ?? 1.0,
  };

  const nextGs: GameSettingsIni = {
    ...currentGs,
    extraCvars: {},
  };

  const namedSnake = new Set(VISUAL_GAME_KEY_MAP.map(([, snake]) => snake));
  for (const [camel, snake] of VISUAL_GAME_KEY_MAP) {
    const val = visuals.gameSettings?.[snake];
    (nextGs as unknown as Record<string, unknown>)[camel] = val && val.trim() ? val.trim() : "default";
  }

  for (const [k, v] of Object.entries(visuals.gameSettings ?? {})) {
    const klc = k.trim().toLowerCase();
    if (!namedSnake.has(klc) && v && v.trim().toLowerCase() !== "default") {
      nextGs.extraCvars[klc] = v.trim();
    }
  }

  const prevExtraKeys = Object.keys(currentGs.extraCvars ?? {});
  const resetExtraKeys = prevExtraKeys.filter((k) => !(k in nextGs.extraCvars));

  return { nextSettings, nextGs, resetExtraKeys };
}

export interface DirtyDiffSummary {
  visualCount: number;
  rigCount: number;
  total: number;
}

export function computeDirtyDiff(
  draftSettings: RuntimeSettings,
  savedSettings: RuntimeSettings,
  draftGs: GameSettingsIni,
  savedGs: GameSettingsIni
): DirtyDiffSummary {
  let visualCount = 0;
  let rigCount = 0;

  const visualSet = new Set<keyof RuntimeSettings>(PRESET_VISUAL_RUNTIME_KEYS);
  // Mirror booleans kept for backwards-compatible jinx.json serialization;
  // their primary controls (displayMode, weatherMode, anisoLevel) already account for diffs.
  const mirrorKeys = new Set<keyof RuntimeSettings>(["borderless", "weatherFix", "aniso16"]);
  for (const key of Object.keys(DEFAULT_RUNTIME_SETTINGS) as (keyof RuntimeSettings)[]) {
    if (mirrorKeys.has(key)) continue;
    if (isSettingDifferent(draftSettings, savedSettings, key)) {
      if (visualSet.has(key)) visualCount++;
      else rigCount++;
    }
  }

  for (const [camel] of VISUAL_GAME_KEY_MAP) {
    if (canonicalGameVal(camel, draftGs[camel]) !== canonicalGameVal(camel, savedGs[camel])) {
      visualCount++;
    }
  }

  const allExtraKeys = new Set([
    ...Object.keys(draftGs.extraCvars ?? {}),
    ...Object.keys(savedGs.extraCvars ?? {}),
  ]);
  for (const k of allExtraKeys) {
    if (normVal(draftGs.extraCvars?.[k] ?? "default") !== normVal(savedGs.extraCvars?.[k] ?? "default")) {
      visualCount++;
    }
  }

  for (const key of RIG_GAME_KEYS) {
    if (canonicalGameVal(key, draftGs[key]) !== canonicalGameVal(key, savedGs[key])) {
      rigCount++;
    }
  }

  return { visualCount, rigCount, total: visualCount + rigCount };
}

export interface SectionModifiedCounts {
  visuals: number;
  ingame: number;
  display: number;
  upscaling: number;
  world: number;
  startup: number;
  input: number;
  keybinds: number;
  memory: number;
  total: number;
}

export function computeModifiedCounts(
  cfg: JinxConfig,
  draftSettings: RuntimeSettings,
  draftGs: GameSettingsIni
): SectionModifiedCounts {
  const baseSettings = getPresetBaselineSettings(cfg, cfg.activeProfile);
  const baseGs = getPresetBaselineGameSettings(cfg, cfg.activeProfile);

  const count = (keys: (keyof RuntimeSettings)[]) =>
    keys.filter((k) => isSettingDifferent(draftSettings, baseSettings, k)).length;

  let ingame = 0;
  for (const [camel] of VISUAL_GAME_KEY_MAP) {
    if (canonicalGameVal(camel, draftGs[camel]) !== canonicalGameVal(camel, baseGs[camel])) ingame++;
  }
  const extraKeys = new Set([
    ...Object.keys(draftGs.extraCvars ?? {}),
    ...Object.keys(baseGs.extraCvars ?? {}),
  ]);
  for (const k of extraKeys) {
    if (normVal(draftGs.extraCvars?.[k] ?? "default") !== normVal(baseGs.extraCvars?.[k] ?? "default")) {
      ingame++;
    }
  }

  let rigGameCount = 0;
  for (const k of RIG_GAME_KEYS) {
    if (canonicalGameVal(k, draftGs[k]) !== canonicalGameVal(k, baseGs[k])) rigGameCount++;
  }

  const visuals = count(TAB_SETTING_KEYS.visuals);
  const display = count(TAB_SETTING_KEYS.display);
  const upscaling = count(TAB_SETTING_KEYS.upscaling);
  const world = count(TAB_SETTING_KEYS.world) + rigGameCount;
  const startup = count(TAB_SETTING_KEYS.startup);
  const input = count(TAB_SETTING_KEYS.input);
  const memory = count(TAB_SETTING_KEYS.memory);

  return {
    visuals,
    ingame,
    display,
    upscaling,
    world,
    startup,
    input,
    keybinds: 0,
    memory,
    total: visuals + ingame + display + upscaling + world + startup + input + memory,
  };
}
