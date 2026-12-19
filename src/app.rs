use crate::{
    automation::Engine,
    autostart,
    config::Config,
    i18n as tr,
    ipc::{PanelProcess, Request, SessionSelection, Snapshot, TimerFeed},
    menu::Command,
    policy::{PowerEvents, Supply},
    power::{self, LidSleepBlocker},
    tray::Tray,
};
use std::{
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_CLOSE},
};

pub(crate) const TIMER_ID: usize = 1;

#[derive(Default)]
struct LidRecovery {
    failure: Option<String>,
    attempts: u8,
}

impl LidRecovery {
    fn retry_due(&self) -> bool {
        self.failure.is_some() && self.attempts < 3
    }

    fn resolved(&mut self, error: &mut Option<String>) {
        if self.failure.is_some() && *error == self.failure {
            *error = None;
        }
        *self = Self::default();
    }
}

pub(crate) struct App {
    hwnd: HWND,
    tray: Tray,
    config: Config,
    config_error: Option<String>,
    lid: LidSleepBlocker,
    events: PowerEvents,
    state: Snapshot,
    panel: Option<PanelProcess>,
    cadence: u32,
    engine: Engine,
    recovery_attempts: u8,
    lid_recovery: LidRecovery,
    power_checked: Instant,
    shutting_down: bool,
}

impl App {
    pub(crate) fn new(hinstance: HINSTANCE) -> Result<Self, String> {
        let config = Config::new();
        let settings = config.load();
        let config_error = settings.as_ref().err().cloned();
        let settings = settings.unwrap_or_default();
        settings.language.activate();
        Ok(Self {
            hwnd: null_mut(),
            tray: Tray::new(hinstance)?,
            lid: LidSleepBlocker::new(config.lid_backup_path()),
            events: PowerEvents::default(),
            state: Snapshot {
                settings,
                autostart: autostart::enabled(),
                supply: Supply::read(),
                ..Snapshot::default()
            },
            config,
            config_error,
            panel: None,
            cadence: 0,
            engine: Engine::default(),
            recovery_attempts: 0,
            lid_recovery: LidRecovery::default(),
            power_checked: Instant::now(),
            shutting_down: false,
        })
    }

    pub(crate) fn initialize(&mut self, hwnd: HWND) -> Result<(), String> {
        self.hwnd = hwnd;
        self.events.register(hwnd);
        self.state.settings.manual.tick();
        self.tray.add(hwnd, &self.state, 0)?;
        self.restore_lid();
        if self.lid_recovery.failure.is_none()
            && let Some(error) = self.config_error.clone()
        {
            self.fail(error);
        }
        self.refresh(None);
        self.save();
        Ok(())
    }

    pub(crate) fn menu_state(&self) -> Snapshot {
        self.state.clone()
    }

    pub(crate) fn restore_tray(&mut self) {
        if !self.shutting_down
            && let Err(error) = self
                .tray
                .add(self.hwnd, &self.state, self.engine.tasks.len())
        {
            self.fail(error);
            self.publish();
        }
    }

    pub(crate) fn panel_failed(&mut self) {
        self.read_commands();
        if self.panel.is_none() && !self.shutting_down {
            self.fail(tr::disconnected().into());
        }
    }

    pub(crate) fn open_panel(&mut self) {
        self.read_commands();
        if !self.panel.as_mut().is_some_and(PanelProcess::running) {
            match PanelProcess::launch(self.hwnd) {
                Ok(panel) => self.panel = Some(panel),
                Err(error) => {
                    self.fail(tr::window_error(error));
                    return;
                }
            }
        }
        self.state.activation = self.state.activation.wrapping_add(1);
        self.state.autostart = autostart::enabled();
        self.power_changed();
    }

    fn publish(&self) {
        if let Some(panel) = &self.panel {
            let mut snapshot = self.state.clone();
            snapshot.manual_end = snapshot.settings.manual.projected_end();
            snapshot.tasks.clone_from(&self.engine.tasks);
            panel.publish(snapshot);
        }
    }

    pub(crate) fn read_commands(&mut self) {
        while let Some(panel) = &mut self.panel {
            match panel.commands.try_recv() {
                Ok(Request::PanelReady) => panel.ready = true,
                Ok(Request::Quit) => {
                    if !self.shutting_down {
                        unsafe { PostMessageW(self.hwnd, WM_CLOSE, 0, 0) };
                    }
                    break;
                }
                Ok(command) => {
                    self.state.processed += 1;
                    if let Request::WatchTimers(watch) = command {
                        panel.watch_timers = watch;
                        if watch != TimerFeed::Off {
                            self.publish();
                        }
                        continue;
                    }
                    self.execute_request(command, true);
                }
                Err(async_channel::TryRecvError::Empty) => break,
                Err(async_channel::TryRecvError::Closed) => {
                    let failed = !panel.ready && !self.shutting_down;
                    self.panel = None;
                    if failed {
                        self.fail(tr::window_failed().into());
                    }
                    break;
                }
            }
        }
    }

    pub(crate) fn toggle(&mut self) {
        let manual = &self.state.settings.manual;
        self.execute(Request::SetActive(!manual.active, manual.generation));
    }

    pub(crate) fn extend(&mut self) {
        if self.state.settings.manual.active && self.state.settings.manual.remaining.is_some() {
            self.execute(Request::Extend(self.state.settings.manual.generation));
        }
    }

    pub(crate) fn handle_command(&mut self, command: Command) {
        let manual = &self.state.settings.manual;
        let plan = manual.plan;
        match command {
            Command::Panel => self.open_panel(),
            Command::Start(limit) => self.execute(Request::Quick(limit)),
            Command::Profile(id) => self.execute(Request::Profile(
                id,
                self.state.settings.manual.generation,
                self.state.settings.manual.active,
            )),
            Command::Display => self.execute(Request::SetDisplay(
                !plan.display,
                manual.generation,
                manual.active,
            )),
            Command::Lid => {
                self.execute(Request::SetLid(!plan.lid, manual.generation, manual.active))
            }
            Command::Extend => self.extend(),
            Command::Autostart => self.execute(Request::SetAutostart(!self.state.autostart)),
            Command::Exit => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
        }
    }

    fn fail(&mut self, message: String) {
        if self.state.error.as_ref() != Some(&message) {
            self.tray.notify(&message);
        }
        self.state.error = Some(message);
    }

    fn execute(&mut self, request: Request) {
        self.execute_request(request, false);
    }

    fn execute_request(&mut self, request: Request, from_panel: bool) {
        if from_panel {
            self.state.accepted = false;
        }
        if matches!(
            request,
            Request::SetLanguage(_)
                | Request::SetAppearance(_)
                | Request::SetNotify(_)
                | Request::SetReduceMotion(_)
        ) {
            self.preference(request);
            return;
        }
        self.state.error = None;
        self.advance();
        self.state.supply = Supply::read();
        if self.state.release_pending
            && let Err(error) = self.release()
        {
            self.fail(error);
            self.publish();
            return;
        }
        let edit = matches!(
            request,
            Request::SaveRule(_)
                | Request::DeleteRule(_)
                | Request::SaveProfile(..)
                | Request::DeleteProfile(_)
        );
        let transient = matches!(
            request,
            Request::Bind(..) | Request::Cancel(_) | Request::SetAutostart(_)
        );
        let before = self.state.settings.manual.clone();
        let result = if edit {
            self.edit(request)
        } else {
            self.change(request)
        };
        let changed = result.is_ok();
        if let Err(error) = result {
            self.fail(error);
        }
        let applied = self.refresh(Some(&before));
        let save_needed = (!edit && !transient && changed) || before != self.state.settings.manual;
        let saved = !save_needed || self.save();
        if from_panel {
            self.state.accepted = changed && (edit || (applied && saved));
        }
        self.publish();
    }

    fn preference(&mut self, request: Request) {
        match request {
            Request::SetLanguage(language) => {
                self.state.settings.language = language;
                language.activate();
                if self.config_error.is_some() {
                    self.config_error = Some(
                        self.config
                            .load()
                            .err()
                            .unwrap_or_else(|| tr::restart().into()),
                    );
                }
            }
            Request::SetAppearance(appearance) => self.state.settings.appearance = appearance,
            Request::SetNotify(notify) => self.state.settings.notify = notify,
            Request::SetReduceMotion(value) => self.state.settings.reduce_motion = value,
            _ => unreachable!(),
        }
        self.state.error = self.state.release_pending.then(|| tr::pending().into());
        self.state.accepted = self.save();
        self.tray.update(&self.state, self.engine.tasks.len());
        self.publish();
    }

    fn edit(&mut self, request: Request) -> Result<(), String> {
        if let Some(error) = &self.config_error {
            return Err(tr::read_only(error));
        }
        let mut settings = self.state.settings.clone();
        let reset = match request {
            Request::SaveProfile(profile, position) => {
                settings.save_profile_at(profile, position)?;
                None
            }
            Request::DeleteProfile(id) => {
                if settings.rules.iter().any(|rule| rule.profile == id) {
                    return Err(tr::profile_in_use().into());
                }
                settings.profiles.retain(|profile| profile.id != id);
                None
            }
            Request::SaveRule(rule) => {
                if settings.rules.contains(&rule) {
                    return Ok(());
                }
                Some(settings.save_rule(rule)?)
            }
            Request::DeleteRule(id) => {
                settings.rules.retain(|rule| rule.id != id);
                Some(id)
            }
            _ => unreachable!(),
        };
        self.config.save(&settings)?;
        self.state.settings = settings;
        if let Some(id) = reset {
            self.engine.reset_rule(id);
        }
        Ok(())
    }

    fn change(&mut self, request: Request) -> Result<(), String> {
        let settings = &mut self.state.settings;
        if !request.matches_manual(&settings.manual) {
            return Err(tr::session_changed().into());
        }
        let candidate = match &request {
            Request::Bind(_, plan) => Some(*plan),
            Request::Profile(id, ..) => Some(settings.profile(*id)?.plan),
            Request::Quick(_) | Request::SetActive(true, _) | Request::Resume(_) => {
                Some(settings.manual.plan)
            }
            Request::SetLid(true, ..) if settings.manual.active => Some(crate::mode::Plan {
                lid: true,
                ..settings.manual.plan
            }),
            _ => None,
        };
        if let Some(reason) =
            candidate.and_then(|plan| settings.protection.block(self.state.supply, plan))
        {
            return Err(reason.into());
        }
        let manual = &mut settings.manual;
        match request {
            Request::PanelReady | Request::WatchTimers(_) | Request::Quit => unreachable!(),
            Request::SetDuration {
                limit,
                generation,
                active,
            } => {
                manual.change_limit(limit, generation, active)?;
            }
            Request::Resume(generation) => manual.resume_saved(generation)?,
            Request::SetActive(true, _) => manual.resume()?,
            Request::SetActive(false, _) => manual.pause(),
            Request::SetAutostart(enabled) => {
                autostart::set(enabled)?;
                self.state.autostart = enabled;
            }
            Request::SetNotify(_)
            | Request::SetAppearance(_)
            | Request::SetLanguage(_)
            | Request::SetReduceMotion(_) => {
                unreachable!()
            }
            Request::SetDisplay(display, ..) => manual.plan.display = display,
            Request::SetLid(lid, ..) => manual.plan.lid = lid,
            Request::Quick(limit) => manual.start(crate::mode::Plan {
                limit,
                ..manual.plan
            })?,
            Request::Profile(id, ..) => {
                let plan = settings.profile(id)?.plan;
                settings.manual.start(plan)?;
            }
            Request::SaveProfile(..)
            | Request::DeleteProfile(_)
            | Request::SaveRule(_)
            | Request::DeleteRule(_) => unreachable!(),
            Request::SetProtection {
                previous,
                updated,
                affected,
            } => {
                if updated.threshold > 100 {
                    return Err(tr::threshold_error().into());
                }
                if previous != settings.protection
                    || affected
                        != SessionSelection::blocked(
                            manual,
                            &self.engine.tasks,
                            self.state.supply,
                            updated,
                        )
                {
                    return Err(tr::session_changed().into());
                }
                settings.protection = updated;
            }
            Request::RestoreLid => {
                manual.plan.lid = false;
                self.engine.restore_lid();
                self.lid_recovery.attempts = 0;
                if !self.state.effective.is_some_and(|plan| plan.lid) {
                    self.restore_lid();
                }
            }
            Request::Bind(target, plan) => self.engine.bind(target, plan)?,
            Request::Cancel(id) => self.engine.cancel(id),
            Request::StopAll(expected) => {
                if expected != SessionSelection::all(manual, &self.engine.tasks) {
                    return Err(tr::session_changed().into());
                }
                manual.stop();
                self.engine.stop_current();
            }
            Request::Extend(_) => manual.extend()?,
            Request::Stop(..) => manual.stop(),
        }
        Ok(())
    }

    fn restore_lid(&mut self) {
        match self.lid.restore() {
            Ok(()) => self.lid_recovery.resolved(&mut self.state.error),
            Err(error) => {
                let message = tr::lid_error(error);
                self.lid_recovery.failure = Some(message.clone());
                self.fail(message);
            }
        }
        self.state.lid_pending = self.lid_recovery.failure.is_some() || self.lid.pending();
    }

    fn apply(&mut self) -> Result<(), String> {
        if let Some(reason) = self
            .engine
            .protect(&mut self.state.settings, self.state.supply)
        {
            self.fail(reason.into());
        }
        let manual = &self.state.settings.manual;
        let desired = self.engine.desired(manual);
        let protection = self.state.settings.protection;
        if desired.is_some_and(|plan| plan.lid) {
            self.lid
                .enable(!protection.plugged_only && !protection.lid_plugged_only)?;
            self.lid_recovery.resolved(&mut self.state.error);
        } else if self.state.effective.is_some_and(|plan| plan.lid) {
            self.restore_lid();
        }
        self.update_timer()?;
        if desired != self.state.effective {
            power::set_awake(desired)?;
            self.state.effective = desired;
        }
        self.state.release_pending = false;
        Ok(())
    }

    fn update_timer(&mut self) -> Result<(), String> {
        let mut cadence = self
            .engine
            .cadence(&self.state.settings, !self.events.complete());
        if (self.state.release_pending && self.recovery_attempts < 3)
            || self.lid_recovery.retry_due()
        {
            cadence = 1000;
        }
        if self.shutting_down {
            cadence = 0;
        }
        if self.cadence != cadence {
            if cadence == 0 {
                unsafe {
                    KillTimer(self.hwnd, TIMER_ID);
                }
            } else if unsafe { SetTimer(self.hwnd, TIMER_ID, cadence, None) } == 0 {
                return Err(tr::timer_error().into());
            }
            self.cadence = cadence;
        }
        Ok(())
    }

    fn release(&mut self) -> Result<(), String> {
        self.state.settings.manual.pause();
        self.engine.stop_all();
        let power = power::set_awake(None);
        if power.is_ok() {
            self.state.effective = None;
        }
        let lid = self.lid.restore().map_err(tr::lid_error);
        self.state.release_pending = power.is_err() || lid.is_err();
        self.state.lid_pending = self.lid.pending();
        if !self.state.release_pending {
            self.recovery_attempts = 0;
        }
        let timer = self.update_timer();
        lid.and(power).and(timer)
    }

    fn save(&mut self) -> bool {
        if let Some(error) = &self.config_error {
            self.state.error = Some(tr::read_only(error));
            false
        } else if let Err(error) = self.config.save(&self.state.settings) {
            self.fail(tr::temporary(error));
            false
        } else {
            true
        }
    }

    fn refresh(&mut self, before: Option<&crate::mode::Session>) -> bool {
        if !self.state.release_pending
            && let Err(error) = self
                .engine
                .evaluate(&self.state.settings, self.state.supply)
        {
            self.fail(error);
        }
        self.reconcile(before)
    }

    fn reconcile(&mut self, before: Option<&crate::mode::Session>) -> bool {
        if self.state.release_pending
            && let Err(error) = self.release()
        {
            self.fail(error);
            self.tray.update(&self.state, self.engine.tasks.len());
            return false;
        }
        let result = self.apply();
        let applied = result.is_ok();
        if let Err(error) = result {
            self.recovery_attempts = 0;
            let needs_lid = self
                .engine
                .desired(&self.state.settings.manual)
                .is_some_and(|plan| plan.lid);
            if needs_lid {
                self.restore_lid();
                self.engine.drop_lid_tasks();
                let manual = &mut self.state.settings.manual;
                if manual.active && manual.plan.lid {
                    if let Some(previous) =
                        before.filter(|session| !session.active || !session.plan.lid)
                    {
                        *manual = previous.clone();
                    } else {
                        manual.pause();
                    }
                }
                self.state.effective = self
                    .state
                    .effective
                    .map(|plan| crate::mode::Plan { lid: false, ..plan });
                if let Err(retry) = self.apply() {
                    let failure = self.release().err().unwrap_or(retry);
                    self.fail(failure);
                } else if self.lid_recovery.failure.is_none() {
                    self.fail(error);
                }
            } else {
                let error = self.release().err().unwrap_or(error);
                self.fail(error);
            }
        }
        self.state.lid_pending = self.lid_recovery.failure.is_some() || self.lid.pending();
        self.tray.update(&self.state, self.engine.tasks.len());
        applied
    }

    fn advance(&mut self) {
        self.engine.advance();
        let manual = &mut self.state.settings.manual;
        let was_active = manual.active;
        manual.tick();
        if was_active && !manual.active && self.state.settings.notify {
            self.tray.notify(tr::finished());
        }
    }

    pub(crate) fn power_changed(&mut self) {
        if self.shutting_down {
            return;
        }
        let before = self.state.settings.manual.clone();
        self.power_checked = Instant::now();
        self.state.supply = Supply::read();
        if self.state.error.as_deref().is_some_and(|error| {
            self.state
                .settings
                .protection
                .obsolete_warning(self.state.supply, error)
        }) {
            self.state.error = None;
        }
        self.advance();
        if let Err(error) = self.lid.check() {
            self.engine.drop_lid_tasks();
            let manual = &mut self.state.settings.manual;
            if manual.active && manual.plan.lid {
                manual.pause();
            }
            self.fail(error);
        } else if let Err(error) = self
            .engine
            .evaluate(&self.state.settings, self.state.supply)
        {
            self.fail(error);
        }
        self.reconcile(None);
        if before.active != self.state.settings.manual.active
            || before.remaining.is_some() != self.state.settings.manual.remaining.is_some()
        {
            self.save();
        }
        self.publish();
    }

    pub(crate) fn tick(&mut self) {
        if self.shutting_down {
            return;
        }
        if self.state.release_pending && self.recovery_attempts < 3 {
            self.recovery_attempts += 1;
            self.reconcile(None);
            self.publish();
            return;
        }
        if self.lid_recovery.retry_due() {
            self.lid_recovery.attempts += 1;
            self.restore_lid();
            if let Err(error) = self.update_timer() {
                self.fail(error);
            }
            self.tray.update(&self.state, self.engine.tasks.len());
            self.publish();
        }
        if !self.events.complete() && self.power_checked.elapsed() >= Duration::from_secs(29) {
            self.power_changed();
            return;
        }
        let previous = self.state.settings.manual.remaining;
        let tasks = self.engine.tasks.len();
        let last = self.engine.tasks.last().map(|task| task.id);
        self.advance();
        if let Err(error) = self
            .engine
            .evaluate(&self.state.settings, self.state.supply)
        {
            self.fail(error);
        }
        let expired = previous.is_some() && self.state.settings.manual.remaining.is_none();
        if expired
            || tasks != self.engine.tasks.len()
            || last != self.engine.tasks.last().map(|task| task.id)
        {
            self.reconcile(None);
            if expired {
                self.save();
            }
            self.publish();
        } else if previous != self.state.settings.manual.remaining
            || self
                .engine
                .tasks
                .iter()
                .any(|task| task.session.needs_tick())
        {
            if previous != self.state.settings.manual.remaining && self.state.settings.manual.active
            {
                self.tray.update(&self.state, self.engine.tasks.len());
            }
            if self.panel.as_ref().is_some_and(|panel| {
                panel
                    .watch_timers
                    .needs_update(previous, self.state.settings.manual.remaining)
            }) {
                self.publish();
            }
        }
    }

    pub(crate) fn shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        self.read_commands();
        let panel = self.panel.take();
        for attempt in 0..3 {
            match self.release() {
                Ok(()) => break,
                Err(error) if attempt == 2 => self.fail(error),
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        self.save();
        self.tray.remove();
        drop(panel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lid_retries_are_bounded_and_clear_only_their_own_error() {
        let mut recovery = LidRecovery::default();
        assert!(!recovery.retry_due());
        recovery.failure = Some("restore".into());
        for _ in 0..3 {
            assert!(recovery.retry_due());
            recovery.attempts += 1;
        }
        assert!(!recovery.retry_due());
        let mut error = Some("save".to_owned());
        recovery.resolved(&mut error);
        assert_eq!(error.as_deref(), Some("save"));
        recovery.failure = error.clone();
        assert!(recovery.retry_due());
        recovery.resolved(&mut error);
        assert!(error.is_none());
        assert!(!recovery.retry_due());
    }
}
