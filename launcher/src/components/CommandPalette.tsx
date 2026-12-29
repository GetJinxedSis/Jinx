import { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  FolderOpen,
  Gamepad2,
  Play,
  Search,
  Settings,
  Sparkles,
  Square,
  SlidersHorizontal,
  Wrench,
  X,
  Zap,
} from "lucide-react";

export interface CommandItem {
  id: string;
  label: string;
  subtitle?: string;
  category: "Action" | "Navigate" | "Preset" | "Setting";
  keywords?: string;
  run: () => void;
}

interface Props {
  open: boolean;
  items: CommandItem[];
  onClose: () => void;
}

export function CommandPalette({ open, items, onClose }: Props) {
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setCursor(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return items.slice(0, 14);
    return items
      .filter((it) => {
        const hay = `${it.label} ${it.subtitle ?? ""} ${it.category} ${it.keywords ?? ""}`.toLowerCase();
        return q.split(/\s+/).every((part) => hay.includes(part));
      })
      .slice(0, 14);
  }, [items, query]);

  useEffect(() => {
    setCursor(0);
  }, [query]);

  if (!open) return null;

  const iconFor = (cat: CommandItem["category"], id: string) => {
    if (id.includes("stop")) return <Square className="w-3.5 h-3.5 text-rose-400" />;
    if (id.includes("launch") || id.includes("focus")) return <Play className="w-3.5 h-3.5 text-[var(--accent)]" />;
    if (id.includes("recommend")) return <Sparkles className="w-3.5 h-3.5 text-[var(--accent)]" />;
    if (id.includes("folder")) return <FolderOpen className="w-3.5 h-3.5 text-[var(--accent)]" />;
    switch (cat) {
      case "Preset":
        return <Zap className="w-3.5 h-3.5 text-[var(--accent)]" />;
      case "Setting":
        return <SlidersHorizontal className="w-3.5 h-3.5 text-emerald-300" />;
      case "Navigate":
        return id.includes("telemetry") ? (
          <Activity className="w-3.5 h-3.5 text-[var(--accent)]" />
        ) : id.includes("settings") ? (
          <Settings className="w-3.5 h-3.5 text-[var(--accent)]" />
        ) : (
          <Gamepad2 className="w-3.5 h-3.5 text-[var(--accent)]" />
        );
      default:
        return <Wrench className="w-3.5 h-3.5 text-[var(--accent)]" />;
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-24 bg-black/65 backdrop-blur-sm px-4"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="carbon-panel w-full max-w-xl rounded-2xl overflow-hidden border border-[var(--accent-border)] shadow-2xl">
        <div className="flex items-center gap-2.5 px-4 py-3 border-b border-white/10 bg-[#101014]">
          <Search className="w-4 h-4 text-[var(--accent)] shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.preventDefault();
                onClose();
              } else if (e.key === "ArrowDown") {
                e.preventDefault();
                setCursor((c) => (filtered.length ? (c + 1) % filtered.length : 0));
              } else if (e.key === "ArrowUp") {
                e.preventDefault();
                setCursor((c) => (filtered.length ? (c + filtered.length - 1) % filtered.length : 0));
              } else if (e.key === "Enter" && filtered[cursor]) {
                e.preventDefault();
                filtered[cursor].run();
                onClose();
              }
            }}
            placeholder="Jump to setting, switch preset, launch game, open logs…"
            className="flex-1 bg-transparent text-[13.5px] text-[#F4F4F6] placeholder-[#71717A] focus:outline-none"
          />
          <kbd className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[#0C0C10] border border-white/15 text-[#71717A]">
            ESC
          </kbd>
          <button
            type="button"
            onClick={onClose}
            className="text-[#71717A] hover:text-[#F4F4F6] p-1 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="max-h-[380px] overflow-y-auto py-1.5 bg-[#0C0C10]">
          {filtered.length === 0 ? (
            <div className="px-4 py-8 text-center text-[12.5px] text-[#71717A]">
              No matching commands or settings for &ldquo;{query}&rdquo;.
            </div>
          ) : (
            filtered.map((item, idx) => {
              const active = idx === cursor;
              return (
                <button
                  key={item.id}
                  type="button"
                  onMouseEnter={() => setCursor(idx)}
                  onClick={() => {
                    item.run();
                    onClose();
                  }}
                  className={`w-full px-4 py-2.5 flex items-center justify-between gap-3 text-left cursor-pointer transition-colors ${
                    active
                      ? "bg-[var(--accent-soft)] border-l-2 border-l-[var(--accent)]"
                      : "border-l-2 border-l-transparent hover:bg-white/[0.04]"
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <span className="shrink-0">{iconFor(item.category, item.id)}</span>
                    <div className="min-w-0">
                      <div className="text-[13px] font-medium text-[#F4F4F6] truncate">
                        {item.label}
                      </div>
                      {item.subtitle && (
                        <div className="text-[11px] text-[#71717A] truncate">
                          {item.subtitle}
                        </div>
                      )}
                    </div>
                  </div>
                  <span className="text-[9.5px] font-mono uppercase tracking-wider px-2 py-0.5 rounded bg-[#16161C] border border-white/10 text-[#A1A1AA] shrink-0">
                    {item.category}
                  </span>
                </button>
              );
            })
          )}
        </div>

        <div className="px-4 py-2 border-t border-white/[0.08] bg-[#101014] flex items-center justify-between text-[10.5px] font-mono text-[#71717A]">
          <span>↑↓ Navigate · Enter Execute · Esc Close</span>
          <span>Ctrl+K anywhere</span>
        </div>
      </div>
    </div>
  );
}
