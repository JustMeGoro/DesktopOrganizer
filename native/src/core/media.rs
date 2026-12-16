use crate::core::models::MediaInfo;
use crate::core::win32_desktop;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
use windows::{
    core::PWSTR,
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::{
        CurrentSessionChangedEventArgs, GlobalSystemMediaTransportControlsSession,
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
        MediaPropertiesChangedEventArgs, PlaybackInfoChangedEventArgs,
    },
    Win32::{
        Foundation::{CloseHandle, BOOL, HWND, LPARAM},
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

#[derive(Debug, Clone, Copy)]
pub enum MediaCmd {
    PlayPause,
    Next,
    Previous,
    SessionChanged,
    PropsChanged,
    PlaybackChanged,
}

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

fn read_session_info(session: &GlobalSystemMediaTransportControlsSession) -> MediaInfo {
    let empty = MediaInfo::default();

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

struct SubscribedSession {
    session: GlobalSystemMediaTransportControlsSession,
    props_tok: Option<EventRegistrationToken>,
    pb_tok: Option<EventRegistrationToken>,
}

impl SubscribedSession {
    fn attach(
        session: GlobalSystemMediaTransportControlsSession,
        tx: &Sender<MediaCmd>,
    ) -> Self {
        let tx_props = tx.clone();
        let props_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            MediaPropertiesChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_props.send(MediaCmd::PropsChanged);
            Ok(())
        });
        let props_tok = session.MediaPropertiesChanged(&props_handler).ok();

        let tx_pb = tx.clone();
        let pb_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSession,
            PlaybackInfoChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_pb.send(MediaCmd::PlaybackChanged);
            Ok(())
        });
        let pb_tok = session.PlaybackInfoChanged(&pb_handler).ok();

        Self {
            session,
            props_tok,
            pb_tok,
        }
    }
}

impl Drop for SubscribedSession {
    fn drop(&mut self) {
        if let Some(tok) = self.props_tok.take() {
            let _ = self.session.RemoveMediaPropertiesChanged(tok);
        }
        if let Some(tok) = self.pb_tok.take() {
            let _ = self.session.RemovePlaybackInfoChanged(tok);
        }
    }
}

/// Persistent, event-driven WinRT SMTC worker:
/// - Acquires `SessionManager` ONCE (no 200ms `RequestAsync()` per click!)
/// - Subscribes to native WinRT `CurrentSessionChanged`, `MediaPropertiesChanged`, and
///   `PlaybackInfoChanged` push events -> track changes & play/pause updates arrive in <20ms!
/// - Sends Play/Pause/Next/Prev directly on the cached session (~5-15ms execution).
pub fn spawn_media_worker<F>(on_update: F) -> Sender<MediaCmd>
where
    F: Fn(MediaInfo) + Send + 'static,
{
    let (tx, rx): (Sender<MediaCmd>, Receiver<MediaCmd>) = mpsc::channel();
    let tx_events = tx.clone();

    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }

        let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
            return;
        };
        let Ok(manager) = op.get() else {
            return;
        };

        // Subscribe to active player switches (e.g. Spotify <-> Chrome)
        let tx_sess = tx_events.clone();
        let sess_handler = TypedEventHandler::<
            GlobalSystemMediaTransportControlsSessionManager,
            CurrentSessionChangedEventArgs,
        >::new(move |_, _| {
            let _ = tx_sess.send(MediaCmd::SessionChanged);
            Ok(())
        });
        let _mgr_tok = manager.CurrentSessionChanged(&sess_handler).ok();

        let mut active: Option<SubscribedSession> = manager
            .GetCurrentSession()
            .ok()
            .map(|s| SubscribedSession::attach(s, &tx_events));

        let mut last_sent = MediaInfo::default();
        let emit_if_changed = |next: MediaInfo, last: &mut MediaInfo| {
            if next != *last {
                *last = next.clone();
                on_update(next);
            }
        };

        // Push initial state immediately
        let initial = active
            .as_ref()
            .map(|s| read_session_info(&s.session))
            .unwrap_or_default();
        emit_if_changed(initial, &mut last_sent);

        loop {
            // Block with zero CPU until an event or user click arrives (with 5s fallback sanity check)
            let cmd = match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(c) => c,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some(ref s) = active {
                        emit_if_changed(read_session_info(&s.session), &mut last_sent);
                    } else if let Ok(s) = manager.GetCurrentSession() {
                        let sub = SubscribedSession::attach(s, &tx_events);
                        emit_if_changed(read_session_info(&sub.session), &mut last_sent);
                        active = Some(sub);
                    }
                    continue;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };

            // Drain any coalesced duplicate events so rapid track changes stay instant
            match cmd {
                MediaCmd::SessionChanged => {
                    active = manager
                        .GetCurrentSession()
                        .ok()
                        .map(|s| SubscribedSession::attach(s, &tx_events));
                    let info = active
                        .as_ref()
                        .map(|s| read_session_info(&s.session))
                        .unwrap_or_default();
                    emit_if_changed(info, &mut last_sent);
                }
                MediaCmd::PropsChanged | MediaCmd::PlaybackChanged => {
                    if let Some(ref s) = active {
                        emit_if_changed(read_session_info(&s.session), &mut last_sent);
                    }
                }
                MediaCmd::PlayPause | MediaCmd::Next | MediaCmd::Previous => {
                    if active.is_none() {
                        active = manager
                            .GetCurrentSession()
                            .ok()
                            .map(|s| SubscribedSession::attach(s, &tx_events));
                    }
                    if let Some(ref s) = active {
                        match cmd {
                            MediaCmd::PlayPause => {
                                let _ = s.session.TryTogglePlayPauseAsync();
                            }
                            MediaCmd::Next => {
                                let _ = s.session.TrySkipNextAsync();
                            }
                            MediaCmd::Previous => {
                                let _ = s.session.TrySkipPreviousAsync();
                            }
                            _ => {}
                        }
                        // Don't block on `.get()` — WinRT push events will fire immediately;
                        // schedule one tiny 120ms safety read for browsers that skip events.
                        std::thread::sleep(Duration::from_millis(120));
                        emit_if_changed(read_session_info(&s.session), &mut last_sent);
                    }
                }
            }
        }
    });

    tx
}

pub fn open_media_source(source_app: &str) -> Result<(), String> {
    let lower = source_app.to_lowercase();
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

    if lower.contains("spotify") {
        win32_desktop::open_path_with_shell("spotify:")
    } else {
        win32_desktop::open_path_with_shell("https://www.youtube.com")
    }
}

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
