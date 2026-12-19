use std::ptr::null;

use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    UI::WindowsAndMessaging::{
        AppendMenuW, CheckMenuItem, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MF_CHECKED,
        MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, PostMessageW, SetForegroundWindow,
        TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, WM_NULL,
    },
};

use crate::{autostart, mode::Mode, wide};

const MENU_AUTOSTART: u32 = 107;
const MENU_EXIT: u32 = 108;

type ModeItem = (u32, Mode, &'static str);
const INFINITE: ModeItem = (101, Mode::Infinite, "∞ 无限模式");
const TIMED: [ModeItem; 3] = [
    (102, Mode::Timed30, "30 分钟"),
    (103, Mode::Timed60, "1 小时"),
    (104, Mode::Timed120, "2 小时"),
];
const POWER: [ModeItem; 2] = [
    (105, Mode::SystemOnly, "允许熄屏"),
    (106, Mode::BlockLidSleep, "阻止关盖睡眠"),
];

pub(crate) enum Command {
    Select(Mode),
    ToggleAutostart,
    Exit,
}

pub(crate) fn command(id: u32) -> Option<Command> {
    match id {
        MENU_AUTOSTART => Some(Command::ToggleAutostart),
        MENU_EXIT => Some(Command::Exit),
        _ => std::iter::once(INFINITE)
            .chain(TIMED)
            .chain(POWER)
            .find(|(item_id, _, _)| *item_id == id)
            .map(|(_, mode, _)| Command::Select(mode)),
    }
}

pub(crate) fn show(hwnd: HWND, current: Option<Mode>) -> Option<Command> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        let timed = CreatePopupMenu();
        if timed.is_null() {
            DestroyMenu(menu);
            return None;
        }
        append_mode(menu, INFINITE, current);
        for item in TIMED {
            append_mode(timed, item, current);
        }
        AppendMenuW(
            menu,
            MF_STRING | MF_POPUP,
            timed as usize,
            wide("▶ 定时模式").as_ptr(),
        );
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        for item in POWER {
            append_mode(menu, item, current);
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        append_checked(menu, MENU_AUTOSTART, "开机自启动", autostart::enabled());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, MENU_EXIT as usize, wide("退出").as_ptr());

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

fn append_mode(menu: HMENU, (id, mode, text): ModeItem, current: Option<Mode>) {
    append_checked(menu, id, text, current == Some(mode));
}

fn append_checked(menu: HMENU, id: u32, text: &str, checked: bool) {
    unsafe {
        AppendMenuW(menu, MF_STRING, id as usize, wide(text).as_ptr());
        CheckMenuItem(menu, id, if checked { MF_CHECKED } else { MF_UNCHECKED });
    }
}
