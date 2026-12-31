//! Remote, history-rewrite operations, worktrees, patches, shelf, and changelist IPC commands.
use crate::host::GitHost;
use ide_core::error::PushDivergence;
use ide_core::workflow_settings::EmptyCherryPickAction;
use ide_core::{IdeError, IdeResult, IpcPath, RequestId};
use ide_vcs::*;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{State, Window};

#[derive(Clone, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum RemoteOp {
    Fetch {
        #[serde(default)]
        #[specta(optional)]
        background: bool,
        #[serde(default)]
        #[specta(optional)]
        report: bool,
        #[serde(default, rename = "skipRemotes")]
        #[specta(optional)]
        skip_remotes: Vec<String>,
    },
    FetchRemote {
        remote: String,
        #[serde(default)]
        #[specta(optional)]
        report: bool,
    },
    FetchPushTarget {
        selection: PushSelection,
    },
    Unshallow,
    Pull {
        rebase: bool,
        #[serde(default, rename = "expectedBranch")]
        expected_branch: Option<String>,
    },
    UpdateProjectBranch {
        rebase: bool,
    },
    PullLfs,
    InitSubmodules,
    SyncSubmodules,
    ResetToUpstream,
    Push {
        force_with_lease: bool,
        set_upstream: bool,
        #[serde(default)]
        tags: Option<PushTags>,
        #[serde(default)]
        force: bool,
        #[serde(default)]
        no_verify: bool,
    },
    PushSelected {
        selection: PushSelection,
        force_with_lease: bool,
        set_upstream: bool,
        tags: Option<PushTags>,
        no_verify: bool,
        #[serde(default)]
        inspected: Option<PushInspection>,
    },
    ForcePushRejected {
        divergence: PushDivergence,
        tags: Option<PushTags>,
        no_verify: bool,
    },
    DeleteBranch {
        branch: String,
    },
    PushBranch {
        branch: String,
        revision: Option<String>,
        force_with_lease: bool,
        #[serde(default)]
        target: Option<String>,
        #[serde(default)]
        remote: Option<String>,
        #[serde(default)]
        force: bool,
        #[serde(default)]
        set_upstream: bool,
        #[serde(default)]
        no_verify: bool,
    },
    PushTag {
        tag: String,
        remote: String,
    },
    DeleteRemoteTag {
        tag: String,
        remote: String,
    },
    DeleteTagOnRemotes {
        deleted: DeletedTag,
    },
    PullFrom {
        remote: String,
        branches: Vec<String>,
        rebase: Option<bool>,
        options: MergeOptions,
    },
}

#[derive(Serialize, Deserialize, Type)]
#[serde(untagged)]
pub enum RemoteOpReport {
    Push(PushReport),
    Fetch(FetchReport),
}

#[derive(Clone, Serialize, Deserialize, Type)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum GitOperation {
    Continue,
    ContinueReviewedApply {
        checkpoint: String,
        message: String,
        #[serde(default)]
        options: ApplyCommitOptions,
    },
    FinishMerge {
        branch: Option<String>,
        head: String,
        target: String,
    },
    StageAndContinue,
    Abort {
        #[serde(default)]
        expected: Option<String>,
    },
    Skip,
    CherryPick {
        commits: Vec<String>,
        #[serde(default, rename = "recordOrigin")]
        record_origin: bool,
        #[serde(default, rename = "recordOriginFor")]
        record_origin_for: Vec<String>,
    },
    Revert {
        commits: Vec<String>,
    },
    Reset {
        commit: String,
        mode: ResetMode,
    },
    InteractiveRebase {
        base: Option<String>,
        entries: Vec<RebaseEntry>,
    },
    CheckoutRebase {
        plan: CheckoutRebasePlan,
    },
    RebaseBranch {
        plan: BranchRebasePlan,
    },
    DropCommitChanges {
        commit: String,
        #[serde(rename = "expectedHead")]
        expected_head: HistoryTip,
        paths: Vec<PathBuf>,
    },
}

#[derive(Clone, Serialize, Deserialize, Type)]
#[serde(untagged)]
pub enum GitOperationResult {
    Rewritten(RewrittenCommit),
    Rebased {
        rebased: HistoryTip,
    },
    EmptyCherryPicks {
        #[serde(rename = "emptyCherryPicks")]
        empty_cherry_picks: u32,
        action: EmptyCherryPickAction,
    },
}

#[derive(Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeInclude {
    pub path: IpcPath,
    pub exists: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_remotes(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<Remote>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.remotes()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_edit_remote(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    edit: RemoteEdit,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.edit_remote(&edit)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_default_push_target(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: Option<String>,
) -> IdeResult<Option<DefaultPushTarget>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.default_push_target(branch.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_push_target_choices(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: Option<String>,
    commit: Option<String>,
    request: RequestId,
) -> IdeResult<PushTargetChoices> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            project.repo_at(repo.as_deref())?.push_target_choices(branch.as_deref(), commit.as_deref(), &cancel)
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_inspect_push(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    selection: PushSelection,
    live: Option<bool>,
    request: RequestId,
) -> IdeResult<PushInspection> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || project.repo_at(repo.as_deref())?.inspect_push(&selection, live.unwrap_or(true), &cancel))
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_check_incoming(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    request: RequestId,
) -> IdeResult<IncomingRefsReport> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host.blocking(move || project.repo_at(repo.as_deref())?.check_incoming_refs(&cancel)).await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_remote(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    request: RequestId,
    op: RemoteOp,
    on_output: Channel<String>,
) -> IdeResult<Option<RemoteOpReport>> {
    let project = host.project(window.label())?;
    let tags_mode = host.global_settings.effective().vcs.git.fetch_tags_mode;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let out = |line: String| {
                let _ = on_output.send(line);
            };
            let r = project.repo_at(repo.as_deref())?;
            tracing::info!(
                repo = %r.root().display(),
                tags_mode = ?tags_mode,
                "vcs_remote executing"
            );
            let res = match op {
                RemoteOp::Fetch { background: true, report, skip_remotes } => {
                    let fetched = r.fetch_in_background(&skip_remotes, &cancel, &out)?;
                    if report {
                        Ok(Some(RemoteOpReport::Fetch(fetched)))
                    } else {
                        fetched.remotes.into_iter().find_map(|res| res.error).map_or(Ok(None), Err)
                    }
                }
                RemoteOp::Fetch { report: true, .. } => {
                    r.fetch_report(None, tags_mode, &cancel, &out).map(|rep| Some(RemoteOpReport::Fetch(rep)))
                }
                RemoteOp::FetchRemote { remote, report: true } => r
                    .fetch_report(Some(&remote), tags_mode, &cancel, &out)
                    .map(|rep| Some(RemoteOpReport::Fetch(rep))),
                RemoteOp::Fetch { .. } => r.fetch_with_tags(None, tags_mode, &cancel, &out).map(|()| None),
                RemoteOp::FetchRemote { remote, .. } => {
                    r.fetch_with_tags(Some(&remote), tags_mode, &cancel, &out).map(|()| None)
                }
                RemoteOp::FetchPushTarget { selection } => {
                    r.fetch_push_target(&selection, &cancel, &out).map(|()| None)
                }
                RemoteOp::Unshallow => r.unshallow_with_tags(tags_mode, &cancel, &out).map(|()| None),
                RemoteOp::Pull { rebase, expected_branch } => r
                    .pull_checked_branch_with_tags(rebase, expected_branch.as_deref(), tags_mode, &cancel, &out)
                    .map(|()| None),
                RemoteOp::UpdateProjectBranch { rebase } => {
                    r.pull_for_project_update(rebase, tags_mode, &cancel, &out).map(|()| None)
                }
                RemoteOp::PullLfs => r.pull_lfs(&cancel, &out).map(|()| None),
                RemoteOp::InitSubmodules => r.init_submodules(&cancel, &out).map(|()| None),
                RemoteOp::SyncSubmodules => r.sync_submodules(&cancel, &out).map(|()| None),
                RemoteOp::ResetToUpstream => r.reset_to_upstream_with_tags(tags_mode, &cancel, &out).map(|()| None),
                RemoteOp::Push { force_with_lease, set_upstream, tags, force, no_verify } => r
                    .push_with(PushOptions { force_with_lease, force, set_upstream, tags, no_verify }, &cancel, &out)
                    .map(|rep| Some(RemoteOpReport::Push(rep))),
                RemoteOp::PushSelected { selection, inspected, force_with_lease, set_upstream, tags, no_verify } => {
                    let options = PushOptions { force_with_lease, set_upstream, tags, no_verify, ..Default::default() };
                    r.push_selected(&selection, inspected.as_ref(), options, &cancel, &out)
                        .map(|rep| Some(RemoteOpReport::Push(rep)))
                }
                RemoteOp::ForcePushRejected { divergence, tags, no_verify } => r
                    .force_push_rejected(&divergence, tags, no_verify, &cancel, &out)
                    .map(|rep| Some(RemoteOpReport::Push(rep))),
                RemoteOp::DeleteBranch { branch } => r.delete_remote_branch(&branch, &cancel, &out).map(|()| None),
                RemoteOp::PushBranch {
                    branch,
                    revision,
                    force_with_lease,
                    target,
                    remote,
                    force,
                    set_upstream,
                    no_verify,
                } => r
                    .push_branch_to(
                        &branch,
                        PushBranchOptions {
                            revision: revision.as_deref(),
                            target: target.as_deref(),
                            remote: remote.as_deref(),
                            force_with_lease,
                            force,
                            set_upstream,
                            no_verify,
                        },
                        &cancel,
                        &out,
                    )
                    .map(|rep| Some(RemoteOpReport::Push(rep))),
                RemoteOp::PushTag { tag, remote } => {
                    r.push_tag(&tag, &remote, &cancel, &out).map(|rep| Some(RemoteOpReport::Push(rep)))
                }
                RemoteOp::DeleteRemoteTag { tag, remote } => {
                    r.delete_remote_tag(&tag, &remote, &cancel, &out).map(|()| None)
                }
                RemoteOp::DeleteTagOnRemotes { deleted } => {
                    r.delete_tag_on_remotes(&deleted, &cancel, &out).map(|()| None)
                }
                RemoteOp::PullFrom { remote, branches, rebase, options } => {
                    r.pull_from(&remote, &branches, rebase, &options, &cancel, &out).map(|()| None)
                }
            };
            project.notify_vcs_changed();
            res
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_update_branches(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    request: RequestId,
    branches: Vec<String>,
    on_output: Channel<String>,
) -> IdeResult<Vec<BranchUpdate>> {
    let project = host.project(window.label())?;
    let tags_mode = host.global_settings.effective().vcs.git.fetch_tags_mode;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let out = |line: String| {
                let _ = on_output.send(line);
            };
            let res = project.repo_at(repo.as_deref())?.update_branches_with_tags(&branches, tags_mode, &cancel, &out)?;
            project.notify_vcs_changed();
            Ok(res)
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_operation(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    request: RequestId,
    op: GitOperation,
    on_output: Channel<String>,
) -> IdeResult<Option<GitOperationResult>> {
    let project = host.project(window.label())?;
    let empty_action = host.global_settings.effective().vcs.git.empty_cherry_pick;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let out = |line: String| {
                let _ = on_output.send(line);
            };
            let empty_result = |count| {
                (count > 0)
                    .then_some(GitOperationResult::EmptyCherryPicks { empty_cherry_picks: count, action: empty_action })
            };
            let r = project.repo_at(repo.as_deref())?;
            let res = match op {
                GitOperation::Continue | GitOperation::StageAndContinue => {
                    let stage = matches!(op, GitOperation::StageAndContinue);
                    r.continue_operation_with(stage, empty_action, &cancel, &out).map(empty_result)
                }
                GitOperation::ContinueReviewedApply { checkpoint, message, options } => r
                    .continue_reviewed_apply(&checkpoint, &message, &options, empty_action, &cancel, &out)
                    .map(empty_result),
                GitOperation::FinishMerge { branch, head, target } => {
                    r.finish_merge(branch.as_deref(), &head, &target, &cancel, &out).map(|()| None)
                }
                GitOperation::Abort { expected } => {
                    r.abort_expected_operation(expected.as_deref(), &cancel, &out).map(|()| None)
                }
                GitOperation::Skip => r.skip_operation_with(empty_action, &cancel, &out).map(empty_result),
                GitOperation::CherryPick { commits, record_origin, record_origin_for } => {
                    let options =
                        CherryPickOptions { record_origin, record_origin_for: &record_origin_for, empty_action };
                    r.cherry_pick_with_options(&commits, options, &cancel, &out).map(empty_result)
                }
                GitOperation::Revert { commits } => r.revert(&commits, &cancel, &out).map(|()| None),
                GitOperation::Reset { commit, mode } => r.reset(&commit, mode, &cancel, &out).map(|()| None),
                GitOperation::InteractiveRebase { base, entries } => {
                    r.interactive_rebase(base.as_deref(), &entries, &cancel, &out).map(|()| None)
                }
                GitOperation::CheckoutRebase { plan } => {
                    r.checkout_rebase(&plan, &cancel, &out).map(|rebased| Some(GitOperationResult::Rebased { rebased }))
                }
                GitOperation::RebaseBranch { plan } => {
                    r.rebase_branch(&plan, &cancel, &out).map(|rebased| Some(GitOperationResult::Rebased { rebased }))
                }
                GitOperation::DropCommitChanges { commit, expected_head, paths } => r
                    .drop_commit_changes(&commit, &expected_head, &paths, &cancel, &out)
                    .map(|rewrite| Some(GitOperationResult::Rewritten(rewrite))),
            };
            project.notify_vcs_changed();
            res
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_worktrees(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<Worktree>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.worktrees()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_worktree_include(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<WorktreeInclude> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let (path, exists) = project.repo_at(repo.as_deref())?.worktree_include()?;
        Ok(WorktreeInclude { path: path.into(), exists })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_add_worktree(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    path: PathBuf,
    commitish: String,
    new_branch: Option<String>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.add_worktree(&path, &commitish, new_branch.as_deref())?;
        project.refresh_repositories();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_move_worktree(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    path: PathBuf,
    to: PathBuf,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.move_worktree(&path, &to)?;
        project.refresh_repositories();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_remove_worktree(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    path: PathBuf,
    force: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let r = project.repo_at(repo.as_deref())?;
        let full = if path.is_absolute() { path } else { r.root().join(path) };
        r.remove_worktree(&full, force)?;
        project.refresh_repositories();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_set_worktree_locked(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    path: PathBuf,
    locked: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.set_worktree_locked(&path, locked)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_prune_worktrees(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.prune_worktrees()?;
        project.refresh_repositories();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_create_patch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    paths: Vec<PathBuf>,
    reverse: bool,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.create_patch(&paths, reverse)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_patch_preview(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    patch: String,
) -> IdeResult<Vec<PatchFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.patch_preview(&patch)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_patch_file_diff(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    patch: String,
    path: String,
) -> IdeResult<PatchFileDiff> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project
            .repo_at(repo.as_deref())?
            .patch_file_diff(&patch, &path, &|p, _bytes| project.vcs_encoding(p, None))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_apply_patch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    patch: String,
) -> IdeResult<ApplyOutcome> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.apply_patch(&patch)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_read_patch(host: State<'_, Arc<GitHost>>, path: PathBuf) -> IdeResult<String> {
    host.blocking(move || {
        std::fs::read_to_string(&path).map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_write_patch(host: State<'_, Arc<GitHost>>, path: PathBuf, patch: String) -> IdeResult<()> {
    host.blocking(move || {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&path, patch).map_err(|e| IdeError::internal(format!("write {}: {e}", path.display())))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelve(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    name: String,
    paths: Vec<PathBuf>,
) -> IdeResult<ShelvedChangeList> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.keep_private();
        let shelf = project.shelf_dir();
        let r = project.repo_at(None)?;
        let out = r.shelve(&shelf, &name, &paths)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelves(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<Vec<ShelvedChangeList>> {
    let project = host.project(window.label())?;
    host.blocking(move || shelf::list(&project.shelf_dir())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_unshelve(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    id: String,
    remove: bool,
    path: Option<String>,
) -> IdeResult<ApplyOutcome> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let shelf_dir = project.shelf_dir();
        let repo_root = shelf::repository(&shelf_dir, &id)?;
        let r = project.repo_at(repo_root.as_deref())?;
        let out = shelf::unshelve_path(&r, &shelf_dir, &id, remove, path.as_deref())?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelf_delete(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    id: String,
    path: Option<String>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || shelf::delete_path(&project.shelf_dir(), &id, path.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelf_rename(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    id: String,
    name: String,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || shelf::rename(&project.shelf_dir(), &id, &name)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelf_patch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    id: String,
    path: Option<String>,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || shelf::selected_patch(&project.shelf_dir(), &id, path.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelf_diff(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    id: String,
) -> IdeResult<Vec<shelf::ShelfDiffFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let shelf_dir = project.shelf_dir();
        let repo_root = shelf::repository(&shelf_dir, &id)?;
        let r = project.repo_at(repo_root.as_deref())?;
        shelf::diff_files(&r, &shelf_dir, &id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_shelf_import(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    name: String,
    patch: String,
    repo: Option<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.keep_private();
        shelf::import_patch(&project.shelf_dir(), &name, &patch, repo.as_deref())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_clone(
    host: State<'_, Arc<GitHost>>,
    request: RequestId,
    url: String,
    dest: PathBuf,
    depth: Option<u32>,
    github_login: Option<String>,
    on_output: Channel<String>,
) -> IdeResult<()> {
    let settings = host.global_settings.effective();
    if !settings.vcs.git.enabled {
        return Err(IdeError::unavailable("Git integration is disabled in Settings › Version Control › Git"));
    }
    let recurse_submodules = settings.vcs.git.clone_submodules;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let out = |line: String| {
                let _ = on_output.send(line);
            };
            ide_vcs::clone(
                &url,
                &dest,
                depth,
                recurse_submodules,
                github_login.as_deref(),
                &cancel,
                &out,
            )
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub fn vcs_clone_background(_host: State<'_, Arc<GitHost>>, _request: RequestId) {}

#[tauri::command]
#[specta::specta]
pub async fn vcs_project_update_plan(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    roots: Vec<Option<PathBuf>>,
) -> IdeResult<Vec<ProjectUpdateTarget>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.refresh_repositories();
        project.repos().project_update_plan(&roots)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_finish_shelf_batch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    batch: String,
    repositories: Vec<Option<PathBuf>>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let mut errors = Vec::new();
        for repo in repositories {
            let res = project.repo_at(repo.as_deref()).and_then(|r| r.finish_shelf_batch(&batch));
            if let Err(err) = res {
                errors.push(err);
            }
        }
        project.notify_vcs_changed();
        match errors.len() {
            0 => Ok(()),
            1 => Err(errors.remove(0)),
            _ => Err(IdeError::invalid(
                errors.into_iter().map(|e| e.message).collect::<Vec<_>>().join("\n"),
            )),
        }
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_changelists_load(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<ChangelistState> {
    let project = host.project(window.label())?;
    host.blocking(move || Ok(changelists::load(&project.changelists_file()))).await
}

#[tauri::command]
#[specta::specta]
pub fn vcs_changelists_save(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    changelists: ChangelistState,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    project.keep_private();
    changelists::save(&project.changelists_file(), &changelists)
}
