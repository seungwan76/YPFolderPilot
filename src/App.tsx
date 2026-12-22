import { useCallback, useEffect, useState } from "react";
import { AppShell, type NavPage } from "@/components/layout/AppShell";
import { Button } from "@/components/common/Button";
import { Dialog } from "@/components/common/Dialog";
import { getDictionary } from "@/i18n";
import { AnalysisPage } from "@/pages/AnalysisPage";
import { Dashboard } from "@/pages/Dashboard";
import { HistoryPage } from "@/pages/HistoryPage";
import { PlaceholderPage } from "@/pages/PlaceholderPage";
import { PreviewPage } from "@/pages/PreviewPage";
import { SettingsPage } from "@/pages/SettingsPage";
import {
  cancelJob,
  checkPendingRecovery,
  checkUndoEligibility,
  executeApprovedPlan,
  executeUndo,
  getAiStatus,
  getAnalysisResults,
  getAppInfo,
  getPlanPreview,
  getScanItems,
  getScanSession,
  getSettings,
  getTransactionDetail,
  isTauriEnvironment,
  listTransactions,
  onAiDisabled,
  onJobCompleted,
  onJobFailed,
  onJobProgress,
  pingBackend,
  resolveRecovery,
  runFoundationCheck,
  selectDirectoryDialog,
  selectRulesMarkdownDialog,
  startAnalysis,
  startScan,
  updatePlanOverrides,
  updateSettings,
  validateRootDirectory,
} from "@/services/tauriClient";
import type {
  AiProviderStatus,
  AnalysisRowDto,
  AppInfoDto,
  AppSettings,
  IpcError,
  MoveUnitRole,
  OrganizationPlan,
  PagedResult,
  PendingRecovery,
  PingResultDto,
  ProgressEvent,
  RootInfo,
  ScanSession,
  ScannedItem,
  TransactionRecord,
  UserOverride,
} from "@/types/ipc";

const DEFAULT_SETTINGS: AppSettings = {
  classificationThresholds: { high: 0.72, medium: 0.45 },
  mediumDefaultAction: "topic_with_warning",
  moveUnitMode: "smart_unit",
  rerunMode: "incremental",
  reclassifyResourcesOnRerun: true,
  removeEmptyDirs: true,
  integrityMode: "balanced",
  excludePatterns: ["node_modules", "target", ".git"],
  includeHidden: false,
  uiLanguage: "ko-KR",
  uiTheme: "dark",
  aiEnabled: false,
  rulesMdPath: null,
  maxTopLevelTopics: null,
};

const PAGE_SIZE = 50;

function formatError(err: unknown): string {
  if (typeof err === "object" && err !== null && "message" in err) {
    const ipc = err as Partial<IpcError>;
    return ipc.code ? `[${ipc.code}] ${ipc.message}` : String(ipc.message);
  }
  return String(err);
}

export default function App() {
  const tauriAvailable = isTauriEnvironment();
  const [activePage, setActivePage] = useState<NavPage>("dashboard");
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [appInfo, setAppInfo] = useState<AppInfoDto | null>(null);
  const [aiStatus, setAiStatus] = useState<AiProviderStatus | null>(null);
  const [aiConsentOpen, setAiConsentOpen] = useState(false);
  const [rootInfo, setRootInfo] = useState<RootInfo | null>(null);
  const [scanSession, setScanSession] = useState<ScanSession | null>(null);
  const [scanPage, setScanPage] = useState<PagedResult<ScannedItem> | null>(null);
  const [analysisRows, setAnalysisRows] = useState<AnalysisRowDto[]>([]);
  const [plan, setPlan] = useState<OrganizationPlan | null>(null);
  const [transactions, setTransactions] = useState<TransactionRecord[]>([]);
  const [recoveries, setRecoveries] = useState<PendingRecovery[]>([]);
  const [search, setSearch] = useState("");
  const [roleFilter, setRoleFilter] = useState<MoveUnitRole | "">("");
  const [pingResult, setPingResult] = useState<PingResultDto | null>(null);
  const [activeJobId, setActiveJobId] = useState<string | null>(null);
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [statusText, setStatusText] = useState<string>("");
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const dict = getDictionary(settings.uiLanguage);

  const loadScanPage = useCallback(
    async (sessionId: string, page: number, q: string, role: MoveUnitRole | "") => {
      try {
        const res = await getScanItems(sessionId, page, PAGE_SIZE, {
          search: q.trim() || undefined,
          moveUnitRole: role || undefined,
        });
        setScanPage(res);
      } catch (err) {
        setErrorMessage(formatError(err));
      }
    },
    [],
  );

  useEffect(() => {
    document.documentElement.lang = settings.uiLanguage === "en-US" ? "en" : "ko";
    document.documentElement.dataset.theme = settings.uiTheme;
  }, [settings.uiLanguage, settings.uiTheme]);

  useEffect(() => {
    const pageTitle = dict.nav[activePage];
    document.title = `${pageTitle} | ${dict.app.name}`;
  }, [activePage, dict]);

  const refreshHistory = useCallback(async () => {
    if (!tauriAvailable) return;
    try {
      const [txList, pendingList] = await Promise.all([
        listTransactions(),
        checkPendingRecovery(),
      ]);
      setTransactions(txList);
      setRecoveries(pendingList);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  }, [tauriAvailable]);

  useEffect(() => {
    if (!tauriAvailable) {
      setStatusText(dict.app.statusReady);
      return;
    }

    let cancelled = false;
    Promise.all([
      getAppInfo(),
      getSettings(),
      listTransactions(),
      checkPendingRecovery(),
      getAiStatus(),
    ])
      .then(([info, loaded, txList, pendingList, ai]) => {
        if (cancelled) return;
        setAppInfo(info);
        setSettings(loaded);
        setTransactions(txList);
        setRecoveries(pendingList);
        setAiStatus(ai);
        setStatusText(getDictionary(loaded.uiLanguage).app.statusReady);
      })
      .catch((err) => {
        if (!cancelled) {
          setErrorMessage(formatError(err));
        }
      });

    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tauriAvailable]);

  useEffect(() => {
    if (!tauriAvailable) return;
    let unlistenProgress: (() => void) | undefined;
    let unlistenCompleted: (() => void) | undefined;
    let unlistenFailed: (() => void) | undefined;
    let unlistenAiDisabled: (() => void) | undefined;

    onJobProgress((evt) => {
      setProgress(evt);
    })
      .then((fn) => {
        unlistenProgress = fn;
      })
      .catch(() => {});

    onJobCompleted(async (evt) => {
      setActiveJobId(null);
      setStatusText(evt.cancelled ? dict.common.cancelled : evt.message);
      if (evt.summaryId?.startsWith("sc_")) {
        try {
          const session = await getScanSession(evt.summaryId);
          setScanSession(session);
          setAnalysisRows([]);
          setPlan(null);
          setSearch("");
          setRoleFilter("");
          await loadScanPage(evt.summaryId, 1, "", "");
        } catch (err) {
          setErrorMessage(formatError(err));
        }
      } else if (evt.summaryId?.startsWith("pl_")) {
        try {
          const loadedPlan = await getPlanPreview(evt.summaryId);
          setPlan(loadedPlan);
          if (loadedPlan) {
            const rows = await getAnalysisResults(loadedPlan.sessionId);
            setAnalysisRows(rows);
            setActivePage("preview");
          }
        } catch (err) {
          setErrorMessage(formatError(err));
        }
      } else if (evt.summaryId?.startsWith("tx_")) {
        await refreshHistory();
        setActivePage("history");
      }
    })
      .then((fn) => {
        unlistenCompleted = fn;
      })
      .catch(() => {});

    onJobFailed((evt) => {
      setActiveJobId(null);
      setStatusText(dict.common.errorTitle);
      setErrorMessage(`[${evt.errorCode}] ${evt.message}`);
    })
      .then((fn) => {
        unlistenFailed = fn;
      })
      .catch(() => {});

    onAiDisabled((evt) => {
      setSettings((prev) => ({ ...prev, aiEnabled: false }));
      setErrorMessage(`${dict.settings.aiDisabledAfterFailure}\n(${evt.reason})`);
    })
      .then((fn) => {
        unlistenAiDisabled = fn;
      })
      .catch(() => {});

    return () => {
      unlistenProgress?.();
      unlistenCompleted?.();
      unlistenFailed?.();
      unlistenAiDisabled?.();
    };
  }, [
    tauriAvailable,
    dict.common.cancelled,
    dict.common.errorTitle,
    dict.settings.aiDisabledAfterFailure,
    loadScanPage,
    refreshHistory,
  ]);

  const handleSelectFolder = async () => {
    try {
      const picked = await selectDirectoryDialog();
      if (!picked) return;
      const validated = await validateRootDirectory(picked);
      setRootInfo(validated);
      setScanSession(null);
      setScanPage(null);
      setAnalysisRows([]);
      setPlan(null);
      setProgress(null);
      setStatusText(validated.canonicalPath);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleStartScan = async () => {
    if (!rootInfo) return;
    try {
      setProgress(null);
      setScanSession(null);
      setScanPage(null);
      setAnalysisRows([]);
      setPlan(null);
      const { jobId } = await startScan(rootInfo.canonicalPath);
      setActiveJobId(jobId);
      setStatusText(dict.common.running);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const runAnalysisJob = async (withAiConsent: boolean) => {
    if (!scanSession) return;
    try {
      setProgress(null);
      const { jobId } = await startAnalysis(scanSession.id, withAiConsent);
      setActiveJobId(jobId);
      setStatusText(dict.common.running);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleStartAnalysis = async () => {
    if (!scanSession) return;
    if (settings.aiEnabled && aiStatus?.keyConfigured) {
      setAiConsentOpen(true);
      return;
    }
    await runAnalysisJob(false);
  };

  const handleApplyOverrides = async (
    overrides: UserOverride[],
    removeEmptyDirs: boolean,
    topicLabelOverrides?: Record<string, string>,
  ) => {
    if (!plan) return;
    try {
      const revised = await updatePlanOverrides(
        plan.id,
        overrides,
        removeEmptyDirs,
        topicLabelOverrides,
      );
      setPlan(revised);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleExecutePlan = async (planId: string, planHash: string) => {
    try {
      setProgress(null);
      const { jobId } = await executeApprovedPlan(planId, planHash, true);
      setActiveJobId(jobId);
      setStatusText(dict.common.running);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleSearchChange = (value: string) => {
    setSearch(value);
    if (scanSession) {
      void loadScanPage(scanSession.id, 1, value, roleFilter);
    }
  };

  const handleRoleFilterChange = (value: MoveUnitRole | "") => {
    setRoleFilter(value);
    if (scanSession) {
      void loadScanPage(scanSession.id, 1, search, value);
    }
  };

  const handlePageChange = (page: number) => {
    if (scanSession) {
      void loadScanPage(scanSession.id, page, search, roleFilter);
    }
  };

  const handlePing = async () => {
    try {
      const res = await pingBackend("phase6");
      setPingResult(res);
      setStatusText(`${dict.dashboard.pingSuccess}: ${res.reply}`);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleStartProgressCheck = async () => {
    try {
      setProgress(null);
      const jobId = await runFoundationCheck();
      setActiveJobId(jobId);
      setStatusText(dict.common.running);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleCancelJob = async () => {
    if (!activeJobId) return;
    try {
      await cancelJob(activeJobId);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handleSaveSettings = async (next: AppSettings) => {
    try {
      const saved = await updateSettings(next);
      setSettings(saved);
      setStatusText(getDictionary(saved.uiLanguage).settings.saved);
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  const handlePickRulesMdFromDashboard = async () => {
    try {
      const picked = await selectRulesMarkdownDialog();
      if (!picked) return;
      await handleSaveSettings({ ...settings, rulesMdPath: picked });
    } catch (err) {
      setErrorMessage(formatError(err));
    }
  };

  return (
    <AppShell
      dict={dict}
      activePage={activePage}
      onNavigate={setActivePage}
      selectedRoot={rootInfo?.canonicalPath ?? null}
      statusText={statusText || dict.app.statusReady}
    >
      {activePage === "dashboard" && (
        <Dashboard
          dict={dict}
          rootInfo={rootInfo}
          scanSession={scanSession}
          scanPage={scanPage}
          plan={plan}
          search={search}
          roleFilter={roleFilter}
          tauriAvailable={tauriAvailable}
          appInfo={appInfo}
          pingResult={pingResult}
          activeJobId={activeJobId}
          progress={progress}
          rulesMdPath={settings.rulesMdPath}
          onSelectFolder={handleSelectFolder}
          onPickRulesMd={() => void handlePickRulesMdFromDashboard()}
          onStartScan={handleStartScan}
          onStartAnalysis={handleStartAnalysis}
          onOpenPreview={() => setActivePage("preview")}
          onSearchChange={handleSearchChange}
          onRoleFilterChange={handleRoleFilterChange}
          onPageChange={handlePageChange}
          onPing={handlePing}
          onStartProgressCheck={handleStartProgressCheck}
          onCancelJob={handleCancelJob}
        />
      )}

      {activePage === "analysis" &&
        (analysisRows.length > 0 ? (
          <AnalysisPage
            dict={dict}
            rows={analysisRows}
            onOpenPreview={() => setActivePage("preview")}
          />
        ) : (
          <PlaceholderPage
            title={dict.placeholders.analysisTitle}
            description={dict.placeholders.analysisDesc}
            badge={dict.placeholders.phaseBadge}
          />
        ))}

      {activePage === "preview" &&
        (plan ? (
          <PreviewPage
            key={plan.sessionId}
            dict={dict}
            plan={plan}
            busy={activeJobId !== null}
            onApplyOverrides={handleApplyOverrides}
            onExecutePlan={handleExecutePlan}
          />
        ) : (
          <PlaceholderPage
            title={dict.placeholders.previewTitle}
            description={dict.placeholders.previewDesc}
            badge={dict.placeholders.phaseBadge}
          />
        ))}

      {activePage === "history" && (
        <HistoryPage
          dict={dict}
          transactions={transactions}
          recoveries={recoveries}
          busy={activeJobId !== null}
          onRefresh={() => void refreshHistory()}
          onInspectDetail={getTransactionDetail}
          onCheckUndo={checkUndoEligibility}
          onExecuteUndo={async (txId, policy) => {
            try {
              setProgress(null);
              const { jobId } = await executeUndo(txId, policy);
              setActiveJobId(jobId);
              setStatusText(dict.common.running);
            } catch (err) {
              setErrorMessage(formatError(err));
            }
          }}
          onResolveRecovery={async (journalPath, action) => {
            try {
              await resolveRecovery(journalPath, action);
              await refreshHistory();
            } catch (err) {
              setErrorMessage(formatError(err));
            }
          }}
        />
      )}

      {activePage === "settings" && (
        <SettingsPage
          key={`${settings.uiLanguage}-${settings.uiTheme}-${settings.moveUnitMode}-${settings.aiEnabled}`}
          dict={dict}
          settings={settings}
          appInfo={appInfo}
          aiStatus={aiStatus}
          tauriAvailable={tauriAvailable}
          onSave={handleSaveSettings}
        />
      )}

      <Dialog
        open={aiConsentOpen}
        title={dict.settings.aiConsentTitle}
        closeLabel={dict.common.close}
        onClose={() => setAiConsentOpen(false)}
      >
        <p className="text-sm text-[var(--fp-muted)]">{dict.settings.aiConsentBody}</p>
        <div className="mt-4 flex flex-wrap justify-end gap-2">
          <Button
            onClick={() => {
              setAiConsentOpen(false);
              void runAnalysisJob(false);
            }}
          >
            {dict.settings.aiConsentLocalOnly}
          </Button>
          <Button
            variant="primary"
            onClick={() => {
              setAiConsentOpen(false);
              void runAnalysisJob(true);
            }}
          >
            {dict.settings.aiConsentAgree}
          </Button>
        </div>
      </Dialog>

      <Dialog
        open={errorMessage !== null}
        title={dict.common.errorTitle}
        closeLabel={dict.common.close}
        onClose={() => setErrorMessage(null)}
      >
        <p className="text-sm text-[var(--fp-danger)]">{errorMessage}</p>
        <div className="mt-4 flex justify-end">
          <Button variant="primary" onClick={() => setErrorMessage(null)}>
            {dict.common.close}
          </Button>
        </div>
      </Dialog>
    </AppShell>
  );
}
