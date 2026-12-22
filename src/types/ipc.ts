export type MoveUnitMode = "smart_unit" | "preserve_folders" | "flatten_all";
export type RerunMode = "incremental" | "full_reorganize";
export type MediumDefaultAction = "topic_with_warning" | "keep_in_resources";
export type IntegrityMode = "balanced" | "paranoid";
export type LanguageMode = "ko-KR" | "en-US";
export type ThemeMode = "dark" | "light" | "system";

export interface ClassificationThresholds {
  high: number;
  medium: number;
}

export interface AppSettings {
  classificationThresholds: ClassificationThresholds;
  mediumDefaultAction: MediumDefaultAction;
  moveUnitMode: MoveUnitMode;
  rerunMode: RerunMode;
  reclassifyResourcesOnRerun: boolean;
  removeEmptyDirs: boolean;
  integrityMode: IntegrityMode;
  excludePatterns: string[];
  includeHidden: boolean;
  uiLanguage: LanguageMode;
  uiTheme: ThemeMode;
  aiEnabled: boolean;
  rulesMdPath: string | null;
  maxTopLevelTopics: number | null;
}

export interface IpcError {
  code: string;
  message: string;
  recoverable: boolean;
}

export interface PingResultDto {
  reply: string;
  coreVersion: string;
}

export interface AppInfoDto {
  appName: string;
  appVersion: string;
  coreVersion: string;
  schemaVersion: number;
  dbPath: string;
  logDir: string;
  offlineMode: boolean;
}

export type JobPhase =
  | "system_check"
  | "scanning"
  | "extracting"
  | "classifying"
  | "planning"
  | "organizing"
  | "undoing"
  | "recovering";

export interface ProgressEvent {
  jobId: string;
  phase: JobPhase;
  current: number;
  total: number;
  percent: number;
  message: string;
  currentItem: string | null;
}

export interface JobCompletedDto {
  jobId: string;
  summaryId: string | null;
  cancelled: boolean;
  message: string;
}

export interface JobFailedDto {
  jobId: string;
  errorCode: string;
  message: string;
  recoverable: boolean;
}

export interface StartScanResultDto {
  jobId: string;
}

export type EntryType = "FILE" | "DIR" | "SYMLINK" | "JUNCTION" | "OTHER";
export type MoveUnitRole =
  | "MOVE_TARGET"
  | "CONTAINER_FLATTENED"
  | "ATOMIC_FOLDER"
  | "SKIPPED_LINK"
  | "PROTECTED";
export type ScanStatus =
  | "OK"
  | "PERMISSION_DENIED"
  | "CORRUPT"
  | "LINK_SKIPPED"
  | "EXCLUDED"
  | "MANAGED_EXISTING";
export type ScanSessionStatus = "SCANNING" | "COMPLETED" | "CANCELLED" | "FAILED";

export interface FileAttributes {
  hidden: boolean;
  system: boolean;
  readOnly: boolean;
  reparsePoint: boolean;
  reparseTag: number | null;
}

export interface RootInfo {
  canonicalPath: string;
  displayName: string;
  volumeId: string | null;
  freeBytes: number | null;
  existingManagedFolders: string[];
  hasResourcesFolder: boolean;
  rootHasProjectMarker: boolean;
  rootProjectMarkers: string[];
}

export interface ScanOptions {
  moveUnitMode: MoveUnitMode;
  rerunMode: RerunMode;
  reclassifyResourcesOnRerun: boolean;
  includeHidden: boolean;
  excludePatterns: string[];
}

export interface ScanSession {
  id: string;
  rootPath: string;
  volumeId: string | null;
  moveUnitMode: MoveUnitMode;
  rerunMode: RerunMode;
  status: ScanSessionStatus;
  totalFiles: number;
  totalDirs: number;
  totalBytes: number;
  warningCount: number;
  errorCount: number;
  startedAt: string;
  completedAt: string | null;
}

export interface ScannedItem {
  id: string;
  sessionId: string;
  parentItemId: string | null;
  relativePath: string;
  absolutePath: string;
  name: string;
  extension: string | null;
  entryType: EntryType;
  moveUnitRole: MoveUnitRole;
  sizeBytes: number;
  depth: number;
  createdAt: string | null;
  modifiedAt: string | null;
  attributes: FileAttributes;
  fileId: string | null;
  scanStatus: ScanStatus;
  extractionStatus: string;
  note: string | null;
}

export interface ScanItemFilter {
  search?: string;
  entryType?: EntryType;
  moveUnitRole?: MoveUnitRole;
  scanStatus?: ScanStatus;
  parentItemId?: string;
  maxDepth?: number;
}

export interface PagedResult<T> {
  items: T[];
  total: number;
  page: number;
  pageSize: number;
}

export type ConfidenceTier = "HIGH" | "MEDIUM" | "LOW" | "UNCLASSIFIED";
export type PlanOpType = "CREATE_DIR" | "MOVE_FILE" | "MOVE_DIR" | "REMOVE_EMPTY_DIR";
export type PlanStatus = "DRAFT" | "PREVIEWED" | "APPROVED" | "EXECUTED" | "SUPERSEDED";
export type CollisionStrategy = "NONE" | "AUTO_RENAME";

export interface KeywordMatch {
  term: string;
  field: string;
  contribution: number;
}

export interface ClassificationEvidence {
  source: string;
  matchedKeywords: KeywordMatch[];
  similarItems: string[];
  extractionStatus: string;
  decisionReason: string;
  suggestedFilename?: string | null;
}

export interface AnalysisRowDto {
  fileMetaId: string;
  relativePath: string;
  name: string;
  moveUnitRole: string;
  extractionStatus: string;
  topicKey: string | null;
  topicLabel: string | null;
  confidenceScore: number;
  confidenceTier: ConfidenceTier;
  classifierSource: string;
  evidence: ClassificationEvidence;
}

export interface PlanItem {
  id: string;
  planId: string;
  fileMetaId: string | null;
  seqOrder: number;
  opType: PlanOpType;
  sourceRelPath: string;
  targetRelPath: string;
  topicFolder: string | null;
  confidenceTier: ConfidenceTier | null;
  userOverride: boolean;
  enabled: boolean;
  collisionStrategy: CollisionStrategy;
  warningCode: string | null;
  warningMessage: string | null;
}

export interface TopicGroupSummary {
  topicKey: string;
  folderName: string;
  itemCount: number;
  mediumWarningCount: number;
  isResources: boolean;
  isExistingManaged: boolean;
}

export interface UserOverride {
  fileMetaId: string;
  enabled?: boolean;
  targetTopicKey?: string;
}

export interface OrganizationPlan {
  id: string;
  sessionId: string;
  rootPath: string;
  planHash: string;
  status: PlanStatus;
  topicCount: number;
  moveCount: number;
  resourcesCount: number;
  emptyDirRmCount: number;
  warningCount: number;
  groups: TopicGroupSummary[];
  items: PlanItem[];
  createdAt: string;
  approvedAt: string | null;
}

export type TransactionType = "ORGANIZE" | "UNDO" | "ROLLBACK";
export type TransactionStatus =
  | "PREPARING"
  | "EXECUTING"
  | "COMPLETED"
  | "PARTIAL_FAILED"
  | "CANCELLED"
  | "ROLLED_BACK"
  | "UNDONE"
  | "NEEDS_RECOVERY";

export interface TransactionRecord {
  id: string;
  planId: string | null;
  rootPath: string;
  txType: TransactionType;
  parentTxId: string | null;
  journalPath: string;
  status: TransactionStatus;
  integrityMode: IntegrityMode;
  totalItems: number;
  succeededItems: number;
  failedItems: number;
  skippedItems: number;
  rollbackEligible: boolean;
  startedAt: string;
  completedAt: string | null;
  errorSummary: string | null;
}

export interface TransactionItemRecord {
  id: string;
  transactionId: string;
  seqOrder: number;
  opType: string;
  transferMethod: string | null;
  sourcePath: string;
  plannedTargetPath: string;
  actualTargetPath: string | null;
  sizeBytes: number;
  hashBefore: string | null;
  hashAfter: string | null;
  status: string;
  errorCode: string | null;
  errorMessage: string | null;
  updatedAt: string;
}

export type UndoConflictKind =
  | "LIFO_VIOLATION"
  | "MISSING_TARGET"
  | "SOURCE_OCCUPIED"
  | "MODIFIED_AFTER_MOVE";

export type UndoConflictPolicy = "abort" | "skip_conflicts" | "rename_on_conflict";

export interface UndoConflict {
  seqOrder: number;
  kind: UndoConflictKind;
  path: string;
  message: string;
}

export interface UndoPreflight {
  transactionId: string;
  eligible: boolean;
  lifoBlocked: boolean;
  restorableCount: number;
  conflicts: UndoConflict[];
}

export interface RecoveryItemDiagnosis {
  seq: number;
  itemId: string;
  opType: string;
  sourcePath: string;
  targetPath: string;
  tempPath: string | null;
  state: string;
  detail: string;
}

export interface PendingRecovery {
  txId: string;
  rootPath: string;
  journalPath: string;
  truncatedTail: boolean;
  hasManualConflict: boolean;
  items: RecoveryItemDiagnosis[];
}

export interface AiProviderStatus {
  provider: string;
  model: string;
  keyConfigured: boolean;
  isPlaceholder: boolean;
  envFileFound: boolean;
}

export interface AiDisabledDto {
  reason: string;
}
