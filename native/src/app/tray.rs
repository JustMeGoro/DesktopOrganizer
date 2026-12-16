use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, POINT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
                NOTIFYICONDATAW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, LoadIconW,
                SetForegroundWindow, SetWindowPos, TrackPopupMenu, HWND_BOTTOM, IDI_APPLICATION,
                MF_SEPARATOR, MF_STRING, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, TPM_BOTTOMALIGN,
                TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP,
            },
        },
    },
};

pub const WM_TRAY_ICON: u32 = WM_APP + 10;

pub const CMD_TRAY_SETTINGS: u32 = 1001;
pub const CMD_TRAY_TOGGLE_VISIBLE: u32 = 1002;
pub const CMD_TRAY_PEEK: u32 = 1003;
pub const CMD_TRAY_AUTO_PACK: u32 = 1004;
pub const CMD_TRAY_QUIT: u32 = 1005;

pub struct TrayIcon {
    hwnd: HWND,
    id: u32,
}

impl TrayIcon {
    pub fn add(hwnd: HWND) -> Self {
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let hicon = LoadIconW(hinst, PCWSTR(1 as *const u16))
                .or_else(|_| LoadIconW(None, IDI_APPLICATION))
                .unwrap_or_default();
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY_ICON,
                hIcon: hicon,
                ..Default::default()
            };
            let tip: Vec<u16> = concat!("DesktopOrganizer v", env!("CARGO_PKG_VERSION"), " (Native)")
                .encode_utf16()
                .collect();
            let len = tip.len().min(nid.szTip.len() - 1);
            nid.szTip[..len].copy_from_slice(&tip[..len]);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }
        Self { hwnd, id: 1 }
    }

    pub fn show_context_menu(hwnd: HWND, panels_visible: bool, peek_mode: bool) {
        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return;
            };
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_TRAY_SETTINGS as usize, w!("Nastavení…"));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let toggle_txt = if panels_visible {
                w!("Skrýt panely na ploše")
            } else {
                w!("Zobrazit panely na ploše")
            };
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_TRAY_TOGGLE_VISIBLE as usize, toggle_txt);
            let peek_txt = if peek_mode {
                w!("Vrátit panely z náhledu plochy")
            } else {
                w!("Náhled plochy (Desktop Peek)")
            };
            let _ = AppendMenuW(hmenu, MF_STRING, CMD_TRAY_PEEK as usize, peek_txt);
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                CMD_TRAY_AUTO_PACK as usize,
                w!("Srovnat panely do mřížky"),
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                hmenu,
                MF_STRING,
                CMD_TRAY_QUIT as usize,
                w!("Ukončit DesktopOrganizer"),
            );

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let _ = TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);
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
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        unsafe {
            let nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: self.id,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
    }
}
