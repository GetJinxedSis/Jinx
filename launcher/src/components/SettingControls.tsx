import { CSSProperties, ReactNode, createContext, useContext, useState } from "react";
import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";

const SectionLayoutContext = createContext<"stack" | "grid">("stack");

export interface ChoiceOption {
  value: string;
  label: string;
  tooltip?: string;
  /** Additional stored values that should highlight this pill (e.g. legacy "default" mapped to "off"). */
  aliases?: string[];
}

export function matchesSettingFilter(
  search: string,
  modifiedOnly: boolean,
  isModified: boolean,
  ...haystacks: (string | undefined)[]
): boolean {
  if (modifiedOnly && !isModified) return false;
  const q = search.trim().toLowerCase();
  if (!q) return true;
  return haystacks.some((h) => h && h.toLowerCase().includes(q));
}

export function SectionCard({
  title,
  description,
  badge,
  scope,
  layout = "stack",
  collapsible,
  defaultCollapsed = false,
  dimmed,
  children,
}: {
  title: string;
  description?: string;
  badge?: string;
  scope?: "preset" | "rig";
  layout?: "stack" | "grid";
  collapsible?: boolean;
  defaultCollapsed?: boolean;
  dimmed?: boolean;
  children: ReactNode;
}) {
  const [collapsed, setCollapsed] = useState(defaultCollapsed);
  const isPreset = scope === "preset";
  const accentBorder = isPreset
    ? "border-l-2 border-l-[var(--accent)]"
    : scope === "rig"
      ? "border-l-2 border-l-emerald-400/80"
      : "border-l-2 border-l-white/20";

  return (
    <section
      className={`carbon-panel rounded-xl overflow-hidden transition-opacity ${
        layout === "grid" ? "@container " : ""
      }${dimmed ? "opacity-65 hover:opacity-100" : ""}`}
    >
      <div
        onClick={collapsible ? () => setCollapsed((v) => !v) : undefined}
        className={`px-5 py-3 border-b border-white/[0.07] flex items-center justify-between gap-4 bg-[#121217] ${accentBorder} ${
          collapsible ? "cursor-pointer hover:bg-[#17171E] transition-colors" : ""
        }`}
      >
        <div className="min-w-0 flex items-center gap-2.5">
          {collapsible && (
            <span className="text-[#A1A1AA] shrink-0">
              {collapsed ? <ChevronRight className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
            </span>
          )}
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              {scope && (
                <span
                  className={`text-[9.5px] font-mono uppercase tracking-[0.16em] px-1.5 py-0.5 rounded font-semibold ${
                    isPreset
                      ? "bg-[var(--accent-soft)] text-[var(--accent-hi)] border border-[var(--accent-border)]"
                      : "bg-emerald-500/12 text-emerald-300 border border-emerald-400/25"
                  }`}
                >
                  {isPreset ? "Preset" : "PC Rig"}
                </span>
              )}
              <h3 className="text-[14.5px] font-semibold tracking-tight text-[#F4F4F6]">
                {title}
              </h3>
            </div>
            {description && (
              <p className="text-[11.5px] text-[#A1A1AA] mt-0.5 truncate">{description}</p>
            )}
          </div>
        </div>
        {badge && (
          <span className="text-[10px] font-mono uppercase tracking-wider px-2.5 py-1 rounded-full bg-[#0C0C10] border border-white/[0.08] text-[#A1A1AA] shrink-0">
            {badge}
          </span>
        )}
      </div>
      {!collapsed && (
        <SectionLayoutContext.Provider value={layout}>
          {layout === "grid" ? (
            <div className="grid grid-cols-1 @3xl:grid-cols-2 gap-px bg-white/[0.06]">
              {children}
            </div>
          ) : (
            <div className="divide-y divide-white/[0.06]">{children}</div>
          )}
        </SectionLayoutContext.Provider>
      )}
    </section>
  );
}

export function SettingRow({
  label,
  description,
  tooltip,
  f10Live,
  isModified,
  onReset,
  defaultLabel,
  dimmed,
  stacked,
  fullWidth,
  children,
}: {
  label: string;
  description: string;
  tooltip?: string;
  f10Live?: boolean;
  isModified?: boolean;
  onReset?: () => void;
  defaultLabel?: string;
  dimmed?: boolean;
  stacked?: boolean;
  fullWidth?: boolean;
  children: ReactNode;
}) {
  const layout = useContext(SectionLayoutContext);
  const isGridSection = layout === "grid";
  const inGrid = isGridSection && !fullWidth;

  const surfaceClass = isModified
    ? "border-l-[var(--accent)] bg-[var(--accent-soft)]/[0.35] hover:bg-[var(--accent-soft)]/[0.5]"
    : "border-l-transparent bg-[#101014] hover:bg-[#16161C]";

  const rowTitle =
    [tooltip, defaultLabel ? `Default: ${defaultLabel}` : null].filter(Boolean).join(" · ") ||
    undefined;

  return (
    <div
      title={rowTitle}
      className={`${inGrid ? "px-4 py-3" : "px-5 py-3"} transition-colors border-l-2 ${
        isGridSection && fullWidth ? "@3xl:col-span-full " : ""
      }${
        stacked
          ? "flex flex-col gap-2.5 justify-between"
          : inGrid
            ? "flex items-center justify-between gap-3"
            : "flex items-center justify-between gap-5"
      } ${surfaceClass} ${dimmed ? "opacity-50 hover:opacity-95" : ""}`}
    >
      <div className="min-w-0 flex-1">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-1.5 flex-wrap min-w-0">
            <span className="text-[13px] font-medium text-[#F4F4F6]">{label}</span>
            {f10Live && (
              <span
                title="Two-way synced with settings.ini — live edits in-game via F10 stay in sync"
                className="text-[9.5px] font-mono px-1.5 py-0.2 rounded bg-emerald-500/12 border border-emerald-400/25 text-emerald-300"
              >
                F10
              </span>
            )}
          </div>
          {stacked && isModified && onReset && (
            <button
              type="button"
              onClick={onReset}
              title={defaultLabel ? `Reset to default (${defaultLabel})` : "Reset to default"}
              className="px-2 py-0.5 rounded-md bg-[#16161C] hover:bg-[#1D1D24] border border-[var(--accent-border)] text-[var(--accent-hi)] text-[10.5px] font-mono flex items-center gap-1 cursor-pointer transition-colors shrink-0"
            >
              <RotateCcw className="w-2.5 h-2.5" />
              Reset
            </button>
          )}
        </div>
        <p className="text-[11.5px] text-[#A1A1AA] leading-snug mt-0.5">{description}</p>
      </div>

      <div className={`flex items-center gap-2 ${stacked ? "w-full" : "shrink-0"}`}>
        {!stacked && isModified && onReset && (
          <button
            type="button"
            onClick={onReset}
            title={defaultLabel ? `Reset to default (${defaultLabel})` : "Reset to default"}
            className="p-1.5 rounded-lg bg-[#16161C] hover:bg-[#1D1D24] border border-[var(--accent-border)] text-[var(--accent-hi)] cursor-pointer transition-colors shrink-0"
          >
            <RotateCcw className="w-3 h-3" />
          </button>
        )}
        {children}
      </div>
    </div>
  );
}

function optionMatches(opt: ChoiceOption, rawVal: string): boolean {
  const target = rawVal.trim().toLowerCase();
  if (opt.value.toLowerCase() === target) return true;
  if (opt.aliases && opt.aliases.some((a) => a.toLowerCase() === target)) return true;
  return false;
}

export function ChoicePills({
  value,
  defaultValue,
  options,
  onChange,
  disabled,
  forceSelect,
}: {
  value: string;
  defaultValue?: string;
  options: ChoiceOption[];
  onChange: (val: string) => void;
  disabled?: boolean;
  forceSelect?: boolean;
}) {
  const layout = useContext(SectionLayoutContext);
  const isGrid = layout === "grid";
  const selectedOpt = options.find((o) => optionMatches(o, value));

  // Automatically use a sleek styled <select> dropdown for 6+ options (or when forceSelect is set).
  if (forceSelect || options.length >= 6) {
    return (
      <div className="relative w-full max-w-[260px]" title={selectedOpt?.tooltip}>
        <select
          value={selectedOpt ? selectedOpt.value : value}
          disabled={disabled}
          onChange={(e) => onChange(e.target.value)}
          className={`appearance-none w-full ${
            isGrid ? "min-w-[160px]" : "min-w-[200px]"
          } pl-3 pr-8 py-1.5 rounded-lg bg-[#0C0C10] border border-white/[0.12] hover:border-[var(--accent-border)] focus:border-[var(--accent)] focus:outline-none text-[12px] font-medium text-[#F4F4F6] cursor-pointer disabled:opacity-40 transition-colors`}
        >
          {!selectedOpt && value && (
            <option value={value} className="bg-[#15151A] text-[#F4F4F6]">
              {value}
            </option>
          )}
          {options.map((opt) => {
            const isDef = defaultValue !== undefined && optionMatches(opt, defaultValue);
            return (
              <option
                key={opt.value}
                value={opt.value}
                className="bg-[#15151A] text-[#F4F4F6]"
              >
                {opt.label}
                {isDef ? " (Default)" : ""}
              </option>
            );
          })}
        </select>
        <ChevronDown className="w-3.5 h-3.5 text-[#A1A1AA] pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2" />
      </div>
    );
  }

  return (
    <div className="inline-flex flex-wrap items-center gap-0.5 rounded-lg p-0.5 bg-[#0C0C10] border border-white/[0.08]">
      {options.map((opt) => {
        const selected = optionMatches(opt, value);
        const isDef = defaultValue !== undefined && optionMatches(opt, defaultValue);
        const tip = [opt.tooltip, isDef ? "Default" : null].filter(Boolean).join(" · ");
        return (
          <button
            key={opt.value}
            type="button"
            disabled={disabled}
            title={tip || undefined}
            onClick={() => onChange(opt.value)}
            className={`px-2.5 py-1 rounded-md text-[11.5px] transition-all flex items-center gap-1.5 disabled:opacity-40 cursor-pointer whitespace-nowrap ${
              selected
                ? "bg-[#F4F4F6] text-[#09090B] font-semibold shadow-sm"
                : "text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.05]"
            }`}
          >
            {isDef && (
              <span
                title="Default option"
                className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                  selected ? "bg-[#09090B]/55" : "bg-[var(--accent)]"
                }`}
              />
            )}
            <span>{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}

export function ToggleSettingRow({
  label,
  description,
  tooltip,
  f10Live,
  checked,
  defaultValue,
  onChange,
  dimmed,
  fullWidth,
}: {
  label: string;
  description: string;
  tooltip?: string;
  f10Live?: boolean;
  checked: boolean;
  defaultValue: boolean;
  onChange: (v: boolean) => void;
  dimmed?: boolean;
  fullWidth?: boolean;
}) {
  const isModified = checked !== defaultValue;
  return (
    <SettingRow
      label={label}
      description={description}
      tooltip={tooltip}
      f10Live={f10Live}
      isModified={isModified}
      defaultLabel={defaultValue ? "On" : "Off"}
      onReset={() => onChange(defaultValue)}
      dimmed={dimmed}
      fullWidth={fullWidth}
    >
      <div className="inline-flex items-center gap-2.5">
        <span
          className={`w-7 text-right font-mono text-[10.5px] tracking-wider ${
            checked ? "text-[#F4F4F6] font-semibold" : "text-[#71717A]"
          }`}
        >
          {checked ? "ON" : "OFF"}
        </span>
        <button
          type="button"
          role="switch"
          aria-checked={checked}
          aria-label={label}
          title={`Default: ${defaultValue ? "On" : "Off"}`}
          onClick={() => onChange(!checked)}
          className={`relative inline-flex items-center w-10 h-[22px] rounded-full transition-colors cursor-pointer shrink-0 ${
            checked
              ? "bg-[var(--accent)]"
              : "bg-[#22222B] ring-1 ring-inset ring-white/[0.12] hover:ring-white/[0.2]"
          }`}
        >
          <span
            className={`inline-block w-4 h-4 rounded-full bg-white shadow-sm transition-transform duration-150 ease-out ${
              checked ? "translate-x-[21px]" : "translate-x-[3px]"
            }`}
          />
        </button>
      </div>
    </SettingRow>
  );
}

export function SliderSettingRow({
  label,
  description,
  value,
  defaultValue,
  min,
  max,
  step,
  formatValue,
  onChange,
  dimmed,
  fullWidth = true,
}: {
  label: string;
  description: string;
  value: number;
  defaultValue: number;
  min: number;
  max: number;
  step: number;
  formatValue: (v: number) => string;
  onChange: (v: number) => void;
  dimmed?: boolean;
  fullWidth?: boolean;
}) {
  const isModified = Math.abs(value - defaultValue) > step * 0.25;
  const pct = max > min ? Math.max(0, Math.min(100, ((value - min) / (max - min)) * 100)) : 0;
  return (
    <SettingRow
      label={label}
      description={description}
      isModified={isModified}
      defaultLabel={formatValue(defaultValue)}
      onReset={() => onChange(defaultValue)}
      dimmed={dimmed}
      fullWidth={fullWidth}
    >
      <div className="flex items-center gap-3 w-[235px]">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          style={{ "--pct": `${pct}%` } as CSSProperties}
          className="carbon-range flex-1 cursor-pointer"
        />
        <span className="min-w-[64px] text-right font-mono text-[12px] text-[#F4F4F6] px-2 py-1 rounded-md bg-[#0C0C10] border border-white/[0.08] tabular-nums">
          {formatValue(value)}
        </span>
      </div>
    </SettingRow>
  );
}
