import { ReactNode } from "react";
import { RotateCcw } from "lucide-react";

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
  dimmed,
  children,
}: {
  title: string;
  description?: string;
  badge?: string;
  dimmed?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className={`noir-panel rounded-2xl overflow-hidden transition-opacity ${
        dimmed ? "opacity-65 hover:opacity-100" : ""
      }`}
    >
      <div className="px-6 py-4 border-b border-[#F5E8D0]/[0.08] flex items-center justify-between gap-4 bg-[#14120F]/55">
        <div>
          <h3 className="text-[14px] font-semibold text-[#F5F1EB]">{title}</h3>
          {description && (
            <p className="text-[12px] text-[#A39A8E] mt-0.5">{description}</p>
          )}
        </div>
        {badge && (
          <span className="text-[10.5px] font-mono px-2.5 py-1 rounded-full bg-[#E4B86A]/10 border border-[#E4B86A]/25 text-[#F3D59B] shrink-0">
            {badge}
          </span>
        )}
      </div>
      <div className="divide-y divide-[#F5E8D0]/[0.06]">{children}</div>
    </div>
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
  children: ReactNode;
}) {
  return (
    <div
      title={tooltip}
      className={`px-6 py-4 flex flex-col gap-3 transition-colors border-l-2 ${
        isModified
          ? "border-l-[#E4B86A] bg-[#E4B86A]/[0.04]"
          : "border-l-transparent hover:bg-[#F5E8D0]/[0.02]"
      } ${dimmed ? "opacity-55 hover:opacity-95" : ""}`}
    >
      <div className="flex items-start justify-between gap-4">
        <div className="min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <span className="text-[13.5px] font-medium text-[#F5F1EB]">
              {label}
            </span>
            {f10Live && (
              <span
                title="Synced to settings.ini on launch — still editable live in-game via the F10 menu"
                className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/12 border border-emerald-400/25 text-emerald-300"
              >
                F10 Live
              </span>
            )}
            {isModified && (
              <span
                title={
                  defaultLabel
                    ? `Changed from preset default (${defaultLabel})`
                    : "Changed from preset default"
                }
                className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/18 border border-[#E4B86A]/45 text-[#F3D59B]"
              >
                Modified
              </span>
            )}
          </div>
          <p className="text-[12px] text-[#A39A8E] mt-0.5 leading-relaxed">
            {description}
          </p>
        </div>

        {isModified && onReset && (
          <button
            type="button"
            onClick={onReset}
            title={
              defaultLabel
                ? `Reset to preset default (${defaultLabel})`
                : "Reset to preset default"
            }
            className="shrink-0 px-2.5 py-1 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#E4B86A]/30 text-[11px] text-[#F3D59B] flex items-center gap-1 cursor-pointer transition-colors"
          >
            <RotateCcw className="w-3 h-3" />
            Reset
          </button>
        )}
      </div>

      <div>{children}</div>
    </div>
  );
}

export function ChoicePills({
  value,
  defaultValue,
  options,
  onChange,
  disabled,
}: {
  value: string;
  defaultValue?: string;
  options: ChoiceOption[];
  onChange: (val: string) => void;
  disabled?: boolean;
}) {
  const cur = value.toLowerCase();
  const def = defaultValue?.toLowerCase();
  const selectedOpt = options.find((o) => o.value.toLowerCase() === cur);

  return (
    <div className="space-y-1.5">
      <div className="flex flex-wrap gap-1.5">
        {options.map((opt) => {
          const optLc = opt.value.toLowerCase();
          const selected = cur === optLc;
          const isPresetDefault = def !== undefined && def === optLc;
          const tip = [
            opt.tooltip,
            isPresetDefault ? "Preset default option" : undefined,
          ]
            .filter(Boolean)
            .join(" · ");

          return (
            <button
              key={opt.value}
              type="button"
              disabled={disabled}
              title={tip || undefined}
              onClick={() => onChange(opt.value)}
              className={`group relative px-3 py-1.5 rounded-lg text-[12px] border transition-all flex items-center gap-1.5 disabled:opacity-40 cursor-pointer ${
                selected
                  ? "bg-[#E4B86A] text-[#0B0A09] border-[#E4B86A] font-semibold shadow-[0_2px_12px_-3px_rgba(228,184,106,0.55)]"
                  : isPresetDefault
                    ? "bg-[#191612] text-[#F3D59B] border-[#E4B86A]/35 border-dashed hover:bg-[#241F19]"
                    : "bg-[#0F0E0C] text-[#C8BFB3] border-[#F5E8D0]/10 hover:border-[#F5E8D0]/28 hover:text-[#F5F1EB] hover:bg-[#181512]"
              }`}
            >
              {isPresetDefault && (
                <span
                  className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                    selected ? "bg-[#0B0A09]" : "bg-[#E4B86A]"
                  }`}
                />
              )}
              <span>{opt.label}</span>
            </button>
          );
        })}
      </div>
      {selectedOpt?.tooltip && (
        <div className="text-[11px] text-[#8E8579] pl-0.5">
          {selectedOpt.tooltip}
        </div>
      )}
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
}: {
  label: string;
  description: string;
  tooltip?: string;
  f10Live?: boolean;
  checked: boolean;
  defaultValue: boolean;
  onChange: (v: boolean) => void;
  dimmed?: boolean;
}) {
  const isModified = checked !== defaultValue;
  return (
    <div
      title={tooltip}
      className={`px-6 py-4 flex items-center justify-between gap-6 transition-colors border-l-2 ${
        isModified
          ? "border-l-[#E4B86A] bg-[#E4B86A]/[0.04]"
          : "border-l-transparent hover:bg-[#F5E8D0]/[0.02]"
      } ${dimmed ? "opacity-55 hover:opacity-95" : ""}`}
    >
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-[13.5px] font-medium text-[#F5F1EB]">
            {label}
          </span>
          {f10Live && (
            <span
              title="Synced to settings.ini on launch — still editable live in-game via the F10 menu"
              className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/12 border border-emerald-400/25 text-emerald-300"
            >
              F10 Live
            </span>
          )}
          <span
            title="Preset default state"
            className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[#F5E8D0]/[0.05] text-[#8E8579]"
          >
            Preset: {defaultValue ? "ON" : "OFF"}
          </span>
          {isModified && (
            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-[#E4B86A]/18 border border-[#E4B86A]/45 text-[#F3D59B]">
              Modified
            </span>
          )}
        </div>
        <p className="text-[12px] text-[#A39A8E] mt-0.5 leading-relaxed">
          {description}
        </p>
      </div>

      <div className="flex items-center gap-2.5 shrink-0">
        {isModified && (
          <button
            type="button"
            onClick={() => onChange(defaultValue)}
            title={`Reset to preset default (${defaultValue ? "ON" : "OFF"})`}
            className="px-2 py-1 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#E4B86A]/30 text-[11px] text-[#F3D59B] flex items-center gap-1 cursor-pointer"
          >
            <RotateCcw className="w-3 h-3" />
          </button>
        )}
        <div className="flex items-center rounded-lg p-0.5 bg-[#0F0E0C] border border-[#F5E8D0]/12">
          <button
            type="button"
            onClick={() => onChange(false)}
            title={!defaultValue ? "Preset default" : undefined}
            className={`px-3 py-1 rounded-md text-[11.5px] font-medium transition-colors flex items-center gap-1 cursor-pointer ${
              !checked
                ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                : "text-[#A39A8E] hover:text-[#F5F1EB]"
            }`}
          >
            {!defaultValue && (
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  !checked ? "bg-[#0B0A09]" : "bg-[#E4B86A]"
                }`}
              />
            )}
            Off
          </button>
          <button
            type="button"
            onClick={() => onChange(true)}
            title={defaultValue ? "Preset default" : undefined}
            className={`px-3 py-1 rounded-md text-[11.5px] font-medium transition-colors flex items-center gap-1 cursor-pointer ${
              checked
                ? "bg-[#E4B86A] text-[#0B0A09] font-semibold"
                : "text-[#A39A8E] hover:text-[#F5F1EB]"
            }`}
          >
            {defaultValue && (
              <span
                className={`w-1.5 h-1.5 rounded-full ${
                  checked ? "bg-[#0B0A09]" : "bg-[#E4B86A]"
                }`}
              />
            )}
            On
          </button>
        </div>
      </div>
    </div>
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
    >
      <div className="flex items-center gap-4 max-w-xl">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
          className="flex-1 accent-[#E4B86A] cursor-pointer"
        />
        <span className="min-w-[82px] text-right font-mono text-[12.5px] text-[#F3D59B] px-2.5 py-1 rounded-lg bg-[#0F0E0C] border border-[#F5E8D0]/12">
          {formatValue(value)}
        </span>
        <span className="text-[11px] font-mono text-[#8E8579] shrink-0">
          Preset: {formatValue(defaultValue)}
        </span>
      </div>
    </SettingRow>
  );
}
