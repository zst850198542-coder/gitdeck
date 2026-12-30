use ide_core::settings::Settings;
use parking_lot::RwLock;
use std::path::{Path, PathBuf};

/// Lightweight persistent settings store for GitDeck.
pub struct SettingsStore {
    file: Option<PathBuf>,
    current: RwLock<Settings>,
}

impl SettingsStore {
    pub fn load(config_dir: &Path) -> Self {
        let file = config_dir.join("settings.json");
        let parsed = std::fs::read_to_string(&file)
            .ok()
            .and_then(|text| serde_json::from_str::<Settings>(&text).ok())
            .unwrap_or_default();
        Self { file: Some(file), current: RwLock::new(parsed) }
    }

    pub fn effective(&self) -> Settings {
        self.current.read().clone()
    }

    #[allow(dead_code)]
    pub fn read_effective<R>(&self, f: impl FnOnce(&Settings) -> R) -> R {
        f(&self.current.read())
    }

    pub fn set(&self, next: Settings) -> ide_core::IdeResult<()> {
        if let Some(file) = &self.file {
            if let Some(parent) = file.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let text = serde_json::to_string_pretty(&next)
                .map_err(|e| ide_core::IdeError::internal(format!("serialize settings: {e}")))?;
            std::fs::write(file, text)
                .map_err(|e| ide_core::IdeError::internal(format!("write settings: {e}")))?;
        }
        *self.current.write() = next;
        Ok(())
    }
}
