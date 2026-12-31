/**
 * Persistent multi-repository registry for the standalone OpenIDEA Git shell.
 */
import { create } from "zustand";
import { open } from "@tauri-apps/plugin-dialog";
import type { RepoPeek } from "@/bindings";
import { basename, closeProject, openProject, useProject } from "@/platform/project";
import { call, commands, isTauri } from "@/platform/ipc";
import { notifications } from "@/workbench/contributions";

export interface RepoItem {
  path: string;
  name: string;
  pinned: boolean;
  isWorktree?: boolean;
  addedAt: number;
  lastOpenedAt: number;
}

const REPOS_KEY = "gitdeck.repos.v1";
const ACTIVE_KEY = "gitdeck.active.v1";

function normalizePath(raw: string): string {
  const trimmed = raw.trim().replace(/\\/g, "/");
  if (!trimmed) return "";
  if (trimmed === "/") return "/";
  return trimmed.replace(/\/+$/, "");
}

function loadRepos(): RepoItem[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(REPOS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    const seen = new Set<string>();
    const out: RepoItem[] = [];
    for (const item of parsed) {
      if (!item || typeof item.path !== "string") continue;
      const path = normalizePath(item.path);
      if (!path || seen.has(path)) continue;
      seen.add(path);
      out.push({
        path,
        name: typeof item.name === "string" && item.name ? item.name : basename(path) || path,
        pinned: Boolean(item.pinned),
        ...(item.isWorktree ? { isWorktree: true } : {}),
        addedAt: typeof item.addedAt === "number" ? item.addedAt : Date.now(),
        lastOpenedAt: typeof item.lastOpenedAt === "number" ? item.lastOpenedAt : 0,
      });
    }
    return out;
  } catch {
    return [];
  }
}

function saveRepos(repos: RepoItem[]) {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(REPOS_KEY, JSON.stringify(repos));
  } catch {
    // ignore quota errors
  }
}

function loadActivePath(): string | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(ACTIVE_KEY);
    return raw ? normalizePath(raw) : null;
  } catch {
    return null;
  }
}

function saveActivePath(path: string | null) {
  if (typeof localStorage === "undefined") return;
  try {
    if (path) localStorage.setItem(ACTIVE_KEY, path);
    else localStorage.removeItem(ACTIVE_KEY);
  } catch {
    // ignore
  }
}

interface RepoListState {
  repos: RepoItem[];
  summaries: Record<string, RepoPeek>;
  activePath: string | null;
  switching: boolean;
  switchError: string | null;
  refreshingSummaries: boolean;
  sidebarOpen: boolean;
  commitPanelOpen: boolean;
  searchQuery: string;

  setSearchQuery: (query: string) => void;
  toggleSidebar: () => void;
  toggleCommitPanel: () => void;
  setCommitPanelOpen: (open: boolean) => void;
  clearError: () => void;

  addRepos: (paths: string[], options?: { switchToFirst?: boolean; isWorktree?: boolean }) => Promise<number>;
  pickAndAddRepos: () => Promise<void>;
  importRecentProjects: (options?: { silent?: boolean }) => Promise<number>;
  importJetbrainsProjects: () => Promise<number>;
  removeRepo: (path: string) => Promise<void>;
  togglePin: (path: string) => void;
  switchRepo: (path: string) => Promise<void>;
  refreshSummaries: (paths?: string[]) => Promise<void>;
  restoreLastRepo: () => Promise<void>;
}

let peekSeq = 0;

export const useRepoList = create<RepoListState>((set, get) => ({
  repos: loadRepos(),
  summaries: {},
  activePath: loadActivePath(),
  switching: false,
  switchError: null,
  refreshingSummaries: false,
  sidebarOpen: true,
  commitPanelOpen: true,
  searchQuery: "",

  setSearchQuery: (query) => set({ searchQuery: query }),
  toggleSidebar: () => set((s) => ({ sidebarOpen: !s.sidebarOpen })),
  toggleCommitPanel: () => set((s) => ({ commitPanelOpen: !s.commitPanelOpen })),
  setCommitPanelOpen: (open) => set({ commitPanelOpen: open }),
  clearError: () => set({ switchError: null }),

  addRepos: async (rawPaths, options) => {
    const normalized = [...new Set(rawPaths.map(normalizePath).filter(Boolean))];
    if (!normalized.length) return 0;

    const existing = get().repos;
    const known = new Set(existing.map((r) => r.path));
    const now = Date.now();
    const added: RepoItem[] = [];
    for (const path of normalized) {
      if (known.has(path)) continue;
      known.add(path);
      added.push({
        path,
        name: basename(path) || path,
        pinned: false,
        ...(options?.isWorktree ? { isWorktree: true } : {}),
        addedAt: now,
        lastOpenedAt: 0,
      });
    }

    if (added.length) {
      const next = [...added, ...existing];
      saveRepos(next);
      set({ repos: next });
    }

    void get().refreshSummaries(added.length ? added.map((r) => r.path) : normalized);

    const target = added[0]?.path ?? normalized[0];
    if (target && (options?.switchToFirst || !get().activePath)) {
      await get().switchRepo(target);
    }
    return added.length;
  },

  pickAndAddRepos: async () => {
    if (!isTauri()) return;
    try {
      const selected = await open({
        directory: true,
        multiple: true,
        title: "选择 Git 仓库文件夹",
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      await get().addRepos(paths, { switchToFirst: true });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      set({ switchError: `无法打开文件夹选择框：${msg}` });
    }
  },

  importRecentProjects: async (options) => {
    if (!isTauri()) return 0;
    try {
      const [recents, jbRes] = await Promise.all([
        commands.recentProjects().catch(() => []),
        commands.recentJetbrainsProjects().catch(() => ({ status: "ok" as const, data: [] })),
      ]);
      const localPaths = recents.filter((r) => !r.missing && typeof r.path === "string").map((r) => r.path);
      const jbPaths =
        jbRes.status === "ok"
          ? jbRes.data.filter((r) => !r.missing && typeof r.path === "string").map((r) => r.path)
          : [];
      const paths = [...new Set([...localPaths, ...jbPaths].map(normalizePath).filter(Boolean))];
      if (!paths.length) {
        if (!options?.silent) {
          notifications().notify({
            group: "vcs",
            level: "info",
            title: "暂无可导入的最近项目",
            body: "未在 GitDeck 或 JetBrains 最近记录中找到本地 Git 仓库，请点击「+」手动添加。",
            userInitiated: true,
          });
        }
        return 0;
      }
      const added = await get().addRepos(paths, { switchToFirst: !get().activePath });
      if (!options?.silent) {
        notifications().notify({
          group: "vcs",
          level: "info",
          title: added > 0 ? `已导入 ${added} 个最近项目` : "没有新的最近项目",
          body:
            added > 0
              ? `已扫描 GitDeck (${localPaths.length}) 与 JetBrains (${jbPaths.length}) 的最近 Git 仓库。`
              : `共发现 ${paths.length} 个最近项目，均已在列表中。`,
          userInitiated: true,
        });
      }
      return added;
    } catch (e) {
      set({ switchError: e instanceof Error ? e.message : String(e) });
      return 0;
    }
  },

  importJetbrainsProjects: async () => {
    if (!isTauri()) return 0;
    try {
      const items = await call(commands.recentJetbrainsProjects());
      const paths = items.filter((r) => !r.missing && typeof r.path === "string").map((r) => r.path);
      if (!paths.length) {
        notifications().notify({
          group: "vcs",
          level: "info",
          title: "未找到 JetBrains 最近 Git 项目",
          body: "未在本机 JetBrains 配置的 recentProjects.xml 中发现存在的 Git 仓库。",
          userInitiated: true,
        });
        return 0;
      }
      const added = await get().addRepos(paths, { switchToFirst: !get().activePath });
      notifications().notify({
        group: "vcs",
        level: "info",
        title: added > 0 ? `已从 JetBrains 导入 ${added} 个项目` : "没有新的 JetBrains 项目",
        body:
          added > 0
            ? `共识别到 ${paths.length} 个存在的 Git 仓库。`
            : `JetBrains 的 ${paths.length} 个 Git 仓库均已在列表中。`,
        userInitiated: true,
      });
      return added;
    } catch (e) {
      set({ switchError: e instanceof Error ? e.message : String(e) });
      return 0;
    }
  },

  removeRepo: async (rawPath) => {
    const path = normalizePath(rawPath);
    const { repos, activePath, summaries } = get();
    const next = repos.filter((r) => r.path !== path);
    const nextSummaries = { ...summaries };
    delete nextSummaries[path];
    saveRepos(next);
    set({ repos: next, summaries: nextSummaries });

    if (activePath === path) {
      const nextTarget = sortRepos(next)[0]?.path;
      if (nextTarget) {
        await get().switchRepo(nextTarget);
      } else {
        saveActivePath(null);
        set({ activePath: null, switchError: null });
        if (isTauri()) {
          await closeProject().catch(() => undefined);
        }
      }
    }
  },

  togglePin: (rawPath) => {
    const path = normalizePath(rawPath);
    const next = get().repos.map((r) => (r.path === path ? { ...r, pinned: !r.pinned } : r));
    saveRepos(next);
    set({ repos: next });
  },

  switchRepo: async (rawPath) => {
    const path = normalizePath(rawPath);
    if (!path) return;
    const currentRoot = useProject.getState().project?.root;
    if (currentRoot && normalizePath(currentRoot) === path && get().activePath === path) {
      return;
    }

    set({ switching: true, switchError: null });
    try {
      if (isTauri()) {
        await openProject(path);
      }
      const now = Date.now();
      const exists = get().repos.some((r) => r.path === path);
      const next = exists
        ? get().repos.map((r) => (r.path === path ? { ...r, lastOpenedAt: now } : r))
        : [
            {
              path,
              name: basename(path) || path,
              pinned: false,
              addedAt: now,
              lastOpenedAt: now,
            },
            ...get().repos,
          ];
      saveRepos(next);
      saveActivePath(path);
      set({ repos: next, activePath: path, switchError: null });
      void get().refreshSummaries([path]);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      // 忽略用户取消信任弹窗等主动取消
      if (!/cancelled/i.test(msg)) {
        set({ switchError: msg });
      }
    } finally {
      set({ switching: false });
    }
  },

  refreshSummaries: async (paths) => {
    if (!isTauri()) return;
    const targets = paths ? [...new Set(paths.map(normalizePath).filter(Boolean))] : get().repos.map((r) => r.path);
    if (!targets.length) return;
    const seq = ++peekSeq;
    set({ refreshingSummaries: true });
    try {
      const peeks = await call(commands.vcsPeekRepos(targets));
      set((s) => {
        const merged = { ...s.summaries };
        for (const p of peeks) {
          merged[normalizePath(p.path)] = p;
        }
        return { summaries: merged };
      });
    } catch (e) {
      console.warn("vcsPeekRepos failed", e);
    } finally {
      if (seq === peekSeq) set({ refreshingSummaries: false });
    }
  },

  restoreLastRepo: async () => {
    const { repos, activePath } = get();
    if (!isTauri()) return;
    if (repos.length === 0) {
      // 首次打开时如果还没有仓库列表，自动把本地最近项目拉进来方便直接上手
      await get().importRecentProjects({ silent: true });
      return;
    }
    void get().refreshSummaries();
    const target =
      (activePath && repos.some((r) => r.path === activePath) ? activePath : null) ?? sortRepos(repos)[0]?.path ?? null;
    if (target) {
      await get().switchRepo(target);
    }
  },
}));

export function sortRepos(repos: readonly RepoItem[]): RepoItem[] {
  return [...repos].sort((a, b) => {
    if (a.pinned !== b.pinned) return a.pinned ? -1 : 1;
    if (a.lastOpenedAt !== b.lastOpenedAt) return b.lastOpenedAt - a.lastOpenedAt;
    return b.addedAt - a.addedAt;
  });
}
