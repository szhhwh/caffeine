use std::{mem::size_of, ptr::null_mut};

use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

use crate::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "Caffeine";

fn registry_key(access: u32) -> Option<HKEY> {
    let key_name = wide(RUN_KEY);
    let mut key = null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_name.as_ptr(), 0, access, &mut key) };
    (status == 0).then_some(key)
}

pub(crate) fn enabled() -> bool {
    let Some(key) = registry_key(KEY_READ) else {
        return false;
    };
    let name = wide(APP_NAME);
    let mut kind = 0;
    let mut size = 0;
    let status = unsafe {
        RegQueryValueExW(
            key,
            name.as_ptr(),
            null_mut(),
            &mut kind,
            null_mut(),
            &mut size,
        )
    };
    unsafe {
        RegCloseKey(key);
    }
    status == 0 && kind == REG_SZ && size > 0
}

pub(crate) fn toggle() {
    let disable = enabled();
    let Some(key) = registry_key(KEY_WRITE) else {
        return;
    };
    let name = wide(APP_NAME);
    unsafe {
        if disable {
            RegDeleteValueW(key, name.as_ptr());
        } else if let Ok(executable) = std::env::current_exe() {
            let value = wide(&format!("\"{}\"", executable.display()));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * size_of::<u16>()) as u32,
            );
        }
        RegCloseKey(key);
    }
}
