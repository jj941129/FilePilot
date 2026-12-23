import { invoke } from "@tauri-apps/api/core";

export interface DriveRecord {
  rootPath: string;
  label: string;
  kind: string;
  totalBytes: number;
  freeBytes: number;
}

export interface DuplicateFileGroup {
  id: string;
  sha256: string;
  sizeBytes: number;
  paths: string[];
  reclaimableBytes: number;
}

export interface LargeFileRecord {
  path: string;
  sizeBytes: number;
}

export interface FileScanResponse {
  taskId: string;
  driveRoots: string[];
  status: "running" | "cancelling" | "completed" | "cancelled" | "failed";
  phase: "scanning" | "duplicates" | "finished";
  currentPath: string;
  progress: number;
  scannedFiles: number;
  scannedBytes: number;
  skippedFiles: number;
  skippedDirectories: number;
  duplicateCandidates: number;
  processedCandidateGroups: number;
  hashedFiles: number;
  duplicatesTruncated: boolean;
  duplicateGroups: DuplicateFileGroup[];
  largeFiles: LargeFileRecord[];
  warningCount: number;
  warnings: string[];
  errorMessage: string | null;
}

export interface ScanRequest {
  driveRoots: string[];
  findDuplicates: boolean;
  findLargeFiles: boolean;
  duplicateMinSizeMb: number;
  largeFileMinSizeMb: number;
}

export interface FileCleanupFailure {
  path: string;
  error: string;
}

export interface FileCleanupResponse {
  cleanupTaskId: string;
  status: string;
  deletedPaths: string[];
  deletedBytes: number;
  failures: FileCleanupFailure[];
}

export const fileScanApi = {
  drives: () => invoke<DriveRecord[]>("list_scan_drives"),
  start: (request: ScanRequest) => invoke<FileScanResponse>("start_file_scan", { request }),
  current: () => invoke<FileScanResponse | null>("current_file_scan"),
  cancel: (taskId: string) => invoke<FileScanResponse>("cancel_file_scan", { taskId }),
  reveal: (taskId: string, path: string) => invoke<void>("reveal_scanned_file", { taskId, path }),
  delete: (taskId: string, paths: string[]) => invoke<FileCleanupResponse>("delete_scanned_files", {
    request: { taskId, paths },
  }),
};

export const FILE_SCAN_EVENT = "file-scan-progress";
