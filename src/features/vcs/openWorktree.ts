import { useRepoList } from "@/git-app/repoListStore";

/**
 * Adds a worktree to the GitDeck repository sidebar and switches to it in the
 * single main window (no extra window spawned).
 */
export async function openWorktree(path: string, _newWindow = false): Promise<void> {
  await useRepoList.getState().addRepos([path], { switchToFirst: true, isWorktree: true });
}
