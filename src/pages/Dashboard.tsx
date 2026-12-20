import {
  AlertTriangle,
  CheckCircle2,
  FileText,
  FolderOpen,
  FolderSearch,
  FolderTree,
  Play,
  Radio,
  Sparkles,
  Square,
} from "lucide-react";
import { Button } from "@/components/common/Button";
import { ProgressBar } from "@/components/common/ProgressBar";
import { FileList } from "@/components/directory/FileList";
import type { Dict } from "@/i18n";
import type {
  AppInfoDto,
  MoveUnitRole,
  OrganizationPlan,
  PagedResult,
  PingResultDto,
  ProgressEvent,
  RootInfo,
  ScanSession,
  ScannedItem,
} from "@/types/ipc";
import { formatBytes } from "@/utils/format";

interface DashboardProps {
  dict: Dict;
  rootInfo: RootInfo | null;
  scanSession: ScanSession | null;
  scanPage: PagedResult<ScannedItem> | null;
  plan: OrganizationPlan | null;
  search: string;
  roleFilter: MoveUnitRole | "";
  tauriAvailable: boolean;
  appInfo: AppInfoDto | null;
  pingResult: PingResultDto | null;
  activeJobId: string | null;
  progress: ProgressEvent | null;
  rulesMdPath: string | null;
  onSelectFolder: () => void;
  onPickRulesMd: () => void;
  onStartScan: () => void;
  onStartAnalysis: () => void;
  onOpenPreview: () => void;
  onSearchChange: (value: string) => void;
  onRoleFilterChange: (value: MoveUnitRole | "") => void;
  onPageChange: (page: number) => void;
  onPing: () => void;
  onStartProgressCheck: () => void;
  onCancelJob: () => void;
}

export function Dashboard({
  dict,
  rootInfo,
  scanSession,
  scanPage,
  plan,
  search,
  roleFilter,
  tauriAvailable,
  appInfo,
  pingResult,
  activeJobId,
  progress,
  rulesMdPath,
  onSelectFolder,
  onPickRulesMd,
  onStartScan,
  onStartAnalysis,
  onOpenPreview,
  onSearchChange,
  onRoleFilterChange,
  onPageChange,
  onPing,
  onStartProgressCheck,
  onCancelJob,
}: DashboardProps) {
  return (
    <div className="space-y-4">
      {/* Header actions */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{dict.dashboard.title}</h1>
          <p className="mt-1 text-sm text-[var(--fp-muted)]">{dict.dashboard.subtitle}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="primary" onClick={onSelectFolder} disabled={!tauriAvailable}>
            <FolderOpen className="h-4 w-4" aria-hidden="true" />
            {dict.dashboard.selectFolder}
          </Button>
          {activeJobId ? (
            <Button variant="danger" onClick={onCancelJob}>
              <Square className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.dashboard.cancelButton}
            </Button>
          ) : (
            <>
              <Button onClick={onStartScan} disabled={!tauriAvailable || !rootInfo}>
                <FolderSearch className="h-4 w-4" aria-hidden="true" />
                {dict.dashboard.scanButton}
              </Button>
              <Button
                variant="secondary"
                onClick={onStartAnalysis}
                disabled={!tauriAvailable || !scanSession}
              >
                <Sparkles className="h-4 w-4" aria-hidden="true" />
                {dict.dashboard.analyzeButton}
              </Button>
            </>
          )}
        </div>
      </div>

      {!tauriAvailable && (
        <div
          role="alert"
          className="fp-card flex items-center gap-2 rounded-lg border border-[var(--fp-warn)] bg-[var(--fp-surface)] px-3.5 py-2.5 text-sm text-[var(--fp-warn)]"
        >
          <AlertTriangle className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{dict.dashboard.tauriUnavailable}</span>
        </div>
      )}

      {/* Selected directory bar + validation flags */}
      <div className="fp-card space-y-2 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] px-3.5 py-2.5 text-sm">
        <div className="flex flex-wrap items-center gap-2">
          <span className="font-medium text-[var(--fp-muted)]">
            {dict.dashboard.selectedRootLabel}:
          </span>
          <span className="min-w-0 flex-1 truncate font-mono text-xs text-[var(--fp-text)]">
            {rootInfo?.canonicalPath ?? dict.dashboard.noFolderSelected}
          </span>
          {rootInfo?.freeBytes !== null && rootInfo?.freeBytes !== undefined && (
            <span className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-0.5 text-xs tabular-nums text-[var(--fp-muted)]">
              {dict.dashboard.freeSpaceLabel}: {formatBytes(rootInfo.freeBytes)}
            </span>
          )}
          <button
            type="button"
            onClick={onPickRulesMd}
            disabled={!tauriAvailable}
            title={rulesMdPath ?? dict.dashboard.rulesBadgeDefault}
            className="inline-flex cursor-pointer items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-0.5 text-xs text-[var(--fp-text)] hover:border-[var(--fp-accent)] hover:text-[var(--fp-accent)] disabled:opacity-50"
          >
            <FileText className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span className="max-w-[12rem] truncate">
              {rulesMdPath
                ? `${dict.dashboard.rulesBadgeCustom}: ${rulesMdPath.split(/[/\\]/).pop() ?? rulesMdPath}`
                : dict.dashboard.rulesBadgeDefault}
            </span>
          </button>
        </div>

        {rootInfo && rootInfo.existingManagedFolders.length > 0 && (
          <p className="text-xs text-[var(--fp-accent)]">
            {dict.dashboard.managedFoldersDetected}:{" "}
            <span className="font-mono">{rootInfo.existingManagedFolders.join(", ")}</span>
          </p>
        )}

        {rootInfo?.rootHasProjectMarker && (
          <div className="flex items-center gap-1.5 text-xs text-[var(--fp-warn)]">
            <AlertTriangle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span>
              {dict.dashboard.projectMarkerWarning}:{" "}
              <span className="font-mono">{rootInfo.rootProjectMarkers.join(", ")}</span>
            </span>
          </div>
        )}
      </div>

      {/* Live progress bar */}
      {progress && (
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <ProgressBar
            value={progress.percent}
            label={
              progress.currentItem
                ? `${progress.message} (${progress.currentItem})`
                : progress.message
            }
          />
        </div>
      )}

      {/* Summary metrics when scan session exists */}
      {scanSession && (
        <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
            <dt className="text-xs text-[var(--fp-muted)]">{dict.dashboard.summaryFiles}</dt>
            <dd className="mt-1 text-lg font-semibold tabular-nums">
              {scanSession.totalFiles.toLocaleString()}
            </dd>
          </div>
          <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
            <dt className="text-xs text-[var(--fp-muted)]">{dict.dashboard.summaryDirs}</dt>
            <dd className="mt-1 text-lg font-semibold tabular-nums">
              {scanSession.totalDirs.toLocaleString()}
            </dd>
          </div>
          <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
            <dt className="text-xs text-[var(--fp-muted)]">{dict.dashboard.summaryBytes}</dt>
            <dd className="mt-1 text-lg font-semibold tabular-nums">
              {formatBytes(scanSession.totalBytes)}
            </dd>
          </div>
          <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
            <dt className="text-xs text-[var(--fp-muted)]">{dict.dashboard.summaryWarnings}</dt>
            <dd className="mt-1 text-lg font-semibold tabular-nums text-[var(--fp-warn)]">
              {(scanSession.warningCount + scanSession.errorCount).toLocaleString()}
            </dd>
          </div>
        </dl>
      )}

      {/* Dual-pane explorer workspace (ADR-14) */}
      <div className="grid min-h-80 grid-cols-1 gap-4 xl:grid-cols-2">
        <section className="fp-card flex min-w-0 flex-col overflow-hidden rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)]">
          <div className="flex items-center justify-between gap-2 border-b border-[var(--fp-border)] px-3.5 py-2.5">
            <div className="flex items-center gap-2">
              <FolderTree className="h-4 w-4 text-[var(--fp-accent)]" aria-hidden="true" />
              <h2 className="text-sm font-semibold">{dict.dashboard.leftPaneTitle}</h2>
            </div>
            {scanSession && (
              <span className="font-mono text-[11px] text-[var(--fp-muted)]">
                {scanSession.status}
              </span>
            )}
          </div>
          {scanPage ? (
            <FileList
              dict={dict}
              result={scanPage}
              search={search}
              roleFilter={roleFilter}
              onSearchChange={onSearchChange}
              onRoleFilterChange={onRoleFilterChange}
              onPageChange={onPageChange}
            />
          ) : (
            <div className="flex flex-1 flex-col items-center justify-center p-6 text-center text-sm text-[var(--fp-muted)]">
              <p className="max-w-sm">{dict.dashboard.leftPaneEmpty}</p>
            </div>
          )}
        </section>

        <section className="fp-card flex min-w-0 flex-col rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)]">
          <div className="flex items-center gap-2 border-b border-[var(--fp-border)] px-3.5 py-2.5">
            <FolderOpen className="h-4 w-4 text-[var(--fp-ok)]" aria-hidden="true" />
            <h2 className="text-sm font-semibold">{dict.dashboard.rightPaneTitle}</h2>
          </div>
          {plan ? (
            <div className="flex flex-1 flex-col gap-3 p-4 text-xs">
              <ul className="space-y-1.5">
                {plan.groups.map((g) => (
                  <li
                    key={g.folderName}
                    className="flex items-center justify-between rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2"
                  >
                    <span className="truncate font-mono">{g.folderName}</span>
                    <span className="tabular-nums text-[var(--fp-muted)]">{g.itemCount}</span>
                  </li>
                ))}
              </ul>
              <div className="mt-auto flex justify-end">
                <Button variant="primary" onClick={onOpenPreview}>
                  {dict.analysis.openPreview}
                </Button>
              </div>
            </div>
          ) : (
            <div className="flex flex-1 flex-col justify-center gap-3 p-6 text-sm text-[var(--fp-muted)]">
              <p className="text-center">{dict.dashboard.rightPaneEmpty}</p>
              <ul className="mx-auto space-y-1.5 font-mono text-xs text-[var(--fp-text)]">
                {dict.dashboard.previewHintItems.map((line) => (
                  <li
                    key={line}
                    className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2.5 py-1"
                  >
                    {line}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </section>
      </div>

      {/* Foundation diagnostics (kept compact) */}
      <section className="fp-card space-y-3 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-semibold">{dict.dashboard.diagnosticsTitle}</h2>
          <div className="flex flex-wrap items-center gap-2">
            <Button onClick={onPing} disabled={!tauriAvailable}>
              <Radio className="h-4 w-4" aria-hidden="true" />
              {dict.dashboard.pingButton}
            </Button>
            <Button
              onClick={onStartProgressCheck}
              disabled={!tauriAvailable || activeJobId !== null}
            >
              <Play className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.dashboard.progressCheckButton}
            </Button>
          </div>
        </div>

        {pingResult && (
          <div className="flex items-center gap-2 rounded-md border border-[var(--fp-ok)] bg-[var(--fp-elevated)] px-3 py-2 text-xs text-[var(--fp-ok)]">
            <CheckCircle2 className="h-4 w-4 shrink-0" aria-hidden="true" />
            <span>
              {dict.dashboard.pingSuccess}: {pingResult.reply} (core {pingResult.coreVersion})
            </span>
          </div>
        )}

        {appInfo && (
          <dl className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-2">
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.coreVersion}</dt>
              <dd className="mt-0.5 font-mono text-[var(--fp-text)]">v{appInfo.coreVersion}</dd>
            </div>
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.schemaVersion}</dt>
              <dd className="mt-0.5 font-mono text-[var(--fp-text)]">v{appInfo.schemaVersion}</dd>
            </div>
          </dl>
        )}
      </section>
    </div>
  );
}
