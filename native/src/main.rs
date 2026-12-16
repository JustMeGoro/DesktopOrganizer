#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod core;
mod render;
mod ui;

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE},
    },
};

fn main() {
    // Enable crisp Per-Monitor V2 DPI scaling before creating any window
    core::win32_desktop::enable_per_monitor_dpi();

    // If an older instance is already running, cleanly ask it to close and replace it
    // (so launching a freshly compiled .exe always shows the latest version immediately!)
    let _guard = unsafe {
        let h = CreateMutexW(None, false, w!("Local\\DesktopOrganizerNativeMutex"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(old_hwnd) = FindWindowW(w!("DesktopOrganizerNativeCanvas"), PCWSTR::null()) {
                if !old_hwnd.0.is_null() {
                    let _ = PostMessageW(old_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            }
        }
        h
    };

    if let Err(err) = app::canvas::run_native_app() {
        eprintln!("DesktopOrganizer Native error: {}", err);
    }
}
