use std::ptr::null;

use crate::{i18n as tr, ipc::Snapshot, mode::Limit, wide};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_CHECKED, MF_POPUP,
        MF_SEPARATOR, MF_STRING, PostMessageW, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
        TrackPopupMenu, WM_NULL,
    },
};

const DURATIONS: [(u32, Limit); 6] = [
    (101, Limit::Unlimited),
    (102, Limit::Countdown(900)),
    (103, Limit::Countdown(1800)),
    (104, Limit::Countdown(3600)),
    (105, Limit::Countdown(7200)),
    (106, Limit::Countdown(14400)),
];

pub(crate) enum Command {
    Panel,
    Start(Limit),
    Profile(u32),
    Display,
    Lid,
    Extend,
    Autostart,
    Exit,
}

pub(crate) fn command(id: u32) -> Option<Command> {
    match id {
        1 => Some(Command::Panel),
        2 => Some(Command::Display),
        3 => Some(Command::Lid),
        4 => Some(Command::Extend),
        5 => Some(Command::Autostart),
        6 => Some(Command::Exit),
        1001..=60999 => Some(Command::Profile(id - 1000)),
        _ => DURATIONS
            .iter()
            .find(|item| item.0 == id)
            .map(|item| Command::Start(item.1)),
    }
}

fn item(menu: HMENU, id: u32, label: &str, checked: bool) {
    let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
    unsafe {
        AppendMenuW(menu, flags, id as usize, wide(label).as_ptr());
    }
}

pub(crate) fn show(hwnd: HWND, state: Snapshot) -> Option<Command> {
    let session = &state.settings.manual;
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        item(menu, 1, tr::open(), false);
        for profile in state.settings.profiles.iter().filter(|item| item.pinned) {
            let name = state.settings.profile_title(profile).replace('&', "&&");
            let label = if session.active || session.remaining.is_some() {
                format!("{} · {name}", tr::replace())
            } else {
                name
            };
            item(menu, 1000 + profile.id, &label, false);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        let times = CreatePopupMenu();
        if !times.is_null() {
            for (id, limit) in DURATIONS {
                let label = match limit {
                    Limit::Countdown(seconds) => tr::quick_label(seconds / 60),
                    _ => limit.label(),
                };
                item(
                    times,
                    id,
                    &label,
                    session.active && session.plan.limit == limit,
                );
            }
            let title = if session.active || session.remaining.is_some() {
                tr::replace()
            } else {
                tr::start_manual()
            };
            if AppendMenuW(menu, MF_POPUP, times as usize, wide(title).as_ptr()) == 0 {
                DestroyMenu(times);
            }
        }
        if session.active && session.remaining.is_some() {
            item(menu, 4, tr::extend(), false);
        }
        item(menu, 2, tr::screen(), session.plan.display);
        item(menu, 3, tr::lid(), session.plan.lid);
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        item(menu, 5, tr::autostart(), state.autostart);
        item(menu, 6, tr::quit(), false);
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        command(id as u32)
    }
}
