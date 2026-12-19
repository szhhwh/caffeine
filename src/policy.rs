use crate::{i18n as tr, mode::Plan};
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{
        Power::{
            GetSystemPowerStatus, HPOWERNOTIFY, RegisterPowerSettingNotification,
            SYSTEM_POWER_STATUS, UnregisterPowerSettingNotification,
        },
        SystemServices::{
            GUID_ACDC_POWER_SOURCE, GUID_ACTIVE_POWERSCHEME, GUID_BATTERY_PERCENTAGE_REMAINING,
        },
    },
    UI::WindowsAndMessaging::{DEVICE_NOTIFY_WINDOW_HANDLE, WM_APP},
};

pub(crate) const POWER_CHANGED: u32 = WM_APP + 4;

#[derive(Default)]
pub(crate) struct PowerEvents(Vec<HPOWERNOTIFY>);

impl PowerEvents {
    pub fn register(&mut self, hwnd: HWND) {
        for guid in [
            GUID_ACDC_POWER_SOURCE,
            GUID_BATTERY_PERCENTAGE_REMAINING,
            GUID_ACTIVE_POWERSCHEME,
        ] {
            let handle = unsafe {
                RegisterPowerSettingNotification(hwnd, &guid, DEVICE_NOTIFY_WINDOW_HANDLE)
            };
            if handle != 0 {
                self.0.push(handle);
            }
        }
    }

    pub fn complete(&self) -> bool {
        self.0.len() == 3
    }
}

impl Drop for PowerEvents {
    fn drop(&mut self) {
        for handle in self.0.drain(..) {
            unsafe {
                UnregisterPowerSettingNotification(handle);
            }
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Supply {
    pub ac: Option<bool>,
    pub percent: Option<u8>,
    pub charging: bool,
}

impl Supply {
    pub fn read() -> Self {
        let mut status = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
            return Self::default();
        }
        Self {
            ac: match status.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            },
            percent: (status.BatteryLifePercent <= 100 && status.BatteryFlag != 128)
                .then_some(status.BatteryLifePercent),
            charging: status.BatteryFlag != 255 && status.BatteryFlag & 8 != 0,
        }
    }

    pub fn label(self) -> String {
        let mode = match self.ac {
            Some(true) if self.charging => tr::charging(),
            Some(true) => tr::connected(),
            Some(false) => tr::on_battery(),
            None => tr::unknown(),
        };
        self.percent
            .map_or_else(|| mode.into(), |percent| format!("{mode}  ·  {percent}%"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Protection {
    pub threshold: u8,
    pub plugged_only: bool,
    pub lid_plugged_only: bool,
}

impl Default for Protection {
    fn default() -> Self {
        Self {
            threshold: 20,
            plugged_only: false,
            lid_plugged_only: true,
        }
    }
}

impl Protection {
    pub fn obsolete_warning(self, supply: Supply, error: &str) -> bool {
        [tr::need_ac(), tr::lid_need_ac(), tr::low_battery()].contains(&error)
            && [false, true].into_iter().all(|lid| {
                self.block(
                    supply,
                    Plan {
                        lid,
                        ..Plan::default()
                    },
                ) != Some(error)
            })
    }

    pub fn block(self, supply: Supply, plan: Plan) -> Option<&'static str> {
        if supply.ac == Some(true) {
            return None;
        }
        if self.plugged_only {
            return Some(tr::need_ac());
        }
        if plan.lid && self.lid_plugged_only {
            return Some(tr::lid_need_ac());
        }
        if self.threshold > 0
            && supply
                .percent
                .is_some_and(|percent| percent <= self.threshold)
        {
            return Some(tr::low_battery());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_guards_distinguish_unknown_battery_and_ac() {
        let mut protection = Protection::default();
        let mut supply = Supply {
            ac: Some(false),
            percent: Some(20),
            charging: false,
        };
        let plan = Plan::default();
        assert!(protection.block(supply, plan).is_some());
        supply.percent = None;
        assert!(protection.block(supply, plan).is_none());
        assert!(
            protection
                .block(supply, Plan { lid: true, ..plan })
                .is_some()
        );
        protection.plugged_only = true;
        assert!(protection.block(Supply::default(), plan).is_some());
        supply.ac = Some(true);
        supply.percent = Some(1);
        assert!(protection.block(supply, plan).is_none());
        assert!(protection.obsolete_warning(supply, tr::need_ac()));
        assert!(protection.obsolete_warning(supply, tr::lid_need_ac()));
        assert!(protection.obsolete_warning(supply, tr::low_battery()));
        assert!(!protection.obsolete_warning(supply, tr::read_only("test").as_str()));
    }
}
