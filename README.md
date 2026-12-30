# GitDeck

**GitDeck** 是一款轻量、低内存的**单窗口多项目 Git 桌面客户端**，基于 **Rust + Tauri v2 + TypeScript/React + CodeMirror 6** 构建。

本项目衍生自 [l0ng-ai/openidea](https://github.com/l0ng-ai/openidea)（Apache License 2.0），完整保留了其 Git 模块体验（可视化提交树、提交详情与 Diff 联动、暂存/Changelist、三方合并冲突解决、分支/Tag/Stash/Shelf/Worktree/Rebase/Cherry-pick/Blame/Patch 等），并**物理裁剪了所有非 Git IDE 模块**（LSP、DAP、数据库、HTTP 客户端、终端、插件运行时、AI Agent 等），专门面向 AI 编程时代的轻量 Git 审查与多仓库快速切换。

## 特性

- **单窗口多项目切换**：左侧仓库栏统一管理多个本地 Git 仓库，支持搜索、置顶、拖入添加、最近项目导入，秒级切换。
- **轻量多仓状态预览**：基于 `gix` 只读快速探测分支名、ahead/behind 与脏状态标记，无需同时为所有仓库开启文件监听。
- **完整 Git 体验**：保留 Commit Graph 提交树、Diff 预览与联动、三方合并编辑器、Commit/Staging/Changelists、Branches/Tags/Stashes/Shelf/Worktrees/Rebase/Cherry-pick/Blame/Patch 等完整能力。
- **极低资源占用**：物理剥离非 Git Rust crate 与重型前端依赖，使用系统原生 WebView（无 Electron）。

## 开发与构建

### 环境要求
- Rust（edition 2024，`rustc >= 1.96`）
- Node.js >= 22 + pnpm >= 11

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 启动开发模式（建议加 CARGO_BUILD_JOBS=4 避免占满 CPU）
CARGO_BUILD_JOBS=4 pnpm dev

# 打包发布版桌面应用
CARGO_BUILD_JOBS=4 pnpm build:app
```

## 变更说明（相较于上游 OpenIDEA）

- 物理移除了非 Git 的 40+ 个后端 crates（保留 `ide-core`、`ide-vfs`、`ide-vcs`、`ide-workspace`、`ide-command`）与无关前端模块/重型依赖。
- 新增独立单窗口多项目外壳（`src/git-app/`）及轻量后端 `vcs_peek_repos` 探测命令。
- 品牌重命名为 **GitDeck**（`io.gitdeck.desktop`），使用独立应用配置与图标。

## 开源协议与声明

本项目遵循 [Apache License 2.0](./LICENSE)。版权与第三方资源声明详见 [NOTICE](./NOTICE) 与 [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md)。

> **商标声明**：GitDeck 是一个独立开源衍生项目，与 JetBrains s.r.o. 及 OpenIDEA 官方无任何隶属、背书或赞助关系。`IntelliJ` 与 `IntelliJ IDEA` 是 JetBrains s.r.o. 的注册商标。
