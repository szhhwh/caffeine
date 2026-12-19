#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod automation;
mod autostart;
mod config;
mod i18n;
mod ipc;
mod menu;
mod mode;
mod policy;
mod power;
mod process;
mod tray;
mod ui;

use std::{
    ffi::c_void,
    mem::zeroed,
    ptr::{null, null_mut},
    sync::OnceLock,
};

use windows_sys::{
    Win32::{
        Foundation::{GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
            FindWindowW, GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, PostMessageW,
            PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SetWindowLongPtrW,
            TranslateMessage, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP, WM_MBUTTONUP,
            WM_NCCREATE, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
    core::PCWSTR,
};

use app::App;
use i18n as tr;

const ERROR_ALREADY_EXISTS: u32 = 183;
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(security_attributes: *const c_void, initial_owner: i32, name: PCWSTR)
    -> HANDLE;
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
        match message {
            tray::CALLBACK_MESSAGE => match lparam as u32 {
                WM_LBUTTONUP => (*app).toggle(),
                WM_MBUTTONUP => (*app).extend(),
                WM_RBUTTONUP => {
                    if let Some(command) = menu::show(hwnd, (*app).menu_state()) {
                        (*app).handle_command(command);
                    }
                }
                _ => {}
            },
            WM_COMMAND => {
                if let Some(command) = menu::command((wparam & 0xffff) as u32) {
                    (*app).handle_command(command);
                }
            }
            WM_TIMER if wparam == app::TIMER_ID => (*app).tick(),
            WM_TIMER if wparam == tray::RETRY_TIMER => (*app).restore_tray(),
            windows_sys::Win32::UI::WindowsAndMessaging::WM_POWERBROADCAST
            | windows_sys::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE => {
                PostMessageW(hwnd, policy::POWER_CHANGED, 0, 0);
                return 1;
            }
            policy::POWER_CHANGED => (*app).power_changed(),
            windows_sys::Win32::UI::WindowsAndMessaging::WM_ENDSESSION if wparam != 0 => {
                (*app).shutdown();
                return 0;
            }
            ipc::OPEN_PANEL => (*app).open_panel(),
            ipc::INCOMING => (*app).read_commands(),
            ipc::PANEL_FAILED => (*app).panel_failed(),
            value if value != 0 && TASKBAR_CREATED.get() == Some(&value) => (*app).restore_tray(),
            WM_CLOSE => {
                (*app).shutdown();
                DestroyWindow(hwnd);
                return 0;
            }
            WM_DESTROY => {
                (*app).shutdown();
                PostQuitMessage(0);
                return 0;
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
            return Err(tr::registering().into());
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
            Err(tr::hidden_window().into())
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

fn run() -> Result<(), String> {
    tr::Language::System.activate();
    let argument = std::env::args().nth(1);
    if argument.as_deref() == Some("--panel") {
        ui::run(ipc::Client::connect().map_err(|error| error.to_string())?);
        return Ok(());
    }
    let class_name = wide("CaffeineRustTrayWindow");
    if !singleton() {
        for _ in 0..30 {
            let existing = unsafe { FindWindowW(class_name.as_ptr(), null()) };
            if !existing.is_null() && unsafe { PostMessageW(existing, ipc::OPEN_PANEL, 0, 0) } != 0
            {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        return Err(tr::connect_error().into());
    }
    let hinstance = unsafe { GetModuleHandleW(null()) };
    if hinstance.is_null() {
        return Err(tr::module_error().into());
    }
    let mut app = Box::new(App::new(hinstance)?);
    TASKBAR_CREATED
        .get_or_init(|| unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });
    let hwnd = create_window(&class_name, hinstance, &mut *app)?;
    app.initialize(hwnd)?;
    if argument.as_deref() == Some("--ui") {
        app.open_panel();
    }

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
    app.shutdown();
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
    }
}
