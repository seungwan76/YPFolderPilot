import {
  AlertTriangle,
  ChevronLeft,
  ChevronRight,
  FileText,
  Folder,
  FolderGit2,
  Link2Off,
  Search,
  Shield,
} from "lucide-react";
import { Button } from "@/components/common/Button";
import type { Dict } from "@/i18n";
import type { MoveUnitRole, PagedResult, ScannedItem } from "@/types/ipc";
import { formatBytes } from "@/utils/format";

interface FileListProps {
  dict: Dict;
  result: PagedResult<ScannedItem>;
  search: string;
  roleFilter: MoveUnitRole | "";
  onSearchChange: (value: string) => void;
  onRoleFilterChange: (value: MoveUnitRole | "") => void;
  onPageChange: (nextPage: number) => void;
}

export function FileList({
  dict,
  result,
  search,
  roleFilter,
  onSearchChange,
  onRoleFilterChange,
  onPageChange,
}: FileListProps) {
  const totalPages = Math.max(1, Math.ceil(result.total / result.pageSize));

  const renderRole = (item: ScannedItem) => {
    switch (item.moveUnitRole) {
      case "ATOMIC_FOLDER":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-accent)] bg-[var(--fp-accent-soft)] px-1.5 py-0.5 text-[11px] text-[var(--fp-accent)]">
            <FolderGit2 className="h-3 w-3" aria-hidden="true" />
            {dict.dashboard.roleAtomicFolder}
          </span>
        );
      case "CONTAINER_FLATTENED":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-muted)]">
            <Folder className="h-3 w-3" aria-hidden="true" />
            {dict.dashboard.roleContainer}
          </span>
        );
      case "SKIPPED_LINK":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-warn)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-warn)]">
            <Link2Off className="h-3 w-3" aria-hidden="true" />
            {dict.dashboard.roleSkippedLink}
          </span>
        );
      case "PROTECTED":
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-muted)]">
            <Shield className="h-3 w-3" aria-hidden="true" />
            {dict.dashboard.roleProtected}
          </span>
        );
      default:
        return (
          <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[11px] text-[var(--fp-text)]">
            <FileText className="h-3 w-3" aria-hidden="true" />
            {dict.dashboard.roleMoveTarget}
          </span>
        );
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center gap-2 border-b border-[var(--fp-border)] p-2.5">
        <div className="relative min-w-44 flex-1">
          <label htmlFor="scan-search" className="sr-only">
            {dict.dashboard.searchPlaceholder}
          </label>
          <Search
            className="pointer-events-none absolute top-1/2 left-2.5 h-3.5 w-3.5 -translate-y-1/2 text-[var(--fp-muted)]"
            aria-hidden="true"
          />
          <input
            id="scan-search"
            type="search"
            value={search}
            placeholder={dict.dashboard.searchPlaceholder}
            onChange={(e) => onSearchChange(e.target.value)}
            className="w-full rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] py-1 pr-2 pl-8 text-xs text-[var(--fp-text)] placeholder:text-[var(--fp-muted)]"
          />
        </div>
        <label htmlFor="scan-role-filter" className="sr-only">
          {dict.dashboard.roleFilterLabel}
        </label>
        <select
          id="scan-role-filter"
          value={roleFilter}
          onChange={(e) => onRoleFilterChange(e.target.value as MoveUnitRole | "")}
          className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-1 text-xs text-[var(--fp-text)]"
        >
          <option value="">{dict.dashboard.roleAll}</option>
          <option value="MOVE_TARGET">{dict.dashboard.roleMoveTarget}</option>
          <option value="ATOMIC_FOLDER">{dict.dashboard.roleAtomicFolder}</option>
          <option value="CONTAINER_FLATTENED">{dict.dashboard.roleContainer}</option>
          <option value="SKIPPED_LINK">{dict.dashboard.roleSkippedLink}</option>
          <option value="PROTECTED">{dict.dashboard.roleProtected}</option>
        </select>
      </div>

      {/* Semantic table */}
      <div className="fp-scroll max-h-80 min-h-40 flex-1 overflow-auto">
        {result.items.length === 0 ? (
          <p className="p-6 text-center text-xs text-[var(--fp-muted)]">
            {dict.dashboard.noScanMatches}
          </p>
        ) : (
          <table className="w-full border-collapse text-left text-xs">
            <caption className="sr-only">{dict.dashboard.leftPaneTitle}</caption>
            <thead className="sticky top-0 border-b border-[var(--fp-border)] bg-[var(--fp-sidebar)] text-[var(--fp-muted)]">
              <tr>
                <th scope="col" className="px-3 py-2 font-medium">
                  {dict.dashboard.colName}
                </th>
                <th scope="col" className="px-2 py-2 font-medium">
                  {dict.dashboard.colRole}
                </th>
                <th scope="col" className="px-2 py-2 font-medium">
                  {dict.dashboard.colStatus}
                </th>
                <th scope="col" className="px-3 py-2 text-right font-medium">
                  {dict.dashboard.colSize}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--fp-border)]">
              {result.items.map((item) => (
                <tr key={item.id} className="hover:bg-[var(--fp-elevated)]">
                  <td className="max-w-xs truncate px-3 py-1.5 font-mono" title={item.relativePath}>
                    <span className="inline-flex items-center gap-1.5">
                      {item.entryType === "DIR" ? (
                        <Folder
                          className="h-3.5 w-3.5 shrink-0 text-[var(--fp-accent)]"
                          aria-hidden="true"
                        />
                      ) : item.scanStatus === "LINK_SKIPPED" ? (
                        <Link2Off
                          className="h-3.5 w-3.5 shrink-0 text-[var(--fp-warn)]"
                          aria-hidden="true"
                        />
                      ) : (
                        <FileText
                          className="h-3.5 w-3.5 shrink-0 text-[var(--fp-muted)]"
                          aria-hidden="true"
                        />
                      )}
                      <span className="truncate">{item.relativePath}</span>
                    </span>
                    {item.note && (
                      <div className="truncate pl-5 font-sans text-[11px] text-[var(--fp-muted)]">
                        {item.note}
                      </div>
                    )}
                  </td>
                  <td className="whitespace-nowrap px-2 py-1.5">{renderRole(item)}</td>
                  <td className="whitespace-nowrap px-2 py-1.5">
                    {item.scanStatus === "OK" ? (
                      <span className="text-[var(--fp-ok)]">OK</span>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-[var(--fp-warn)]">
                        <AlertTriangle className="h-3 w-3" aria-hidden="true" />
                        {item.scanStatus}
                      </span>
                    )}
                  </td>
                  <td className="whitespace-nowrap px-3 py-1.5 text-right tabular-nums text-[var(--fp-muted)]">
                    {item.entryType === "DIR" ? "—" : formatBytes(item.sizeBytes)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>

      {/* Pagination */}
      <div className="flex items-center justify-between border-t border-[var(--fp-border)] px-3 py-2 text-xs text-[var(--fp-muted)]">
        <span className="tabular-nums">
          {dict.dashboard.pageInfo} {result.page} / {totalPages} ({result.total})
        </span>
        <div className="flex items-center gap-1.5">
          <Button
            className="min-h-7 px-2 py-1 text-xs"
            disabled={result.page <= 1}
            onClick={() => onPageChange(result.page - 1)}
          >
            <ChevronLeft className="h-3.5 w-3.5" aria-hidden="true" />
            {dict.dashboard.prevPage}
          </Button>
          <Button
            className="min-h-7 px-2 py-1 text-xs"
            disabled={result.page >= totalPages}
            onClick={() => onPageChange(result.page + 1)}
          >
            {dict.dashboard.nextPage}
            <ChevronRight className="h-3.5 w-3.5" aria-hidden="true" />
          </Button>
        </div>
      </div>
    </div>
  );
}
