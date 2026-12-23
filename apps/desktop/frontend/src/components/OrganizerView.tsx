import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { describeDesktopError } from "../lib/desktop";
import {
  formatBytes,
  organizerApi,
  ORGANIZATION_EVENT,
  type DirectoryRecord,
  type ExecuteResponse,
  type PreviewResponse,
  type OrganizationProgress,
} from "../lib/organizer";

const conflictPolicyLabels: Record<string, string> = {
  auto_rename: "自动增加序号",
  skip: "跳过同名文件",
  fail: "遇到同名文件即失败",
};

type BusyAction = "add" | "output" | "remove" | "preview" | "execute" | "auto" | null;
type ErrorDetails = { message: string; logPath: string };

function defaultOutputFor(rootPath: string): string {
  return `${rootPath.replace(/[\\/]+$/, "")}\\FilePilot`;
}

export function OrganizerView({ desktopReady, onChanged }: { desktopReady: boolean; onChanged: () => void }) {
  const [directories, setDirectories] = useState<DirectoryRecord[]>([]);
  const [selectedDirectories, setSelectedDirectories] = useState<Set<string>>(new Set());
  const [directoryPath, setDirectoryPath] = useState("");
  const [outputRoot, setOutputRoot] = useState("");
  const [autoOrganize, setAutoOrganize] = useState(false);
  const [includeSubdirectories, setIncludeSubdirectories] = useState(true);
  const [preview, setPreview] = useState<PreviewResponse | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [conflictPolicy, setConflictPolicy] = useState("auto_rename");
  const [busy, setBusy] = useState<BusyAction>(null);
  const [error, setError] = useState<ErrorDetails | null>(null);
  const [result, setResult] = useState<ExecuteResponse | null>(null);
  const [progress, setProgress] = useState<OrganizationProgress | null>(null);
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;

  function applyProgress(snapshot: OrganizationProgress) {
    setProgress(snapshot);
    if (snapshot.status === "running") {
      setBusy("execute");
      return;
    }
    setBusy(null);
    setResult({
      taskId: snapshot.taskId,
      completed: snapshot.completed,
      partiallyCompleted: snapshot.partiallyCompleted,
      failed: snapshot.failed,
      skipped: snapshot.skipped,
      errors: snapshot.errors,
    });
    setPreview(null);
    setSelected(new Set());
    onChangedRef.current();
  }

  useEffect(() => {
    if (!desktopReady) return;
    async function loadWorkspace() {
      try {
        const [savedDirectories, settings] = await Promise.all([
          organizerApi.directories(),
          organizerApi.settings(),
        ]);
        setDirectories(savedDirectories);
        setSelectedDirectories(new Set(savedDirectories.filter((directory) => directory.enabled).map((directory) => directory.id)));
        if (settings.outputRoot) setOutputRoot(settings.outputRoot);
        setAutoOrganize(settings.autoOrganize);
      } catch (reason) {
        setError(describeDesktopError(reason));
      }
    }
    void loadWorkspace();
  }, [desktopReady]);

  useEffect(() => {
    if (!desktopReady) return;
    let disposed = false;
    let receivedEvent = false;
    let unlisten: (() => void) | undefined;
    void listen<OrganizationProgress>(ORGANIZATION_EVENT, (event) => {
      if (disposed) return;
      receivedEvent = true;
      applyProgress(event.payload);
    }).then((stop) => {
      if (disposed) stop(); else unlisten = stop;
    });
    void organizerApi.currentProgress().then((snapshot) => {
      if (snapshot && !receivedEvent && !disposed) applyProgress(snapshot);
    }).catch((reason) => {
      if (!disposed) setError(describeDesktopError(reason));
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [desktopReady]);

  function clearPreview() {
    setPreview(null);
    setSelected(new Set());
    setResult(null);
    setProgress(null);
  }

  function mergeAddedDirectories(added: DirectoryRecord[]) {
    if (added.length === 0) return;
    setDirectories((current) => {
      const addedIds = new Set(added.map((directory) => directory.id));
      return [...current.filter((directory) => !addedIds.has(directory.id)), ...added]
        .sort((left, right) => left.rootPath.localeCompare(right.rootPath));
    });
    setSelectedDirectories((current) => {
      const next = new Set(current);
      added.forEach((directory) => next.add(directory.id));
      return next;
    });
    if (!outputRoot.trim()) setOutputRoot(defaultOutputFor(added[0].rootPath));
    clearPreview();
    onChanged();
  }

  async function pickSourceDirectories() {
    setBusy("add");
    setError(null);
    try {
      const paths = await organizerApi.pickDirectories(true);
      if (paths.length === 0) return;
      const added: DirectoryRecord[] = [];
      const failures: string[] = [];
      let lastError: ErrorDetails | null = null;
      for (const path of paths) {
        try {
          added.push(await organizerApi.addDirectory(path, includeSubdirectories));
        } catch (reason) {
          const details = describeDesktopError(reason);
          failures.push(`${path}：${details.message}`);
          lastError = details;
        }
      }
      mergeAddedDirectories(added);
      if (failures.length > 0) setError({ message: failures.join("\n"), logPath: lastError?.logPath ?? "" });
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  async function pickOutputDirectory() {
    setBusy("output");
    setError(null);
    try {
      const paths = await organizerApi.pickDirectories(false);
      if (paths[0]) {
        if (autoOrganize) {
          const settings = await organizerApi.setAutoOrganize(true, paths[0]);
          setOutputRoot(settings.outputRoot);
        } else {
          setOutputRoot(paths[0]);
        }
        clearPreview();
      }
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  async function addDirectory() {
    if (!directoryPath.trim()) {
      setError({ message: "请输入或粘贴需要添加的来源目录路径。", logPath: "" });
      return;
    }
    setBusy("add");
    setError(null);
    try {
      const directory = await organizerApi.addDirectory(directoryPath.trim(), includeSubdirectories);
      mergeAddedDirectories([directory]);
      setDirectoryPath("");
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  async function removeDirectory(id: string) {
    if (!window.confirm("仅移除这个来源目录，不会删除目录或其中文件。确定继续吗？")) return;
    setBusy("remove");
    setError(null);
    try {
      await organizerApi.removeDirectory(id);
      setDirectories((current) => current.filter((directory) => directory.id !== id));
      setSelectedDirectories((current) => {
        const next = new Set(current);
        next.delete(id);
        return next;
      });
      clearPreview();
      onChanged();
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  function toggleDirectory(id: string) {
    setSelectedDirectories((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id); else next.add(id);
      return next;
    });
    clearPreview();
  }

  async function createPreview() {
    const rootPaths = directories.filter((directory) => selectedDirectories.has(directory.id)).map((directory) => directory.rootPath);
    if (rootPaths.length === 0) {
      setError({ message: "请至少添加并勾选一个来源目录。", logPath: "" });
      return;
    }
    if (!outputRoot.trim()) {
      setError({ message: "请设置一个统一输出目录。", logPath: "" });
      return;
    }
    setBusy("preview");
    setError(null);
    setResult(null);
    try {
      const response = await organizerApi.preview(rootPaths, outputRoot.trim());
      setOutputRoot(response.outputRoot);
      setPreview(response);
      setSelected(new Set(response.items.map((item) => item.id)));
      onChanged();
    } catch (reason) {
      setPreview(null);
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  async function toggleAutoOrganize() {
    const enabled = !autoOrganize;
    if (enabled && directories.length === 0) {
      setError({ message: "开启自动整理前，请至少添加一个来源目录。", logPath: "" });
      return;
    }
    if (enabled && !outputRoot.trim()) {
      setError({ message: "开启自动整理前，请先选择统一输出目录。", logPath: "" });
      return;
    }
    if (enabled && !window.confirm("确定开启自动整理吗？\n\n所有已添加来源目录中的现有及新增零散文件会自动分类，完整文件夹会整体移动。同名项目自动增加序号，操作会写入任务和历史记录。")) return;
    setBusy("auto");
    setError(null);
    try {
      const settings = await organizerApi.setAutoOrganize(enabled, outputRoot.trim());
      setAutoOrganize(settings.autoOrganize);
      if (settings.outputRoot) setOutputRoot(settings.outputRoot);
      if (enabled) {
        setPreview(null);
        setSelected(new Set());
      }
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy((current) => current === "auto" ? null : current);
    }
  }

  async function execute() {
    if (!preview || selected.size === 0) return;
    const policyLabel = conflictPolicyLabels[conflictPolicy];
    if (!window.confirm(`确定整理选中的 ${selected.size} 个项目吗？\n\n输出目录：${preview.outputRoot}\n同名冲突：${policyLabel}\n根目录中的完整文件夹会保持结构并整体移动。\n所有结果都会写入任务和操作历史。`)) return;
    setBusy("execute");
    setError(null);
    setResult(null);
    setProgress(null);
    try {
      const response = await organizerApi.execute(preview.previewId, [...selected], conflictPolicy);
      setResult(response);
      setPreview(null);
      setSelected(new Set());
      onChanged();
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(null);
    }
  }

  function toggleFile(id: string) {
    setSelected((current) => {
      const next = new Set(current);
      if (next.has(id)) next.delete(id); else next.add(id);
      return next;
    });
  }

  const selectedBytes = preview?.items.filter((item) => selected.has(item.id)).reduce((sum, item) => sum + item.sizeBytes, 0) ?? 0;
  const controlsDisabled = !desktopReady || busy !== null;

  return (
    <section className="organizer-page">
      <div className="organizer-setup records-panel">
        <div className="section-heading">
          <div><span className="eyebrow">SOURCE FOLDERS</span><h3>来源目录</h3></div>
          <span className="status-badge">已选 {selectedDirectories.size} / {directories.length}</span>
        </div>
        <p className="form-hint">根目录中的零散文件按类型整理；已有文件夹保持内部结构，整体移动到输出根目录。</p>
        <div className="native-picker-actions">
          <button className="button action-primary" onClick={() => void pickSourceDirectories()} disabled={controlsDisabled}>{busy === "add" ? "等待选择或添加" : "打开窗口添加目录"}</button>
          <span>例如 C 盘下载目录、D 盘工作目录、E 盘资料目录可以一起整理。</span>
        </div>
        <label className="checkbox-label"><input type="checkbox" checked={includeSubdirectories} onChange={(event) => setIncludeSubdirectories(event.target.checked)} disabled={controlsDisabled} />同时整理根目录中的完整文件夹</label>
        {directories.length > 0 ? (
          <div className="saved-directories">
            {directories.map((directory) => (
              <div key={directory.id} className={selectedDirectories.has(directory.id) ? "selected" : ""}>
                <input
                  type="checkbox"
                  aria-label={`选择目录 ${directory.rootPath}`}
                  checked={selectedDirectories.has(directory.id)}
                  onChange={() => toggleDirectory(directory.id)}
                  disabled={controlsDisabled}
                />
                <button className="directory-path" title={directory.rootPath} onClick={() => toggleDirectory(directory.id)} disabled={controlsDisabled}>{directory.rootPath}</button>
                <span className="directory-scope">{directory.includeSubdirectories ? "含完整文件夹" : "仅零散文件"}</span>
                <button className="remove-directory" title="移除来源目录" onClick={() => void removeDirectory(directory.id)} disabled={controlsDisabled}>×</button>
              </div>
            ))}
          </div>
        ) : <div className="directory-empty">还没有来源目录，请点击“打开窗口添加目录”。</div>}
        <details className="manual-path-entry">
          <summary>手动输入路径（备用）</summary>
          <div className="directory-input-row">
            <input aria-label="新来源目录" value={directoryPath} onChange={(event) => setDirectoryPath(event.target.value)} placeholder="例如 D:\Downloads" disabled={controlsDisabled} spellCheck={false} />
            <button className="button secondary-light" onClick={() => void addDirectory()} disabled={controlsDisabled}>手动添加</button>
          </div>
        </details>
      </div>

      <div className="records-panel output-settings">
        <div className="section-heading">
          <div><span className="eyebrow">DESTINATION FOLDER</span><h3>统一输出目录</h3></div>
          <span className="status-badge">零散文件分类 · 文件夹保持完整</span>
        </div>
        <div className="output-picker-row">
          <input aria-label="统一输出目录" className="output-directory-input" value={outputRoot} readOnly placeholder="请点击按钮选择输出文件夹" disabled={controlsDisabled} spellCheck={false} />
          <button className="button action-primary" onClick={() => void pickOutputDirectory()} disabled={controlsDisabled}>{busy === "output" ? "等待选择目录" : "选择输出文件夹"}</button>
        </div>
        <div className="output-category-hint"><span>Documents 文档</span><span>Images 图片</span><span>Videos 视频</span><span>Audio 音频</span><span>Archives 压缩包</span><span>Other 其他</span></div>
        <div className={autoOrganize ? "auto-organize-row enabled" : "auto-organize-row"}>
          <div><strong>自动整理</strong><p>{autoOrganize ? `正在监控全部 ${directories.length} 个已添加目录；新文件稳定约 4 秒后自动整理。关闭后不再启动新任务，正在移动的项目会完成。` : "开启后无需手动扫描，所有已添加目录中的新增文件和完整文件夹会自动移动到统一输出目录。"}</p></div>
          <button type="button" role="switch" aria-checked={autoOrganize} aria-label="自动整理" className={autoOrganize ? "auto-organize-switch enabled" : "auto-organize-switch"} disabled={!desktopReady || busy === "auto"} onClick={() => void toggleAutoOrganize()}><span className="switch-track"><span /></span><strong>{busy === "auto" ? "保存中" : autoOrganize ? "已开启" : "已关闭"}</strong></button>
        </div>
        <div className="scan-action-bar">
          <p>手动模式只处理上方勾选的来源目录，执行前可在预览中确认每个项目的目标位置。</p>
          <button className="button action-primary" onClick={() => void createPreview()} disabled={controlsDisabled}>{busy === "preview" ? "正在扫描" : "扫描并预览"}</button>
        </div>
      </div>

      {error && <div className="error-banner" role="alert"><strong>操作未完成</strong><span>{error.message}</span>{error.logPath && <code>日志文件：{error.logPath}</code>}</div>}
      {progress && <div className="organization-progress"><div><strong>{progress.status === "running" ? progress.automatic ? "正在自动整理" : "正在后台整理" : progress.automatic ? "自动整理已结束" : "整理进度已结束"}</strong><span>{progress.processedItems} / {progress.totalItems} 个项目 · {formatBytes(progress.processedBytes)} / {formatBytes(progress.totalBytes)}</span></div><div className="task-progress"><span style={{ width: `${progress.totalItems > 0 ? Math.min(100, progress.processedItems / progress.totalItems * 100) : 0}%` }} /></div>{progress.currentFile && <p title={progress.currentFile}>{progress.currentFile}</p>}<small>成功 {progress.completed} · 部分完成 {progress.partiallyCompleted} · 失败 {progress.failed} · 跳过 {progress.skipped}</small></div>}
      {result && <div className={result.failed || result.partiallyCompleted ? "result-banner warning" : "result-banner success"}><strong>整理任务已记录</strong><span>成功 {result.completed} · 部分完成 {result.partiallyCompleted} · 失败 {result.failed} · 跳过 {result.skipped}</span><small>任务 ID：{result.taskId}</small>{result.errors.length > 0 && <pre>{result.errors.join("\n")}</pre>}</div>}

      {preview && <div className="preview-panel records-panel">
        <div className="section-heading"><div><span className="eyebrow">ORGANIZATION PREVIEW</span><h3>整理预览</h3></div><span>{preview.rootPaths.length} 个来源目录 · {preview.items.length} 个项目 · 忽略临时文件 {preview.ignoredFiles}</span></div>
        <p className="preview-destination" title={preview.outputRoot}>输出到：{preview.outputRoot}</p>
        {preview.items.length === 0 ? <div className="records-empty"><strong>没有可整理的文件</strong><p>文件可能已位于对应类型目录，或所选来源目录中只有临时文件。</p></div> : <>
          <div className="preview-table-wrap"><table className="preview-table"><thead><tr><th><input type="checkbox" aria-label="全选" checked={selected.size === preview.items.length} disabled={controlsDisabled} onChange={(event) => setSelected(event.target.checked ? new Set(preview.items.map((item) => item.id)) : new Set())} /></th><th>文件或文件夹</th><th>整理方式</th><th>目标位置</th><th>大小</th></tr></thead><tbody>
            {preview.items.map((item) => <tr key={item.id}><td><input type="checkbox" aria-label={`选择 ${item.sourcePath}`} checked={selected.has(item.id)} disabled={controlsDisabled} onChange={() => toggleFile(item.id)} /></td><td><span className="file-path" title={item.sourcePath}>{item.sourcePath}</span>{item.destinationStatus === "name_conflict" && <small className="conflict-label">目标同名</small>}</td><td>{item.isDirectory ? `整个文件夹 · ${item.fileCount} 个文件` : `${item.ruleName} · 按类型分类`}</td><td><span className="file-path" title={item.targetPath}>{item.targetPath}</span></td><td>{formatBytes(item.sizeBytes)}</td></tr>)}
          </tbody></table></div>
          <div className="organizer-actions"><div><strong>已选 {selected.size} 个项目</strong><span>{formatBytes(selectedBytes)}</span></div><label>同名冲突<select value={conflictPolicy} disabled={controlsDisabled} onChange={(event) => setConflictPolicy(event.target.value)}><option value="auto_rename">自动增加序号</option><option value="skip">跳过同名文件</option><option value="fail">遇到同名即失败</option></select></label><button className="button action-primary" disabled={selected.size === 0 || busy !== null} onClick={() => void execute()}>{busy === "execute" ? "正在整理" : "确认整理"}</button></div>
        </>}
      </div>}
      {!desktopReady && <div className="info-banner"><p>浏览器预览不能访问本地文件，请启动 Tauri 桌面端使用真实整理功能。</p></div>}
    </section>
  );
}
