import {
  AlertTriangle,
  CheckCircle2,
  FileDown,
  FileText,
  RotateCcw,
  Save,
  ShieldOff,
} from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/common/Button";
import type { Dict } from "@/i18n";
import {
  saveSampleRulesMarkdownDialog,
  saveSampleRulesMd,
  selectRulesMarkdownDialog,
} from "@/services/tauriClient";
import type {
  AiProviderStatus,
  AppInfoDto,
  AppSettings,
  IntegrityMode,
  LanguageMode,
  MediumDefaultAction,
  MoveUnitMode,
  RerunMode,
  ThemeMode,
} from "@/types/ipc";

interface SettingsPageProps {
  dict: Dict;
  settings: AppSettings;
  appInfo: AppInfoDto | null;
  aiStatus: AiProviderStatus | null;
  tauriAvailable: boolean;
  onSave: (next: AppSettings) => Promise<void>;
}

export function SettingsPage({
  dict,
  settings,
  appInfo,
  aiStatus,
  tauriAvailable,
  onSave,
}: SettingsPageProps) {
  const [draft, setDraft] = useState<AppSettings>(settings);
  const [excludeText, setExcludeText] = useState<string>(settings.excludePatterns.join("\n"));
  const [validationError, setValidationError] = useState<string | null>(null);
  const [savedNotice, setSavedNotice] = useState(false);
  const [rulesNotice, setRulesNotice] = useState<string | null>(null);

  const handlePickRulesMd = async () => {
    setRulesNotice(null);
    const picked = await selectRulesMarkdownDialog();
    if (!picked) return;
    const next = { ...draft, rulesMdPath: picked };
    setDraft(next);
    await onSave(next);
    setSavedNotice(true);
  };

  const handleClearRulesMd = async () => {
    setRulesNotice(null);
    const next = { ...draft, rulesMdPath: null };
    setDraft(next);
    await onSave(next);
    setSavedNotice(true);
  };

  const handleSaveSampleRulesMd = async () => {
    setRulesNotice(null);
    const target = await saveSampleRulesMarkdownDialog();
    if (!target) return;
    const written = await saveSampleRulesMd(target);
    setRulesNotice(`${dict.settings.rulesMdSampleSaved}: ${written}`);
  };

  const handleSave = async () => {
    setSavedNotice(false);
    setValidationError(null);
    const { high, medium } = draft.classificationThresholds;
    if (
      Number.isNaN(high) ||
      Number.isNaN(medium) ||
      high < 0 ||
      high > 1 ||
      medium < 0 ||
      medium > 1 ||
      medium >= high
    ) {
      setValidationError(dict.settings.thresholdError);
      return;
    }
    if (
      draft.maxTopLevelTopics !== null &&
      (!Number.isInteger(draft.maxTopLevelTopics) || draft.maxTopLevelTopics < 1)
    ) {
      setValidationError(dict.settings.maxTopLevelTopicsError);
      return;
    }

    const patterns = excludeText
      .split(/[\n,]/)
      .map((s) => s.trim())
      .filter((s) => s.length > 0);

    await onSave({
      ...draft,
      excludePatterns: patterns,
    });
    setSavedNotice(true);
  };

  return (
    <div className="max-w-3xl space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">{dict.settings.title}</h1>
          <p className="mt-1 text-sm text-[var(--fp-muted)]">{dict.settings.subtitle}</p>
        </div>
        <Button variant="primary" onClick={() => void handleSave()} disabled={!tauriAvailable}>
          <Save className="h-4 w-4" aria-hidden="true" />
          {dict.settings.save}
        </Button>
      </div>

      {validationError && (
        <div
          role="alert"
          className="flex items-center gap-2 rounded-md border border-[var(--fp-danger)] bg-[var(--fp-surface)] px-3 py-2 text-sm text-[var(--fp-danger)]"
        >
          <AlertTriangle className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{validationError}</span>
        </div>
      )}

      {savedNotice && (
        <div
          role="status"
          className="flex items-center gap-2 rounded-md border border-[var(--fp-ok)] bg-[var(--fp-surface)] px-3 py-2 text-sm text-[var(--fp-ok)]"
        >
          <CheckCircle2 className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{dict.settings.saved}</span>
        </div>
      )}

      <div className="fp-card space-y-4 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4">
        <div className="space-y-1.5">
          <label htmlFor="move-unit" className="block text-sm font-medium">
            {dict.settings.moveUnitLabel}
          </label>
          <select
            id="move-unit"
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
            value={draft.moveUnitMode}
            onChange={(e) =>
              setDraft({ ...draft, moveUnitMode: e.target.value as MoveUnitMode })
            }
          >
            <option value="smart_unit">{dict.settings.moveUnitSmart}</option>
            <option value="preserve_folders">{dict.settings.moveUnitPreserve}</option>
            <option value="flatten_all">{dict.settings.moveUnitFlatten}</option>
          </select>
        </div>

        <div className="space-y-1.5">
          <label htmlFor="max-top-level-topics" className="block text-sm font-medium">
            {dict.settings.maxTopLevelTopicsLabel}
          </label>
          <input
            id="max-top-level-topics"
            type="number"
            min={1}
            step={1}
            placeholder={dict.settings.maxTopLevelTopicsPlaceholder}
            aria-describedby="max-top-level-topics-hint"
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)] placeholder:text-[var(--fp-muted)]"
            value={draft.maxTopLevelTopics ?? ""}
            onChange={(e) => {
              const raw = e.target.value.trim();
              setDraft({
                ...draft,
                maxTopLevelTopics: raw === "" ? null : Number(raw),
              });
            }}
          />
          <p id="max-top-level-topics-hint" className="text-xs text-[var(--fp-muted)]">
            {dict.settings.maxTopLevelTopicsHint}
          </p>
        </div>

        <div className="space-y-1.5">
          <label htmlFor="rerun-mode" className="block text-sm font-medium">
            {dict.settings.rerunModeLabel}
          </label>
          <select
            id="rerun-mode"
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
            value={draft.rerunMode}
            onChange={(e) => setDraft({ ...draft, rerunMode: e.target.value as RerunMode })}
          >
            <option value="incremental">{dict.settings.rerunIncremental}</option>
            <option value="full_reorganize">{dict.settings.rerunFull}</option>
          </select>
        </div>

        <div className="flex items-start gap-2.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <input
            id="reclassify-resources"
            type="checkbox"
            className="mt-1 h-4 w-4"
            checked={draft.reclassifyResourcesOnRerun}
            aria-describedby="reclassify-resources-hint"
            onChange={(e) =>
              setDraft({ ...draft, reclassifyResourcesOnRerun: e.target.checked })
            }
          />
          <div>
            <label htmlFor="reclassify-resources" className="text-sm font-medium">
              {dict.settings.reclassifyResourcesLabel}
            </label>
            <p id="reclassify-resources-hint" className="text-xs text-[var(--fp-muted)]">
              {dict.settings.reclassifyResourcesHint}
            </p>
          </div>
        </div>

        <div className="flex items-start gap-2.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <input
            id="remove-empty-dirs"
            type="checkbox"
            className="mt-1 h-4 w-4"
            checked={draft.removeEmptyDirs}
            aria-describedby="remove-empty-dirs-hint"
            onChange={(e) => setDraft({ ...draft, removeEmptyDirs: e.target.checked })}
          />
          <div>
            <label htmlFor="remove-empty-dirs" className="text-sm font-medium">
              {dict.settings.removeEmptyDirsLabel}
            </label>
            <p id="remove-empty-dirs-hint" className="text-xs text-[var(--fp-muted)]">
              {dict.settings.removeEmptyDirsHint}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <input
            id="include-hidden"
            type="checkbox"
            className="h-4 w-4"
            checked={draft.includeHidden}
            onChange={(e) => setDraft({ ...draft, includeHidden: e.target.checked })}
          />
          <label htmlFor="include-hidden" className="text-sm font-medium">
            {dict.settings.includeHiddenLabel}
          </label>
        </div>

        <div className="space-y-1.5">
          <label htmlFor="integrity-mode" className="block text-sm font-medium">
            {dict.settings.integrityModeLabel}
          </label>
          <select
            id="integrity-mode"
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
            value={draft.integrityMode}
            onChange={(e) =>
              setDraft({ ...draft, integrityMode: e.target.value as IntegrityMode })
            }
          >
            <option value="balanced">{dict.settings.integrityBalanced}</option>
            <option value="paranoid">{dict.settings.integrityParanoid}</option>
          </select>
        </div>

        <div className="space-y-1.5">
          <label htmlFor="medium-action" className="block text-sm font-medium">
            {dict.settings.mediumActionLabel}
          </label>
          <select
            id="medium-action"
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
            value={draft.mediumDefaultAction}
            onChange={(e) =>
              setDraft({
                ...draft,
                mediumDefaultAction: e.target.value as MediumDefaultAction,
              })
            }
          >
            <option value="topic_with_warning">{dict.settings.mediumTopicWarn}</option>
            <option value="keep_in_resources">{dict.settings.mediumKeepResources}</option>
          </select>
        </div>

        <fieldset className="space-y-2 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <legend className="px-1 text-sm font-medium">{dict.settings.thresholdsLabel}</legend>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label htmlFor="th-medium" className="block text-xs text-[var(--fp-muted)]">
                {dict.settings.mediumThreshold}
              </label>
              <input
                id="th-medium"
                type="number"
                min={0}
                max={0.99}
                step={0.01}
                value={draft.classificationThresholds.medium}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    classificationThresholds: {
                      ...draft.classificationThresholds,
                      medium: Number(e.target.value),
                    },
                  })
                }
                className="mt-1 w-full rounded border border-[var(--fp-border)] bg-[var(--fp-surface)] px-2.5 py-1.5 text-sm tabular-nums"
              />
            </div>
            <div>
              <label htmlFor="th-high" className="block text-xs text-[var(--fp-muted)]">
                {dict.settings.highThreshold}
              </label>
              <input
                id="th-high"
                type="number"
                min={0.01}
                max={1}
                step={0.01}
                value={draft.classificationThresholds.high}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    classificationThresholds: {
                      ...draft.classificationThresholds,
                      high: Number(e.target.value),
                    },
                  })
                }
                className="mt-1 w-full rounded border border-[var(--fp-border)] bg-[var(--fp-surface)] px-2.5 py-1.5 text-sm tabular-nums"
              />
            </div>
          </div>
        </fieldset>

        <div className="space-y-1.5">
          <label htmlFor="exclude-patterns" className="block text-sm font-medium">
            {dict.settings.excludePatternsLabel}
          </label>
          <textarea
            id="exclude-patterns"
            rows={3}
            value={excludeText}
            onChange={(e) => setExcludeText(e.target.value)}
            className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 font-mono text-xs text-[var(--fp-text)]"
          />
        </div>

        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
          <div className="space-y-1.5">
            <label htmlFor="ui-language" className="block text-sm font-medium">
              {dict.settings.languageLabel}
            </label>
            <select
              id="ui-language"
              className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
              value={draft.uiLanguage}
              onChange={(e) =>
                setDraft({ ...draft, uiLanguage: e.target.value as LanguageMode })
              }
            >
              <option value="ko-KR">한국어 (ko-KR)</option>
              <option value="en-US">English (en-US)</option>
            </select>
          </div>

          <div className="space-y-1.5">
            <label htmlFor="ui-theme" className="block text-sm font-medium">
              {dict.settings.themeLabel}
            </label>
            <select
              id="ui-theme"
              className="w-full rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] px-3 py-2 text-sm text-[var(--fp-text)]"
              value={draft.uiTheme}
              onChange={(e) => setDraft({ ...draft, uiTheme: e.target.value as ThemeMode })}
            >
              <option value="dark">{dict.settings.themeDark}</option>
              <option value="light">{dict.settings.themeLight}</option>
              <option value="system">{dict.settings.themeSystem}</option>
            </select>
          </div>
        </div>

        <div className="space-y-2.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <FileText className="h-4 w-4 shrink-0 text-[var(--fp-accent)]" aria-hidden="true" />
            <span>{dict.settings.rulesMdSectionTitle}</span>
          </div>
          <p className="text-xs text-[var(--fp-muted)]">{dict.settings.rulesMdHint}</p>
          <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-surface)] px-2.5 py-2 font-mono text-xs break-all">
            {draft.rulesMdPath ?? dict.settings.rulesMdDefault}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button
              onClick={() => void handlePickRulesMd()}
              disabled={!tauriAvailable}
            >
              <FileText className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.settings.rulesMdPick}
            </Button>
            <Button
              onClick={() => void handleSaveSampleRulesMd()}
              disabled={!tauriAvailable}
            >
              <FileDown className="h-3.5 w-3.5" aria-hidden="true" />
              {dict.settings.rulesMdSaveSample}
            </Button>
            {draft.rulesMdPath && (
              <Button
                onClick={() => void handleClearRulesMd()}
                disabled={!tauriAvailable}
              >
                <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                {dict.settings.rulesMdClear}
              </Button>
            )}
          </div>
          {rulesNotice && (
            <p className="text-xs text-[var(--fp-ok)]">{rulesNotice}</p>
          )}
        </div>

        <div className="space-y-2.5 rounded-md border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-3">
          <div className="flex items-center gap-2 text-sm font-medium">
            <ShieldOff className="h-4 w-4 shrink-0 text-[var(--fp-accent)]" aria-hidden="true" />
            <span>{dict.settings.aiSectionTitle}</span>
          </div>
          <div className="flex items-start gap-2.5">
            <input
              id="ai-enabled"
              type="checkbox"
              className="mt-1 h-4 w-4"
              checked={draft.aiEnabled}
              aria-describedby="ai-enabled-hint"
              onChange={(e) => setDraft({ ...draft, aiEnabled: e.target.checked })}
            />
            <div>
              <label htmlFor="ai-enabled" className="text-sm font-medium">
                {dict.settings.aiEnableLabel}
              </label>
              <p id="ai-enabled-hint" className="text-xs text-[var(--fp-muted)]">
                {dict.settings.aiEnableHint}
              </p>
            </div>
          </div>
          {aiStatus && (
            <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--fp-border)] bg-[var(--fp-surface)] px-2.5 py-1.5 text-xs">
              <span className="font-mono">
                {aiStatus.provider} · {aiStatus.model}
              </span>
              {aiStatus.keyConfigured ? (
                <span className="text-[var(--fp-ok)]">{dict.settings.aiKeyConfigured}</span>
              ) : aiStatus.isPlaceholder ? (
                <span className="text-[var(--fp-warn)]">{dict.settings.aiKeyPlaceholder}</span>
              ) : (
                <span className="text-[var(--fp-muted)]">{dict.settings.aiKeyMissing}</span>
              )}
            </div>
          )}
          {aiStatus?.envFileFound && aiStatus.keyConfigured && draft.aiEnabled && (
            <p className="text-[11px] text-[var(--fp-ok)]">{dict.settings.aiAutoEnabledNote}</p>
          )}
          <p className="text-[11px] text-[var(--fp-muted)]">{dict.settings.aiDisabledNotice}</p>
        </div>
      </div>

      {appInfo && (
        <section className="fp-card space-y-2 rounded-lg border border-[var(--fp-border)] bg-[var(--fp-surface)] p-4 text-xs">
          <h2 className="text-sm font-semibold">{dict.settings.diagnosticsHeading}</h2>
          <dl className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.coreVersion}</dt>
              <dd className="mt-0.5 font-mono">v{appInfo.coreVersion}</dd>
            </div>
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.schemaVersion}</dt>
              <dd className="mt-0.5 font-mono">v{appInfo.schemaVersion}</dd>
            </div>
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2 sm:col-span-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.dbPath}</dt>
              <dd className="mt-0.5 break-all font-mono">{appInfo.dbPath}</dd>
            </div>
            <div className="rounded border border-[var(--fp-border)] bg-[var(--fp-elevated)] p-2 sm:col-span-2">
              <dt className="text-[var(--fp-muted)]">{dict.dashboard.logDir}</dt>
              <dd className="mt-0.5 break-all font-mono">{appInfo.logDir}</dd>
            </div>
          </dl>
        </section>
      )}
    </div>
  );
}
