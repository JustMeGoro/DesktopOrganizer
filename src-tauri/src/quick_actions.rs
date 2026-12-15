use crate::win32_desktop;

#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::HWND,
        System::Shutdown::LockWorkStation,
        UI::Shell::{
            SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND,
        },
    },
};

pub fn run_quick_action(action: &str) -> Result<(), String> {
    match action {
        "explorer" => win32_desktop::open_path_with_shell("explorer.exe"),
        "terminal" => {
            if win32_desktop::open_path_with_shell("wt.exe").is_err() {
                win32_desktop::open_path_with_shell("powershell.exe")
            } else {
                Ok(())
            }
        }
        "screenshot" => win32_desktop::open_path_with_shell("ms-screenclip:"),
        "settings_win" => win32_desktop::open_path_with_shell("ms-settings:"),
        "recycle_bin" => win32_desktop::open_path_with_shell("shell:RecycleBinFolder"),
        "empty_recycle" => {
            #[cfg(windows)]
            unsafe {
                let _ = SHEmptyRecycleBinW(
                    HWND::default(),
                    PCWSTR::null(),
                    SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
                );
            }
            Ok(())
        }
        "lock_pc" => {
            #[cfg(windows)]
            unsafe {
                let _ = LockWorkStation();
            }
            Ok(())
        }
        _ => Err(format!("Neznámá akce: {}", action)),
    }
}
