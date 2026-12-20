import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AiDisabledDto,
  AiProviderStatus,
  AnalysisRowDto,
  AppInfoDto,
  AppSettings,
  JobCompletedDto,
  JobFailedDto,
  OrganizationPlan,
  PagedResult,
  PendingRecovery,
  PingResultDto,
  ProgressEvent,
  RootInfo,
  ScanItemFilter,
  ScanOptions,
  ScanSession,
  ScannedItem,
  StartScanResultDto,
  TransactionItemRecord,
  TransactionRecord,
  UndoConflictPolicy,
  UndoPreflight,
  UserOverride,
} from "@/types/ipc";

export const EVENT_JOB_PROGRESS = "fp://job-progress";
export const EVENT_JOB_COMPLETED = "fp://job-completed";
export const EVENT_JOB_FAILED = "fp://job-failed";
export const EVENT_AI_DISABLED = "fp://ai-disabled";

export function isTauriEnvironment(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function selectDirectoryDialog(): Promise<string | null> {
  if (!isTauriEnvironment()) {
    return null;
  }
  const selected = await open({
    directory: true,
    multiple: false,
  });
  return typeof selected === "string" ? selected : null;
}

export async function selectRulesMarkdownDialog(): Promise<string | null> {
  if (!isTauriEnvironment()) {
    return null;
  }
  const selected = await open({
    directory: false,
    multiple: false,
    filters: [{ name: "Markdown", extensions: ["md", "markdown"] }],
  });
  return typeof selected === "string" ? selected : null;
}

export async function saveSampleRulesMarkdownDialog(): Promise<string | null> {
  if (!isTauriEnvironment()) {
    return null;
  }
  const target = await save({
    defaultPath: "folderpilot-rules.md",
    filters: [{ name: "Markdown", extensions: ["md"] }],
  });
  return typeof target === "string" ? target : null;
}

export async function saveSampleRulesMd(path: string): Promise<string> {
  return invoke<string>("save_sample_rules_md", { path });
}

export async function pingBackend(message: string): Promise<PingResultDto> {
  return invoke<PingResultDto>("ping", { message });
}

export async function getAppInfo(): Promise<AppInfoDto> {
  return invoke<AppInfoDto>("get_app_info");
}

export async function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>("get_settings");
}

export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke<AppSettings>("update_settings", { settings });
}

export async function runFoundationCheck(): Promise<string> {
  return invoke<string>("run_foundation_check");
}

export async function cancelJob(jobId: string): Promise<boolean> {
  return invoke<boolean>("cancel_job", { jobId });
}

export function onJobProgress(handler: (event: ProgressEvent) => void): Promise<UnlistenFn> {
  return listen<ProgressEvent>(EVENT_JOB_PROGRESS, (evt) => handler(evt.payload));
}

export function onJobCompleted(handler: (event: JobCompletedDto) => void): Promise<UnlistenFn> {
  return listen<JobCompletedDto>(EVENT_JOB_COMPLETED, (evt) => handler(evt.payload));
}

export function onJobFailed(handler: (event: JobFailedDto) => void): Promise<UnlistenFn> {
  return listen<JobFailedDto>(EVENT_JOB_FAILED, (evt) => handler(evt.payload));
}

export function onAiDisabled(handler: (event: AiDisabledDto) => void): Promise<UnlistenFn> {
  return listen<AiDisabledDto>(EVENT_AI_DISABLED, (evt) => handler(evt.payload));
}

export async function validateRootDirectory(path: string): Promise<RootInfo> {
  return invoke<RootInfo>("select_and_validate_root", { path });
}

export async function startScan(
  rootPath: string,
  options?: ScanOptions,
): Promise<StartScanResultDto> {
  return invoke<StartScanResultDto>("start_scan", { rootPath, options });
}

export async function getScanSession(sessionId: string): Promise<ScanSession | null> {
  return invoke<ScanSession | null>("get_scan_session", { sessionId });
}

export async function listScanSessions(
  rootPath?: string,
  limit = 20,
): Promise<ScanSession[]> {
  return invoke<ScanSession[]>("list_scan_sessions", { rootPath, limit });
}

export async function getScanItems(
  sessionId: string,
  page: number,
  pageSize: number,
  filter?: ScanItemFilter,
): Promise<PagedResult<ScannedItem>> {
  return invoke<PagedResult<ScannedItem>>("get_scan_items", {
    sessionId,
    page,
    pageSize,
    filter,
  });
}

export async function startAnalysis(
  sessionId: string,
  aiConsentAcknowledged = false,
): Promise<StartScanResultDto> {
  return invoke<StartScanResultDto>("start_analysis", {
    sessionId,
    aiConsentAcknowledged,
  });
}

export async function getAiStatus(): Promise<AiProviderStatus> {
  return invoke<AiProviderStatus>("get_ai_status");
}

export async function getAnalysisResults(sessionId: string): Promise<AnalysisRowDto[]> {
  return invoke<AnalysisRowDto[]>("get_analysis_results", { sessionId });
}

export async function getPlanPreview(planId: string): Promise<OrganizationPlan | null> {
  return invoke<OrganizationPlan | null>("get_plan_preview", { planId });
}

export async function updatePlanOverrides(
  planId: string,
  overrides: UserOverride[],
  removeEmptyDirs?: boolean,
  topicLabelOverrides?: Record<string, string>,
): Promise<OrganizationPlan> {
  return invoke<OrganizationPlan>("update_plan_overrides", {
    planId,
    overrides,
    removeEmptyDirs,
    topicLabelOverrides,
  });
}

export async function executeApprovedPlan(
  planId: string,
  planHash: string,
  userConfirmed: boolean,
): Promise<StartScanResultDto> {
  return invoke<StartScanResultDto>("execute_plan", {
    planId,
    planHash,
    userConfirmed,
  });
}

export async function listTransactions(
  rootPath?: string,
  limit = 50,
): Promise<TransactionRecord[]> {
  return invoke<TransactionRecord[]>("list_transactions", { rootPath, limit });
}

export async function getTransactionDetail(
  txId: string,
): Promise<TransactionItemRecord[]> {
  return invoke<TransactionItemRecord[]>("get_transaction_detail", { txId });
}

export async function checkUndoEligibility(txId: string): Promise<UndoPreflight> {
  return invoke<UndoPreflight>("check_undo_eligibility_cmd", { txId });
}

export async function executeUndo(
  txId: string,
  conflictPolicy: UndoConflictPolicy,
): Promise<StartScanResultDto> {
  return invoke<StartScanResultDto>("execute_undo", { txId, conflictPolicy });
}

export async function checkPendingRecovery(): Promise<PendingRecovery[]> {
  return invoke<PendingRecovery[]>("check_pending_recovery");
}

export async function resolveRecovery(
  journalPath: string,
  action: "cleanup_temps" | "dismiss",
): Promise<number> {
  return invoke<number>("resolve_recovery", { journalPath, action });
}
