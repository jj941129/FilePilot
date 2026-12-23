# 架构

## 结构

FilePilot 使用模块化单体。React 只负责展示和用户意图，Tauri command 是桌面前端与 Rust 领域层的边界，Windows、SQLite 和外部进程通过适配器接入。

```text
React UI
  -> Tauri commands
    -> organizer / processors / task_engine
      -> safe_file_ops -> file_system
      -> history -> storage -> SQLite
      -> image/media engine traits -> engines/
```

`core` 提供任务 ID、状态、操作类型和文件快照。`storage` 拥有连接与 Migration。`file_watcher` 只发现事件，`file_intake` 判断文件是否可进入后续流程，`organizer` 决定目标，`safe_file_ops` 才允许执行修改。

## 模块

| 模块 | 当前职责 |
| --- | --- |
| `file_system` | 授权目录与排除目录边界 |
| `file_watcher` / `file_intake` | 监控事件抽象、稳定状态和重试间隔 |
| `organizer` | 规则匹配与非破坏性整理预览 |
| `safe_file_ops` | 移动计划、冲突策略与执行器接口 |
| `task_engine` | 统一状态转换、进度与重试约束 |
| `history` | 撤销前文件状态与冲突检查 |
| `image_processor` / `media_processor` | 引擎无关的请求模型 |
| `duplicate_detector` | 大小初筛与 SHA-256 接口 |
| `feature_access` / `license` / `identity` | 免费策略及未来授权边界 |
| `service_gateway` / `ai_gateway` | 默认关闭的外部能力 |

## 依赖规则

业务模块不能绕过接口访问另一个模块的内部实现。核心文件功能不依赖授权、AI 或在线服务。外部引擎独立进程运行，业务层只依赖引擎 trait。

## 当前非目标

骨架尚未实现 Windows `ReadDirectoryChangesW` 适配器、真实安全移动执行器、异步任务队列、libvips/FFmpeg 进程、隔离区和恢复流程。这些能力不能以接口存在为依据标记为完成。

