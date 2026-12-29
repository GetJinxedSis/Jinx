import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Sparkles,
  RefreshCw,
  Upload,
  FolderOpen,
  RotateCcw,
  Trash2,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Layers,
  HardDrive,
  ShieldCheck,
  FileArchive,
  Check,
  Archive,
} from "lucide-react";
import {
  DiscoveredSaveSource,
  JinxConfig,
  SaveBackup,
  SaveImportResult,
  SaveScanResult,
} from "../types";

interface SavesPanelProps {
  cfg: JinxConfig;
  saveScan: SaveScanResult | null;
  scanning: boolean;
  backups: SaveBackup[];
  onRescan: (silent?: boolean) => Promise<void>;
  onImportComplete: (res: SaveImportResult) => void;
  onBackupsChange: (list: SaveBackup[]) => void;
  onNotify: (text: string, kind?: "ok" | "err") => void;
}

function categoryBadge(cat: string): { label: string; cls: string } {
  switch (cat) {
    case "launcher":
      return {
        label: "LAUNCHER",
        cls: "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]",
      };
    case "manager":
      return {
        label: "SAVE MANAGER",
        cls: "bg-sky-500/15 border-sky-400/30 text-sky-200",
      };
    case "backup":
      return {
        label: "BACKUP",
        cls: "bg-white/[0.06] border-white/15 text-[#A1A1AA]",
      };
    default:
      return {
        label: "FOLDER",
        cls: "bg-emerald-500/12 border-emerald-400/30 text-emerald-200",
      };
  }
}

export function SavesPanel({
  cfg,
  saveScan,
  scanning,
  backups,
  onRescan,
  onImportComplete,
  onBackupsChange,
  onNotify,
}: SavesPanelProps) {
  const [busyId, setBusyId] = useState<string | null>(null);
  const [expandedIds, setExpandedIds] = useState<Record<string, boolean>>({});
  const [activeSlotsOpen, setActiveSlotsOpen] = useState(false);
  const [selectedSlots, setSelectedSlots] = useState<Record<string, string[]>>({});
  const [showBackupsInFinder, setShowBackupsInFinder] = useState(false);
  const [backupsOpen, setBackupsOpen] = useState(true);

  const toggleExpanded = (id: string) => {
    setExpandedIds((prev) => ({ ...prev, [id]: !prev[id] }));
  };

  const toggleSlotSelect = (sourceId: string, containerPath: string) => {
    setSelectedSlots((prev) => {
      const cur = prev[sourceId] ?? [];
      const exists = cur.includes(containerPath);
      const next = exists ? cur.filter((p) => p !== containerPath) : [...cur, containerPath];
      return { ...prev, [sourceId]: next };
    });
  };

  const handleImportFull = async (src: DiscoveredSaveSource) => {
    setBusyId(src.id);
    try {
      const res = await invoke<SaveImportResult>("import_discovered_save", {
        cfg,
        savesUserDir: src.savesUserDir,
        storageDir: src.storageDir,
        sourceLabel: src.sourceLabel,
        includeStorage: src.hasStorage,
      });
      onImportComplete(res);
      onNotify(res.message);
    } catch (e) {
      onNotify(String(e), "err");
    } finally {
      setBusyId(null);
    }
  };

  const handleImportSelectedSlots = async (src: DiscoveredSaveSource) => {
    const picked = selectedSlots[src.id] ?? [];
    if (picked.length === 0) {
      onNotify("Select at least one save slot first.", "err");
      return;
    }
    setBusyId(`slots:${src.id}`);
    try {
      const res = await invoke<SaveImportResult>("import_save_slots", {
        cfg,
        containerPaths: picked,
        sourceLabel: src.sourceLabel,
      });
      setSelectedSlots((prev) => ({ ...prev, [src.id]: [] }));
      onImportComplete(res);
      onNotify(res.message);
    } catch (e) {
      onNotify(String(e), "err");
    } finally {
      setBusyId(null);
    }
  };

  const handleBrowseFolder = async () => {
    try {
      const picked = await invoke<string | null>("pick_folder", {
        title: "Select folder containing saves (runtime root, data/, saves/, or SARC* folder)",
      });
      if (!picked) return;
      setBusyId("browse");
      const [list, msg] = await invoke<[SaveBackup[], string]>("import_saves_from_dir", {
        cfg,
        sourceDir: picked,
      });
      onBackupsChange(list);
      await onRescan(true);
      onNotify(msg);
    } catch (e) {
      onNotify(String(e), "err");
    } finally {
      setBusyId(null);
    }
  };

  const handleBackupNow = async () => {
    setBusyId("backup");
    try {
      const list = await invoke<SaveBackup[]>("create_save_backup", { cfg });
      onBackupsChange(list);
      await onRescan(true);
      onNotify("Save snapshot created");
    } catch (e) {
      onNotify(String(e), "err");
    } finally {
      setBusyId(null);
    }
  };

  const recommended = useMemo(
    () => saveScan?.sources.find((s) => s.isRecommended) ?? null,
    [saveScan]
  );

  const otherSources = useMemo(() => {
    if (!saveScan) return [];
    return saveScan.sources.filter((s) => {
      if (s.isRecommended) return false;
      if (!showBackupsInFinder && s.category === "backup") return false;
      return true;
    });
  }, [saveScan, showBackupsInFinder]);

  const hiddenBackupCount = useMemo(() => {
    if (!saveScan) return 0;
    return saveScan.sources.filter((s) => !s.isRecommended && s.category === "backup").length;
  }, [saveScan]);

  const active = saveScan?.active ?? null;

  const renderSlotList = (src: DiscoveredSaveSource) => {
    const picked = selectedSlots[src.id] ?? [];
    const importingSlots = busyId === `slots:${src.id}`;
    return (
      <div className="mt-3 pt-3 border-t border-white/[0.08] space-y-2">
        <div className="flex items-center justify-between gap-2">
          <div className="text-[11px] text-[#A1A1AA]">
            Pick individual slots to merge into Jinx (keeps your other slots &amp; settings):
          </div>
          <div className="flex items-center gap-2 shrink-0">
            {picked.length > 0 && (
              <button
                type="button"
                onClick={() => setSelectedSlots((p) => ({ ...p, [src.id]: [] }))}
                className="text-[11px] text-[#71717A] hover:text-[#F4F4F6] cursor-pointer"
              >
                Clear
              </button>
            )}
            <button
              type="button"
              disabled={picked.length === 0 || importingSlots}
              onClick={() => handleImportSelectedSlots(src)}
              className="px-2.5 py-1 rounded-lg bg-[var(--accent)] disabled:opacity-35 disabled:cursor-not-allowed text-[var(--cta-ink)] text-[11px] font-semibold cursor-pointer"
            >
              {importingSlots
                ? "Merging..."
                : `Import Selected (${picked.length})`}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 lg:grid-cols-2 gap-1.5 max-h-[240px] overflow-y-auto pr-1">
          {src.slots.map((slot) => {
            const isChecked = picked.includes(slot.containerPath);
            return (
              <button
                key={slot.containerPath}
                type="button"
                onClick={() => toggleSlotSelect(src.id, slot.containerPath)}
                className={`flex items-center justify-between gap-2.5 px-3 py-2 rounded-lg border text-left transition-colors cursor-pointer ${
                  isChecked
                    ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[#F4F4F6]"
                    : "bg-[#101014] border-white/[0.07] hover:border-white/20 text-[#D4D4D8]"
                }`}
              >
                <div className="flex items-center gap-2.5 min-w-0">
                  <span
                    className={`w-4 h-4 rounded flex items-center justify-center shrink-0 border ${
                      isChecked
                        ? "bg-[var(--accent)] border-[var(--accent)] text-[var(--cta-ink)]"
                        : "bg-[#08080A] border-white/20"
                    }`}
                  >
                    {isChecked && <Check className="w-3 h-3 stroke-[3]" />}
                  </span>
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[12px] font-medium truncate">
                        {slot.displayMission}
                      </span>
                      {slot.isAutosave && (
                        <span className="px-1.5 py-0.2 rounded text-[9px] font-mono uppercase bg-[var(--accent-soft)] text-[var(--accent-hi)] shrink-0">
                          AUTO
                        </span>
                      )}
                    </div>
                    <div className="text-[10.5px] font-mono text-[#71717A]">
                      Slot {String(slot.slot).padStart(2, "0")} · {slot.savedFormatted}
                    </div>
                  </div>
                </div>
                <div className="shrink-0 text-right">
                  <span className="text-[11.5px] font-mono font-semibold text-[var(--accent)]">
                    {slot.completionPct}%
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      </div>
    );
  };

  const renderSourceCard = (src: DiscoveredSaveSource, featured = false) => {
    const badge = categoryBadge(src.category);
    const isExpanded = !!expandedIds[src.id];
    const isImporting = busyId === src.id;
    const progressDelta =
      active?.hasSaves ? src.maxCompletionPct - active.maxCompletionPct : src.maxCompletionPct;

    return (
      <div
        key={src.id}
        className={`rounded-xl p-4 transition-colors ${
          featured
            ? "bg-gradient-to-br from-[#1D1D24]/95 via-[#131318] to-[#101014] border border-[var(--accent-border)] shadow-[0_8px_28px_-12px_var(--accent-glow)]"
            : `bg-[#0C0C10] border border-white/[0.09] hover:border-white/[0.18] ${isExpanded ? "lg:col-span-2" : ""}`
        }`}
      >
        <div className={`flex items-start justify-between gap-3 ${featured ? "gap-4" : "flex-wrap"}`}>
          <div className="min-w-0 flex-1 space-y-1.5">
            <div className="flex items-center flex-wrap gap-1.5">
              {featured && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[9.5px] font-mono font-semibold uppercase tracking-wider bg-[var(--accent)] text-[var(--cta-ink)]">
                  <Sparkles className="w-2.5 h-2.5" />
                  {src.isBetterThanActive
                    ? "Recommended · Best Progress"
                    : "Most Progressed Found"}
                </span>
              )}
              <span
                className={`px-2 py-0.5 rounded-full text-[9.5px] font-mono uppercase border ${badge.cls}`}
              >
                {badge.label}
              </span>
              {src.matchesActive && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[9.5px] font-mono bg-emerald-500/12 border border-emerald-400/30 text-emerald-300">
                  <CheckCircle2 className="w-2.5 h-2.5" /> Matches Active
                </span>
              )}
              {!src.matchesActive && src.isBetterThanActive && active?.hasSaves && (
                <span className="px-2 py-0.5 rounded-full text-[9.5px] font-mono bg-amber-500/15 border border-amber-400/35 text-amber-200">
                  {progressDelta > 0 ? `+${progressDelta}% Further` : "Newer Progress"}
                </span>
              )}
            </div>

            <div className="flex items-baseline gap-2.5 flex-wrap">
              <h3 className="text-[14px] font-semibold text-[#F4F4F6]">{src.sourceLabel}</h3>
              {src.bestSlot && (
                <span className="text-[12.5px] text-[var(--accent)] font-medium">
                  {src.bestSlot.displayMission}
                  {src.bestSlot.isAutosave ? " (Autosave)" : ""}
                </span>
              )}
            </div>

            <div className="flex items-center flex-wrap gap-x-3.5 gap-y-1 text-[11px] text-[#A1A1AA] font-mono">
              <span className="text-[var(--accent-hi)] font-semibold">
                {src.maxCompletionPct}% Complete
              </span>
              <span className="inline-flex items-center gap-1">
                <Layers className="w-3 h-3 text-[#71717A]" />
                {src.slotCount} slot{src.slotCount === 1 ? "" : "s"}
              </span>
              <span className="inline-flex items-center gap-1">
                <Clock className="w-3 h-3 text-[#71717A]" />
                {src.latestFormatted}
              </span>
              {src.hasStorage && (
                <span className="text-[#A1A1AA]">+ local storage</span>
              )}
            </div>

            <div
              className="text-[10.5px] font-mono text-[#71717A] truncate"
              title={src.rootPath}
            >
              {src.rootPath}
            </div>
          </div>

          <div className="flex items-center gap-1.5 shrink-0">
            <button
              type="button"
              title="Open save folder in Explorer"
              onClick={() =>
                invoke("open_save_path", { path: src.rootPath }).catch((e) =>
                  onNotify(String(e), "err")
                )
              }
              className="p-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/10 text-[#A1A1AA] hover:text-[#F4F4F6] cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => toggleExpanded(src.id)}
              className="px-2.5 py-1.5 rounded-lg bg-[#131318] hover:bg-[#1D1D24] border border-white/[0.12] text-[11.5px] text-[#D4D4D8] flex items-center gap-1 whitespace-nowrap cursor-pointer"
            >
              {isExpanded ? (
                <ChevronDown className="w-3.5 h-3.5 text-[var(--accent)]" />
              ) : (
                <ChevronRight className="w-3.5 h-3.5 text-[var(--accent)]" />
              )}
              Slots ({src.slotCount})
            </button>
            <button
              type="button"
              disabled={isImporting}
              onClick={() => handleImportFull(src)}
              className={`px-3 py-1.5 rounded-lg text-[11.5px] font-semibold whitespace-nowrap cursor-pointer disabled:opacity-45 ${
                featured && !src.matchesActive
                  ? "bg-[var(--accent)] hover:brightness-110 text-[var(--cta-ink)]"
                  : "bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)]"
              }`}
            >
              {isImporting
                ? "Importing..."
                : src.matchesActive
                  ? "Re-import"
                  : "Use This Save"}
            </button>
          </div>
        </div>

        {isExpanded && renderSlotList(src)}
      </div>
    );
  };

  return (
    <div className="carbon-panel rounded-xl overflow-hidden flex flex-col h-full">
      {/* Top Header */}
      <div className="px-5 py-3 border-b border-white/[0.12] border-l-[3px] border-l-[var(--accent)] bg-gradient-to-r from-[#1D1D24] via-[#16161C] to-[#101014] flex items-center justify-between gap-3 shrink-0">
        <div>
          <h2 className="text-[14.5px] font-semibold text-[#F4F4F6]">
            Smart Save Finder &amp; Backups
          </h2>
          <p className="text-[11.5px] text-[#A1A1AA]">
            Auto-scans launchers, VISaveManager &amp; local folders · ranks by story progress &amp; recency · keeps your in-game settings.
          </p>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            disabled={scanning}
            onClick={() => onRescan(false)}
            className="px-2.5 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/15 text-[11.5px] text-[#E4E4E7] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 text-[var(--accent)] ${scanning ? "animate-spin" : ""}`} />
            {scanning ? "Scanning..." : "Rescan"}
          </button>
          <button
            type="button"
            disabled={busyId === "browse"}
            onClick={handleBrowseFolder}
            className="px-2.5 py-1.5 rounded-lg bg-[#0C0C10] hover:bg-[#1D1D24] border border-white/15 text-[11.5px] text-[#E4E4E7] flex items-center gap-1.5 cursor-pointer"
          >
            <Upload className="w-3.5 h-3.5 text-[var(--accent)]" /> Browse Folder
          </button>
          <button
            type="button"
            disabled={busyId === "backup"}
            onClick={handleBackupNow}
            className="px-3 py-1.5 rounded-lg bg-[var(--accent)] hover:brightness-110 text-[var(--cta-ink)] text-[12px] font-semibold cursor-pointer"
          >
            + Backup Now
          </button>
        </div>
      </div>

      <div className="p-4 flex-1 overflow-y-auto space-y-5">
        {/* Active Save Banner */}
        <section className="rounded-xl bg-[#101014] border border-white/[0.1] p-4">
          <div className="flex items-center justify-between gap-3">
            <div className="flex items-center gap-3 min-w-0">
              <div
                className={`w-9 h-9 rounded-lg flex items-center justify-center shrink-0 border ${
                  active?.hasSaves
                    ? "bg-emerald-500/10 border-emerald-400/30 text-emerald-300"
                    : "bg-amber-500/10 border-amber-400/30 text-amber-300"
                }`}
              >
                <HardDrive className="w-4 h-4" />
              </div>
              <div className="min-w-0">
                <div className="flex items-center gap-2 flex-wrap">
                  <span className="text-[10px] font-mono uppercase tracking-[0.14em] text-[#71717A]">
                    Active Jinx Save
                  </span>
                  {active?.hasSaves && (
                    <span className="inline-flex items-center gap-1 text-[10px] font-mono text-emerald-300">
                      <ShieldCheck className="w-3 h-3" /> Loaded in runtime/data
                    </span>
                  )}
                </div>
                {active?.hasSaves ? (
                  <div className="flex items-baseline gap-2.5 flex-wrap mt-0.5">
                    <span className="text-[14px] font-semibold text-[#F4F4F6]">
                      {active.bestMission}
                    </span>
                    <span className="text-[12px] font-mono font-semibold text-[var(--accent)]">
                      {active.maxCompletionPct}%
                    </span>
                    <span className="text-[11px] font-mono text-[#71717A]">
                      {active.slotCount} slot{active.slotCount === 1 ? "" : "s"} · {active.latestFormatted}
                    </span>
                  </div>
                ) : (
                  <div className="text-[13px] text-amber-200/90 mt-0.5">
                    No active save slots in runtime/data yet — pick one below to import in one click.
                  </div>
                )}
              </div>
            </div>

            {active?.hasSaves && (
              <div className="flex items-center gap-2 shrink-0">
                <button
                  type="button"
                  onClick={() => setActiveSlotsOpen((v) => !v)}
                  className="px-2.5 py-1.5 rounded-lg bg-[#16161C] hover:bg-[#1D1D24] border border-white/[0.12] text-[11px] text-[#D4D4D8] flex items-center gap-1 cursor-pointer"
                >
                  {activeSlotsOpen ? (
                    <ChevronDown className="w-3.5 h-3.5 text-[var(--accent)]" />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5 text-[var(--accent)]" />
                  )}
                  Active Slots ({active.slotCount})
                </button>
              </div>
            )}
          </div>

          {active?.hasSaves && (
            <div className="mt-3 h-1.5 rounded-full bg-white/[0.07] overflow-hidden">
              <div
                className="h-full rounded-full bg-gradient-to-r from-[var(--accent-dim)] to-[var(--accent-hi)] transition-all"
                style={{ width: `${Math.max(2, Math.min(100, active.maxCompletionPct))}%` }}
              />
            </div>
          )}

          {active?.hasSaves && activeSlotsOpen && (
            <div className="mt-3 pt-3 border-t border-white/[0.07] grid grid-cols-1 lg:grid-cols-2 gap-1.5 max-h-[210px] overflow-y-auto pr-1">
              {active.slots.map((slot) => (
                <div
                  key={slot.containerPath}
                  className="flex items-center justify-between gap-2 px-3 py-1.5 rounded-lg bg-[#08080A] border border-white/[0.06]"
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="text-[12px] text-[#E4E4E7] truncate">
                        {slot.displayMission}
                      </span>
                      {slot.isAutosave && (
                        <span className="px-1.5 py-0.2 rounded text-[9px] font-mono uppercase bg-[var(--accent-soft)] text-[var(--accent-hi)]">
                          AUTO
                        </span>
                      )}
                    </div>
                    <div className="text-[10.5px] font-mono text-[#71717A]">
                      Slot {String(slot.slot).padStart(2, "0")} · {slot.savedFormatted}
                    </div>
                  </div>
                  <span className="text-[11.5px] font-mono font-semibold text-[var(--accent)] shrink-0">
                    {slot.completionPct}%
                  </span>
                </div>
              ))}
            </div>
          )}
        </section>

        {/* Smart Save Finder Results */}
        <section className="space-y-2.5">
          <div className="flex items-center justify-between gap-2 px-0.5">
            <div className="flex items-center gap-2">
              <Sparkles className="w-3.5 h-3.5 text-[var(--accent)]" />
              <span className="text-[11px] font-mono uppercase tracking-[0.16em] text-[var(--accent)]">
                Discovered Saves on This PC
              </span>
              {saveScan && (
                <span className="text-[10.5px] font-mono text-[#71717A]">
                  · {saveScan.sources.length} found in {saveScan.scannedMs} ms
                </span>
              )}
            </div>
            {hiddenBackupCount > 0 && (
              <button
                type="button"
                onClick={() => setShowBackupsInFinder((v) => !v)}
                className="text-[11px] font-mono text-[#A1A1AA] hover:text-[var(--accent-hi)] flex items-center gap-1 cursor-pointer"
              >
                <Archive className="w-3 h-3" />
                {showBackupsInFinder
                  ? "Hide backup snapshots"
                  : `Show ${hiddenBackupCount} older backup${hiddenBackupCount === 1 ? "" : "s"}`}
              </button>
            )}
          </div>

          {!saveScan && scanning ? (
            <div className="rounded-xl bg-[#0C0C10] border border-white/[0.08] p-6 text-center text-[12.5px] text-[#A1A1AA]">
              Scanning local launchers, VISaveManager &amp; save folders...
            </div>
          ) : !recommended && otherSources.length === 0 ? (
            <div className="rounded-xl bg-[#0C0C10] border border-white/[0.08] p-6 text-center text-[12.5px] text-[#71717A]">
              No external saves found automatically. Use <span className="text-[var(--accent)]">Browse Folder</span> above to import an extracted save folder manually.
            </div>
          ) : (
            <div className="space-y-2.5">
              {recommended && renderSourceCard(recommended, true)}
              {otherSources.length > 0 && (
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-2.5">
                  {otherSources.map((src) => renderSourceCard(src, false))}
                </div>
              )}
            </div>
          )}
        </section>

        {/* Save Backups Section */}
        <section className="space-y-2 pt-1">
          <button
            type="button"
            onClick={() => setBackupsOpen((v) => !v)}
            className="w-full flex items-center justify-between px-0.5 text-left cursor-pointer"
          >
            <div className="flex items-center gap-2">
              {backupsOpen ? (
                <ChevronDown className="w-3.5 h-3.5 text-[var(--accent)]" />
              ) : (
                <ChevronRight className="w-3.5 h-3.5 text-[var(--accent)]" />
              )}
              <FileArchive className="w-3.5 h-3.5 text-[var(--accent)]" />
              <span className="text-[11px] font-mono uppercase tracking-[0.16em] text-[var(--accent)]">
                Jinx Safety Backups ({backups.length})
              </span>
            </div>
            <span className="text-[10.5px] text-[#71717A]">
              Restoring always creates a safety snapshot first
            </span>
          </button>

          {backupsOpen &&
            (backups.length === 0 ? (
              <div className="rounded-xl bg-[#0C0C10] border border-white/[0.08] p-4 text-center text-[12px] text-[#71717A]">
                No snapshots yet. Click <span className="text-[var(--accent)]">+ Backup Now</span> or import a save to create one automatically.
              </div>
            ) : (
              <div className="space-y-1.5">
                {backups.map((b) => (
                  <div
                    key={b.name}
                    className="flex items-center justify-between gap-3 px-4 py-2.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]"
                  >
                    <div className="min-w-0">
                      <div className="text-[12.5px] font-mono text-[#F4F4F6] truncate">
                        {b.name}
                      </div>
                      <div className="text-[11px] text-[#71717A]">
                        {b.created} · {b.sizeMb.toFixed(1)} MB
                      </div>
                    </div>
                    <div className="flex items-center gap-1.5 shrink-0">
                      <button
                        type="button"
                        title="Restore this backup (creates a safety snapshot of current saves first)"
                        onClick={async () => {
                          try {
                            const list = await invoke<SaveBackup[]>("restore_save_backup", {
                              cfg,
                              name: b.name,
                            });
                            onBackupsChange(list);
                            await onRescan(true);
                            onNotify(`Restored "${b.name}" (previous saves backed up)`);
                          } catch (e) {
                            onNotify(String(e), "err");
                          }
                        }}
                        className="px-2.5 py-1 rounded-lg bg-[var(--accent-soft)] hover:bg-[var(--accent-soft)] border border-[var(--accent-border)] text-[var(--accent-hi)] text-[11px] font-medium flex items-center gap-1 cursor-pointer"
                      >
                        <RotateCcw className="w-3 h-3" /> Restore
                      </button>
                      <button
                        type="button"
                        title="Delete backup"
                        onClick={async () => {
                          try {
                            const list = await invoke<SaveBackup[]>("delete_save_backup", {
                              cfg,
                              name: b.name,
                            });
                            onBackupsChange(list);
                            await onRescan(true);
                            onNotify(`Deleted "${b.name}"`);
                          } catch (e) {
                            onNotify(String(e), "err");
                          }
                        }}
                        className="p-1.5 rounded-lg text-[#71717A] hover:text-rose-300 hover:bg-rose-950/40 cursor-pointer"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            ))}
        </section>
      </div>
    </div>
  );
}
