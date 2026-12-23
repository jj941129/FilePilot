import { invoke } from "@tauri-apps/api/core";

export interface WorkspaceOverview {
  productName: string;
  version: string;
  schemaVersion: number | null;
  logPath: string;
  autoOrganizeEnabled: boolean;
  counts: WorkspaceCounts;
}

export interface WorkspaceCounts {
  monitoredDirectories: number;
  todayOrganizedItems: number;
  activeTasks: number;
  completedTasks: number;
  recoverableOperations: number;
}

export interface DesktopStatus {
  mode: "desktop" | "preview";
  overview: WorkspaceOverview;
}

const browserOverview: WorkspaceOverview = {
  productName: "FilePilot",
  version: "0.1.0",
  schemaVersion: null,
  logPath: "",
  autoOrganizeEnabled: false,
  counts: { monitoredDirectories: 0, todayOrganizedItems: 0, activeTasks: 0, completedTasks: 0, recoverableOperations: 0 },
};

export async function loadWorkspaceOverview(): Promise<DesktopStatus> {
  if (!("__TAURI_INTERNALS__" in window)) {
    return { mode: "preview", overview: browserOverview };
  }
  const overview = await invoke<WorkspaceOverview>("workspace_overview");
  return { mode: "desktop", overview };
}

export const preferencesApi = {
  autoLaunchEnabled: () => invoke<boolean>("auto_launch_enabled"),
  setAutoLaunch: (enabled: boolean) => invoke<boolean>("set_auto_launch", { enabled }),
};

export function describeDesktopError(error: unknown): { message: string; logPath: string } {
  if (typeof error === "string") return { message: error, logPath: "" };
  if (error instanceof Error) return { message: error.message, logPath: "" };
  if (typeof error !== "object" || error === null) {
    return { message: "发生未知错误，请查看日志或重新启动应用。", logPath: "" };
  }
  const payload = error as Record<string, unknown>;
  const summary = typeof payload.message === "string" ? payload.message : "本地操作失败。";
  const code = typeof payload.code === "string" ? `错误代码：${payload.code}` : "";
  const detail = typeof payload.detail === "string" ? `技术详情：${payload.detail}` : "";
  return {
    message: [summary, code, detail].filter(Boolean).join("\n"),
    logPath: typeof payload.logPath === "string" ? payload.logPath : "",
  };
}
