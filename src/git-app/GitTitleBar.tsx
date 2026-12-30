import clsx from "clsx";
import { executeAction } from "@/platform/actions";
import { useProject } from "@/platform/project";
import { useWorkflowSettings } from "@/platform/workflowSettings";
import { Icon, IconButton } from "@/ui";
import { ProjectAvatar } from "@/workbench/ProjectBadge";
import { tabColorOverride, tabColorVars } from "@/workbench/tabColors";
import { windowDragRegion } from "@/workbench/window-drag";
import { BranchWidget } from "@/features/vcs/BranchWidget";
import { MergeRebaseWidget } from "@/features/vcs/MergeRebaseWidget";
import { listedGroup } from "@/features/vcs/changes";
import { selectGitTab } from "@/features/vcs/logStore";
import { inProgress } from "@/features/vcs/operations";
import { useStagingArea } from "@/features/vcs/staging";
import { refreshNow, useVcs } from "@/features/vcs/store";
import { useRepoList } from "./repoListStore";
import styles from "./GitAppShell.module.css";

export function GitTitleBar() {
  const project = useProject((s) => s.project);
  const available = useVcs((s) => s.available);
  const hasConflictOrOp = useVcs(
    (s) => s.available && (!!inProgress(s.branch?.operation) || s.status.some((f) => f.unstaged === "conflicted")),
  );
  const staging = useStagingArea();
  const changedCount = useVcs((s) => s.status.filter((f) => listedGroup(f, staging)).length);
  const remoteBusy = useVcs((s) => s.remoteBusy);
  const nonModal = useWorkflowSettings((s) => s.vcs.commit.nonModal);

  const sidebarOpen = useRepoList((s) => s.sidebarOpen);
  const commitPanelOpen = useRepoList((s) => s.commitPanelOpen);
  const toggleSidebar = useRepoList((s) => s.toggleSidebar);
  const toggleCommitPanel = useRepoList((s) => s.toggleCommitPanel);
  const refreshSummaries = useRepoList((s) => s.refreshSummaries);

  const onCommitToggle = () => {
    if (nonModal) {
      toggleCommitPanel();
    } else {
      selectGitTab("changes");
    }
  };

  const onRefreshAll = () => {
    if (available) void refreshNow();
    void refreshSummaries();
  };

  return (
    <header className={styles.titleBar} {...windowDragRegion}>
      <div className={styles.titleLeft}>
        <IconButton
          icon="toolwindow-project"
          title={sidebarOpen ? "隐藏项目列表" : "显示项目列表"}
          pressed={sidebarOpen}
          onClick={toggleSidebar}
        />

        {project ? (
          <div className={styles.repoTitleBadge} title={project.root}>
            <span
              className={styles.avatar}
              style={tabColorVars(project.displayName || project.name, tabColorOverride(project.root))}
              aria-hidden="true"
            >
              <ProjectAvatar name={project.displayName || project.name} root={project.root} />
            </span>
            <span className={styles.repoTitleText}>{project.displayName || project.name}</span>
          </div>
        ) : (
          <div className={styles.brandMark}>
            <Icon name="toolwindow-git" />
            <span>GitDeck</span>
          </div>
        )}

        {available && (
          <>
            <span className={styles.divider} />
            <BranchWidget place="toolbar" />
          </>
        )}

        {hasConflictOrOp && (
          <>
            <span className={styles.divider} />
            <MergeRebaseWidget />
          </>
        )}
      </div>

      <div className={styles.titleRight}>
        {project && available && (
          <>
            <button
              type="button"
              className={clsx(styles.commitToggle, nonModal && commitPanelOpen && styles.commitToggleActive)}
              onClick={onCommitToggle}
              title={nonModal ? "显示/隐藏变更与提交面板" : "切换到变更视图"}
            >
              <Icon name="commit" />
              <span>Commit</span>
              {changedCount > 0 && <span className={styles.badge}>{changedCount}</span>}
            </button>

            <span className={styles.divider} />

            <IconButton
              icon="git-fetch"
              title={remoteBusy ? `正在执行 ${remoteBusy}…` : "Fetch"}
              disabled={!!remoteBusy}
              onClick={() => void executeAction("vcs.fetch")}
            />
            <IconButton
              icon="git-pull"
              title="Pull / Update"
              disabled={!!remoteBusy}
              onClick={() => void executeAction("vcs.pull")}
            />
            <IconButton
              icon="git-push"
              title="Push"
              disabled={!!remoteBusy}
              onClick={() => void executeAction("vcs.push")}
            />
          </>
        )}

        <IconButton icon="refresh" title="刷新当前仓库与列表状态" onClick={onRefreshAll} />
        <IconButton icon="settings" title="设置" onClick={() => void executeAction("file.settings")} />
      </div>
    </header>
  );
}
