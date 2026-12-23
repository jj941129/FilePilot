import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { describeDesktopError } from "../lib/desktop";
import { FILE_SCAN_EVENT, fileScanApi, type DriveRecord, type FileCleanupFailure, type FileScanResponse } from "../lib/fileScan";
import { formatBytes } from "../lib/organizer";
import { Icon } from "./Icon";

type ResultTab = "duplicates" | "large";
type ErrorDetails = { message: string; logPath: string };

const statusLabels: Record<FileScanResponse["status"], string> = {
  running: "正在扫描", cancelling: "正在停止", completed: "扫描完成", cancelled: "已停止", failed: "扫描失败",
};

function isActive(snapshot: FileScanResponse) {
  return snapshot.status === "running" || snapshot.status === "cancelling";
}

export function FileScanView({ desktopReady, onChanged }: { desktopReady: boolean; onChanged: () => void }) {
  const [drives, setDrives] = useState<DriveRecord[]>([]);
  const [selectedDrives, setSelectedDrives] = useState<Set<string>>(new Set());
  const [findDuplicates, setFindDuplicates] = useState(true);
  const [findLargeFiles, setFindLargeFiles] = useState(true);
  const [duplicateMinSizeMb, setDuplicateMinSizeMb] = useState(1);
  const [largeFileMinSizeMb, setLargeFileMinSizeMb] = useState(100);
  const [result, setResult] = useState<FileScanResponse | null>(null);
  const [showResults, setShowResults] = useState(false);
  const [activeTab, setActiveTab] = useState<ResultTab>("duplicates");
  const [busy, setBusy] = useState(false);
  const [loadingDrives, setLoadingDrives] = useState(false);
  const [error, setError] = useState<ErrorDetails | null>(null);
  const [selectedFiles, setSelectedFiles] = useState<Set<string>>(new Set());
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [cleanupBusy, setCleanupBusy] = useState(false);
  const [cleanupNotice, setCleanupNotice] = useState("");
  const [cleanupFailures, setCleanupFailures] = useState<FileCleanupFailure[]>([]);
  const onChangedRef = useRef(onChanged);
  const resultRef = useRef<FileScanResponse | null>(null);
  onChangedRef.current = onChanged;

  function applySnapshot(snapshot: FileScanResponse, notify: boolean) {
    const current = resultRef.current;
    let next = snapshot;
    if (current?.taskId === snapshot.taskId) {
      if ((!isActive(current) && isActive(snapshot)) || current.scannedFiles > snapshot.scannedFiles) next = current;
    }
    resultRef.current = next;
    setResult(next);
    setBusy(isActive(next));
    if (next.status === "failed") {
      setError({ message: next.errorMessage ?? "扫描过程中发生错误，请查看日志。", logPath: "" });
    }
    if (notify && !isActive(next)) onChangedRef.current();
  }

  async function loadDrives() {
    if (!desktopReady) return;
    setLoadingDrives(true);
    try {
      const records = await fileScanApi.drives();
      setDrives(records);
      setSelectedDrives((current) => new Set([...current].filter((root) => records.some((drive) => drive.rootPath === root))));
      setError(null);
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setLoadingDrives(false);
    }
  }

  useEffect(() => { void loadDrives(); }, [desktopReady]);

  useEffect(() => {
    if (!result) return;
    const available = new Set<string>();
    result.duplicateGroups.forEach((group) => group.paths.forEach((path) => available.add(path)));
    result.largeFiles.forEach((file) => available.add(file.path));
    setSelectedFiles((current) => {
      const next = new Set([...current].filter((path) => available.has(path)));
      return next.size === current.size ? current : next;
    });
  }, [result]);

  useEffect(() => {
    if (!desktopReady) return;
    let disposed = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;
    const handleSnapshot = (snapshot: FileScanResponse, fromEvent: boolean) => {
      if (disposed) return;
      if (fromEvent) receivedEvent = true;
      if (fromEvent && !resultRef.current) setShowResults(true);
      applySnapshot(snapshot, fromEvent);
    };
    void listen<FileScanResponse>(FILE_SCAN_EVENT, (event) => handleSnapshot(event.payload, true)).then((stop) => {
      if (disposed) stop(); else unlisten = stop;
    });
    void fileScanApi.current().then((snapshot) => {
      if (snapshot && !receivedEvent) {
        handleSnapshot(snapshot, false);
        setShowResults(true);
      }
    }).catch((reason) => {
      if (!disposed) setError(describeDesktopError(reason));
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [desktopReady]);

  function toggleDrive(rootPath: string) {
    setSelectedDrives((current) => {
      const next = new Set(current);
      if (next.has(rootPath)) next.delete(rootPath); else next.add(rootPath);
      return next;
    });
  }

  async function startScan() {
    if (selectedDrives.size === 0) {
      setError({ message: "请至少勾选一个需要扫描的盘符。", logPath: "" });
      return;
    }
    if (!findDuplicates && !findLargeFiles) {
      setError({ message: "请至少勾选一种查找内容。", logPath: "" });
      return;
    }
    if (duplicateMinSizeMb < 0 || largeFileMinSizeMb <= 0) {
      setError({ message: "重复文件阈值不能小于 0，大文件阈值必须大于 0。", logPath: "" });
      return;
    }
    setBusy(true);
    setError(null);
    resultRef.current = null;
    setResult(null);
    setSelectedFiles(new Set());
    setConfirmDelete(false);
    setCleanupNotice("");
    setCleanupFailures([]);
    setShowResults(true);
    try {
      const response = await fileScanApi.start({
        driveRoots: [...selectedDrives],
        findDuplicates,
        findLargeFiles,
        duplicateMinSizeMb,
        largeFileMinSizeMb,
      });
      applySnapshot(response, false);
      setActiveTab(findDuplicates ? "duplicates" : "large");
      onChangedRef.current();
    } catch (reason) {
      setBusy(false);
      setShowResults(false);
      setError(describeDesktopError(reason));
    }
  }

  async function stopScan() {
    if (!result || !isActive(result)) return;
    setError(null);
    try {
      const response = await fileScanApi.cancel(result.taskId);
      applySnapshot(response, false);
    } catch (reason) {
      setError(describeDesktopError(reason));
    }
  }

  function toggleFile(path: string) {
    setSelectedFiles((current) => {
      const next = new Set(current);
      if (next.has(path)) next.delete(path); else next.add(path);
      return next;
    });
  }

  function selectCurrentList() {
    if (!result) return;
    const paths = activeTab === "duplicates" ? result.duplicateGroups.flatMap((group) => group.paths) : result.largeFiles.map((file) => file.path);
    setSelectedFiles((current) => new Set([...current, ...paths]));
  }

  async function revealFile(path: string) {
    if (!result) return;
    setError(null);
    try {
      await fileScanApi.reveal(result.taskId, path);
    } catch (reason) {
      setError(describeDesktopError(reason));
    }
  }

  async function deleteSelected() {
    if (!result || selectedFiles.size === 0) return;
    setCleanupBusy(true);
    setError(null);
    setCleanupNotice("");
    setCleanupFailures([]);
    try {
      const response = await fileScanApi.delete(result.taskId, [...selectedFiles]);
      setSelectedFiles((current) => {
        const next = new Set(current);
        response.deletedPaths.forEach((path) => next.delete(path));
        return next;
      });
      setCleanupFailures(response.failures);
      setCleanupNotice(response.deletedPaths.length > 0
        ? `已将 ${response.deletedPaths.length} 个文件移入回收站，释放 ${formatBytes(response.deletedBytes)}。${response.failures.length > 0 ? ` ${response.failures.length} 个文件失败。` : ""}`
        : "没有文件被删除，请查看失败原因。");
      setConfirmDelete(false);
      const snapshot = await fileScanApi.current();
      if (snapshot) applySnapshot(snapshot, false);
      onChangedRef.current();
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setCleanupBusy(false);
    }
  }

  const controlsDisabled = !desktopReady || busy;
  const progressTitle = result?.status === "cancelling" ? "正在停止扫描" : result?.phase === "duplicates" ? "正在校验重复文件" : "正在扫描所选盘符";
  const fileSizes = new Map<string, number>();
  result?.duplicateGroups.forEach((group) => group.paths.forEach((path) => fileSizes.set(path, group.sizeBytes)));
  result?.largeFiles.forEach((file) => fileSizes.set(file.path, file.sizeBytes));
  const selectedBytes = [...selectedFiles].reduce((total, path) => total + (fileSizes.get(path) ?? 0), 0);

  return (
    <section className={`file-scan-page ${showResults ? "scan-details-page" : "scan-setup-page"}`}>
      {!showResults && <div className="records-panel scan-setup-panel">
        <div className="section-heading">
          <div><span className="eyebrow">DRIVE SELECTION</span><h3>选择扫描盘符</h3></div>
          <span className="status-badge">扫描只读 · 删除需确认</span>
        </div>
        <div className="drive-toolbar">
          <p>可同时勾选多个盘符，扫描会遍历其中的普通文件。</p>
          <div>
            <button className="text-button" onClick={() => setSelectedDrives(new Set(drives.map((drive) => drive.rootPath)))} disabled={controlsDisabled || drives.length === 0}>全选</button>
            <button className="text-button" onClick={() => setSelectedDrives(new Set())} disabled={controlsDisabled}>清空</button>
            <button className="text-button" onClick={() => void loadDrives()} disabled={controlsDisabled || loadingDrives}>{loadingDrives ? "刷新中" : "刷新盘符"}</button>
          </div>
        </div>
        <div className="drive-grid">
          {drives.map((drive) => (
            <label className={`drive-option ${selectedDrives.has(drive.rootPath) ? "selected" : ""}`} key={drive.rootPath}>
              <input type="checkbox" checked={selectedDrives.has(drive.rootPath)} onChange={() => toggleDrive(drive.rootPath)} disabled={controlsDisabled} />
              <span className="drive-icon"><Icon name="folder" size={20} /></span>
              <span className="drive-copy"><strong>{drive.label}</strong><small>{drive.totalBytes > 0 ? `可用 ${formatBytes(drive.freeBytes)} / 共 ${formatBytes(drive.totalBytes)}` : `${drive.rootPath} · 容量信息不可用`}</small></span>
            </label>
          ))}
          {!loadingDrives && drives.length === 0 && <div className="directory-empty">{desktopReady ? "没有可用盘符，请刷新。" : "连接桌面端后读取盘符。"}</div>}
        </div>

        <div className="scan-options">
          <label className="scan-mode-option"><input type="checkbox" checked={findDuplicates} onChange={(event) => setFindDuplicates(event.target.checked)} disabled={controlsDisabled} /><span><strong>查找重复文件</strong><small>快速样本筛选后，再通过完整 SHA-256 确认</small></span></label>
          <label className="threshold-field">重复文件至少<input type="number" min="0" max="1048576" value={duplicateMinSizeMb} onChange={(event) => setDuplicateMinSizeMb(Number(event.target.value))} disabled={controlsDisabled || !findDuplicates} /><span>MB</span></label>
          <label className="scan-mode-option"><input type="checkbox" checked={findLargeFiles} onChange={(event) => setFindLargeFiles(event.target.checked)} disabled={controlsDisabled} /><span><strong>查找大文件</strong><small>扫描过程中持续显示当前前 100 个</small></span></label>
          <label className="threshold-field">大文件至少<input type="number" min="1" max="1048576" value={largeFileMinSizeMb} onChange={(event) => setLargeFileMinSizeMb(Number(event.target.value))} disabled={controlsDisabled || !findLargeFiles} /><span>MB</span></label>
        </div>
        <div className="scan-action-bar">
          <p>已选 {selectedDrives.size} 个盘符。扫描在后台运行，切换页面不会停止。</p>
          <div className="scan-action-buttons">
            {result && isActive(result) && <button className="button secondary-light scan-stop-button" onClick={() => void stopScan()} disabled={result.status === "cancelling"}>{result.status === "cancelling" ? "正在停止" : "停止扫描"}</button>}
            <button className="button action-primary" onClick={() => void startScan()} disabled={controlsDisabled}>{busy ? "扫描进行中" : "开始扫描"}</button>
          </div>
        </div>
      </div>}

      {showResults && <div className="scan-detail-toolbar">
        <button className="text-button scan-back-button" onClick={() => { setConfirmDelete(false); setShowResults(false); }}><Icon name="arrow" size={15} />返回扫描设置</button>
        <div>
          {result && <span className={`record-status ${result.status}`}>{statusLabels[result.status]}</span>}
          {result && isActive(result) && <button className="button secondary-light scan-stop-button" onClick={() => void stopScan()} disabled={result.status === "cancelling"}>{result.status === "cancelling" ? "正在停止" : "停止扫描"}</button>}
        </div>
      </div>}
      {showResults && busy && <div className="scan-progress-banner"><span className="scan-spinner" /><div className="scan-progress-copy"><strong>{progressTitle}</strong><p className="scan-current-path" title={result?.currentPath}>{result?.currentPath || "正在创建后台扫描任务。"}</p>{result?.phase === "duplicates" && <><div className="task-progress"><span style={{ width: `${result.progress}%` }} /></div><small>候选组 {result.processedCandidateGroups} / {result.duplicateCandidates} · 已执行 {result.hashedFiles.toLocaleString("zh-CN")} 次校验</small></>}<span className="scan-live-note">结果正在逐步显示，离开本页也不会中断任务。</span></div></div>}
      {error && <div className="error-banner" role="alert"><strong>操作未完成</strong><span>{error.message}</span>{error.logPath && <code>日志文件：{error.logPath}</code>}</div>}
      {confirmDelete && <div className="delete-confirm" role="alertdialog" aria-label="确认删除文件"><div><strong>确认将 {selectedFiles.size} 个文件移入回收站？</strong><p>共 {formatBytes(selectedBytes)}。文件会进入 Windows 回收站；若 Windows 提示无法回收而是永久删除，请取消操作。</p></div><div><button className="button secondary" disabled={cleanupBusy} onClick={() => setConfirmDelete(false)}>取消</button><button className="button danger-button" disabled={cleanupBusy} onClick={() => void deleteSelected()}>{cleanupBusy ? "正在删除" : "确认删除"}</button></div></div>}
      {cleanupNotice && <div className={cleanupFailures.length > 0 ? "result-banner warning" : "result-banner success"}><strong>文件清理结果</strong><span>{cleanupNotice}</span></div>}
      {cleanupFailures.length > 0 && <details className="cleanup-failures" open><summary>查看 {cleanupFailures.length} 个失败项目</summary>{cleanupFailures.map((failure) => <p key={failure.path}><span title={failure.path}>{failure.path}</span><small>{failure.error}</small></p>)}</details>}

      {showResults && result && <>
        <div className="scan-summary-grid">
          <div><span>已扫描文件</span><strong>{result.scannedFiles.toLocaleString("zh-CN")}</strong></div>
          <div><span>扫描总大小</span><strong>{formatBytes(result.scannedBytes)}</strong></div>
          <div><span>重复文件组</span><strong>{result.duplicateGroups.length}</strong></div>
          <div><span>大文件结果</span><strong>{result.largeFiles.length}</strong></div>
        </div>
        <div className="records-panel scan-result-panel">
          <div className="scan-result-heading"><div><strong>{result.driveRoots.join(" · ")}</strong><span>任务 ID：{result.taskId}</span></div><div className="scan-result-status"><span className={`record-status ${result.status}`}>{statusLabels[result.status]}</span><span>跳过文件 {result.skippedFiles} · 跳过目录 {result.skippedDirectories}</span></div></div>
          {result.errorMessage && result.status !== "failed" && <p className="scan-result-message">{result.errorMessage}</p>}
          {result.warningCount > 0 && <details className="scan-warnings"><summary>有 {result.warningCount} 个项目无法读取或校验，查看详情</summary><pre>{result.warnings.join("\n")}</pre>{result.warningCount > result.warnings.length && <small>仅显示前 {result.warnings.length} 条警告。</small>}</details>}
          <div className="scan-selection-toolbar"><div><button className="text-button" disabled={cleanupBusy} onClick={selectCurrentList}>选择当前列表</button><button className="text-button" disabled={cleanupBusy || selectedFiles.size === 0} onClick={() => setSelectedFiles(new Set())}>清空选择</button><span>已选 {selectedFiles.size} 个文件 · {formatBytes(selectedBytes)}</span></div><button className="button danger-button" disabled={cleanupBusy || isActive(result) || selectedFiles.size === 0} onClick={() => setConfirmDelete(true)}>{cleanupBusy ? "正在删除" : "删除所选"}</button></div>
          <div className="record-tabs scan-result-tabs">
            <button className={activeTab === "duplicates" ? "active" : ""} onClick={() => setActiveTab("duplicates")}>重复文件（{result.duplicateGroups.length}）</button>
            <button className={activeTab === "large" ? "active" : ""} onClick={() => setActiveTab("large")}>大文件（{result.largeFiles.length}）</button>
          </div>

          {activeTab === "duplicates" && <div className="duplicate-result-list">
            {result.duplicateGroups.map((group) => (
              <details className="duplicate-group" key={group.id}>
                <summary><span><strong>{group.paths.length} 个完全相同的文件</strong><small>每份 {formatBytes(group.sizeBytes)} · SHA-256 已确认</small></span><b>重复占用 {formatBytes(group.reclaimableBytes)}</b></summary>
                <div className="duplicate-path-list">{group.paths.map((path) => <div className="scan-file-row" key={path}><input type="checkbox" aria-label={`选择 ${path}`} checked={selectedFiles.has(path)} disabled={cleanupBusy} onChange={() => toggleFile(path)} /><Icon name="folder" size={15} /><span title={path}>{path}</span><button className="file-location-button" disabled={cleanupBusy} onClick={() => void revealFile(path)}>打开文件夹</button></div>)}</div>
                <code>{group.sha256}</code>
              </details>
            ))}
            {result.duplicateGroups.length === 0 && <div className="records-empty"><strong>{isActive(result) ? "正在查找，结果会逐步显示" : "没有发现完全重复的文件"}</strong><p>相同大小的候选组：{result.duplicateCandidates}。{!isActive(result) && "可以调低重复文件大小阈值后重新扫描。"}</p></div>}
            {result.duplicatesTruncated && <p className="result-limit-note">结果较多，仅显示前 100 组重复文件。</p>}
          </div>}

          {activeTab === "large" && <div className="large-file-table-wrap">
            {result.largeFiles.length > 0 ? <table className="large-file-table"><thead><tr><th>选择</th><th>排名</th><th>文件路径</th><th>大小</th><th>操作</th></tr></thead><tbody>{result.largeFiles.map((file, index) => <tr key={file.path}><td><input type="checkbox" aria-label={`选择 ${file.path}`} checked={selectedFiles.has(file.path)} disabled={cleanupBusy} onChange={() => toggleFile(file.path)} /></td><td>{index + 1}</td><td><span title={file.path}>{file.path}</span></td><td>{formatBytes(file.sizeBytes)}</td><td><button className="file-location-button" disabled={cleanupBusy} onClick={() => void revealFile(file.path)}>打开文件夹</button></td></tr>)}</tbody></table> : <div className="records-empty"><strong>{isActive(result) ? "正在查找大文件" : "没有达到阈值的大文件"}</strong><p>{isActive(result) ? "达到阈值的文件会立即列在这里。" : "可以调低大文件大小阈值后重新扫描。"}</p></div>}
          </div>}
        </div>
      </>}
      {!desktopReady && <div className="info-banner"><p>浏览器预览不能扫描本地磁盘，请启动 FilePilot 桌面端。</p></div>}
    </section>
  );
}
