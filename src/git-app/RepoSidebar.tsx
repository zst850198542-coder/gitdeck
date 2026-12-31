import { useMemo } from "react";
import clsx from "clsx";
import { executeAction } from "@/platform/actions";
import { Button, Icon, IconButton, Input } from "@/ui";
import { ProjectAvatar } from "@/workbench/ProjectBadge";
import { tabColorOverride, tabColorVars } from "@/workbench/tabColors";
import { sortRepos, useRepoList, type RepoItem } from "./repoListStore";
import styles from "./GitAppShell.module.css";

function RepoRow({ item, active }: { item: RepoItem; active: boolean }) {
  const summary = useRepoList((s) => s.summaries[item.path]);
  const switchRepo = useRepoList((s) => s.switchRepo);
  const togglePin = useRepoList((s) => s.togglePin);
  const removeRepo = useRepoList((s) => s.removeRepo);

  const missing = summary && !summary.exists;
  const notGit = summary && summary.exists && !summary.isGit;

  return (
    <div
      role="button"
      tabIndex={0}
      className={clsx(styles.repoRow, active && styles.repoRowActive, missing && styles.repoRowMissing)}
      title={item.path}
      onClick={() => void switchRepo(item.path)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          void switchRepo(item.path);
        }
      }}
    >
      <span
        className={styles.avatar}
        style={tabColorVars(item.name, tabColorOverride(item.path))}
        aria-hidden="true"
      >
        <ProjectAvatar name={item.name} root={item.path} />
      </span>
      <div className={styles.repoMeta}>
        <div className={styles.repoNameRow}>
          <span className={styles.repoName}>{item.name}</span>
          {item.isWorktree && (
            <span className={styles.worktreeBadge} title="Git Worktree">
              WT
            </span>
          )}
        </div>
        <div className={styles.repoSub}>
          {missing ? (
            <span>目录不存在</span>
          ) : notGit ? (
            <span>非 Git 仓库</span>
          ) : summary ? (
            <>
              {summary.dirty && <span className={styles.dirtyDot} title="有未提交改动" />}
              <span className={styles.branchPill}>
                <Icon name="branch" size={11} />
                <span>{summary.branch ?? "HEAD"}</span>
              </span>
              {(summary.ahead > 0 || summary.behind > 0) && (
                <span className={styles.aheadBehind}>
                  {summary.ahead > 0 ? `↑${summary.ahead}` : ""}
                  {summary.behind > 0 ? `↓${summary.behind}` : ""}
                </span>
              )}
            </>
          ) : (
            <span>读取状态中…</span>
          )}
        </div>
      </div>

      <div className={styles.rowActions} onClick={(e) => e.stopPropagation()}>
        <button
          type="button"
          className={styles.rowActionBtn}
          title={item.pinned ? "取消置顶" : "置顶"}
          onClick={() => togglePin(item.path)}
        >
          <Icon name="pin" size={12} />
        </button>
        <button
          type="button"
          className={styles.rowActionBtn}
          title="从列表移除"
          onClick={() => void removeRepo(item.path)}
        >
          <Icon name="close" size={12} />
        </button>
      </div>
    </div>
  );
}

export function RepoSidebar() {
  const repos = useRepoList((s) => s.repos);
  const summaries = useRepoList((s) => s.summaries);
  const activePath = useRepoList((s) => s.activePath);
  const searchQuery = useRepoList((s) => s.searchQuery);
  const setSearchQuery = useRepoList((s) => s.setSearchQuery);
  const pickAndAddRepos = useRepoList((s) => s.pickAndAddRepos);
  const importRecentProjects = useRepoList((s) => s.importRecentProjects);
  const refreshSummaries = useRepoList((s) => s.refreshSummaries);
  const refreshingSummaries = useRepoList((s) => s.refreshingSummaries);

  const { pinned, rest } = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const filtered = sortRepos(repos).filter((r) => {
      if (!q) return true;
      const branch = summaries[r.path]?.branch?.toLowerCase() ?? "";
      return r.name.toLowerCase().includes(q) || r.path.toLowerCase().includes(q) || branch.includes(q);
    });
    return {
      pinned: filtered.filter((r) => r.pinned),
      rest: filtered.filter((r) => !r.pinned),
    };
  }, [repos, summaries, searchQuery]);

  return (
    <aside className={styles.island} aria-label="项目仓库">
      <div className={styles.islandHeader}>
        <span className={styles.islandHeaderTitle}>项目仓库 ({repos.length})</span>
        <div className={styles.islandHeaderActions}>
          <IconButton icon="plus" title="添加本地仓库" onClick={() => void pickAndAddRepos()} />
          <IconButton icon="download" title="导入最近项目" onClick={() => void importRecentProjects()} />
          <IconButton
            icon="refresh"
            title="刷新所有仓库状态"
            disabled={refreshingSummaries}
            onClick={() => void refreshSummaries()}
          />
        </div>
      </div>

      <div className={styles.sidebarSearch}>
        <Input
          placeholder="搜索项目、路径或分支…"
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
        />
      </div>

      <div className={styles.repoList}>
        {repos.length === 0 ? (
          <div className={styles.sidebarEmpty}>
            <span>还没有添加 Git 仓库</span>
            <Button size="small" onClick={() => void pickAndAddRepos()}>
              添加本地文件夹
            </Button>
          </div>
        ) : pinned.length === 0 && rest.length === 0 ? (
          <div className={styles.sidebarEmpty}>
            <span>没有匹配的仓库</span>
          </div>
        ) : (
          <>
            {pinned.length > 0 && (
              <>
                <div className={styles.groupLabel}>置顶</div>
                {pinned.map((item) => (
                  <RepoRow key={item.path} item={item} active={activePath === item.path} />
                ))}
              </>
            )}
            {rest.length > 0 && (
              <>
                {pinned.length > 0 && <div className={styles.groupLabel}>全部仓库</div>}
                {rest.map((item) => (
                  <RepoRow key={item.path} item={item} active={activePath === item.path} />
                ))}
              </>
            )}
          </>
        )}
      </div>

      <div className={styles.sidebarFooter}>
        <Button size="small" onClick={() => void executeAction("vcs.clone")}>
          克隆仓库…
        </Button>
      </div>
    </aside>
  );
}
