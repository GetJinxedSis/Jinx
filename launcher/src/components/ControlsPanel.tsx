import { type CSSProperties, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, ChevronRight, Keyboard, RotateCcw, Save, Sparkles, X } from "lucide-react";
import { BindingsConfigDto, ControlsConfig, JinxConfig } from "../types";

interface Props {
  cfg: JinxConfig;
  notify: (text: string, kind?: "ok" | "err") => void;
}

const ACTION_LABELS: [string, string][] = [
  ["move_up", "Move Forward"],
  ["move_down", "Move Backward"],
  ["move_left", "Move Left"],
  ["move_right", "Move Right"],
  ["sprint", "Sprint"],
  ["jump", "Jump"],
  ["crouch", "Crouch"],
  ["cover", "Take Cover"],
  ["reload", "Reload"],
  ["interact", "Interact"],
  ["enter_vehicle", "Enter / Exit Vehicle"],
  ["weapon_wheel", "Weapon Wheel"],
  ["look_behind", "Look Behind"],
  ["focus", "Special / Focus"],
  ["view", "Change Camera"],
  ["map", "Map"],
  ["pause", "Pause"],
  ["menu", "Menu"],
  ["confirm", "Confirm"],
  ["cancel", "Cancel"],
  ["aim_key", "Aim (Keyboard Alt)"],
  ["shoot_key", "Shoot (Keyboard Alt)"],
  ["melee", "Melee"],
  ["walk", "Walk Slowly"],
  ["horn", "Vehicle Horn"],
  ["headlights", "Headlights"],
  ["dpad_up", "D-Pad Up"],
  ["dpad_down", "D-Pad Down"],
  ["dpad_left", "D-Pad Left"],
  ["dpad_right", "D-Pad Right"],
];

const NATIVE_BUTTON_LABELS: [string, string][] = [
  ["MoveUp", "Move Up (W)"],
  ["MoveDown", "Move Down (S)"],
  ["MoveLeft", "Move Left (A)"],
  ["MoveRight", "Move Right (D)"],
  ["RT", "Shoot / Gas (RT)"],
  ["LT", "Aim / Brake (LT)"],
  ["RB", "Cover / RB"],
  ["LB", "Weapon Wheel / LB"],
  ["A", "Jump / Accept (A)"],
  ["B", "Crouch / Back (B)"],
  ["X", "Melee / Reload (X)"],
  ["Y", "Interact / Enter (Y)"],
  ["LS", "Sprint (LS)"],
  ["RS", "Look Behind / Focus (RS)"],
  ["View", "Map / View"],
  ["Menu", "Pause / Menu"],
  ["DpadUp", "D-Pad Up"],
  ["DpadDown", "D-Pad Down"],
  ["DpadLeft", "D-Pad Left"],
  ["DpadRight", "D-Pad Right"],
];

const MODERN_DEFAULTS: Record<string, string> = {
  move_up: "W",
  move_down: "S",
  move_left: "A",
  move_right: "D",
  sprint: "SHIFT",
  jump: "SPACE",
  crouch: "CTRL",
  cover: "Q",
  reload: "R",
  interact: "E",
  enter_vehicle: "F",
  weapon_wheel: "TAB",
  look_behind: "C",
  focus: "CAPSLOCK",
  view: "V",
  map: "M",
  pause: "P",
  menu: "ESC",
  confirm: "ENTER",
  cancel: "BACKSPACE",
  aim_key: "Z",
  shoot_key: "X",
  melee: "",
  walk: "",
  horn: "",
  headlights: "",
  dpad_up: "UP",
  dpad_down: "DOWN",
  dpad_left: "LEFT",
  dpad_right: "RIGHT",
};

function mapKeyEventToIni(e: KeyboardEvent): string {
  if (e.code === "Space") return "SPACE";
  if (e.code.startsWith("Shift")) return "SHIFT";
  if (e.code.startsWith("Control")) return "CTRL";
  if (e.code.startsWith("Alt")) return "ALT";
  if (e.code === "Escape") return "ESC";
  if (e.code === "Enter") return "ENTER";
  if (e.code === "Backspace") return "BACKSPACE";
  if (e.code === "Tab") return "TAB";
  if (e.code === "CapsLock") return "CAPSLOCK";
  if (e.code === "ArrowUp") return "UP";
  if (e.code === "ArrowDown") return "DOWN";
  if (e.code === "ArrowLeft") return "LEFT";
  if (e.code === "ArrowRight") return "RIGHT";
  if (e.code.startsWith("Key")) return e.code.slice(3).toUpperCase();
  if (e.code.startsWith("Digit")) return e.code.slice(5);
  return e.key.toUpperCase();
}

function splitPair(raw: string | undefined): [string, string] {
  if (!raw) return ["", ""];
  const parts = raw
    .split(",")
    .map((p) => p.trim())
    .filter((p) => p.length > 0 && p.toLowerCase() !== "none" && p.toLowerCase() !== "unbound");
  return [parts[0] ?? "", parts[1] ?? ""];
}

function joinPair(primary: string, secondary: string): string {
  const a = primary.trim();
  const b = secondary.trim();
  if (a && b && a.toUpperCase() !== b.toUpperCase()) return `${a}, ${b}`;
  return a || b;
}

type RecordTarget = {
  scope: "controls" | "native";
  key: string;
  slot: 0 | 1;
};

export function ControlsPanel({ cfg, notify }: Props) {
  const [mode, setMode] = useState<"native" | "legacy">("native");
  const [cc, setCc] = useState<ControlsConfig | null>(null);
  const [nb, setNb] = useState<BindingsConfigDto | null>(null);
  const [showRules, setShowRules] = useState(false);
  const [recording, setRecording] = useState<RecordTarget | null>(null);
  const [saving, setSaving] = useState(false);
  const [savingNative, setSavingNative] = useState(false);

  const load = async () => {
    try {
      const [ctrlData, bindData] = await Promise.all([
        invoke<ControlsConfig>("load_controls_ini", { cfg }),
        invoke<BindingsConfigDto>("load_bindings_ini", { cfg }),
      ]);
      setCc(ctrlData);
      setNb(bindData);
    } catch (e) {
      notify(String(e), "err");
    }
  };

  useEffect(() => {
    load();
  }, [cfg.runtimeDir]);

  const applyRecorded = (target: RecordTarget, token: string) => {
    if (target.scope === "controls") {
      setCc((prev) => {
        if (!prev) return prev;
        const pair = splitPair(prev.bindings[target.key]);
        pair[target.slot] = token;
        return {
          ...prev,
          profile: "custom",
          bindings: { ...prev.bindings, [target.key]: joinPair(pair[0], pair[1]) },
        };
      });
    } else {
      setNb((prev) => {
        if (!prev) return prev;
        const pair = splitPair(prev.buttons[target.key]);
        pair[target.slot] = token;
        return {
          ...prev,
          scheme: "custom",
          buttons: { ...prev.buttons, [target.key]: joinPair(pair[0], pair[1]) },
        };
      });
    }
    setRecording(null);
  };

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setRecording(null);
        return;
      }
      applyRecorded(recording, mapKeyEventToIni(e));
    };
    const onMouse = (e: MouseEvent) => {
      const allowPrimary = recording.scope === "native";
      if (!allowPrimary && (e.button === 0 || e.button === 2)) return;
      const map: Record<number, string> = {
        0: "Mouse1",
        1: "Mouse3",
        2: "Mouse2",
        3: "Mouse4",
        4: "Mouse5",
      };
      const val = map[e.button];
      if (val) {
        e.preventDefault();
        e.stopPropagation();
        applyRecorded(recording, val);
      }
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("mousedown", onMouse, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("mousedown", onMouse, true);
    };
  }, [recording]);

  const handleSave = async () => {
    if (!cc) return;
    setSaving(true);
    try {
      const msg = await invoke<string>("save_controls_ini", { cfg, controls: cc });
      notify(msg, "ok");
      await load();
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setSaving(false);
    }
  };

  const handleSaveNative = async () => {
    if (!nb) return;
    setSavingNative(true);
    try {
      const msg = await invoke<string>("save_bindings_ini", { cfg, bindings: nb });
      notify(msg, "ok");
      await load();
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setSavingNative(false);
    }
  };

  const handleNativePreset = async (preset: "rdr2" | "default" | "classic") => {
    setSavingNative(true);
    try {
      const next = await invoke<BindingsConfigDto>("apply_bindings_preset", { cfg, preset });
      setNb(next);
      notify(`Applied ${preset.toUpperCase()} preset to bindings.ini (${next.ruleCount} action rules).`, "ok");
    } catch (e) {
      notify(String(e), "err");
    } finally {
      setSavingNative(false);
    }
  };

  const resetModern = () => {
    if (!cc) return;
    setCc({
      ...cc,
      enabled: true,
      profile: "modern",
      sensitivity: 1.0,
      adsSensitivity: 1.0,
      invertY: false,
      wheelInvert: false,
      vehicleAutoCenter: "auto",
      keyboardDriving: false,
      lmbMelee: false,
      flightMouse: false,
      bindings: { ...MODERN_DEFAULTS },
    });
    notify("Reset keybinds to Modern PC defaults (click Save to write controls.ini).", "ok");
  };

  if (!cc || !nb) {
    return (
      <div className="carbon-panel rounded-2xl p-6 text-[13px] text-[#71717A]">
        Loading controls.ini &amp; bindings.ini...
      </div>
    );
  }

  const cycleAutoCenter = () => {
    const next = cc.vehicleAutoCenter === "auto" ? "0" : cc.vehicleAutoCenter === "0" ? "1" : "auto";
    setCc({ ...cc, vehicleAutoCenter: next });
  };
  const autoCenterLabel =
    cc.vehicleAutoCenter === "auto" ? "AUTO (1.5s)" : cc.vehicleAutoCenter === "0" ? "OFF" : "ON";

  return (
    <div className="space-y-4">
      <div className="carbon-panel rounded-2xl p-2.5 flex flex-wrap items-center justify-between gap-3">
        <div className="inline-flex flex-wrap items-center gap-1 rounded-xl p-1 bg-[#0C0C10] border border-white/[0.12]">
          <button
            type="button"
            onClick={() => {
              setRecording(null);
              setMode("native");
            }}
            className={`px-3 py-1.5 rounded-lg text-[12px] transition-colors flex items-center gap-2 cursor-pointer ${
              mode === "native"
                ? "bg-[#F4F4F6] text-[#09090B] font-semibold shadow-sm"
                : "text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.05]"
            }`}
          >
            <span>Native Per-Action (bindings.ini)</span>
            <span
              className={`px-1.5 py-0.5 rounded-md font-mono text-[10px] ${
                mode === "native"
                  ? "bg-[#09090B]/12 text-[#09090B]"
                  : "bg-[#16161C] border border-white/[0.12] text-[#A1A1AA]"
              }`}
            >
              {nb.scheme.toUpperCase()} · {nb.ruleCount} rules
            </span>
          </button>
          <button
            type="button"
            onClick={() => {
              setRecording(null);
              setMode("legacy");
            }}
            className={`px-3 py-1.5 rounded-lg text-[12px] transition-colors flex items-center gap-2 cursor-pointer ${
              mode === "legacy"
                ? "bg-[#F4F4F6] text-[#09090B] font-semibold shadow-sm"
                : "text-[#A1A1AA] hover:text-[#F4F4F6] hover:bg-white/[0.05]"
            }`}
          >
            <span>Legacy Pad Emulation (controls.ini)</span>
            <span
              className={`px-1.5 py-0.5 rounded-md font-mono text-[10px] ${
                mode === "legacy"
                  ? "bg-[#09090B]/12 text-[#09090B]"
                  : "bg-[#16161C] border border-white/[0.12] text-[#A1A1AA]"
              }`}
            >
              {cc.enabled ? "ON" : "OFF"}
            </span>
          </button>
        </div>
        <span className="px-3 py-1 rounded-full bg-[#0C0C10] border border-white/10 text-[11px] text-[#A1A1AA]">
          bindings.ini is recommended for direct mouse/keyboard
        </span>
      </div>

      {/* Native Per-Action Bindings (bindings.ini) */}
      {mode === "native" && (
      <div className="carbon-panel rounded-2xl p-6 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div>
            <h3 className="text-[14px] font-semibold flex items-center gap-2">
              <Sparkles className="w-4 h-4 text-[var(--accent)]" />
              Native Per-Action Bindings (bindings.ini)
            </h3>
            <p className="text-[12px] text-[#A1A1AA] font-mono mt-0.5">
              {nb.exists ? nb.filePath : `Not created yet — will save to ${nb.filePath}`} ·{" "}
              <span className="text-[var(--accent-hi)]">{nb.scheme.toUpperCase()}</span> · {nb.ruleCount} INPUT_* rules
            </p>
          </div>
          <div className="flex items-center gap-2 flex-wrap">
            {(
              [
                ["rdr2", "RDR2 PC"],
                ["default", "Default PC"],
                ["classic", "Classic PC"],
              ] as const
            ).map(([id, label]) => {
              const active = nb.scheme === id;
              return (
                <button
                  key={id}
                  type="button"
                  disabled={savingNative}
                  onClick={() => handleNativePreset(id)}
                  className={`px-3 py-1.5 rounded-xl border text-[12px] transition-colors cursor-pointer disabled:opacity-45 ${
                    active
                      ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)] font-semibold"
                      : "bg-[#16161C] hover:bg-[#1D1D24] border-white/[0.12] text-[#D4D4D8]"
                  }`}
                >
                  {label}
                </button>
              );
            })}
            <button
              type="button"
              disabled={savingNative}
              onClick={handleSaveNative}
              className="px-4 py-1.5 rounded-xl bg-[var(--accent)] text-[var(--cta-ink)] font-semibold text-[12px] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" />
              {savingNative ? "Saving..." : "Save bindings.ini"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-5">
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A1A1AA]">
              Look Sensitivity ({nb.sensitivity.toFixed(2)})
            </span>
            <input
              type="range"
              min={0.1}
              max={3.0}
              step={0.05}
              value={nb.sensitivity}
              onChange={(e) => setNb({ ...nb, sensitivity: Number(e.target.value) })}
              style={{ "--pct": `${((nb.sensitivity - 0.1) / 2.9) * 100}%` } as CSSProperties}
              className="carbon-range w-full"
            />
          </label>
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A1A1AA]">
              Aim Sensitivity ({nb.aimSensitivity.toFixed(2)}×)
            </span>
            <input
              type="range"
              min={0.1}
              max={2.0}
              step={0.05}
              value={nb.aimSensitivity}
              onChange={(e) => setNb({ ...nb, aimSensitivity: Number(e.target.value) })}
              style={{ "--pct": `${((nb.aimSensitivity - 0.1) / 1.9) * 100}%` } as CSSProperties}
              className="carbon-range w-full"
            />
          </label>
        </div>

        <div className="grid grid-cols-3 gap-2.5">
          {(
            [
              ["nativeAim", "Native Direct Aim"],
              ["menuMouse", "Menu Mouse"],
              ["invertY", "Invert Y-Axis"],
            ] as const
          ).map(([key, label]) => {
            const active = nb[key];
            return (
              <button
                key={key}
                type="button"
                onClick={() => setNb({ ...nb, [key]: !active })}
                className={`px-3 py-2 rounded-xl border text-left text-[12px] transition-colors cursor-pointer ${
                  active
                    ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]"
                    : "bg-[#0C0C10] border-white/[0.08] text-[#A1A1AA]"
                }`}
              >
                {label}: <span className="font-mono">{active ? "ON" : "OFF"}</span>
              </button>
            );
          })}
        </div>

        <div className="pt-2 border-t border-white/[0.08]">
          <div className="text-[11.5px] text-[#A1A1AA] mb-2.5">
            Primary &amp; secondary bindings — click any slot and press a key or Mouse1–Mouse5 (Esc cancels).
          </div>
          <div className="grid grid-cols-1 @2xl:grid-cols-2 gap-2">
            {NATIVE_BUTTON_LABELS.map(([key, label]) => {
              const pair = splitPair(nb.buttons[key]);
              return (
                <div
                  key={key}
                  className="flex items-center justify-between gap-2 px-3 py-1.5 rounded-xl bg-[#0C0C10] border border-white/[0.08]"
                >
                  <span className="text-[12px] text-[#E4E4E7] truncate">{label}</span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {([0, 1] as const).map((slot) => {
                      const isRec =
                        recording?.scope === "native" &&
                        recording.key === key &&
                        recording.slot === slot;
                      const slotVal = pair[slot];
                      return (
                        <div key={slot} className="flex items-center gap-0.5">
                          <button
                            type="button"
                            onClick={() =>
                              setRecording(isRec ? null : { scope: "native", key, slot })
                            }
                            className={`min-w-[74px] px-2 py-1 rounded-lg font-mono text-[11px] border transition-colors cursor-pointer ${
                              isRec
                                ? "bg-[var(--accent)] text-[var(--cta-ink)] border-[var(--accent)] animate-pulse"
                                : "bg-[#16161C] hover:bg-[#1D1D24] border-white/15 text-[var(--accent-hi)]"
                            }`}
                          >
                            {isRec ? "Press..." : slotVal || (slot === 0 ? "Unbound" : "+ Alt")}
                          </button>
                          {slotVal && (
                            <button
                              type="button"
                              title={slot === 0 ? "Clear primary binding" : "Clear secondary binding"}
                              onClick={() => applyRecorded({ scope: "native", key, slot }, "")}
                              className="p-0.5 rounded text-[#71717A] hover:text-rose-300 cursor-pointer"
                            >
                              <X className="w-3 h-3" />
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        </div>

        <div className="pt-2 border-t border-white/[0.08]">
          <button
            type="button"
            onClick={() => setShowRules((v) => !v)}
            className="flex items-center gap-1.5 text-[12px] text-[#D4D4D8] hover:text-[var(--accent-hi)] cursor-pointer"
          >
            {showRules ? <ChevronDown className="w-3.5 h-3.5" /> : <ChevronRight className="w-3.5 h-3.5" />}
            Advanced Action Rules (`INPUT_*` / `Axis` / `Alias`) — {nb.ruleCount} rules
          </button>
          {showRules && (
            <textarea
              value={nb.actionRules}
              onChange={(e) => {
                const text = e.target.value;
                const count = text
                  .split(/\r?\n/)
                  .map((l) => l.trim())
                  .filter(
                    (l) =>
                      (l.toUpperCase().startsWith("INPUT_") && l.includes("=")) ||
                      l.toLowerCase().startsWith("axis ")
                  ).length;
                setNb({ ...nb, scheme: "custom", actionRules: text, ruleCount: count });
              }}
              spellCheck={false}
              rows={12}
              className="mt-2.5 w-full p-3 rounded-xl bg-[#08080A] border border-white/[0.12] text-[#E4E4E7] font-mono text-[11.5px] leading-relaxed focus:outline-none focus:border-[var(--accent-border)]"
            />
          )}
        </div>
      </div>
      )}

      {/* Legacy Pad-Emulation Controls (controls.ini) */}
      {mode === "legacy" && (
      <div className="carbon-panel rounded-2xl p-6 space-y-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-[14px] font-semibold flex items-center gap-2">
              <Keyboard className="w-4 h-4 text-[var(--accent)]" />
              Mouse &amp; Keyboard Settings (controls.ini)
            </h3>
            <p className="text-[12px] text-[#A1A1AA] font-mono mt-0.5">
              {cc.exists ? cc.filePath : `Not created yet — will save to ${cc.filePath}`}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={resetModern}
              className="px-3 py-2 rounded-xl bg-[#16161C] hover:bg-[#1D1D24] border border-white/[0.12] text-[12px] text-[#D4D4D8] flex items-center gap-1.5 cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5" /> Reset Defaults
            </button>
            <button
              disabled={saving}
              onClick={handleSave}
              className="px-4 py-2 rounded-xl bg-[var(--accent)] text-[var(--cta-ink)] font-semibold text-[12px] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" />
              {saving ? "Saving..." : "Save controls.ini"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-5">
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A1A1AA]">
              Mouse Sensitivity ({cc.sensitivity.toFixed(2)})
            </span>
            <input
              type="range"
              min={0.1}
              max={3.0}
              step={0.05}
              value={cc.sensitivity}
              onChange={(e) => setCc({ ...cc, sensitivity: Number(e.target.value) })}
              style={{ "--pct": `${((cc.sensitivity - 0.1) / 2.9) * 100}%` } as CSSProperties}
              className="carbon-range w-full"
            />
          </label>
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A1A1AA]">
              ADS Aim Sensitivity ({cc.adsSensitivity.toFixed(2)}×)
            </span>
            <input
              type="range"
              min={0.1}
              max={2.0}
              step={0.05}
              value={cc.adsSensitivity}
              onChange={(e) => setCc({ ...cc, adsSensitivity: Number(e.target.value) })}
              style={{ "--pct": `${((cc.adsSensitivity - 0.1) / 1.9) * 100}%` } as CSSProperties}
              className="carbon-range w-full"
            />
          </label>
        </div>

        <div className="grid grid-cols-3 gap-2.5">
          <button
            type="button"
            onClick={() => setCc({ ...cc, enabled: !cc.enabled })}
            className={`px-3 py-2 rounded-xl border text-left text-[12px] transition-colors cursor-pointer ${
              cc.enabled
                ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]"
                : "bg-[#0C0C10] border-white/[0.08] text-[#A1A1AA]"
            }`}
          >
            MnK Enabled: <span className="font-mono">{cc.enabled ? "ON" : "OFF"}</span>
          </button>
          <button
            type="button"
            onClick={cycleAutoCenter}
            className={`px-3 py-2 rounded-xl border text-left text-[12px] transition-colors cursor-pointer ${
              cc.vehicleAutoCenter !== "0"
                ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]"
                : "bg-[#0C0C10] border-white/[0.08] text-[#A1A1AA]"
            }`}
          >
            Auto-Center: <span className="font-mono">{autoCenterLabel}</span>
          </button>
          {(
            [
              ["invertY", "Invert Y-Axis"],
              ["wheelInvert", "Invert Scroll Wheel"],
              ["keyboardDriving", "WASD Keyboard Driving"],
              ["lmbMelee", "LMB Unarmed Melee"],
              ["flightMouse", "Mouse Flight Pitch/Roll"],
            ] as [keyof ControlsConfig, string][]
          ).map(([key, label]) => {
            const active = Boolean(cc[key]);
            return (
              <button
                key={key}
                type="button"
                onClick={() => setCc({ ...cc, [key]: !active })}
                className={`px-3 py-2 rounded-xl border text-left text-[12px] transition-colors cursor-pointer ${
                  active
                    ? "bg-[var(--accent-soft)] border-[var(--accent-border)] text-[var(--accent-hi)]"
                    : "bg-[#0C0C10] border-white/[0.08] text-[#A1A1AA]"
                }`}
              >
                {label}: <span className="font-mono">{active ? "ON" : "OFF"}</span>
              </button>
            );
          })}
        </div>

        <div className="pt-2 border-t border-white/[0.08]">
          <div className="text-[11.5px] text-[#A1A1AA] mb-3">
            Primary &amp; secondary bindings — click any slot and press a key or Mouse3/Mouse4/Mouse5 (Esc cancels).
          </div>
          <div className="grid grid-cols-1 @2xl:grid-cols-2 gap-2">
            {ACTION_LABELS.map(([action, label]) => {
              const pair = splitPair(cc.bindings[action]);
              return (
                <div
                  key={action}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-[#0C0C10] border border-white/[0.08]"
                >
                  <span className="text-[12.5px] text-[#E4E4E7] truncate">{label}</span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {([0, 1] as const).map((slot) => {
                      const isRec =
                        recording?.scope === "controls" &&
                        recording.key === action &&
                        recording.slot === slot;
                      const slotVal = pair[slot];
                      return (
                        <div key={slot} className="flex items-center gap-0.5">
                          <button
                            type="button"
                            onClick={() =>
                              setRecording(isRec ? null : { scope: "controls", key: action, slot })
                            }
                            className={`min-w-[74px] px-2 py-1 rounded-lg font-mono text-[11px] border transition-colors cursor-pointer ${
                              isRec
                                ? "bg-[var(--accent)] text-[var(--cta-ink)] border-[var(--accent)] animate-pulse"
                                : "bg-[#16161C] hover:bg-[#1D1D24] border-white/15 text-[var(--accent-hi)]"
                            }`}
                          >
                            {isRec ? "Press..." : slotVal || (slot === 0 ? "Unbound" : "+ Alt")}
                          </button>
                          {slotVal && (
                            <button
                              type="button"
                              title={slot === 0 ? "Clear primary binding" : "Clear secondary binding"}
                              onClick={() => applyRecorded({ scope: "controls", key: action, slot }, "")}
                              className="p-0.5 rounded text-[#71717A] hover:text-rose-300 cursor-pointer"
                            >
                              <X className="w-3 h-3" />
                            </button>
                          )}
                        </div>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
      )}
    </div>
  );
}
