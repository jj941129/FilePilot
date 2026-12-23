import { invoke } from "@tauri-apps/api/core";

export interface DirectoryRecord {
  id: string;
  rootPath: string;
  includeSubdirectories: boolean;
  enabled: boolean;
  createdAt: string;
}

export interface PreviewItem {
  id: string;
  ruleName: string;
  sourcePath: string;
  targetPath: string;
  sizeBytes: number;
  isDirectory: boolean;
  fileCount: number;
  destinationStatus: "available" | "name_conflict" | "already_in_place";
}

export interface OrganizationProgress {
  taskId: string;
  automatic: boolean;
  status: string;
  totalItems: number;
  processedItems: number;
  totalBytes: number;
  processedBytes: number;
  currentFile: string;
  completed: number;
  partiallyCompleted: number;
  failed: number;
  skipped: number;
  errors: string[];
}

export interface PreviewResponse {
  previewId: string;
  rootPaths: string[];
  outputRoot: string;
  items: PreviewItem[];
  ignoredFiles: number;
}

export interface OrganizationSettings {
  outputRoot: string;
  autoOrganize: boolean;
}

export interface ExecuteResponse {
  taskId: string;
  completed: number;
  partiallyCompleted: number;
  failed: number;
  skipped: number;
  errors: string[];
}

export interface TaskRecord {
  id: string;
  kind: string;
  status: string;
  progress: number;
  errorMessage: string | null;
  createdAt: string;
  finishedAt: string | null;
  totalItems: number;
  completedItems: number;
  failedItems: number;
}

export interface HistoryRecord {
  id: string;
  taskItemId: string | null;
  operationKind: string;
  sourcePath: string | null;
  targetPath: string | null;
  status: string;
  errorMessage: string | null;
  startedAt: string;
  finishedAt: string | null;
  undoneAt: string | null;
}

export const organizerApi = {
  preview: (rootPaths: string[], outputRoot: string) => invoke<PreviewResponse>("preview_organization", {
    request: { rootPaths, outputRoot },
  }),
  addDirectory: (rootPath: string, includeSubdirectories: boolean) => invoke<DirectoryRecord>("add_authorized_directory", {
    request: { rootPath, includeSubdirectories },
  }),
  pickDirectories: (allowMultiple: boolean) => invoke<string[]>("pick_organization_directories", { allowMultiple }),
  settings: () => invoke<OrganizationSettings>("organization_settings"),
  setAutoOrganize: (enabled: boolean, outputRoot: string) => invoke<OrganizationSettings>("set_auto_organize", {
    request: { enabled, outputRoot },
  }),
  execute: (previewId: string, itemIds: string[], conflictPolicy: string) => invoke<ExecuteResponse>("execute_organization", {
    request: { previewId, itemIds, conflictPolicy },
  }),
  currentProgress: () => invoke<OrganizationProgress | null>("current_organization_progress"),
  undo: (historyId: string) => invoke<void>("undo_operation", { request: { historyId } }),
  tasks: () => invoke<TaskRecord[]>("list_operation_tasks"),
  history: () => invoke<HistoryRecord[]>("list_operation_history"),
  directories: () => invoke<DirectoryRecord[]>("list_authorized_directories"),
  removeDirectory: (id: string) => invoke<void>("remove_authorized_directory", { id }),
};

export const ORGANIZATION_EVENT = "organization-progress";

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

export function formatTime(value: string | null): string {
  if (!value) return "—";
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString("zh-CN", { hour12: false });
}
