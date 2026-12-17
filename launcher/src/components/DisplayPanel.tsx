import { JinxConfig, MonitorInfo, RuntimeSettings } from "../types";

interface Props {
  cfg: JinxConfig;
  monitors: MonitorInfo[];
  updateSettings: (patch: Partial<RuntimeSettings>) => void;
}

function ToggleRow({
  checked,
  onChange,
  label,
  hint,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  hint?: string;
}) {
  return (
    <button
      type="button"
      onClick={() => onChange(!checked)}
      className="flex items-center justify-between gap-4 w-full text-left py-2.5 px-3 rounded-xl hover:bg-[#F5E8D0]/[0.04] transition-colors cursor-pointer"
    >
      <div>
        <div className="text-[13px] font-medium text-[#F5F1EB]">{label}</div>
        {hint && <div className="text-[11.5px] text-[#A39A8E] mt-0.5">{hint}</div>}
      </div>
      <div
        className={`w-10 h-5.5 rounded-full p-0.5 transition-colors flex items-center shrink-0 ${
          checked
            ? "bg-gradient-to-r from-[#E4B86A] to-[#C28D38]"
            : "bg-[#26221E] border border-[#F5E8D0]/10"
        }`}
      >
        <div
          className={`w-4.5 h-4.5 rounded-full bg-[#0B0A09] shadow transition-transform ${
            checked ? "translate-x-4.5" : "translate-x-0"
          }`}
        />
      </div>
    </button>
  );
}

export function DisplayPanel({ cfg, monitors, updateSettings }: Props) {
  const s = cfg.settings;
  const upscalerLc = s.upscaler.toLowerCase();
  const isDlss = upscalerLc === "dlss" || upscalerLc === "dlss-rr" || upscalerLc === "default";
  const isRr = upscalerLc === "dlss-rr";

  return (
    <div className="space-y-4">
      {/* Card 1: Display, Window & Sync */}
      <div className="noir-panel rounded-2xl p-6 space-y-5">
        <div>
          <h3 className="text-[14px] font-semibold">Display, Window & Sync</h3>
          <p className="text-[12px] text-[#A39A8E] mt-0.5">
            Output resolution, monitor target, frame pacing, and HDR10 presentation.
          </p>
        </div>
        <div className="grid grid-cols-3 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Resolution
            </span>
            <select
              value={s.resolution}
              onChange={(e) => updateSettings({ resolution: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Display Default</option>
              <option value="monitor">Selected Monitor Native</option>
              <option value="1280x720">1280 × 720 (720p)</option>
              <option value="1664x936">1664 × 936 (936p)</option>
              <option value="1920x1080">1920 × 1080 (1080p)</option>
              <option value="2560x1440">2560 × 1440 (1440p)</option>
              <option value="3440x1440">3440 × 1440 (Ultrawide)</option>
              <option value="3840x2160">3840 × 2160 (4K)</option>
              <option value="5120x1440">5120 × 1440 (Super UW)</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Display Mode
            </span>
            <select
              value={s.displayMode}
              onChange={(e) =>
                updateSettings({
                  displayMode: e.target.value,
                  borderless: e.target.value === "borderless",
                })
              }
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="borderless">Borderless Fullscreen</option>
              <option value="windowed">Windowed</option>
              <option value="fullscreen">Exclusive Fullscreen</option>
              <option value="default">In-Game Menu Default</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Target Monitor
            </span>
            <select
              value={s.monitor || "primary"}
              onChange={(e) => updateSettings({ monitor: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="primary">Primary Display</option>
              {monitors.map((m) => (
                <option key={m.deviceName} value={m.deviceName}>
                  {m.label}
                </option>
              ))}
            </select>
          </label>
        </div>

        <div className="grid grid-cols-4 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Frame Rate Cap
            </span>
            <select
              value={s.fpsCap}
              onChange={(e) => updateSettings({ fpsCap: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="menu">In-Game Menu</option>
              <option value="30">30 FPS</option>
              <option value="40">40 FPS</option>
              <option value="60">60 FPS</option>
              <option value="120">120 FPS</option>
              <option value="240">240 FPS</option>
              <option value="unlimited">Unlimited</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              VSync
            </span>
            <select
              value={s.vsync}
              onChange={(e) => updateSettings({ vsync: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Default (Off)</option>
              <option value="off">Force Off</option>
              <option value="on">Force On</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Swap-Chain Tearing
            </span>
            <select
              value={s.noTearing}
              onChange={(e) => updateSettings({ noTearing: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Default (Allow Tearing)</option>
              <option value="on">Disable Tearing (Composed Flip)</option>
              <option value="off">Allow Tearing</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Background FPS
            </span>
            <select
              value={s.backgroundFps}
              onChange={(e) => updateSettings({ backgroundFps: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Default</option>
              <option value="off">Uncapped</option>
              <option value="15">15 FPS</option>
              <option value="30">30 FPS</option>
              <option value="60">60 FPS</option>
            </select>
          </label>
        </div>

        <div className="pt-1 border-t border-[#F5E8D0]/[0.06]">
          <ToggleRow
            checked={s.hdr}
            onChange={(v) => updateSettings({ hdr: v })}
            label="Native HDR10 Output"
            hint="Zero performance overhead when disabled"
          />
          {s.hdr && (
            <div className="space-y-4 pt-3 mt-2 border-t border-[#F5E8D0]/[0.08]">
              <ToggleRow
                checked={s.hdrAuto}
                onChange={(v) => updateSettings({ hdrAuto: v })}
                label="Auto-Toggle Windows HDR"
                hint="Switches Windows HDR on for gameplay and restores it on exit"
              />
              <div className="grid grid-cols-3 gap-4">
                <label className="space-y-1.5">
                  <span className="text-[12px] text-[#A39A8E]">
                    HDR Paper White ({s.hdrPaperWhite} nits)
                  </span>
                  <input
                    type="range"
                    min={80}
                    max={400}
                    step={10}
                    value={s.hdrPaperWhite}
                    onChange={(e) => updateSettings({ hdrPaperWhite: Number(e.target.value) })}
                    className="w-full accent-[#E4B86A]"
                  />
                </label>
                <label className="space-y-1.5">
                  <span className="text-[12px] text-[#A39A8E]">HDR Peak Brightness</span>
                  <select
                    value={s.hdrMaxNits}
                    onChange={(e) => updateSettings({ hdrMaxNits: e.target.value })}
                    className="w-full px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                  >
                    <option value="display">Windows Display Peak</option>
                    <option value="400">400 nits</option>
                    <option value="600">600 nits</option>
                    <option value="800">800 nits</option>
                    <option value="1000">1000 nits</option>
                    <option value="1500">1500 nits</option>
                    <option value="2000">2000 nits</option>
                  </select>
                </label>
                <label className="space-y-1.5">
                  <span className="text-[12px] text-[#A39A8E]">HDR Tonemapper</span>
                  <select
                    value={s.hdrTonemap}
                    onChange={(e) => updateSettings({ hdrTonemap: e.target.value })}
                    className="w-full px-3 py-2 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px]"
                  >
                    <option value="renodrt">RenoDRT (Recommended)</option>
                    <option value="renodx">RenoDX</option>
                    <option value="aces">ACES</option>
                    <option value="dice">DICE</option>
                    <option value="reinhard">Reinhard</option>
                    <option value="psychov">PsychoV</option>
                    <option value="game">Game Native</option>
                    <option value="off">Off</option>
                  </select>
                </label>
              </div>
            </div>
          )}
        </div>
      </div>

      {/* Card 2: Upscaling & DLSS */}
      <div className="noir-panel rounded-2xl p-6 space-y-5">
        <div>
          <h3 className="text-[14px] font-semibold">Upscaling & DLSS</h3>
          <p className="text-[12px] text-[#A39A8E] mt-0.5">
            Super Resolution models (Presets M / L / K / J), sharpening, mip bias, and Ray Reconstruction.
          </p>
        </div>

        <div className="grid grid-cols-3 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Upscaler
            </span>
            <select
              value={upscalerLc === "native" ? "off" : upscalerLc}
              onChange={(e) => updateSettings({ upscaler: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">In-Game Menu Default</option>
              <option value="dlss">NVIDIA DLSS</option>
              <option value="dlss-rr">NVIDIA DLSS Ray Reconstruction</option>
              <option value="fsr">AMD FSR</option>
              <option value="xess">Intel XeSS</option>
              <option value="off">Native (Off)</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Upscaler Mode
            </span>
            <select
              value={s.upscalerMode}
              onChange={(e) => updateSettings({ upscalerMode: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">In-Game Menu Default</option>
              <option value="native">Native AA / DLAA (100%)</option>
              <option value="ultra quality">Ultra Quality (77%)</option>
              <option value="quality">Quality (67%)</option>
              <option value="balanced">Balanced (58%)</option>
              <option value="performance">Performance (50%)</option>
              <option value="ultra performance">Ultra Performance (33%)</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              DLSS Model Preset
            </span>
            <select
              disabled={!isDlss}
              value={s.dlssPreset.toLowerCase()}
              onChange={(e) => updateSettings({ dlssPreset: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB] disabled:opacity-45"
            >
              <option value="default">Default (Preset M)</option>
              <option value="m">Preset M (Fast Transformer · Perf Default)</option>
              <option value="l">Preset L (Sharper Transformer · Ultra Perf)</option>
              <option value="k">Preset K (Transformer · Best Quality)</option>
              <option value="j">Preset J (Less Ghosting, More Flicker)</option>
            </select>
          </label>
        </div>

        <div className="grid grid-cols-2 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Upscaler Sharpening (NIS / FSR)
            </span>
            <select
              value={s.upscalerSharpening}
              onChange={(e) => updateSettings({ upscalerSharpening: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Default</option>
              <option value="off">Off</option>
              <option value="0.1">0.1</option>
              <option value="0.2">0.2 (Subtle)</option>
              <option value="0.3">0.3</option>
              <option value="0.4">0.4</option>
              <option value="0.5">0.5 (Medium)</option>
              <option value="0.7">0.7</option>
              <option value="1">1.0 (Max)</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Texture Sharpness Mip Bias
            </span>
            <select
              value={s.textureBias}
              onChange={(e) => updateSettings({ textureBias: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="auto">Auto (Adjusts by Render Scale)</option>
              <option value="default">Title Default</option>
              <option value="0">0 (Raw Title Bias)</option>
              <option value="0.25">0.25</option>
              <option value="0.5">0.50</option>
              <option value="0.75">0.75</option>
              <option value="1">1.00</option>
            </select>
          </label>
        </div>

        {isRr && (
          <div className="p-4 rounded-xl bg-[#0F0E0C] border border-[#E4B86A]/25 space-y-3">
            <div className="text-[12px] font-semibold text-[#F3D59B]">
              DLSS Ray Reconstruction Options
            </div>
            <div className="grid grid-cols-3 gap-4">
              <label className="space-y-1.5">
                <span className="text-[11px] uppercase tracking-wider text-[#A39A8E]">
                  RR Model Preset
                </span>
                <select
                  value={s.rrPreset.toLowerCase()}
                  onChange={(e) => updateSettings({ rrPreset: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-[#161411] border border-[#F5E8D0]/12 text-[12.5px] text-[#F5F1EB]"
                >
                  <option value="default">Auto (E Quality / F Perf)</option>
                  <option value="d">Preset D</option>
                  <option value="e">Preset E</option>
                  <option value="f">Preset F</option>
                </select>
              </label>
              <label className="space-y-1.5">
                <span className="text-[11px] uppercase tracking-wider text-[#A39A8E]">
                  RR Render Scale
                </span>
                <select
                  value={s.rrMode}
                  onChange={(e) => updateSettings({ rrMode: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-[#161411] border border-[#F5E8D0]/12 text-[12.5px] text-[#F5F1EB]"
                >
                  <option value="default">Follow Upscaler Mode</option>
                  <option value="native">Native (100%)</option>
                  <option value="quality">Quality (67%)</option>
                  <option value="balanced">Balanced (58%)</option>
                  <option value="performance">Performance (50%)</option>
                  <option value="ultra performance">Ultra Performance (33%)</option>
                </select>
              </label>
              <label className="space-y-1.5">
                <span className="text-[11px] uppercase tracking-wider text-[#A39A8E]">
                  RR Opaque Denoiser Bypass
                </span>
                <select
                  value={s.rrRtBlend}
                  onChange={(e) => updateSettings({ rrRtBlend: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-[#161411] border border-[#F5E8D0]/12 text-[12.5px] text-[#F5F1EB]"
                >
                  <option value="auto">Auto (Keep Game Denoiser)</option>
                  <option value="off">Off (Keep Game Denoiser)</option>
                  <option value="0.5">Half Temporal Cap (0.5)</option>
                  <option value="0">Bypass (0 — Raw 1-Frame)</option>
                </select>
              </label>
            </div>
          </div>
        )}
      </div>

      {/* Card 3: Frame Generation & Low Latency */}
      <div className="noir-panel rounded-2xl p-6 space-y-5">
        <div>
          <h3 className="text-[14px] font-semibold">Frame Generation & Low Latency</h3>
          <p className="text-[12px] text-[#A39A8E] mt-0.5">
            DLSS / FSR / MVFG frame generation, dynamic multipliers, NVIDIA Reflex, and experimental Reflex 2 Frame Warp.
          </p>
        </div>

        <div className="grid grid-cols-3 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Frame Generation
            </span>
            <select
              value={s.frameGen}
              onChange={(e) => updateSettings({ frameGen: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">In-Game Menu Default</option>
              <option value="off">Off</option>
              <option value="2x">2× Frame Generation</option>
              <option value="3x">3× Multi-Frame Gen</option>
              <option value="4x">4× Multi-Frame Gen</option>
              <option value="5x">5× Multi-Frame Gen</option>
              <option value="6x">6× Multi-Frame Gen</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Frame Generator
            </span>
            <select
              value={s.frameGenerator}
              onChange={(e) => updateSettings({ frameGenerator: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">Auto (DLSS on NVIDIA, else FSR)</option>
              <option value="dlss">NVIDIA DLSS (Streamline)</option>
              <option value="skodar">Skodar (NVIDIA, Restart Required)</option>
              <option value="fsr">AMD FSR FG</option>
              <option value="mvfg">MVFG (Universal, up to 6×)</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              NVIDIA Reflex (Low Latency)
            </span>
            <select
              value={s.reflex}
              onChange={(e) => updateSettings({ reflex: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="default">In-Game Menu Default</option>
              <option value="off">Off</option>
              <option value="on">On</option>
              <option value="boost">On + Boost</option>
            </select>
          </label>
        </div>

        <div className="grid grid-cols-3 gap-4">
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              Dynamic FG Target (DLSS)
            </span>
            <select
              value={s.fgTarget}
              onChange={(e) => updateSettings({ fgTarget: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="off">Off (Fixed Multiplier)</option>
              <option value="auto">Dynamic (Up to FPS Cap)</option>
              <option value="60">Dynamic: 60 FPS</option>
              <option value="90">Dynamic: 90 FPS</option>
              <option value="120">Dynamic: 120 FPS</option>
              <option value="144">Dynamic: 144 FPS</option>
              <option value="165">Dynamic: 165 FPS</option>
              <option value="200">Dynamic: 200 FPS</option>
              <option value="240">Dynamic: 240 FPS</option>
              <option value="360">Dynamic: 360 FPS</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              FG Minimum Base FPS
            </span>
            <select
              value={s.fgMinFps}
              onChange={(e) => updateSettings({ fgMinFps: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="off">Off (Keep Multiplier)</option>
              <option value="30">At least 30 FPS</option>
              <option value="40">At least 40 FPS</option>
              <option value="45">At least 45 FPS</option>
              <option value="50">At least 50 FPS</option>
              <option value="60">At least 60 FPS</option>
              <option value="80">At least 80 FPS</option>
              <option value="100">At least 100 FPS</option>
              <option value="120">At least 120 FPS</option>
            </select>
          </label>
          <label className="space-y-1.5">
            <span className="text-[11.5px] uppercase tracking-wider text-[#A39A8E]">
              HUD Mask (HUD-Less FG)
            </span>
            <select
              value={s.fgHudless}
              onChange={(e) => updateSettings({ fgHudless: e.target.value })}
              className="w-full px-3 py-2.5 rounded-xl bg-[#0F0E0C] border border-[#F5E8D0]/12 text-[13px] text-[#F5F1EB]"
            >
              <option value="auto">Auto (On except FSR)</option>
              <option value="on">On (Sharper Reticle & Minimap)</option>
              <option value="off">Off</option>
            </select>
          </label>
        </div>

        <div className="divide-y divide-[#F5E8D0]/[0.06] pt-1 border-t border-[#F5E8D0]/[0.06]">
          <ToggleRow
            checked={s.streamline}
            onChange={(v) => updateSettings({ streamline: v })}
            label="NVIDIA Streamline Backend"
            hint="Uses Streamline interposer for DLSS Frame Generation when installed"
          />
          <ToggleRow
            checked={s.mfgUnlocker}
            onChange={(v) =>
              updateSettings({
                mfgUnlocker: v,
                ...(v ? { streamline: true, frameGenerator: "dlss" } : {}),
              })
            }
            label="MFG Unlocker (RTX 20 / 30 / 40)"
            hint="Enables Multi-Frame Gen unlock on RTX 40 (RTX 20/30 also need bin\\mfg DLL). Takes effect next launch."
          />
          <ToggleRow
            checked={s.frameWarp}
            onChange={(v) => updateSettings({ frameWarp: v })}
            label="Reflex 2 Frame Warp (Experimental)"
            hint="Very experimental — warps the camera before native present; can stutter or crash with FG. Uses native backend automatically."
          />
        </div>
      </div>
    </div>
  );
}
