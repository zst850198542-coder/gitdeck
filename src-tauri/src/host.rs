use crate::requests::Requests;
use crate::settings::SettingsStore;
use ide_core::{CancellationToken, IdeError, IdeEvent, IdeResult, RequestId, SharedSink};
use ide_vcs::{MetadataWatch, Repo, Repos};
use ide_vfs::Watcher;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// Entry in GitDeck's persisted recent repositories list.
#[derive(Clone, Debug, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecentProject {
    pub path: ide_core::IpcPath,
    pub name: String,
    pub opened_at_ms: Option<u64>,
    pub branch: Option<String>,
    #[serde(default)]
    pub missing: bool,
}

fn apply_git_settings(repos: &Repos, settings: &SettingsStore) {
    let git = settings.effective().vcs.git;
    let exe_trimmed = git.executable.trim();
    let exe = (!exe_trimmed.is_empty()).then(|| Path::new(exe_trimmed));
    for repo in repos.all() {
        repo.set_execution_allowed(true);
        repo.set_cli_status(git.cli_status);
        repo.set_git_executable(exe);
    }
}

fn open_trusted_repos(root: &Path, settings: &SettingsStore) -> IdeResult<Repos> {
    let repos = Repos::enclosing(root)?;
    apply_git_settings(&repos, settings);
    Ok(repos)
}

/// Lightweight project state: only Git repositories, metadata watcher, and working-tree watcher.
/// No code indexing, no LSP, no DAP, no database/HTTP/agent subsystems.
pub struct GitProject {
    pub root: PathBuf,
    pub repos: Arc<RwLock<Repos>>,
    #[allow(dead_code)]
    pub settings: Arc<SettingsStore>,
    pub sink: SharedSink,
    pub status_epoch: Arc<AtomicU64>,
    pub _git_metadata: Option<Arc<MetadataWatch>>,
    pub _watcher: Option<Watcher>,
    #[allow(dead_code)]
    pub external_logs: RwLock<Vec<Arc<Repo>>>,
}

impl GitProject {
    pub fn repos(&self) -> Repos {
        let repos = self.repos.read().clone();
        apply_git_settings(&repos, &self.settings);
        repos
    }

    pub fn repo_of(&self, path: &Path) -> IdeResult<Arc<Repo>> {
        let repos = self.repos();
        repos
            .for_path(path)
            .cloned()
            .or_else(|| repos.primary().cloned())
            .ok_or_else(|| IdeError::unavailable("project is not a git repository"))
    }

    pub fn repo_at(&self, root: Option<&Path>) -> IdeResult<Arc<Repo>> {
        let repos = self.repos();
        match root {
            Some(r) => {
                let canon = ide_core::canonicalize(r).unwrap_or_else(|_| r.to_path_buf());
                repos
                    .all()
                    .iter()
                    .find(|repo| repo.root() == r || repo.root() == canon)
                    .cloned()
                    .ok_or_else(|| IdeError::not_found(format!("no git repository at {}", r.display())))
            }
            None => repos.primary().cloned().ok_or_else(|| IdeError::unavailable("project is not a git repository")),
        }
    }

    pub fn refresh_repositories(&self) {
        if let Ok(fresh) = open_trusted_repos(&self.root, &self.settings) {
            *self.repos.write() = fresh;
            self.status_epoch.fetch_add(1, Ordering::AcqRel);
            self.sink.emit(IdeEvent::VcsChanged { root: self.root.clone().into() });
        }
    }

    pub fn with_repo_at<T>(&self, root: Option<&Path>, f: impl FnOnce(&Repo) -> IdeResult<T>) -> IdeResult<T> {
        let repo = self.repo_at(root)?;
        f(&repo)
    }

    pub fn with_repo_of<T>(&self, path: &Path, f: impl FnOnce(&Repo) -> IdeResult<T>) -> IdeResult<T> {
        let repo = self.repo_of(path)?;
        f(&repo)
    }

    pub fn shelf_dir(&self) -> PathBuf {
        ide_core::project_dir::path(&self.root, "shelf")
    }

    pub fn changelists_file(&self) -> PathBuf {
        ide_core::project_dir::path(&self.root, "changelists.json")
    }

    pub fn keep_private(&self) {
        let _ = ide_vcs::changelists::ensure_ignored(
            &ide_core::project_dir::path(&self.root, ""),
            &["/shelf/", "/changelists.json"],
        );
    }

    pub fn vcs_encoding(&self, _path: &Path, _rev: Option<&str>) -> ide_vcs::TextEncoding {
        ide_vcs::TextEncoding::from(encoding_rs::UTF_8)
    }

    pub fn per_repo<F>(&self, paths: &[PathBuf], f: F) -> IdeResult<()>
    where
        F: Fn(&Repo, &[PathBuf]) -> IdeResult<()>,
    {
        let groups = self.repos().group(paths);
        if groups.is_empty() {
            return self.with_repo_at(None, |r| f(r, paths));
        }
        for (repo, group_paths) in groups {
            f(&repo, &group_paths)?;
        }
        Ok(())
    }

    pub fn notify_vcs_changed(&self) {
        self.status_epoch.fetch_add(1, Ordering::AcqRel);
        self.sink.emit(IdeEvent::VcsChanged { root: self.root.clone().into() });
    }
}

/// Shared host state for GitDeck's single-window multi-repository desktop shell.
pub struct GitHost {
    #[allow(dead_code)]
    pub config_dir: PathBuf,
    #[allow(dead_code)]
    pub data_dir: PathBuf,
    pub local_data_dir: PathBuf,
    pub global_settings: Arc<SettingsStore>,
    pub runtime: tokio::runtime::Handle,
    pub requests: Arc<Requests>,
    pub sink_for: Arc<dyn Fn(&str) -> SharedSink + Send + Sync>,
    projects: RwLock<HashMap<String, Arc<GitProject>>>,
    recents: Mutex<Vec<RecentProject>>,
    recents_file: PathBuf,
}

impl GitHost {
    pub fn new(
        config_dir: PathBuf,
        data_dir: PathBuf,
        local_data_dir: PathBuf,
        runtime: tokio::runtime::Handle,
        sink_for: Arc<dyn Fn(&str) -> SharedSink + Send + Sync>,
    ) -> Arc<Self> {
        let _ = std::fs::create_dir_all(&config_dir);
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&local_data_dir);
        let recents_file = config_dir.join("recent.json");
        let recents = std::fs::read_to_string(&recents_file)
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<RecentProject>>(&s).ok())
            .unwrap_or_default();
        let global_settings = Arc::new(SettingsStore::load(&config_dir));
        Arc::new(Self {
            config_dir,
            data_dir,
            local_data_dir,
            global_settings,
            runtime,
            requests: Arc::default(),
            sink_for,
            projects: RwLock::default(),
            recents: Mutex::new(recents),
            recents_file,
        })
    }

    pub async fn blocking<T, F>(&self, f: F) -> IdeResult<T>
    where
        T: Send + 'static,
        F: FnOnce() -> IdeResult<T> + Send + 'static,
    {
        self.runtime
            .spawn_blocking(f)
            .await
            .map_err(|e| IdeError::internal(format!("worker failed: {e}")))?
    }

    pub fn begin_request(&self, id: RequestId) -> CancellationToken {
        self.requests.begin(id)
    }

    pub fn end_request(&self, id: RequestId) {
        self.requests.end(id);
    }

    pub fn project(&self, window: &str) -> IdeResult<Arc<GitProject>> {
        self.projects
            .read()
            .get(window)
            .cloned()
            .ok_or_else(|| IdeError::unavailable("no repository is open in this window"))
    }

    pub fn open_project(&self, window: &str, path: &Path) -> IdeResult<Arc<GitProject>> {
        let root = ide_core::canonicalize(path)?;
        if !root.is_dir() {
            return Err(IdeError::not_found(format!("{} is not a directory", root.display())));
        }
        let sink = (self.sink_for)(window);
        let repos = Arc::new(RwLock::new(open_trusted_repos(&root, &self.global_settings)?));
        let status_epoch = Arc::new(AtomicU64::new(0));

        // Watch working tree changes (lightweight: only invalidates VCS status, no code indexing).
        let watcher = {
            let sink = sink.clone();
            let root_clone = root.clone();
            let epoch = status_epoch.clone();
            Watcher::start(
                &root,
                Vec::new(),
                sink.clone(),
                Box::new(move |batch| {
                    if !batch.created.is_empty()
                        || !batch.modified.is_empty()
                        || !batch.removed.is_empty()
                        || !batch.vcs.is_empty()
                    {
                        epoch.fetch_add(1, Ordering::AcqRel);
                        sink.emit(IdeEvent::VcsChanged { root: root_clone.clone().into() });
                    }
                }),
            )
            .ok()
        };

        let git_metadata = MetadataWatch::new({
            let sink = sink.clone();
            let root_clone = root.clone();
            let epoch = status_epoch.clone();
            move |_paths| {
                epoch.fetch_add(1, Ordering::AcqRel);
                sink.emit(IdeEvent::VcsChanged { root: root_clone.clone().into() });
            }
        })
        .ok()
        .map(Arc::new);
        if let Some(mw) = &git_metadata {
            mw.set_repos(repos.read().all(), &root);
        }

        let project = Arc::new(GitProject {
            root: root.clone(),
            repos,
            settings: self.global_settings.clone(),
            sink,
            status_epoch,
            _git_metadata: git_metadata,
            _watcher: watcher,
            external_logs: RwLock::default(),
        });
        self.projects.write().insert(window.to_owned(), project.clone());
        self.record_recent(&root);
        Ok(project)
    }

    pub fn close_project(&self, window: &str) {
        self.projects.write().remove(window);
    }

    pub fn recent_projects(&self) -> Vec<RecentProject> {
        let mut items = self.recents.lock().clone();
        for item in &mut items {
            let p = Path::new(&item.path.0);
            item.missing = !p.is_dir();
            if !item.missing {
                item.branch = Repo::discover(p)
                    .ok()
                    .flatten()
                    .and_then(|r| r.head().ok().and_then(|(b, sha)| b.or_else(|| sha.map(|s| s.chars().take(7).collect()))));
            }
        }
        items
    }

    fn record_recent(&self, root: &Path) {
        let name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .ok();
        let mut list = self.recents.lock();
        list.retain(|r| r.path.0 != root);
        list.insert(
            0,
            RecentProject { path: root.to_path_buf().into(), name, opened_at_ms: now, branch: None, missing: false },
        );
        list.truncate(50);
        if let Ok(text) = serde_json::to_string_pretty(&*list) {
            let _ = std::fs::write(&self.recents_file, text);
        }
    }
}
