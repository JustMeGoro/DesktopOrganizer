use std::ffi::c_void;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{BOOL, HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{
                DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CLOAKED,
                DWMWA_COLOR_NONE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWCP_DONOTROUND, DWMWCP_ROUND, DWM_WINDOW_CORNER_PREFERENCE,
            },
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW,
            },
        },
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER},
            Memory::{SetProcessWorkingSetSizeEx, SETPROCESSWORKINGSETSIZEEX_FLAGS},
            Threading::GetCurrentProcess,
        },
        UI::{
            Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW},
            HiDpi::{
                GetDpiForMonitor, GetDpiForWindow, SetProcessDpiAwarenessContext,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
            },
            Input::KeyboardAndMouse::{
                GetKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT,
                MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
            },
            Shell::{
                Common::COMDLG_FILTERSPEC, FileOpenDialog, FileSaveDialog, IFileOpenDialog,
                IFileSaveDialog, SHAppBarMessage, ShellExecuteW, ABE_BOTTOM, ABE_LEFT, ABE_RIGHT,
                ABE_TOP, ABM_GETSTATE, ABM_GETTASKBARPOS, ABS_AUTOHIDE, APPBARDATA,
                FOS_FORCEFILESYSTEM, FOS_OVERWRITEPROMPT, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{
                EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos,
                GetForegroundWindow, GetParent, GetSystemMetrics, GetWindow, GetWindowLongPtrW,
                GetWindowRect, IsIconic,
                IsWindowVisible, SetWindowLongPtrW, SetWindowPos, ShowWindow,
                SystemParametersInfoW, GWL_EXSTYLE, GWL_STYLE, GW_HWNDNEXT, HWND_BOTTOM,
                SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, SW_SHOWNORMAL,
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_LONG_PTR_INDEX, WS_EX_APPWINDOW,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_MINIMIZEBOX,
            },
        },
    },
};

pub fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn get_window_scale(hwnd: HWND) -> f64 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f64 / 96.0
    }
}

/// Configures the transparent DirectComposition desktop overlay HWND so it:
/// - Survives Win+M (no WS_MINIMIZEBOX)
/// - Stays out of Alt+Tab & Taskbar (WS_EX_TOOLWINDOW)
/// - Attaches owner to Windows Desktop host (survives Win+D / Show Desktop!)
/// - Has zero DWM border / corner override
/// - Sits at HWND_BOTTOM (above wallpaper/desktop, below normal apps)
pub fn configure_desktop_canvas_window(hwnd: HWND) {
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_MINIMIZEBOX.0 as isize));

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_ex = (ex_style | WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize)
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

/// Immediately sends the desktop canvas to the bottom of normal application windows
/// (while staying above its Progman/WorkerW desktop owner).
pub fn pin_canvas_to_bottom(hwnd: HWND) {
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

/// Walks the Win32 Z-order BELOW `canvas` (`GW_HWNDNEXT`) until reaching the desktop host
/// (`Progman` / `WorkerW`). Returns `true` if ANY visible, non-cloaked normal application window
/// sits between `canvas` and the desktop — meaning `canvas` got stranded above apps (e.g. after
/// spamming Win+D / Alt+Tab / Win+Tab) and must be re-pinned to `HWND_BOTTOM`.
///
/// Crucially, during `Win+D` (Show Desktop), Windows raises `Progman` above normal apps so we hit
/// `Progman` FIRST (0 apps between `canvas` and `Progman`) and return `false` — keeping widgets
/// 100% visible on Show Desktop!
pub fn is_canvas_stranded_above_apps(canvas: HWND) -> bool {
    unsafe {
        let desktop_owner = find_desktop_owner_window();
        let mut cur = canvas;
        let mut hops = 0u32;
        while hops < 128 {
            hops += 1;
            let Ok(next) = GetWindow(cur, GW_HWNDNEXT) else {
                break;
            };
            if next.0.is_null() {
                break;
            }
            cur = next;

            // Reached the desktop host -> canvas is cleanly sitting right above the desktop!
            if desktop_owner == Some(cur) {
                return false;
            }

            if !IsWindowVisible(cur).as_bool() || IsIconic(cur).as_bool() {
                continue;
            }

            let mut cls_buf = [0u16; 64];
            let clen = GetClassNameW(cur, &mut cls_buf) as usize;
            let cls = String::from_utf16_lossy(&cls_buf[..clen]);
            if cls == "Progman" || cls == "WorkerW" {
                return false;
            }
            if cls == "Shell_TrayWnd"
                || cls == "Shell_SecondaryTrayWnd"
                || cls == "Windows.UI.Core.CoreWindow"
                || cls == "ApplicationFrameWindow" && is_window_cloaked(cur)
                || cls == "DesktopOrganizerNativeCanvas"
                || cls == "DesktopOrganizerNativeSettings"
            {
                continue;
            }

            // Skip cloaked UWP/virtual-desktop windows and invisible helper tool windows
            if is_window_cloaked(cur) {
                continue;
            }
            let ex = GetWindowLongPtrW(cur, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0) != 0 && (ex & WS_EX_APPWINDOW.0) == 0 {
                continue;
            }

            // Found a real visible application window sitting BELOW our desktop canvas!
            return true;
        }
        false
    }
}

unsafe fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED,
        &mut cloaked as *mut u32 as *mut c_void,
        std::mem::size_of::<u32>() as u32,
    )
    .is_ok()
        && cloaked != 0
}

pub fn set_window_click_through(hwnd: HWND, click_through: bool) {
    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = if click_through {
            ex_style | WS_EX_TRANSPARENT.0 as isize
        } else {
            ex_style & !(WS_EX_TRANSPARENT.0 as isize)
        };
        if next != ex_style {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        }
    }
}

pub fn configure_settings_window(hwnd: HWND) {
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

        let border_color: u32 = 0x004C4848;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_color as *const _ as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }
}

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

pub fn get_cursor_pos_px() -> Option<(i32, i32)> {
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_ok() {
            return Some((pt.x, pt.y));
        }
    }
    None
}

pub fn trim_process_memory() {
    unsafe {
        let handle = GetCurrentProcess();
        let _ = SetProcessWorkingSetSizeEx(
            handle,
            usize::MAX,
            usize::MAX,
            SETPROCESSWORKINGSETSIZEEX_FLAGS(0),
        );
    }
}

pub fn show_window_no_activate(hwnd: HWND) {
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

pub fn hide_window_no_activate(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

pub fn set_native_desktop_icons_visible(visible: bool) -> bool {
    unsafe {
        if let Some(def_view) = find_desktop_def_view() {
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

pub fn get_primary_work_area_px(scale: f64, min_autohide_dp: u32) -> (f64, f64, f64, f64) {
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

            if is_autohide {
                let mut pos_abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    ..Default::default()
                };
                if min_autohide_dp > 0 {
                    let min_tb_px = (min_autohide_dp as f64 * scale.max(1.0)).round();
                    if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos_abd) != 0 {
                        let tb = pos_abd.rc;
                        let tb_w = (tb.right - tb.left).abs() as f64;
                        let tb_h = (tb.bottom - tb.top).abs() as f64;
                        match pos_abd.uEdge {
                            ABE_BOTTOM => h = (h - tb_h.max(min_tb_px)).max(200.0),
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
                            ABE_RIGHT => w = (w - tb_w.max(min_tb_px)).max(200.0),
                            _ => h = (h - min_tb_px).max(200.0),
                        }
                    } else {
                        h = (h - min_tb_px).max(200.0);
                    }
                } else {
                    // Always leave a 2px uncovered strip on the auto-hide taskbar edge so
                    // Windows 11 NEVER treats our WS_POPUP canvas as fullscreen and never
                    // blocks the hidden 2px Shell_TrayWnd hover-activation strip!
                    let edge = if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos_abd) != 0 {
                        pos_abd.uEdge
                    } else {
                        ABE_BOTTOM
                    };
                    match edge {
                        ABE_BOTTOM => h = (h - 2.0).max(200.0),
                        ABE_TOP => {
                            y += 2.0;
                            h = (h - 2.0).max(200.0);
                        }
                        ABE_LEFT => {
                            x += 2.0;
                            w = (w - 2.0).max(200.0);
                        }
                        ABE_RIGHT => w = (w - 2.0).max(200.0),
                        _ => h = (h - 2.0).max(200.0),
                    }
                }
            }

            if w > 200.0 && h > 200.0 {
                return (x, y, w, h);
            }
        }
    }
    (0.0, 0.0, 1920.0, 1032.0)
}

#[derive(Debug, Clone)]
pub struct MonitorInfo {
    pub id: String,
    pub index: usize,
    pub label: String,
    pub is_primary: bool,
    pub work_x_px: i32,
    pub work_y_px: i32,
    pub work_w_px: i32,
    pub work_h_px: i32,
    pub mon_x_px: i32,
    pub mon_y_px: i32,
    pub mon_w_px: i32,
    pub mon_h_px: i32,
    pub scale: f64,
}

/// Enumerates all connected monitors with their physical work-area rectangles and per-monitor DPI.
/// Primary monitor is always sorted first (index 0); remaining monitors are sorted left-to-right.
pub fn enumerate_monitors(min_autohide_dp: u32) -> Vec<MonitorInfo> {
    struct RawMon {
        id: String,
        is_primary: bool,
        rc_work: RECT,
        rc_mon: RECT,
        scale: f64,
    }

    unsafe extern "system" fn enum_mon_cb(
        hmon: HMONITOR,
        _hdc: HDC,
        _rc: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<RawMon>);
        let mut info = MONITORINFOEXW {
            monitorInfo: MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFOEXW>() as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO).as_bool() {
            let end = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let id = String::from_utf16_lossy(&info.szDevice[..end]);
            const MONITORINFOF_PRIMARY: u32 = 1;
            let is_primary = (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0;

            let mut dpix: u32 = 96;
            let mut dpiy: u32 = 96;
            let scale = if GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpix, &mut dpiy).is_ok()
                && dpix > 0
            {
                dpix as f64 / 96.0
            } else {
                1.0
            };

            list.push(RawMon {
                id,
                is_primary,
                rc_work: info.monitorInfo.rcWork,
                rc_mon: info.monitorInfo.rcMonitor,
                scale,
            });
        }
        BOOL(1)
    }

    let mut raw: Vec<RawMon> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_mon_cb),
            LPARAM(&mut raw as *mut Vec<RawMon> as isize),
        );
    }

    // Check global auto-hide taskbar state once
    let (is_autohide, tb_edge, tb_w_px, tb_h_px) = unsafe {
        let mut state_abd = APPBARDATA {
            cbSize: std::mem::size_of::<APPBARDATA>() as u32,
            ..Default::default()
        };
        let state = SHAppBarMessage(ABM_GETSTATE, &mut state_abd);
        let ah = (state & (ABS_AUTOHIDE as usize)) != 0;
        if ah {
            let mut pos_abd = APPBARDATA {
                cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                ..Default::default()
            };
            if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos_abd) != 0 {
                let tb = pos_abd.rc;
                (
                    true,
                    pos_abd.uEdge,
                    (tb.right - tb.left).abs() as f64,
                    (tb.bottom - tb.top).abs() as f64,
                )
            } else {
                (true, ABE_BOTTOM, 48.0, 48.0)
            }
        } else {
            (false, ABE_BOTTOM, 0.0, 0.0)
        }
    };

    raw.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then_with(|| a.rc_mon.left.cmp(&b.rc_mon.left))
            .then_with(|| a.rc_mon.top.cmp(&b.rc_mon.top))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut out = Vec::with_capacity(raw.len());
    for (idx, m) in raw.into_iter().enumerate() {
        let mut wx = m.rc_work.left as f64;
        let mut wy = m.rc_work.top as f64;
        let mut ww = (m.rc_work.right - m.rc_work.left) as f64;
        let mut wh = (m.rc_work.bottom - m.rc_work.top) as f64;

        if is_autohide {
            let strip = if min_autohide_dp > 0 {
                let min_px = (min_autohide_dp as f64 * m.scale.max(1.0)).round();
                match tb_edge {
                    ABE_LEFT | ABE_RIGHT => tb_w_px.max(min_px),
                    _ => tb_h_px.max(min_px),
                }
            } else {
                2.0
            };
            if m.is_primary {
                match tb_edge {
                    ABE_BOTTOM => wh = (wh - strip).max(200.0),
                    ABE_TOP => {
                        wy += strip;
                        wh = (wh - strip).max(200.0);
                    }
                    ABE_LEFT => {
                        wx += strip;
                        ww = (ww - strip).max(200.0);
                    }
                    ABE_RIGHT => ww = (ww - strip).max(200.0),
                    _ => wh = (wh - strip).max(200.0),
                }
            } else {
                // Leave a small strip on the bottom edge of secondary monitors when auto-hide
                // taskbar is active so Shell_SecondaryTrayWnd hover activation still works.
                wh = (wh - strip).max(200.0);
            }
        }

        let label = if m.is_primary {
            format!("Monitor {} (Primární)", idx + 1)
        } else {
            format!("Monitor {}", idx + 1)
        };

        out.push(MonitorInfo {
            id: m.id,
            index: idx,
            label,
            is_primary: m.is_primary,
            work_x_px: wx.round() as i32,
            work_y_px: wy.round() as i32,
            work_w_px: ww.round().max(200.0) as i32,
            work_h_px: wh.round().max(200.0) as i32,
            mon_x_px: m.rc_mon.left,
            mon_y_px: m.rc_mon.top,
            mon_w_px: (m.rc_mon.right - m.rc_mon.left).max(200),
            mon_h_px: (m.rc_mon.bottom - m.rc_mon.top).max(200),
            scale: m.scale,
        });
    }

    if out.is_empty() {
        let (wx, wy, ww, wh) = get_primary_work_area_px(1.0, min_autohide_dp);
        out.push(MonitorInfo {
            id: r"\\.\DISPLAY1".to_string(),
            index: 0,
            label: "Monitor 1 (Primární)".to_string(),
            is_primary: true,
            work_x_px: wx as i32,
            work_y_px: wy as i32,
            work_w_px: ww as i32,
            work_h_px: wh as i32,
            mon_x_px: wx as i32,
            mon_y_px: wy as i32,
            mon_w_px: ww as i32,
            mon_h_px: wh as i32,
            scale: 1.0,
        });
    }

    out
}

/// Detects whether an auto-hide Windows taskbar (`Shell_TrayWnd`) is currently popped up.
///
/// IMPORTANT: `SHAppBarMessage` sends synchronous cross-process IPC directly to `Shell_TrayWnd`
/// (`explorer.exe`). Calling it at 40 Hz can starve Explorer's auto-hide hover timer and prevent
/// the taskbar from popping up! Therefore we cache the `SHAppBarMessage` metadata for 3 seconds
/// and only perform pure kernel `GetWindowRect` / `IsWindowVisible` reads on each 25ms tick.
///
/// Returns `(is_autohide, edge, target_full_intrusion_px)`.
pub fn get_autohide_taskbar_intrusion_px() -> (bool, u32, f64) {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    struct CachedBarInfo {
        last_refresh: Instant,
        is_autohide: bool,
        edge: u32,
        full_bar_px: f64,
        tray_hwnd: isize,
        cursor_left_at: Option<Instant>,
    }

    static CACHE: Mutex<Option<CachedBarInfo>> = Mutex::new(None);

    unsafe {
        let now = Instant::now();
        let (is_autohide, edge, full_bar_px, tray_raw) = {
            let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            let needs_refresh = match guard.as_ref() {
                None => true,
                Some(c) => now.duration_since(c.last_refresh) >= Duration::from_secs(3),
            };
            if needs_refresh {
                let mut state_abd = APPBARDATA {
                    cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                    ..Default::default()
                };
                let state = SHAppBarMessage(ABM_GETSTATE, &mut state_abd);
                let ah = (state & (ABS_AUTOHIDE as usize)) != 0;

                let (ed, bar_px) = if ah {
                    let mut pos_abd = APPBARDATA {
                        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
                        ..Default::default()
                    };
                    if SHAppBarMessage(ABM_GETTASKBARPOS, &mut pos_abd) != 0 {
                        let rc = pos_abd.rc;
                        let px = match pos_abd.uEdge {
                            ABE_LEFT | ABE_RIGHT => (rc.right - rc.left).abs() as f64,
                            _ => (rc.bottom - rc.top).abs() as f64,
                        };
                        (pos_abd.uEdge, px.clamp(36.0, 120.0))
                    } else {
                        (ABE_BOTTOM, 48.0)
                    }
                } else {
                    (ABE_BOTTOM, 0.0)
                };

                let tray = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
                    .map(|h| h.0 as isize)
                    .unwrap_or(0);

                let prev_left = guard.as_ref().and_then(|c| c.cursor_left_at);

                *guard = Some(CachedBarInfo {
                    last_refresh: now,
                    is_autohide: ah,
                    edge: ed,
                    full_bar_px: bar_px,
                    tray_hwnd: tray,
                    cursor_left_at: if ah { prev_left } else { None },
                });
            }
            let c = guard.as_ref().unwrap();
            (c.is_autohide, c.edge, c.full_bar_px, c.tray_hwnd)
        };

        if !is_autohide {
            return (false, edge, 0.0);
        }

        let scr_w = GetSystemMetrics(SM_CXSCREEN) as f64;
        let scr_h = GetSystemMetrics(SM_CYSCREEN) as f64;
        if scr_w <= 0.0 || scr_h <= 0.0 {
            return (true, edge, 0.0);
        }

        // Pure kernel read of Shell_TrayWnd rect (zero IPC to explorer.exe!)
        let mut tray_visible_px = 0.0;
        let tray = HWND(tray_raw as *mut c_void);
        if !tray.0.is_null() && IsWindowVisible(tray).as_bool() {
            let mut tr = RECT::default();
            if GetWindowRect(tray, &mut tr).is_ok() {
                tray_visible_px = match edge {
                    ABE_BOTTOM => (scr_h - tr.top as f64).max(0.0),
                    ABE_TOP => (tr.bottom as f64).max(0.0),
                    ABE_LEFT => (tr.right as f64).max(0.0),
                    ABE_RIGHT => (scr_w - tr.left as f64).max(0.0),
                    _ => (scr_h - tr.top as f64).max(0.0),
                };
            }
        }

        // Windows 11 XAML taskbar quirk:
        // - On slide-OUT, Shell_TrayWnd snaps GetWindowRect to full height immediately at t=0.
        // - On slide-IN, Windows animates XAML visually FIRST while GetWindowRect stays at full
        //   height until the animation finishes (~300ms later!).
        // To react the INSTANT it starts sliding back down, we detect when the cursor leaves the
        // taskbar zone while no taskbar/Start/tray flyout is focused (~70ms hover-leave debounce).
        // If Shell_TrayWnd is STILL open after 550ms (e.g. flashing alert), we treat it as open.
        let rect_open = tray_visible_px > 6.0;
        let target_px = full_bar_px.max(tray_visible_px).min(140.0);

        let is_open = if !rect_open {
            let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = guard.as_mut() {
                c.cursor_left_at = None;
            }
            false
        } else {
            let cursor_on_bar = if let Some((px, py)) = get_cursor_pos_px() {
                let (cx, cy) = (px as f64, py as f64);
                let margin = target_px + 10.0;
                match edge {
                    ABE_BOTTOM => cy >= scr_h - margin,
                    ABE_TOP => cy <= margin,
                    ABE_LEFT => cx <= margin,
                    ABE_RIGHT => cx >= scr_w - margin,
                    _ => cy >= scr_h - margin,
                }
            } else {
                false
            };

            let shell_popup_focused = {
                let fg = GetForegroundWindow();
                if fg.0.is_null() {
                    false
                } else {
                    let mut buf = [0u16; 64];
                    let len = GetClassNameW(fg, &mut buf) as usize;
                    let cls = String::from_utf16_lossy(&buf[..len]);
                    matches!(
                        cls.as_str(),
                        "Shell_TrayWnd"
                            | "Shell_SecondaryTrayWnd"
                            | "Windows.UI.Core.CoreWindow"
                            | "XamlExplorerHostIslandWindow"
                            | "TopLevelWindowForOverflowXamlIsland"
                            | "NotifyIconOverflowWindow"
                            | "#32768"
                    )
                }
            };

            let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = guard.as_mut() {
                if cursor_on_bar || shell_popup_focused {
                    c.cursor_left_at = None;
                    true
                } else {
                    let left_at = *c.cursor_left_at.get_or_insert(now);
                    let elapsed_ms = now.duration_since(left_at).as_millis();
                    // Between 70ms and 550ms after cursor leaves: predict taskbar sliding down
                    // so our panels glide back in perfect sync with Windows 11's XAML animation!
                    // If Shell_TrayWnd is still open after 550ms (flashing app), stay shrunk.
                    elapsed_ms < 70 || elapsed_ms > 550
                }
            } else {
                true
            }
        };

        if is_open {
            (true, edge, target_px)
        } else {
            (true, edge, 0.0)
        }
    }
}

/// Returns `true` if physical screen cursor `(px, py)` is within the auto-hide taskbar's
/// edge trigger zone or currently popped-up area (so our canvas MUST remain click-through).
pub fn is_cursor_in_taskbar_zone(px: i32, py: i32, edge: u32, intr_px: f64) -> bool {
    unsafe {
        let scr_w = GetSystemMetrics(SM_CXSCREEN) as f64;
        let scr_h = GetSystemMetrics(SM_CYSCREEN) as f64;
        if scr_w <= 0.0 || scr_h <= 0.0 {
            return false;
        }
        let zone = intr_px.max(6.0) + 4.0;
        let (cx, cy) = (px as f64, py as f64);
        match edge {
            ABE_BOTTOM => cy >= scr_h - zone,
            ABE_TOP => cy <= zone,
            ABE_LEFT => cx <= zone,
            ABE_RIGHT => cx >= scr_w - zone,
            _ => cy >= scr_h - zone,
        }
    }
}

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
            return Err("Automatické spuštění funguje až v produkční verzi aplikace.".to_string());
        }
        let exe_str = format!("\"{}\"", exe_lossy);
        let status = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["add", key, "/v", value_name, "/t", "REG_SZ", "/d", &exe_str, "/f"])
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

/// Native Windows IFileOpenDialog for choosing a folder, executable, or image.
pub fn pick_path_dialog(owner: HWND, folder_only: bool, image_filter: bool) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts |= FOS_FORCEFILESYSTEM;
        if folder_only {
            opts |= FOS_PICKFOLDERS;
        }
        let _ = dialog.SetOptions(opts);

        if image_filter && !folder_only {
            let filters = [COMDLG_FILTERSPEC {
                pszName: w!("Obrázky (*.png;*.jpg;*.jpeg;*.webp;*.bmp)"),
                pszSpec: w!("*.png;*.jpg;*.jpeg;*.webp;*.bmp"),
            }];
            let _ = dialog.SetFileTypes(&filters);
        }

        dialog.Show(owner).ok()?;
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let result = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const c_void));
        result
    }
}

/// Native Windows full-spectrum Color Picker dialog (`ChooseColorW`).
/// Returns `#rrggbb` on OK, or `None` on Cancel.
pub fn pick_color_dialog(owner: HWND, initial_rgb: (u8, u8, u8)) -> Option<String> {
    use std::sync::Mutex;
    use windows::Win32::Foundation::COLORREF;

    static CUSTOM_COLORS: Mutex<[COLORREF; 16]> = Mutex::new([COLORREF(0x00FFFFFF); 16]);
    let mut cust = CUSTOM_COLORS
        .lock()
        .map(|g| *g)
        .unwrap_or([COLORREF(0x00FFFFFF); 16]);

    // Windows COLORREF is 0x00BBGGRR
    let init_ref = COLORREF(
        (initial_rgb.0 as u32) | ((initial_rgb.1 as u32) << 8) | ((initial_rgb.2 as u32) << 16),
    );

    let mut cc = CHOOSECOLORW {
        lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: owner,
        rgbResult: init_ref,
        lpCustColors: cust.as_mut_ptr(),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };

    let ok = unsafe { ChooseColorW(&mut cc).as_bool() };
    if let Ok(mut g) = CUSTOM_COLORS.lock() {
        *g = cust;
    }
    if ok {
        let c = cc.rgbResult.0;
        let r = (c & 0xFF) as u8;
        let g = ((c >> 8) & 0xFF) as u8;
        let b = ((c >> 16) & 0xFF) as u8;
        Some(format!("#{:02x}{:02x}{:02x}", r, g, b))
    } else {
        None
    }
}

/// Native Windows Save/Open dialog for exporting or importing `layout.json` backups.
pub fn pick_json_file_dialog(owner: HWND, save: bool) -> Option<String> {
    unsafe {
        let filters = [COMDLG_FILTERSPEC {
            pszName: w!("DesktopOrganizer rozložení (*.json)"),
            pszSpec: w!("*.json"),
        }];
        if save {
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut opts = dialog.GetOptions().ok()?;
            opts |= FOS_FORCEFILESYSTEM | FOS_OVERWRITEPROMPT;
            let _ = dialog.SetOptions(opts);
            let _ = dialog.SetFileTypes(&filters);
            let _ = dialog.SetDefaultExtension(w!("json"));
            let _ = dialog.SetFileName(w!("DesktopOrganizer-backup.json"));
            dialog.Show(owner).ok()?;
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let result = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as *const c_void));
            result
        } else {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let mut opts = dialog.GetOptions().ok()?;
            opts |= FOS_FORCEFILESYSTEM;
            let _ = dialog.SetOptions(opts);
            let _ = dialog.SetFileTypes(&filters);
            dialog.Show(owner).ok()?;
            let item = dialog.GetResult().ok()?;
            let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let result = pwstr.to_string().ok();
            CoTaskMemFree(Some(pwstr.0 as *const c_void));
            result
        }
    }
}

/// Parses a human-readable hotkey string (e.g. `"Ctrl+Alt+P"`, `"Ctrl+Shift+F9"`)
/// into Win32 `(HOT_KEY_MODIFIERS, virtual_key)`.
pub fn parse_hotkey_spec(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut mods = MOD_NOREPEAT;
    let mut vk: Option<u32> = None;
    for raw in trimmed.split('+') {
        let tok = raw.trim().to_ascii_uppercase();
        match tok.as_str() {
            "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
            "ALT" => mods |= MOD_ALT,
            "SHIFT" => mods |= MOD_SHIFT,
            "WIN" | "SUPER" => mods |= MOD_WIN,
            "SPACE" => vk = Some(0x20),
            "TAB" => vk = Some(0x09),
            "HOME" => vk = Some(0x24),
            "END" => vk = Some(0x23),
            "INS" | "INSERT" => vk = Some(0x2D),
            "DEL" | "DELETE" => vk = Some(0x2E),
            "PGUP" | "PAGEUP" => vk = Some(0x21),
            "PGDN" | "PAGEDOWN" => vk = Some(0x22),
            s if s.starts_with('F') && s.len() >= 2 => {
                if let Ok(n) = s[1..].parse::<u32>() {
                    if (1..=12).contains(&n) {
                        vk = Some(0x6F + n);
                    }
                }
            }
            s if s.len() == 1 => {
                let b = s.as_bytes()[0];
                if b.is_ascii_uppercase() || b.is_ascii_digit() {
                    vk = Some(b as u32);
                }
            }
            _ => {}
        }
    }
    vk.map(|k| (mods, k))
}

/// Formats a Win32 `WM_KEYDOWN` virtual key + current modifier key states into a hotkey spec
/// (e.g. `"Ctrl+Alt+D"`). Returns `None` for bare modifier keys or unsupported keys.
pub fn format_hotkey_from_vk(vk: u32) -> Option<String> {
    // Ignore bare modifier presses
    if matches!(vk, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C) {
        return None;
    }
    let key_name: String = match vk {
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x20 => "Space".to_string(),
        0x24 => "Home".to_string(),
        0x23 => "End".to_string(),
        0x2D => "Insert".to_string(),
        0x2E => "Delete".to_string(),
        0x21 => "PageUp".to_string(),
        0x22 => "PageDown".to_string(),
        _ => return None,
    };

    let (ctrl, alt, shift) = unsafe {
        (
            (GetKeyState(0x11) as u16 & 0x8000) != 0,
            (GetKeyState(0x12) as u16 & 0x8000) != 0,
            (GetKeyState(0x10) as u16 & 0x8000) != 0,
        )
    };
    // Require at least one modifier (or an F-key) so normal typing is never hijacked
    let is_fkey = (0x70..=0x7B).contains(&vk);
    if !ctrl && !alt && !shift && !is_fkey {
        return None;
    }

    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    parts.push(&key_name);
    Some(parts.join("+"))
}

pub fn register_global_hotkey(hwnd: HWND, id: i32, spec: &str) -> bool {
    unsafe {
        let _ = UnregisterHotKey(hwnd, id);
        if let Some((mods, vk)) = parse_hotkey_spec(spec) {
            RegisterHotKey(hwnd, id, mods, vk).is_ok()
        } else {
            false
        }
    }
}

pub fn unregister_global_hotkey(hwnd: HWND, id: i32) {
    unsafe {
        let _ = UnregisterHotKey(hwnd, id);
    }
}
