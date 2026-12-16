use crate::core::win32_desktop;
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
            unsafe {
                let _ = LockWorkStation();
            }
            Ok(())
        }
        other if other.starts_with("custom:") => {
            let target = other.trim_start_matches("custom:").trim();
            if target.is_empty() {
                Err("Prázdný cíl vlastní akce".to_string())
            } else {
                win32_desktop::open_path_with_shell(target)
            }
        }
        _ => Err(format!("Neznámá akce: {}", action)),
    }
}
