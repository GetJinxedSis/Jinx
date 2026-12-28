import { AlertTriangle, Info } from "lucide-react";
import { RuntimeSettings } from "../types";

export interface SettingConflict {
  id: string;
  section: string;
  title: string;
  detail: string;
  severity?: "warn" | "info";
}

export function computeSettingConflicts(s: RuntimeSettings): SettingConflict[] {
  const out: SettingConflict[] = [];
  const fgGen = s.frameGenerator.toLowerCase();
  const fgMode = s.frameGen.toLowerCase();
  const fgActive = fgMode !== "" && fgMode !== "off" && fgMode !== "default";
  const extraKeys = new Set(Object.keys(s.extraEnv ?? {}).map((k) => k.trim().toUpperCase()));

  if (s.frameWarp && s.streamline && ["", "default", "dlss"].includes(fgGen)) {
    out.push({
      id: "warp-streamline",
      section: "upscaling",
      title: "Frame Warp forces Native FG Backend",
      detail: "Reflex 2 Frame Warp overrides Streamline (LARP_FG_BACKEND=native) at launch.",
    });
  }
  if (s.frameWarp && ["skodar", "xess"].includes(fgGen)) {
    out.push({
      id: "warp-fg-gen",
      section: "upscaling",
      title: "Frame Warp overrides Frame Generator",
      detail: `Frame Warp requires NVIDIA DLSS FG and overrides "${s.frameGenerator}" to "dlss" at launch.`,
    });
  }
  if (fgGen === "xess" && ["3x", "4x", "5x", "6x"].includes(fgMode)) {
    out.push({
      id: "xefg-cap",
      section: "upscaling",
      title: "XeFG Multi-Frame Cap",
      detail: "XeFG 3x+ requires XeSS SDK 3.0+ (libxess_fg.dll v1.3+); older DLLs automatically cap to 2x.",
    });
  }
  if (s.movieGate && !fgActive) {
    out.push({
      id: "movie-gate-fg-off",
      section: "upscaling",
      title: "Movie Gate Inactive While FG Is Off",
      detail: "LARP_MOVIE_GATE pauses Frame Generation during full-screen Bink videos; it has no effect until Frame Generation is enabled.",
      severity: "info",
    });
  }
  if (s.pauseIdleSecs && s.pauseIdleSecs !== "off" && (s.cardAwake === "default" || !s.cardAwake)) {
    out.push({
      id: "pause-idle-card-awake",
      section: "upscaling",
      title: "Pause-Menu Power Saver + GPU Keep-Awake",
      detail: `Both coexist cleanly: GPU Keep-Awake prevents brief menu clock dips, and Pause Idle throttles to ${s.pauseIdleFps || "5"} FPS after ${s.pauseIdleSecs}s of menu inactivity.`,
      severity: "info",
    });
  }
  if (s.anisoLevel && s.anisoLevel !== "default" && extraKeys.has("LARP_ANISO")) {
    out.push({
      id: "aniso-custom-shadow",
      section: "visuals",
      title: "Custom LARP_ANISO Override Wins",
      detail: `Custom extra env LARP_ANISO=${s.extraEnv["LARP_ANISO"]} overrides the Anisotropic Filtering selector at launch.`,
    });
  }
  if (s.mipBias && s.mipBias !== "off" && extraKeys.has("LARP_MIP_BIAS")) {
    out.push({
      id: "mip-bias-custom-shadow",
      section: "upscaling",
      title: "Custom LARP_MIP_BIAS Override Wins",
      detail: `Custom extra env LARP_MIP_BIAS=${s.extraEnv["LARP_MIP_BIAS"]} overrides the Texture Mip LOD Bias selector at launch.`,
    });
  }
  if (extraKeys.size > 0) {
    const shadowed: string[] = [];
    for (const k of extraKeys) {
      if (
        [
          "LARP_UPSCALER",
          "LARP_UPSCALER_MODE",
          "LARP_FRAME_GEN",
          "LARP_FG_BACKEND",
          "LARP_HDR",
          "LARP_RT_ULTRA",
          "LARP_RESOLUTION",
          "LARP_FPS_CAP",
          "LARP_DISPLAY_MODE",
          "LARP_ANISO",
          "LARP_MIP_BIAS",
          "LARP_MOVIE_GATE",
          "LARP_PAUSE_IDLE_SECS",
          "LARP_STEREO_AUDIO",
          "LARP_CARD_AWAKE",
          "LARP_KEEP_AWAKE",
        ].includes(k)
      ) {
        shadowed.push(k);
      }
    }
    if (shadowed.length > 0) {
      out.push({
        id: "extra-env-shadow",
        section: "memory",
        title: "Custom Env Overrides Active UI Controls",
        detail: `Extra environment variables win last at launch: ${shadowed.join(", ")}`,
      });
    }
  }
  return out;
}

export function ConflictBanner({
  conflicts,
  section,
}: {
  conflicts: SettingConflict[];
  section?: string;
}) {
  const shown = section ? conflicts.filter((c) => c.section === section) : conflicts;
  if (shown.length === 0) return null;

  return (
    <div className="space-y-1.5">
      {shown.map((c) => {
        const isInfo = c.severity === "info";
        return (
          <div
            key={c.id}
            className={`rounded-xl px-3.5 py-2 border flex items-start gap-2.5 text-[11.5px] ${
              isInfo
                ? "bg-sky-500/8 border-sky-400/30"
                : "bg-amber-500/10 border-amber-400/35"
            }`}
          >
            {isInfo ? (
              <Info className="w-3.5 h-3.5 text-sky-300 shrink-0 mt-0.5" />
            ) : (
              <AlertTriangle className="w-3.5 h-3.5 text-amber-300 shrink-0 mt-0.5" />
            )}
            <div className="min-w-0">
              <span className={`font-semibold ${isInfo ? "text-sky-200" : "text-amber-200"}`}>
                {c.title}:{" "}
              </span>
              <span className="text-[#D8CEBE]">{c.detail}</span>
            </div>
          </div>
        );
      })}
    </div>
  );
}
