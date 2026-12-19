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
    pub fn label(self) -> String {
        match self {
            Self::Unlimited => tr::no_limit().into(),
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Session {
    #[serde(default)]
    pub generation: u64,
    pub plan: Plan,
    pub active: bool,
    pub remaining: Option<u64>,
    deadline: Option<i64>,
    #[serde(skip)]
    last_tick: Option<Instant>,
    #[serde(default)]
    fraction: Duration,
}

impl Session {
    pub fn projected_end(&self) -> Option<i64> {
        if !self.active {
            return None;
        }
        self.deadline.or_else(|| {
            Local::now()
                .timestamp()
                .checked_add_unsigned(self.remaining?)
        })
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
        if active {
            self.start(Plan { limit, ..self.plan })
        } else {
            self.stop();
            self.plan.limit = limit;
            Ok(())
        }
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
        if self.generation != generation || self.remaining.is_none() {
            return Err(tr::expired().into());
        }
        if !self.active {
            self.resume()?;
        }
        Ok(())
    }

    pub fn pause(&mut self) {
        self.tick();
        if let Some(last) = self.last_tick
            && self.deadline.is_none()
        {
            self.fraction = Duration::from_nanos(last.elapsed().subsec_nanos().into());
        }
        self.active = false;
        self.last_tick = None;
    }

    pub fn stop(&mut self) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            plan: self.plan,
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
            let time = Local
                .timestamp_opt(end, 0)
                .single()
                .ok_or_else(tr::date_range)?;
            self.deadline = Some(end);
            self.plan.limit = Limit::Until(minute_now(time));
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
