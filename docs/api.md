# 桌面 API

Tauri command 使用 Rust `snake_case` 命名，序列化到 TypeScript 的字段使用 `camelCase`。错误必须包含可展示原因，不能只返回失败布尔值。

## 已实现

### `workspace_overview`

输入：无。

输出：

```json
{
  "productName": "FilePilot",
  "version": "0.1.0",
  "schemaVersion": 1,
  "logPath": "C:\\Users\\user\\AppData\\Roaming\\app.filepilot.desktop\\logs\\filepilot.log",
  "counts": {
    "monitoredDirectories": 1,
    "activeTasks": 0,
    "completedTasks": 2,
    "recoverableOperations": 3
  }
}
```

此 command 只读取数据库结构版本和工作区统计，不扫描目录或修改文件。

失败时返回 `STORAGE_READ_FAILED`、用户可读说明、技术详情和日志路径。

### `preview_organization`

输入 `{ rootPaths, outputRoot }`。验证所有来源目录的授权，创建并保存统一输出目录，返回 `previewId`、规范化的 `rootPaths`、`outputRoot`、整理项和忽略的临时文件数量。

单次最多选择 20 个来源目录、接受 5000 个文件。符号链接和统一输出目录不会进入预览；输出目录不能与来源目录相同，存在包含关系的来源目录不能同时扫描。

### `add_authorized_directory`

输入 `{ rootPath, includeSubdirectories }`，验证并保存一个来源目录。重复添加同一路径会更新子目录设置，返回目录记录。

### `pick_organization_directories`

输入 `{ allowMultiple }`，在 FilePilot 主窗口上打开 Windows 原生文件夹选择器。来源目录允许多选，输出目录为单选；取消选择返回空数组。需要不同磁盘的目录时，可重复打开选择器并累计添加。

### `organization_settings`

输入为空，返回 `{ outputRoot }`。输出目录在生成预览时保存，下次打开整理页自动恢复。

### `execute_organization`

输入 `{ previewId, itemIds, conflictPolicy }`。`conflictPolicy` 为 `auto_rename`、`skip` 或 `fail`。执行前重新检查所有来源目录授权、输出目录、源路径和文件大小，返回 `taskId` 以及成功、部分完成、失败、跳过数量和逐文件错误。

当前版本在桌面后端顺序执行并逐条保存结果，前端在执行期间等待 command 返回；尚未提供实时进度事件、取消或失败重试。

### `undo_operation`

输入 `{ historyId }`。仅允许撤销已成功且尚未撤销的移动。文件缺失、快照不匹配或原位置被占用时拒绝执行，并另外记录恢复任务。

### 记录查询

- `list_operation_tasks`：返回最近 100 个任务及聚合计数。
- `list_operation_history`：返回最近 200 条逐文件操作记录。
- `list_authorized_directories`：返回已保存的目录授权。
- `remove_authorized_directory`：输入目录记录 `id`，只删除来源目录授权，不删除目录或文件；包含该目录的已有预览会拒绝执行。

上述操作失败时分别返回带错误代码、用户说明、技术详情和日志路径的结构化错误。

### `list_scan_drives`

输入为空，返回固定磁盘、可移动磁盘和网络磁盘。每项包含 `rootPath`、显示名称、类型、总容量和可用容量。

### `scan_files`

输入 `{ driveRoots, findDuplicates, findLargeFiles, duplicateMinSizeMb, largeFileMinSizeMb }`。盘符必须来自当前可用盘符列表，至少选择一种查找模式。

扫描只读取目录、文件元数据和必要的文件内容，不修改或删除文件。相同大小且大于阈值的非空文件才进入 SHA-256 校验，大文件保留大小最高的 100 个，重复结果最多返回 100 组。

返回扫描文件数、总大小、跳过计数、重复组、大文件、警告和 `taskId`。扫描任务使用 `file_scan` 类型，任务摘要保存扫描计数，但不生成文件修改历史。

## 接入规则

目录授权、整理预览、任务查询和撤销 command 复用领域模块，不在 command 函数中实现业务逻辑。文件修改 command 必须返回任务 ID；长任务后续通过事件报告进度。浏览器预览不得模拟桌面任务成功。

