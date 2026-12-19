use crate::{
    config::Settings,
    i18n as tr,
    mode::{Limit, Plan, Session, minute_now, time_label},
    policy::Supply,
    process::{self, Process, Watch},
};
use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum Trigger {
    Connected,
    Displays,
    Process(String),
    Schedule {
        start: u16,
        end: u16,
        weekdays: bool,
    },
}

impl Trigger {
    pub fn label(&self) -> String {
        match self {
            Self::Connected => tr::ac_trigger().into(),
            Self::Displays => tr::displays().into(),
            Self::Process(name) => tr::process_active(name),
            Self::Schedule {
                start,
                end,
                weekdays,
            } => format!(
                "{} {} – {}{}",
                if *weekdays {
                    tr::weekdays()
                } else {
                    tr::daily()
                },
                time_label(*start),
                if end < start { tr::tomorrow() } else { "" },
                time_label(*end)
            ),
        }
    }

    fn matches(&self, environment: &Environment<'_>) -> bool {
        match self {
            Self::Connected => environment.ac,
            Self::Displays => environment.displays,
            Self::Process(name) => environment.names.contains(&name.to_lowercase()),
            Self::Schedule {
                start,
                end,
                weekdays,
            } => {
                let minute = environment.minute;
                let overnight = start > end;
                let day = if overnight && minute < *end {
                    (environment.weekday + 6) % 7
                } else {
                    environment.weekday
                };
                (!*weekdays || day < 5)
                    && if overnight {
                        minute >= *start || minute < *end
                    } else {
                        minute >= *start && minute < *end
                    }
            }
        }
    }

    fn window(&self, environment: &Environment<'_>) -> i32 {
        match self {
            Self::Schedule { start, end, .. } if start > end && environment.minute < *end => {
                environment.day - 1
            }
            Self::Schedule { .. } => environment.day,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Rule {
    pub id: u32,
    pub trigger: Trigger,
    pub profile: u32,
    pub require_ac: bool,
    pub enabled: bool,
}

impl Rule {
    pub fn validate(&self, settings: &Settings) -> Result<(), String> {
        settings.profile(self.profile)?;
        match &self.trigger {
            Trigger::Schedule { start, end, .. }
                if *start >= 1440 || *end >= 1440 || start == end =>
            {
                Err(tr::invalid_range().into())
            }
            Trigger::Process(name)
                if name.trim().is_empty()
                    || name.len() > 255
                    || name.contains(['\\', '/'])
                    || !name.to_lowercase().ends_with(".exe")
                    || name.eq_ignore_ascii_case("caffeine.exe") =>
            {
                Err(tr::invalid_process().into())
            }
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Task {
    pub id: u64,
    pub rule: Option<u32>,
    pub label: String,
    pub session: Session,
}

struct Environment<'a> {
    ac: bool,
    displays: bool,
    minute: u16,
    weekday: u32,
    day: i32,
    names: &'a HashSet<String>,
}

#[derive(Default)]
pub(crate) struct Engine {
    pub tasks: Vec<Task>,
    latched: HashMap<u32, i32>,
    suppress_current: bool,
    suppress_lid: bool,
    scan_failed: bool,
    next: u64,
    watches: HashMap<u64, Watch>,
    names: HashSet<String>,
    scanned: Option<Instant>,
}

impl Engine {
    fn add(&mut self, label: String, plan: Plan, rule: Option<u32>) -> Result<u64, String> {
        if self.tasks.len() >= 128 {
            return Err(tr::too_many().into());
        }
        let mut session = Session::default();
        session.start(plan)?;
        self.next += 1;
        self.tasks.push(Task {
            id: self.next,
            rule,
            label,
            session,
        });
        Ok(self.next)
    }

    pub fn bind(&mut self, target: Process, plan: Plan) -> Result<(), String> {
        let watch = Watch::bind(&target)?;
        let id = self.add(format!("PID {} · {}", target.pid, target.name), plan, None)?;
        self.watches.insert(id, watch);
        Ok(())
    }

    pub fn cancel(&mut self, id: u64) {
        self.tasks.retain(|task| task.id != id);
        self.watches.remove(&id);
    }

    pub fn stop_all(&mut self) {
        self.tasks.clear();
        self.watches.clear();
    }

    pub fn stop_current(&mut self) {
        self.stop_all();
        self.suppress_current = true;
        self.scanned = None;
    }

    pub fn drop_lid_tasks(&mut self) {
        self.tasks.retain(|task| {
            if task.session.plan.lid {
                self.watches.remove(&task.id);
                false
            } else {
                true
            }
        });
    }

    pub fn restore_lid(&mut self) {
        for task in &mut self.tasks {
            task.session.plan.lid = false;
        }
        self.suppress_lid = true;
        self.scanned = None;
    }

    pub fn reset_rule(&mut self, id: u32) {
        self.latched.remove(&id);
        self.tasks.retain(|task| task.rule != Some(id));
        self.scanned = None;
    }

    pub fn advance(&mut self) {
        self.tasks.retain_mut(|task| {
            task.session.tick();
            let keep = task.session.active && self.watches.get(&task.id).is_none_or(Watch::running);
            if !keep {
                self.watches.remove(&task.id);
            }
            keep
        });
    }

    pub fn protect(&mut self, settings: &mut Settings, supply: Supply) -> Option<&'static str> {
        let mut reason = None;
        let guard = settings.protection;
        let manual = &mut settings.manual;
        if manual.active
            && let Some(blocked) = guard.block(supply, manual.plan)
        {
            reason = Some(blocked);
            manual.pause();
        }
        self.tasks.retain(|task| {
            if let Some(blocked) = guard.block(supply, task.session.plan) {
                reason = Some(blocked);
                self.watches.remove(&task.id);
                if let Some(id) = task.rule {
                    self.latched.remove(&id);
                }
                return false;
            }
            true
        });
        reason
    }

    pub fn desired(&self, manual: &Session) -> Option<Plan> {
        let mut combined = None;
        for session in std::iter::once(manual).chain(self.tasks.iter().map(|task| &task.session)) {
            if session.active {
                let plan = combined.get_or_insert(Plan {
                    display: false,
                    lid: false,
                    limit: Limit::Unlimited,
                });
                plan.display |= session.plan.display;
                plan.lid |= session.plan.lid;
            }
        }
        combined
    }

    pub fn cadence(&self, settings: &Settings, fallback: bool) -> u32 {
        if settings.manual.needs_tick()
            || !self.watches.is_empty()
            || self.tasks.iter().any(|task| task.session.needs_tick())
        {
            return 1000;
        }
        let mut seconds = 0;
        for rule in settings.rules.iter().filter(|rule| rule.enabled) {
            match rule.trigger {
                Trigger::Process(_) => return 4000,
                Trigger::Schedule { .. } => seconds = 15,
                _ => {}
            }
        }
        if seconds == 0
            && fallback
            && (self.desired(&settings.manual).is_some()
                || settings.rules.iter().any(|rule| rule.enabled))
        {
            seconds = 30;
        }
        seconds * 1000
    }

    pub fn evaluate(&mut self, settings: &Settings, supply: Supply) -> Result<(), String> {
        if !settings.rules.iter().any(|rule| rule.enabled) {
            self.suppress_current = false;
            self.suppress_lid = false;
            return Ok(());
        }
        let processes = settings
            .rules
            .iter()
            .any(|rule| rule.enabled && matches!(rule.trigger, Trigger::Process(_)));
        let mut scan_error = None;
        if processes
            && self
                .scanned
                .is_none_or(|last| last.elapsed() >= Duration::from_secs(4))
        {
            self.scanned = Some(Instant::now());
            match process::names() {
                Ok(names) => {
                    self.names = names;
                    self.scan_failed = false;
                }
                Err(error) => {
                    self.scan_failed = true;
                    scan_error = Some(error);
                }
            }
        }
        let now = Local::now();
        let names = std::mem::take(&mut self.names);
        let environment = Environment {
            ac: supply.ac == Some(true),
            displays: unsafe { GetSystemMetrics(SM_CMONITORS) } > 1,
            minute: minute_now(now),
            weekday: now.weekday().num_days_from_monday(),
            day: now.num_days_from_ce(),
            names: &names,
        };
        let result = self.reconcile(settings, supply, environment);
        self.names = names;
        result.and(scan_error.map_or(Ok(()), Err))
    }

    fn reconcile(
        &mut self,
        settings: &Settings,
        supply: Supply,
        environment: Environment<'_>,
    ) -> Result<(), String> {
        let suppress_all = std::mem::take(&mut self.suppress_current);
        let suppress_lid = std::mem::take(&mut self.suppress_lid);
        let mut starts = Vec::new();
        for rule in &settings.rules {
            let suppress = suppress_all
                || (suppress_lid
                    && settings
                        .profile(rule.profile)
                        .is_ok_and(|profile| profile.plan.lid));
            let eligible = rule.enabled && (!rule.require_ac || environment.ac);
            if eligible && self.scan_failed && matches!(rule.trigger, Trigger::Process(_)) {
                if suppress {
                    self.latched.insert(rule.id, 0);
                }
                continue;
            }
            let matched = eligible && rule.trigger.matches(&environment);
            let window = rule.trigger.window(&environment);
            if !matched || self.latched.get(&rule.id) != Some(&window) {
                if self.latched.remove(&rule.id).is_some() {
                    self.tasks.retain(|task| task.rule != Some(rule.id));
                }
                if matched {
                    if suppress {
                        self.latched.insert(rule.id, window);
                    } else {
                        starts.push((rule, window));
                    }
                }
            }
        }
        let mut result = Ok(());
        for (rule, window) in starts {
            let start = settings.profile(rule.profile).and_then(|profile| {
                if settings.protection.block(supply, profile.plan).is_none() {
                    self.add(String::new(), profile.plan, Some(rule.id))?;
                    self.latched.insert(rule.id, window);
                }
                Ok(())
            });
            if start.is_err() {
                result = start;
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_and_event_rules_do_not_poll_or_scan_processes() {
        let mut settings = Settings::default();
        let mut engine = Engine::default();
        assert_eq!(engine.cadence(&settings, false), 0);
        assert_eq!(engine.cadence(&settings, true), 0);
        settings.manual.resume().unwrap();
        assert_eq!(engine.cadence(&settings, false), 0);
        assert_eq!(engine.cadence(&settings, true), 30000);
        settings.rules.push(Rule {
            id: 1,
            enabled: true,
            profile: 1,
            require_ac: false,
            trigger: Trigger::Connected,
        });
        settings.rules.push(Rule {
            id: 2,
            enabled: false,
            profile: 1,
            require_ac: false,
            trigger: Trigger::Process("test.exe".into()),
        });
        engine.evaluate(&settings, Supply::default()).unwrap();
        assert!(engine.scanned.is_none());
        assert_eq!(engine.cadence(&settings, false), 0);
        settings.rules[1].enabled = true;
        assert_eq!(engine.cadence(&settings, false), 4000);
        settings
            .manual
            .start(Plan {
                limit: Limit::Countdown(60),
                ..Plan::default()
            })
            .unwrap();
        assert_eq!(engine.cadence(&settings, false), 1000);
        settings.manual.pause();
        assert_eq!(engine.cadence(&settings, false), 4000);
    }

    #[test]
    fn full_engine_releases_expired_conditions_before_starting_others() {
        let mut engine = Engine::default();
        let mut settings = Settings::default();
        for index in 0..127 {
            engine
                .add(index.to_string(), Plan::default(), None)
                .unwrap();
        }
        for (id, trigger) in [(1, Trigger::Connected), (2, Trigger::Displays)] {
            settings.rules.push(Rule {
                id,
                trigger,
                profile: 1,
                enabled: true,
                require_ac: false,
            });
        }
        let names = HashSet::new();
        for ac in [false, true] {
            let environment = Environment {
                ac,
                displays: !ac,
                day: 1,
                weekday: 1,
                minute: 1,
                names: &names,
            };
            engine
                .reconcile(&settings, Supply::default(), environment)
                .unwrap();
            assert_eq!(engine.tasks.len(), 128);
            assert_eq!(
                engine.tasks.last().unwrap().rule,
                Some(if ac { 1 } else { 2 })
            );
        }
        assert!(engine.add(String::new(), Plan::default(), None).is_err());
        engine.stop_current();
        assert!(engine.tasks.is_empty());
    }

    #[test]
    fn lid_restore_suppresses_only_current_lid_triggers() {
        let mut engine = Engine::default();
        let mut settings = Settings::default();
        settings.profiles[0].plan.lid = true;
        for id in [1, 2] {
            settings.rules.push(Rule {
                id,
                enabled: true,
                profile: id,
                trigger: Trigger::Connected,
                require_ac: false,
            });
        }
        let linked = engine
            .add("linked".into(), settings.profiles[0].plan, None)
            .unwrap();
        engine.restore_lid();
        for (ac, count, lid) in [
            (true, 2, false),
            (true, 2, false),
            (false, 1, false),
            (true, 3, true),
        ] {
            engine
                .evaluate(
                    &settings,
                    Supply {
                        ac: Some(ac),
                        ..Supply::default()
                    },
                )
                .unwrap();
            assert_eq!(engine.tasks.len(), count);
            assert_eq!(engine.tasks[0].id, linked);
            assert!(!engine.tasks[0].session.plan.lid);
            assert_eq!(engine.desired(&settings.manual).unwrap().lid, lid);
        }
    }

    #[test]
    fn lid_failure_keeps_other_sessions_alive() {
        let mut engine = Engine::default();
        let first = engine.add("manual".into(), Plan::default(), None).unwrap();
        engine
            .add(
                "lid".into(),
                Plan {
                    lid: true,
                    ..Plan::default()
                },
                Some(2),
            )
            .unwrap();
        engine.drop_lid_tasks();
        assert_eq!(engine.tasks.len(), 1);
        assert_eq!(engine.tasks[0].id, first);
    }

    #[test]
    fn stress_full_task_set() {
        let mut engine = Engine::default();
        let manual = Session::default();
        for index in 0..128 {
            engine
                .add(
                    index.to_string(),
                    Plan {
                        limit: Limit::Countdown(3600),
                        ..Plan::default()
                    },
                    None,
                )
                .unwrap();
        }
        let started = Instant::now();
        for _ in 0..10000 {
            engine.advance();
            assert!(engine.desired(&manual).is_some_and(|plan| plan.display));
        }
        println!(
            "128 tasks x 10000 update and merge cycles in {:?}",
            started.elapsed()
        );
        assert_eq!(engine.tasks.len(), 128);
    }

    #[test]
    fn overnight_weekday_uses_the_day_the_window_started() {
        let trigger = Trigger::Schedule {
            start: 1380,
            end: 60,
            weekdays: true,
        };
        let mut environment = Environment {
            ac: false,
            displays: false,
            minute: 59,
            weekday: 5,
            day: 6,
            names: &HashSet::new(),
        };
        assert!(trigger.matches(&environment));
        environment.minute = 60;
        assert!(!trigger.matches(&environment));
        environment.weekday = 0;
        environment.minute = 10;
        assert!(!trigger.matches(&environment));
    }

    #[test]
    fn stopping_a_rule_suppresses_reactivation_until_trigger_resets() {
        let mut settings = Settings::default();
        settings.rules.push(Rule {
            id: 1,
            enabled: true,
            profile: 1,
            trigger: Trigger::Connected,
            require_ac: false,
        });
        let mut engine = Engine::default();
        let ac = Supply {
            ac: Some(true),
            ..Supply::default()
        };
        engine.evaluate(&settings, ac).unwrap();
        assert_eq!(engine.tasks.len(), 1);
        engine.stop_all();
        engine.evaluate(&settings, ac).unwrap();
        assert!(engine.tasks.is_empty());
        engine.evaluate(&settings, Supply::default()).unwrap();
        engine.evaluate(&settings, ac).unwrap();
        assert_eq!(engine.tasks.len(), 1);
    }

    #[test]
    fn protection_only_interrupts_incompatible_sessions() {
        let mut settings = Settings::default();
        settings.manual.resume().unwrap();
        let mut engine = Engine::default();
        engine
            .add(
                "lid".into(),
                Plan {
                    lid: true,
                    ..Plan::default()
                },
                None,
            )
            .unwrap();
        engine.add("other".into(), Plan::default(), None).unwrap();
        let mut battery = Supply {
            ac: Some(false),
            percent: Some(61),
            charging: false,
        };
        assert!(engine.protect(&mut settings, battery).is_some());
        assert!(settings.manual.active);
        assert_eq!(engine.tasks.len(), 1);
        assert_eq!(engine.tasks[0].label, "other");
        battery.percent = Some(20);
        assert!(engine.protect(&mut settings, battery).is_some());
        assert!(!settings.manual.active);
        assert!(!settings.manual.in_progress());
        assert!(engine.tasks.is_empty());
    }

    #[test]
    fn an_initially_blocked_rule_can_start_once_power_is_available() {
        let mut settings = Settings::default();
        settings.protection.plugged_only = true;
        settings.rules.push(Rule {
            id: 1,
            trigger: Trigger::Displays,
            profile: 1,
            enabled: true,
            require_ac: false,
        });
        let mut engine = Engine::default();
        let names = HashSet::new();
        for ac in [false, true] {
            let environment = Environment {
                ac,
                displays: true,
                minute: 30,
                weekday: 1,
                day: 2,
                names: &names,
            };
            engine
                .reconcile(
                    &settings,
                    Supply {
                        ac: Some(ac),
                        ..Supply::default()
                    },
                    environment,
                )
                .unwrap();
            assert_eq!(engine.tasks.len(), usize::from(ac));
        }
    }

    #[test]
    fn stop_all_samples_newly_matched_rules_and_skips_only_one_window() {
        let mut settings = Settings::default();
        settings.rules.push(Rule {
            id: 1,
            enabled: true,
            profile: 1,
            require_ac: false,
            trigger: Trigger::Schedule {
                start: 1380,
                end: 60,
                weekdays: false,
            },
        });
        let mut engine = Engine::default();
        let names = HashSet::new();
        engine.stop_current();
        for (day, minute, expected) in [(10, 1390, 0), (11, 34, 0), (12, 34, 1), (13, 34, 1)] {
            let environment = Environment {
                ac: true,
                displays: false,
                minute,
                day,
                weekday: 1,
                names: &names,
            };
            engine
                .reconcile(&settings, Supply::default(), environment)
                .unwrap();
            assert_eq!(engine.tasks.len(), expected);
        }
        assert_eq!(engine.tasks[0].id, 2);
    }

    #[test]
    fn transient_scan_failure_keeps_suppressed_process_rules_stopped() {
        let mut settings = Settings::default();
        settings.rules.push(Rule {
            id: 1,
            enabled: true,
            profile: 1,
            require_ac: false,
            trigger: Trigger::Process("sample.exe".into()),
        });
        let mut engine = Engine::default();
        let names = HashSet::from(["sample.exe".to_string()]);
        let empty = HashSet::new();
        for (failed, running, expected) in [
            (false, true, 1),
            (true, false, 0),
            (false, true, 0),
            (false, false, 0),
            (false, true, 1),
        ] {
            let environment = Environment {
                ac: true,
                displays: false,
                minute: 30,
                day: 1,
                weekday: 1,
                names: if running { &names } else { &empty },
            };
            engine.scan_failed = failed;
            engine
                .reconcile(&settings, Supply::default(), environment)
                .unwrap();
            assert_eq!(engine.tasks.len(), expected);
            engine.stop_all();
        }
    }

    #[test]
    fn tasks_merge_power_requests_and_release_independently() {
        let mut engine = Engine::default();
        let manual = Session::default();
        let first = engine.add("A".into(), Plan::default(), None).unwrap();
        let second = engine
            .add(
                "B".into(),
                Plan {
                    lid: true,
                    display: false,
                    limit: Limit::Unlimited,
                },
                None,
            )
            .unwrap();
        let combined = engine.desired(&manual).unwrap();
        assert!(combined.display && combined.lid);
        engine.cancel(first);
        assert!(!engine.desired(&manual).unwrap().display);
        engine.cancel(second);
        assert_eq!(engine.desired(&manual), None);
    }
}
