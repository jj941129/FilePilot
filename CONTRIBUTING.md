# 参与 FilePilot

## 开发原则

- 保持模块化单体，不引入微服务或跨模块内部实现依赖。
- 新文件修改能力必须接入安全操作引擎、任务状态和历史记录，不能只在 UI 中直接调用文件系统。
- 优先编写可测试的纯领域逻辑，再接入 Windows、libvips 或 FFmpeg 适配器。
- 首版不要求账号、激活或网络，不实现与未来商业化无关的服务端系统。
- 对尚未实现的能力明确标注，不使用假进度或静默成功。

## 提交流程

1. 创建聚焦的小改动，并同步更新相关文档。
2. Rust 代码运行 `cargo fmt --all` 和 `cargo test --workspace`。
3. 前端运行 `npm run typecheck` 和 `npm run build`。
4. 文件安全、任务状态、撤销和 Migration 变更必须添加测试。
5. 不提交真实用户文件、数据库、授权私钥、激活码或外部引擎秘密。

## 模块归属

- `core` 只放稳定的跨领域类型，不承载业务规则。
- `storage` 统一负责 SQLite 连接与 Migration，业务模块不自行创建数据库。
- `safe_file_ops` 是真实文件修改的唯一入口。
- `task_engine` 负责状态约束，具体执行器负责领域工作。
- `feature_access`、`license`、`identity` 与业务处理保持解耦。

新增外部依赖前，请确认维护状态、许可证、二进制体积和 Windows 分发要求。

