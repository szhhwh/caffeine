use std::{mem::size_of, ptr::null_mut};

use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

use crate::{i18n as tr, wide};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "Caffeine";

fn registry_key(access: u32) -> Option<HKEY> {
    let key_name = wide(RUN_KEY);
    let mut key = null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_name.as_ptr(), 0, access, &mut key) };
    (status == 0).then_some(key)
}

fn startup_command() -> Result<Option<String>, String> {
    let key = registry_key(KEY_READ).ok_or_else(tr::registry_error)?;
    let name = wide(APP_NAME);
    let mut kind = 0;
    let mut value = vec![0u16; 32768];
    let mut size = (value.len() * size_of::<u16>()) as u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            null_mut(),
            &mut kind,
            value.as_mut_ptr().cast(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    decode_command(status, kind, &value, size)
}

fn decode_command(
    status: u32,
    kind: u32,
    value: &[u16],
    size: u32,
) -> Result<Option<String>, String> {
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    if status != 0 {
        return Err(tr::startup_error(status));
    }
    if kind != REG_SZ || size == 0 || !size.is_multiple_of(2) {
        return Err(tr::startup_conflict().into());
    }
    let value = value
        .get(..size as usize / 2)
        .ok_or_else(tr::registry_error)?;
    let length = value
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(value.len());
    Ok(Some(String::from_utf16_lossy(&value[..length])))
}

fn is_current(command: &str, path: &str) -> bool {
    command.trim().trim_matches('"').eq_ignore_ascii_case(path)
}

pub(crate) fn enabled() -> bool {
    std::env::current_exe().is_ok_and(|path| {
        startup_command()
            .ok()
            .flatten()
            .is_some_and(|command| is_current(&command, &path.to_string_lossy()))
    })
}

pub(crate) fn set(enable: bool) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let current = startup_command()?;
    if let Some(command) = &current
        && !is_current(command, &executable.to_string_lossy())
    {
        return Err(tr::startup_conflict().into());
    }
    if current.is_some() == enable {
        return Ok(());
    }
    let Some(key) = registry_key(KEY_WRITE) else {
        return Err(tr::registry_error().into());
    };
    let name = wide(APP_NAME);
    let status = unsafe {
        let status = if !enable {
            RegDeleteValueW(key, name.as_ptr())
        } else {
            let value = wide(&format!("\"{}\"", executable.display()));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * size_of::<u16>()) as u32,
            )
        };
        RegCloseKey(key);
        status
    };
    if status != 0 {
        return Err(tr::startup_error(status));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_or_non_string_startup_entries_cannot_be_overwritten() {
        use windows_sys::Win32::System::Registry::REG_EXPAND_SZ;
        assert_eq!(
            decode_command(ERROR_FILE_NOT_FOUND, 0, &[], 0).unwrap(),
            None
        );
        assert!(decode_command(5, 0, &[], 0).is_err());
        assert!(decode_command(0, REG_EXPAND_SZ, &[65, 0], 4).is_err());
        assert_eq!(
            decode_command(0, REG_SZ, &[65, 0], 4).unwrap().as_deref(),
            Some("A")
        );
    }

    #[test]
    fn startup_belongs_to_the_current_copy_only() {
        let current = r"C:\My Tools\Caffeine.exe";
        assert!(is_current(r#""C:\My Tools\caffeine.exe""#, current));
        assert!(is_current(current, current));
        assert!(!is_current(r#""C:\Portable\Caffeine.exe""#, current));
    }
}
