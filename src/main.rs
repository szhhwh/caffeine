#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
mod autostart;
mod config;
mod menu;
mod mode;
mod power;
mod tray;

use std::{
    ffi::c_void,
    mem::zeroed,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
            GWLP_USERDATA, GetMessageW, GetWindowLongPtrW, PostQuitMessage, RegisterClassW,
            SetWindowLongPtrW, TranslateMessage, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP,
            WM_NCCREATE, WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
    core::PCWSTR,
};

use app::App;

const ERROR_ALREADY_EXISTS: u32 = 183;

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
                WM_RBUTTONUP => {
                    if let Some(command) = menu::show(hwnd, (*app).current_mode()) {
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
    let hwnd = create_window(&class_name, hinstance, &mut *app)?;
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
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
    }
}
