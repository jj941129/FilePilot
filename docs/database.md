# 数据库

SQLite 由 `filepilot-storage` 统一管理。连接启用外键、WAL 和 5 秒 busy timeout，Migration 在事务中执行并更新 `PRAGMA user_version`。遇到比当前程序更新的结构版本时拒绝打开，避免旧程序破坏新数据。

## Migration 1

- `app_settings`：本地 JSON 设置。
- `monitored_directories`：授权根目录、递归开关、排除路径和优先级。
- `organization_rules`：有序规则及序列化配置。
- `tasks` / `task_items`：父子任务、进度、错误和重试。
- `operation_history`：操作路径、快照、状态、错误和撤销信息。
- `file_backups`：备份位置、SHA-256、大小和到期时间。
- `retry_queue`：下一次重试时间和最后错误。
- `duplicate_groups` / `duplicate_members`：完全重复分组和用户保留选择。

首版不提前创建授权、账号或 AI 配置表。后续 Migration 必须递增、可重复执行启动流程，并为升级和异常中断添加测试。数据库备份与文件备份是不同机制，不能混用。

