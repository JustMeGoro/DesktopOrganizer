use std::ffi::c_void;

#[cfg(windows)]
use windows::{
    core::{s, w, PCWSTR},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM},
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DWM_WINDOW_CORNER_PREFERENCE,
        },
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                EnumWindows, FindWindowExW, FindWindowW, GetWindowLongPtrW, SetWindowLongPtrW,
                SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOSIZE, SW_HIDE, SW_SHOW, SW_SHOWNORMAL, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
            },
        },
    },
};

#[cfg(windows)]
#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[cfg(windows)]
#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

/// Applies Windows 11 rounded corners, native Acrylic blur behind the window,
/// hides the window from Alt+Tab, and pins it to the bottom (desktop) layer.
#[cfg(windows)]
pub fn configure_desktop_panel_window(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        // 1. Hide from Alt+Tab and taskbar by setting WS_EX_TOOLWINDOW
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = (ex_style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        // 2. Apply Windows 11 rounded corners
        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        // 3. Apply native Acrylic blur (SetWindowCompositionAttribute)
        apply_acrylic(hwnd, 0x66161924);

        // 4. Send to bottom of z-order so it sits on the desktop behind normal apps
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub fn configure_desktop_panel_window(_raw_hwnd: *mut c_void) {}

#[cfg(windows)]
pub fn send_to_desktop_bottom(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

#[cfg(not(windows))]
pub fn send_to_desktop_bottom(_raw_hwnd: *mut c_void) {}

#[cfg(windows)]
unsafe fn apply_acrylic(hwnd: HWND, abgr_color: u32) {
    let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else {
        return;
    };
    let Some(proc_addr) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else {
        return;
    };

    type SetWindowCompositionAttributeFn =
        unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;
    let set_wca: SetWindowCompositionAttributeFn = std::mem::transmute(proc_addr);

    let mut policy = AccentPolicy {
        accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
        accent_flags: 2,
        gradient_color: abgr_color,
        animation_id: 0,
    };

    let mut data = WindowCompositionAttribData {
        attrib: 19, // WCA_ACCENT_POLICY
        pv_data: &mut policy as *mut _ as *mut c_void,
        cb_data: std::mem::size_of::<AccentPolicy>(),
    };

    let _ = set_wca(hwnd, &mut data);
}

/// Shows or hides the native Windows desktop icons (`SHELLDLL_DefView`).
#[cfg(windows)]
pub fn set_native_desktop_icons_visible(visible: bool) -> bool {
    unsafe {
        if let Some(def_view) = find_desktop_def_view() {
            let cmd = if visible { SW_SHOW } else { SW_HIDE };
            let _ = ShowWindow(def_view, cmd);
            return true;
        }
    }
    false
}

#[cfg(not(windows))]
pub fn set_native_desktop_icons_visible(_visible: bool) -> bool {
    false
}

#[cfg(windows)]
unsafe fn find_desktop_def_view() -> Option<HWND> {
    if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
        if let Ok(def_view) = FindWindowExW(progman, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null()) {
            if !def_view.0.is_null() {
                return Some(def_view);
            }
        }
    }

    let mut found = HWND::default();
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if let Ok(def_view) = FindWindowExW(hwnd, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null()) {
            if !def_view.0.is_null() {
                let target = lparam.0 as *mut HWND;
                *target = def_view;
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    let _ = EnumWindows(Some(enum_cb), LPARAM(&mut found as *mut HWND as isize));
    if !found.0.is_null() {
        Some(found)
    } else {
        None
    }
}

/// Opens a file, shortcut, or folder using the Windows shell default handler.
#[cfg(windows)]
pub fn open_path_with_shell(path: &str) -> Result<(), String> {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err(format!("Nepodařilo se otevřít cestu: {}", path));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn open_path_with_shell(_path: &str) -> Result<(), String> {
    Ok(())
}

/// Reveals a file or folder in Windows Explorer.
#[cfg(windows)]
pub fn reveal_in_explorer(path: &str) -> Result<(), String> {
    let args = format!("/select,\"{}\"", path);
    let wide_args: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let res = ShellExecuteW(
            HWND::default(),
            w!("open"),
            w!("explorer.exe"),
            PCWSTR(wide_args.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) <= 32 {
            return Err(format!("Nepodařilo se otevřít Explorer pro: {}", path));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_in_explorer(_path: &str) -> Result<(), String> {
    Ok(())
}
