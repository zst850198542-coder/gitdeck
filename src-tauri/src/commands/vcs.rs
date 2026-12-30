//! Core Git read IPC commands for GitDeck (backed directly by `ide-vcs`, no `ide-host`).
use crate::host::GitHost;
use ide_core::{IdeError, IdeResult, IpcPath, RequestId};
use ide_vcs::*;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{State, Window};

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepoPeek {
    pub path: IpcPath,
    pub exists: bool,
    pub is_git: bool,
    pub branch: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub dirty: bool,
}

#[derive(Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VcsRoot {
    pub root: IpcPath,
    pub branch_root: IpcPath,
    pub kind: VcsKind,
    pub operation: Option<String>,
    #[serde(default)]
    #[specta(optional)]
    pub interactive_rebase: bool,
    pub head: Option<String>,
    pub head_commit: Option<String>,
    #[serde(default)]
    pub shallow: bool,
    #[serde(default)]
    #[specta(optional)]
    pub lfs: bool,
    #[serde(default)]
    #[specta(optional)]
    pub uninitialized_submodules: Vec<String>,
    #[serde(default)]
    #[specta(optional)]
    pub has_remotes: Option<bool>,
    #[serde(default)]
    pub resolved_conflicts: Vec<IpcPath>,
    #[serde(default)]
    #[specta(optional)]
    pub unavailable: bool,
    #[serde(default)]
    #[specta(optional)]
    pub deleted: bool,
    #[serde(default)]
    #[specta(optional)]
    pub refs_version: Option<u64>,
    #[serde(default)]
    #[specta(optional)]
    pub has_tags: Option<bool>,
    #[serde(default)]
    #[specta(optional)]
    pub searching: bool,
}

#[derive(Serialize, Deserialize, Type)]
pub struct DiffEntryRequest {
    pub path: IpcPath,
    pub rev: String,
}

#[derive(Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GitExecutableInfo {
    pub version: String,
    pub path: String,
}

fn unavailable_vcs_root(root: &std::path::Path) -> VcsRoot {
    VcsRoot {
        root: root.to_path_buf().into(),
        branch_root: root.to_path_buf().into(),
        kind: VcsKind::Git,
        unavailable: true,
        ..Default::default()
    }
}

fn log_cache_dir(host: &GitHost) -> PathBuf {
    host.local_data_dir.join("cache/git-log")
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_peek_repos(host: State<'_, Arc<GitHost>>, paths: Vec<PathBuf>) -> IdeResult<Vec<RepoPeek>> {
    host.blocking(move || {
        let mut results = Vec::with_capacity(paths.len());
        for path in paths {
            if !path.is_dir() {
                results.push(RepoPeek {
                    path: path.into(),
                    exists: false,
                    is_git: false,
                    branch: None,
                    ahead: 0,
                    behind: 0,
                    dirty: false,
                });
                continue;
            }
            let Some(repo) = Repo::discover(&path).ok().flatten() else {
                results.push(RepoPeek {
                    path: path.into(),
                    exists: true,
                    is_git: false,
                    branch: None,
                    ahead: 0,
                    behind: 0,
                    dirty: false,
                });
                continue;
            };
            let info = repo.branch_info().ok();
            let branch = info.as_ref().and_then(|b| {
                b.head.clone().or_else(|| b.head_commit.as_deref().map(|s| s.chars().take(7).collect()))
            });
            let ahead = info.as_ref().map_or(0, |b| b.ahead);
            let behind = info.as_ref().map_or(0, |b| b.behind);
            let dirty = repo.status().map_or(false, |s| !s.is_empty());
            results.push(RepoPeek { path: path.into(), exists: true, is_git: true, branch, ahead, behind, dirty });
        }
        Ok(results)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_roots(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<Vec<VcsRoot>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let repos = project.repos();
        let primary = repos.primary().map(|r| r.root().to_path_buf());
        let mut all: Vec<_> = repos.all().iter().collect();
        all.sort_by_key(|r| Some(r.root()) != primary.as_deref());
        let roots: Vec<_> = all
            .into_iter()
            .map(|repo| {
                let dirs = repo.check_valid().ok().and_then(|()| repo.metadata_dirs().ok());
                let available = dirs.is_some() && !repo.is_stale();
                (repo, available, dirs)
            })
            .collect();
        let mut branch_roots = std::collections::HashMap::new();
        for (repo, available, dirs) in &roots {
            if *available && let Some([git_dir, common_dir]) = dirs {
                let first = branch_roots.entry(common_dir).or_insert(repo.root());
                if git_dir == common_dir {
                    *first = repo.root();
                }
            }
        }
        let out = roots
            .iter()
            .map(|(r, available, dirs)| {
                if !available {
                    return unavailable_vcs_root(r.root());
                }
                let branch_root = dirs.as_ref().and_then(|[_, common_dir]| branch_roots.get(common_dir));
                let (head, head_commit) = r.head().unwrap_or_default();
                let operation = r.operation().ok().flatten();
                let interactive_rebase = operation.as_deref() == Some("rebase") && r.is_interactive_rebase();
                let resolved_conflicts = operation
                    .as_ref()
                    .and_then(|_| r.resolved_conflicts().ok())
                    .unwrap_or_default()
                    .into_iter()
                    .map(Into::into)
                    .collect();
                let (refs_version, has_tags) = match r.refs_state() {
                    Ok((v, t)) => (Some(v), Some(t)),
                    Err(_) => (None, None),
                };
                VcsRoot {
                    root: r.root().to_path_buf().into(),
                    branch_root: branch_root.copied().unwrap_or_else(|| r.root()).to_path_buf().into(),
                    kind: VcsKind::Git,
                    operation,
                    interactive_rebase,
                    head,
                    head_commit,
                    shallow: r.is_shallow().unwrap_or(false),
                    lfs: r.uses_lfs(),
                    uninitialized_submodules: r
                        .uninitialized_submodules()
                        .unwrap_or_default()
                        .iter()
                        .map(|p| ide_core::ipc_path::to_ipc(p))
                        .collect(),
                    has_remotes: r.has_remotes().ok(),
                    resolved_conflicts,
                    unavailable: false,
                    deleted: false,
                    refs_version,
                    has_tags,
                    searching: false,
                }
            })
            .collect();
        Ok(out)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_refresh_roots(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.refresh_repositories();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_status(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<Vec<FileStatus>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repos().status()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_status_paths(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
) -> IdeResult<Vec<FileStatus>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        if paths.is_empty() { project.repos().status() } else { project.repos().status_paths(&paths) }
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_ignored_files(window: Window, host: State<'_, Arc<GitHost>>) -> IdeResult<Vec<FileStatus>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repos().ignored_files()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_branch_info(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<BranchInfo> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.branch_info()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_branches(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<Branch>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.branches()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_stashes(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<Stash>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.stashes()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_tags(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.tags()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_log(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    query: LogQuery,
) -> IdeResult<Vec<Commit>> {
    let project = host.project(window.label())?;
    let cache = log_cache_dir(&host);
    let request = query.request;
    let cancel = request.map_or_else(ide_core::CancellationToken::new, |id| host.begin_request(id));
    let result = host
        .blocking(move || {
            project.with_repo_at(repo.as_deref(), |r| {
                if !query.list_only {
                    r.enable_log_index(&cache);
                }
                r.log_cancellable(&query, &cancel)
            })
        })
        .await;
    if let Some(id) = request {
        host.end_request(id);
    }
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_not_cherry_picked(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    source: String,
    target: String,
    request: RequestId,
) -> IdeResult<Option<Vec<String>>> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || project.repo_at(repo.as_deref())?.not_cherry_picked(&source, &target, &cancel))
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_log_details(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    revision: String,
) -> IdeResult<LogDetails> {
    let project = host.project(window.label())?;
    let cache = log_cache_dir(&host);
    host.blocking(move || {
        project.with_repo_at(repo.as_deref(), |r| {
            r.enable_log_index(&cache);
            r.log_details(&revision)
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_log_details_batch(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    revisions: Vec<String>,
    request: RequestId,
) -> IdeResult<Vec<LogDetails>> {
    let project = host.project(window.label())?;
    let cache = log_cache_dir(&host);
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            project.with_repo_at(repo.as_deref(), |r| {
                r.enable_log_index(&cache);
                r.log_details_batch_cancellable(&revisions, &cancel)
            })
        })
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_invalidate_log_signatures(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: PathBuf,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        project.repo_at(Some(&repo))?.invalidate_log_signatures();
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_log_refs(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<BTreeMap<String, String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.log_refs()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_refs_version(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Option<u64>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.refs_state().map(|(v, _)| Some(v))).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_refs(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    ids: Vec<String>,
) -> IdeResult<BTreeMap<String, Vec<String>>> {
    let project = host.project(window.label())?;
    host.blocking(move || Ok(project.repo_at(repo.as_deref())?.commit_refs(&ids)?.into_iter().collect())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_log_users(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
) -> IdeResult<Vec<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.log_users()).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_revision_children(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    revision: String,
    directory: String,
) -> IdeResult<Vec<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.revision_children(&revision, &directory)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_revision_files(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    revision: String,
) -> IdeResult<Vec<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.revision_files(&revision)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_files(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    rev: String,
) -> IdeResult<Vec<ChangedFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.commit_files(&rev)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_file_change(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    rev: String,
    path: String,
) -> IdeResult<Option<ChangedFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.commit_file_change(&rev, &path)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commits_changes(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    commits: Vec<String>,
) -> IdeResult<Vec<RevisionChange>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.commits_changes(&commits)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_commit_selection_changes(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    commits: Vec<String>,
    request: RequestId,
) -> IdeResult<Vec<RevisionChange>> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || project.repo_at(repo.as_deref())?.commit_selection_changes(&commits, &cancel))
        .await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_file_at(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    rev: Option<String>,
) -> IdeResult<Option<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let encoding = project.vcs_encoding(&path, rev.as_deref());
        project.repo_of(&path)?.file_at(&path, rev.as_deref(), encoding)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_file_mode(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    rev: Option<String>,
) -> IdeResult<Option<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_of(&path)?.file_mode_at(&path, rev.as_deref())).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_image_at(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    rev: String,
) -> IdeResult<Option<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let mime = ide_vfs::image_mime(&path)
            .ok_or_else(|| IdeError::invalid(format!("{} is not a supported image", path.display())))?;
        let bytes = project
            .repo_of(&path)?
            .file_bytes_at_bounded(&path, &rev, ide_vfs::MAX_IMAGE_SIZE as usize)?;
        Ok(bytes.map(|b| format!("data:{mime};base64,{}", ide_vfs::base64(&b))))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_diff_entries(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    entries: Vec<DiffEntryRequest>,
) -> IdeResult<Vec<Option<DiffEntry>>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        Ok(entries
            .into_iter()
            .map(|DiffEntryRequest { path: IpcPath(path), rev }| {
                project.repo_of(&path).ok()?.diff_entry_at(&path, &rev).ok().flatten()
            })
            .collect())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_line_hunks(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
) -> IdeResult<Vec<LineHunk>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))?;
        let encoding = project.vcs_encoding(&path, None);
        project.repo_of(&path)?.line_hunks(&path, &text, false, encoding)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_staging_line_hunks(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    head_path: Option<PathBuf>,
) -> IdeResult<Option<StagingLineHunks>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))?;
        project.with_repo_of(&path, |repo| {
            repo.staging_line_hunks(
                &path,
                head_path.as_deref(),
                &text,
                ide_vfs::READ_ONLY_THRESHOLD as usize,
                |p, _bytes| project.vcs_encoding(p, None),
            )
        })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_diff_hunks(old_text: String, new_text: String) -> Vec<LineHunk> {
    tokio::task::spawn_blocking(move || diff_hunks(&old_text, &new_text))
        .await
        .unwrap_or_default()
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_diff_revisions(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    from: String,
    to: String,
) -> IdeResult<Vec<ChangedFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.diff_revisions(&from, &to)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_diff_with_worktree(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    rev: String,
) -> IdeResult<Vec<ChangedFile>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.diff_with_worktree(&rev)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_diff_numstat(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    from: String,
    to: String,
    paths: Vec<String>,
) -> IdeResult<Vec<FileLineStats>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.diff_numstat(&from, &to, &paths)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_blame(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    rev: Option<String>,
) -> IdeResult<Vec<BlameLine>> {
    let project = host.project(window.label())?;
    host.blocking(move || {
        let encoding = project.vcs_encoding(&path, rev.as_deref());
        project.repo_of(&path)?.blame(&path, None, rev.as_deref(), encoding)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_merge_base(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    a: String,
    b: String,
) -> IdeResult<Option<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.merge_base(&a, &b)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_has_commit(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    rev: String,
) -> IdeResult<bool> {
    let project = host.project(window.label())?;
    host.blocking(move || Ok(project.repo_at(repo.as_deref())?.has_commit(&rev))).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_has_hook(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
) -> IdeResult<bool> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.has_hook(&name)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_config_get(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    key: String,
) -> IdeResult<Option<String>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.config_get(&key)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_config_get_bool(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    key: String,
) -> IdeResult<Option<bool>> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.config_get_bool(&key)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_set_user_identity(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: Option<PathBuf>,
    name: String,
    email: String,
    global: bool,
) -> IdeResult<()> {
    let project = host.project(window.label())?;
    host.blocking(move || project.repo_at(repo.as_deref())?.set_user_identity(&name, &email, global)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_git_version(
    host: State<'_, Arc<GitHost>>,
    path: String,
) -> IdeResult<GitExecutableInfo> {
    host.blocking(move || {
        let exe = if path.trim().is_empty() { None } else { Some(PathBuf::from(path.trim())) };
        let version = git_version(exe.as_deref())?;
        let resolved = exe
            .or_else(detected_git_executable)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "git".to_owned());
        Ok(GitExecutableInfo { version, path: resolved })
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_init(host: State<'_, Arc<GitHost>>, dir: PathBuf) -> IdeResult<()> {
    host.blocking(move || init(&dir)).await
}

#[tauri::command]
#[specta::specta]
pub async fn vcs_lfs_status(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    repo: PathBuf,
    request: RequestId,
) -> IdeResult<LfsStatus> {
    let project = host.project(window.label())?;
    let cancel = host.begin_request(request);
    let result = host.blocking(move || project.repo_at(Some(&repo))?.lfs_status(&cancel)).await;
    host.end_request(request);
    result
}

#[tauri::command]
#[specta::specta]
pub async fn diff_external_tool(
    host: State<'_, Arc<GitHost>>,
    left: ExternalDiffSide,
    right: ExternalDiffSide,
    title: String,
) -> IdeResult<()> {
    let settings = host.global_settings.effective().external_diff;
    host.blocking(move || launch_external_diff(&settings, &left, &right, &title)).await
}
