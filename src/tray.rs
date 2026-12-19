use std::mem::{size_of, zeroed};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND},
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                GetSystemMetrics, HICON, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXSMICON,
                SM_CYSMICON, WM_APP,
            },
        },
    },
    core::PCWSTR,
};

use crate::mode::Session;

pub(crate) const CALLBACK_MESSAGE: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const ICON_ACTIVE: u16 = 1;
const ICON_INACTIVE: u16 = 2;

pub(crate) struct Tray {
    data: NOTIFYICONDATAW,
    active_icon: HICON,
    inactive_icon: HICON,
}

impl Tray {
    pub(crate) fn new(hinstance: HINSTANCE) -> Result<Self, String> {
        Ok(Self {
            data: NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                uID: TRAY_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: CALLBACK_MESSAGE,
                ..unsafe { zeroed() }
            },
            active_icon: load_icon(hinstance, ICON_ACTIVE)?,
            inactive_icon: load_icon(hinstance, ICON_INACTIVE)?,
        })
    }

    pub(crate) fn add(&mut self, hwnd: HWND, session: &Session) -> Result<(), String> {
        self.data.hWnd = hwnd;
        self.sync(session);
        if unsafe { Shell_NotifyIconW(NIM_ADD, &self.data) } == 0 {
            return Err("failed to create tray icon".to_string());
        }
        Ok(())
    }

    pub(crate) fn update(&mut self, session: &Session) {
        self.sync(session);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.data);
        }
    }

    pub(crate) fn remove(&self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }

    fn sync(&mut self, session: &Session) {
        let active = session.current().is_some();
        self.data.hIcon = if active {
            self.active_icon
        } else {
            self.inactive_icon
        };
        let title = match (active, session.remaining()) {
            (false, _) => "Caffeine - 未激活".to_string(),
            (true, None) => "Caffeine - 活跃中".to_string(),
            (true, Some(seconds)) => {
                format!("Caffeine - 剩余 {:02}:{:02}", seconds / 60, seconds % 60)
            }
        };
        let tip = &mut self.data.szTip;
        tip.fill(0);
        for (index, unit) in title.encode_utf16().take(tip.len() - 1).enumerate() {
            tip[index] = unit;
        }
    }
}

fn load_icon(hinstance: HINSTANCE, resource: u16) -> Result<HICON, String> {
    let icon = unsafe {
        LoadImageW(
            hinstance,
            resource as PCWSTR,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        )
    };
    if icon.is_null() {
        Err(format!("failed to load tray icon {resource}"))
    } else {
        Ok(icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mode::Mode, wide};
    use std::ptr::null;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn tray_icon_and_tip_follow_activation_with_saved_time() {
        let mut tray = Tray::new(unsafe { GetModuleHandleW(null()) }).unwrap();
        assert_ne!(tray.active_icon, tray.inactive_icon);
        let mut session = Session::new(Some(Mode::Timed30), Some(125));
        tray.sync(&session);
        assert_eq!(tray.data.hIcon, tray.inactive_icon);
        session.start(Mode::Timed30);
        tray.sync(&session);
        assert_eq!(tray.data.hIcon, tray.active_icon);
        assert!(tray.data.szTip.starts_with(&wide("Caffeine - 剩余 02:05")));
        session.pause();
        tray.sync(&session);
        assert_eq!(tray.data.hIcon, tray.inactive_icon);
        assert!(tray.data.szTip.starts_with(&wide("Caffeine - 未激活")));
    }
}
