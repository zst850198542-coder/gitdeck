<div align="center">
  <img src="./src/assets/gitdeck-logo.svg" alt="GitDeck Logo" width="84" />
  <h1>GitDeck</h1>
  <p><strong>轻量、低内存的单窗口多项目 Git 桌面客户端</strong></p>
  <p>
    <a href="./README.md">English</a> | <strong>简体中文</strong>
  </p>
</div>

---

**GitDeck** 是一款基于 **Rust + Tauri v2 + TypeScript / React + CodeMirror 6** 构建的轻量独立 Git 桌面客户端。

本项目衍生自 [l0ng-ai/openidea](https://github.com/l0ng-ai/openidea)（Apache License 2.0），完整保留了其 Git 核心体验（可视化提交树、提交详情与 Diff 联动、暂存/Changelist、三方合并冲突解决、分支/Tag/Stash/Shelf/Worktree/Rebase/Cherry-pick/Blame/Patch 等），并**物理裁剪了所有非 Git IDE 模块**（LSP、DAP、数据库、HTTP 客户端、终端、插件运行时、AI Agent 等），面向 AI 编程时代的轻量代码审查与多仓库快速切换。

> **当前状态**：早期测试版（`v0.1.0-rc.1`）。本地 Git 主链路已可用，已知限制见下方[已知限制](#已知限制)。

## 特性

- **单窗口多项目切换**：左侧仓库栏统一管理多个本地 Git 仓库，支持搜索、置顶、拖入文件夹添加与秒级切换。
- **JetBrains 最近项目导入**：自动读取 Windows / macOS / Linux 上的 JetBrains `recentProjects.xml`，识别有效的 Git 仓库根目录并去重导入。
- **轻量多仓状态预览**：通过 `vcs_peek_repos` 基于 `gix` 只读快速探测分支名与脏标记，无需同时为所有仓库开启重型文件监听。
- **完整 Git 体验**：保留 Commit Graph 提交树、Diff 预览与联动编辑、三方合并冲突解决、Commit / Staging / Changelists、Branches / Tags / Stashes / Shelf / Worktrees / Rebase / Cherry-pick / Blame / Patch 等能力。
- **极低资源占用**：基于 Tauri v2 使用系统原生 WebView（无 Electron），物理剥离 40+ 个非 Git 后端 crates 与重型前端依赖。

## 界面截图

> 待 `v0.1.0-rc.1` 实测稳定后，将使用公开/演示仓库截取脱敏截图并放入 `docs/screenshots/`。

## 下载与安装

安装包通过 GitHub Actions 自动发布于 [Releases](https://github.com/zst850198542-coder/gitdeck/releases)：

- **Windows (x64)**：下载 `*_x64-setup.exe`（NSIS 安装包）或 `*_x64_en-US.msi`。
- **macOS (Apple Silicon / Intel)**：下载 `*_aarch64.dmg` 或 `*_x64.dmg`。
- **Linux (x64)**：下载 `*.AppImage`、`*.deb` 或 `*.rpm`。

> **未签名构建提示**：
> - **Windows** 首次打开如遇 SmartScreen 拦截，点击「更多信息 → 仍要运行」。
> - **macOS** 如提示无法验证开发者，可右键打开，或在终端执行：
>   ```bash
>   xattr -cr /Applications/GitDeck.app
>   ```

## 已知限制

- **克隆弹窗暂未接通**：后端 `vcs_clone` / `vcs_clone_background` 命令尚未注册，请先通过文件夹选择、拖拽或 JetBrains 导入添加本地仓库。
- **部分旧 UI 待精简**：Settings 中继承自上游 OpenIDEA 的部分非 Git 分类尚未完全移除。
- **CI 暂跳过全量类型检查**：Release CI 目前通过 `.github/tauri.ci.json` 构建前端产物，暂跳过全量 `tsc --noEmit`（待后续清理遗留旧模块类型）。
- **macOS 构建队列**：GitHub 托管的 `macos-latest` runner 在高峰期可能出现排队超时取消。

## 开发与构建

### 环境要求

- **Rust**（edition 2024，`rustc >= 1.96`）
- **Node.js** `>= 22` + **pnpm** `>= 11`（CI 使用 Node 24 + pnpm 12）
- 对应平台的 Tauri v2 系统依赖（Windows 需 WebView2；macOS 需 Xcode CLT；Linux 需 `webkit2gtk-4.1` 等开发库，详见 `.github/workflows/release.yml`）

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 仅启动 Vite 前端开发服务
pnpm dev

# 启动桌面端开发模式（建议加 CARGO_BUILD_JOBS=4 避免占满 CPU）
CARGO_BUILD_JOBS=4 pnpm dev:app

# 打包发布版桌面应用
CARGO_BUILD_JOBS=4 pnpm build:app
```

## 变更说明（相较于上游 OpenIDEA）

- 物理移除了 40+ 个非 Git 后端 crates（保留 `ide-core`、`ide-vfs`、`ide-vcs`、`ide-workspace`、`ide-command`）与无关前端模块及重型依赖。
- 新增独立单窗口多项目外壳（`src/git-app/`）、轻量后端探测命令 `vcs_peek_repos` 以及 `recent_jetbrains_projects` 导入命令。
- 对打开的仓库开启 `set_execution_allowed(true)`，并统一 `fs_probe` / `fs_entry_kind` 返回结构与 `ide-vfs` 对齐。
- 品牌重命名为 **GitDeck**（`io.gitdeck.desktop`），替换独立图标与跨平台 GitHub Actions Release 工作流。

## 开源协议与声明

本项目遵循 [Apache License 2.0](./LICENSE)。版权与第三方资源声明详见 [NOTICE](./NOTICE) 与 [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md)。

> **商标声明**：GitDeck 是一个独立开源衍生项目，与 JetBrains s.r.o. 及 OpenIDEA 官方无任何隶属、背书或赞助关系。`IntelliJ` 与 `IntelliJ IDEA` 是 JetBrains s.r.o. 的注册商标。
