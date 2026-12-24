import { ReactNode, createContext, useContext, useState } from "react";
import { ChevronDown, ChevronRight, RotateCcw } from "lucide-react";

const SectionLayoutContext = createContext<"stack" | "grid">("stack");

export interface ChoiceOption {
  value: string;
  label: string;
  tooltip?: string;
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
    ? "border-l-[3px] border-l-[#E4B86A]"
    : scope === "rig"
      ? "border-l-[3px] border-l-emerald-400/75"
      : "border-l-[3px] border-l-[#E4B86A]/60";

  return (
    <section
      className={`noir-panel rounded-xl overflow-hidden transition-opacity ${
        layout === "grid" ? "@container " : ""
      }${dimmed ? "opacity-65 hover:opacity-100" : ""}`}
    >
      <div
        onClick={collapsible ? () => setCollapsed((v) => !v) : undefined}
        className={`px-5 py-3 border-b border-[#F5E8D0]/[0.12] flex items-center justify-between gap-4 bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] ${accentBorder} ${
          collapsible ? "cursor-pointer hover:brightness-110" : ""
        }`}
      >
        <div className="min-w-0 flex items-center gap-2.5">
          {collapsible && (
            <span className="text-[#A39A8E] shrink-0">
              {collapsed ? <ChevronRight className="w-4 h-4" /> : <ChevronDown className="w-4 h-4" />}
            </span>
          )}
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              {scope && (
                <span
                  className={`text-[9.5px] font-mono uppercase tracking-[0.16em] px-1.5 py-0.5 rounded font-semibold ${
                    isPreset
                      ? "bg-[#E4B86A]/18 text-[#F3D59B] border border-[#E4B86A]/35"
                      : "bg-emerald-500/12 text-emerald-300 border border-emerald-400/25"
                  }`}
                >
                  {isPreset ? "Preset" : "PC Rig"}
                </span>
              )}
              <h3 className="text-[14.5px] font-semibold tracking-tight text-[#FBF7F0]">
                {title}
              </h3>
            </div>
            {description && (
              <p className="text-[11.5px] text-[#9E9589] mt-0.5 truncate">{description}</p>
            )}
          </div>
        </div>
        {badge && (
          <span className="text-[10px] font-mono uppercase tracking-wider px-2.5 py-1 rounded-full bg-[#0F0E0C]/80 border border-[#F5E8D0]/12 text-[#C8BFB3] shrink-0">
            {badge}
          </span>
        )}
      </div>
      {!collapsed && (
        <SectionLayoutContext.Provider value={layout}>
          {layout === "grid" ? (
            <div className="grid grid-cols-1 @3xl:grid-cols-2 gap-px bg-[#F5E8D0]/[0.06]">
              {children}
            </div>
          ) : (
            <div className="divide-y divide-[#F5E8D0]/[0.05]">{children}</div>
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

  const surfaceClass = isGridSection
    ? isModified
      ? "border-l-[#E4B86A] bg-[#1B1711] hover:bg-[#211C15]"
      : "border-l-transparent bg-[#141210] hover:bg-[#191613]"
    : isModified
      ? "border-l-[#E4B86A] bg-[#E4B86A]/[0.045]"
      : "border-l-transparent hover:bg-[#F5E8D0]/[0.02]";

  return (
    <div
      title={tooltip}
      className={`${inGrid ? "px-4 py-2.5" : "px-5 py-2.5"} transition-colors border-l-2 ${
        isGridSection && fullWidth ? "@3xl:col-span-full " : ""
      }${
        stacked
          ? "flex flex-col gap-2"
          : inGrid
            ? "flex items-center justify-between gap-3"
            : "flex items-center justify-between gap-5"
      } ${surfaceClass} ${dimmed ? "opacity-50 hover:opacity-95" : ""}`}
    >
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5 flex-wrap">
          <span className="text-[13px] font-medium text-[#EFEAE2]">{label}</span>
          {f10Live && (
            <span
              title="Two-way synced with settings.ini — live edits in-game via F10 stay in sync"
              className="text-[9.5px] font-mono px-1.5 py-0.2 rounded bg-emerald-500/12 border border-emerald-400/25 text-emerald-300"
            >
              F10
            </span>
          )}
          {isModified && (
            <span
              title={
                defaultLabel
                  ? `Modified from default (${defaultLabel})`
                  : "Modified from default"
              }
              className="w-1.5 h-1.5 rounded-full bg-[#E4B86A] shrink-0"
            />
          )}
        </div>
        <p className="text-[11.5px] text-[#8E8579] leading-snug mt-0.5">{description}</p>
      </div>

      <div className={`flex items-center gap-2 ${stacked ? "w-full" : "shrink-0"}`}>
        {isModified && onReset && (
          <button
            type="button"
            onClick={onReset}
            title={
              defaultLabel
                ? `Reset to ${defaultLabel}`
                : "Reset to default"
            }
            className="p-1.5 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#E4B86A]/30 text-[#F3D59B] cursor-pointer transition-colors shrink-0"
          >
            <RotateCcw className="w-3 h-3" />
          </button>
        )}
        {children}
      </div>
    </div>
  );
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
  const cur = value.toLowerCase();
  const def = defaultValue?.toLowerCase();
  const selectedOpt = options.find((o) => o.value.toLowerCase() === cur);
  const totalChars = options.reduce((acc, o) => acc + o.label.length, 0);
  const useSegmented = isGrid
    ? !forceSelect && options.length <= 3 && totalChars <= 24
    : !forceSelect && options.length <= 4 && totalChars <= 36;

  if (useSegmented) {
    return (
      <div className="inline-flex items-center rounded-lg p-0.5 bg-[#0C0B09] border border-[#F5E8D0]/12">
        {options.map((opt) => {
          const optLc = opt.value.toLowerCase();
          const selected = cur === optLc;
          const isDef = def !== undefined && def === optLc;
          return (
            <button
              key={opt.value}
              type="button"
              disabled={disabled}
              title={opt.tooltip || undefined}
              onClick={() => onChange(opt.value)}
              className={`px-2.5 py-1 rounded-md text-[11.5px] transition-all flex items-center gap-1 disabled:opacity-40 cursor-pointer whitespace-nowrap ${
                selected
                  ? "bg-[#E4B86A] text-[#0B0A09] font-semibold shadow-sm"
                  : "text-[#B8AFA3] hover:text-[#F5F1EB] hover:bg-[#F5E8D0]/[0.05]"
              }`}
            >
              {isDef && !selected && (
                <span className="w-1 h-1 rounded-full bg-[#E4B86A]/80 shrink-0" />
              )}
              <span>{opt.label}</span>
            </button>
          );
        })}
      </div>
    );
  }

  return (
    <div className="relative" title={selectedOpt?.tooltip}>
      <select
        value={selectedOpt ? selectedOpt.value : value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        className={`appearance-none ${
          isGrid ? "min-w-[144px] max-w-[188px]" : "min-w-[185px] max-w-[240px]"
        } pl-3 pr-8 py-1.5 rounded-lg bg-[#0E0D0B] border border-[#F5E8D0]/15 hover:border-[#E4B86A]/45 focus:border-[#E4B86A] focus:outline-none text-[12px] font-medium text-[#F5F1EB] cursor-pointer disabled:opacity-40 transition-colors`}
      >
        {!selectedOpt && value && (
          <option value={value} className="bg-[#14120F] text-[#F5F1EB]">
            {value}
          </option>
        )}
        {options.map((opt) => {
          const isDef = def !== undefined && def === opt.value.toLowerCase();
          return (
            <option
              key={opt.value}
              value={opt.value}
              className="bg-[#14120F] text-[#F5F1EB]"
            >
              {opt.label}
              {isDef ? " •" : ""}
            </option>
          );
        })}
      </select>
      <ChevronDown className="w-3.5 h-3.5 text-[#A39A8E] pointer-events-none absolute right-2.5 top-1/2 -translate-y-1/2" />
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
      <div className="inline-flex items-center rounded-lg p-0.5 bg-[#0C0B09] border border-[#F5E8D0]/12">
        <button
          type="button"
          onClick={() => onChange(false)}
          className={`px-3 py-1 rounded-md text-[11.5px] font-medium transition-colors cursor-pointer ${
            !checked
              ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
              : "text-[#A39A8E] hover:text-[#F5F1EB]"
          }`}
        >
          Off
        </button>
        <button
          type="button"
          onClick={() => onChange(true)}
          className={`px-3 py-1 rounded-md text-[11.5px] font-medium transition-colors cursor-pointer ${
            checked
              ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
              : "text-[#A39A8E] hover:text-[#F5F1EB]"
          }`}
        >
          On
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
          className="flex-1 accent-[#E4B86A] cursor-pointer"
        />
        <span className="min-w-[62px] text-right font-mono text-[12px] text-[#F3D59B] px-2 py-1 rounded-md bg-[#0C0B09] border border-[#F5E8D0]/12">
          {formatValue(value)}
        </span>
      </div>
    </SettingRow>
  );
}
