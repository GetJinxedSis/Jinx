import { invoke } from "@tauri-apps/api/core";
import { Camera, FileArchive, FolderOpen, Package } from "lucide-react";
import {
  ActiveSaveSummary,
  JinxConfig,
  ModEntry,
  SaveBackup,
  SaveImportResult,
  SaveScanResult,
  ViseItem,
} from "../types";
import { ModsPanel } from "./ModsPanel";
import { SavesPanel } from "./SavesPanel";
import { ScreenshotsPanel } from "./ScreenshotsPanel";

interface LibraryStageProps {
  cfg: JinxConfig;
  libSec: "saves" | "mods" | "screenshots";
  setLibSec: (v: "saves" | "mods" | "screenshots") => void;
  saveScan: SaveScanResult | null;
  scanningSaves: boolean;
  backups: SaveBackup[];
  mods: ModEntry[];
  setMods: (m: ModEntry[]) => void;
  viseItems: ViseItem[];
  setViseItems: (v: ViseItem[]) => void;
  onRescanSaves: (silent?: boolean) => Promise<void> | void;
  onImportComplete: (res: SaveImportResult) => void;
  onBackupsChange: (b: SaveBackup[]) => void;
  onActiveSaveChange?: (a: ActiveSaveSummary) => void;
  notify: (text: string, kind?: "ok" | "err") => void;
}

export function LibraryStage({
  cfg,
  libSec,
  setLibSec,
  saveScan,
  scanningSaves,
  backups,
  mods,
  setMods,
  viseItems,
  setViseItems,
  onRescanSaves,
  onImportComplete,
  onBackupsChange,
  notify,
}: LibraryStageProps) {
  return (
    <div className="h-full flex overflow-hidden">
      <aside className="w-[225px] shrink-0 border-r border-[#F5E8D0]/[0.08] bg-[#110F0D]/85 p-3.5 flex flex-col justify-between">
        <div className="space-y-1">
          <div className="px-2.5 pb-1.5 text-[10px] font-mono uppercase tracking-[0.16em] text-[#E4B86A]">
            Library
          </div>
          {(
            [
              [
                "saves",
                "Saves & Finder",
                FileArchive,
                saveScan
                  ? saveScan.sources.filter((s) => s.category !== "backup").length
                  : backups.length,
              ],
              ["mods", "Mods Manager", Package, mods.length],
              ["screenshots", "Screenshots", Camera, null],
            ] as const
          ).map(([id, label, Icon, count]) => {
            const active = libSec === id;
            return (
              <button
                key={id}
                onClick={() => setLibSec(id)}
                className={`w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-[12.5px] font-medium transition-colors cursor-pointer ${
                  active
                    ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                    : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
                }`}
              >
                <span className="flex items-center gap-2">
                  <Icon className="w-3.5 h-3.5" />
                  <span>{label}</span>
                </span>
                {count !== null && (
                  <span
                    className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                      active
                        ? "bg-[#0B0A09]/20 text-[#0B0A09]"
                        : "bg-[#F5E8D0]/[0.08] text-[#A39A8E]"
                    }`}
                  >
                    {count}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        <div className="pt-3 border-t border-[#F5E8D0]/[0.07] space-y-1.5">
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "backups" })}
            className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Backups
          </button>
          <button
            onClick={() => invoke("open_folder", { cfg, kind: "screenshots" })}
            className="w-full px-2.5 py-1.5 rounded-lg bg-[#161411] hover:bg-[#211C16] border border-[#F5E8D0]/10 text-[11.5px] text-[#D7CFC4] flex items-center gap-2 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Captures
          </button>
        </div>
      </aside>

      <div className="flex-1 overflow-hidden p-5">
        {libSec === "saves" ? (
          <SavesPanel
            cfg={cfg}
            saveScan={saveScan}
            scanning={scanningSaves}
            backups={backups}
            onRescan={async (silent) => {
              await onRescanSaves(silent ?? false);
            }}
            onImportComplete={onImportComplete}
            onBackupsChange={onBackupsChange}
            onNotify={notify}
          />
        ) : libSec === "mods" ? (
          <ModsPanel
            cfg={cfg}
            mods={mods}
            setMods={setMods}
            viseItems={viseItems}
            setViseItems={setViseItems}
            notify={notify}
          />
        ) : (
          <ScreenshotsPanel cfg={cfg} notify={notify} />
        )}
      </div>
    </div>
  );
}
