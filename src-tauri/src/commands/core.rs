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

fn decode_xml_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn jetbrains_config_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        roots.push(cfg.join("JetBrains"));
    }
    if let Some(home) = dirs::home_dir() {
        let mac = home.join("Library/Application Support/JetBrains");
        if mac.is_dir() && !roots.contains(&mac) {
            roots.push(mac);
        }
        let linux = home.join(".config/JetBrains");
        if linux.is_dir() && !roots.contains(&linux) {
            roots.push(linux);
        }
    }
    roots
}

fn parse_jetbrains_recent_xml(xml: &str, home: Option<&std::path::Path>) -> Vec<(String, u64)> {
    let home_str = home.map(|p| p.to_string_lossy().replace('\\', "/"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find("<entry key=\"") {
        let after = &rest[pos + "<entry key=\"".len()..];
        let Some(end_key) = after.find('"') else { break };
        let raw_key = decode_xml_entities(&after[..end_key]);
        let after_key = &after[end_key + 1..];

        // Distinguish self-closing `<entry key="..." />` from `<entry key="...">...</entry>`.
        let Some(tag_end) = after_key.find('>') else { break };
        let self_closing = after_key[..tag_end].trim_end().ends_with('/');
        let (block, next_rest) = if self_closing {
            ("", &after_key[tag_end + 1..])
        } else {
            let body = &after_key[tag_end + 1..];
            match body.find("</entry>") {
                Some(close) => (&body[..close], &body[close + "</entry>".len()..]),
                None => (body, ""),
            }
        };

        let read_ts = |name: &str| -> u64 {
            let marker = format!("name=\"{name}\" value=\"");
            let Some(tp) = block.find(&marker) else { return 0 };
            let t_after = &block[tp + marker.len()..];
            let Some(t_end) = t_after.find('"') else { return 0 };
            t_after[..t_end].parse::<u64>().unwrap_or(0)
        };
        let ts = {
            let act = read_ts("activationTimestamp");
            if act > 0 { act } else { read_ts("projectOpenTimestamp") }
        };

        let mut resolved = raw_key.replace('\\', "/");
        if let Some(ref h) = home_str {
            resolved = resolved.replace("$USER_HOME$", h.trim_end_matches('/'));
        }
        if !resolved.contains('$') {
            let cleaned = resolved.trim().trim_end_matches('/').to_owned();
            if !cleaned.is_empty() {
                out.push((cleaned, ts));
            }
        }
        rest = next_rest;
    }
    out
}

#[tauri::command]
#[specta::specta]
pub async fn recent_jetbrains_projects(host: State<'_, Arc<GitHost>>) -> IdeResult<Vec<RecentProject>> {
    let h = host.inner().clone();
    h.blocking(move || {
        let home = dirs::home_dir();
        let mut by_path: std::collections::HashMap<String, (String, u64)> = std::collections::HashMap::new();
        for base in jetbrains_config_roots() {
            let Ok(entries) = std::fs::read_dir(&base) else { continue };
            for entry in entries.flatten() {
                let dir_name = entry.file_name().to_string_lossy().into_owned();
                if dir_name.ends_with("-backup") {
                    continue;
                }
                let xml_path = entry.path().join("options/recentProjects.xml");
                let Ok(xml) = std::fs::read_to_string(&xml_path) else { continue };
                for (path, ts) in parse_jetbrains_recent_xml(&xml, home.as_deref()) {
                    let key = if cfg!(windows) { path.to_lowercase() } else { path.clone() };
                    by_path
                        .entry(key)
                        .and_modify(|(_, prev_ts)| {
                            if ts > *prev_ts {
                                *prev_ts = ts;
                            }
                        })
                        .or_insert((path, ts));
                }
            }
        }
        let mut by_root: std::collections::HashMap<String, (RecentProject, u64)> = std::collections::HashMap::new();
        for (_, (path_str, ts)) in by_path {
            let p = PathBuf::from(&path_str);
            if !p.is_dir() {
                continue;
            }
            let Some(repo) = ide_vcs::Repo::discover(&p).ok().flatten() else {
                continue;
            };
            let root = repo.root().to_path_buf();
            let root_key = root.to_string_lossy().replace('\\', "/");
            let root_key = if cfg!(windows) { root_key.to_lowercase() } else { root_key };
            if let Some((existing, prev_ts)) = by_root.get_mut(&root_key) {
                if ts > *prev_ts {
                    *prev_ts = ts;
                    existing.opened_at_ms = (ts > 0).then_some(ts);
                }
                continue;
            }
            let name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let branch = repo
                .head()
                .ok()
                .and_then(|(b, sha)| b.or_else(|| sha.map(|s| s.chars().take(7).collect())));
            by_root.insert(
                root_key,
                (
                    RecentProject {
                        path: root.into(),
                        name,
                        opened_at_ms: (ts > 0).then_some(ts),
                        branch,
                        missing: false,
                    },
                    ts,
                ),
            );
        }
        let mut found: Vec<(RecentProject, u64)> = by_root.into_values().collect();
        found.sort_by(|a, b| b.1.cmp(&a.1));
        Ok(found.into_iter().map(|(item, _)| item).collect())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub fn cancel_request(host: State<'_, Arc<GitHost>>, id: RequestId) {
    host.requests.cancel(id);
}

#[tauri::command]
#[specta::specta]
pub async fn fs_probe(host: State<'_, Arc<GitHost>>, path: PathBuf) -> IdeResult<ide_vfs::FileProbe> {
    host.blocking(move || ide_vfs::probe(&path)).await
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
pub fn fs_entry_kind(path: PathBuf) -> IdeResult<Option<String>> {
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(IdeError::internal(format!("stat {}: {e}", path.display()))),
    };
    let kind = if meta.is_dir() {
        "dir"
    } else if meta.is_symlink() {
        "symlink"
    } else {
        "file"
    };
    Ok(Some(kind.to_owned()))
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

#[tauri::command]
#[specta::specta]
pub async fn fs_delete(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    path: PathBuf,
    permanently: Option<bool>,
) -> IdeResult<()> {
    let project = host.project(window.label()).ok();
    let permanent = permanently == Some(true);
    host.blocking(move || {
        if permanent {
            ide_vfs::delete_permanently(&path)?;
        } else {
            ide_vfs::delete(&path)?;
        }
        if let Some(p) = project {
            p.notify_vcs_changed();
        }
        Ok(())
    })
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn fs_delete_many(
    window: Window,
    host: State<'_, Arc<GitHost>>,
    paths: Vec<PathBuf>,
    permanently: bool,
    request: RequestId,
) -> IdeResult<Vec<Option<IdeError>>> {
    let project = host.project(window.label()).ok();
    let cancel = host.begin_request(request);
    let result = host
        .blocking(move || {
            let mut results = Vec::with_capacity(paths.len());
            let mut any_deleted = false;
            for path in paths {
                if cancel.is_cancelled() {
                    break;
                }
                let outcome = if permanently {
                    ide_vfs::delete_permanently(&path)
                } else {
                    ide_vfs::delete(&path)
                };
                match outcome {
                    Ok(()) => {
                        any_deleted = true;
                        results.push(None);
                    }
                    Err(e) => results.push(Some(e)),
                }
            }
            if any_deleted && let Some(p) = project {
                p.notify_vcs_changed();
            }
            Ok(results)
        })
        .await;
    host.end_request(request);
    result
}
