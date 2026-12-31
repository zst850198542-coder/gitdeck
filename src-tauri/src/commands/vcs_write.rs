//! Git write/mutation IPC commands: stage, commit, branch, checkout, merge, rebase, stash, tag, conflict, ignore.
use crate::host::GitHost;
use ide_core::{IdeError, IdeResult, IpcPath, RequestId};
use ide_vcs::*;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{State, Window};

#[tauri::command]
#[specta::specta]
pub async fn vcs_stage(window: Window, host: State<'_, Arc<GitHost>>, paths: Vec<PathBuf>) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.stage(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stage_without_content(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.stage_without_content(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stage_hunks(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    hunks: Vec<u32>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let encoding = project.vcs_encoding(&path, Some(":0"));
        let current = std::fs::read_to_string(&path)
            .map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))?;
        let selected: Vec<usize> = hunks.iter().map(|&h| h as usize).collect();
        project.repo_of(&path)?.stage_hunks(&path, &current, &selected, encoding)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stage_formatted_text(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    before: String,
    after: String,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let encoding = project.vcs_encoding(&path, Some(":0"));
        project.repo_of(&path)?.stage_formatted_text(&path, &before, &after, encoding)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_unstage(window: Window, host: State<'_, Arc<GitHost>>, paths: Vec<PathBuf>) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.unstage(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_restore_unstaged(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.restore_unstaged(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_discard(window: Window, host: State<'_, Arc<GitHost>>, paths: Vec<PathBuf>) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.discard(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_rollback_submodules(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
    source: SubmoduleRollbackSource,
    restore_checkout: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| {
            for path in p {
                r.rollback_submodule(path, source, restore_checkout)?;
            }
            Ok(())
        })?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_staged_text(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
) -> IdeResult<Option<StagedText>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_of(&path)?.staged_text(&path, ide_vfs::READ_ONLY_THRESHOLD as usize, |_bytes| {
            TextEncoding::from(encoding_rs::UTF_8)
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_save_staged_text(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    version: String,
    text: String,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let next = project
            .repo_of(&path)?
            .save_staged_text(&path, &version, &text, |_bytes| TextEncoding::from(encoding_rs::UTF_8))?;
        project.notify_vcs_changed();
        Ok(next)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    message: String,
    options: CommitOptions,
    request: RequestId,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let r = project.repo_at(repo.as_deref())?;
            let id = r.commit_with_cancel(&message, &options, &|_| Ok(encoding_rs::UTF_8), &cancel)?;
            project.notify_vcs_changed();
            Ok(id)
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_keep_amend_commit(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: PathBuf,
    commit: String,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let id = project.repo_at(Some(&repo))?.keep_amend_commit(&commit)?;
        project.notify_vcs_changed();
        Ok(id)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_preview_partial_commit(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    file: PartialCommitFile,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.preview_partial_commit(&file, encoding_rs::UTF_8)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_crlf_paths(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    paths: Vec<PathBuf>,
    options: CommitOptions,
    request: RequestId,
) -> IdeResult<Vec<IpcPath>> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            project.repo_at(repo.as_deref())?.commit_crlf_paths(&paths, &options, &|_| Ok(encoding_rs::UTF_8), &cancel)
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_large_files(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    paths: Vec<PathBuf>,
    options: CommitOptions,
    limit: u64,
    request: RequestId,
) -> IdeResult<Vec<LargeCommitFile>> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            project
                .repo_at(repo.as_deref())?
                .commit_large_files(&paths, &options, limit, &|_| Ok(encoding_rs::UTF_8), &cancel)
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_undo_commit(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    commit: String,
) -> IdeResult<String> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.undo_commit(&commit)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_reword(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    commit: String,
    message: String,
) -> IdeResult<HeadChange> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.reword(&commit, &message)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_checkout(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: String,
    create: bool,
    options: Option<CheckoutOptions>,
) -> IdeResult<CheckoutOutcome> {
    let project = host.project(window.label())?;
    let options = options.unwrap_or_default();
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.checkout_with(&branch, create, &options)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_checkout_affected_files(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repositories: Vec<IpcPath>,
    branch: String,
) -> IdeResult<Vec<(IpcPath, Vec<String>)>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let mut affected = Vec::new();
        for root in repositories {
            if let Ok(files) = project.with_repo_at(Some(&root.0), |r| r.checkout_affected_files(&branch))
                && !files.is_empty()
            {
                affected.push((root, files));
            }
        }
        Ok(affected)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_create_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
    start: Option<String>,
    checkout: bool,
    overwrite: Option<bool>,
    expected_tip: Option<String>,
    options: Option<CheckoutOptions>,
) -> IdeResult<BranchCreationOutcome> {
    let project = host.project(window.label())?;
    let opts = checkout.then(|| options.unwrap_or_default());
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.create_branch_with(
            &name,
            start.as_deref(),
            opts.as_ref(),
            overwrite.unwrap_or(false),
            expected_tip.as_deref(),
        )?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_undo_branch_creation(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
    creation: BranchCreation,
    previous_head: Option<HistoryTip>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.undo_branch_creation(&name, &creation, previous_head.as_ref())?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_delete_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: String,
    force: bool,
) -> IdeResult<Option<DeletedBranch>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let r = project.repo_at(repo.as_deref())?;
        let deleted = if force {
            r.delete_branch(&branch, true)?;
            None
        } else {
            Some(r.delete_branch_restorable(&branch)?)
        };
        project.notify_vcs_changed();
        Ok(deleted)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_delete_tracking_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: String,
    tip: String,
    upstream: String,
) -> IdeResult<DeletedBranch> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let d = project.repo_at(repo.as_deref())?.delete_tracking_branch(&branch, &tip, &upstream)?;
        project.notify_vcs_changed();
        Ok(d)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_delete_merged_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: String,
    expected_tip: String,
) -> IdeResult<DeletedBranch> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let d = project.repo_at(repo.as_deref())?.delete_merged_branch(&branch, &expected_tip)?;
        project.notify_vcs_changed();
        Ok(d)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_restore_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    deleted: DeletedBranch,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.restore_branch(&deleted)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_rename_branch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    from: String,
    to: String,
    unset_upstream: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.rename_branch(&from, &to, unset_upstream)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_restore_head(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    before: String,
    after: String,
    branch: Option<String>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.restore_head_on_branch(&before, &after, branch.as_deref())?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_merge(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branch: String,
    smart: bool,
) -> IdeResult<MergeOutcome> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let out = project.repo_at(repo.as_deref())?.merge_attempt(&[branch], &MergeOptions::default(), smart)?;
        project.notify_vcs_changed();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_merge_with(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    branches: Vec<String>,
    options: MergeOptions,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.merge_with(&branches, &options)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_merge_affected_files(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repositories: Vec<IpcPath>,
    branch: String,
) -> IdeResult<Vec<(IpcPath, Vec<String>)>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let mut affected = Vec::new();
        for root in repositories {
            if let Ok(files) = project.with_repo_at(Some(&root.0), |r| r.merge_affected_files(&branch))
                && !files.is_empty()
            {
                affected.push((root, files));
            }
        }
        Ok(affected)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_rebase(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    onto: String,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.rebase(&onto)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_rebase_with(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    upstream: Option<String>,
    options: RebaseOptions,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.rebase_with(upstream.as_deref(), &options)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stash_push(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    message: Option<String>,
    include_untracked: bool,
    keep_index: bool,
    paths: Option<Vec<PathBuf>>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    let paths = paths.unwrap_or_default();
    host.blocking(move || {
        if paths.is_empty() {
            project.repo_at(repo.as_deref())?.stash_push(message.as_deref(), include_untracked, keep_index, &[])?;
        } else {
            project.per_repo(&paths, |r, p| r.stash_push(message.as_deref(), include_untracked, keep_index, p))?;
        }
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stash_apply(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    stash: Stash,
    pop: bool,
    reinstate_index: bool,
    branch: Option<String>,
) -> IdeResult<StashApplyResult> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let res = project.repo_at(repo.as_deref())?.unstash_selected(&stash, pop, reinstate_index, branch.as_deref())?;
        project.notify_vcs_changed();
        Ok(res)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stash_drop(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    stash: Stash,
) -> IdeResult<u32> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let n = project.repo_at(repo.as_deref())?.drop_selected_stash(&stash)?;
        project.notify_vcs_changed();
        Ok(n)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stash_clear(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.stash_clear()?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_create_tag(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
    commit: String,
    message: Option<String>,
    force: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.create_tag(&name, &commit, message.as_deref(), force)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_delete_tag(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
) -> IdeResult<DeletedTag> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let deleted = project.repo_at(repo.as_deref())?.delete_tag(&name)?;
        project.notify_vcs_changed();
        Ok(deleted)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_restore_tag(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    deleted: DeletedTag,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.restore_tag(&deleted)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_conflict_versions(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
) -> IdeResult<MergeVersions> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let encoding = project.vcs_encoding(&path, Some(":2"));
        project.repo_of(&path)?.merge_versions(&path, encoding)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_accept_conflict_side(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
    side: ConflictSide,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.accept_conflict_side(p, side))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_revert_resolved(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, Repo::revert_resolved_conflicts)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_mark_resolved(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.per_repo(&paths, |r, p| r.stage(p))?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_conflict_details(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
) -> IdeResult<Vec<ConflictDetail>> {
    let _ = (window, host, path);
    Ok(Vec::new())
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_add_to_ignore(
    paths: Vec<PathBuf>,
    destination: IgnoreDestination,
) -> IdeResult<Vec<PathBuf>> {
    tokio::task::spawn_blocking(move || add_to_ignore(&paths, destination))
        .await
        .map_err(|e| IdeError::internal(e.to_string()))?
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_ignored_additions(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    ignore_file: PathBuf,
) -> IdeResult<Vec<PathBuf>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.ignored_additions(&ignore_file)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_unstage_ignored_additions(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    ignore_file: PathBuf,
    confirmed: Vec<PathBuf>,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(repo.as_deref())?.unstage_ignored_additions(&ignore_file, &confirmed)?;
        project.notify_vcs_changed();
        Ok(())
    })
    .await
}
