use crate::{
    automation::Rule,
    i18n::{self as tr, Builtin, Language},
    mode::{Limit, Plan, Session},
    policy::Protection,
    ui::theme::Appearance,
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Profile {
    pub id: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builtin: Option<Builtin>,
    pub plan: Plan,
    pub pinned: bool,
}

impl Profile {
    fn name_matches(&self, name: &str) -> bool {
        match self.builtin {
            Some(builtin) => builtin
                .names()
                .iter()
                .any(|label| label.eq_ignore_ascii_case(name)),
            None => self.name.eq_ignore_ascii_case(name),
        }
    }

    pub fn label(&self) -> &str {
        match self.builtin {
            Some(builtin) => builtin.label(),
            None => &self.name,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    pub manual: Session,
    pub appearance: Appearance,
    pub language: Language,
    pub notify: bool,
    pub reduce_motion: bool,
    pub protection: Protection,
    pub profiles: Vec<Profile>,
    pub rules: Vec<Rule>,
}

impl Default for Settings {
    fn default() -> Self {
        let profiles = [
            (Builtin::Everyday, true, Limit::Unlimited),
            (Builtin::Reading, true, Limit::Countdown(2700)),
            (Builtin::Presentation, true, Limit::Countdown(7200)),
            (Builtin::Download, false, Limit::Countdown(28800)),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (builtin, display, limit))| Profile {
            id: index as u32 + 1,
            name: String::new(),
            builtin: Some(builtin),
            plan: Plan {
                display,
                limit,
                lid: false,
            },
            pinned: false,
        })
        .collect();
        Self {
            profiles,
            rules: Vec::new(),
            protection: Protection::default(),
            manual: Session::default(),
            appearance: Appearance::System,
            language: Language::System,
            notify: false,
            reduce_motion: false,
        }
    }
}

impl Settings {
    pub fn current_profile(&self) -> Option<&Profile> {
        self.profile(self.manual.scene_id()?)
            .ok()
            .filter(|profile| profile.plan == self.manual.plan)
    }

    pub fn scene_title(&self) -> String {
        if let Some(profile) = self.current_profile() {
            self.profile_title(profile)
        } else if self.manual.is_scene() {
            tr::custom_scene().into()
        } else {
            tr::default_plan().into()
        }
    }

    pub fn scene_prompt(&self, id: u32) -> Option<String> {
        let profile = self.profile(id).ok()?;
        let name = self.profile_title(profile);
        let question = if self.current_profile() == Some(profile) {
            tr::restart_with(name)
        } else {
            tr::replace_with(name)
        };
        Some(format!(
            "{question}\n{} · {}",
            profile.plan.limit.label(),
            profile.plan.behavior()
        ))
    }

    pub fn delete_profile(&mut self, id: u32) -> Result<(), String> {
        if self.rules.iter().any(|rule| rule.profile == id) {
            return Err(tr::profile_in_use().into());
        }
        self.profiles.retain(|profile| profile.id != id);
        if self.manual.scene_id() == Some(id) {
            self.manual.detach_scene();
        }
        Ok(())
    }

    pub fn profile_title(&self, profile: &Profile) -> String {
        let name = profile.label();
        if profile.builtin.is_none()
            && (name.eq_ignore_ascii_case(tr::custom_scene())
                || name.eq_ignore_ascii_case(tr::default_plan())
                || self.profiles.iter().any(|other| {
                    other.id != profile.id && other.label().eq_ignore_ascii_case(name)
                }))
        {
            format!("#{} · {name}", profile.id)
        } else {
            name.to_owned()
        }
    }

    pub fn save_rule(&mut self, mut rule: Rule) -> Result<u32, String> {
        rule.validate(self)?;
        let id = if rule.id == 0 {
            if self.rules.len() >= 64 {
                return Err(tr::rule_limit().into());
            }
            let id = self
                .rules
                .iter()
                .map(|existing| existing.id)
                .max()
                .unwrap_or_default()
                .checked_add(1)
                .ok_or_else(tr::rule_id)?;
            rule.id = id;
            self.rules.push(rule);
            id
        } else {
            let id = rule.id;
            let current = self
                .rules
                .iter_mut()
                .find(|item| item.id == id)
                .ok_or_else(tr::rule_gone)?;
            *current = rule;
            id
        };
        Ok(id)
    }

    pub fn profile(&self, id: u32) -> Result<&Profile, String> {
        self.profiles
            .iter()
            .find(|item| item.id == id)
            .ok_or_else(|| tr::profile_missing().into())
    }

    pub fn save_profile(&mut self, mut profile: Profile) -> Result<(), String> {
        profile.name = profile.name.trim().to_owned();
        if profile.builtin.is_some() && !profile.name.is_empty() {
            profile.builtin = None;
        }
        if profile.label().is_empty()
            || profile.label().chars().count() > 32
            || profile.label().chars().any(char::is_control)
        {
            return Err(tr::profile_length().into());
        }
        profile.plan.limit.validate()?;
        if self.profiles.iter().any(|item| {
            item.id != profile.id
                && (item.name_matches(profile.label()) || profile.name_matches(item.label()))
        }) {
            return Err(tr::profile_duplicate().into());
        }
        if profile.id == 0 {
            profile.id = self
                .profiles
                .iter()
                .map(|item| item.id)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .filter(|id| *id < 60000)
                .ok_or_else(tr::profile_id)?;
            if self.profiles.len() >= 64 {
                return Err(tr::profile_limit().into());
            }
            self.profiles.push(profile);
        } else {
            let item = self
                .profiles
                .iter_mut()
                .find(|item| item.id == profile.id)
                .ok_or_else(tr::profile_gone)?;
            *item = profile;
        }
        Ok(())
    }

    pub fn save_profile_at(&mut self, profile: Profile, position: usize) -> Result<(), String> {
        let id = profile.id;
        self.save_profile(profile)?;
        if let Some(index) = self.profiles.iter().position(|item| item.id == id)
            && index != position
        {
            let saved = self.profiles.remove(index);
            self.profiles
                .insert(position.min(self.profiles.len()), saved);
        }
        Ok(())
    }

    fn legacy(content: &str) -> Self {
        let mut settings = Self::default();
        let session = &mut settings.manual;
        let mut left = None;
        for line in content.lines() {
            if let Some(mode) = line.strip_prefix("mode=") {
                session.plan.display = !matches!(mode, "system_only" | "block_lid_sleep");
                session.plan.lid = mode == "block_lid_sleep";
                session.plan.limit = match mode {
                    "timed_30" => Limit::Countdown(1800),
                    "timed_60" => Limit::Countdown(3600),
                    "timed_120" => Limit::Countdown(7200),
                    _ => Limit::Unlimited,
                };
            } else if let Some(value) = line.strip_prefix("remaining=") {
                left = value.parse().ok();
            }
        }
        if let Limit::Countdown(duration) = session.plan.limit {
            session.remaining = left.filter(|seconds| *seconds > 0 && *seconds <= duration);
        }
        settings
    }
}

pub(crate) struct Config {
    dir: PathBuf,
}

impl Config {
    pub fn new() -> Self {
        let base = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            dir: base.join("Caffeine"),
        }
    }

    pub fn lid_backup_path(&self) -> PathBuf {
        self.dir.join("lid-settings-backup.txt")
    }

    pub fn load(&self) -> Result<Settings, String> {
        match fs::read(self.dir.join("settings.json")) {
            Ok(bytes) => {
                let mut settings: Settings =
                    serde_json::from_slice(&bytes).map_err(tr::config_load)?;
                settings.manual.plan.limit.validate()?;
                settings.manual.defaults().limit.validate()?;
                if settings.rules.len() > 64 {
                    return Err(tr::rule_limit().into());
                }
                for (index, rule) in settings.rules.iter().enumerate() {
                    rule.validate(&settings)?;
                    if rule.id == 0
                        || settings.rules[..index]
                            .iter()
                            .any(|item| item.id == rule.id)
                    {
                        return Err(tr::rule_id().into());
                    }
                }
                if settings.protection.threshold > 100 || settings.profiles.len() > 64 {
                    return Err(tr::invalid_config().into());
                }
                for (index, profile) in settings.profiles.iter().enumerate() {
                    profile.plan.limit.validate()?;
                    if profile.id == 0
                        || profile.id >= 60000
                        || profile.label().trim().is_empty()
                        || profile.label().chars().count() > 32
                        || profile.label().chars().any(char::is_control)
                        || (profile.builtin.is_some() && !profile.name.is_empty())
                        || settings.profiles[..index]
                            .iter()
                            .any(|other| other.id == profile.id)
                    {
                        return Err(tr::invalid_config().into());
                    }
                }
                settings.manual.active = false;
                settings.manual.normalize();
                if let Some(id) = settings.manual.scene_id()
                    && settings.profile(id).is_err()
                {
                    settings.manual.detach_scene();
                }
                Ok(settings)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match fs::read_to_string(self.dir.join("state.txt")) {
                    Ok(content) => Ok(Settings::legacy(&content)),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        Ok(Settings::default())
                    }
                    Err(error) => Err(tr::config_migrate(error)),
                }
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
        let temporary = self.dir.join("settings.tmp");
        fs::create_dir_all(&self.dir)
            .and_then(|_| fs::write(&temporary, bytes))
            .and_then(|_| fs::rename(temporary, self.dir.join("settings.json")))
            .map_err(tr::config_save)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_timers_and_lid_settings_migrate_paused() {
        let settings = Settings::legacy("mode=timed_60\nremaining=123");
        assert_eq!(settings.manual.remaining, Some(123));
        assert!(!settings.manual.active);
        let lid = Settings::legacy("mode=block_lid_sleep\nremaining=42");
        assert!(lid.manual.plan.lid && !lid.manual.plan.display);
        assert_eq!(lid.manual.remaining, None);
    }

    #[test]
    fn profile_order_changes_only_on_a_valid_save() {
        let mut settings = Settings::default();
        let mut profile = settings.profiles[0].clone();
        profile.builtin = None;
        profile.name = "   ".into();
        assert!(settings.save_profile_at(profile.clone(), 2).is_err());
        assert_eq!(settings, Settings::default());
        profile.name = "Work".into();
        settings.save_profile_at(profile, 2).unwrap();
        assert_eq!(
            settings
                .profiles
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>(),
            [2, 3, 1, 4]
        );
        assert_eq!(settings.profiles[2].label(), "Work");
    }

    #[test]
    fn profile_identity_survives_rename_and_rejects_duplicates() {
        let mut settings = Settings::default();
        let mut profile = settings.profiles[0].clone();
        profile.id = 0;
        assert!(settings.save_profile(profile.clone()).is_err());
        profile.name = "编译".into();
        settings.save_profile(profile).unwrap();
        let mut edited = settings.profiles.last().unwrap().clone();
        let id = edited.id;
        edited.name = "编译项目".into();
        settings.save_profile(edited).unwrap();
        assert_eq!(settings.profile(id).unwrap().name, "编译项目");
    }

    #[test]
    fn builtins_keep_distinct_names_after_language_changes() {
        let mut settings = Settings::default();
        for name in ["reading", "阅读", "Everyday", "会议演示"] {
            let custom = Profile {
                id: 0,
                name: name.into(),
                builtin: None,
                plan: Plan::default(),
                pinned: false,
            };
            assert!(settings.save_profile(custom).is_err());
        }
        let mut custom = settings.profiles[0].clone();
        custom.id = 5;
        custom.name = custom.label().into();
        custom.builtin = None;
        assert!(settings.profile_title(&custom).starts_with("#5"));
    }

    #[test]
    fn scene_selection_tracks_identity_and_never_writes_back() {
        let mut settings = Settings::default();
        assert!(settings.current_profile().is_none());
        let profile = settings.profiles[3].clone();
        let mut duplicate = profile.clone();
        duplicate.id = 9;
        duplicate.name = "Mirror".into();
        duplicate.builtin = None;
        settings.profiles.insert(0, duplicate);
        settings
            .manual
            .start_scene(profile.id, profile.plan)
            .unwrap();
        assert_eq!(settings.current_profile(), Some(&profile));
        settings.manual.extend().unwrap();
        assert_eq!(settings.current_profile(), Some(&profile));
        settings.manual.set_behavior(true, true);
        assert!(settings.current_profile().is_none());
        assert!(settings.manual.is_scene());
        assert_eq!(settings.profile(profile.id).unwrap(), &profile);
        settings.manual.set_behavior(false, false);
        assert_eq!(settings.current_profile(), Some(&profile));
        let mut edited = profile.clone();
        edited.plan.limit = Limit::Countdown(45);
        settings.save_profile(edited).unwrap();
        assert!(settings.current_profile().is_none());
        assert_eq!(settings.manual.plan, profile.plan);
        settings.delete_profile(profile.id).unwrap();
        settings.profiles.push(profile);
        assert!(settings.current_profile().is_none());
        settings.manual.stop();
        assert!(!settings.manual.is_scene());
        assert_eq!(settings.manual.plan, Plan::default());
    }

    #[test]
    fn a_paused_scene_and_its_defaults_survive_restart() {
        let config = Config {
            dir: std::env::temp_dir().join(format!("caffeine-scene-{}", std::process::id())),
        };
        let mut settings = Settings::default();
        settings
            .manual
            .change_limit(Limit::Countdown(900), 0, false)
            .unwrap();
        let defaults = settings.manual.plan;
        let profile = settings.profiles[3].clone();
        settings
            .manual
            .start_scene(profile.id, profile.plan)
            .unwrap();
        settings.manual.extend().unwrap();
        settings.manual.pause();
        config.save(&settings).unwrap();
        let mut saved = config.load().unwrap();
        assert!(!saved.manual.active);
        assert_eq!(saved.manual.remaining, settings.manual.remaining);
        assert_eq!(saved.current_profile(), Some(&profile));
        saved.manual.resume_saved(saved.manual.generation).unwrap();
        saved.manual.stop();
        assert_eq!(saved.manual.plan, defaults);
        fs::remove_file(config.dir.join("settings.json")).unwrap();
        fs::remove_dir(config.dir).unwrap();
    }

    #[test]
    fn settings_replace_and_reload_without_auto_starting() {
        let config = Config {
            dir: std::env::temp_dir().join(format!("caffeine-test-{}", std::process::id())),
        };
        let mut settings = Settings::default();
        config.save(&settings).unwrap();
        settings.manual.resume().unwrap();
        settings.appearance = Appearance::Dark;
        settings.language = Language::English;
        config.save(&settings).unwrap();
        let saved = config.load().unwrap();
        assert!(!saved.manual.active);
        assert!(!saved.manual.in_progress());
        assert_eq!(saved.appearance, Appearance::Dark);
        assert_eq!(saved.language, Language::English);
        fs::remove_file(config.dir.join("settings.json")).unwrap();
        fs::remove_dir(config.dir).unwrap();
    }
}
