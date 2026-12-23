import { useEffect, useState } from "react";
import { describeDesktopError } from "../lib/desktop";
import { formatTime, organizerApi, type HistoryRecord } from "../lib/organizer";

const historyStatus: Record<string, string> = {
  completed: "已完成", partially_completed: "部分完成", failed: "失败", skipped: "已跳过", undone: "已撤销",
};

export function HistoryView({ desktopReady, onChanged }: { desktopReady: boolean; onChanged: () => void }) {
  const [records, setRecords] = useState<HistoryRecord[]>([]);
  const [error, setError] = useState<{ message: string; logPath: string } | null>(null);
  const [notice, setNotice] = useState("");
  const [busyId, setBusyId] = useState("");

  async function loadHistory() {
    if (!desktopReady) return;
    try {
      setRecords(await organizerApi.history());
      setError(null);
    } catch (reason) {
      setError(describeDesktopError(reason));
    }
  }

  useEffect(() => { void loadHistory(); }, [desktopReady]);

  async function undo(record: HistoryRecord) {
    if (!window.confirm(`确定将此文件恢复到原位置吗？\n\n${record.targetPath}\n→ ${record.sourcePath}`)) return;
    setBusyId(record.id);
    setNotice("");
    setError(null);
    try {
      await organizerApi.undo(record.id);
      setNotice("文件已恢复，原操作已标记为撤销。");
      await loadHistory();
      onChanged();
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusyId("");
    }
  }

  return (
    <section className="records-page">
      <div className="history-toolbar"><p>每次移动、清理、失败和恢复都会留痕。文件已变化或原位置被占用时，FilePilot 会拒绝撤销。</p><button className="button secondary-light" onClick={() => void loadHistory()}>刷新历史</button></div>
      {error && <div className="error-banner" role="alert"><strong>操作未完成</strong><span>{error.message}</span>{error.logPath && <code>日志文件：{error.logPath}</code>}</div>}
      {notice && <div className="success-banner">{notice}</div>}
      <div className="records-panel history-panel">
        {records.length === 0 ? (
          <div className="records-empty"><strong>{desktopReady ? "暂无操作历史" : "需要连接桌面端"}</strong><p>每次移动、失败和恢复都会逐条保存。</p></div>
        ) : (
          <div className="history-list">
            {records.map((record) => (
              <article className="history-record" key={record.id}>
                <div className="history-main">
                  <div className="history-title"><strong>{record.operationKind === "restore" ? "恢复文件" : record.operationKind === "recycle" ? "移入回收站" : record.operationKind === "move_directory" ? "移动整个文件夹" : "移动文件"}</strong><span className={`record-status ${record.status}`}>{historyStatus[record.status] ?? record.status}</span></div>
                  <div className="path-pair"><span title={record.sourcePath ?? ""}>{record.sourcePath ?? "—"}</span><b>→</b><span title={record.targetPath ?? ""}>{record.targetPath ?? "—"}</span></div>
                  <small>{formatTime(record.startedAt)}</small>
                  {record.errorMessage && <p className="inline-error">{record.errorMessage}</p>}
                </div>
                {record.operationKind === "move" && record.status === "completed" && !record.undoneAt && <button className="button secondary-light" disabled={busyId === record.id} onClick={() => void undo(record)}>{busyId === record.id ? "正在撤销" : "撤销"}</button>}
              </article>
            ))}
          </div>
        )}
      </div>
    </section>
  );
}
