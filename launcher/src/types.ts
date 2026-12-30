export interface RuntimeSettings {
  // Engine Mode (PC / Rig; never overwritten by visual presets)
  engineMode: "classic" | "native";
  nativeNoMods: boolean;
  // Console Target (Preset-scoped)
  consoleTarget: string;
  // Startup, Movies & DLC (PC / Rig)
  skipToIis: boolean;
  movies: string;
  dlcUltimateEdition: boolean;
  dlcViceCityPack: boolean;
  ownedAddons: string;
  screenOverlay: boolean;
  vise: boolean;
  keepAwake: boolean;
  firstPerson: boolean;
  firstPersonFov: string;
  // Display & Upscaling (PC / Rig, except rrRtBlend which is Preset-scoped)
  resolution: string;
  monitor: string;
  displayMode: string;
  fpsCap: string;
  vsync: string;
  noTearing: string;
  backgroundFps: string;
  borderless: boolean;
  noLetterbox: boolean;
  upscaler: string;
  upscalerMode: string;
  upscalerSharpening: string;
  sharpenMode: string;
  textureBias: string;
  mipBias: string;
  dlssPreset: string;
  rrMode: string;
  rrPreset: string;
  rrRtBlend: string;
  dlssRrMask: string;
  rrSanitizeColor: boolean;
  beerRr: string;
  sunRr: boolean;
  streamline: boolean;
  frameGen: string;
  frameGenerator: string;
  fgCamera: string;
  fgHudless: string;
  fgTarget: string;
  fgMinFps: string;
  movieGate: boolean;
  pauseIdleSecs: string;
  pauseIdleFps: string;
  mfgUnlocker: boolean;
  reflex: string;
  frameWarp: boolean;
  frameWarpBackend: string;
  frameWarpMaxDeg: number;
  hdr: boolean;
  hdrAuto: boolean;
  hdrPaperWhite: number;
  hdrMaxNits: string;
  hdrTonemap: string;
  hdrBrightness: number;
  // RT & Visuals (Preset-scoped)
  rtUltra: string;
  rtExperimental: string;
  rtGiUltra: boolean;
  sunShadowsAboveMedium: boolean;
  rtProbes: number;
  viewDistance: number;
  aniso16: boolean;
  anisoLevel: string;
  hairShadows: boolean;
  waterDisturberOrder: boolean;
  vrsMode: string;
  uiHalf: string;
  weatherFix: boolean;
  weatherMode: string;
  weatherVariance: string;
  rainFix: boolean;
  depthOfField: boolean;
  darkEdges: boolean;
  aimVignette: boolean;
  // Input, Audio & DualSense (PC / Rig)
  prompts: string;
  mixedInput: boolean;
  dsTouchpadMap: boolean;
  darnerMouse: boolean;
  mouseConfine: boolean;
  dsTriggers: boolean;
  dsHaptics: boolean;
  dsHapticsGain: number;
  dsLightbar: string;
  dsTriggerStrength: string;
  dsTriggerRumble: string;
  dsPs5Feel: string;
  audioBuffer: string;
  audioPriority: boolean;
  audioReverb: boolean;
  stereoAudio: boolean;
  // Performance, Shader Compile, Budgets & Env (PC / Rig)
  compileThreads: string;
  cpuCores: string;
  pipelineWait: string;
  cardAwake: string;
  dstorageLowIoPrio: boolean;
  tightCopies: boolean;
  vramLimit: string;
  vramMode: string;
  nvapiCvv: boolean;
  gpuDebug: boolean;
  streamBudgetMb: number | null;
  cardBudgetMb: number | null;
  extraEnv: Record<string, string>;
  disabledExtraEnv?: Record<string, string>;
}

export interface PresetVisualPayload {
  consoleTarget: string;
  rtUltra: string;
  rtExperimental: string;
  rtGiUltra: boolean;
  sunShadowsAboveMedium: boolean;
  rtProbes: number;
  viewDistance: number;
  aniso16: boolean;
  anisoLevel?: string;
  hairShadows: boolean;
  waterDisturberOrder: boolean;
  weatherFix: boolean;
  depthOfField: boolean;
  darkEdges: boolean;
  rrRtBlend: string;
  gameSettings: Record<string, string>;
}

export interface UserPreset {
  id: string;
  name: string;
  tag: string;
  summary: string;
  vram: string;
  visuals: PresetVisualPayload;
  activeProfile?: string;
  settings?: RuntimeSettings;
}

export type UiThemeId = "obsidian-ice" | "vice-crimson" | "tactical-amber";

export interface JinxConfig {
  gameDir: string;
  runtimeDir: string;
  activeProfile: string;
  customBaseProfile?: string | null;
  autoExitOnLaunch: boolean;
  heroImagePath: string;
  uiTheme?: UiThemeId;
  settings: RuntimeSettings;
  userPresets: UserPreset[];
  presetOverrides: Record<string, PresetVisualPayload>;
  presetOrder?: string[];
  presetRenames?: Record<string, string>;
}

export interface LaunchEnvEntry {
  key: string;
  value: string;
  layer: "core" | "setting" | "custom" | string;
}

export interface LaunchIniEntry {
  section: string;
  key: string;
  value: string;
}

export interface LaunchPlan {
  runtimeExe: string;
  workingDir: string;
  args: string[];
  env: LaunchEnvEntry[];
  iniUpdates: LaunchIniEntry[];
  powershellSnippet: string;
  safeMode: boolean;
}

export interface CacheFolderInfo {
  id: string;
  label: string;
  path: string;
  exists: boolean;
  sizeMb: number;
  fileCount: number;
  protected: boolean;
  note: string;
}

export interface CacheInspection {
  cacheRoot: string;
  totalSizeMb: number;
  folders: CacheFolderInfo[];
  hasCreatedPipelines: boolean;
  hasCreatedShaders: boolean;
  viccertPath: string | null;
  viccertSummary: string | null;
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
  pagefileGrowthGb?: number;
  effectiveCommitGb?: number;
  cacheFreeGb: number;
  vramGb: number;
  vramDedicatedMb: number;
  vramBudgetMb: number | null;
  driverVersion: string;
  driverWarning?: string | null;
  gpuVendor: string;
  gpuArch: string;
  hagsEnabled: boolean;
  nvShaderHeapMb: number | null;
  nvShaderHeapTargetMb: number;
  nvShaderHeapStatus: string;
  wddmVramMode: "default" | "balanced" | "aggressive" | "ultra" | "custom" | string;
  wddmVramStatus: string;
  wddmVramRebootPending: boolean;
  wddmVramEligible: boolean;
  vbsEnabled: boolean;
  hvciEnabled: boolean;
  powerPlanName: string;
  powerSaverActive: boolean;
  largePagesGranted: boolean;
  largePagesStatus: string;
  gameRunning: boolean;
  warnings: string[];
}

export interface ViseItem {
  kind: "plugin" | "script" | "package" | string;
  name: string;
  enabled: boolean;
  sizeKb: number;
  displayName?: string;
  version?: string;
}

export interface VramSegment {
  id: string;
  label: string;
  gb: number;
  kind: "base" | "feature" | "experimental" | string;
}

export interface TrimAction {
  target: "runtime" | "game" | string;
  key: string;
  value: string;
  label: string;
}

export interface VramEstimate {
  verdict: "fits" | "tight" | "over" | string;
  estimatedGb: number;
  budgetGb: number;
  totalVramGb: number;
  gpuVendor: string;
  gpuArch: string;
  segments: VramSegment[];
  reasons: string[];
  trimActions: TrimAction[];
}

export interface CrashDiagnosis {
  detected: boolean;
  id: string;
  title: string;
  confidence: "likely" | "unknown" | string;
  exitCodeHex: string | null;
  faultingModule: string | null;
  faultingOffset: string | null;
  likelyCause: string;
  nextSteps: string[];
  logExcerpt: string[];
}

export interface UpdateInfo {
  currentVersion: string;
  installedRuntimeVersion: string | null;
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
  source: string;
}

export interface UpdateProgress {
  stage: string;
  message: string;
  bytes: number;
  total: number | null;
}

export interface RuntimeProgress {
  id: string;
  stage: string;
  message: string;
  bytes: number;
  total: number | null;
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
  extraCvars: Record<string, string>;
}

export interface SyncFromIniResult {
  found: boolean;
  filePath: string;
  runtimePatch: Record<string, string | boolean | number>;
  gameSettings: GameSettingsIni;
  uiTheme?: UiThemeId | null;
}

export interface ParsedIniPreset {
  suggestedName: string;
  filePath: string;
  visuals: PresetVisualPayload;
  rigSettings: Record<string, string | boolean | number>;
  bindings: Record<string, string>;
  visualCvarCount: number;
  rigSettingCount: number;
  bindingCount: number;
  unsupportedKeys: string[];
}

export interface ControlsConfig {
  exists: boolean;
  filePath: string;
  enabled: boolean;
  profile: string;
  sensitivity: number;
  adsSensitivity: number;
  invertY: boolean;
  wheelInvert: boolean;
  vehicleAutoCenter: string;
  keyboardDriving: boolean;
  lmbMelee: boolean;
  flightMouse: boolean;
  bindings: Record<string, string>;
}

export interface BindingsConfigDto {
  exists: boolean;
  filePath: string;
  scheme: string;
  sensitivity: number;
  aimSensitivity: number;
  invertY: boolean;
  nativeAim: boolean;
  menuMouse: boolean;
  buttons: Record<string, string>;
  actionRules: string;
  ruleCount: number;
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

export interface NativeStatus {
  dllReady: boolean;
  patcherReady: boolean;
  packerReady: boolean;
  gameExeReady: boolean;
  packReady: boolean;
  rawPackReady: boolean;
  morePackReady: boolean;
  pipelinesReady: boolean;
  packSizeMb: number;
  rawPackSizeMb: number;
  readyToPlay: boolean;
  nativeDir: string;
  missingSummary: string[];
}

export interface NativeProgressEvent {
  step: string;
  done: number;
  total: number;
  message: string;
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

export interface VramCensus {
  dxgiLocalMb: number;
  dxgiBudgetMb: number;
  dxgiSharedMb: number;
  dxgiSharedBudgetMb: number;
  layerCardMb: number;
  unnamedCardMb: number;
  freeCardMb: number;
  streamedTexturesMb: number;
  geometryPiecesMb: number;
  textureObjectsMb: number;
  aliasPoolMb: number;
  titleCopiesMb: number;
  fedGraphicsHeapMb: number;
  rayTracingMb: number;
  bindScratchMb: number;
  sharpeningMb: number;
  frameGenerationMb: number;
  rtDsMb: number;
  uavMb: number;
  srvMb: number;
  twinMb: number;
  texheapPooledMb: number;
  texheapTakenMb: number;
  texheapFragMb: number;
  texheapEmptyMb: number;
  keptMipsMb: number;
  retiredWait: number;
}

export interface VramSeriesPoint {
  index: number;
  label: string;
  usedMb: number;
  budgetMb: number;
  sharedMb: number;
  overBudget: boolean;
  refusalSpike: boolean;
  isGameplay: boolean;
}

export interface PerfSeriesPoint {
  index: number;
  label: string;
  fps: number;
  gapMs: number;
  submitSpanMs: number | null;
  maxSubmitMs: number | null;
  isGameplay: boolean;
  prepMs?: number | null;
  draws?: number | null;
  gpuBusyPct?: number | null;
  presentP95Ms?: number | null;
  jitterMs?: number | null;
}

export interface DrawDensityBucket {
  id: string;
  label: string;
  windows: number;
  fpsMed: number;
  msMed: number;
  msP90: number;
  prepMedMs: number;
  prepP90Ms: number;
  gpuBusyMedPct: number | null;
}

export interface TelemetryRunSummary {
  fileName: string;
  filePath: string;
  modified: string;
  sizeKb: number;
  lineCount: number;
  durationLabel: string | null;
  gameplayStartLabel: string | null;
  introCensusCount: number;
  gameplayCensusCount: number;
  introPerfCount: number;
  gameplayPerfCount: number;
  dxgiBudgetMb: number | null;
  dxgiLocalAvgMb: number | null;
  dxgiLocalPeakMb: number | null;
  dxgiLocalAvgGameplayMb: number | null;
  dxgiLocalPeakGameplayMb: number | null;
  dxgiLocalMedGameplayMb?: number | null;
  unnamedCardMedGameplayMb?: number | null;
  dxgiLocalLastMb: number | null;
  dxgiSharedLastMb: number | null;
  dxgiSharedBudgetMb: number | null;
  streamBudgetFromMb: number | null;
  streamBudgetToMb: number | null;
  streamUsedLastMb: number | null;
  streamCpuMb: number | null;
  streamGpuMb: number | null;
  streamOtherMb: number | null;
  overBudgetCount: number;
  compactionRefusedCount: number;
  streamRefusals: number;
  streamRefusalMb: number;
  avgFps: number | null;
  minFps: number | null;
  avgFpsGameplay: number | null;
  minFpsGameplay: number | null;
  avgGapMs: number | null;
  avgGapMsGameplay?: number | null;
  avgSubmitSpanMs: number | null;
  avgSubmitSpanMsGameplay?: number | null;
  avgMaxSubmitMs: number | null;
  avgMaxSubmitMsGameplay?: number | null;
  presentP50Ms?: number | null;
  presentP95Ms?: number | null;
  presentP99Ms?: number | null;
  presentLongestMs?: number | null;
  presentJitterP50Ms?: number | null;
  presentJitterP95Ms?: number | null;
  frameFpsMedGameplay?: number | null;
  frameMsMedGameplay?: number | null;
  frameMsP90Gameplay?: number | null;
  prepMsMedGameplay?: number | null;
  prepMsP90Gameplay?: number | null;
  drawsMedGameplay?: number | null;
  gpuBusyMedPct?: number | null;
  gpuIdleMedMs?: number | null;
  gpuBehindUsMedMs?: number | null;
  gpuBehindUsP90Ms?: number | null;
  gpuStoodMedMs?: number | null;
  flightToPhasesMedMs?: number | null;
  flightSubmitSpanMedMs?: number | null;
  flightPresentMedMs?: number | null;
  submitAheadActive?: boolean;
  submitAheadSubmitsAvg?: number | null;
  submitAheadDetachMs?: number | null;
  submitAheadWorkerMs?: number | null;
  submitAheadDrainMs?: number | null;
  dstorageSlowReads?: number;
  dstorageLongestWaitMs?: number | null;
  residencyReclaimCycles?: number;
  residencyReclaimMb?: number;
  commitGrowthInfo?: string | null;
  streamlineSlowFrameWarns?: number;
  streamlineOomWarns?: number;
  drawBuckets?: DrawDensityBucket[];
  lastCensus: VramCensus | null;
  vramSeries: VramSeriesPoint[];
  perfSeries: PerfSeriesPoint[];
  viseVersion: string | null;
  viseWarnCount: number;
  viseErrorCount: number;
}

export interface TelemetryLogResponse {
  source: string;
  path: string;
  found: boolean;
  totalLines: number;
  lines: string[];
}

export interface ActiveSessionInfo {
  running: boolean;
  pid: number | null;
  startedUnix: number;
  safeMode: boolean;
}

export interface LiveTelemetryDelta {
  fpsEstimate: number | null;
  gapMs: number | null;
  submitSpanMs: number | null;
  maxSubmitMs: number | null;
  vramText: string | null;
  gpuBusyPct?: number | null;
  prepMs?: number | null;
  drawsPerFrame?: number | null;
  presentP95Ms?: number | null;
  vramUsedMb?: number | null;
  vramBudgetMb?: number | null;
  newSamples: TelemetrySample[];
  newLines: string[];
}

export interface LiveSessionMetrics {
  fps: number | null;
  gapMs: number | null;
  gpuBusyPct: number | null;
  prepMs: number | null;
  drawsPerFrame: number | null;
  presentP95Ms: number | null;
  vramUsedMb: number | null;
  vramBudgetMb: number | null;
  vramText: string | null;
}

export interface GpuRecommendation {
  gpuName: string;
  vendor: string;
  dedicatedVramMb: number;
  tierLabel: string;
  profileId: string;
  settingsPatch: Record<string, string | boolean | number>;
  reasons: string[];
}

export interface BenchmarkRun {
  id: string;
  startedUnix: number;
  durationSecs: number;
  frameCount: number;
  badge: string;
  avgFps: number;
  avgMs: number;
  low1Fps: number;
  low1Ms: number;
  low01Fps: number;
  low01Ms: number;
  medianMs: number;
  maxMs: number;
  hitchCount: number;
  peakVramMb: number;
  budgetVramMb: number;
  avgTempC: number | null;
  avgPowerW: number | null;
  sparklineMs: number[];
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

export interface SaveSlotInfo {
  slot: number;
  containerName: string;
  containerPath: string;
  scid: string;
  version: number;
  mission: string;
  displayMission: string;
  isAutosave: boolean;
  completionPct: number;
  progressCounter: number;
  savedUnix: number;
  savedFormatted: string;
  payloadKb: number;
  fingerprint: string;
}

export interface DiscoveredSaveSource {
  id: string;
  rootPath: string;
  savesUserDir: string;
  storageDir: string | null;
  sourceLabel: string;
  sourceDetail: string;
  category: string;
  isActive: boolean;
  matchesActive: boolean;
  isRecommended: boolean;
  isBetterThanActive: boolean;
  hasStorage: boolean;
  slotCount: number;
  playerVersion: number;
  maxCompletionPct: number;
  maxProgressCounter: number;
  latestUnix: number;
  latestFormatted: string;
  totalSizeKb: number;
  fingerprint: string;
  bestSlot: SaveSlotInfo | null;
  latestSlot: SaveSlotInfo | null;
  slots: SaveSlotInfo[];
}

export interface ActiveSaveSummary {
  hasSaves: boolean;
  savesRoot: string;
  slotCount: number;
  maxCompletionPct: number;
  maxProgressCounter: number;
  latestUnix: number;
  latestFormatted: string;
  bestMission: string;
  bestIsAutosave: boolean;
  fingerprint: string;
  slots: SaveSlotInfo[];
}

export interface SaveScanResult {
  active: ActiveSaveSummary;
  sources: DiscoveredSaveSource[];
  recommendedId: string | null;
  hasBetterExternal: boolean;
  scannedMs: number;
}

export interface SaveImportResult {
  scan: SaveScanResult;
  backups: SaveBackup[];
  message: string;
}

export interface RuntimeComponent {
  id: string;
  name: string;
  required: boolean;
  installed: boolean;
  verified: boolean;
  status: "verified" | "installed" | "missing" | string;
  recommended: boolean;
  folder: string;
  sourceLabel: string;
  detail: string;
  missingFiles: string[];
  mismatchedFiles: string[];
}

export interface BuiltinPresetDef {
  id: string;
  name: string;
  tag: string;
  summary: string;
  vram: string;
  visuals: PresetVisualPayload;
}

export interface UnifiedPreset {
  id: string;
  name: string;
  tag: string;
  summary: string;
  vram: string;
  isBuiltin: boolean;
  isEdited: boolean;
  visuals: PresetVisualPayload;
}

export const BUILTIN_PRESETS: BuiltinPresetDef[] = [
  {
    id: "series-x",
    name: "Series X",
    tag: "SERIES-X · PS5",
    summary: "Stock Xbox Series X & base PS5 console baseline (full parity) with full asset streaming.",
    vram: "8–12 GB",
    visuals: {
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
    },
  },
  {
    id: "series-s",
    name: "Series S",
    tag: "SERIES-S",
    summary: "Stock Xbox Series S console baseline (lighter textures, BVH, shadows, water & hair).",
    vram: "6–8 GB",
    visuals: {
      consoleTarget: "series-s",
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
    },
  },
  {
    id: "ps5-pro",
    name: "PS5 Pro",
    tag: "PS5 PRO · RT",
    summary: "PS5 Pro profile: High GI (GI Ultra unlocked), Ultra BVH, Crisp RT, High shadows/hair/water/mirrors & tuned streaming.",
    vram: "10–16 GB",
    visuals: {
      consoleTarget: "series-x",
      rtUltra: "crisp",
      rtExperimental: "off",
      rtGiUltra: true,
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
      rrRtBlend: "off",
      gameSettings: {
        motion_blur: "off",
        motion_blur_limit: "4",
        motion_blur_scale: "0.25",
        directional_shadow_quality: "high",
        local_shadow_quality: "high",
        reflection_quality: "low",
        shadow_soft_shadows: "low",
        tree_tessellation_enabled: "off",
        texture_detail: "full",
        bvh_quality: "ultra",
        decoration_resolution_shift: "0",
        global_illumination_quality: "high",
        hair_gpu_memory_budget: "high",
        hair_simulation_quality: "high",
        lens_flares_screen_res_div_exponent: "2",
        lighting_quality: "medium",
        mirror_quality: "high",
        rt_lod_light_shadows: "on",
        shadow_alpha_shadow_quality: "high",
        shadow_alpha_tinted_shadows: "on",
        shadow_grass_shadows: "medium",
        tessellation: "high",
        texture_quality: "high",
        texture_streaming_quality: "medium",
        timecycle_quality: "medium",
        tree_quality: "medium",
        vehicle_hd_count: "2",
        vehicle_max_texture_quality: "ultra",
        volumetrics_lighting_quality: "medium",
        water_lighting_quality: "high",
        water_reflection_ssr: "on",
        water_simulation_quality: "high",
        water_surface_wave_sim_quality: "high",
        weapon_max_texture_quality: "medium",
      },
    },
  },
  {
    id: "low-end-6gb",
    name: "6 GB Laptop",
    tag: "6 GB SAFE",
    summary: "Series S target with light RT probes while keeping full streaming crisp.",
    vram: "6 GB",
    visuals: {
      consoleTarget: "series-s",
      rtUltra: "off",
      rtExperimental: "off",
      rtGiUltra: false,
      sunShadowsAboveMedium: false,
      rtProbes: 16,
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
    },
  },
  {
    id: "high-end-pc",
    name: "High-End PC",
    tag: "MAX",
    summary: "Maximum visual fidelity with Ultra particles, SSS, and crisp RT.",
    vram: "12 GB+",
    visuals: {
      consoleTarget: "series-x",
      rtUltra: "auto",
      rtExperimental: "default",
      rtGiUltra: false,
      sunShadowsAboveMedium: false,
      rtProbes: 32,
      viewDistance: 1.15,
      aniso16: true,
      anisoLevel: "default",
      hairShadows: true,
      waterDisturberOrder: true,
      weatherFix: true,
      depthOfField: true,
      darkEdges: true,
      rrRtBlend: "auto",
      gameSettings: {
        motion_blur: "on",
        particle_quality: "ultra",
        subsurface_scatter_quality: "ultra",
        directional_shadow_quality: "medium",
        global_illumination_quality: "high",
        lighting_quality: "high",
        reflection_quality: "high",
        mirror_quality: "high",
      },
    },
  },
];
