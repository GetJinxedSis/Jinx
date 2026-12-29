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
import { SubNavBar } from "./SubNavBar";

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
  const savesBadge = saveScan
    ? saveScan.sources.filter((s) => s.category !== "backup").length
    : backups.length;

  const folderAction =
    libSec === "saves"
      ? { label: "Open Backups", kind: "backups" }
      : libSec === "mods"
        ? { label: "Open Runtime", kind: "runtime" }
        : { label: "Open Captures", kind: "screenshots" };

  return (
    <div className="h-full flex flex-col overflow-hidden">
      <SubNavBar
        items={[
          {
            id: "saves",
            label: "Saves & Finder",
            icon: FileArchive,
            badge: savesBadge,
          },
          {
            id: "mods",
            label: "Mods Manager",
            icon: Package,
            badge: mods.length,
          },
          {
            id: "screenshots",
            label: "Screenshots",
            icon: Camera,
          },
        ]}
        activeId={libSec}
        onChange={setLibSec}
        rightSlot={
          <button
            type="button"
            onClick={() => invoke("open_folder", { cfg, kind: folderAction.kind })}
            className="px-2.5 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/10 text-[11.5px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
          >
            <FolderOpen className="w-3.5 h-3.5 text-[var(--accent)]" />
            {folderAction.label}
          </button>
        }
      />

      <div className="flex-1 overflow-hidden px-5 sm:px-6 py-4">
        <div className="max-w-[1280px] mx-auto w-full h-full">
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
    </div>
  );
}
