# 发布 FilePilot

本文面向维护者，以 `v0.1.0` 为例。安装包不应提交到 Git 源码历史，而应作为 GitHub Release 附件发布。

## 1. 发布前检查

在 Windows 的 **x64 Native Tools Command Prompt for VS 2022** 中进入项目根目录，然后运行：

```powershell
npm.cmd ci
npm.cmd run typecheck
npm.cmd run build
cargo test --workspace
npm.cmd run check
```

确认 `Cargo.toml`、`package.json` 和 `apps/desktop/src-tauri/tauri.conf.json` 中的版本号一致。

## 2. 构建成品

构建中文 NSIS 标准安装版：

```powershell
npm.cmd run build:installer
```

安装包位于：

```text
target/release/bundle/nsis/FilePilot_0.1.0_x64-setup.exe
```

构建免安装正式版：

```powershell
npm.cmd exec --workspace @filepilot/desktop -- tauri build --no-bundle
```

免安装程序位于 `target/release/filepilot-desktop.exe`。

## 3. 验证并计算校验值

在不包含开发环境的 Windows 10 或 Windows 11 电脑上分别验证安装版和免安装版。至少检查启动、目录设置、文件整理、历史记录、重复文件扫描和撤销。测试时使用专门的测试文件，不使用真实重要资料。

```powershell
Get-FileHash .\target\release\bundle\nsis\FilePilot_0.1.0_x64-setup.exe -Algorithm SHA256
Get-FileHash .\target\release\filepilot-desktop.exe -Algorithm SHA256
```

## 4. 创建 GitHub Release

提交并推送源码后，创建并推送版本标签：

```powershell
git tag -a v0.1.0 -m "FilePilot v0.1.0"
git push origin main
git push origin v0.1.0
```

在 GitHub 仓库中打开 **Releases** → **Draft a new release**：

1. 选择 `v0.1.0` 标签，标题填写 `FilePilot v0.1.0`。
2. 上传 NSIS 安装版；免安装版可作为可选附件。
3. 在说明中写明 WebView2 要求、已实现功能、当前限制和 SHA-256 校验值。
4. 当前版本建议勾选 **Set as a pre-release**。
5. 检查无误后点击 **Publish release**。

## 首个版本说明模板

```text
FilePilot 的首个公开开发版本。

已实现：文件自动整理、目录监控、任务与历史记录、安全撤销、重复文件与大文件扫描、开机启动设置。

当前限制：自定义规则编辑器和图片、音频、视频处理引擎尚未接入。本版本仍属于预发布版本，请在重要文件上使用前做好备份。

运行要求：Windows 10/11 x64，Microsoft Edge WebView2。安装版与免安装版功能相同，任选其一。
```
