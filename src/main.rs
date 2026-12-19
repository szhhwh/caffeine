#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::{
    ffi::c_void,
    fs,
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::{
            LibraryLoader::GetModuleHandleW,
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
                RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
            },
        },
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CREATESTRUCTW, CheckMenuItem, CreatePopupMenu, CreateWindowExW,
                DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
                GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, HICON, HMENU,
                IMAGE_ICON, KillTimer, LR_SHARED, LoadImageW, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
                MF_STRING, MF_UNCHECKED, PostMessageW, PostQuitMessage, RegisterClassW,
                SM_CXSMICON, SM_CYSMICON, SetForegroundWindow, SetTimer, SetWindowLongPtrW,
                TPM_NONOTIFY, TPM_RETURNCMD, TrackPopupMenu, TranslateMessage, WM_APP, WM_CLOSE,
                WM_COMMAND, WM_DESTROY, WM_LBUTTONUP, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WM_TIMER,
                WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
            },
        },
    },
    core::PCWSTR,
};

const CALLBACK_MESSAGE: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const TIMER_ID: usize = 1;
const ICON_ACTIVE: u16 = 1;
const ICON_INACTIVE: u16 = 2;

const MENU_INFINITE: u32 = 101;
const MENU_TIMED_30: u32 = 102;
const MENU_TIMED_60: u32 = 103;
const MENU_TIMED_120: u32 = 104;
const MENU_SYSTEM_ONLY: u32 = 105;
const MENU_BLOCK_LID: u32 = 106;
const MENU_AUTOSTART: u32 = 107;
const MENU_EXIT: u32 = 108;

const ES_CONTINUOUS: u32 = 0x8000_0000;
const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

const ERROR_ALREADY_EXISTS: u32 = 183;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "Caffeine";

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

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(security_attributes: *const c_void, initial_owner: i32, name: PCWSTR)
    -> HANDLE;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Infinite,
    Timed30,
    Timed60,
    Timed120,
    SystemOnly,
    BlockLidSleep,
}

impl Mode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Infinite => "infinite",
            Self::Timed30 => "timed_30",
            Self::Timed60 => "timed_60",
            Self::Timed120 => "timed_120",
            Self::SystemOnly => "system_only",
            Self::BlockLidSleep => "block_lid_sleep",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "infinite" => Some(Self::Infinite),
            "timed_30" => Some(Self::Timed30),
            "timed_60" => Some(Self::Timed60),
            "timed_120" => Some(Self::Timed120),
            "system_only" => Some(Self::SystemOnly),
            "block_lid_sleep" => Some(Self::BlockLidSleep),
            _ => None,
        }
    }

    fn duration(self) -> Option<u64> {
        match self {
            Self::Timed30 => Some(30 * 60),
            Self::Timed60 => Some(60 * 60),
            Self::Timed120 => Some(120 * 60),
            _ => None,
        }
    }
}

struct Config {
    path: PathBuf,
}

impl Config {
    fn new() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
            });
        Self {
            path: base.join("Caffeine").join("state.txt"),
        }
    }

    fn load(&self) -> (Option<Mode>, Option<u64>) {
        let Ok(content) = fs::read_to_string(&self.path) else {
            return (None, None);
        };
        let mut mode = None;
        let mut remaining = None;
        for line in content.lines() {
            if let Some(value) = line.strip_prefix("mode=") {
                mode = Mode::from_str(value);
            } else if let Some(value) = line.strip_prefix("remaining=") {
                remaining = value.parse::<u64>().ok();
            }
        }
        (mode, remaining)
    }

    fn save(&self, mode: Option<Mode>, remaining: Option<u64>) {
        let Some(parent) = self.path.parent() else {
            return;
        };
        let _ = fs::create_dir_all(parent);
        let content = format!(
            "mode={}\nremaining={}\n",
            mode.map(Mode::as_str).unwrap_or(""),
            remaining.map(|value| value.to_string()).unwrap_or_default()
        );
        let temporary = self.path.with_extension("tmp");
        if fs::write(&temporary, content).is_ok() {
            let _ = fs::rename(temporary, &self.path);
        }
    }
}

struct LidSleepBlocker {
    backup_path: PathBuf,
    saved: Option<PowerSettings>,
    enabled: bool,
}

#[derive(Clone, Copy)]
struct PowerSettings {
    scheme: Guid,
    ac: u32,
    dc: u32,
}

impl LidSleepBlocker {
    fn new(backup_path: PathBuf) -> Self {
        Self {
            backup_path,
            saved: None,
            enabled: false,
        }
    }

    fn enable(&mut self) -> Result<(), String> {
        if self.enabled {
            return Ok(());
        }
        self.restore()?;
        let scheme = active_scheme()?;
        let saved = PowerSettings {
            scheme,
            ac: read_lid_action(scheme, false)?,
            dc: read_lid_action(scheme, true)?,
        };
        self.write_backup(saved)?;
        self.saved = Some(saved);
        let result = (|| {
            write_lid_action(scheme, false, 0)?;
            write_lid_action(scheme, true, 0)?;
            apply_scheme(scheme)
        })();
        if result.is_err() {
            let _ = self.restore();
            return result;
        }
        self.enabled = true;
        Ok(())
    }

    fn restore(&mut self) -> Result<(), String> {
        let saved = match self.saved {
            Some(saved) => Some(saved),
            None => self.read_backup()?,
        };
        let Some(saved) = saved else {
            return Ok(());
        };
        self.saved = Some(saved);
        self.enabled = false;
        if read_lid_action(saved.scheme, false)? == 0 {
            write_lid_action(saved.scheme, false, saved.ac)?;
        }
        if read_lid_action(saved.scheme, true)? == 0 {
            write_lid_action(saved.scheme, true, saved.dc)?;
        }
        apply_scheme(saved.scheme)?;
        let _ = fs::remove_file(&self.backup_path);
        self.saved = None;
        Ok(())
    }

    fn write_backup(&self, settings: PowerSettings) -> Result<(), String> {
        let Some(parent) = self.backup_path.parent() else {
            return Err("invalid backup path".to_string());
        };
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let temporary = self.backup_path.with_extension("tmp");
        let content = format!(
            "scheme={}\nac={}\ndc={}\n",
            settings.scheme, settings.ac, settings.dc
        );
        fs::write(&temporary, content).map_err(|error| error.to_string())?;
        fs::rename(temporary, &self.backup_path).map_err(|error| error.to_string())
    }

    fn read_backup(&self) -> Result<Option<PowerSettings>, String> {
        let Ok(content) = fs::read_to_string(&self.backup_path) else {
            return Ok(None);
        };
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
            }
        }
        match (scheme, ac, dc) {
            (Some(scheme), Some(ac), Some(dc)) if ac < 4 && dc < 4 => {
                Ok(Some(PowerSettings { scheme, ac, dc }))
            }
            _ => Err("invalid lid settings backup".to_string()),
        }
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
    format!("Windows API error: {status}")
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

struct App {
    hwnd: HWND,
    tray: NOTIFYICONDATAW,
    active_icon: HICON,
    inactive_icon: HICON,
    config: Config,
    lid: LidSleepBlocker,
    active: bool,
    mode: Option<Mode>,
    last_mode: Option<Mode>,
    remaining: Option<u64>,
    shutting_down: bool,
}

impl App {
    fn new(hinstance: HINSTANCE) -> Result<Self, String> {
        let config = Config::new();
        let (last_mode, remaining) = config.load();
        let lid = LidSleepBlocker::new(config.path.with_file_name("lid-settings-backup.txt"));
        Ok(Self {
            hwnd: null_mut(),
            tray: unsafe { zeroed() },
            active_icon: load_tray_icon(hinstance, ICON_ACTIVE)?,
            inactive_icon: load_tray_icon(hinstance, ICON_INACTIVE)?,
            config,
            lid,
            active: false,
            mode: None,
            last_mode,
            remaining,
            shutting_down: false,
        })
    }

    fn initialize(&mut self, hwnd: HWND) -> Result<(), String> {
        self.hwnd = hwnd;
        self.tray.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        self.tray.hWnd = hwnd;
        self.tray.uID = TRAY_ID;
        self.tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        self.tray.uCallbackMessage = CALLBACK_MESSAGE;
        self.sync_tray_state();
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &self.tray) };
        if added == 0 {
            return Err("failed to create tray icon".to_string());
        }
        let _ = self.lid.restore();
        Ok(())
    }

    fn handle_tray_message(&mut self, message: u32) {
        match message {
            WM_LBUTTONUP => {
                if self.active {
                    self.deactivate();
                } else {
                    self.activate_last_mode();
                }
            }
            WM_RBUTTONUP => self.show_menu(),
            _ => {}
        }
    }

    fn show_menu(&mut self) {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return;
        }
        unsafe {
            append_checked(
                menu,
                MENU_INFINITE,
                "∞ 无限模式",
                self.mode == Some(Mode::Infinite),
            );

            let timed = CreatePopupMenu();
            append_checked(
                timed,
                MENU_TIMED_30,
                "30 分钟",
                self.mode == Some(Mode::Timed30),
            );
            append_checked(
                timed,
                MENU_TIMED_60,
                "1 小时",
                self.mode == Some(Mode::Timed60),
            );
            append_checked(
                timed,
                MENU_TIMED_120,
                "2 小时",
                self.mode == Some(Mode::Timed120),
            );
            append_submenu(menu, timed, "▶ 定时模式");
            append_separator(menu);
            append_checked(
                menu,
                MENU_SYSTEM_ONLY,
                "允许熄屏",
                self.mode == Some(Mode::SystemOnly),
            );
            append_checked(
                menu,
                MENU_BLOCK_LID,
                "阻止关盖睡眠",
                self.mode == Some(Mode::BlockLidSleep),
            );
            append_separator(menu);
            append_checked(menu, MENU_AUTOSTART, "开机自启动", autostart_enabled());
            append_separator(menu);
            append_string(menu, MENU_EXIT, "退出");

            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.hwnd);
            let command = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                self.hwnd,
                null(),
            );
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            if command != 0 {
                self.handle_command(command as u32);
            }
        }
    }

    fn handle_command(&mut self, command: u32) {
        match command {
            MENU_INFINITE => self.set_mode(Mode::Infinite),
            MENU_TIMED_30 => self.set_mode(Mode::Timed30),
            MENU_TIMED_60 => self.set_mode(Mode::Timed60),
            MENU_TIMED_120 => self.set_mode(Mode::Timed120),
            MENU_SYSTEM_ONLY => self.set_mode(Mode::SystemOnly),
            MENU_BLOCK_LID => self.set_mode(Mode::BlockLidSleep),
            MENU_AUTOSTART => {
                if autostart_enabled() {
                    disable_autostart();
                } else {
                    enable_autostart();
                }
            }
            MENU_EXIT => self.request_exit(),
            _ => {}
        }
    }

    fn activate_last_mode(&mut self) {
        self.set_mode(self.last_mode.unwrap_or(Mode::Infinite));
    }

    fn set_mode(&mut self, mode: Mode) {
        if self.mode == Some(mode) && self.active {
            self.deactivate();
            return;
        }
        let resume_previous = !self.active && self.last_mode == Some(mode);
        let previous_remaining = self.remaining;
        if mode != Mode::BlockLidSleep {
            if self.lid.restore().is_err() {
                return;
            }
        }
        if mode == Mode::BlockLidSleep && self.lid.enable().is_err() {
            return;
        }
        unsafe {
            KillTimer(self.hwnd, TIMER_ID);
        }
        let remaining = mode.duration().unwrap_or(0);
        self.last_mode = Some(mode);
        self.remaining = mode.duration().map(|duration| {
            if resume_previous
                && previous_remaining.is_some_and(|value| value > 0 && value < duration)
            {
                previous_remaining.unwrap()
            } else {
                duration
            }
        });
        self.mode = Some(mode);
        self.active = true;
        let flags = if mode == Mode::SystemOnly || mode == Mode::BlockLidSleep {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED
        };
        unsafe {
            SetThreadExecutionState(flags);
        }
        if mode.duration().is_some() {
            if self.remaining.is_none() {
                self.remaining = Some(remaining);
            }
            unsafe {
                SetTimer(self.hwnd, TIMER_ID, 1000, None);
            }
        } else {
            self.remaining = None;
        }
        self.persist();
        self.update_tray();
    }

    fn deactivate(&mut self) {
        unsafe {
            KillTimer(self.hwnd, TIMER_ID);
            SetThreadExecutionState(ES_CONTINUOUS);
        }
        let _ = self.lid.restore();
        if self.mode.is_some_and(|mode| mode.duration().is_some()) {
            self.remaining = self.remaining.filter(|value| *value > 0);
        } else {
            self.remaining = None;
        }
        self.mode = None;
        self.active = false;
        self.persist();
        self.update_tray();
    }

    fn tick(&mut self) {
        let Some(remaining) = self.remaining else {
            return;
        };
        if remaining <= 1 {
            unsafe {
                KillTimer(self.hwnd, TIMER_ID);
                SetThreadExecutionState(ES_CONTINUOUS);
            }
            self.mode = None;
            self.active = false;
            self.remaining = Some(0);
            self.persist();
            self.update_tray();
        } else {
            self.remaining = Some(remaining - 1);
            self.update_tray();
        }
    }

    fn request_exit(&mut self) {
        unsafe {
            PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
        }
    }

    fn shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        if self.active {
            unsafe {
                KillTimer(self.hwnd, TIMER_ID);
                SetThreadExecutionState(ES_CONTINUOUS);
            }
            if self.mode.is_some_and(|mode| mode.duration().is_some()) {
                self.remaining = self.remaining.filter(|value| *value > 0);
            }
            self.active = false;
            self.mode = None;
        }
        let _ = self.lid.restore();
        self.persist();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.tray);
        }
    }

    fn persist(&self) {
        self.config.save(self.last_mode, self.remaining);
    }

    fn sync_tray_state(&mut self) {
        self.tray.hIcon = if self.active {
            self.active_icon
        } else {
            self.inactive_icon
        };
        let title = if !self.active {
            "Caffeine - 未激活".to_string()
        } else if let Some(remaining) = self.remaining {
            format!(
                "Caffeine - 剩余 {:02}:{:02}",
                remaining / 60,
                remaining % 60
            )
        } else {
            "Caffeine - 活跃中".to_string()
        };
        set_tip(&mut self.tray.szTip, &title);
    }

    fn update_tray(&mut self) {
        self.sync_tray_state();
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.tray);
        }
    }
}

fn append_string(menu: HMENU, id: u32, text: &str) {
    let text = wide(text);
    unsafe {
        AppendMenuW(menu, MF_STRING, id as usize, text.as_ptr());
    }
}

fn append_checked(menu: HMENU, id: u32, text: &str, checked: bool) {
    append_string(menu, id, text);
    unsafe {
        CheckMenuItem(menu, id, if checked { MF_CHECKED } else { MF_UNCHECKED });
    }
}

fn append_separator(menu: HMENU) {
    unsafe {
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
    }
}

fn append_submenu(menu: HMENU, submenu: HMENU, text: &str) {
    let text = wide(text);
    unsafe {
        AppendMenuW(menu, MF_STRING | MF_POPUP, submenu as usize, text.as_ptr());
    }
}

fn load_tray_icon(hinstance: HINSTANCE, resource: u16) -> Result<HICON, String> {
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

fn set_tip(target: &mut [u16; 128], value: &str) {
    target.fill(0);
    for (index, unit) in value.encode_utf16().take(target.len() - 1).enumerate() {
        target[index] = unit;
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let create = lparam as *const CREATESTRUCTW;
        if !create.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*create).lpCreateParams as isize);
        }
    }
    let app = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
    if !app.is_null() {
        let app = &mut *app;
        match message {
            CALLBACK_MESSAGE => app.handle_tray_message(lparam as u32),
            WM_COMMAND => app.handle_command((wparam & 0xffff) as u32),
            WM_TIMER if wparam == TIMER_ID => app.tick(),
            WM_CLOSE => {
                app.shutdown();
                DestroyWindow(hwnd);
            }
            WM_DESTROY => {
                app.shutdown();
                PostQuitMessage(0);
            }
            _ => {}
        }
    }
    DefWindowProcW(hwnd, message, wparam, lparam)
}

fn create_window(class_name: &[u16], hinstance: HINSTANCE, app: *mut App) -> Result<HWND, String> {
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != 1410 {
            return Err("failed to register window class".to_string());
        }
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinstance,
            app.cast(),
        );
        if hwnd.is_null() {
            Err("failed to create hidden window".to_string())
        } else {
            Ok(hwnd)
        }
    }
}

fn singleton() -> bool {
    let name = wide("Local\\Caffeine-Rust");
    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        !handle.is_null() && GetLastError() != ERROR_ALREADY_EXISTS
    }
}

fn registry_key(access: u32) -> Option<HKEY> {
    let key_name = wide(RUN_KEY);
    let mut key = null_mut();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, key_name.as_ptr(), 0, access, &mut key) };
    (status == 0).then_some(key)
}

fn autostart_enabled() -> bool {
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

fn enable_autostart() {
    let Some(key) = registry_key(KEY_WRITE) else {
        return;
    };
    let Ok(executable) = std::env::current_exe() else {
        unsafe {
            RegCloseKey(key);
        }
        return;
    };
    let value = wide(&format!("\"{}\"", executable.display()));
    let name = wide(APP_NAME);
    unsafe {
        RegSetValueExW(
            key,
            name.as_ptr(),
            0,
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * size_of::<u16>()) as u32,
        );
        RegCloseKey(key);
    }
}

fn disable_autostart() {
    let Some(key) = registry_key(KEY_WRITE) else {
        return;
    };
    let name = wide(APP_NAME);
    unsafe {
        let _ = RegDeleteValueW(key, name.as_ptr());
        RegCloseKey(key);
    }
}

fn run() -> Result<(), String> {
    if !singleton() {
        return Ok(());
    }
    let hinstance = unsafe { GetModuleHandleW(null()) };
    if hinstance.is_null() {
        return Err("failed to get module handle".to_string());
    }
    let class_name = wide("CaffeineRustTrayWindow");
    let mut app = Box::new(App::new(hinstance)?);
    let app_ptr = &mut *app as *mut App;
    let hwnd = create_window(&class_name, hinstance, app_ptr)?;
    app.initialize(hwnd)?;

    unsafe {
        let mut message = zeroed();
        loop {
            let result = GetMessageW(&mut message, null_mut(), 0, 0);
            if result <= 0 {
                break;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    drop(app);
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_and_tip_follow_activation_with_saved_time() {
        let mut app = App::new(unsafe { GetModuleHandleW(null()) }).unwrap();
        assert_ne!(app.active_icon, app.inactive_icon);
        app.remaining = Some(125);
        for (active, icon, title) in [
            (false, app.inactive_icon, "Caffeine - 未激活"),
            (true, app.active_icon, "Caffeine - 剩余 02:05"),
            (false, app.inactive_icon, "Caffeine - 未激活"),
        ] {
            app.active = active;
            app.sync_tray_state();
            assert_eq!(app.tray.hIcon, icon);
            assert!(app.tray.szTip.starts_with(&wide(title)));
        }
    }

    #[test]
    fn mode_names_round_trip() {
        for mode in [
            Mode::Infinite,
            Mode::Timed30,
            Mode::Timed60,
            Mode::Timed120,
            Mode::SystemOnly,
            Mode::BlockLidSleep,
        ] {
            assert_eq!(Mode::from_str(mode.as_str()), Some(mode));
        }
    }

    #[test]
    fn guid_text_round_trips() {
        let guid = Guid {
            data1: 0x5ca8_3367,
            data2: 0x6e45,
            data3: 0x459f,
            data4: [0xa2, 0x7b, 0x47, 0x6b, 0x1d, 0x01, 0xc9, 0x36],
        };
        assert_eq!(Guid::parse(&guid.to_string()), Some(guid));
    }
}
