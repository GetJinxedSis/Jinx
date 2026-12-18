export interface RuntimeSettings {
  // Startup, Movies & DLC
  skipToIis: boolean;
  movies: string;
  dlcUltimateEdition: boolean;
  dlcViceCityPack: boolean;
  ownedAddons: string;
  screenOverlay: boolean;
  vise: boolean;
  firstPerson: boolean;
  // Display & Upscaling
  resolution: string;
  monitor: string;
  displayMode: string;
  fpsCap: string;
  vsync: string;
  noTearing: string;
  backgroundFps: string;
  borderless: boolean;
  upscaler: string;
  upscalerMode: string;
  upscalerSharpening: string;
  textureBias: string;
  dlssPreset: string;
  rrMode: string;
  rrPreset: string;
  rrRtBlend: string;
  streamline: boolean;
  frameGen: string;
  frameGenerator: string;
  fgHudless: string;
  fgTarget: string;
  fgMinFps: string;
  mfgUnlocker: boolean;
  reflex: string;
  frameWarp: boolean;
  hdr: boolean;
  hdrAuto: boolean;
  hdrPaperWhite: number;
  hdrMaxNits: string;
  hdrTonemap: string;
  // RT & Visuals
  rtUltra: string;
  rtExperimental: string;
  rtProbes: number;
  viewDistance: number;
  aniso16: boolean;
  hairShadows: boolean;
  weatherFix: boolean;
  depthOfField: boolean;
  darkEdges: boolean;
  // Input, Audio & DualSense
  prompts: string;
  darnerMouse: boolean;
  mouseConfine: boolean;
  dsTriggers: boolean;
  dsHaptics: boolean;
  dsHapticsGain: number;
  dsLightbar: string;
  dsTriggerStrength: string;
  dsTriggerRumble: string;
  audioBuffer: string;
  audioPriority: boolean;
  audioReverb: boolean;
  // Performance, Shader Compile, Budgets & Env
  compileThreads: string;
  cpuCores: string;
  pipelineWait: string;
  vramLimit: string;
  nvapiCvv: boolean;
  gpuDebug: boolean;
  streamBudgetMb: number | null;
  cardBudgetMb: number | null;
  extraEnv: Record<string, string>;
}

export interface UserPreset {
  name: string;
  activeProfile: string;
  settings: RuntimeSettings;
}

export interface JinxConfig {
  gameDir: string;
  runtimeDir: string;
  activeProfile: string;
  autoExitOnLaunch: boolean;
  heroImagePath: string;
  settings: RuntimeSettings;
  userPresets: UserPreset[];
}

export interface ScreenshotEntry {
  name: string;
  path: string;
  sizeKb: number;
  created: string;
  isHdr: boolean;
  dataUrl: string | null;
}

export interface SystemHealth {
  ramTotalGb: number;
  commitLimitGb: number;
  cacheFreeGb: number;
  nvShaderHeapMb: number | null;
  nvShaderHeapStatus: string;
  gameRunning: boolean;
  warnings: string[];
}

export interface MonitorInfo {
  deviceName: string;
  label: string;
  width: number;
  height: number;
  primary: boolean;
}

export interface GameSettingsIni {
  found: boolean;
  filePath: string;
  motionBlur: string;
  motionBlurScale: string;
  taa: string;
  textureDetail: string;
  hudPlacement: string;
  hudScale: string;
  exposure: string;
  gamma: string;
  directionalShadowQuality: string;
  localShadowQuality: string;
  globalIlluminationQuality: string;
  lightingQuality: string;
  reflectionQuality: string;
  mirrorQuality: string;
  particleQuality: string;
  subsurfaceScatterQuality: string;
  language: string;
}

export interface ControlsConfig {
  exists: boolean;
  filePath: string;
  profile: string;
  sensitivity: number;
  adsSensitivity: number;
  invertY: boolean;
  wheelInvert: boolean;
  vehicleAutoCenter: boolean;
  keyboardDriving: boolean;
  lmbMelee: boolean;
  flightMouse: boolean;
  bindings: Record<string, string>;
}

export interface SystemStatus {
  gameReady: boolean;
  runtimeReady: boolean;
  runtimeExeName: string;
  runtimeSizeBytes: number;
  runtimeSha256Short: string;
  cacheSizeMb: number;
  configPath: string;
  cpuName: string;
  gpuName: string;
}

export interface TelemetrySample {
  index: number;
  fps: number;
  gapMs: number;
  submitSpanMs: number | null;
  maxSubmitMs: number | null;
}

export interface TelemetrySummary {
  found: boolean;
  logPath: string;
  fpsEstimate: number | null;
  gapMs: number | null;
  submitSpanMs: number | null;
  maxSubmitMs: number | null;
  vramText: string | null;
  samples: TelemetrySample[];
  tailLines: string[];
}

export interface ModEntry {
  name: string;
  enabled: boolean;
  sizeKb: number;
}

export interface SaveBackup {
  name: string;
  created: string;
  sizeMb: number;
}

export interface RuntimeComponent {
  id: string;
  name: string;
  required: boolean;
  installed: boolean;
  sourceLabel: string;
  detail: string;
}

export interface ProfileDef {
  id: string;
  name: string;
  tag: string;
  summary: string;
  vram: string;
}

export const PROFILES: ProfileDef[] = [
  {
    id: "series-x",
    name: "Series X",
    tag: "SERIES-X",
    summary: "Balanced 4K-class console baseline with full asset streaming.",
    vram: "8–12 GB",
  },
  {
    id: "series-s",
    name: "Series S",
    tag: "SERIES-S",
    summary: "Lighter streaming profile tailored for tighter VRAM envelopes.",
    vram: "6–8 GB",
  },
  {
    id: "ps5-pro",
    name: "PS5 Pro",
    tag: "HQ · RT",
    summary: "High-fidelity target with enhanced ray tracing & draw distance.",
    vram: "10–16 GB",
  },
  {
    id: "low-end-6gb",
    name: "6 GB Laptop",
    tag: "6 GB SAFE",
    summary: "Tuned for 6 GB GPUs while preserving the 50% auto-stream floor.",
    vram: "6 GB",
  },
  {
    id: "high-end-pc",
    name: "High-End PC",
    tag: "MAX",
    summary: "Uncapped headroom for desktop 12 GB+ GPUs and high refresh rates.",
    vram: "12 GB+",
  },
  {
    id: "custom",
    name: "Custom",
    tag: "CUSTOM",
    summary: "Applies your custom VRAM budgets and LARP_* environment overrides.",
    vram: "Custom",
  },
];

export interface ProfilePresetBundle {
  settings: Partial<RuntimeSettings>;
  gameSettings?: Partial<GameSettingsIni>;
}

const DEFAULT_GAME_TIERS: Partial<GameSettingsIni> = {
  motionBlur: "default",
  textureDetail: "default",
  directionalShadowQuality: "default",
  localShadowQuality: "default",
  globalIlluminationQuality: "default",
  lightingQuality: "default",
  reflectionQuality: "default",
  mirrorQuality: "default",
  particleQuality: "default",
  subsurfaceScatterQuality: "default",
};

export const PROFILE_PRESETS: Record<string, ProfilePresetBundle> = {
  "series-x": {
    settings: {
      resolution: "2560x1440",
      fpsCap: "60",
      upscaler: "dlss",
      upscalerMode: "quality",
      dlssPreset: "k",
      streamline: true,
      frameGen: "2x",
      frameGenerator: "dlss",
      reflex: "boost",
      vramLimit: "off",
      rtUltra: "off",
      rtExperimental: "off",
      weatherFix: true,
      hairShadows: true,
      aniso16: true,
      streamBudgetMb: null,
      cardBudgetMb: null,
    },
    gameSettings: { ...DEFAULT_GAME_TIERS },
  },
  "series-s": {
    settings: {
      resolution: "2560x1440",
      fpsCap: "60",
      upscaler: "dlss",
      upscalerMode: "balanced",
      dlssPreset: "k",
      streamline: true,
      frameGen: "2x",
      frameGenerator: "dlss",
      reflex: "on",
      vramLimit: "off",
      rtUltra: "off",
      rtExperimental: "off",
      weatherFix: true,
      hairShadows: true,
      aniso16: true,
      streamBudgetMb: null,
      cardBudgetMb: null,
    },
    gameSettings: { ...DEFAULT_GAME_TIERS },
  },
  "ps5-pro": {
    settings: {
      movies: "off",
      screenOverlay: true,
      firstPerson: false,
      resolution: "default",
      monitor: "primary",
      fpsCap: "60",
      vsync: "default",
      noTearing: "default",
      backgroundFps: "default",
      upscaler: "dlss-rr",
      upscalerMode: "quality",
      upscalerSharpening: "off",
      textureBias: "default",
      dlssPreset: "default",
      rrMode: "quality",
      rrPreset: "default",
      rrRtBlend: "auto",
      streamline: true,
      frameGen: "default",
      frameGenerator: "dlss",
      fgHudless: "auto",
      fgTarget: "off",
      fgMinFps: "off",
      mfgUnlocker: false,
      reflex: "boost",
      frameWarp: false,
      hdr: false,
      hdrAuto: true,
      hdrPaperWhite: 150,
      hdrMaxNits: "display",
      hdrTonemap: "game",
      rtUltra: "off",
      rtExperimental: "default",
      rtProbes: 32,
      viewDistance: 1.0,
      weatherFix: true,
      hairShadows: true,
      aniso16: true,
      depthOfField: false,
      darkEdges: true,
      prompts: "auto",
      mouseConfine: true,
      dsHapticsGain: 8,
      dsLightbar: "game",
      dsTriggerStrength: "strong",
      dsTriggerRumble: "vibration",
      audioBuffer: "default",
      audioPriority: true,
      audioReverb: true,
      compileThreads: "default",
      cpuCores: "fast",
      pipelineWait: "full",
      vramLimit: "default",
      nvapiCvv: false,
      gpuDebug: false,
      streamBudgetMb: null,
      cardBudgetMb: null,
    },
    gameSettings: {
      ...DEFAULT_GAME_TIERS,
      motionBlur: "off",
      lightingQuality: "high",
      particleQuality: "high",
      subsurfaceScatterQuality: "high",
      globalIlluminationQuality: "high",
      reflectionQuality: "high",
      mirrorQuality: "high",
      directionalShadowQuality: "low",
      localShadowQuality: "low",
    },
  },
  "low-end-6gb": {
    settings: {
      resolution: "1920x1080",
      fpsCap: "30",
      upscaler: "dlss",
      upscalerMode: "performance",
      dlssPreset: "k",
      streamline: true,
      frameGen: "off",
      frameGenerator: "dlss",
      reflex: "on",
      vramLimit: "off",
      rtUltra: "off",
      rtExperimental: "off",
      weatherFix: true,
      hairShadows: true,
      aniso16: true,
      streamBudgetMb: null,
      cardBudgetMb: null,
    },
    gameSettings: { ...DEFAULT_GAME_TIERS },
  },
  "high-end-pc": {
    settings: {
      resolution: "3840x2160",
      fpsCap: "60",
      upscaler: "dlss-rr",
      upscalerMode: "balanced",
      upscalerSharpening: "0.2",
      dlssPreset: "m",
      rrMode: "balanced",
      rrPreset: "default",
      rrRtBlend: "off",
      streamline: true,
      frameGen: "2x",
      frameGenerator: "dlss",
      reflex: "boost",
      vramLimit: "off",
      rtUltra: "off",
      rtExperimental: "off",
      weatherFix: true,
      hairShadows: true,
      aniso16: true,
      streamBudgetMb: null,
      cardBudgetMb: null,
    },
    gameSettings: {
      ...DEFAULT_GAME_TIERS,
      motionBlur: "on",
      particleQuality: "ultra",
      subsurfaceScatterQuality: "ultra",
      directionalShadowQuality: "medium",
    },
  },
};
