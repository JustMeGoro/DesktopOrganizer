use crate::models::MediaInfo;
use crate::win32_desktop;

#[cfg(windows)]
use windows::{
    core::PWSTR,
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    },
    Win32::{
        Foundation::{BOOL, CloseHandle, HWND, LPARAM},
        System::{
            Com::{CoInitializeEx, COINIT_MULTITHREADED},
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow,
            ShowWindow, SW_RESTORE,
        },
    },
};

fn friendly_source_label(source_app: &str) -> String {
    let lower = source_app.to_lowercase();
    if lower.contains("spotify") {
        "Spotify".to_string()
    } else if lower.contains("chrome") {
        "Chrome".to_string()
    } else if lower.contains("msedge") || lower.contains("edge") {
        "Edge".to_string()
    } else if lower.contains("firefox") {
        "Firefox".to_string()
    } else if lower.contains("brave") {
        "Brave".to_string()
    } else if lower.contains("opera") {
        "Opera".to_string()
    } else if lower.contains("vlc") {
        "VLC".to_string()
    } else if lower.contains("itunes") || lower.contains("applemusic") {
        "Apple Music".to_string()
    } else if lower.contains("tidal") {
        "Tidal".to_string()
    } else if source_app.is_empty() {
        "Přehrávač".to_string()
    } else {
        source_app
            .split(['!', '\\', '.'])
            .next()
            .unwrap_or("Přehrávač")
            .to_string()
    }
}

#[cfg(windows)]
pub fn get_current_media() -> MediaInfo {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    let empty = MediaInfo {
        available: false,
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        is_playing: false,
        source_app: String::new(),
        source_label: String::new(),
    };

    let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
        return empty;
    };
    let Ok(manager) = op.get() else {
        return empty;
    };
    let Ok(session) = manager.GetCurrentSession() else {
        return empty;
    };

    let source_app = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_default();

    let is_playing = session
        .GetPlaybackInfo()
        .ok()
        .and_then(|info| info.PlaybackStatus().ok())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (title, artist, album) = session
        .TryGetMediaPropertiesAsync()
        .ok()
        .and_then(|props_op| props_op.get().ok())
        .map(|props| {
            (
                props.Title().map(|s| s.to_string()).unwrap_or_default(),
                props.Artist().map(|s| s.to_string()).unwrap_or_default(),
                props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default(),
            )
        })
        .unwrap_or_default();

    if title.is_empty() && artist.is_empty() {
        return empty;
    }

    MediaInfo {
        available: true,
        title,
        artist,
        album,
        is_playing,
        source_label: friendly_source_label(&source_app),
        source_app,
    }
}

#[cfg(not(windows))]
pub fn get_current_media() -> MediaInfo {
    MediaInfo {
        available: false,
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        is_playing: false,
        source_app: String::new(),
        source_label: String::new(),
    }
}

#[cfg(windows)]
pub fn control_media(action: &str) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;

    let session = manager
        .GetCurrentSession()
        .map_err(|_| "Žádné aktivní přehrávání".to_string())?;

    match action {
        "play_pause" => {
            let _ = session.TryTogglePlayPauseAsync().and_then(|op| op.get());
        }
        "next" => {
            let _ = session.TrySkipNextAsync().and_then(|op| op.get());
        }
        "previous" => {
            let _ = session.TrySkipPreviousAsync().and_then(|op| op.get());
        }
        _ => {}
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn control_media(_action: &str) -> Result<(), String> {
    Ok(())
}

/// Focuses the running app window that is playing media (Spotify, Chrome, Edge, Firefox, etc.)
/// or opens its URI as fallback.
#[cfg(windows)]
pub fn open_media_source(source_app: &str) -> Result<(), String> {
    let lower = source_app.to_lowercase();

    // Try to focus the actual running window of the media source first (jumps straight to YouTube tab / Spotify!)
    let target_exe = if lower.contains("spotify") {
        Some("spotify.exe")
    } else if lower.contains("chrome") {
        Some("chrome.exe")
    } else if lower.contains("msedge") || lower.contains("edge") {
        Some("msedge.exe")
    } else if lower.contains("firefox") {
        Some("firefox.exe")
    } else if lower.contains("brave") {
        Some("brave.exe")
    } else if lower.contains("opera") {
        Some("opera.exe")
    } else if lower.contains("vlc") {
        Some("vlc.exe")
    } else if lower.ends_with(".exe") {
        Some(source_app)
    } else {
        None
    };

    if let Some(exe) = target_exe {
        if focus_window_by_process_name(exe) {
            return Ok(());
        }
    }

    // Fallback URI launch
    if lower.contains("spotify") {
        win32_desktop::open_path_with_shell("spotify:")
    } else {
        win32_desktop::open_path_with_shell("https://www.youtube.com")
    }
}

#[cfg(not(windows))]
pub fn open_media_source(_source_app: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
fn focus_window_by_process_name(target_exe: &str) -> bool {
    struct SearchCtx {
        target: String,
        found: HWND,
    }

    let mut ctx = SearchCtx {
        target: target_exe.to_lowercase(),
        found: HWND::default(),
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let ctx = &mut *(lparam.0 as *mut SearchCtx);
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        if let Ok(proc_handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                proc_handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(proc_handle);
            if ok && size > 0 {
                let path_str = String::from_utf16_lossy(&buf[..size as usize]).to_lowercase();
                if path_str.ends_with(&ctx.target) {
                    ctx.found = hwnd;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut ctx as *mut SearchCtx as isize));
        if !ctx.found.0.is_null() {
            let _ = ShowWindow(ctx.found, SW_RESTORE);
            let _ = SetForegroundWindow(ctx.found);
            return true;
        }
    }
    false
}
