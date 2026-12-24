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
    <div className="noir-panel rounded-xl overflow-hidden flex flex-col h-full">
      <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2">
          <Camera className="w-4 h-4 text-[#E4B86A]" />
          <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
            Screenshots ({shots.length})
          </h2>
          <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-[#0E0D0B] border border-[#F5E8D0]/10 text-[#A39A8E]">
            F11 in-game
          </span>
        </div>
        <div className="flex items-center gap-2.5">
          <button
            onClick={load}
            disabled={loading}
            className="px-2.5 py-1 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#C8BFB3] flex items-center gap-1 cursor-pointer"
          >
            <RefreshCw className={`w-3 h-3 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "screenshots" })}
            className="px-2.5 py-1 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#E4B86A] flex items-center gap-1 cursor-pointer"
          >
            <FolderOpen className="w-3 h-3" /> Open Folder
          </button>
        </div>
      </div>

      <div className="p-4 flex-1 overflow-y-auto">
        {shots.length === 0 ? (
          <div className="h-full flex items-center justify-center text-center px-4 py-6 text-[12.5px] text-[#8E8579]">
            No screenshots yet — press <span className="font-mono text-[#D7CFC4] mx-1">F11</span> in-game to capture SDR/HDR shots.
          </div>
        ) : (
          <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-3">
            {shots.map((s) => (
              <button
                key={s.path}
                type="button"
                onClick={() => invoke("open_file", { path: s.path })}
                className="group relative rounded-xl overflow-hidden bg-[#0E0D0B] border border-[#F5E8D0]/10 hover:border-[#E4B86A]/55 text-left transition-colors cursor-pointer"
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
    </div>
  );
}
