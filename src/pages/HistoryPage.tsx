import {
  AlertTriangle,
  CheckCircle2,
  List,
  RefreshCw,
  RotateCcw,
} from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/common/Button";
import { Dialog } from "@/components/common/Dialog";
import type { Dict } from "@/i18n";
import type {
  PendingRecovery,
  TransactionItemRecord,
  TransactionRecord,
  UndoConflictPolicy,
  UndoPreflight,
} from "@/types/ipc";

interface HistoryPageProps {
  dict: Dict;
  transactions: TransactionRecord[];
  recoveries: PendingRecovery[];
  busy: boolean;
  onRefresh: () => void;
  onInspectDetail: (txId: string) => Promise<TransactionItemRecord[]>;
  onCheckUndo: (txId: string) => Promise<UndoPreflight>;
  onExecuteUndo: (txId: string, policy: UndoConflictPolicy) => Promise<void>;
  onResolveRecovery: (
    journalPath: string,
    action: "cleanup_temps" | "dismiss",
  ) => Promise<void>;
}

export function HistoryPage({
  dict,
  transactions,
  recoveries,
  busy,
  onRefresh,
  onInspectDetail,
  onCheckUndo,
  onExecuteUndo,
  onResolveRecovery,
}: HistoryPageProps) {
  const [detailTxId, setDetailTxId] = useState<string | null>(null);
  const [detailItems, setDetailItems] = useState<TransactionItemRecord[]>([]);
  const [preflight, setPreflight] = useState<UndoPreflight | null>(null);

  const openDetails = async (txId: string) => {
    const items = await onInspectDetail(txId);
    setDetailItems(items);
    setDetailTxId(txId);
  };

  const openUndoPreflight = async (txId: string) => {
    const result = await onCheckUndo(txId);
    setPreflight(result);
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{dict.history.title}</h1>
          <p className="mt-1 text-sm text-[var(--fp-muted)]">{dict.history.subtitle}</p>
        </div>
        <Button onClick={onRefresh} disabled={busy}>
          <RefreshCw className="h-4 w-4" aria-hidden="true" />
          {dict.history.refresh}
        </Button>
      </div>

      {/* Interrupted transaction recovery alerts */}
      {recoveries.length > 0 && (
        <section
          role="alert"
          className="fp-card space-y-3 rounded-lg border border-[var(--fp-warn)] bg-[var(--fp-surface)] p-4"
        >
          <div className="flex items-center gap-2 text-sm font-semibold text-[var(--fp-warn)]">
            <AlertTriangle className="h-4 w-4 shrink-0" aria-hidden="true" />
            <span>
              {dict.history.recoveryBannerTitle} ({recoveries.length})
            </span>
          </div>
          <ul className="space-y-2 text-xs">
            {recoveries.map((rec) => (
              <li
                key={rec.txId}
                className="space-y-2 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <span className="font-mono font-medium">{rec.txId}</span>
                  <div className="flex flex-wrap gap-2">
                    <Button
                      className="min-h-7 px-2 py-1 text-xs"
                      onClick={() => void onResolveRecovery(rec.journalPath, "cleanup_temps")}
                    >
                      {dict.history.recoveryCleanup}
                    </Button>
                    <Button
                      className="min-h-7 px-2 py-1 text-xs"
                      onClick={() => void onResolveRecovery(rec.journalPath, "dismiss")}
                    >
                      {dict.history.recoveryDismiss}
                    </Button>
                  </div>
                </div>
                <p className="font-mono text-[11px] text-[var(--fp-muted)]">{rec.rootPath}</p>
                {rec.items.length > 0 && (
                  <ul className="space-y-1 pl-2">
                    {rec.items.map((item) => (
                      <li key={`${rec.txId}-${item.seq}`} className="text-[11px]">
                        <span className="font-mono font-medium text-[var(--fp-warn)]">
                          [{item.state}]
                        </span>{" "}
                        {item.detail}
                      </li>
                    ))}
                  </ul>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}

      {/* Transaction history table */}
      <section className="fp-card overflow-hidden rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)]">
        <div className="fp-scroll max-h-[30rem] overflow-auto">
          {transactions.length === 0 ? (
            <p className="p-8 text-center text-sm text-[var(--fp-muted)]">
              {dict.history.empty}
            </p>
          ) : (
            <table className="w-full border-collapse text-left text-xs">
              <caption className="sr-only">{dict.history.title}</caption>
              <thead className="sticky top-0 border-b border-[var(--fp-border)] bg-[var(--fp-sidebar)] text-[var(--fp-muted)]">
                <tr>
                  <th scope="col" className="px-3 py-2 font-medium">
                    {dict.history.colId}
                  </th>
                  <th scope="col" className="px-2 py-2 font-medium">
                    {dict.history.colType}
                  </th>
                  <th scope="col" className="px-2 py-2 font-medium">
                    {dict.history.colStatus}
                  </th>
                  <th scope="col" className="px-2 py-2 font-medium">
                    {dict.history.colCounts}
                  </th>
                  <th scope="col" className="px-3 py-2 text-right font-medium">
                    {dict.history.colActions}
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--fp-border)]">
                {transactions.map((tx) => {
                  const canUndo =
                    tx.txType === "ORGANIZE" &&
                    (tx.status === "COMPLETED" ||
                      tx.status === "PARTIAL_FAILED" ||
                      tx.status === "CANCELLED") &&
                    tx.rollbackEligible;
                  return (
                    <tr key={tx.id} className="hover:bg-[var(--fp-elevated)]">
                      <td className="px-3 py-2">
                        <div className="font-mono">{tx.id}</div>
                        <div className="truncate font-mono text-[11px] text-[var(--fp-muted)]">
                          {tx.rootPath}
                        </div>
                      </td>
                      <td className="whitespace-nowrap px-2 py-2 font-mono">{tx.txType}</td>
                      <td className="whitespace-nowrap px-2 py-2 font-mono">
                        {tx.status === "COMPLETED" ? (
                          <span className="inline-flex items-center gap-1 text-[var(--fp-ok)]">
                            <CheckCircle2 className="h-3 w-3" aria-hidden="true" />
                            {tx.status}
                          </span>
                        ) : (
                          <span className="text-[var(--fp-warn)]">{tx.status}</span>
                        )}
                      </td>
                      <td className="whitespace-nowrap px-2 py-2 tabular-nums">
                        {tx.succeededItems} / {tx.skippedItems} / {tx.failedItems}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-right">
                        <div className="inline-flex gap-1.5">
                          <Button
                            variant="ghost"
                            className="min-h-7 px-2 py-1 text-xs"
                            onClick={() => void openDetails(tx.id)}
                          >
                            <List className="h-3.5 w-3.5" aria-hidden="true" />
                            {dict.history.detailsButton}
                          </Button>
                          {canUndo && (
                            <Button
                              className="min-h-7 px-2 py-1 text-xs"
                              disabled={busy}
                              onClick={() => void openUndoPreflight(tx.id)}
                            >
                              <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                              {dict.history.undoButton}
                            </Button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      </section>

      {/* Detail modal */}
      <Dialog
        open={detailTxId !== null}
        title={dict.history.detailTitle}
        closeLabel={dict.common.close}
        onClose={() => setDetailTxId(null)}
      >
        <div className="fp-scroll max-h-80 space-y-1.5 overflow-y-auto text-xs">
          {detailItems.map((item) => (
            <div
              key={item.id}
              className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2 font-mono"
            >
              <div className="flex justify-between gap-2">
                <span>
                  #{item.seqOrder} {item.opType}
                </span>
                <span className="text-[var(--fp-accent)]">{item.status}</span>
              </div>
              {item.sourcePath && (
                <div className="truncate text-[11px] text-[var(--fp-muted)]">
                  {item.sourcePath}
                </div>
              )}
              {item.actualTargetPath && (
                <div className="truncate text-[11px]">→ {item.actualTargetPath}</div>
              )}
            </div>
          ))}
        </div>
      </Dialog>

      {/* Undo preflight modal */}
      <Dialog
        open={preflight !== null}
        title={dict.history.undoDialogTitle}
        closeLabel={dict.common.close}
        onClose={() => setPreflight(null)}
      >
        {preflight && (
          <div className="space-y-3 text-sm">
            {preflight.lifoBlocked ? (
              <div className="flex items-start gap-2 rounded border border-[var(--fp-danger)] bg-[var(--fp-elevated)] p-3 text-xs text-[var(--fp-danger)]">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                <span>{dict.history.undoLifoBlocked}</span>
              </div>
            ) : preflight.eligible ? (
              <div className="flex items-start gap-2 rounded border border-[var(--fp-ok)] bg-[var(--fp-elevated)] p-3 text-xs text-[var(--fp-ok)]">
                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                <span>
                  {dict.history.undoClean} ({preflight.restorableCount})
                </span>
              </div>
            ) : (
              <div className="space-y-2">
                <div className="flex items-start gap-2 rounded border border-[var(--fp-warn)] bg-[var(--fp-elevated)] p-3 text-xs text-[var(--fp-warn)]">
                  <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
                  <span>{dict.history.undoConflictWarning}</span>
                </div>
                <ul className="fp-scroll max-h-44 space-y-1 overflow-y-auto text-xs">
                  {preflight.conflicts.map((c, idx) => (
                    <li
                      key={`${c.seqOrder}-${idx}`}
                      className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2"
                    >
                      <span className="font-mono font-semibold text-[var(--fp-warn)]">
                        [{c.kind}]
                      </span>{" "}
                      {c.message}
                      <div className="truncate font-mono text-[11px] text-[var(--fp-muted)]">
                        {c.path}
                      </div>
                    </li>
                  ))}
                </ul>
              </div>
            )}

            <div className="flex flex-wrap justify-end gap-2 pt-2">
              <Button onClick={() => setPreflight(null)}>{dict.common.close}</Button>
              {!preflight.lifoBlocked && preflight.eligible && (
                <Button
                  variant="primary"
                  onClick={async () => {
                    const id = preflight.transactionId;
                    setPreflight(null);
                    await onExecuteUndo(id, "abort");
                  }}
                >
                  {dict.history.undoConfirmClean}
                </Button>
              )}
              {!preflight.lifoBlocked && !preflight.eligible && (
                <>
                  <Button
                    onClick={async () => {
                      const id = preflight.transactionId;
                      setPreflight(null);
                      await onExecuteUndo(id, "skip_conflicts");
                    }}
                  >
                    {dict.history.undoPolicySkip}
                  </Button>
                  <Button
                    variant="primary"
                    onClick={async () => {
                      const id = preflight.transactionId;
                      setPreflight(null);
                      await onExecuteUndo(id, "rename_on_conflict");
                    }}
                  >
                    {dict.history.undoPolicyRename}
                  </Button>
                </>
              )}
            </div>
          </div>
        )}
      </Dialog>
    </div>
  );
}
