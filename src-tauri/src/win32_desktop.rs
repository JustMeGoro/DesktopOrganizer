use std::ffi::c_void;

#[cfg(windows)]
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, RECT},
        Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
            DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
        },
        UI::{
            Input::KeyboardAndMouse::GetAsyncKeyState,
            Shell::{
                SHAppBarMessage, ShellExecuteW, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP,
                ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA,
            },
            WindowsAndMessaging::{
                BeginDeferWindowPos, DeferWindowPos, EndDeferWindowPos, EnumWindows, FindWindowExW,
                FindWindowW, GetParent, GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos,
                ShowWindow, SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, HWND_BOTTOM,
                SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
                SW_SHOW, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                WINDOW_LONG_PTR_INDEX, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
                WS_EX_TRANSPARENT, WS_MINIMIZEBOX,
            },
        },
    },
};

/// Configures a desktop panel window cleanly:
/// - Disables minimize box (survives Win+M)
/// - Hides from Alt+Tab and taskbar (`WS_EX_TOOLWINDOW`)
/// - Attaches owner to Windows desktop host (survives Win+D / Show Desktop)
/// - Suppresses DWM outer border and sets native Windows 11 hardware-accelerated backdrop
#[cfg(windows)]
pub fn configure_desktop_panel_window(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        // 1. Only remove WS_MINIMIZEBOX so Win+M cannot minimize panels; NEVER strip WS_CAPTION
        //    directly on a tao decorations(false) window or Windows 11 DWM will paint a white
        //    fallback titlebar strip behind the transparent client area!
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_MINIMIZEBOX.0 as isize));

        // 2. Hide from Alt+Tab & taskbar
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = (ex_style | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

        // 3. Attach owner (GWLP_HWNDPARENT = -8) to desktop shell so panels survive Win+D
        if let Some(desktop_owner) = find_desktop_owner_window() {
            let _ = SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(-8), desktop_owner.0 as isize);
        }

        // 4. Suppress DWM outer 1px border
        let border_none: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_none as *const _ as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        // 5. Place at desktop layer (above wallpaper/owner, below normal apps)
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
unsafe fn find_desktop_owner_window() -> Option<HWND> {
    if let Some(def_view) = find_desktop_def_view() {
        if let Ok(parent) = GetParent(def_view) {
            if !parent.0.is_null() {
                return Some(parent);
            }
        }
        return Some(def_view);
    }
    if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
        if !progman.0.is_null() {
            return Some(progman);
        }
    }
    None
}

/// Configures crisp, completely invisible outer corners for transparent desktop panels:
/// - Relies on Tauri's native `.transparent(true)` off-screen `DwmEnableBlurBehindWindow`
///   DirectComposition alpha sheet so `alpha = 0` pixels outside CSS `border-radius` are
///   100% invisible (NEVER calls `DwmExtendFrameIntoClientArea(-1)`, which on Windows 11 paints
///   a faint rectangular DWM glass tint triangle in the sharp outer corners outside CSS curves!).
/// - Suppresses DWM's 1px border (`DWMWA_COLOR_NONE`) and disables DWM's fixed 8px corner mask
///   (`DWMWCP_DONOTROUND`) so CSS draws smooth anti-aliased rounded corners at any radius (4..22px).
#[cfg(windows)]
pub fn apply_panel_backdrop(
    raw_hwnd: *mut c_void,
    theme: &str,
    _opacity: f64,
    _blur_enabled: bool,
    _corner_radius: u32,
) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        // Suppress DWM outer border so only our crisp CSS border is visible
        let border_none: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_none as *const _ as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let use_dark: BOOL = BOOL(if theme == "light" { 0 } else { 1 });
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &use_dark as *const _ as *const c_void,
            std::mem::size_of::<BOOL>() as u32,
        );

        // Let CSS draw smooth anti-aliased rounded corners (4..22px) without rectangular DWM tint
        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn apply_panel_backdrop(
    _raw_hwnd: *mut c_void,
    _theme: &str,
    _opacity: f64,
    _blur_enabled: bool,
    _corner_radius: u32,
) {
}

/// Configures the Settings Hub window with native Windows 11 dark frame, razor-sharp rounded
/// corners, soft drop shadow, and a subtle gray 1px DWM border (no double-edge artifacts).
#[cfg(windows)]
pub fn configure_settings_window(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let use_dark: BOOL = BOOL(1);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &use_dark as *const _ as *const c_void,
            std::mem::size_of::<BOOL>() as u32,
        );

        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );

        // Subtle neutral dark-gray hairline border (COLORREF: 0x00BBGGRR)
        let border_color: u32 = 0x004C4848;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const _ as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn configure_settings_window(_raw_hwnd: *mut c_void) {}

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

/// Returns true while the physical left mouse button is held down (active window drag or resize).
#[cfg(windows)]
pub fn is_left_mouse_down() -> bool {
    unsafe { (GetAsyncKeyState(0x01) as u16 & 0x8000) != 0 }
}

#[cfg(not(windows))]
pub fn is_left_mouse_down() -> bool {
    false
}

/// Configures the click-through Grid Overlay window with WS_EX_NOACTIVATE + WS_EX_TRANSPARENT
/// so showing or hiding it during a drag NEVER steals focus or interrupts Win32 dragging!
#[cfg(windows)]
pub fn configure_grid_overlay_window(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = (ex
            | WS_EX_TOOLWINDOW.0 as isize
            | WS_EX_NOACTIVATE.0 as isize
            | WS_EX_TRANSPARENT.0 as isize)
            & !(WS_EX_APPWINDOW.0 as isize);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_ex);

        if let Some(desktop_owner) = find_desktop_owner_window() {
            let _ = SetWindowLongPtrW(hwnd, WINDOW_LONG_PTR_INDEX(-8), desktop_owner.0 as isize);
        }

        let border_none: u32 = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_none as *const _ as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        let corner_pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const c_void,
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn configure_grid_overlay_window(_raw_hwnd: *mut c_void) {}

/// Shows a window WITHOUT stealing focus or interrupting an active drag loop, pinned at bottom.
#[cfg(windows)]
pub fn show_window_no_activate(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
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
pub fn show_window_no_activate(_raw_hwnd: *mut c_void) {}

#[cfg(windows)]
pub fn hide_window_no_activate(raw_hwnd: *mut c_void) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

#[cfg(not(windows))]
pub fn hide_window_no_activate(_raw_hwnd: *mut c_void) {}

/// Moves multiple windows simultaneously in ONE atomic DWM compositor commit on the UI thread
/// (`BeginDeferWindowPos` / `DeferWindowPos` / `EndDeferWindowPos`) without resizing (`SWP_NOSIZE`),
/// without Z-order reshuffling (`SWP_NOZORDER`), and without stealing focus (`SWP_NOACTIVATE`).
#[cfg(windows)]
pub fn move_windows_batch_atomic(moves: &[(isize, i32, i32)]) {
    if moves.is_empty() {
        return;
    }
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe {
        if let Ok(mut hdwp) = BeginDeferWindowPos(moves.len() as i32) {
            let mut ok = true;
            for &(raw_hwnd, x, y) in moves {
                let hwnd = HWND(raw_hwnd as *mut c_void);
                match DeferWindowPos(hdwp, hwnd, HWND::default(), x, y, 0, 0, flags) {
                    Ok(next) => hdwp = next,
                    Err(_) => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok && EndDeferWindowPos(hdwp).is_ok() {
                return;
            }
        }
        // Safe fallback if batch handle couldn't commit
        for &(raw_hwnd, x, y) in moves {
            let hwnd = HWND(raw_hwnd as *mut c_void);
            let _ = SetWindowPos(hwnd, HWND::default(), x, y, 0, 0, flags);
        }
    }
}

#[cfg(not(windows))]
pub fn move_windows_batch_atomic(_moves: &[(isize, i32, i32)]) {}

/// Atomically moves and resizes a window in a single GPU frame without stealing focus.
#[cfg(windows)]
pub fn set_window_bounds_atomic(raw_hwnd: *mut c_void, x: i32, y: i32, w: i32, h: i32) {
    let hwnd = HWND(raw_hwnd);
    unsafe {
        let _ = SetWindowPos(hwnd, HWND_BOTTOM, x, y, w, h, SWP_NOACTIVATE);
    }
}

#[cfg(not(windows))]
pub fn set_window_bounds_atomic(_raw_hwnd: *mut c_void, _x: i32, _y: i32, _w: i32, _h: i32) {}

/// Configures Windows autostart via HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
#[cfg(windows)]
pub fn set_start_with_windows(enabled: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let value_name = "DesktopOrganizer";

    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Nelze zjistit cestu k exe: {}", e))?;
        let exe_lossy = exe.to_string_lossy();
        if exe_lossy.to_lowercase().contains("\\target\\debug\\") {
            return Err(
                "Automatické spuštění funguje až v nainstalované (produkční) verzi aplikace."
                    .to_string(),
            );
        }
        let exe_str = format!("\"{}\"", exe_lossy);
        let status = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "add", key, "/v", value_name, "/t", "REG_SZ", "/d", &exe_str, "/f",
            ])
            .status()
            .map_err(|e| format!("Chyba zápisu do registru: {}", e))?;
        if !status.success() {
            return Err("Nepodařilo se nastavit automatické spuštění.".to_string());
        }
    } else {
        let _ = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["delete", key, "/v", value_name, "/f"])
            .status();
    }
    Ok(())
}

/// Returns true if DesktopOrganizer is currently registered in Windows HKCU Run autostart.
#[cfg(windows)]
pub fn is_start_with_windows_enabled() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("reg")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "DesktopOrganizer",
        ])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn set_start_with_windows(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
pub fn is_start_with_windows_enabled() -> bool {
    false
}

/// Shows or hides ONLY the native Windows desktop icons (`SysListView32` inside `SHELLDLL_DefView`)
/// while ALWAYS keeping `SHELLDLL_DefView` itself visible so the desktop wallpaper NEVER disappears!
#[cfg(windows)]
pub fn set_native_desktop_icons_visible(visible: bool) -> bool {
    unsafe {
        if let Some(def_view) = find_desktop_def_view() {
            // Ensure SHELLDLL_DefView itself is ALWAYS visible (hiding it hides the wallpaper on Win11!)
            let _ = ShowWindow(def_view, SW_SHOW);
            if let Ok(list_view) = FindWindowExW(
                def_view,
                HWND::default(),
                w!("SysListView32"),
                PCWSTR::null(),
            ) {
                if !list_view.0.is_null() {
                    let cmd = if visible { SW_SHOW } else { SW_HIDE };
                    let _ = ShowWindow(list_view, cmd);
                    return true;
                }
            }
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
        if let Ok(def_view) =
            FindWindowExW(progman, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null())
        {
            if !def_view.0.is_null() {
                return Some(def_view);
            }
        }
    }

    let mut found = HWND::default();
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if let Ok(def_view) =
            FindWindowExW(hwnd, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null())
        {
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

/// Returns the primary monitor work area (excluding the Windows taskbar — including
/// reserving full space when the taskbar is set to auto-hide!) in physical pixels:
/// `(x, y, width, height)`.
#[cfg(windows)]
pub fn get_primary_work_area_px(scale: f64, min_autohide_dp: u32) -> Option<(f64, f64, f64, f64)> {
    let mut rect = RECT::default();
    unsafe {
        if SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rect as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
        {
            let mut x = rect.left as f64;
            let mut y = rect.top as f64;
            let mut w = (rect.right - rect.left) as f64;
            let mut h = (rect.bottom - rect.top) as f64;

            let mut state_abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                ..Default::default()
            };
            let state = SHAppBarMessage(ABM_GETSTATE, &mut state_abd);
            let is_autohide = (state & (ABS_AUTOHIDE as usize)) != 0;

            if is_autohide && min_autohide_dp > 0 {
                let min_tb_px = (min_autohide_dp as f64 * scale.max(1.0)).round();
                let mut pos_abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    ..Default::default()
                };
                if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos_abd) != 0 {
                    let tb = pos_abd.rc;
                    let tb_w = (tb.right - tb.left).abs() as f64;
                    let tb_h = (tb.bottom - tb.top).abs() as f64;
                    match pos_abd.uEdge {
                        ABE_BOTTOM => {
                            let pad = tb_h.max(min_tb_px);
                            h = (h - pad).max(200.0);
                        }
                        ABE_TOP => {
                            let pad = tb_h.max(min_tb_px);
                            y += pad;
                            h = (h - pad).max(200.0);
                        }
                        ABE_LEFT => {
                            let pad = tb_w.max(min_tb_px);
                            x += pad;
                            w = (w - pad).max(200.0);
                        }
                        ABE_RIGHT => {
                            let pad = tb_w.max(min_tb_px);
                            w = (w - pad).max(200.0);
                        }
                        _ => {
                            h = (h - min_tb_px).max(200.0);
                        }
                    }
                } else {
                    h = (h - min_tb_px).max(200.0);
                }
            }

            if w > 200.0 && h > 200.0 {
                return Some((x, y, w, h));
            }
        }
    }
    None
}

#[cfg(not(windows))]
pub fn get_primary_work_area_px(_scale: f64, _min_autohide_dp: u32) -> Option<(f64, f64, f64, f64)> {
    None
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
