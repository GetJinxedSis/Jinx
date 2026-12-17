import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Keyboard, RotateCcw, Save, X } from "lucide-react";
import { ControlsConfig, JinxConfig } from "../types";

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

export function ControlsPanel({ cfg, notify }: Props) {
  const [cc, setCc] = useState<ControlsConfig | null>(null);
  const [recording, setRecording] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const load = async () => {
    try {
      const data = await invoke<ControlsConfig>("load_controls_ini", { cfg });
      setCc(data);
    } catch (e) {
      notify(String(e), "err");
    }
  };

  useEffect(() => {
    load();
  }, [cfg.runtimeDir]);

  useEffect(() => {
    if (!recording) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const mapped = mapKeyEventToIni(e);
      setCc((prev) =>
        prev
          ? {
              ...prev,
              profile: "custom",
              bindings: { ...prev.bindings, [recording]: mapped },
            }
          : prev
      );
      setRecording(null);
    };
    const onMouse = (e: MouseEvent) => {
      // Allow binding Mouse3 (middle), Mouse4 (back), Mouse5 (forward)
      if (e.button === 0) return;
      e.preventDefault();
      const map: Record<number, string> = {
        1: "Mouse3",
        2: "Mouse2",
        3: "Mouse4",
        4: "Mouse5",
      };
      const val = map[e.button];
      if (val) {
        setCc((prev) =>
          prev
            ? {
                ...prev,
                profile: "custom",
                bindings: { ...prev.bindings, [recording]: val },
              }
            : prev
        );
        setRecording(null);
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

  const resetModern = () => {
    if (!cc) return;
    setCc({
      ...cc,
      profile: "modern",
      sensitivity: 1.0,
      adsSensitivity: 1.0,
      invertY: false,
      wheelInvert: false,
      vehicleAutoCenter: true,
      keyboardDriving: false,
      lmbMelee: false,
      flightMouse: false,
      bindings: { ...MODERN_DEFAULTS },
    });
    notify("Reset keybinds to Modern PC defaults (click Save to write controls.ini).", "ok");
  };

  if (!cc) {
    return (
      <div className="noir-panel rounded-2xl p-6 text-[13px] text-[#8E8579]">
        Loading controls.ini...
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="noir-panel rounded-2xl p-6 space-y-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="text-[14px] font-semibold flex items-center gap-2">
              <Keyboard className="w-4 h-4 text-[#E4B86A]" />
              Mouse & Keyboard Keybinds (controls.ini)
            </h3>
            <p className="text-[12px] text-[#A39A8E] font-mono mt-0.5">
              {cc.exists ? cc.filePath : `Not created yet — will save to ${cc.filePath}`}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={resetModern}
              className="px-3 py-2 rounded-xl bg-[#1A1714] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[12px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
            >
              <RotateCcw className="w-3.5 h-3.5" /> Reset Defaults
            </button>
            <button
              disabled={saving}
              onClick={handleSave}
              className="px-4 py-2 rounded-xl bg-[#E4B86A] text-[#0B0A09] font-semibold text-[12px] flex items-center gap-1.5 disabled:opacity-45 cursor-pointer"
            >
              <Save className="w-3.5 h-3.5" />
              {saving ? "Saving..." : "Save controls.ini"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-2 gap-5">
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A39A8E]">
              Mouse Sensitivity ({cc.sensitivity.toFixed(2)})
            </span>
            <input
              type="range"
              min={0.1}
              max={3.0}
              step={0.05}
              value={cc.sensitivity}
              onChange={(e) => setCc({ ...cc, sensitivity: Number(e.target.value) })}
              className="w-full accent-[#E4B86A]"
            />
          </label>
          <label className="space-y-1.5">
            <span className="text-[12px] text-[#A39A8E]">
              ADS Aim Sensitivity ({cc.adsSensitivity.toFixed(2)}×)
            </span>
            <input
              type="range"
              min={0.1}
              max={2.0}
              step={0.05}
              value={cc.adsSensitivity}
              onChange={(e) => setCc({ ...cc, adsSensitivity: Number(e.target.value) })}
              className="w-full accent-[#E4B86A]"
            />
          </label>
        </div>

        <div className="grid grid-cols-3 gap-2.5">
          {(
            [
              ["invertY", "Invert Y-Axis"],
              ["wheelInvert", "Invert Scroll Wheel"],
              ["vehicleAutoCenter", "Vehicle Camera Auto-Center"],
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
                    ? "bg-[#E4B86A]/15 border-[#E4B86A]/45 text-[#F3D59B]"
                    : "bg-[#0F0E0C] border-[#F5E8D0]/[0.08] text-[#A39A8E]"
                }`}
              >
                {label}: <span className="font-mono">{active ? "ON" : "OFF"}</span>
              </button>
            );
          })}
        </div>

        <div className="pt-2 border-t border-[#F5E8D0]/[0.08]">
          <div className="text-[11.5px] text-[#A39A8E] mb-3">
            Click any binding button and press a key (or Mouse3/Mouse4/Mouse5) to rebind.
          </div>
          <div className="grid grid-cols-2 gap-2 max-h-[340px] overflow-y-auto pr-1">
            {ACTION_LABELS.map(([action, label]) => {
              const isRec = recording === action;
              const val = cc.bindings[action] ?? "";
              return (
                <div
                  key={action}
                  className="flex items-center justify-between gap-2 px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/[0.08]"
                >
                  <span className="text-[12.5px] text-[#E7DFD3] truncate">{label}</span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={() => setRecording(isRec ? null : action)}
                      className={`min-w-[88px] px-2.5 py-1 rounded-lg font-mono text-[11.5px] border transition-colors cursor-pointer ${
                        isRec
                          ? "bg-[#E4B86A] text-[#0B0A09] border-[#E4B86A] animate-pulse"
                          : "bg-[#191613] hover:bg-[#231F1B] border-[#F5E8D0]/15 text-[#F3D59B]"
                      }`}
                    >
                      {isRec ? "Press key..." : val || "Unbound"}
                    </button>
                    {val && (
                      <button
                        type="button"
                        title="Clear binding"
                        onClick={() =>
                          setCc({
                            ...cc,
                            profile: "custom",
                            bindings: { ...cc.bindings, [action]: "" },
                          })
                        }
                        className="p-1 rounded-lg text-[#8E8579] hover:text-rose-300 cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
