import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { executeAction } from "@/platform/actions";
import { isTauri } from "@/platform/ipc";
import { useProject } from "@/platform/project";
import { useWorkflowSettings } from "@/platform/workflowSettings";
import { Button, Icon, SplitGroup, SplitHandle, SplitPanel } from "@/ui";
import { useTabs } from "@/editor/core/controller";
import { EditorArea } from "@/workbench/EditorArea";
import { OverlayHost } from "@/workbench/OverlayHost";
import { TaskStatus } from "@/workbench/StatusBar";
import { useApplyTheme } from "@/workbench/theme";
import { CommitTabs, CommitToolWindow } from "@/features/vcs/CommitView";
import { GitTabs, GitToolWindow } from "@/features/vcs/GitLog";
import { useVcs } from "@/features/vcs/store";
import { GitTitleBar } from "./GitTitleBar";
import { RepoSidebar } from "./RepoSidebar";
import { useRepoList } from "./repoListStore";
import styles from "./GitAppShell.module.css";

function useHasOpenEditorTabs(): boolean {
  return useTabs((s) => Object.values(s.panes).some((p) => p.tabs.length > 0));
}

function EmptyWorkspace() {
  const pickAndAddRepos = useRepoList((s) => s.pickAndAddRepos);
  const importRecentProjects = useRepoList((s) => s.importRecentProjects);
  const importJetbrainsProjects = useRepoList((s) => s.importJetbrainsProjects);
  const switching = useRepoList((s) => s.switching);

  return (
    <div className={styles.island}>
      <div className={styles.emptyWrap}>
        <Icon name="toolwindow-git" size={40} />
        <div className={styles.emptyTitle}>GitDeck</div>
        <div className={styles.emptyDesc}>
          {switching
            ? "正在切换仓库…"
            : "轻量单窗口多项目 Git 客户端。完整保留提交树、Diff 预览、三方合并、分支与变基能力，已裁剪非 Git IDE 模块以保持极低内存占用。"}
        </div>
        <div className={styles.emptyActions}>
          <Button variant="primary" onClick={() => void pickAndAddRepos()}>
            添加本地仓库…
          </Button>
          <Button onClick={() => void importRecentProjects()}>导入最近项目</Button>
          <Button onClick={() => void importJetbrainsProjects()}>导入 JetBrains 最近项目</Button>
          <Button onClick={() => void executeAction("vcs.clone")}>克隆仓库…</Button>
        </div>
      </div>
    </div>
  );
}

export function GitAppShell() {
  useApplyTheme();
  const project = useProject((s) => s.project);
  const nonModal = useWorkflowSettings((s) => s.vcs.commit.nonModal);
  const sidebarOpen = useRepoList((s) => s.sidebarOpen);
  const commitPanelOpen = useRepoList((s) => s.commitPanelOpen);
  const switchError = useRepoList((s) => s.switchError);
  const clearError = useRepoList((s) => s.clearError);
  const switching = useRepoList((s) => s.switching);
  const restoreLastRepo = useRepoList((s) => s.restoreLastRepo);
  const addRepos = useRepoList((s) => s.addRepos);
  const refreshSummaries = useRepoList((s) => s.refreshSummaries);
  const hasEditorTabs = useHasOpenEditorTabs();
  const vcsAvailable = useVcs((s) => s.available);
  const vcsVersion = useVcs((s) => s.version);
  const activePath = useRepoList((s) => s.activePath);

  const [dragging, setDragging] = useState(false);
  const restoredRef = useRef(false);

  useEffect(() => {
    if (restoredRef.current) return;
    restoredRef.current = true;
    void restoreLastRepo();
  }, [restoreLastRepo]);

  // 当前活跃仓库状态变化后，顺带刷新侧边栏它的分支与脏标记
  useEffect(() => {
    if (!activePath || !vcsAvailable) return;
    const timer = window.setTimeout(() => {
      void refreshSummaries([activePath]);
    }, 350);
    return () => window.clearTimeout(timer);
  }, [activePath, vcsAvailable, vcsVersion, refreshSummaries]);

  // 支持从 Finder 拖入文件夹直接添加仓库
  useEffect(() => {
    if (!isTauri()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void getCurrentWebview()
      .onDragDropEvent((event) => {
        if (disposed) return;
        const p = event.payload;
        if (p.type === "enter" || p.type === "over") {
          setDragging(true);
        } else if (p.type === "leave") {
          setDragging(false);
        } else if (p.type === "drop") {
          setDragging(false);
          if (p.paths.length > 0) {
            void addRepos(p.paths, { switchToFirst: true });
          }
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => undefined);
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [addRepos]);

  const showCommitPanel = Boolean(project && nonModal && commitPanelOpen);

  return (
    <div className={styles.shell}>
      <GitTitleBar />

      {switchError && (
        <div className={styles.errorBanner} role="alert">
          <span>{switchError}</span>
          <Button size="small" onClick={clearError}>
            关闭
          </Button>
        </div>
      )}

      <main className={styles.body}>
        <SplitGroup
          orientation="horizontal"
          id="openidea-git-main"
          storageKey={`openidea-git.mainSplit.${sidebarOpen ? "s" : ""}${showCommitPanel ? "c" : ""}`}
          className={styles.split}
        >
          {sidebarOpen && (
            <>
              <SplitPanel id="repos" defaultSize="230px" minSize="170px" maxSize="420px">
                <RepoSidebar />
              </SplitPanel>
              <SplitHandle aria-label="项目仓库" />
            </>
          )}

          {showCommitPanel && (
            <>
              <SplitPanel id="commit" defaultSize="320px" minSize="220px" maxSize="520px">
                <section className={styles.island} aria-label="Commit">
                  <div className={styles.islandHeader}>
                    <div className={styles.tabsStrip}>
                      <CommitTabs />
                    </div>
                  </div>
                  <div className={styles.islandBody}>
                    <CommitToolWindow key={project!.root} />
                  </div>
                </section>
              </SplitPanel>
              <SplitHandle aria-label="Commit" />
            </>
          )}

          <SplitPanel id="workspace" minSize="320px">
            {project ? (
              hasEditorTabs ? (
                <SplitGroup
                  orientation="vertical"
                  id="openidea-git-workspace"
                  storageKey="openidea-git.workspaceSplit"
                  className={styles.split}
                >
                  <SplitPanel id="editor" defaultSize="55%" minSize="20%">
                    <section className={styles.island} aria-label="Diff Editor">
                      <div className={styles.islandBody}>
                        <EditorArea />
                      </div>
                    </section>
                  </SplitPanel>
                  <SplitHandle aria-label="Git Log" />
                  <SplitPanel id="log" defaultSize="45%" minSize="20%">
                    <section className={styles.island} aria-label="Git">
                      <div className={styles.islandHeader}>
                        <div className={styles.tabsStrip}>
                          <GitTabs />
                        </div>
                      </div>
                      <div className={styles.islandBody}>
                        <GitToolWindow key={project.root} />
                      </div>
                    </section>
                  </SplitPanel>
                </SplitGroup>
              ) : (
                <section className={styles.island} aria-label="Git">
                  <div className={styles.islandHeader}>
                    <div className={styles.tabsStrip}>
                      <GitTabs />
                    </div>
                  </div>
                  <div className={styles.islandBody}>
                    <GitToolWindow key={project.root} />
                  </div>
                </section>
              )
            ) : (
              <EmptyWorkspace />
            )}
          </SplitPanel>
        </SplitGroup>
      </main>

      <footer className={styles.statusBar}>
        <div className={styles.statusLeft}>
          <span className={styles.statusPath}>{project ? project.root : "未打开仓库"}</span>
        </div>
        <div className={styles.statusRight}>
          <TaskStatus />
          <span>{switching ? "切换仓库中…" : "Git-Only 轻量模式"}</span>
        </div>
      </footer>

      {dragging && <div className={styles.dropOverlay}>松开以添加 Git 仓库</div>}
      <OverlayHost />
    </div>
  );
}
