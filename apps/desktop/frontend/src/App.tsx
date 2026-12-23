import { useCallback, useEffect, useState } from "react";
import { Dashboard } from "./components/Dashboard";
import { HistoryView } from "./components/HistoryView";
import { FileScanView } from "./components/FileScanView";
import { Icon } from "./components/Icon";
import { ModuleView } from "./components/ModuleView";
import { OperationCenter } from "./components/OperationCenter";
import { OrganizerView } from "./components/OrganizerView";
import { SettingsView } from "./components/SettingsView";
import { primarySections, sections, type SectionId } from "./content";
import { describeDesktopError, loadWorkspaceOverview, type WorkspaceOverview } from "./lib/desktop";

type ConnectionMode = "loading" | "desktop" | "preview" | "error";

const initialOverview: WorkspaceOverview = {
  productName: "FilePilot",
  version: "0.1.0",
  schemaVersion: null,
  logPath: "",
  autoOrganizeEnabled: false,
  counts: { monitoredDirectories: 0, todayOrganizedItems: 0, activeTasks: 0, completedTasks: 0, recoverableOperations: 0 },
};

const connectionLabels: Record<ConnectionMode, string> = {
  loading: "正在连接本地服务",
  desktop: "本地数据库已连接",
  preview: "浏览器界面预览",
  error: "桌面后端未连接",
};

export default function App() {
  const [activeSection, setActiveSection] = useState<SectionId>("overview");
  const [connectionMode, setConnectionMode] = useState<ConnectionMode>("loading");
  const [overview, setOverview] = useState(initialOverview);
  const [errorMessage, setErrorMessage] = useState("");
  const [errorLogPath, setErrorLogPath] = useState("");

  const refreshOverview = useCallback(async () => {
    try {
      const status = await loadWorkspaceOverview();
      setOverview(status.overview);
      setConnectionMode(status.mode);
      setErrorMessage("");
      setErrorLogPath("");
    } catch (error: unknown) {
      setConnectionMode("error");
      const details = describeDesktopError(error);
      setErrorMessage(details.message);
      setErrorLogPath(details.logPath);
    }
  }, []);

  useEffect(() => { void refreshOverview(); }, [refreshOverview]);

  useEffect(() => {
    if (connectionMode !== "desktop") return;
    const timer = window.setInterval(() => { void refreshOverview(); }, 2000);
    return () => window.clearInterval(timer);
  }, [connectionMode, refreshOverview]);

  const currentSection = sections[activeSection];
  const connectionLabel = activeSection === "overview" && connectionMode === "desktop"
    ? overview.autoOrganizeEnabled
      ? `运行正常 · 正在监控 ${overview.counts.monitoredDirectories} 个目录`
      : overview.counts.monitoredDirectories > 0 ? "运行正常 · 自动整理未开启" : "运行正常 · 等待添加监控目录"
    : connectionLabels[connectionMode];

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand"><span className="brand-mark"><Icon name="plane" size={23} /></span><span className="brand-name">FilePilot<small>智能文件管理助手</small></span></div>
        <nav className="navigation" aria-label="主导航">
          <span className="nav-caption">工作区</span>
          {primarySections.map((sectionId) => {
            const section = sections[sectionId];
            return (
              <button key={sectionId} className={`nav-item ${activeSection === sectionId ? "active" : ""}`} onClick={() => setActiveSection(sectionId)} aria-current={activeSection === sectionId ? "page" : undefined} title={section.label}>
                <Icon name={section.icon} /><span>{section.label}</span>
                {sectionId === "tasks" && <span className="nav-count">{overview.counts.activeTasks}</span>}
              </button>
            );
          })}
        </nav>
        <div className="sidebar-bottom">
          <button className={`nav-item ${activeSection === "settings" ? "active" : ""}`} onClick={() => setActiveSection("settings")} title="设置"><Icon name="settings" /><span>设置</span></button>
          <div className="sidebar-status"><span className={`status-dot ${connectionMode}`} /><div><strong>本地优先</strong><small>无需登录 · 无需激活</small></div></div>
        </div>
      </aside>

      <main className={`main-content ${activeSection === "overview" ? "overview-main" : ""} ${activeSection === "duplicates" ? "scan-main" : ""}`}>
        <header className="topbar">
          <div><span className="topbar-eyebrow">{currentSection.eyebrow}</span><h2>{currentSection.title}</h2></div>
          <div className={`connection-pill ${connectionMode}`}><span className="status-dot" />{connectionLabel}</div>
        </header>
        {errorMessage && <div className="error-banner" role="alert"><strong>本地服务发生错误</strong><span>{errorMessage}</span>{errorLogPath && <code>日志文件：{errorLogPath}</code>}</div>}
        {activeSection === "overview" && <Dashboard overview={overview} schemaReady={connectionMode === "desktop"} onNavigate={setActiveSection} />}
        {activeSection === "organize" && <OrganizerView desktopReady={connectionMode === "desktop"} onChanged={() => { void refreshOverview(); }} />}
        {activeSection === "tasks" && <OperationCenter desktopReady={connectionMode === "desktop"} />}
        {activeSection === "history" && <HistoryView desktopReady={connectionMode === "desktop"} onChanged={() => { void refreshOverview(); }} />}
        {activeSection === "duplicates" && <FileScanView desktopReady={connectionMode === "desktop"} onChanged={() => { void refreshOverview(); }} />}
        {activeSection === "settings" && <SettingsView desktopReady={connectionMode === "desktop"} logPath={overview.logPath} />}
        {!["overview", "organize", "tasks", "history", "duplicates", "settings"].includes(activeSection) && <ModuleView sectionId={activeSection} logPath={overview.logPath} />}
        <footer className={`app-footer ${activeSection === "overview" ? "overview-footer" : ""}`}>
          {activeSection === "overview" ? <>
            <span><span className={`status-dot ${connectionMode}`} />后台服务{connectionMode === "desktop" ? "正常" : "未连接"}</span>
            <span>{connectionMode === "desktop" ? `本地数据已保存 · ${overview.autoOrganizeEnabled ? "实时监控每 2 秒检查" : "自动整理已关闭"}` : "连接桌面端后显示真实运行状态"}</span>
          </> : <><span>FilePilot · 开源本地文件助手</span><span>安全操作 · 可追踪 · 可恢复</span></>}
        </footer>
      </main>
    </div>
  );
}
