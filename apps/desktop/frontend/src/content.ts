import type { IconName } from "./components/Icon";

export type SectionId =
  | "overview"
  | "organize"
  | "images"
  | "media"
  | "duplicates"
  | "tasks"
  | "history"
  | "settings";

export interface SectionContent {
  label: string;
  title: string;
  eyebrow: string;
  description: string;
  icon: IconName;
  foundation: string;
  milestones: string[];
}

export const sections: Record<SectionId, SectionContent> = {
  overview: {
    label: "总览",
    title: "工作台",
    eyebrow: "WORKSPACE",
    description: "本地文件自动化工作台",
    icon: "overview",
    foundation: "工程骨架",
    milestones: [],
  },
  organize: {
    label: "自动整理",
    title: "自动整理",
    eyebrow: "ORGANIZATION",
    description: "只处理明确授权的目录，先预览，再整理。",
    icon: "folder",
    foundation: "规则模型与整理预览",
    milestones: ["扩展名、类型、关键词与来源目录规则", "按优先级匹配并预览目标路径", "同名冲突检查与目录授权边界"],
  },
  images: {
    label: "图片处理",
    title: "图片处理",
    eyebrow: "IMAGE PIPELINE",
    description: "批量压缩、格式转换与证件照尺寸预设。",
    icon: "image",
    foundation: "图片引擎接口与尺寸模型",
    milestones: ["JPG、PNG、WebP、BMP、TIFF 格式模型", "一寸、二寸预设按毫米与 DPI 换算", "独立 libvips 引擎接口"],
  },
  media: {
    label: "音视频",
    title: "音视频处理",
    eyebrow: "MEDIA PIPELINE",
    description: "转换、提取音轨与按时长分割，统一进入任务系统。",
    icon: "media",
    foundation: "FFmpeg 独立进程边界",
    milestones: ["常见视频与音频格式模型", "快速与精确分割模式", "转换、提取和分割请求抽象"],
  },
  duplicates: {
    label: "重复与大文件",
    title: "重复文件与大文件查找",
    eyebrow: "DUPLICATE DETECTION",
    description: "勾选盘符，只读扫描重复文件和大文件。",
    icon: "duplicate",
    foundation: "重复候选筛选与哈希接口",
    milestones: ["固定、可移动和网络盘符勾选", "SHA-256 确认完全重复", "大文件排行，不自动删除"],
  },
  tasks: {
    label: "操作中心",
    title: "操作中心",
    eyebrow: "TASK ENGINE",
    description: "所有耗时工作统一排队，可追踪、重试、取消和撤销。",
    icon: "task",
    foundation: "统一任务状态机",
    milestones: ["等待、运行、失败与部分完成状态", "父子任务与批量操作标识", "失败重试和完整撤销状态链"],
  },
  history: {
    label: "历史与撤销",
    title: "历史与撤销",
    eyebrow: "RECOVERABLE HISTORY",
    description: "重要操作长期留痕，撤销前重新验证文件状态。",
    icon: "history",
    foundation: "操作记录模型与撤销预检",
    milestones: ["文件快照与备份记录", "输出变化、路径冲突和占用检查", "备份到期后仍保留精简历史"],
  },
  settings: {
    label: "设置",
    title: "设置",
    eyebrow: "PREFERENCES",
    description: "本地优先，无需登录，首版不需要激活或联网验证。",
    icon: "settings",
    foundation: "本地设置与扩展边界",
    milestones: ["SQLite 应用设置表", "免费功能访问策略", "AI 与在线服务默认关闭"],
  },
};

export const primarySections: SectionId[] = [
  "overview",
  "organize",
  "duplicates",
  "images",
  "media",
  "tasks",
  "history",
];
