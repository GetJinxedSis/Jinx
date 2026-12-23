import { useState } from "react";
import { AlertTriangle, Check, Copy, FolderOpen, Package, ShieldAlert, X } from "lucide-react";

export interface CrashBundleInfo {
  id: string;
  dirPath: string;
  unixTime: number;
  reason: string;
  exceptionCode: string;
  faultSite: string;
  detail: string;
  flightSummary: string;
  hasMinidump: boolean;
  minidumpBytes: number;
  reportMd: string;
  bundleFiles: string[];
}

interface CrashReporterModalProps {
  bundle: CrashBundleInfo | null;
  onClose: () => void;
  onExportZip: (bundleDir: string, includeMinidump: boolean) => Promise<string | null>;
  onOpenFolder: (path: string) => void;
  onSafeModeRelaunch?: () => void;
}

export function CrashReporterModal({
  bundle,
  onClose,
  onExportZip,
  onOpenFolder,
  onSafeModeRelaunch,
}: CrashReporterModalProps) {
  const [includeDmp, setIncludeDmp] = useState(true);
  const [copied, setCopied] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [exportedPath, setExportedPath] = useState<string | null>(null);

  if (!bundle) return null;

  const dmpMb = (bundle.minidumpBytes / (1024 * 1024)).toFixed(2);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(bundle.reportMd || `${bundle.reason} (${bundle.exceptionCode}) at ${bundle.faultSite}`);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      // Clipboard fallback ignored
    }
  };

  const handleExport = async () => {
    setExporting(true);
    try {
      const path = await onExportZip(bundle.dirPath, bundle.hasMinidump && includeDmp);
      if (path) setExportedPath(path);
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-md p-6">
      <div className="noir-panel w-full max-w-2xl rounded-2xl overflow-hidden border border-[#E4B86A]/35 shadow-2xl">
        {/* Header */}
        <div className="px-6 py-4 bg-gradient-to-r from-[#281C14] via-[#1B1612] to-[#121012] border-b border-[#E4B86A]/20 flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-[#EE9B4C]/15 border border-[#EE9B4C]/40 flex items-center justify-center">
              <AlertTriangle className="w-5 h-5 text-[#E4B86A]" />
            </div>
            <div>
              <h2 className="text-[15px] font-semibold text-[#FBF7F0]">
                Jinx Crash Bundle Captured
              </h2>
              <p className="text-[11.5px] font-mono text-[#9C9388]">
                {bundle.exceptionCode} · {bundle.faultSite}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="text-[#8E8579] hover:text-[#FBF7F0] p-1.5 rounded-lg hover:bg-white/5 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body */}
        <div className="p-6 space-y-4">
          <div className="grid grid-cols-2 gap-3 text-[12px]">
            <div className="rounded-xl bg-[#110F12] border border-[#F5E8D0]/10 p-3">
              <div className="text-[10.5px] uppercase tracking-wider text-[#8E8579]">Reason</div>
              <div className="text-[#F5F1EB] font-medium mt-0.5">{bundle.reason}</div>
            </div>
            <div className="rounded-xl bg-[#110F12] border border-[#F5E8D0]/10 p-3">
              <div className="text-[10.5px] uppercase tracking-wider text-[#8E8579]">Flight Telemetry</div>
              <div className="text-[#E4B86A] font-mono text-[11px] mt-0.5 truncate" title={bundle.flightSummary}>
                {bundle.flightSummary || "Unavailable"}
              </div>
            </div>
          </div>

          <div className="rounded-xl bg-[#0B0A0C] border border-[#F5E8D0]/10 overflow-hidden">
            <div className="px-3.5 py-2 border-b border-[#F5E8D0]/8 text-[11px] uppercase tracking-wider text-[#8E8579] flex items-center justify-between">
              <span>Redacted Crash Report Preview</span>
              <span>{bundle.bundleFiles.length} file(s)</span>
            </div>
            <pre className="p-3.5 max-h-56 overflow-y-auto text-[11px] font-mono text-[#E7DFD3] whitespace-pre-wrap leading-relaxed">
              {bundle.reportMd || bundle.detail || "No report text available."}
            </pre>
          </div>

          {/* Toggleable minidump checkbox */}
          <label className="flex items-start gap-2.5 rounded-xl bg-[#151215] border border-[#E4B86A]/18 px-3.5 py-3 cursor-pointer">
            <input
              type="checkbox"
              checked={bundle.hasMinidump && includeDmp}
              disabled={!bundle.hasMinidump}
              onChange={(e) => setIncludeDmp(e.target.checked)}
              className="mt-0.5 accent-[#E4B86A]"
            />
            <div className="text-[12px]">
              <div className="text-[#F5F1EB] font-medium">
                Include memory minidump (<code>crash.dmp</code>)
                {bundle.hasMinidump ? ` · ${dmpMb} MB` : " · Not captured"}
              </div>
              <div className="text-[11px] text-[#9C9388] mt-0.5">
                Helps WinDbg / IDA Pro debugging. Text, JSON, and INI logs always scrub your Windows username and PC name, but raw minidumps may contain local process memory or file paths.
              </div>
            </div>
          </label>

          {exportedPath && (
            <div className="text-[11.5px] font-mono text-[#A6C48A] bg-[#161D14] border border-[#A6C48A]/25 rounded-lg px-3 py-2 break-all">
              Exported shareable zip: {exportedPath}
            </div>
          )}
        </div>

        {/* Footer actions */}
        <div className="px-6 py-4 bg-[#100E11] border-t border-[#F5E8D0]/10 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <button
              onClick={() => onOpenFolder(bundle.dirPath)}
              className="px-3.5 py-2 rounded-xl bg-[#1C1815] hover:bg-[#26211D] border border-[#F5E8D0]/14 text-[12px] text-[#F5F1EB] flex items-center gap-1.5 cursor-pointer"
            >
              <FolderOpen className="w-3.5 h-3.5 text-[#E4B86A]" /> Open Folder
            </button>
            <button
              onClick={handleCopy}
              className="px-3.5 py-2 rounded-xl bg-[#1C1815] hover:bg-[#26211D] border border-[#F5E8D0]/14 text-[12px] text-[#F5F1EB] flex items-center gap-1.5 cursor-pointer"
            >
              {copied ? <Check className="w-3.5 h-3.5 text-[#A6C48A]" /> : <Copy className="w-3.5 h-3.5 text-[#E4B86A]" />}
              {copied ? "Copied" : "Copy Summary"}
            </button>
          </div>
          <div className="flex items-center gap-2">
            {onSafeModeRelaunch && (
              <button
                onClick={() => {
                  onClose();
                  onSafeModeRelaunch();
                }}
                title="Single-boot Safe Mode: disables RT Ultra, Experimental RT, Frame Gen, and VISE, enables DRED, and trims VRAM budget by 512 MB without altering your saved config."
                className="px-3.5 py-2 rounded-xl bg-amber-500/15 hover:bg-amber-500/25 border border-amber-400/40 text-[12px] font-medium text-amber-200 flex items-center gap-1.5 cursor-pointer"
              >
                <ShieldAlert className="w-3.5 h-3.5" /> Safe Mode Relaunch
              </button>
            )}
            <button
              onClick={onClose}
              className="px-3.5 py-2 rounded-xl text-[12px] text-[#9C9388] hover:text-[#F5F1EB] cursor-pointer"
            >
              Dismiss
            </button>
            <button
              onClick={handleExport}
              disabled={exporting}
              className="gold-cta px-4 py-2 rounded-xl text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer disabled:opacity-60"
            >
              <Package className="w-3.5 h-3.5" />
              {exporting ? "Zipping..." : "Export Shareable Zip"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
