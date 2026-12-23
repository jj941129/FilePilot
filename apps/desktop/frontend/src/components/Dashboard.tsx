import { useEffect, useState } from "react";
import type { SectionId } from "../content";
import { describeDesktopError, type WorkspaceOverview } from "../lib/desktop";
import { fileScanApi } from "../lib/fileScan";
import { formatTime, organizerApi, type HistoryRecord, type TaskRecord } from "../lib/organizer";
import { Icon } from "./Icon";

interface DashboardProps {
  overview: WorkspaceOverview;
  schemaReady: boolean;
  onNavigate: (section: SectionId) => void;
}

const statusLabels: Record<string, string> = {
  pending: "等待中",
  running: "处理中",
  completed: "已完成",
  partially_completed: "部分完成",
  failed: "失败",
  skipped: "已跳过",
  cancelled: "已取消",
  undone: "已撤销",
};

function pathFileName(path: string | null): string {
  if (!path) return "未知文件";
  return path.split(/[\\/]/).pop() || path;
}

export function Dashboard({ overview, schemaReady, onNavigate }: DashboardProps) {
  const [tasks, setTasks] = useState<TaskRecord[]>([]);
  const [history, setHistory] = useState<HistoryRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [stoppingTaskId, setStoppingTaskId] = useState<string | null>(null);
  const [recordsError, setRecordsError] = useState<{ message: string; logPath: string } | null>(null);

  useEffect(() => {
    if (!schemaReady) return;
    let active = true;
    async function loadRecords(showLoading = false) {
      if (showLoading) setLoading(true);
      try {
        const [taskRecords, historyRecords] = await Promise.all([organizerApi.tasks(), organizerApi.history()]);
        if (!active) return;
        setTasks(taskRecords);
        setHistory(historyRecords);
        setRecordsError(null);
      } catch (reason) {
        if (active) setRecordsError(describeDesktopError(reason));
      } finally {
        if (active) setLoading(false);
      }
    }
    void loadRecords(true);
    const timer = window.setInterval(() => { void loadRecords(); }, 1500);
    return () => { active = false; window.clearInterval(timer); };
  }, [schemaReady]);

  async function stopScan(taskId: string) {
    setStoppingTaskId(taskId);
    setRecordsError(null);
    try {
      await fileScanApi.cancel(taskId);
      setTasks(await organizerApi.tasks());
    } catch (reason) {
      setStoppingTaskId(null);
      setRecordsError(describeDesktopError(reason));
    }
  }

  const activeTasks = tasks.filter((task) => ["pending", "running", "cancelling", "undo_pending"].includes(task.status));
  const visibleTasks = (activeTasks.length > 0 ? activeTasks : tasks).slice(0, 3);

  return (
    <div className="dashboard">
      <div className="overview-hero-grid">
        <section className={`welcome-panel ${overview.autoOrganizeEnabled ? "monitoring-active" : ""}`}>
        <div className="welcome-copy">
          <span className="eyebrow">AUTOMATIC ORGANIZATION</span>
          <h1>{overview.autoOrganizeEnabled ? "实时监控已开启" : "让文件管理更简单"}</h1>
          <p>{overview.autoOrganizeEnabled
            ? `正在监控 ${overview.counts.monitoredDirectories} 个目录，发现稳定的新项目后自动整理。`
            : overview.counts.monitoredDirectories > 0
              ? "监控目录已准备好，开启自动整理后即可持续处理新项目。"
              : "添加监控目录并设置输出位置，整理过程保留完整记录。"}</p>
          <div className="welcome-monitoring-meta"><span><Icon name="shield" size={16} />本地运行 · 安全留痕</span><span>{overview.autoOrganizeEnabled ? "项目稳定后自动整理" : "不覆盖 · 不永久删除"}</span></div>
        </div>
        <div className="welcome-visual" aria-hidden="true"><span className="orbit orbit-one" /><span className="orbit orbit-two" /><Icon name="plane" size={62} /></div>
        <div className="safety-note"><Icon name="shield" size={24} /><div><strong>默认安全，而非默认快捷</strong><span>不覆盖 · 不永久删除 · 全程留痕</span></div></div>
        </section>

        <section className="stats-grid" aria-label="工作区统计">
        <div className="stat-card"><span className="stat-card-heading">监控目录<Icon name="folder" size={17} /></span><strong>{overview.counts.monitoredDirectories}</strong><small>{overview.autoOrganizeEnabled ? "实时监控中" : overview.counts.monitoredDirectories ? "自动整理未开启" : "等待添加目录"}</small></div>
        <div className="stat-card"><span className="stat-card-heading">今日已整理<Icon name="overview" size={17} /></span><strong>{overview.counts.todayOrganizedItems.toLocaleString("zh-CN")}</strong><small>{overview.counts.todayOrganizedItems ? "今日成功处理项目" : "今天还没有整理记录"}</small></div>
        <div className="stat-card"><span className="stat-card-heading">正在处理<Icon name="task" size={17} /></span><strong>{overview.counts.activeTasks}</strong><small>{overview.counts.activeTasks ? "任务正在本地执行" : "当前没有运行任务"}</small></div>
        <div className="stat-card"><span className="stat-card-heading">可恢复操作<Icon name="history" size={17} /></span><strong>{overview.counts.recoverableOperations}</strong><small>{overview.counts.recoverableOperations ? "可在历史记录中撤销" : "暂无可撤销操作"}</small></div>
        </section>
      </div>

      {recordsError && <div className="error-banner" role="alert"><strong>首页记录加载失败</strong><span>{recordsError.message}</span>{recordsError.logPath && <code>日志文件：{recordsError.logPath}</code>}</div>}
      <div className="home-records-grid">
        <section className="home-record-panel">
          <div className="section-heading">
            <div className="home-section-title"><span className="home-heading-icon"><Icon name="task" size={19} /></span><h2>{activeTasks.length > 0 ? "正在执行的任务" : "最近任务"}</h2>{activeTasks.length > 0 && <span className="active-task-count">{overview.counts.activeTasks}</span>}</div>
            <button className="text-button" onClick={() => onNavigate("tasks")}>查看全部 <Icon name="arrow" size={15} /></button>
          </div>
          <div className="home-record-list">
            {visibleTasks.map((task) => {
              const displayStatus = stoppingTaskId === task.id && task.status === "running" ? "cancelling" : task.status;
              return (
                <article className="home-task-row" key={task.id}>
                  <span className="home-record-icon task"><Icon name={task.kind === "file_scan" ? "duplicate" : task.kind === "restore" ? "history" : task.kind === "file_cleanup" ? "shield" : "folder"} size={20} /></span>
                  <div className="home-record-copy">
                    <div className="home-record-line"><strong>{task.kind === "restore" ? "恢复文件" : task.kind === "file_scan" ? "文件扫描" : task.kind === "file_cleanup" ? "文件清理" : "文件整理"}</strong><span className={`record-status ${displayStatus}`}>{statusLabels[displayStatus] ?? displayStatus}</span></div>
                    <small>{task.completedItems} / {task.totalItems} 项 · {formatTime(task.createdAt)}</small>
                    <div className="home-task-progress"><div className="task-progress"><span style={{ width: `${task.progress}%` }} /></div><span>{Math.round(task.progress)}%</span></div>
                  </div>
                  {task.kind === "file_scan" && ["running", "cancelling"].includes(task.status) && <button className="text-button home-task-stop" disabled={stoppingTaskId === task.id || task.status === "cancelling"} onClick={() => void stopScan(task.id)}>{displayStatus === "cancelling" ? "正在停止" : "停止"}</button>}
                </article>
              );
            })}
            {!loading && tasks.length === 0 && <div className="home-records-empty"><Icon name="task" size={24} /><strong>{schemaReady ? "暂无任务" : "等待连接桌面端"}</strong><span>执行整理后，这里会显示最近任务。</span></div>}
            {loading && <div className="home-records-empty"><span>正在读取任务记录…</span></div>}
          </div>
        </section>

        <section className="home-record-panel">
          <div className="section-heading">
            <div className="home-section-title"><span className="home-heading-icon history"><Icon name="history" size={19} /></span><h2>最近操作</h2></div>
            <button className="text-button" onClick={() => onNavigate("history")}>查看全部 <Icon name="arrow" size={15} /></button>
          </div>
          <div className="home-record-list">
            {history.slice(0, 3).map((record) => (
              <article className="home-history-row" key={record.id}>
                <span className={`home-record-icon ${record.operationKind === "restore" ? "restore" : "move"}`}><Icon name={record.operationKind === "restore" ? "history" : "folder"} size={18} /></span>
                <div className="home-record-copy">
                  <div className="home-record-line"><strong>{record.operationKind === "restore" ? "恢复文件" : record.operationKind === "recycle" ? "移入回收站" : "移动文件"} · {pathFileName(record.operationKind === "recycle" ? record.sourcePath : record.targetPath ?? record.sourcePath)}</strong><span className={`record-status ${record.status}`}>{statusLabels[record.status] ?? record.status}</span></div>
                  <small title={record.targetPath ?? record.sourcePath ?? ""}>{formatTime(record.startedAt)} · {pathFileName(record.sourcePath)}</small>
                </div>
              </article>
            ))}
            {!loading && history.length === 0 && <div className="home-records-empty"><Icon name="history" size={24} /><strong>{schemaReady ? "暂无操作" : "等待连接桌面端"}</strong><span>每次移动、失败和恢复都会在这里留痕。</span></div>}
            {loading && <div className="home-records-empty"><span>正在读取操作记录…</span></div>}
          </div>
        </section>
      </div>
    </div>
  );
}
