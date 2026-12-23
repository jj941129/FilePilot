import { sections, type SectionId } from "../content";
import { Icon } from "./Icon";

export function ModuleView({ sectionId, logPath }: { sectionId: SectionId; logPath?: string }) {
  const section = sections[sectionId];
  return (
    <section className="module-view">
      <div className="module-hero">
        <div className="module-symbol"><Icon name={section.icon} size={30} /></div>
        <span className="eyebrow">FOUNDATION / {section.eyebrow}</span>
        <h2>{section.foundation}</h2>
        <p>{section.description}</p>
      </div>
      <div className="foundation-card">
        <div className="section-heading">
          <div>
            <span className="eyebrow">CURRENT SCOPE</span>
            <h3>当前骨架包含</h3>
          </div>
          <span className="status-badge">接口已落地</span>
        </div>
        <ul className="milestone-list">
          {section.milestones.map((milestone) => (
            <li key={milestone}><span className="check">✓</span>{milestone}</li>
          ))}
        </ul>
      </div>
      <div className="info-banner">
        <Icon name="shield" size={20} />
        <p>此页面目前展示模块边界，不会执行真实文件操作。对应引擎接入并通过安全测试后才会开放。</p>
      </div>
      {sectionId === "settings" && logPath && <div className="diagnostics-card"><strong>诊断日志</strong><code>{logPath}</code><span>日志记录应用错误和运行状态，不记录文件内容。</span></div>}
    </section>
  );
}
