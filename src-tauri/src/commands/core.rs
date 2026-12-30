use crate::host::{GitHost, RecentProject};
use ide_core::settings::Settings;
use ide_core::{IdeError, IdeResult, IpcPath, RequestId};
use serde::Serialize;
use specta::Type;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{State, Window};

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    pub root: IpcPath,
    pub name: String,
    pub display_name: String,
    pub is_git: bool,
    pub trusted: bool,
    pub settings: Settings,
}

fn project_info(host: &GitHost, root: PathBuf) -> ProjectInfo {
    let name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let is_git = ide_vcs::Repo::discover(&root).ok().flatten().is_some();
    ProjectInfo {
        root: root.into(),
        display_name: name.clone(),
        name,
        is_git,
        trusted: true,
        settings: host.global_settings.effective(),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn open_project(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
) -> IdeResult<ProjectInfo> {
    let h = host.inner().clone();
    let h_run = h.clone();
    let label = window.label().to_owned();
    h.blocking(move || {
        let project = h_run.open_project(&label, &path)?;
        Ok(project_info(&h_run, project.root.clone()))
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn close_project(window: Window, host: State<'_, Arc<GitHost>>) {
    host.close_project(window.label());
}

#[tauri::command]
#[specta::specta]
pub fn project_current(window: Window, host: State<'_, Arc<GitHost>>) -> Option<ProjectInfo> {
    let project = host.project(window.label()).ok()?;
    Some(project_info(&host, project.root.clone()))
}

#[tauri::command]
#[specta::specta]
pub fn settings_get(host: State<'_, Arc<GitHost>>) -> Settings {
    host.global_settings.effective()
}

#[tauri::command]
#[specta::specta]
pub fn settings_get_global(host: State<'_, Arc<GitHost>>) -> Settings {
    host.global_settings.effective()
}

#[tauri::command]
#[specta::specta]
pub fn settings_set(host: State<'_, Arc<GitHost>>, settings: Settings) -> IdeResult<()> {
    host.global_settings.set(settings)
}

#[tauri::command]
#[specta::specta]
pub fn recent_projects(host: State<'_, Arc<GitHost>>) -> Vec<RecentProject> {
    host.recent_projects()
}

#[tauri::command]
#[specta::specta]
pub fn cancel_request(host: State<'_, Arc<GitHost>>, id: RequestId) {
    host.requests.cancel(id);
}

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FsProbe {
    pub exists: bool,
    pub is_dir: bool,
    pub is_file: bool,
}

#[tauri::command]
#[specta::specta]
pub fn fs_probe(path: PathBuf) -> FsProbe {
    let meta = std::fs::metadata(&path);
    match meta {
        Ok(m) => FsProbe { exists: true, is_dir: m.is_dir(), is_file: m.is_file() },
        Err(_) => FsProbe { exists: false, is_dir: false, is_file: false },
    }
}

#[tauri::command]
#[specta::specta]
pub async fn fs_read_text(host: State<'_, Arc<GitHost>>, path: PathBuf) -> IdeResult<String> {
    host.blocking(move || {
        std::fs::read_to_string(&path).map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))
    })
    .await
}

#[derive(Clone, Debug, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FsEntry {
    pub path: IpcPath,
    pub name: String,
    pub kind: String,
}

#[tauri::command]
#[specta::specta]
pub async fn fs_read_dir(host: State<'_, Arc<GitHost>>, path: PathBuf) -> IdeResult<Vec<FsEntry>> {
    host.blocking(move || {
        let mut entries = Vec::new();
        let dir = std::fs::read_dir(&path)
            .map_err(|e| IdeError::internal(format!("read_dir {}: {e}", path.display())))?;
        for entry in dir.flatten() {
            let entry_path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let kind = match entry.file_type() {
                Ok(ft) if ft.is_dir() => "dir",
                Ok(ft) if ft.is_symlink() => "symlink",
                _ => "file",
            }
            .to_owned();
            entries.push(FsEntry { path: entry_path.into(), name, kind });
        }
        entries.sort_by(|a, b| (b.kind == "dir").cmp(&(a.kind == "dir")).then_with(|| a.name.cmp(&b.name)));
        Ok(entries)
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn fs_entry_kind(path: PathBuf) -> Option<String> {
    let meta = std::fs::symlink_metadata(&path).ok()?;
    let kind = if meta.is_dir() {
        "dir"
    } else if meta.is_symlink() {
        "symlink"
    } else {
        "file"
    };
    Some(kind.to_owned())
}

#[tauri::command]
#[specta::specta]
pub async fn fs_read_image(host: State<'_, Arc<GitHost>>, path: PathBuf) -> IdeResult<String> {
    host.blocking(move || {
        let bytes = std::fs::read(&path).map_err(|e| IdeError::internal(format!("read {}: {e}", path.display())))?;
        use base64::Engine;
        Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
    })
    .await
}
