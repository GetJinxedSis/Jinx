export interface RuntimeSettings {
  resolution: string;
  fpsCap: string;
  vsync: boolean;
  borderless: boolean;
  upscaler: string;
  dlssPreset: string;
  streamline: boolean;
  frameGen: boolean;
  hdr: boolean;
  hdrPaperWhite: number;
  hdrTonemap: string;
  rtUltra: boolean;
  rtExperimental: boolean;
  rtProbes: number;
  viewDistance: number;
  aniso16: boolean;
  hairShadows: boolean;
  weatherFix: boolean;
  prompts: string;
  dsTriggers: boolean;
  dsHaptics: boolean;
  dsHapticsGain: number;
  dsLightbar: string;
  dsTriggerStrength: string;
  streamBudgetMb: number | null;
  cardBudgetMb: number | null;
  extraEnv: Record<string, string>;
}

export interface JinxConfig {
  gameDir: string;
  runtimeDir: string;
  activeProfile: string;
  autoExitOnLaunch: boolean;
  heroImagePath: string;
  settings: RuntimeSettings;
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
