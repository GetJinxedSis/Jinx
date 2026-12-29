import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Camera, FolderOpen, RefreshCw } from "lucide-react";
import { JinxConfig, ScreenshotEntry } from "../types";

interface Props {
  cfg: JinxConfig;
  notify: (text: string, kind?: "ok" | "err") => void;
}

export function ScreenshotsPanel({ cfg, notify }: Props) {
  const [shots, setShots] = useState<ScreenshotEntry[]>([]);
  const [loading, setLoading] = useState(false);

  const load = async () => {
    setLoading(true);
    try {
      const list = await invoke<ScreenshotEntry[]>("list_screenshots", { cfg });
      setShots(list);
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    load();
  }, [cfg.runtimeDir]);

  return (
    <div className="carbon-panel rounded-xl overflow-hidden flex flex-col h-full">
      <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2">
          <Camera className="w-4 h-4 text-[var(--accent)]" />
          <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
            Screenshots ({shots.length})
          </h2>
          <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-[#0C0C10] border border-white/10 text-[#A1A1AA]">
            F11 in-game
          </span>
        </div>
        <div className="flex items-center gap-2.5">
          <button
            onClick={load}
            disabled={loading}
            className="px-2.5 py-1 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[#A1A1AA] flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className={`w-3 h-3 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "screenshots" })}
            className="px-2.5 py-1 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[var(--accent)] flex items-center gap-1 cursor-pointer"
          >
            <FolderOpen className="w-3 h-3" /> Open Folder
          </button>
        </div>
      </div>

      <div className="p-4 flex-1 overflow-y-auto">
        {shots.length === 0 ? (
          <div className="h-full flex items-center justify-center text-center px-4 py-6 text-[12.5px] text-[#71717A]">
            No screenshots yet — press <span className="font-mono text-[#D4D4D8] mx-1">F11</span> in-game to capture SDR/HDR shots.
          </div>
        ) : (
          <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-3">
            {shots.map((s) => (
              <button
                key={s.path}
                type="button"
                onClick={() => invoke("open_file", { path: s.path })}
                className="group relative rounded-xl overflow-hidden bg-[#0C0C10] border border-white/10 hover:border-[var(--accent-border)] text-left transition-colors cursor-pointer"
              >
                <div className="aspect-video bg-[#131318] flex items-center justify-center overflow-hidden">
                  {s.dataUrl ? (
                    <img
                      src={s.dataUrl}
                      alt={s.name}
                      className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                    />
                  ) : (
                    <span className="text-[11px] font-mono text-[var(--accent)]">
                      {s.isHdr ? "HDR .JXR" : "IMAGE"}
                    </span>
                  )}
                </div>
                <div className="px-2.5 py-2">
                  <div className="text-[11.5px] font-mono text-[#F4F4F6] truncate">
                    {s.name}
                  </div>
                  <div className="text-[10.5px] text-[#71717A] flex items-center justify-between mt-0.5">
                    <span>{s.created}</span>
                    <span>{s.sizeKb} KB</span>
                  </div>
                </div>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
