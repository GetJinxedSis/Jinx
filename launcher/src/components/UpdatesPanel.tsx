import { useState } from "react";
import {
  CheckCircle2,
  CloudDownload,
  Download,
  ExternalLink,
  History,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
} from "lucide-react";
import { UpdateInfo, UpdateProgress } from "../types";

interface Props {
  latest: UpdateInfo | null;
  releases: UpdateInfo[];
  checking: boolean;
  installingTag: string | null;
  progress: UpdateProgress | null;
  onCheck: () => void;
  onInstall: (rel: UpdateInfo) => void;
}

function formatBytes(n: number | null): string {
  if (!n || n <= 0) return "";
  if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  return `${(n / 1024).toFixed(0)} KB`;
}

export function UpdatesPanel({
  latest,
  releases,
  checking,
  installingTag,
  progress,
  onCheck,
  onInstall,
}: Props) {
  const [showHistory, setShowHistory] = useState(true);

  const pct =
    progress && progress.total && progress.total > 0
      ? Math.min(100, Math.round((progress.bytes / progress.total) * 100))
      : null;
  const splitHistory = showHistory && releases.length > 1;

  return (
    <div className="noir-panel rounded-xl overflow-hidden space-y-0">
      <div className="px-5 py-3.5 border-b border-[#F5E8D0]/[0.12] border-l-[3px] border-l-[#E4B86A] bg-gradient-to-r from-[#231D16] via-[#1A1612] to-[#14120F] flex items-center justify-between gap-4">
        <div className="flex items-center gap-2.5">
          <CloudDownload className="w-4 h-4 text-[#E4B86A]" />
          <div>
            <h2 className="text-[14.5px] font-semibold text-[#FBF7F0]">
              Jinx Updates &amp; Rollback
            </h2>
            <p className="text-[11.5px] text-[#9E9589]">
              GitHub primary with automatic git.gtahub.st Forgejo mirror fallback &amp; SHA-256 verification.
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          {releases.length > 1 && (
            <button
              type="button"
              onClick={() => setShowHistory((v) => !v)}
              className="px-2.5 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer"
            >
              <History className="w-3.5 h-3.5 text-[#E4B86A]" />
              {showHistory ? "Hide History" : `Releases (${releases.length})`}
            </button>
          )}
          <button
            type="button"
            disabled={checking || installingTag !== null}
            onClick={onCheck}
            className="px-3 py-1.5 rounded-lg bg-[#0E0D0B] hover:bg-[#24201B] border border-[#F5E8D0]/12 text-[11.5px] text-[#D7CFC4] flex items-center gap-1.5 cursor-pointer disabled:opacity-50"
          >
            <RefreshCw className={`w-3.5 h-3.5 text-[#E4B86A] ${checking ? "animate-spin" : ""}`} />
            Check Updates
          </button>
        </div>
      </div>

      <div className="p-5">
        <div
          className={
            splitHistory
              ? "grid grid-cols-1 lg:grid-cols-[minmax(0,1.35fr)_minmax(280px,1fr)] gap-4 items-start"
              : "space-y-4"
          }
        >
          <div className="space-y-4 min-w-0">
            {latest ? (
              <div className="p-4 rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.09] space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div className="space-y-1">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="text-[14px] font-semibold text-[#F5F1EB]">
                        {latest.releaseName}
                      </span>
                      <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-[#E4B86A]/15 text-[#E4B86A] border border-[#E4B86A]/30">
                        Source: {latest.source}
                      </span>
                      {latest.updateAvailable ? (
                        <span className="text-[10.5px] font-mono px-2 py-0.5 rounded bg-emerald-500/15 text-emerald-300 border border-emerald-400/35">
                          Update Available
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1 text-[10.5px] font-mono text-emerald-300">
                          <CheckCircle2 className="w-3.5 h-3.5" /> Up to Date
                        </span>
                      )}
                    </div>
                    <div className="text-[11px] font-mono text-[#8E8579]">
                      Launcher: {latest.currentVersion}
                      {latest.installedRuntimeVersion ? ` · Runtime: ${latest.installedRuntimeVersion}` : ""}
                      {latest.assetName ? ` · Asset: ${latest.assetName}` : ""}
                      {latest.assetSize ? ` (${formatBytes(latest.assetSize)})` : ""}
                    </div>
                  </div>

                  <div className="flex items-center gap-2">
                    {latest.assetUrl && (
                      <button
                        type="button"
                        disabled={installingTag !== null}
                        onClick={() => onInstall(latest)}
                        className="px-3.5 py-2 rounded-lg bg-[#E4B86A] hover:bg-[#ECC57C] text-[#0B0A09] text-[12px] font-semibold flex items-center gap-1.5 cursor-pointer disabled:opacity-45"
                      >
                        <Download className="w-3.5 h-3.5" />
                        {installingTag === latest.latestVersion
                          ? "Installing..."
                          : latest.updateAvailable
                            ? `Install ${latest.latestVersion}`
                            : `Reinstall ${latest.latestVersion}`}
                      </button>
                    )}
                    {latest.releaseUrl && (
                      <a
                        href={latest.releaseUrl}
                        target="_blank"
                        rel="noreferrer"
                        className="px-2.5 py-2 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#F5E8D0]/15 text-[11.5px] text-[#E7DFD3] flex items-center gap-1"
                      >
                        <ExternalLink className="w-3.5 h-3.5 text-[#E4B86A]" /> Release Page
                      </a>
                    )}
                  </div>
                </div>

                {latest.checksumsUrl && (
                  <div className="flex items-center gap-1.5 text-[11px] font-mono text-emerald-300/90">
                    <ShieldCheck className="w-3.5 h-3.5" /> SHA-256 checksum verification enabled (SHA256SUMS.txt)
                  </div>
                )}

                {latest.notes && (
                  <pre className="rounded-lg bg-[#14120F] border border-[#F5E8D0]/10 p-3 text-[11.5px] font-mono text-[#C8BFB3] whitespace-pre-wrap max-h-44 overflow-y-auto">
                    {latest.notes}
                  </pre>
                )}
              </div>
            ) : (
              <div className="text-[12.5px] text-[#8E8579]">
                {checking ? "Checking GitHub & git.gtahub.st releases..." : "Click Check Updates to query releases."}
              </div>
            )}

            {progress && (
              <div className="p-3.5 rounded-xl bg-[#0E0D0B] border border-[#E4B86A]/30 space-y-2">
                <div className="flex items-center justify-between text-[11.5px] font-mono text-[#F3D59B]">
                  <span>{progress.message}</span>
                  <span>{pct !== null ? `${pct}%` : formatBytes(progress.bytes)}</span>
                </div>
                <div className="h-2 w-full rounded-full bg-[#1C1814] overflow-hidden">
                  <div
                    className="h-full bg-[#E4B86A] transition-all duration-150"
                    style={{ width: `${pct ?? 45}%` }}
                  />
                </div>
              </div>
            )}
          </div>

          {splitHistory && (
            <div className="space-y-2 min-w-0">
              <div className="text-[10.5px] font-mono uppercase tracking-[0.14em] text-[#8E8579]">
                Published Releases (Rollback / Reinstall)
              </div>
              <div className="divide-y divide-[#F5E8D0]/[0.06] rounded-xl bg-[#0E0D0B] border border-[#F5E8D0]/[0.08] overflow-hidden max-h-[420px] overflow-y-auto">
                {releases.map((rel) => (
                  <div
                    key={`${rel.source}-${rel.latestVersion}`}
                    className="flex items-center justify-between gap-3 px-4 py-2.5 text-[12px]"
                  >
                    <div className="min-w-0">
                      <div className="font-mono text-[#F5F1EB]">{rel.latestVersion}</div>
                      <div className="text-[11px] text-[#8E8579] truncate">
                        {rel.releaseName} · {rel.source}
                        {rel.publishedAt ? ` · ${rel.publishedAt.slice(0, 10)}` : ""}
                      </div>
                    </div>
                    {rel.assetUrl && (
                      <button
                        type="button"
                        disabled={installingTag !== null}
                        onClick={() => onInstall(rel)}
                        className="px-2.5 py-1 rounded-lg bg-[#1A1714] hover:bg-[#26211C] border border-[#F5E8D0]/15 text-[11px] text-[#E7DFD3] flex items-center gap-1 shrink-0 cursor-pointer disabled:opacity-45"
                      >
                        <RotateCcw className="w-3 h-3 text-[#E4B86A]" /> Install
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
