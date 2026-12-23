import { AlertTriangle } from "lucide-react";
import { RuntimeSettings } from "../types";

export interface SettingConflict {
  id: string;
  section: string;
  title: string;
  detail: string;
}

export function computeSettingConflicts(s: RuntimeSettings): SettingConflict[] {
  const out: SettingConflict[] = [];
  const fgGen = s.frameGenerator.toLowerCase();
  const fgMode = s.frameGen.toLowerCase();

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
  if (s.extraEnv && Object.keys(s.extraEnv).length > 0) {
    const shadowed: string[] = [];
    for (const key of Object.keys(s.extraEnv)) {
      const k = key.trim().toUpperCase();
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
      {shown.map((c) => (
        <div
          key={c.id}
          className="rounded-xl px-3.5 py-2 bg-amber-500/10 border border-amber-400/35 flex items-start gap-2.5 text-[11.5px]"
        >
          <AlertTriangle className="w-3.5 h-3.5 text-amber-300 shrink-0 mt-0.5" />
          <div className="min-w-0">
            <span className="font-semibold text-amber-200">{c.title}: </span>
            <span className="text-[#D8CEBE]">{c.detail}</span>
          </div>
        </div>
      ))}
    </div>
  );
}
