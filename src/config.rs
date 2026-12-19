use std::{fs, path::PathBuf};

use crate::mode::{Mode, Session};

pub(crate) struct Config {
    path: PathBuf,
}

impl Config {
    pub(crate) fn new() -> Self {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            path: base.join("Caffeine").join("state.txt"),
        }
    }

    pub(crate) fn lid_backup_path(&self) -> PathBuf {
        self.path.with_file_name("lid-settings-backup.txt")
    }

    pub(crate) fn load(&self) -> Session {
        let content = fs::read_to_string(&self.path).unwrap_or_default();
        let mut mode = None;
        let mut remaining = None;
        for line in content.lines() {
            if let Some(value) = line.strip_prefix("mode=") {
                mode = Mode::from_str(value);
            } else if let Some(value) = line.strip_prefix("remaining=") {
                remaining = value.parse::<u64>().ok();
            }
        }
        Session::new(mode, remaining)
    }

    pub(crate) fn save(&self, session: &Session) {
        let Some(parent) = self.path.parent() else {
            return;
        };
        let _ = fs::create_dir_all(parent);
        let content = format!(
            "mode={}\nremaining={}\n",
            session.last().map(Mode::as_str).unwrap_or(""),
            session
                .remaining()
                .map(|value| value.to_string())
                .unwrap_or_default()
        );
        let temporary = self.path.with_extension("tmp");
        if fs::write(&temporary, content).is_ok() {
            let _ = fs::rename(temporary, &self.path);
        }
    }
}
