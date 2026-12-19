use crate::i18n as tr;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    mem::size_of,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, FILETIME, GetLastError, INVALID_HANDLE_VALUE, WAIT_TIMEOUT},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        Threading::{
            GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            QueryFullProcessImageNameW, WaitForSingleObject,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Process {
    pub pid: u32,
    pub name: String,
    created: u64,
}

fn enumerate(mut visit: impl FnMut(u32, String)) -> Result<(), String> {
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(tr::process_error().into());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    if unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) } == 0 {
        return Err(tr::process_error().into());
    }
    loop {
        let length = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..length]);
        if entry.th32ProcessID > 4 && !name.eq_ignore_ascii_case("caffeine.exe") {
            visit(entry.th32ProcessID, name);
        }
        if unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) } == 0 {
            if unsafe { GetLastError() } != ERROR_NO_MORE_FILES {
                return Err(tr::process_error().into());
            }
            break;
        }
    }
    Ok(())
}

pub(crate) fn names() -> Result<HashSet<String>, String> {
    let mut names = HashSet::new();
    enumerate(|_, name| {
        names.insert(name.to_lowercase());
    })?;
    Ok(names)
}

pub(crate) fn list(query: &str) -> Result<Vec<Process>, String> {
    let mut items = Vec::new();
    let query = query.to_lowercase();
    enumerate(|pid, name| {
        if (name.to_lowercase().contains(&query) || pid.to_string() == query)
            && let Ok((watch, created)) = Watch::open(pid)
            && watch.matches_name(&name)
        {
            items.push(Process { pid, name, created });
        }
    })?;
    items.sort_unstable_by(|left, right| (&left.name, left.pid).cmp(&(&right.name, right.pid)));
    Ok(items)
}

pub(crate) struct Watch(OwnedHandle);

impl Watch {
    fn matches_name(&self, expected: &str) -> bool {
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        if unsafe {
            QueryFullProcessImageNameW(self.0.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut length)
        } == 0
        {
            return false;
        }
        String::from_utf16_lossy(&buffer[..length as usize])
            .rsplit('\\')
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(expected))
    }

    fn open(pid: u32) -> Result<(Self, u64), String> {
        let raw = unsafe {
            OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            )
        };
        if raw.is_null() {
            return Err(tr::process_gone().into());
        }
        let watch = Self(unsafe { OwnedHandle::from_raw_handle(raw) });
        let mut created = FILETIME::default();
        if unsafe {
            GetProcessTimes(
                raw,
                &mut created,
                &mut FILETIME::default(),
                &mut FILETIME::default(),
                &mut FILETIME::default(),
            )
        } == 0
        {
            return Err(tr::process_time().into());
        }
        let timestamp =
            (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
        Ok((watch, timestamp))
    }

    pub fn bind(process: &Process) -> Result<Self, String> {
        let (watch, timestamp) = Self::open(process.pid)?;
        if process.created != timestamp || !watch.matches_name(&process.name) || !watch.running() {
            return Err(tr::process_changed().into());
        }
        Ok(watch)
    }

    pub fn running(&self) -> bool {
        unsafe { WaitForSingleObject(self.0.as_raw_handle(), 0) == WAIT_TIMEOUT }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_identity_and_exit_use_the_open_handle() {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "process::tests::short_lived_process",
                "--nocapture",
            ])
            .env("CAFFEINE_TEST_PIPE", "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let mut process = list(&child.id().to_string())
            .unwrap()
            .into_iter()
            .find(|item| item.pid == child.id())
            .unwrap();
        let watch = Watch::bind(&process).unwrap();
        let mut wrong = process.clone();
        wrong.name = "different.exe".into();
        assert!(Watch::bind(&wrong).is_err());
        process.created += 1;
        assert!(Watch::bind(&process).is_err());
        assert!(watch.running());
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
        assert!(!watch.running());
    }

    #[test]
    fn short_lived_process() {
        if std::env::var_os("CAFFEINE_TEST_PIPE").is_some() {
            let _ = std::io::stdin().read_line(&mut String::new());
        }
    }
}
