# GitDeck TODO Plan

> 轻量单窗口多项目 Git 桌面客户端后续演进与瘦身计划（基线：`v0.1.0-rc.1` / `a3a34bb`）。

## P0：Windows / macOS 实测验收（当前）

- [ ] 在 Windows 卸载旧包后安装最新 `v0.1.0-rc.1`（`a3a34bb`），逐项验证：
  - [ ] 透明背景新图标（`.exe` / 安装包 / 任务栏 / 桌面快捷方式）
  - [ ] `pull` / `push` 正常且右下角有进度条
  - [ ] 加密环境下 Commit 面板不再误报未修改文件（`cli_status` 默认 `true`）
  - [ ] 本地 Commit / 切分支 / 外部改文件后，Log 树与 Commit 面板自动刷新（`ide://event`）
  - [ ] Commit 框双击本地修改文件打开 Diff 对比正常
  - [ ] Worktrees 右键 `Open in GitDeck` 与 `Show in File Manager` 正常
  - [ ] Rollback（含 submodule 与删除未跟踪文件）、Delete、多仓 Update Project、Shelf 批恢复正常
- [ ] 用公开/演示仓库截取 2～3 张脱敏截图（主界面三栏 + Commit Graph、双击 Diff 对比），存入 `docs/screenshots/` 并挂入 `README.md` / `README.zh-CN.md`。

## P1：高频功能补齐与体验打磨

- [x] 接通克隆仓库功能（已注册 `vcs_clone` / `vcs_clone_background` 后端命令）。
- [ ] 确认并按需补齐 `src/features/vcs/` 下其他真实 Git 缺失命令（如 `vcs_apply_mapped_patch`、`vcs_rebase_with_editor`、`vcs_block_history*`、`vcs_backend_changelists*` 等）。
- [x] 左侧仓库栏优化：通过 Worktrees 打开的条目显示 `WT` 小角标。
- [x] 排查 `Commit Checks` 选项：在 `runCommitModifications` 中防护已裁剪的 LSP/Formatter 调用（避免勾上后报错）。

## P2：前端深度瘦身与恢复 TypeScript 门禁（彻底杜绝裁剪漏命令）

- [ ] 清理 `src/editor/` 中未使用的非 Git 目录（`lsp/`、`refactor/`、`navigation/`、`structure/`、`templateResolution.ts` 等，当前 1,133 文件 / 11.62 MB；需先抽离 `MergeEditor` 与 `editor/core` 共用的 `popupStore`、`positions`、`diagnostics`、`theme`）。
- [ ] 清理 `src/features/vcs/` 中非 Git 代码（`perforce.tsx` 已删除；剩余 18 个 `svn*.tsx` 与 `actions.tsx`/`GitLog.tsx`/`CommitView.tsx`/`clone.tsx`/`ops.ts` 耦合，需专项剥离）。
- [x] 精简 `src/features/settings/`，左侧只保留 Behavior / Keymap / Version Control (Git)，隐藏 `vcs.svn` 及非 Git 分类。
- [x] 语言包瘦身：`src/platform/locales/` 仅保留 `zh`（简体）+ `en`（英文），移除其余 9 种语言以缩小前端产物与构建耗时。
- [ ] 修复剩余 `tsc --noEmit` 类型错误，移除 `.github/tauri.ci.json` 对 `tsc` 的绕过，重新把类型检查接回 Release CI 门禁。

## P3：CI 与工程收尾

- [ ] 视 GitHub Actions `macos-latest` runner 容量情况，补跑并发布完整的 `v0.1.0-rc.2` / `v0.1.0` 四平台安装包（Win x64 / macOS ARM64 / macOS x64 / Linux x64）。
- [x] 升级 `.github/workflows/release.yml` 中 `checkout` 与 `setup-node` 至 `@v7`（Node 24）。
- [ ] 清理 `gitdeck` 与 Windows 打包机环境中的历史临时文件（如 `fix-winsdk.ps1` 按需保留或归档）。
