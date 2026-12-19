use std::mem::{size_of, zeroed};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND},
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
                NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                GetSystemMetrics, HICON, IMAGE_ICON, KillTimer, LR_SHARED, LoadImageW, SM_CXSMICON,
                SM_CYSMICON, SetTimer, WM_APP,
            },
        },
    },
    core::PCWSTR,
};

use crate::{i18n as tr, ipc::Snapshot};

pub(crate) const CALLBACK_MESSAGE: u32 = WM_APP + 1;
pub(crate) const RETRY_TIMER: usize = 2;
const TRAY_ID: u32 = 1;
const ICON_ACTIVE: u16 = 1;
const ICON_INACTIVE: u16 = 2;

pub(crate) struct Tray {
    data: NOTIFYICONDATAW,
    active_icon: HICON,
    inactive_icon: HICON,
    registered: bool,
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
            registered: false,
        })
    }

    pub(crate) fn add(
        &mut self,
        hwnd: HWND,
        session: &Snapshot,
        tasks: usize,
    ) -> Result<(), String> {
        self.data.hWnd = hwnd;
        self.sync(session, tasks);
        self.registered = false;
        self.submit()
    }

    fn submit(&mut self) -> Result<(), String> {
        let was_registered = self.registered;
        let (first, fallback) = if was_registered {
            (NIM_MODIFY, NIM_ADD)
        } else {
            (NIM_ADD, NIM_MODIFY)
        };
        self.registered = unsafe {
            Shell_NotifyIconW(first, &self.data) != 0
                || Shell_NotifyIconW(fallback, &self.data) != 0
        };
        if self.registered {
            if !was_registered {
                unsafe { KillTimer(self.data.hWnd, RETRY_TIMER) };
            }
        } else if unsafe { SetTimer(self.data.hWnd, RETRY_TIMER, 5000, None) } == 0 {
            return Err(tr::tray_error().into());
        }
        Ok(())
    }

    pub(crate) fn update(&mut self, session: &Snapshot, tasks: usize) {
        let previous = (self.data.hIcon, self.data.szTip);
        self.sync(session, tasks);
        if self.registered && previous == (self.data.hIcon, self.data.szTip) {
            return;
        }
        let _ = self.submit();
    }

    pub(crate) fn notify(&self, message: &str) {
        let mut data = self.data;
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        for (slot, value) in data.szInfoTitle.iter_mut().zip("Caffeine".encode_utf16()) {
            *slot = value;
        }
        for (slot, value) in data.szInfo.iter_mut().zip(message.encode_utf16().take(255)) {
            *slot = value;
        }
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    pub(crate) fn remove(&self) {
        unsafe {
            KillTimer(self.data.hWnd, RETRY_TIMER);
            Shell_NotifyIconW(NIM_DELETE, &self.data);
        }
    }

    fn sync(&mut self, state: &Snapshot, tasks: usize) {
        let active = state.effective.is_some();
        self.data.hIcon = if active {
            self.active_icon
        } else {
            self.inactive_icon
        };
        let session = &state.settings.manual;
        let title = match state.effective {
            _ if state.release_pending => format!("Caffeine · {}", tr::pending()),
            _ if state.needs_lid_restore() => format!("Caffeine · {}", tr::lid_pending()),
            None if !session.active && session.in_progress() => format!(
                "Caffeine · {}\n{}",
                session.status(),
                state.settings.scene_title()
            ),
            None => tr::idle().into(),
            Some(plan) => {
                let mut title = format!("Caffeine · {}", plan.behavior());
                if session.in_progress() {
                    title.push_str(&format!("\n{}", session.status()));
                    if session.is_scene() {
                        title.push_str(&format!(" · {}", state.settings.scene_title()));
                    }
                }
                if tasks != 0 {
                    title.push_str(&tr::task_count(tasks));
                }
                title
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
        Err(tr::icon_error(resource))
    } else {
        Ok(icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mode::Plan, wide};
    use std::ptr::null;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

    #[test]
    fn tray_icon_and_tip_follow_activation_with_saved_time() {
        let mut tray = Tray::new(unsafe { GetModuleHandleW(null()) }).unwrap();
        assert_ne!(tray.active_icon, tray.inactive_icon);
        let mut session = Snapshot::default();
        session.settings.manual.remaining = Some(125);
        tray.sync(&session, 0);
        assert_eq!(tray.data.hIcon, tray.inactive_icon);
        assert!(String::from_utf16_lossy(&tray.data.szTip).contains("00:02:05"));
        session.settings.manual.active = true;
        session.effective = Some(Plan::default());
        tray.sync(&session, 2);
        assert_eq!(tray.data.hIcon, tray.active_icon);
        assert!(String::from_utf16_lossy(&tray.data.szTip).contains("00:02:05"));
        assert!(String::from_utf16_lossy(&tray.data.szTip).contains("· 2"));
        session.settings.manual.stop();
        session.effective = None;
        tray.sync(&session, 0);
        assert_eq!(tray.data.hIcon, tray.inactive_icon);
        assert!(tray.data.szTip.starts_with(&wide(tr::idle())));
    }
}
