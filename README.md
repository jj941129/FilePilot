# FilePilot

FilePilot is a Windows-first, locally-run open-source tool for automatic file management and processing. Built with **Tauri 2 + Rust + React + TypeScript + SQLite**, it tracks and controls file organization, image/audio/video processing, and duplicate file detection, with safe recovery support.
> This is a functional development build. It already supports real file sorting, directory monitoring, and duplicate file cleanup workflows, but it is not yet a stable release. The custom rule editor and media processing engine are not integrated yet.

![FilePilot UI](./screenshots/777.png)
## Download & Usage
Go to the **Releases** page of this repository to get the latest version. The standard installer and portable build provide identical features; you only need one of them.
- **Standard installer**: Recommended for most users. It adds a Start Menu entry, uninstall entry, and supports in-place upgrades.
- **Portable build**: Run directly after download, suitable for temporary use. Replace the executable manually to upgrade.

The built application requires **Windows 10/11 x64** and the **Microsoft Edge WebView2 runtime**. WebView2 is usually preinstalled on Windows 11. End users do not need Node.js, Rust, Visual Studio, or SQLite.

Portable does not mean stateless. Your folder preferences, task history, and SQLite database are saved inside the Windows user application data folder so settings persist after restarts.

## Current Status
- Rust workspace, Tauri 2 desktop shell, and responsive React UI are ready.
- First version of SQLite migrations for directories, rules, tasks, history, backups, retries, and duplicate groups.
- Add multiple source folders from different drives via native Windows selection; folders can be toggled, removed, and their subdirectory settings saved.
- One unified output directory can be saved. Files are sorted into `Documents`, `Images`, `Videos`, `Audio`, `Archives`, and `Other`.
- Three conflict strategies are available: auto-rename, skip, and overwrite-fail. One task can handle multiple source directories.
- Existing folders inside source roots are moved as whole units into the output root without breaking their internal structure.
- Persistent auto-sort toggle: when enabled, monitored directories are automatically sorted after new files stabilize; disabling stops future automatic jobs.
- Windows-safe move protection, cross-volume SHA‑256 verification, per-file task logs, operation history, and safe undo.
- Operation center and history panel to view tasks, failure reasons and file paths. The dashboard shows real statistics loaded from SQLite.
- Dashboard displays recent tasks and actions, with links to the full operation center and history.
- Scan selected fixed, removable or network drives for duplicate files and large files.
- Scan settings and results are paginated; ongoing scans can be stopped from the result page or operation center.
- Duplicates are filtered by size first, then confirmed by SHA‑256. The largest files are listed for the top 100 entries. Scanning is read-only and will not delete files automatically.
- Scanning can be interrupted at any time. Users may open containing folders from results, select multiple files and send them to the Windows Recycle Bin after confirmation.
- Module interfaces defined for libvips, FFmpeg, file watchers, licensing, AI and online services.
- File logging with log rotation, startup error dialogs, and structured frontend error messages.
- Local features in the first release are free: no login, activation, or online validation required.
- The settings page can toggle automatic startup for the current Windows user without administrator privileges.

Image, video and audio files are only sorted normally at this stage. Compression, transcoding, resizing or content analysis are not implemented. A maximum of 20 source directories and 5000 files are accepted in one run. Symbolic links, temporary files and the configured output directory are skipped by default. Source directories with inclusion relationships cannot be selected together to avoid duplicate processing.

Duplicate and large-file scans traverse the selected drives. Unreadable items are skipped with warnings. Zero-byte files do not count as duplicates; symbolic links are not followed. Up to 100 duplicate groups and 100 large files are shown.

## Local Development
Prerequisites:
- Node.js 20.19 or newer, npm 10 or newer.
- Stable Rust toolchain with `rustfmt` and `clippy` components from Rustup.
- Microsoft Visual Studio 2022 Build Tools with the “Desktop development with C++” workload, including MSVC x64 tools and the Windows SDK.
- WebView2 for Windows desktop runtime. Full Tauri prerequisites are available in the official documentation.

On Windows, you may run:
```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1
```
This script installs missing Rust, C++ Build Tools, VS Code and WebView2. Microsoft installers verify digital signatures; administrator prompts require your confirmation.

```powershell
npm.cmd ci
npm.cmd run dev:web
```
The browser preview renders the UI only and does not connect to the local database. Start the desktop app:
```powershell
npm.cmd run dev
```
For automated tests or portable runs, set `FILEPILOT_DATA_DIR` to override the storage path. If unset, the standard Windows application data directory is used.

Build a debug executable without an installer bundle:
```powershell
npm.cmd exec --workspace @filepilot/desktop -- tauri build --debug --no-bundle
```
The executable will be at `target/debug/filepilot-desktop.exe`.

Common checks:
```powershell
npm.cmd run typecheck
npm.cmd run build
cargo test --workspace
npm.cmd run check
```
If `cl.exe` cannot be found, use the **x64 Native Tools Command Prompt for VS 2022** and navigate into the project folder.

## Build Release Artifacts
Run the following inside the MSVC x64 developer terminal to build the Chinese NSIS installer:
```powershell
npm.cmd run build:installer
```
The installer bundle is placed in `target/release/bundle/nsis/`. The first build downloads Tauri packaging resources from official sources.

Build only the portable release executable:
```powershell
npm.cmd exec --workspace @filepilot/desktop -- tauri build --no-bundle
```
The executable will be at `target/release/filepilot-desktop.exe`. Maintainer release steps are documented in `docs/releasing.md`.

## Repository Structure
```text
apps/desktop/          Tauri desktop shell and React frontend
crates/                Rust modules separated by domain
engines/               Adapter documentation for external image and media engines
docs/                  Architecture, security, database and API documentation
tests/                 Future integration tests, fixtures and performance tests
```

## Non-Negotiable Safety Rules
1. The tool only accesses directories explicitly approved by the user.
2. No silent overwrites or permanent deletions by default. Source files are never removed unless their integrity is known.
3. All real file modifications must go through `safe_file_ops`. All long-running tasks must enter the unified task system.
4. Important actions are logged in history. Undo validates file changes, path conflicts, backups and active tasks.
5. AI may only propose actions and cannot manipulate files directly. Sending data to external services requires explicit user consent.

Requirements baseline is in `docs/design/FilePilot项目总设计文档_V1.0.docx`. Implementation boundaries are described in `docs/architecture.md` and `docs/file_safety.md`. Early concept drafts live in `docs/design/`; they contain planned features and are not binding promises or screenshots of the current version.

## Open Source Contributions
Please read `CONTRIBUTING.md` before submitting changes. This project is released under the MIT License. Licenses and distribution obligations for third-party engines and codecs must be reviewed separately before shipping their binaries.

中文版
FilePilot 是一个 Windows 优先、本地运行的开源文件自动管理与处理工具。项目采用 **Tauri 2 + Rust + React + TypeScript + SQLite**，目标是让文件整理、图片与音视频处理、重复文件检测都可追踪、可控制、可恢复。

> 当前是可运行的开发版，已打通真实文件整理、自动监控和重复文件清理闭环，但还不是稳定发行版。自定义规则编辑器和媒体处理引擎尚未接入。
> 
![FilePilot 界面](./screenshots/666.png)

## 下载与使用

打开本仓库的 **Releases** 页面，下载最新版本。标准安装版和免安装版功能相同，任选其一，不需要同时下载。

- **标准安装版**：适合大多数用户，提供开始菜单入口、卸载入口和覆盖升级流程。
- **免安装版**：下载后双击即可运行，适合临时使用；升级时手动替换可执行文件。

运行成品只需要 **Windows 10/11 x64** 和 **Microsoft Edge WebView2 运行时**。Windows 11 通常已自带 WebView2；普通用户不需要安装 Node.js、Rust、Visual Studio 或 SQLite。

免安装不等于不保存数据。目录设置、任务历史和 SQLite 数据库会保存在当前 Windows 用户的应用数据目录，以便重启后继续使用。

## 当前进度

- 已建立 Rust workspace、Tauri 2 桌面壳和 React 响应式界面。
- 已实现 SQLite 首版 Migration，包含目录、规则、任务、历史、备份、重试和重复分组表。
- 已支持通过 Windows 原生窗口多选或反复添加不同磁盘的来源目录，也可勾选、移除目录并保存子目录设置。
- 已支持设置并记住一个统一输出目录，按类型整理到 `Documents`、`Images`、`Videos`、`Audio`、`Archives` 和 `Other`。
- 已支持自动编号、跳过和失败三种同名冲突策略，一次任务可处理多个来源目录。
- 根目录中的已有文件夹保持内部结构并整体移动到输出根目录，不会拆分子目录中的文件。
- 已提供持久化自动整理开关；开启后监控所有已添加目录，待新增项目稳定后自动整理，关闭后仅停止后续自动任务。
- 已实现 Windows 防覆盖移动、跨卷 SHA-256 校验、逐文件任务记录、操作历史和安全撤销。
- 操作中心与历史窗口可查询任务、失败原因和文件路径，首页统计来自真实 SQLite 记录。
- 总览首屏展示最近任务和最近操作，并可跳转到完整操作中心与历史记录。
- 已支持勾选多个固定、可移动或网络盘符，一次扫描重复文件与大文件。
- 扫描设置与结果分页展示，扫描进行中可在结果页或操作中心停止。
- 重复文件先按大小筛选，再通过 SHA-256 确认；大文件按大小展示前 100 个，扫描只读且不自动删除。
- 扫描支持随时停止；结果可逐项打开所在文件夹，也可勾选多个文件并经确认后移入 Windows 回收站。
- 已定义 libvips、FFmpeg、文件监控、授权、AI 与在线服务的模块接口。
- 已加入文件日志、日志轮转、启动错误对话框和前端结构化错误提示。
- 首版本地功能采用免费访问策略，无登录、激活或联网验证。
- 设置页可为当前 Windows 用户开启或关闭开机自动启动，无需管理员权限。

图片、视频和音频文件目前只参与普通文件分类，不会进行压缩、转码、尺寸调整或内容分析。单次最多选择 20 个来源目录、接受 5000 个文件；默认跳过符号链接、临时文件和统一输出目录。存在包含关系的来源目录不能同时选择，以免重复处理。

重复文件与大文件扫描会遍历所选盘符，无法读取的项目会跳过并显示警告。零字节文件不参与重复判断，符号链接不跟随；重复结果最多显示 100 组，大文件最多显示 100 个。

## 本地开发

前置要求：

- Node.js 20.19 或更新版本，npm 10 或更新版本。
- Rust stable 工具链，以及 Rustup 的 `rustfmt`、`clippy` 组件。
- Microsoft Visual Studio 2022 Build Tools 的“使用 C++ 的桌面开发”工作负载，包括 MSVC x64 工具和 Windows SDK。
- Windows 桌面运行需要 WebView2；完整 Tauri  prerequisites 见官方文档。

Windows 也可以运行 `powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1`，脚本只安装缺少的 Rust、C++ Build Tools、VS Code 和 WebView2，Microsoft 安装程序会先验证数字签名，管理员安装步骤需要确认 UAC。

```powershell
npm.cmd ci
npm.cmd run dev:web
```

浏览器预览只展示界面，不连接本地数据库。启动桌面应用：

```powershell
npm.cmd run dev
```

自动化测试或便携运行可设置 `FILEPILOT_DATA_DIR` 指定数据目录；未设置时仍使用系统标准应用数据目录。

只生成桌面调试版可执行文件、不制作安装包：

```powershell
npm.cmd exec --workspace @filepilot/desktop -- tauri build --debug --no-bundle
```

生成文件位于 `target/debug/filepilot-desktop.exe`。

常用检查：

```powershell
npm.cmd run typecheck
npm.cmd run build
cargo test --workspace
npm.cmd run check
```

如果出现 `failed to find tool "cl.exe"`，请改用开始菜单中的 **x64 Native Tools Command Prompt for VS 2022**，再进入项目目录执行命令。

## 构建发布文件

在上述 MSVC x64 开发终端中构建中文 NSIS 标准安装版：

```powershell
npm.cmd run build:installer
```

安装包位于 `target/release/bundle/nsis/`。首次构建需要从官方来源下载 Tauri 打包工具。

只构建免安装正式版：

```powershell
npm.cmd exec --workspace @filepilot/desktop -- tauri build --no-bundle
```

可执行文件位于 `target/release/filepilot-desktop.exe`。维护者发布步骤见 `docs/releasing.md`。

## 目录

```text
apps/desktop/          Tauri 桌面壳与 React 前端
crates/                按领域拆分的 Rust 模块
engines/               外部图片与媒体引擎适配层说明
docs/                  架构、安全、数据库与 API 文档
tests/                 后续集成、夹具与性能测试
```

## 不可突破的安全约束

1. 只访问用户明确授权的目录。
2. 默认不覆盖、不永久删除，不在源文件完整性未知时删除源文件。
3. 所有真实文件修改必须经过 `safe_file_ops`，所有耗时任务必须进入统一任务系统。
4. 重要操作写入历史，撤销前检查文件变化、路径冲突、备份和活动任务。
5. AI 只能提出方案，不能直接操作文件；外部数据发送需要明确授权。

需求基准见 `docs/design/FilePilot项目总设计文档_V1.0.docx`，实现边界见 `docs/architecture.md` 和 `docs/file_safety.md`。早期界面概念稿位于 `docs/design/`，其中包含尚未实现的规划功能，不能视为当前版本截图或功能承诺。

## 开源贡献

提交前请阅读 `CONTRIBUTING.md`。项目采用 MIT License，第三方引擎及编解码器的许可证和分发义务需要在引入二进制文件前单独核查。
