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
          <div className="h-full overflow-y-auto space-y-4">
            <div className="noir-panel rounded-xl overflow-hidden flex flex-col">
              <div className="px-5 py-3 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between shrink-0">
                <div>
                  <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
                    Mods Manager ({mods.length})
                  </h2>
                  <p className="text-[11.5px] text-[#9E9589]">
                    Toggle DLL/ASI plugins inside bin\mods\ without deleting files.
                  </p>
                </div>
                <button
                  onClick={() => invoke("open_folder", { cfg, kind: "runtime" })}
                  className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#E4B86A] flex items-center gap-1.5 cursor-pointer"
                >
                  <FolderOpen className="w-3.5 h-3.5" /> Open Runtime Folder
                </button>
              </div>
              <div className="p-4 flex-1 overflow-y-auto">
                {mods.length === 0 ? (
                  <div className="h-full flex items-center justify-center text-[12.5px] text-[#8E8579]">
                    No mods detected in bin\mods\.
                  </div>
                ) : (
                  <div className="space-y-2">
                    {mods.map((m) => (
                      <div
                        key={m.name}
                        className="flex items-center justify-between px-4 py-2.5 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08]"
                      >
                        <div className="truncate pr-2">
                          <div className="text-[12.5px] font-mono text-[#F5F1EB] truncate">
                            {m.name}
                          </div>
                          <div className="text-[11px] text-[#8E8579]">{m.sizeKb} KB</div>
                        </div>
                        <button
                          onClick={async () => {
                            try {
                              const next = await invoke<ModEntry[]>("toggle_mod", {
                                cfg,
                                name: m.name,
                              });
                              setMods(next);
                            } catch (e) {
                              notify(String(e), "err");
                            }
                          }}
                          className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
                            m.enabled
                              ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                              : "bg-[#1A1714] border border-[#F5E8D0]/10 text-[#8E8579]"
                          }`}
                        >
                          {m.enabled ? "Enabled" : "Disabled"}
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
            {viseItems.length > 0 && (
              <div className="noir-panel rounded-xl overflow-hidden">
                <div className="px-5 py-2.5 border-b border-[#F5E8D0]/[0.1] bg-[#161310] flex items-center justify-between">
                  <span className="text-[13px] font-semibold text-[#F5F1EB]">
                    VISE Plugins &amp; Scripts ({viseItems.length})
                  </span>
                  <span className="text-[10.5px] font-mono text-[#8E8579]">bin\vise\</span>
                </div>
                <div className="divide-y divide-[#F5E8D0]/[0.05]">
                  {viseItems.map((v) => (
                    <div
                      key={`${v.kind}-${v.name}`}
                      className="flex items-center justify-between px-5 py-2"
                    >
                      <div className="min-w-0">
                        <div className="text-[12px] font-mono text-[#F5F1EB] truncate">
                          {v.name}
                        </div>
                        <div className="text-[10.5px] text-[#8E8579]">
                          {v.kind} · {v.sizeKb} KB
                        </div>
                      </div>
                      <button
                        onClick={async () => {
                          try {
                            const next = await invoke<ViseItem[]>("toggle_vise_item", {
                              cfg,
                              kind: v.kind,
                              name: v.name,
                            });
                            setViseItems(next);
                          } catch (e) {
                            notify(String(e), "err");
                          }
                        }}
                        className={`px-3 py-1 rounded-lg text-[11px] font-medium cursor-pointer ${
                          v.enabled
                            ? "bg-emerald-500/15 border border-emerald-400/30 text-emerald-300"
                            : "bg-[#1A1714] border border-[#F5E8D0]/10 text-[#8E8579]"
                        }`}
                      >
                        {v.enabled ? "Enabled" : "Disabled"}
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>
        ) : (
          <ScreenshotsPanel cfg={cfg} notify={notify} />
        )}
      </div>
    </div>
  );
}
