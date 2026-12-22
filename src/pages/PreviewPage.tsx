import {
  AlertTriangle,
  ArrowRight,
  Check,
  Folder,
  FolderMinus,
  FolderPlus,
  Pencil,
  Search,
  ShieldCheck,
  Trash2,
  X,
} from "lucide-react";
import { useMemo, useState } from "react";
import { Button } from "@/components/common/Button";
import { Dialog } from "@/components/common/Dialog";
import type { Dict } from "@/i18n";
import type { OrganizationPlan, PlanItem, UserOverride } from "@/types/ipc";
import { cn } from "@/utils/cn";

const RESOURCES_TOPIC_KEY = "__RESOURCES__";

interface PreviewPageProps {
  dict: Dict;
  plan: OrganizationPlan;
  busy: boolean;
  onApplyOverrides: (
    overrides: UserOverride[],
    removeEmptyDirs: boolean,
    topicLabelOverrides?: Record<string, string>,
  ) => Promise<void>;
  onExecutePlan: (planId: string, planHash: string) => Promise<void>;
}

function stripNumericPrefix(folderName: string): string {
  // Keep nested format/topic paths (e.g. `01. PDF/IEEE`) intact so renaming preserves the parent prefix.
  if (folderName.includes("/")) return folderName;
  const m = /^\d+\.\s*(.+)$/.exec(folderName);
  return m?.[1] ?? folderName;
}

function makeCustomTopicKey(label: string): string {
  const slug = label
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9가-힣]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return `custom_${slug || Date.now().toString(36)}`;
}

function getBaseName(relPath: string): string {
  const normalized = relPath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

function matchesFilenamePattern(item: PlanItem, rawQuery: string): boolean {
  const query = rawQuery.trim();
  if (!query) return true;
  const sourceName = getBaseName(item.sourceRelPath);
  const targetName = getBaseName(item.targetRelPath);
  // Support wildcard `*` and `?` safely; otherwise perform case-insensitive substring match.
  if (query.includes("*") || query.includes("?")) {
    const escaped = query
      .replace(/[.+^${}()|[\]\\]/g, "\\$&")
      .replace(/\*/g, ".*")
      .replace(/\?/g, ".");
    try {
      const re = new RegExp(escaped, "i");
      return re.test(sourceName) || re.test(targetName);
    } catch {
      const lower = query.toLowerCase();
      return (
        sourceName.toLowerCase().includes(lower) ||
        targetName.toLowerCase().includes(lower)
      );
    }
  }
  const lower = query.toLowerCase();
  return (
    sourceName.toLowerCase().includes(lower) ||
    targetName.toLowerCase().includes(lower)
  );
}

export function PreviewPage({
  dict,
  plan,
  busy,
  onApplyOverrides,
  onExecutePlan,
}: PreviewPageProps) {
  const [selectedTopicKey, setSelectedTopicKey] = useState<string>("");
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [overridesMap, setOverridesMap] = useState<Record<string, UserOverride>>({});
  const [topicLabelOverrides, setTopicLabelOverrides] = useState<Record<string, string>>({});
  const [customFolders, setCustomFolders] = useState<Record<string, string>>({});
  const [removeEmpty, setRemoveEmpty] = useState<boolean>(plan.emptyDirRmCount > 0);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [updating, setUpdating] = useState(false);

  // Add-folder inline state
  const [addingFolder, setAddingFolder] = useState(false);
  const [newFolderName, setNewFolderName] = useState("");
  const [folderError, setFolderError] = useState<string | null>(null);

  // Rename inline state
  const [editingKey, setEditingKey] = useState<string | null>(null);
  const [editingLabel, setEditingLabel] = useState("");

  // Build map from folderName -> topicKey for items lookup and move dropdown value.
  const folderNameToKey = useMemo(() => {
    const map = new Map<string, string>();
    for (const g of plan.groups) {
      map.set(g.folderName, g.topicKey);
    }
    return map;
  }, [plan.groups]);

  // Combine planned groups + empty custom folders awaiting file moves.
  const displayGroups = useMemo(() => {
    const activeKeys = new Set(plan.groups.map((g) => g.topicKey));
    const extras = Object.entries(customFolders)
      .filter(([key]) => !activeKeys.has(key))
      .map(([key, label]) => ({
        topicKey: key,
        folderName: label,
        itemCount: 0,
        mediumWarningCount: 0,
        isResources: false,
        isExistingManaged: false,
        isCustomEmpty: true,
      }));
    return [
      ...plan.groups.map((g) => ({ ...g, isCustomEmpty: false })),
      ...extras,
    ];
  }, [plan.groups, customFolders]);

  // Destination options for the per-row move dropdown.
  const moveTargetOptions = useMemo(() => {
    const opts: Array<{ key: string; label: string }> = [];
    const seen = new Set<string>();
    for (const g of displayGroups) {
      if (g.isResources || seen.has(g.topicKey)) continue;
      seen.add(g.topicKey);
      opts.push({ key: g.topicKey, label: g.folderName });
    }
    opts.push({ key: RESOURCES_TOPIC_KEY, label: dict.preview.resourcesLabel });
    return opts;
  }, [displayGroups, dict.preview.resourcesLabel]);

  const selectedFolderName = useMemo(() => {
    if (!selectedTopicKey) return "";
    return (
      plan.groups.find((g) => g.topicKey === selectedTopicKey)?.folderName ??
      customFolders[selectedTopicKey] ??
      ""
    );
  }, [plan.groups, customFolders, selectedTopicKey]);

  const groupItems = useMemo(() => {
    if (!selectedTopicKey) return plan.items;
    if (!selectedFolderName) return [];
    return plan.items.filter(
      (i) =>
        i.topicFolder === selectedFolderName ||
        (i.opType === "CREATE_DIR" && i.targetRelPath === selectedFolderName),
    );
  }, [plan.items, selectedTopicKey, selectedFolderName]);

  const trimmedQuery = searchQuery.trim();

  const visibleItems = useMemo(() => {
    if (!trimmedQuery) return groupItems;
    return groupItems.filter((i) => matchesFilenamePattern(i, trimmedQuery));
  }, [groupItems, trimmedQuery]);

  const applyPlanUpdate = async (
    nextOverrides: Record<string, UserOverride>,
    nextRemoveEmpty: boolean,
    nextLabels: Record<string, string>,
  ) => {
    setUpdating(true);
    try {
      await onApplyOverrides(
        Object.values(nextOverrides),
        nextRemoveEmpty,
        Object.keys(nextLabels).length > 0 ? nextLabels : undefined,
      );
    } finally {
      setUpdating(false);
    }
  };

  const handleToggleItem = async (item: PlanItem, enabled: boolean) => {
    if (!item.fileMetaId) return;
    const nextMap: Record<string, UserOverride> = {
      ...overridesMap,
      [item.fileMetaId]: {
        ...(overridesMap[item.fileMetaId] ?? { fileMetaId: item.fileMetaId }),
        enabled,
      },
    };
    setOverridesMap(nextMap);
    await applyPlanUpdate(nextMap, removeEmpty, topicLabelOverrides);
  };

  const handleMoveItem = async (item: PlanItem, targetKey: string) => {
    if (!item.fileMetaId) return;
    const nextOverrides: Record<string, UserOverride> = {
      ...overridesMap,
      [item.fileMetaId]: {
        ...(overridesMap[item.fileMetaId] ?? { fileMetaId: item.fileMetaId }),
        enabled: true,
        targetTopicKey: targetKey,
      },
    };
    setOverridesMap(nextOverrides);
    const nextLabels =
      targetKey in customFolders
        ? { ...topicLabelOverrides, [targetKey]: customFolders[targetKey] }
        : topicLabelOverrides;
    if (targetKey in customFolders) {
      setTopicLabelOverrides(nextLabels);
    }
    await applyPlanUpdate(nextOverrides, removeEmpty, nextLabels);
  };

  const handleToggleEmptyDirs = async (checked: boolean) => {
    setRemoveEmpty(checked);
    await applyPlanUpdate(overridesMap, checked, topicLabelOverrides);
  };

  const handleAddFolder = () => {
    setFolderError(null);
    const trimmed = newFolderName.trim();
    if (!trimmed) return;
    const lower = trimmed.toLowerCase();
    const exists = displayGroups.some(
      (g) =>
        !g.isResources &&
        (g.folderName.toLowerCase() === lower ||
          stripNumericPrefix(g.folderName).toLowerCase() === lower),
    );
    if (exists) {
      setFolderError(dict.preview.duplicateFolderError);
      return;
    }
    const key = makeCustomTopicKey(trimmed);
    setCustomFolders((prev) => ({ ...prev, [key]: trimmed }));
    setTopicLabelOverrides((prev) => ({ ...prev, [key]: trimmed }));
    setNewFolderName("");
    setAddingFolder(false);
    setSelectedTopicKey("");
  };

  const handleRemoveEmptyCustomFolder = (key: string) => {
    setCustomFolders((prev) => {
      const next = { ...prev };
      delete next[key];
      return next;
    });
    setTopicLabelOverrides((prev) => {
      const next = { ...prev };
      delete next[key];
      return next;
    });
    if (selectedTopicKey === key) {
      setSelectedTopicKey("");
    }
  };

  const startRename = (topicKey: string, currentFolderName: string) => {
    setFolderError(null);
    setEditingKey(topicKey);
    setEditingLabel(stripNumericPrefix(currentFolderName));
  };

  const commitRename = async (topicKey: string, isCustomEmpty: boolean) => {
    const trimmed = editingLabel.trim();
    if (!trimmed) {
      setEditingKey(null);
      return;
    }
    const nextLabels = { ...topicLabelOverrides, [topicKey]: trimmed };
    setTopicLabelOverrides(nextLabels);
    if (topicKey in customFolders) {
      setCustomFolders((prev) => ({ ...prev, [topicKey]: trimmed }));
    }
    setEditingKey(null);
    if (!isCustomEmpty) {
      await applyPlanUpdate(overridesMap, removeEmpty, nextLabels);
    }
  };

  const renderOpIcon = (item: PlanItem) => {
    switch (item.opType) {
      case "CREATE_DIR":
        return <FolderPlus className="h-3.5 w-3.5 text-[var(--fp-ok)]" aria-hidden="true" />;
      case "REMOVE_EMPTY_DIR":
        return <FolderMinus className="h-3.5 w-3.5 text-[var(--fp-warn)]" aria-hidden="true" />;
      case "MOVE_DIR":
        return <Folder className="h-3.5 w-3.5 text-[var(--fp-accent)]" aria-hidden="true" />;
      default:
        return <ArrowRight className="h-3.5 w-3.5 text-[var(--fp-text)]" aria-hidden="true" />;
    }
  };

  const currentTopicKeyForItem = (item: PlanItem): string => {
    if (!item.topicFolder) return RESOURCES_TOPIC_KEY;
    return folderNameToKey.get(item.topicFolder) ?? RESOURCES_TOPIC_KEY;
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <h1 className="text-xl font-semibold tracking-tight">{dict.preview.title}</h1>
            <span className="inline-flex items-center gap-1 rounded border border-[var(--fp-ok)] bg-[var(--fp-elevated)] px-2 py-0.5 text-xs font-medium text-[var(--fp-ok)]">
              <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.preview.readOnlyBadge}
            </span>
          </div>
          <p className="mt-1 text-sm text-[var(--fp-muted)]">{dict.preview.subtitle}</p>
        </div>
        <Button
          variant="primary"
          onClick={() => setConfirmOpen(true)}
          disabled={updating || busy || plan.status === "EXECUTED"}
        >
          {dict.preview.approveButton}
        </Button>
      </div>

      {/* Summary metrics */}
      <dl className="grid grid-cols-2 gap-3 sm:grid-cols-5">
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.preview.topicCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums">{plan.topicCount}</dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.preview.moveCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums">{plan.moveCount}</dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.preview.resourcesCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums">{plan.resourcesCount}</dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.preview.emptyDirRmCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums">{plan.emptyDirRmCount}</dd>
        </div>
        <div className="fp-card rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-3">
          <dt className="text-xs text-[var(--fp-muted)]">{dict.preview.warningsCount}</dt>
          <dd className="mt-1 text-lg font-semibold tabular-nums text-[var(--fp-warn)]">
            {plan.warningCount}
          </dd>
        </div>
      </dl>

      <div className="flex items-center gap-2 rounded-md border border-[var(--fp-border)] bg-[var(--fp-surface)] px-3 py-2 text-xs">
        <input
          id="preview-remove-empty"
          type="checkbox"
          className="h-4 w-4"
          checked={removeEmpty}
          disabled={updating}
          onChange={(e) => void handleToggleEmptyDirs(e.target.checked)}
        />
        <label htmlFor="preview-remove-empty">{dict.preview.removeEmptyToggle}</label>
      </div>

      {/* Dual-pane Preview (ADR-14) */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        {/* Left pane: Planned topic folders */}
        <section className="fp-card flex flex-col overflow-hidden rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)]">
          <div className="flex items-center justify-between gap-2 border-b border-[var(--fp-border)] px-3.5 py-2">
            <span className="text-sm font-semibold">{dict.preview.groupsPaneTitle}</span>
            <button
              type="button"
              onClick={() => {
                setAddingFolder((v) => !v);
                setFolderError(null);
              }}
              disabled={updating || busy || plan.status === "EXECUTED"}
              className="inline-flex cursor-pointer items-center gap-1 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-1 text-[11px] font-medium text-[var(--fp-text)] hover:border-[var(--fp-accent)] hover:text-[var(--fp-accent)] disabled:opacity-50"
            >
              <FolderPlus className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.preview.addFolderButton}
            </button>
          </div>

          {addingFolder && (
            <div className="space-y-1.5 border-b border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2.5">
              <div className="flex items-center gap-1.5">
                <input
                  type="text"
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                  placeholder={dict.preview.addFolderPlaceholder}
                  aria-label={dict.preview.addFolderPlaceholder}
                  autoFocus
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleAddFolder();
                    if (e.key === "Escape") {
                      setAddingFolder(false);
                      setFolderError(null);
                    }
                  }}
                  className="min-w-0 flex-1 rounded border border-[var(--fp-border)] bg-[var(--fp-surface)] px-2 py-1 text-xs text-[var(--fp-text)] outline-none focus:border-[var(--fp-accent)]"
                />
                <button
                  type="button"
                  onClick={handleAddFolder}
                  aria-label={dict.preview.addFolderConfirm}
                  className="cursor-pointer rounded bg-[var(--fp-accent)] px-2 py-1 text-[11px] font-medium text-white"
                >
                  {dict.preview.addFolderConfirm}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setAddingFolder(false);
                    setFolderError(null);
                  }}
                  aria-label={dict.preview.cancelLabel}
                  className="cursor-pointer rounded border border-[var(--fp-border)] p-1 text-[var(--fp-muted)] hover:text-[var(--fp-text)]"
                >
                  <X className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
              {folderError && (
                <p className="text-[11px] text-[var(--fp-danger)]">{folderError}</p>
              )}
            </div>
          )}

          <div className="fp-scroll max-h-[28rem] overflow-y-auto p-2">
            <button
              type="button"
              onClick={() => setSelectedTopicKey("")}
              className={cn(
                "mb-1 flex w-full items-center justify-between rounded px-2.5 py-2 text-left text-xs cursor-pointer",
                selectedTopicKey === ""
                  ? "bg-[var(--fp-accent-soft)] text-[var(--fp-accent)] font-medium border border-[var(--fp-accent)]"
                  : "hover:bg-[var(--fp-elevated)] border border-transparent",
              )}
            >
              <span>{dict.preview.allGroups}</span>
              <span className="tabular-nums">{plan.items.length}</span>
            </button>
            {displayGroups.map((g) => {
              const active = selectedTopicKey === g.topicKey;
              const isEditing = editingKey === g.topicKey;
              return (
                <div
                  key={g.topicKey}
                  className={cn(
                    "mb-1 flex w-full flex-col gap-1 rounded px-2.5 py-2 text-left text-xs",
                    active
                      ? "bg-[var(--fp-accent-soft)] text-[var(--fp-accent)] font-medium border border-[var(--fp-accent)]"
                      : "hover:bg-[var(--fp-elevated)] border border-transparent",
                  )}
                >
                  {isEditing ? (
                    <div className="flex items-center gap-1">
                      <input
                        type="text"
                        value={editingLabel}
                        onChange={(e) => setEditingLabel(e.target.value)}
                        aria-label={dict.preview.renameFolderLabel}
                        autoFocus
                        onKeyDown={(e) => {
                          if (e.key === "Enter") {
                            void commitRename(g.topicKey, g.isCustomEmpty);
                          }
                          if (e.key === "Escape") setEditingKey(null);
                        }}
                        className="min-w-0 flex-1 rounded border border-[var(--fp-accent)] bg-[var(--fp-surface)] px-1.5 py-0.5 text-xs text-[var(--fp-text)] outline-none"
                      />
                      <button
                        type="button"
                        aria-label={dict.preview.saveLabel}
                        onClick={() => void commitRename(g.topicKey, g.isCustomEmpty)}
                        className="cursor-pointer rounded p-0.5 text-[var(--fp-ok)] hover:bg-[var(--fp-surface)]"
                      >
                        <Check className="h-3.5 w-3.5" aria-hidden="true" />
                      </button>
                      <button
                        type="button"
                        aria-label={dict.preview.cancelLabel}
                        onClick={() => setEditingKey(null)}
                        className="cursor-pointer rounded p-0.5 text-[var(--fp-muted)] hover:bg-[var(--fp-surface)]"
                      >
                        <X className="h-3.5 w-3.5" aria-hidden="true" />
                      </button>
                    </div>
                  ) : (
                    <div className="flex items-center justify-between gap-1.5">
                      <button
                        type="button"
                        onClick={() => setSelectedTopicKey(g.topicKey)}
                        className="min-w-0 flex-1 cursor-pointer truncate text-left font-mono"
                      >
                        {g.folderName}
                      </button>
                      <div className="flex shrink-0 items-center gap-1">
                        {!g.isResources && plan.status !== "EXECUTED" && (
                          <button
                            type="button"
                            aria-label={`${dict.preview.renameFolderLabel}: ${g.folderName}`}
                            title={dict.preview.renameFolderLabel}
                            onClick={() => startRename(g.topicKey, g.folderName)}
                            className="cursor-pointer rounded p-0.5 text-[var(--fp-muted)] hover:bg-[var(--fp-surface)] hover:text-[var(--fp-accent)]"
                          >
                            <Pencil className="h-3 w-3" aria-hidden="true" />
                          </button>
                        )}
                        {g.isCustomEmpty && (
                          <button
                            type="button"
                            aria-label={`${dict.preview.removeCustomFolderLabel}: ${g.folderName}`}
                            title={dict.preview.removeCustomFolderLabel}
                            onClick={() => handleRemoveEmptyCustomFolder(g.topicKey)}
                            className="cursor-pointer rounded p-0.5 text-[var(--fp-muted)] hover:bg-[var(--fp-surface)] hover:text-[var(--fp-danger)]"
                          >
                            <Trash2 className="h-3 w-3" aria-hidden="true" />
                          </button>
                        )}
                        <span className="tabular-nums">{g.itemCount}</span>
                      </div>
                    </div>
                  )}
                  <div className="flex flex-wrap gap-1.5 text-[10px]">
                    {g.isCustomEmpty && (
                      <span className="rounded border border-dashed border-[var(--fp-accent)] px-1.5 py-0.5 text-[var(--fp-accent)]">
                        {dict.preview.customEmptyTag}
                      </span>
                    )}
                    {g.isExistingManaged && (
                      <span className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-0.5 text-[var(--fp-muted)]">
                        {dict.preview.existingTag}
                      </span>
                    )}
                    {g.mediumWarningCount > 0 && (
                      <span className="inline-flex items-center gap-0.5 rounded border border-[var(--fp-warn)] px-1.5 py-0.5 text-[var(--fp-warn)]">
                        <AlertTriangle className="h-2.5 w-2.5" aria-hidden="true" />
                        {dict.preview.reviewNeededTag} ({g.mediumWarningCount})
                      </span>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </section>

        {/* Right pane: Planned operations list */}
        <section className="fp-card flex min-w-0 flex-col overflow-hidden rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--fp-border)] px-3.5 py-2">
            <div className="flex items-center gap-2">
              <span className="text-sm font-semibold">{dict.preview.movesPaneTitle}</span>
              {trimmedQuery && (
                <span className="rounded bg-[var(--fp-accent-soft)] px-1.5 py-0.5 text-[11px] font-medium tabular-nums text-[var(--fp-accent)]">
                  {dict.preview.searchResultCount}: {visibleItems.length} / {groupItems.length}
                </span>
              )}
            </div>
            <div className="flex items-center gap-1.5">
              <div className="relative flex items-center">
                <Search
                  className="pointer-events-none absolute left-2 h-3.5 w-3.5 text-[var(--fp-muted)]"
                  aria-hidden="true"
                />
                <input
                  type="text"
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  placeholder={dict.preview.searchPlaceholder}
                  aria-label={dict.preview.searchPlaceholder}
                  className="w-56 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] py-1 pl-7 pr-6 text-xs text-[var(--fp-text)] outline-none placeholder:text-[var(--fp-muted)] focus:border-[var(--fp-accent)]"
                />
                {searchQuery && (
                  <button
                    type="button"
                    aria-label={dict.preview.searchClear}
                    onClick={() => setSearchQuery("")}
                    className="absolute right-1.5 cursor-pointer rounded p-0.5 text-[var(--fp-muted)] hover:text-[var(--fp-text)]"
                  >
                    <X className="h-3 w-3" aria-hidden="true" />
                  </button>
                )}
              </div>
              {trimmedQuery && selectedTopicKey && (
                <button
                  type="button"
                  onClick={() => setSelectedTopicKey("")}
                  className="cursor-pointer rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2 py-1 text-[11px] text-[var(--fp-text)] hover:border-[var(--fp-accent)] hover:text-[var(--fp-accent)]"
                >
                  {dict.preview.searchAllGroups}
                </button>
              )}
            </div>
          </div>
          <div className="fp-scroll max-h-[28rem] overflow-auto">
            {visibleItems.length === 0 ? (
              <div className="space-y-2 p-8 text-center text-sm text-[var(--fp-muted)]">
                <p>{dict.preview.emptyState}</p>
                {trimmedQuery && selectedTopicKey && (
                  <button
                    type="button"
                    onClick={() => setSelectedTopicKey("")}
                    className="cursor-pointer rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-2.5 py-1 text-xs text-[var(--fp-text)] hover:border-[var(--fp-accent)] hover:text-[var(--fp-accent)]"
                  >
                    {dict.preview.searchAllGroups}
                  </button>
                )}
              </div>
            ) : (
              <table className="w-full border-collapse text-left text-xs">
                <caption className="sr-only">{dict.preview.movesPaneTitle}</caption>
                <thead className="sticky top-0 border-b border-[var(--fp-border)] bg-[var(--fp-sidebar)] text-[var(--fp-muted)]">
                  <tr>
                    <th scope="col" className="px-2 py-2 text-center font-medium">
                      {dict.preview.colEnable}
                    </th>
                    <th scope="col" className="px-2 py-2 font-medium">
                      {dict.preview.colOp}
                    </th>
                    <th scope="col" className="px-3 py-2 font-medium">
                      {dict.preview.colTransition}
                    </th>
                    <th scope="col" className="px-2 py-2 font-medium">
                      {dict.preview.colMoveTo}
                    </th>
                    <th scope="col" className="px-3 py-2 font-medium">
                      {dict.preview.colWarning}
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--fp-border)]">
                  {visibleItems.map((item) => {
                    const isMovable =
                      item.fileMetaId !== null &&
                      (item.opType === "MOVE_FILE" || item.opType === "MOVE_DIR");
                    return (
                      <tr
                        key={item.id}
                        className={cn(
                          "hover:bg-[var(--fp-elevated)]",
                          !item.enabled && "opacity-50",
                        )}
                      >
                        <td className="px-2 py-1.5 text-center">
                          {item.fileMetaId ? (
                            <input
                              type="checkbox"
                              aria-label={item.sourceRelPath}
                              checked={item.enabled}
                              disabled={updating}
                              onChange={(e) => void handleToggleItem(item, e.target.checked)}
                              className="h-3.5 w-3.5"
                            />
                          ) : (
                            <span className="text-[var(--fp-muted)]">—</span>
                          )}
                        </td>
                        <td className="whitespace-nowrap px-2 py-1.5">
                          <span className="inline-flex items-center gap-1 font-mono text-[11px]">
                            {renderOpIcon(item)}
                            {item.opType}
                          </span>
                        </td>
                        <td className="max-w-md px-3 py-1.5 font-mono text-[11px]">
                          {item.opType === "CREATE_DIR" && (
                            <span className="text-[var(--fp-ok)]">+ {item.targetRelPath}</span>
                          )}
                          {item.opType === "REMOVE_EMPTY_DIR" && (
                            <span className="text-[var(--fp-warn)]">- {item.sourceRelPath}</span>
                          )}
                          {(item.opType === "MOVE_FILE" || item.opType === "MOVE_DIR") && (
                            <div className="break-all">
                              <span className="text-[var(--fp-muted)]">{item.sourceRelPath}</span>
                              <span className="mx-1 text-[var(--fp-accent)]">→</span>
                              <span className="text-[var(--fp-text)]">{item.targetRelPath}</span>
                              {item.userOverride && (
                                <span className="ml-1.5 rounded border border-[var(--fp-accent)] px-1 py-0 text-[9px] text-[var(--fp-accent)]">
                                  {dict.preview.manualTag}
                                </span>
                              )}
                            </div>
                          )}
                        </td>
                        <td className="whitespace-nowrap px-2 py-1.5">
                          {isMovable && plan.status !== "EXECUTED" ? (
                            <select
                              aria-label={`${dict.preview.colMoveTo}: ${item.sourceRelPath}`}
                              value={currentTopicKeyForItem(item)}
                              disabled={updating}
                              onChange={(e) => void handleMoveItem(item, e.target.value)}
                              className="max-w-[11rem] rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-1.5 py-1 text-[11px] text-[var(--fp-text)]"
                            >
                              {moveTargetOptions.map((opt) => (
                                <option key={opt.key} value={opt.key}>
                                  {opt.label}
                                </option>
                              ))}
                            </select>
                          ) : (
                            <span className="text-[var(--fp-muted)]">—</span>
                          )}
                        </td>
                        <td className="whitespace-nowrap px-3 py-1.5 text-[11px]">
                          {item.warningCode ? (
                            <span
                              className="inline-flex items-center gap-1 text-[var(--fp-warn)]"
                              title={item.warningMessage ?? undefined}
                            >
                              <AlertTriangle className="h-3 w-3 shrink-0" aria-hidden="true" />
                              {item.warningCode}
                            </span>
                          ) : (
                            <span className="text-[var(--fp-ok)]">OK</span>
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
          </div>
        </section>
      </div>

      {/* Explicit approval review dialog */}
      <Dialog
        open={confirmOpen}
        title={dict.preview.confirmTitle}
        closeLabel={dict.common.close}
        onClose={() => setConfirmOpen(false)}
      >
        <div className="space-y-3 text-sm">
          <p className="text-[var(--fp-muted)]">{dict.preview.confirmBody}</p>
          <dl className="grid grid-cols-2 gap-2 rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3 text-xs">
            <div>
              <dt className="text-[var(--fp-muted)]">{dict.preview.moveCount}</dt>
              <dd className="font-semibold tabular-nums">{plan.moveCount}</dd>
            </div>
            <div>
              <dt className="text-[var(--fp-muted)]">{dict.preview.topicCount}</dt>
              <dd className="font-semibold tabular-nums">{plan.topicCount}</dd>
            </div>
            <div>
              <dt className="text-[var(--fp-muted)]">{dict.preview.emptyDirRmCount}</dt>
              <dd className="font-semibold tabular-nums">{plan.emptyDirRmCount}</dd>
            </div>
            <div>
              <dt className="text-[var(--fp-muted)]">{dict.preview.warningsCount}</dt>
              <dd className="font-semibold tabular-nums text-[var(--fp-warn)]">
                {plan.warningCount}
              </dd>
            </div>
            <div className="col-span-2 pt-1">
              <dt className="text-[var(--fp-muted)]">{dict.preview.planHashLabel}</dt>
              <dd className="mt-0.5 break-all font-mono text-[11px]">{plan.planHash}</dd>
            </div>
          </dl>
          <div className="flex justify-end gap-2 pt-1">
            <Button onClick={() => setConfirmOpen(false)}>{dict.common.close}</Button>
            <Button
              variant="primary"
              disabled={busy}
              onClick={async () => {
                setConfirmOpen(false);
                await onExecutePlan(plan.id, plan.planHash);
              }}
            >
              {dict.preview.confirmAck}
            </Button>
          </div>
        </div>
      </Dialog>
    </div>
  );
}
