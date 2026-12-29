import type { ComponentType, ReactNode } from "react";

export interface SubNavItem<T extends string> {
  id: T;
  label: string;
  icon: ComponentType<{ className?: string }>;
  badge?: number | string | null;
  badgeTone?: "neutral" | "gold" | "amber" | "emerald";
}

interface SubNavBarProps<T extends string> {
  items: readonly SubNavItem<T>[];
  activeId: T;
  onChange: (id: T) => void;
  rightSlot?: ReactNode;
  maxWidthClass?: string;
}

const INACTIVE_BADGE_TONES: Record<NonNullable<SubNavItem<string>["badgeTone"]>, string> = {
  amber: "bg-amber-500/18 text-amber-200 border border-amber-400/30",
  emerald: "bg-emerald-500/15 text-emerald-300",
  gold: "bg-[var(--accent-soft)] text-[var(--accent-hi)] border border-[var(--accent-border)]",
  neutral: "bg-white/[0.07] text-[#A1A1AA]",
};

export function SubNavBar<T extends string>({
  items,
  activeId,
  onChange,
  rightSlot,
  maxWidthClass,
}: SubNavBarProps<T>) {
  return (
    <div className="border-b border-white/[0.07] bg-[#0D0D11]/85 backdrop-blur-md px-5 sm:px-6 shrink-0">
      <div
        className={`${maxWidthClass ?? "max-w-[1280px]"} mx-auto min-h-[44px] py-1.5 flex flex-wrap items-center justify-between gap-2.5`}
      >
        <div role="tablist" className="flex items-center gap-1 flex-wrap">
          {items.map((item) => {
            const Icon = item.icon;
            const active = item.id === activeId;
            const showBadge =
              item.badge !== undefined && item.badge !== null && item.badge !== "";
            const tone = item.badgeTone ?? "neutral";
            return (
              <button
                key={item.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => onChange(item.id)}
                className={`px-3 py-1.5 rounded-lg text-[12px] font-medium transition-colors flex items-center gap-1.5 cursor-pointer ${
                  active
                    ? "bg-[#F4F4F6] text-[#09090B] font-semibold shadow-sm"
                    : "text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.055]"
                }`}
              >
                <Icon className="w-3.5 h-3.5 shrink-0" />
                <span>{item.label}</span>
                {showBadge && (
                  <span
                    className={`px-1.5 py-0.2 rounded-full text-[10px] font-mono ${
                      active ? "bg-[#09090B]/15 text-[#09090B]" : INACTIVE_BADGE_TONES[tone]
                    }`}
                  >
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
        {rightSlot && <div className="flex items-center gap-2 flex-wrap">{rightSlot}</div>}
      </div>
    </div>
  );
}
