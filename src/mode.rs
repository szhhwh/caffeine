#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Infinite,
    Timed30,
    Timed60,
    Timed120,
    SystemOnly,
    BlockLidSleep,
}

impl Mode {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Infinite => "infinite",
            Self::Timed30 => "timed_30",
            Self::Timed60 => "timed_60",
            Self::Timed120 => "timed_120",
            Self::SystemOnly => "system_only",
            Self::BlockLidSleep => "block_lid_sleep",
        }
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            "infinite" => Some(Self::Infinite),
            "timed_30" => Some(Self::Timed30),
            "timed_60" => Some(Self::Timed60),
            "timed_120" => Some(Self::Timed120),
            "system_only" => Some(Self::SystemOnly),
            "block_lid_sleep" => Some(Self::BlockLidSleep),
            _ => None,
        }
    }

    fn duration(self) -> Option<u64> {
        match self {
            Self::Timed30 => Some(30 * 60),
            Self::Timed60 => Some(60 * 60),
            Self::Timed120 => Some(120 * 60),
            _ => None,
        }
    }
}

pub(crate) struct Session {
    active: bool,
    last: Option<Mode>,
    remaining: Option<u64>,
}

impl Session {
    pub(crate) fn new(last: Option<Mode>, remaining: Option<u64>) -> Self {
        Self {
            active: false,
            last,
            remaining,
        }
    }

    pub(crate) fn current(&self) -> Option<Mode> {
        self.last.filter(|_| self.active)
    }

    pub(crate) fn last(&self) -> Option<Mode> {
        self.last
    }

    pub(crate) fn remaining(&self) -> Option<u64> {
        self.remaining
    }

    pub(crate) fn start(&mut self, mode: Mode) {
        let resume = !self.active && self.last == Some(mode);
        self.remaining = mode.duration().map(|duration| {
            self.remaining
                .filter(|&seconds| resume && seconds > 0 && seconds < duration)
                .unwrap_or(duration)
        });
        self.last = Some(mode);
        self.active = true;
    }

    pub(crate) fn pause(&mut self) {
        self.active = false;
    }

    pub(crate) fn tick(&mut self) {
        if self.active
            && let Some(seconds) = &mut self.remaining
        {
            *seconds = seconds.saturating_sub(1);
            self.active = *seconds > 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_names_round_trip() {
        for mode in [
            Mode::Infinite,
            Mode::Timed30,
            Mode::Timed60,
            Mode::Timed120,
            Mode::SystemOnly,
            Mode::BlockLidSleep,
        ] {
            assert_eq!(Mode::from_str(mode.as_str()), Some(mode));
        }
    }

    #[test]
    fn paused_timer_resumes_and_expired_timer_restarts() {
        let mut session = Session::new(Some(Mode::Timed30), Some(2));
        assert_eq!(session.current(), None);
        session.start(Mode::Timed30);
        session.tick();
        session.pause();
        session.tick();
        assert_eq!(session.remaining(), Some(1));
        session.start(Mode::Timed30);
        session.tick();
        assert_eq!(session.current(), None);
        assert_eq!(session.remaining(), Some(0));
        session.start(Mode::Timed30);
        assert_eq!(session.remaining(), Some(1800));
    }

    #[test]
    fn changing_modes_discards_old_countdown() {
        let mut session = Session::new(Some(Mode::Timed30), Some(42));
        session.start(Mode::Timed60);
        assert_eq!(session.remaining(), Some(3600));
        session.start(Mode::SystemOnly);
        assert_eq!(session.remaining(), None);
        session.pause();
        assert_eq!(session.last(), Some(Mode::SystemOnly));
    }
}
