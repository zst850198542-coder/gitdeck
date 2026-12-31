<div align="center">
  <img src="./src/assets/gitdeck-logo.svg" alt="GitDeck Logo" width="84" />
  <h1>GitDeck</h1>
  <p><strong>Lightweight, low-memory single-window multi-repository Git desktop client</strong></p>
  <p>
    <strong>English</strong> | <a href="./README.zh-CN.md">简体中文</a>
  </p>
</div>

---

**GitDeck** is a lightweight standalone Git desktop client built with **Rust + Tauri v2 + TypeScript / React + CodeMirror 6**.

It is derived from [l0ng-ai/openidea](https://github.com/l0ng-ai/openidea) (Apache License 2.0). It keeps OpenIDEA's Git experience (Commit Graph, commit details and linked Diff, staging & changelists, three-way merge editor, branches, tags, stashes, shelf, worktrees, rebase, cherry-pick, blame, patches, etc.) while **physically removing non-Git IDE modules** (LSP, DAP, database tools, HTTP client, terminal, plugin runtime, AI agents, etc.) — built for fast multi-repo review and switching in the AI-coding era.

> **Status**: Early preview (`v0.1.0-rc.1`). Core local Git workflows are usable; see [Known Limitations](#known-limitations) below.

## Features

- **Single-window multi-repository switching**: Manage multiple local Git repositories from the left sidebar with search, pinning, drag-and-drop folder adding, and quick switching.
- **JetBrains recent projects import**: Reads JetBrains `recentProjects.xml` on Windows, macOS, and Linux, automatically discovers valid Git repository roots, and imports them with deduplication.
- **Lightweight multi-repo status peek**: Uses `gix` via `vcs_peek_repos` to quickly inspect branch names and dirty markers across repositories without keeping heavy file watchers active for every repo.
- **Full Git workflow**: Commit Graph, Diff preview & linked diff editor, three-way merge conflict resolution, Commit / Staging / Changelists, Branches / Tags / Stashes / Shelf / Worktrees / Rebase / Cherry-pick / Blame / Patch.
- **Low resource footprint**: Ships with native system WebView via Tauri v2 (no Electron) and strips 40+ non-Git backend crates and heavy frontend dependencies.

## Screenshots

> Desensitized screenshots using public/demo repositories will be added under `docs/screenshots/` once `v0.1.0-rc.1` finishes verification.

## Download & Installation

Prebuilt installers are published via GitHub Actions on [Releases](https://github.com/zst850198542-coder/gitdeck/releases):

- **Windows (x64)**: Download `*_x64-setup.exe` (NSIS) or `*_x64_en-US.msi`.
- **macOS (Apple Silicon / Intel)**: Download `*_aarch64.dmg` or `*_x64.dmg`.
- **Linux (x64)**: Download `*.AppImage`, `*.deb`, or `*.rpm`.

> **Unsigned builds note**:
> - On **Windows**, click *More info → Run anyway* if SmartScreen prompts.
> - On **macOS**, if Gatekeeper blocks launching, right-click to open or run:
>   ```bash
>   xattr -cr /Applications/GitDeck.app
>   ```

## Known Limitations

- **Clone dialog not wired yet**: `vcs_clone` / `vcs_clone_background` backend commands are not yet registered; add existing local repositories via folder picker, drag-and-drop, or JetBrains import.
- **Legacy UI cleanup in progress**: Some non-Git settings categories inherited from OpenIDEA have not been fully removed yet.
- **Typecheck debt in CI**: Release CI currently builds the frontend bundle via `.github/tauri.ci.json` while skipping full `tsc --noEmit` until remaining unused upstream module types are trimmed.
- **macOS Release CI availability**: GitHub-hosted `macos-latest` runners may occasionally time out in queue due to runner capacity constraints.

## Development & Build

### Prerequisites

- **Rust** (edition 2024, `rustc >= 1.96`)
- **Node.js** `>= 22` and **pnpm** `>= 11` (CI uses Node 24 + pnpm 12)
- Platform Tauri v2 prerequisites (WebView2 on Windows; Xcode CLT on macOS; `webkit2gtk-4.1` dev libraries on Linux — see `.github/workflows/release.yml`)

### Common Commands

```bash
# Install frontend dependencies
pnpm install

# Start frontend Vite dev server only
pnpm dev

# Start full desktop app in dev mode (CARGO_BUILD_JOBS=4 recommended)
CARGO_BUILD_JOBS=4 pnpm dev:app

# Build production desktop installers
CARGO_BUILD_JOBS=4 pnpm build:app
```

## Changes vs. Upstream OpenIDEA

- Physically removed 40+ non-Git backend crates (keeping `ide-core`, `ide-vfs`, `ide-vcs`, `ide-workspace`, and `ide-command`) along with unrelated frontend features and heavy dependencies.
- Added standalone single-window multi-repository shell (`src/git-app/`), lightweight `vcs_peek_repos` backend command, and `recent_jetbrains_projects` importer.
- Enabled trusted execution (`set_execution_allowed(true)`) for repositories opened in GitDeck and aligned `fs_probe` / `fs_entry_kind` IPC responses with `ide-vfs`.
- Rebranded to **GitDeck** (`io.gitdeck.desktop`) with standalone application metadata, icons, and cross-platform GitHub Actions release workflow.

## License & Notice

Licensed under the [Apache License 2.0](./LICENSE). See [NOTICE](./NOTICE) and [THIRD_PARTY_LICENSES.md](./THIRD_PARTY_LICENSES.md) for attribution and third-party notices.

> **Trademark Notice**: GitDeck is an independent open-source derivative project and is not affiliated with, endorsed by, or sponsored by JetBrains s.r.o. or the OpenIDEA project. `IntelliJ` and `IntelliJ IDEA` are registered trademarks of JetBrains s.r.o.
