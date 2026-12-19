use std::{ffi::c_void, fs, path::PathBuf, ptr::null_mut};

use windows_sys::Win32::System::Registry::HKEY;

use crate::{i18n as tr, mode::Plan};

const ES_CONTINUOUS: u32 = 0x8000_0000;
const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

const BUTTONS_SUBGROUP: Guid = Guid {
    data1: 0x4f97_1e89,
    data2: 0xeebd,
    data3: 0x4455,
    data4: [0xa8, 0xde, 0x9e, 0x59, 0x04, 0x0e, 0x73, 0x47],
};
const LID_ACTION: Guid = Guid {
    data1: 0x5ca8_3367,
    data2: 0x6e45,
    data3: 0x459f,
    data4: [0xa2, 0x7b, 0x47, 0x6b, 0x1d, 0x01, 0xc9, 0x36],
};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(es_flags: u32) -> u32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

#[link(name = "PowrProf")]
unsafe extern "system" {
    fn PowerGetActiveScheme(user_root_power_key: HKEY, active_policy_guid: *mut *mut Guid) -> u32;
    fn PowerSetActiveScheme(user_root_power_key: HKEY, scheme_guid: *const Guid) -> u32;
    fn PowerReadACValueIndex(
        root_power_key: HKEY,
        scheme_guid: *const Guid,
        subgroup_guid: *const Guid,
        setting_guid: *const Guid,
        ac_value_index: *mut u32,
    ) -> u32;
    fn PowerReadDCValueIndex(
        root_power_key: HKEY,
        scheme_guid: *const Guid,
        subgroup_guid: *const Guid,
        setting_guid: *const Guid,
        dc_value_index: *mut u32,
    ) -> u32;
    fn PowerWriteACValueIndex(
        root_power_key: HKEY,
        scheme_guid: *const Guid,
        subgroup_guid: *const Guid,
        setting_guid: *const Guid,
        ac_value_index: u32,
    ) -> u32;
    fn PowerWriteDCValueIndex(
        root_power_key: HKEY,
        scheme_guid: *const Guid,
        subgroup_guid: *const Guid,
        setting_guid: *const Guid,
        dc_value_index: u32,
    ) -> u32;
}

pub(crate) fn set_awake(mode: Option<Plan>) -> Result<(), String> {
    let flags = match mode {
        None => ES_CONTINUOUS,
        Some(plan) if !plan.display => ES_CONTINUOUS | ES_SYSTEM_REQUIRED,
        Some(_) => ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED,
    };
    if unsafe { SetThreadExecutionState(flags) } == 0 {
        return Err(tr::wake_error().into());
    }
    Ok(())
}

pub(crate) struct LidSleepBlocker {
    backup_path: PathBuf,
    saved: Option<PowerSettings>,
    enabled: bool,
}

#[derive(Clone, Copy)]
struct PowerSettings {
    scheme: Guid,
    ac: u32,
    dc: u32,
    manage_dc: bool,
}

impl LidSleepBlocker {
    pub(crate) fn new(backup_path: PathBuf) -> Self {
        Self {
            backup_path,
            saved: None,
            enabled: false,
        }
    }

    pub fn pending(&self) -> bool {
        self.saved.is_some() || self.backup_path.exists()
    }

    pub fn check(&self) -> Result<(), String> {
        if let Some(saved) = self.saved
            && self.enabled
            && (active_scheme()? != saved.scheme
                || read_lid_action(saved.scheme, false)? != 0
                || (saved.manage_dc && read_lid_action(saved.scheme, true)? != 0))
        {
            return Err(tr::scheme_changed().into());
        }
        Ok(())
    }

    pub(crate) fn enable(&mut self, manage_dc: bool) -> Result<(), String> {
        if self.enabled
            && self
                .saved
                .is_some_and(|settings| settings.manage_dc == manage_dc)
        {
            return Ok(());
        }
        self.restore()?;
        let scheme = active_scheme()?;
        let saved = PowerSettings {
            scheme,
            ac: read_lid_action(scheme, false)?,
            dc: read_lid_action(scheme, true)?,
            manage_dc,
        };
        self.write_backup(saved)?;
        self.saved = Some(saved);
        let result = (|| {
            write_lid_action(scheme, false, 0)?;
            if manage_dc {
                write_lid_action(scheme, true, 0)?;
            }
            apply_scheme(scheme)
        })();
        if result.is_err() {
            let _ = self.restore();
            return result;
        }
        self.enabled = true;
        Ok(())
    }

    pub(crate) fn restore(&mut self) -> Result<(), String> {
        let saved = match self.saved {
            Some(saved) => Some(saved),
            None => self.read_backup()?,
        };
        let Some(saved) = saved else {
            return Ok(());
        };
        self.saved = Some(saved);
        self.enabled = false;
        restore_actions(
            saved,
            |dc, action| {
                if read_lid_action(saved.scheme, dc)? == 0 {
                    write_lid_action(saved.scheme, dc, action)?;
                }
                Ok(())
            },
            || apply_scheme(saved.scheme),
        )?;
        if let Err(error) = fs::remove_file(&self.backup_path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(tr::backup_cleanup(error));
        }
        self.saved = None;
        Ok(())
    }

    fn write_backup(&self, settings: PowerSettings) -> Result<(), String> {
        let Some(parent) = self.backup_path.parent() else {
            return Err(tr::backup_path().into());
        };
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let temporary = self.backup_path.with_extension("tmp");
        let content = format!(
            "scheme={}\nac={}\ndc={}\nmanage_dc={}\n",
            settings.scheme, settings.ac, settings.dc, settings.manage_dc
        );
        fs::write(&temporary, content).map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.backup_path).map_err(|error| error.to_string())
    }

    fn read_backup(&self) -> Result<Option<PowerSettings>, String> {
        let content = match fs::read_to_string(&self.backup_path) {
            Ok(content) => content,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        let mut manage_dc = true;
        let mut scheme = None;
        let mut ac = None;
        let mut dc = None;
        for line in content.lines() {
            if let Some(value) = line.strip_prefix("scheme=") {
                scheme = Guid::parse(value);
            } else if let Some(value) = line.strip_prefix("ac=") {
                ac = value.parse::<u32>().ok();
            } else if let Some(value) = line.strip_prefix("dc=") {
                dc = value.parse::<u32>().ok();
            } else if let Some(value) = line.strip_prefix("manage_dc=") {
                manage_dc = value.parse().map_err(|_| tr::backup_error())?;
            }
        }
        match (scheme, ac, dc) {
            (Some(scheme), Some(ac), Some(dc)) if ac < 4 && dc < 4 => Ok(Some(PowerSettings {
                scheme,
                ac,
                dc,
                manage_dc,
            })),
            _ => Err(tr::backup_error().into()),
        }
    }
}

fn restore_actions(
    saved: PowerSettings,
    mut restore: impl FnMut(bool, u32) -> Result<(), String>,
    apply: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let mut errors = Vec::new();
    if let Err(error) = restore(false, saved.ac) {
        errors.push(tr::ac_error(error));
    }
    if saved.manage_dc
        && let Err(error) = restore(true, saved.dc)
    {
        errors.push(tr::dc_error(error));
    }
    if let Err(error) = apply() {
        errors.push(tr::scheme_error(error));
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" / "))
    }
}

impl std::fmt::Display for Guid {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

impl Guid {
    fn parse(value: &str) -> Option<Self> {
        let chunks: Vec<&str> = value.split('-').collect();
        if chunks.len() != 5
            || chunks[0].len() != 8
            || chunks[1].len() != 4
            || chunks[2].len() != 4
            || chunks[3].len() != 4
            || chunks[4].len() != 12
        {
            return None;
        }
        let mut data4 = [0u8; 8];
        for (index, chunk) in format!("{}{}", chunks[3], chunks[4])
            .as_bytes()
            .chunks(2)
            .enumerate()
        {
            data4[index] = u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
        }
        Some(Self {
            data1: u32::from_str_radix(chunks[0], 16).ok()?,
            data2: u16::from_str_radix(chunks[1], 16).ok()?,
            data3: u16::from_str_radix(chunks[2], 16).ok()?,
            data4,
        })
    }
}

fn win32_error(status: u32) -> String {
    tr::windows_error(status)
}

fn active_scheme() -> Result<Guid, String> {
    unsafe {
        let mut pointer = null_mut();
        let status = PowerGetActiveScheme(null_mut(), &mut pointer);
        if status != 0 || pointer.is_null() {
            return Err(win32_error(status));
        }
        let scheme = *pointer;
        let _ = LocalFree(pointer.cast());
        Ok(scheme)
    }
}

fn read_lid_action(scheme: Guid, dc: bool) -> Result<u32, String> {
    unsafe {
        let mut value = 0;
        let status = if dc {
            PowerReadDCValueIndex(
                null_mut(),
                &scheme,
                &BUTTONS_SUBGROUP,
                &LID_ACTION,
                &mut value,
            )
        } else {
            PowerReadACValueIndex(
                null_mut(),
                &scheme,
                &BUTTONS_SUBGROUP,
                &LID_ACTION,
                &mut value,
            )
        };
        if status != 0 {
            Err(win32_error(status))
        } else {
            Ok(value)
        }
    }
}

fn write_lid_action(scheme: Guid, dc: bool, value: u32) -> Result<(), String> {
    unsafe {
        let status = if dc {
            PowerWriteDCValueIndex(null_mut(), &scheme, &BUTTONS_SUBGROUP, &LID_ACTION, value)
        } else {
            PowerWriteACValueIndex(null_mut(), &scheme, &BUTTONS_SUBGROUP, &LID_ACTION, value)
        };
        if status != 0 {
            Err(win32_error(status))
        } else {
            Ok(())
        }
    }
}

fn apply_scheme(scheme: Guid) -> Result<(), String> {
    let current = active_scheme()?;
    if current == scheme {
        let status = unsafe { PowerSetActiveScheme(null_mut(), &scheme) };
        if status != 0 {
            return Err(win32_error(status));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guid_text_round_trips() {
        assert_eq!(Guid::parse(&LID_ACTION.to_string()), Some(LID_ACTION));
    }

    #[test]
    fn restoration_attempts_both_sources_and_application_on_partial_failure() {
        let saved = PowerSettings {
            scheme: LID_ACTION,
            ac: 1,
            dc: 2,
            manage_dc: true,
        };
        let mut writes = Vec::new();
        let error = restore_actions(
            saved,
            |dc, value| {
                writes.push((dc, value));
                if !dc {
                    return Err("AC".into());
                }
                Ok(())
            },
            || Err("APPLY".into()),
        )
        .unwrap_err();
        assert_eq!(writes, [(false, 1), (true, 2)]);
        assert!(error.contains("AC") && error.contains("APPLY"));
    }

    #[test]
    fn lid_backups_respect_ac_only_and_legacy_modes() {
        let path = std::env::temp_dir().join(format!("caffeine-lid-{}.txt", std::process::id()));
        let blocker = LidSleepBlocker::new(path.clone());
        let saved = PowerSettings {
            scheme: LID_ACTION,
            ac: 1,
            dc: 2,
            manage_dc: false,
        };
        blocker.write_backup(saved).unwrap();
        let backup = blocker.read_backup().unwrap().unwrap();
        assert!(!backup.manage_dc);
        assert_eq!((backup.ac, backup.dc), (1, 2));
        fs::write(&path, format!("scheme={LID_ACTION}\nac=1\ndc=2\n")).unwrap();
        assert!(blocker.read_backup().unwrap().unwrap().manage_dc);
        fs::write(&path, "invalid").unwrap();
        assert!(blocker.read_backup().is_err());
        fs::remove_file(path).unwrap();
    }
}
