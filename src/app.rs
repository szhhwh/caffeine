use std::ptr::null_mut;

use windows_sys::Win32::{
    Foundation::{HINSTANCE, HWND},
    UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer, WM_CLOSE},
};

use crate::{
    autostart,
    config::Config,
    menu::Command,
    mode::{Mode, Session},
    power::{self, LidSleepBlocker},
    tray::Tray,
};

pub(crate) const TIMER_ID: usize = 1;

pub(crate) struct App {
    hwnd: HWND,
    tray: Tray,
    config: Config,
    lid: LidSleepBlocker,
    session: Session,
    shutting_down: bool,
}

impl App {
    pub(crate) fn new(hinstance: HINSTANCE) -> Result<Self, String> {
        let config = Config::new();
        Ok(Self {
            hwnd: null_mut(),
            tray: Tray::new(hinstance)?,
            lid: LidSleepBlocker::new(config.lid_backup_path()),
            session: config.load(),
            config,
            shutting_down: false,
        })
    }

    pub(crate) fn initialize(&mut self, hwnd: HWND) -> Result<(), String> {
        self.hwnd = hwnd;
        self.tray.add(hwnd, &self.session)?;
        let _ = self.lid.restore();
        Ok(())
    }

    pub(crate) fn current_mode(&self) -> Option<Mode> {
        self.session.current()
    }

    pub(crate) fn toggle(&mut self) {
        self.select(self.session.last().unwrap_or(Mode::Infinite));
    }

    pub(crate) fn handle_command(&mut self, command: Command) {
        match command {
            Command::Select(mode) => self.select(mode),
            Command::ToggleAutostart => autostart::toggle(),
            Command::Exit => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
        }
    }

    fn select(&mut self, mode: Mode) {
        if self.current_mode() == Some(mode) {
            self.session.pause();
            let _ = self.lid.restore();
        } else {
            let result = match mode {
                Mode::BlockLidSleep => self.lid.enable(),
                _ => self.lid.restore(),
            };
            if result.is_err() {
                return;
            }
            self.session.start(mode);
        }
        self.apply_mode();
    }

    fn apply_mode(&mut self) {
        let current = self.current_mode();
        unsafe {
            KillTimer(self.hwnd, TIMER_ID);
            if current.is_some() && self.session.remaining().is_some() {
                SetTimer(self.hwnd, TIMER_ID, 1000, None);
            }
        }
        power::set_awake(current);
        self.config.save(&self.session);
        self.tray.update(&self.session);
    }

    pub(crate) fn tick(&mut self) {
        if self.current_mode().is_none() || self.session.remaining().is_none() {
            return;
        }
        self.session.tick();
        if self.current_mode().is_none() {
            self.apply_mode();
        } else {
            self.tray.update(&self.session);
        }
    }

    pub(crate) fn shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        if self.current_mode().is_some() {
            unsafe {
                KillTimer(self.hwnd, TIMER_ID);
            }
            power::set_awake(None);
            self.session.pause();
        }
        let _ = self.lid.restore();
        self.config.save(&self.session);
        self.tray.remove();
    }
}
