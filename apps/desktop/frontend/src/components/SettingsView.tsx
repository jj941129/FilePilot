import { useEffect, useState } from "react";
import { describeDesktopError, preferencesApi } from "../lib/desktop";
import { Icon } from "./Icon";

export function SettingsView({ desktopReady, logPath }: { desktopReady: boolean; logPath?: string }) {
  const [autoLaunch, setAutoLaunch] = useState(false);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<{ message: string; logPath: string } | null>(null);

  useEffect(() => {
    if (!desktopReady) return;
    let active = true;
    setLoading(true);
    preferencesApi.autoLaunchEnabled()
      .then((enabled) => {
        if (!active) return;
        setAutoLaunch(enabled);
        setError(null);
      })
      .catch((reason: unknown) => {
        if (active) setError(describeDesktopError(reason));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => { active = false; };
  }, [desktopReady]);

  async function toggleAutoLaunch() {
    const enabled = !autoLaunch;
    setBusy(true);
    setError(null);
    try {
      setAutoLaunch(await preferencesApi.setAutoLaunch(enabled));
    } catch (reason) {
      setError(describeDesktopError(reason));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="settings-page">
      <div className="settings-card">
        <div className="section-heading">
          <div><span className="eyebrow">STARTUP</span><h3>启动</h3></div>
          <span className="status-badge">当前 Windows 用户</span>
        </div>
        <div className="settings-row">
          <span className="settings-row-icon"><Icon name="plane" size={22} /></span>
          <div className="settings-row-copy">
            <strong>开机自动启动</strong>
            <p>登录 Windows 后自动打开 FilePilot，无需管理员权限。</p>
            <small>{desktopReady ? "设置立即生效，并保存在系统当前用户的启动项中。" : "此功能需要在 FilePilot 桌面端设置。"}</small>
          </div>
          <button
            className={`auto-organize-switch ${autoLaunch ? "enabled" : ""}`}
            role="switch"
            aria-checked={autoLaunch}
            aria-label="开机自动启动"
            disabled={!desktopReady || loading || busy}
            onClick={() => void toggleAutoLaunch()}
          >
            <span className="switch-track"><span /></span>
            <strong>{loading ? "读取中" : busy ? "保存中" : autoLaunch ? "已开启" : "已关闭"}</strong>
          </button>
        </div>
        {error && <div className="error-banner settings-error" role="alert"><strong>设置未保存</strong><span>{error.message}</span>{error.logPath && <code>日志文件：{error.logPath}</code>}</div>}
      </div>
      <div className="info-banner"><Icon name="shield" size={20} /><p>FilePilot 保持本地优先，无需登录或激活。开机启动只添加当前用户的启动项，可以随时关闭。</p></div>
      {logPath && <div className="diagnostics-card"><strong>诊断日志</strong><code>{logPath}</code><span>日志记录应用错误和运行状态，不记录文件内容。</span></div>}
    </section>
  );
}
