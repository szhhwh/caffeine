use std::time::{Duration, Instant};

use crate::i18n as tr;
use chrono::{DateTime, Local, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Limit {
    #[default]
    Unlimited,
    Countdown(u64),
    Until(u16),
}

pub(crate) fn clock(seconds: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

pub(crate) fn minute_now(time: DateTime<Local>) -> u16 {
    (time.hour() * 60 + time.minute()) as u16
}

pub(crate) fn parse_time(text: &str) -> Result<u16, String> {
    let (hours, minutes) = text.split_once(':').ok_or_else(tr::time_format)?;
    if hours.is_empty()
        || hours.len() > 2
        || minutes.len() != 2
        || !hours
            .bytes()
            .chain(minutes.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(tr::time_format().into());
    }
    let hour = hours.parse::<u16>().map_err(|_| tr::time_format())?;
    let minute = minutes.parse::<u16>().map_err(|_| tr::time_format())?;
    if hour >= 24 || minute >= 60 {
        return Err(tr::time_range().into());
    }
    Ok(hour * 60 + minute)
}

pub(crate) fn time_label(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn next_deadline(minute: u16, now: DateTime<Local>) -> Result<i64, String> {
    let mut date = now.date_naive();
    if minute <= minute_now(now) {
        date = date.succ_opt().ok_or_else(tr::date_range)?;
    }
    let local = date
        .and_hms_opt((minute / 60).into(), (minute % 60).into(), 0)
        .ok_or_else(tr::date_range)?;
    Local
        .from_local_datetime(&local)
        .single()
        .map(|time| time.timestamp())
        .ok_or_else(|| tr::dst_error().into())
}

impl Limit {
    pub const CHOICES: [Self; 6] = [
        Self::Unlimited,
        Self::Countdown(900),
        Self::Countdown(1800),
        Self::Countdown(3600),
        Self::Countdown(7200),
        Self::Countdown(14400),
    ];

    pub fn label(self) -> String {
        match self {
            Self::Unlimited => tr::no_limit().into(),
            Self::Countdown(seconds) if seconds.is_multiple_of(60) => tr::quick_label(seconds / 60),
            Self::Countdown(seconds) => clock(seconds),
            Self::Until(minute) => tr::until_time(time_label(minute)),
        }
    }

    pub fn validate(self) -> Result<(), String> {
        match self {
            Self::Countdown(0) => Err(tr::duration_zero().into()),
            Self::Countdown(seconds) if seconds > i64::MAX as u64 => {
                Err(tr::duration_overflow().into())
            }
            Self::Until(minute) if minute >= 1440 => Err(tr::time_range().into()),
            _ => Ok(()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Plan {
    pub display: bool,
    pub lid: bool,
    pub limit: Limit,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            display: true,
            lid: false,
            limit: Limit::Unlimited,
        }
    }
}

impl Plan {
    pub fn behavior(self) -> &'static str {
        match (self.display, self.lid) {
            (true, false) => tr::display_on(),
            (false, false) => tr::display_off(),
            (true, true) => tr::display_on_lid(),
            (false, true) => tr::display_off_lid(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Origin {
    Default,
    Scene { id: Option<u32>, defaults: Plan },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Session {
    #[serde(default)]
    pub generation: u64,
    pub plan: Plan,
    #[serde(default)]
    origin: Option<Origin>,
    pub active: bool,
    pub remaining: Option<u64>,
    deadline: Option<i64>,
    #[serde(skip)]
    last_tick: Option<Instant>,
    #[serde(default)]
    fraction: Duration,
}

impl Session {
    pub fn in_progress(&self) -> bool {
        self.origin.is_some() || self.active || self.remaining.is_some()
    }

    pub fn defaults(&self) -> Plan {
        match self.origin {
            Some(Origin::Scene { defaults, .. }) => defaults,
            _ => self.plan,
        }
    }

    pub fn is_scene(&self) -> bool {
        matches!(self.origin, Some(Origin::Scene { .. }))
    }

    pub fn scene_id(&self) -> Option<u32> {
        match self.origin {
            Some(Origin::Scene { id, .. }) => id,
            _ => None,
        }
    }

    pub fn detach_scene(&mut self) {
        if let Some(Origin::Scene { id, .. }) = &mut self.origin {
            *id = None;
        }
    }

    pub fn start_scene(&mut self, id: u32, plan: Plan) -> Result<(), String> {
        let defaults = self.defaults();
        self.start(plan)?;
        self.origin = Some(Origin::Scene {
            id: Some(id),
            defaults,
        });
        Ok(())
    }

    pub fn set_behavior(&mut self, display: bool, lid: bool) {
        if (self.plan.display, self.plan.lid) != (display, lid) {
            self.plan.display = display;
            self.plan.lid = lid;
            self.generation = self.generation.wrapping_add(1);
        }
    }

    pub fn reset_prompt(&self, limit: Limit) -> String {
        if self.active {
            tr::reset_running(limit.label())
        } else if self.in_progress() && self.plan.limit != Limit::Unlimited {
            tr::reset_paused(limit.label())
        } else {
            tr::reset_idle(limit.label())
        }
    }

    pub fn status(&self) -> String {
        match (self.active, self.remaining) {
            (true, Some(left)) => tr::remaining(clock(left)),
            (false, Some(_)) if self.deadline.is_some() => {
                format!("{} · {}", tr::paused(), self.current_limit().label())
            }
            (false, Some(left)) => tr::paused_left(clock(left)),
            (true, None) => tr::unlimited_active().into(),
            (false, None) if self.in_progress() && self.plan.limit != Limit::Unlimited => {
                tr::paused().into()
            }
            (false, None) => tr::off().into(),
        }
    }

    pub fn current_limit(&self) -> Limit {
        self.deadline
            .and_then(|end| Local.timestamp_opt(end, 0).single())
            .map(|time| Limit::Until(minute_now(time)))
            .unwrap_or(self.plan.limit)
    }

    pub fn projected_end(&self) -> Option<i64> {
        if self.deadline.is_some() {
            return self.deadline;
        }
        if !self.active {
            return None;
        }
        Local::now()
            .timestamp()
            .checked_add_unsigned(self.remaining?)
    }

    pub fn change_limit(
        &mut self,
        limit: Limit,
        generation: u64,
        active: bool,
    ) -> Result<(), String> {
        if self.generation != generation || self.active != active {
            return Err(tr::session_changed().into());
        }
        limit.validate()?;
        if self.in_progress() {
            self.start(Plan { limit, ..self.plan })?;
            if !active {
                self.pause();
            }
        } else {
            self.stop();
            self.plan.limit = limit;
        }
        Ok(())
    }

    pub fn start(&mut self, plan: Plan) -> Result<(), String> {
        plan.limit.validate()?;
        let now = Local::now();
        let deadline = match plan.limit {
            Limit::Until(minute) => Some(next_deadline(minute, now)?),
            _ => None,
        };
        *self = Self {
            generation: self.generation.wrapping_add(1),
            plan,
            origin: Some(self.origin.unwrap_or(Origin::Default)),
            active: true,
            remaining: match plan.limit {
                Limit::Countdown(seconds) => Some(seconds),
                _ => deadline.map(|target| (target - now.timestamp()) as u64),
            },
            deadline,
            last_tick: Some(Instant::now()),
            fraction: Duration::ZERO,
        };
        Ok(())
    }

    pub fn resume(&mut self) -> Result<(), String> {
        if self.remaining.unwrap_or_default() == 0 {
            return self.start(self.plan);
        }
        if let Some(deadline) = self.deadline {
            let left = deadline.saturating_sub(Local::now().timestamp());
            if left <= 0 {
                self.stop();
                return Err(tr::expired().into());
            }
            self.remaining = Some(left as u64);
        }
        self.active = true;
        self.last_tick = Instant::now().checked_sub(self.fraction);
        self.fraction = Duration::ZERO;
        Ok(())
    }

    pub fn resume_saved(&mut self, generation: u64) -> Result<(), String> {
        if self.generation != generation || !self.in_progress() || self.active {
            return Err(tr::expired().into());
        }
        self.resume()
    }

    pub fn pause(&mut self) {
        if self.plan.limit == Limit::Unlimited {
            self.stop();
            return;
        }
        self.tick();
        if let Some(last) = self.last_tick
            && self.deadline.is_none()
        {
            self.fraction = Duration::from_nanos(last.elapsed().subsec_nanos().into());
        }
        self.active = false;
        self.last_tick = None;
    }

    pub fn normalize(&mut self) {
        if !self.active && self.plan.limit == Limit::Unlimited && self.in_progress() {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            plan: self.defaults(),
            ..Self::default()
        };
    }

    pub fn extend(&mut self) -> Result<(), String> {
        let Some(seconds) = self.remaining else {
            return Err(tr::no_timer().into());
        };
        let extended = seconds.checked_add(900).ok_or_else(tr::duration_overflow)?;
        if let Some(deadline) = self.deadline {
            let end = deadline.checked_add(900).ok_or_else(tr::date_range)?;
            Local
                .timestamp_opt(end, 0)
                .single()
                .ok_or_else(tr::date_range)?;
            self.deadline = Some(end);
        }
        self.remaining = Some(extended);
        self.generation = self.generation.wrapping_add(1);
        Ok(())
    }

    pub fn tick(&mut self) {
        if self.needs_tick() {
            self.advance(
                Instant::now(),
                self.deadline.map(|_| Local::now().timestamp()),
            );
        }
    }

    pub fn needs_tick(&self) -> bool {
        self.remaining.is_some() && (self.active || self.deadline.is_some())
    }

    fn advance(&mut self, now: Instant, wall: Option<i64>) {
        let Some(remaining) = self.remaining else {
            return;
        };
        let left = if let (Some(end), Some(current)) = (self.deadline, wall) {
            end.saturating_sub(current).max(0) as u64
        } else {
            let baseline = self.last_tick.get_or_insert(now);
            let elapsed = now.saturating_duration_since(*baseline).as_secs();
            *baseline += Duration::from_secs(elapsed);
            remaining.saturating_sub(elapsed)
        };
        if left == 0 {
            self.stop();
        } else {
            self.remaining = Some(left);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_time_never_wakes_idle_sessions_or_overwrites_a_new_timer() {
        let mut manual = Session::default();
        manual
            .change_limit(Limit::Countdown(900), 0, false)
            .unwrap();
        assert!(!manual.active && manual.remaining.is_none());
        manual.resume().unwrap();
        let before = manual.generation;
        manual.extend().unwrap();
        assert!(manual.change_limit(Limit::Unlimited, before, true).is_err());
        assert_eq!(manual.remaining, Some(1800));
        manual
            .change_limit(Limit::Countdown(1200), manual.generation, true)
            .unwrap();
        assert!(manual.active);
        assert_eq!(manual.remaining, Some(1200));
        manual.pause();
        assert!(
            manual
                .change_limit(Limit::Unlimited, manual.generation, true)
                .is_err()
        );
        manual
            .change_limit(Limit::Unlimited, manual.generation, false)
            .unwrap();
        assert!(!manual.active && manual.remaining.is_none());
    }

    #[test]
    fn delayed_messages_and_fractional_ticks_do_not_drift() {
        let mut session = Session::default();
        session
            .start(Plan {
                display: false,
                lid: true,
                limit: Limit::Countdown(10),
            })
            .unwrap();
        let baseline = session.last_tick.unwrap();
        session.advance(baseline + Duration::from_millis(4850), None);
        assert_eq!(session.remaining, Some(6));
        session.advance(baseline + Duration::from_millis(5200), None);
        assert_eq!(session.remaining, Some(5));
        session.pause();
        session.resume().unwrap();
        assert_eq!(session.remaining, Some(5));
        session.extend().unwrap();
        assert_eq!(session.remaining, Some(905));
        session.advance(Instant::now() + Duration::from_secs(1000), None);
        assert!(!session.active);
        session.resume().unwrap();
        assert_eq!(session.remaining, Some(10));
        assert!(session.plan.lid && !session.plan.display);
    }

    #[test]
    fn stale_resume_does_not_restart_or_replace_expired_session() {
        let mut session = Session::default();
        session
            .start(Plan {
                limit: Limit::Until(720),
                ..Plan::default()
            })
            .unwrap();
        let generation = session.generation;
        session.pause();
        session.advance(Instant::now(), session.deadline);
        assert!(session.resume_saved(generation).is_err());
        assert!(!session.active);
        session
            .start(Plan {
                limit: Limit::Countdown(60),
                ..Plan::default()
            })
            .unwrap();
        session.pause();
        assert!(session.resume_saved(generation).is_err());
        assert!(!session.active);
        session.resume_saved(session.generation).unwrap();
        assert!(session.active);
    }

    #[test]
    fn a_scene_keeps_its_original_defaults_across_changes_switches_and_expiry() {
        let mut session = Session::default();
        session
            .change_limit(Limit::Countdown(1800), 0, false)
            .unwrap();
        let defaults = session.plan;
        session.resume().unwrap();
        let scene = Plan {
            display: false,
            lid: true,
            limit: Limit::Countdown(3600),
        };
        session.start_scene(7, scene).unwrap();
        session.set_behavior(true, false);
        session
            .change_limit(Limit::Countdown(900), session.generation, true)
            .unwrap();
        assert_eq!(session.defaults(), defaults);
        assert_eq!(session.scene_id(), Some(7));
        session.start_scene(8, scene).unwrap();
        assert_eq!(session.defaults(), defaults);
        session.advance(session.last_tick.unwrap() + Duration::from_secs(3600), None);
        assert!(!session.in_progress());
        assert_eq!(session.plan, defaults);
        session.resume().unwrap();
        assert_eq!(session.remaining, Some(1800));
        assert_eq!(session.scene_id(), None);
    }

    #[test]
    fn an_unlimited_scene_ends_when_deactivated() {
        let mut session = Session::default();
        session.set_behavior(false, false);
        let defaults = session.plan;
        session.start_scene(2, Plan::default()).unwrap();
        session.pause();
        assert!(!session.in_progress());
        assert!(!session.active);
        assert_eq!(session.scene_id(), None);
        assert_eq!(session.plan, defaults);
    }

    #[test]
    fn a_legacy_paused_unlimited_session_is_normalized_as_idle() {
        let mut session = Session::default();
        session.start(Plan::default()).unwrap();
        session.active = false;
        assert!(session.in_progress());
        session.normalize();
        assert!(!session.in_progress());
        assert!(!session.active);
    }

    #[test]
    fn changing_a_paused_timer_to_unlimited_leaves_it_idle() {
        let mut session = Session::default();
        session
            .change_limit(Limit::Countdown(900), 0, false)
            .unwrap();
        session.resume().unwrap();
        session.pause();
        session
            .change_limit(Limit::Unlimited, session.generation, false)
            .unwrap();
        assert!(!session.in_progress());
        assert!(!session.active);
        assert_eq!(session.plan.limit, Limit::Unlimited);
    }

    #[test]
    fn extending_a_deadline_moves_only_this_run() {
        let mut session = Session::default();
        let scene = Plan {
            limit: Limit::Until(720),
            ..Plan::default()
        };
        session.start_scene(2, scene).unwrap();
        let deadline = session.projected_end().unwrap();
        session.extend().unwrap();
        assert_eq!(session.plan, scene);
        assert_eq!(session.current_limit(), Limit::Until(735));
        assert_eq!(session.projected_end(), Some(deadline + 900));
        session.pause();
        assert_eq!(session.projected_end(), Some(deadline + 900));
        session.advance(Instant::now(), Some(deadline + 900));
        assert_eq!(session.plan, Plan::default());
        assert!(!session.in_progress());
    }

    #[test]
    fn deadlines_roll_to_tomorrow_and_track_clock_changes() {
        let now = Local
            .with_ymd_and_hms(2026, 12, 19, 23, 55, 0)
            .single()
            .unwrap();
        assert_eq!(next_deadline(5, now).unwrap() - now.timestamp(), 600);
        assert_eq!(parse_time("7:05").unwrap(), 425);
        for invalid in ["24:00", "2:5", "10:60", "-1:10", "12:12:12"] {
            assert!(parse_time(invalid).is_err());
        }
        let mut session = Session::default();
        session
            .start(Plan {
                limit: Limit::Until(720),
                ..Plan::default()
            })
            .unwrap();
        session.pause();
        assert!(session.needs_tick());
        session.advance(Instant::now(), session.deadline);
        assert!(!session.active);
        assert!(!session.needs_tick());
        assert_eq!(session.remaining, None);
    }
}
