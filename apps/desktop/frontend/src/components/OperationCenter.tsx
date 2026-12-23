import { useEffect, useState } from "react";
import { describeDesktopError } from "../lib/desktop";
import { fileScanApi } from "../lib/fileScan";
import { formatTime, organizerApi, type TaskRecord } from "../lib/organizer";

const statusLabels: Record<string, string> = {
  pending: "等待中", running: "处理中", cancelling: "正在停止", completed: "已完成", partially_completed: "部分完成",
  failed: "失败", skipped: "已跳过", cancelled: "已取消", undone: "已撤销",
};

type Filter = "all" | "active" | "attention" | "completed";

export function OperationCenter({ desktopReady }: { desktopReady: boolean }) {
  const [tasks, setTasks] = useState<TaskRecord[]>([]);
  const [filter, setFilter] = useState<Filter>("all");
  const [loading, setLoading] = useState(false);
  const [stoppingTaskId, setStoppingTaskId] = useState<string | null>(null);
  const [error, setError] = useState<{ message: string; logPath: string } | null>(null);

  async function loadTasks(showLoading = true) {
    if (!desktopReady) return;
    if (showLoading) setLoading(true);
    try {
      setTasks(await organizerApi.tasks());
      setError(null);
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      if (showLoading) setLoading(false);
    }
  }

  useEffect(() => {
    if (!desktopReady) return;
    void loadTasks();
    const timer = window.setInterval(() => { void loadTasks(false); }, 1500);
    return () => window.clearInterval(timer);
  }, [desktopReady]);

  async function stopScan(taskId: string) {
    setStoppingTaskId(taskId);
    setError(null);
    try {
      await fileScanApi.cancel(taskId);
      await loadTasks(false);
    } catch (reason) {
      setStoppingTaskId(null);
      setError(describeDesktopError(reason));
    }
  }

  const filtered = tasks.filter((task) => {
    if (filter === "active") return ["pending", "running"].includes(task.status);
    if (filter === "attention") return ["failed", "partially_completed"].includes(task.status);
    if (filter === "completed") return ["completed", "undone"].includes(task.status);
    return true;
  });
  const attentionCount = tasks.filter((task) => ["failed", "partially_completed"].includes(task.status)).length;
  const activeCount = tasks.filter((task) => ["pending", "running"].includes(task.status)).length;
  const completedCount = tasks.filter((task) => ["completed", "undone"].includes(task.status)).length;

  return (
    <section className="records-page">
      <div className="records-summary">
        <div><span>正在处理</span><strong>{activeCount}</strong></div>
        <div><span>需要处理</span><strong>{attentionCount}</strong></div>
        <div><span>最近完成</span><strong>{completedCount}</strong></div>
        <button className="button secondary-light" onClick={() => void loadTasks()} disabled={loading}>{loading ? "正在刷新" : "刷新记录"}</button>
      </div>
      {error && <div className="error-banner" role="alert"><strong>无法读取任务记录</strong><span>{error.message}</span>{error.logPath && <code>日志文件：{error.logPath}</code>}</div>}
      <div className="records-panel">
        <div className="record-tabs">
          {(["all", "active", "attention", "completed"] as Filter[]).map((value) => (
            <button key={value} className={filter === value ? "active" : ""} onClick={() => setFilter(value)}>
              {{ all: "全部任务", active: "正在处理", attention: "需要处理", completed: "最近完成" }[value]}
            </button>
          ))}
        </div>
        {filtered.length === 0 ? (
          <div className="records-empty"><strong>{desktopReady ? "暂无任务记录" : "需要连接桌面端"}</strong><p>执行文件整理后，任务状态和失败原因会显示在这里。</p></div>
        ) : (
          <div className="task-list">
            {filtered.map((task) => (
              <article className="task-record" key={task.id}>
                <div className="task-record-head">
                  <div><strong>{task.kind === "restore" ? "恢复文件" : task.kind === "file_scan" ? "文件扫描" : task.kind === "file_cleanup" ? "文件清理" : "文件整理"}</strong><span>{formatTime(task.createdAt)}</span></div>
                  <span className={`record-status ${stoppingTaskId === task.id && task.status === "running" ? "cancelling" : task.status}`}>{statusLabels[stoppingTaskId === task.id && task.status === "running" ? "cancelling" : task.status] ?? task.status}</span>
                </div>
                <div className="task-progress"><span style={{ width: `${task.progress}%` }} /></div>
                <div className="task-meta"><span>{task.totalItems} 个文件</span><span>成功 {task.completedItems}</span><span>异常 {task.failedItems}</span><span>{Math.round(task.progress)}%</span></div>
                {task.kind === "file_scan" && ["running", "cancelling"].includes(task.status) && <button className="text-button task-stop-button" onClick={() => void stopScan(task.id)} disabled={stoppingTaskId === task.id || task.status === "cancelling"}>{stoppingTaskId === task.id || task.status === "cancelling" ? "正在停止" : "停止扫描"}</button>}
                {task.errorMessage && <details className="record-error"><summary>查看任务说明</summary><pre>{task.errorMessage}</pre></details>}
              </article>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

