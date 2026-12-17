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
    <div className="noir-panel rounded-2xl p-6 space-y-4">
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Camera className="w-4 h-4 text-[#E4B86A]" />
          <h2 className="text-[15px] font-semibold">
            Screenshots ({shots.length})
          </h2>
          <span className="text-[11px] font-mono text-[#8E8579]">F11 in-game</span>
        </div>
        <div className="flex items-center gap-3">
          <button
            onClick={load}
            disabled={loading}
            className="text-[12px] text-[#A39A8E] hover:text-[#F5F1EB] flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className={`w-3.5 h-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "screenshots" })}
            className="text-[12px] text-[#E4B86A] hover:underline flex items-center gap-1 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5" /> Open Folder
          </button>
        </div>
      </div>

      {shots.length === 0 ? (
        <p className="text-[12.5px] text-[#8E8579] py-6 text-center">
          No screenshots yet — press <span className="font-mono text-[#D7CFC4]">F11</span> in-game to capture SDR/HDR shots.
        </p>
      ) : (
        <div className="grid grid-cols-3 gap-3 max-h-[340px] overflow-y-auto pr-1">
          {shots.map((s) => (
            <button
              key={s.path}
              type="button"
              onClick={() => invoke("open_file", { path: s.path })}
              className="group relative rounded-xl overflow-hidden bg-[#0F0E0C] border border-[#F5E8D0]/10 hover:border-[#E4B86A]/50 text-left transition-colors cursor-pointer"
            >
              <div className="aspect-video bg-[#171411] flex items-center justify-center overflow-hidden">
                {s.dataUrl ? (
                  <img
                    src={s.dataUrl}
                    alt={s.name}
                    className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
                  />
                ) : (
                  <span className="text-[11px] font-mono text-[#E4B86A]">
                    {s.isHdr ? "HDR .JXR" : "IMAGE"}
                  </span>
                )}
              </div>
              <div className="px-2.5 py-2">
                <div className="text-[11.5px] font-mono text-[#F5F1EB] truncate">
                  {s.name}
                </div>
                <div className="text-[10.5px] text-[#8E8579] flex items-center justify-between mt-0.5">
                  <span>{s.created}</span>
                  <span>{s.sizeKb} KB</span>
                </div>
              </div>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
