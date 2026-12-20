import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  HelpCircle,
  Info,
  Search,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@/components/common/Button";
import { Dialog } from "@/components/common/Dialog";
import type { Dict } from "@/i18n";
import type { AnalysisRowDto, ConfidenceTier } from "@/types/ipc";

interface AnalysisPageProps {
  dict: Dict;
  rows: AnalysisRowDto[];
  onOpenPreview: () => void;
}

export function AnalysisPage({ dict, rows, onOpenPreview }: AnalysisPageProps) {
  const [search, setSearch] = useState("");
  const [tierFilter, setTierFilter] = useState<ConfidenceTier | "">("");
  const [selectedRow, setSelectedRow] = useState<AnalysisRowDto | null>(null);

  const counts = useMemo(() => {
    let high = 0;
    let medium = 0;
    let low = 0;
    for (const r of rows) {
      if (r.confidenceTier === "HIGH") high += 1;
      else if (r.confidenceTier === "MEDIUM") medium += 1;
      else low += 1;
    }
    return { total: rows.length, high, medium, low };
  }, [rows]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return rows.filter((r) => {
      if (tierFilter && r.confidenceTier !== tierFilter) return false;
      if (!q) return true;
      return (
        r.relativePath.toLowerCase().includes(q) ||
        (r.topicLabel?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [rows, search, tierFilter]);

  const renderTierBadge = (tier: ConfidenceTier, score: number) => {
    const pct = `${Math.round(score * 100)}%`;
    switch (tier) {
      case "HIGH":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-ok)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] font-medium text-[var(--fp-ok)]">
            <CheckCircle2 className="h-3 w-3" aria-hidden="true" />
            HIGH {pct}
          </span>
        );
      case "MEDIUM":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-warn)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] font-medium text-[var(--fp-warn)]">
            <AlertTriangle className="h-3 w-3" aria-hidden="true" />
            MEDIUM {pct}
          </span>
        );
      case "LOW":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-muted)]">
            <HelpCircle className="h-3 w-3" aria-hidden="true" />
            LOW {pct}
          </span>
        );
      default:
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-muted)]">
            <HelpCircle className="h-3 w-3" aria-hidden="true" />
            UNCLASSIFIED
          </span>
        );
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{dict.analysis.title}</h1>
          <p className="mt-1 text-sm text-[var(--fp-muted)]">{dict.analysis.subtitle}</p>
        </div>
        <Button variant="primary" onClick={onOpenPreview}>
          {dict.analysis.openPreview}
          <ArrowRight className="h-4 w-4" aria-hidden="true" />
        </Button>
      </div>

      {/* Summary cards */}
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.analysis.totalAnalyzed}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums">{counts.total}</dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.analysis.highCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums text-[var(--fp-ok)]">
            {counts.high}
          </dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.analysis.mediumCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums text-[var(--fp-warn)]">
            {counts.medium}
          </dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.analysis.lowCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums text-[var(--fp-muted)]">
            {counts.low}
          </dd>
        </div>
      </dl>

      {/* Filterable results table */}
      <section className="fp-card overflow-hidden rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)]">
        <div className="flex flex-wrap items-center gap-2 border-b border-[var(--fp-border)] p-3">
          <div className="relative min-w-52 flex-1">
            <label htmlFor="analysis-search" className="sr-only">
              {dict.dashboard.searchPlaceholder}
            </label>
            <Search
              className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--fp-muted)]"
              aria-hidden="true"
            />
            <input
              id="analysis-search"
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={dict.dashboard.searchPlaceholder}
              className="w-full rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] py-1.5 pr-2 pl-8 text-xs text-[var(--fp-text)] placeholder:text-[var(--fp-muted)]"
            />
          </div>
          <label htmlFor="tier-filter" className="sr-only">
            {dict.analysis.colTier}
          </label>
          <select
            id="tier-filter"
            value={tierFilter}
            onChange={(e) => setTierFilter(e.target.value as ConfidenceTier | "")}
            className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2.5 py-1.5 text-xs text-[var(--fp-text)]"
          >
            <option value="">{dict.analysis.tierAll}</option>
            <option value="HIGH">HIGH</option>
            <option value="MEDIUM">MEDIUM</option>
            <option value="LOW">LOW</option>
            <option value="UNCLASSIFIED">UNCLASSIFIED</option>
          </select>
        </div>

        <div className="fp-scroll max-h-[28rem] overflow-auto">
          {filtered.length === 0 ? (
            <p className="p-8 text-center text-sm text-[var(--fp-muted)]">
              {dict.analysis.noMatches}
            </p>
          ) : (
            <table className="w-full border-collapse text-left text-xs">
              <caption className="sr-only">{dict.analysis.title}</caption>
              <thead className="sticky top-0 border-b border-[var(--fp-border)] bg-[var(--fp-sidebar)] text-[var(--fp-muted)]">
                <tr>
                  <th scope="col" className="px-3 py-2 font-medium">
                    {dict.analysis.colFile}
                  </th>
                  <th scope="col" className="px-3 py-2 font-medium">
                    {dict.analysis.colTopic}
                  </th>
                  <th scope="col" className="px-2 py-2 font-medium">
                    {dict.analysis.colTier}
                  </th>
                  <th scope="col" className="px-2 py-2 font-medium">
                    {dict.analysis.colExtraction}
                  </th>
                  <th scope="col" className="px-3 py-2 text-right font-medium">
                    {dict.analysis.colEvidence}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--fp-border)]">
                {filtered.map((row) => (
                  <tr key={row.fileMetaId} className="hover:bg-[var(--fp-elevated)]">
                    <td className="max-w-xs truncate px-3 py-2 font-mono" title={row.relativePath}>
                      {row.relativePath}
                    </td>
                    <td className="px-3 py-2">{row.topicLabel ?? "00. Resources"}</td>
                    <td className="whitespace-nowrap px-2 py-2">
                      {renderTierBadge(row.confidenceTier, row.confidenceScore)}
                    </td>
                    <td className="whitespace-nowrap px-2 py-2 font-mono text-[11px] text-[var(--fp-muted)]">
                      {row.extractionStatus}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-right">
                      <Button
                        variant="ghost"
                        className="min-h-7 px-2 py-1 text-xs"
                        onClick={() => setSelectedRow(row)}
                      >
                        <Info className="h-3.5 w-3.5" aria-hidden="true" />
                        {dict.analysis.viewEvidence}
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </section>

      <Dialog
        open={selectedRow !== null}
        title={dict.analysis.evidenceTitle}
        closeLabel={dict.common.close}
        onClose={() => setSelectedRow(null)}
      >
        {selectedRow && (
          <div className="space-y-3 text-xs">
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2.5 font-mono break-all">
              {selectedRow.relativePath}
            </div>
            <div>
              <h3 className="font-semibold text-[var(--fp-muted)]">{dict.analysis.reasonLabel}</h3>
              <p className="mt-1 text-sm">{selectedRow.evidence.decisionReason}</p>
            </div>
            {selectedRow.evidence.matchedKeywords.length > 0 && (
              <div>
                <h3 className="font-semibold text-[var(--fp-muted)]">
                  {dict.analysis.matchedKeywords}
                </h3>
                <ul className="mt-1 space-y-1">
                  {selectedRow.evidence.matchedKeywords.map((kw, i) => (
                    <li
                      key={`${kw.term}-${i}`}
                      className="flex items-center justify-between rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2.5 py-1"
                    >
                      <span className="font-mono">
                        {kw.term}{" "}
                        <span className="text-[var(--fp-muted)]">({kw.field})</span>
                      </span>
                      <span className="tabular-nums text-[var(--fp-accent)]">
                        {Math.round(kw.contribution * 100)}%
                      </span>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {selectedRow.evidence.similarItems.length > 0 && (
              <div>
                <h3 className="font-semibold text-[var(--fp-muted)]">
                  {dict.analysis.similarItems}
                </h3>
                <ul className="mt-1 space-y-1 font-mono text-[11px]">
                  {selectedRow.evidence.similarItems.map((peer) => (
                    <li
                      key={peer}
                      className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-1"
                    >
                      {peer}
                    </li>
                  ))}
                </ul>
              </div>
            )}
            <div className="flex justify-end pt-2">
              <Button variant="primary" onClick={() => setSelectedRow(null)}>
                {dict.common.close}
              </Button>
            </div>
          </div>
        )}
      </Dialog>
    </div>
  );
}
