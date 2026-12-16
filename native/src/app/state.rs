use crate::core::{
    calendar::fetch_google_calendar_events,
    clipboard::{read_clipboard_text, sequence_number},
    files::{
        discover_installed_apps, entries_from_paths, list_directory_entries, list_recent_items,
    },
    media::{spawn_media_worker, MediaCmd},
    models::{
        AppLayout, CalendarEvent, ClipboardEntry, FileEntry, MediaInfo, PanelConfig, PanelKind,
        SystemStats, WeatherData,
    },
    store::{load_or_create_layout, save_layout},
    system_info::{
        get_system_stats, get_system_stats_with_flags, SYS_EXTRA_GPU, SYS_EXTRA_NET,
        SYS_EXTRA_TEMP, SYS_EXTRA_UPTIME,
    },
    weather::fetch_weather_for_city,
};
use crate::ui::text_input::ActiveInput;
use chrono::{Datelike, Local, Utc};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc::{self, Receiver, Sender},
    Arc, Mutex,
};
use std::time::{Duration, Instant};
use uuid::Uuid;
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const WM_APP_BG_EVENT: u32 = WM_APP + 11;

#[derive(Debug)]
pub enum BgEvent {
    WeatherLoaded { city_key: String, data: WeatherData },
    SystemStatsUpdated(SystemStats),
    MediaUpdated(MediaInfo),
    CalendarEventsLoaded(Vec<CalendarEvent>),
    FolderEntriesLoaded { path: String, entries: Vec<FileEntry> },
    ContainerEntriesLoaded { panel_id: String, entries: Vec<FileEntry> },
    RecentItemsLoaded(Vec<FileEntry>),
    InstalledAppsLoaded(Vec<FileEntry>),
    ClipboardChanged(String),
    FolderFsChanged(String),
}

#[derive(Debug, Clone)]
pub struct PomodoroState {
    pub total_secs: u32,
    pub remaining_secs: u32,
    pub running: bool,
    pub label: &'static str,
    pub last_tick: Instant,
}

impl Default for PomodoroState {
    fn default() -> Self {
        Self {
            total_secs: 25 * 60,
            remaining_secs: 25 * 60,
            running: false,
            label: "Soustředění",
            last_tick: Instant::now(),
        }
    }
}

impl PomodoroState {
    pub fn set_preset(&mut self, minutes: u32) {
        self.total_secs = minutes * 60;
        self.remaining_secs = self.total_secs;
        self.running = false;
        self.label = match minutes {
            5 => "Krátká pauza",
            15 => "Dlouhá pauza",
            45 => "Hluboká práce",
            _ => "Soustředění",
        };
    }

    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        let elapsed = self.last_tick.elapsed().as_secs() as u32;
        if elapsed >= 1 {
            self.last_tick = Instant::now();
            if self.remaining_secs > elapsed {
                self.remaining_secs -= elapsed;
            } else {
                self.remaining_secs = 0;
                self.running = false;
            }
            return true;
        }
        false
    }
}

/// Shared hit-test geometry snapshot read by the ultra-lightweight cursor click-through worker.
#[derive(Debug, Clone, Default)]
pub struct HitSnapshot {
    pub panels_visible: bool,
    pub peek_mode: bool,
    pub taskbar_reactive: bool,
    pub interactive_override: bool,
    pub work_x: f64,
    pub work_y: f64,
    pub work_w: f64,
    pub work_h: f64,
    pub scale: f64,
    pub panel_rects: Vec<(f64, f64, f64, f64)>, // logical (x, y, w, h)
}

pub struct RuntimeState {
    pub layout: AppLayout,
    pub dirty_layout: bool,
    pub last_dirty_at: Instant,

    // Runtime widget caches
    pub weather_by_city: HashMap<String, WeatherData>,
    pub system_stats: SystemStats,
    pub media_info: MediaInfo,
    pub calendar_events: Vec<CalendarEvent>,
    pub folder_entries: HashMap<String, Vec<FileEntry>>,
    pub container_entries: HashMap<String, Vec<FileEntry>>,
    pub recent_items: Vec<FileEntry>,
    pub installed_apps: Vec<FileEntry>,

    // Per-widget ephemeral UI state
    pub scroll_y: HashMap<String, f32>,
    pub pomodoro: PomodoroState,
    pub calendar_year: i32,
    pub calendar_month: u32,
    pub calendar_selected_date: String,
    pub schedule_day: usize,
    pub favorites_open_folder: Option<String>,
    pub favorites_picker_open: bool,
    pub sticky_tab: u8, // 0 = Připomínky, 1 = Poznámka
    pub active_input: Option<ActiveInput>,

    // Background worker messaging
    pub bg_tx: Sender<BgEvent>,
    pub bg_rx: Receiver<BgEvent>,
    pub media_tx: Option<Sender<MediaCmd>>,
    pub canvas_hwnd: isize,
    pub paused: Arc<AtomicBool>,
    pub has_sys_panel: Arc<AtomicBool>,
    pub sys_extra_flags: Arc<AtomicU8>,
    pub has_clip_panel: Arc<AtomicBool>,
    pub hit_snapshot: Arc<Mutex<HitSnapshot>>,
    watchers: Vec<RecommendedWatcher>,
}

impl RuntimeState {
    pub fn new() -> Self {
        let layout = load_or_create_layout();
        let (bg_tx, bg_rx) = mpsc::channel();
        let today = Local::now().date_naive();
        let wd = today.weekday().num_days_from_monday() as usize;
        let schedule_day = if wd < 5 { wd } else { 0 };

        Self {
            layout,
            dirty_layout: false,
            last_dirty_at: Instant::now(),
            weather_by_city: HashMap::new(),
            system_stats: get_system_stats(),
            media_info: MediaInfo::default(),
            calendar_events: Vec::new(),
            folder_entries: HashMap::new(),
            container_entries: HashMap::new(),
            recent_items: Vec::new(),
            installed_apps: Vec::new(),
            scroll_y: HashMap::new(),
            pomodoro: PomodoroState::default(),
            calendar_year: today.year(),
            calendar_month: today.month(),
            calendar_selected_date: today.format("%Y-%m-%d").to_string(),
            schedule_day,
            favorites_open_folder: None,
            favorites_picker_open: false,
            sticky_tab: 0,
            active_input: None,
            bg_tx,
            bg_rx,
            media_tx: None,
            canvas_hwnd: 0,
            paused: Arc::new(AtomicBool::new(false)),
            has_sys_panel: Arc::new(AtomicBool::new(false)),
            sys_extra_flags: Arc::new(AtomicU8::new(0)),
            has_clip_panel: Arc::new(AtomicBool::new(false)),
            hit_snapshot: Arc::new(Mutex::new(HitSnapshot::default())),
            watchers: Vec::new(),
        }
    }

    pub fn mark_dirty(&mut self) {
        self.dirty_layout = true;
        self.last_dirty_at = Instant::now();
    }

    pub fn flush_if_due(&mut self, force: bool) {
        if self.dirty_layout && (force || self.last_dirty_at.elapsed() >= Duration::from_millis(600)) {
            let _ = save_layout(&self.layout);
            self.dirty_layout = false;
        }
    }

    pub fn post_bg(tx: &Sender<BgEvent>, hwnd_raw: isize, ev: BgEvent) {
        if tx.send(ev).is_ok() && hwnd_raw != 0 {
            unsafe {
                let _ = PostMessageW(
                    HWND(hwnd_raw as *mut std::ffi::c_void),
                    WM_APP_BG_EVENT,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }

    pub fn sync_active_widget_flags(&mut self) {
        let has_media = self.layout.panels.iter().any(|p| p.kind == PanelKind::MediaControl);
        let has_sys = self
            .layout
            .panels
            .iter()
            .any(|p| matches!(p.kind, PanelKind::SystemMonitor | PanelKind::Battery));
        let has_clip = self
            .layout
            .panels
            .iter()
            .any(|p| p.kind == PanelKind::ClipboardHistory);
        self.has_sys_panel.store(has_sys, Ordering::Relaxed);
        let s = &self.layout.settings;
        let mut flags = 0u8;
        if s.show_temp_in_monitor { flags |= SYS_EXTRA_TEMP; }
        if s.show_gpu_in_monitor { flags |= SYS_EXTRA_GPU; }
        if s.show_network_in_monitor { flags |= SYS_EXTRA_NET; }
        if s.show_uptime_in_monitor { flags |= SYS_EXTRA_UPTIME; }
        self.sys_extra_flags.store(flags, Ordering::Relaxed);
        self.has_clip_panel.store(has_clip, Ordering::Relaxed);

        // Lazily start the event-driven WinRT SMTC MediaWorker only when MediaControl is active!
        if has_media && self.media_tx.is_none() && self.canvas_hwnd != 0 {
            let tx = self.bg_tx.clone();
            let hwnd_raw = self.canvas_hwnd;
            self.media_tx = Some(spawn_media_worker(move |info| {
                Self::post_bg(&tx, hwnd_raw, BgEvent::MediaUpdated(info));
            }));
        }
    }

    pub fn send_media_cmd(&self, cmd: MediaCmd) {
        if let Some(ref tx) = self.media_tx {
            let _ = tx.send(cmd);
        }
    }

    pub fn start_background_workers(&mut self, hwnd: HWND) {
        self.canvas_hwnd = hwnd.0 as isize;
        self.sync_active_widget_flags();

        // 1. Initial load of active panel contents on ONE lean worker thread (avoid thread burst!)
        self.refresh_all_panels_data();
        self.rebuild_folder_watchers();

        // 2. Unified low-overhead polling worker for sysinfo & clipboard (media is pure event-driven!)
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        let paused = Arc::clone(&self.paused);
        let has_sys = Arc::clone(&self.has_sys_panel);
        let sys_extra = Arc::clone(&self.sys_extra_flags);
        let has_clip = Arc::clone(&self.has_clip_panel);
        std::thread::spawn(move || {
            let mut last_clip_seq = sequence_number();
            let mut tick: u64 = 0;
            loop {
                std::thread::sleep(Duration::from_millis(1000));
                tick = tick.wrapping_add(1);

                if has_clip.load(Ordering::Relaxed) {
                    let seq = sequence_number();
                    if seq != last_clip_seq {
                        last_clip_seq = seq;
                        if let Some(txt) = read_clipboard_text() {
                            Self::post_bg(&tx, hwnd_raw, BgEvent::ClipboardChanged(txt));
                        }
                    }
                }

                if paused.load(Ordering::Relaxed) {
                    continue;
                }

                if tick % 2 == 0 && has_sys.load(Ordering::Relaxed) {
                    let stats = get_system_stats_with_flags(sys_extra.load(Ordering::Relaxed));
                    Self::post_bg(&tx, hwnd_raw, BgEvent::SystemStatsUpdated(stats));
                }
            }
        });
    }

    pub fn refresh_all_panels_data(&mut self) {
        self.sync_active_widget_flags();
        let panels = self.layout.panels.clone();
        let launched = self.layout.recent_launched.clone();
        let ics_url = self.layout.settings.google_calendar_ics_url.clone();
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;

        // Run all initial hydration sequentially on 1 lightweight thread -> zero thread explosion!
        std::thread::spawn(move || {
            let mut want_recent = false;
            let mut want_calendar = false;
            for p in &panels {
                match p.kind {
                    PanelKind::FolderPortal => {
                        if let Some(ref folder) = p.folder_path {
                            let entries = list_directory_entries(Path::new(folder));
                            Self::post_bg(
                                &tx,
                                hwnd_raw,
                                BgEvent::FolderEntriesLoaded {
                                    path: folder.clone(),
                                    entries,
                                },
                            );
                        }
                    }
                    PanelKind::IconContainer => {
                        let entries = entries_from_paths(&p.items);
                        Self::post_bg(
                            &tx,
                            hwnd_raw,
                            BgEvent::ContainerEntriesLoaded {
                                panel_id: p.id.clone(),
                                entries,
                            },
                        );
                    }
                    PanelKind::RecentItems => want_recent = true,
                    PanelKind::CalendarTasks => want_calendar = true,
                    PanelKind::ClockWeather => {
                        let city = p.city.clone().unwrap_or_else(|| "Praha".to_string());
                        let key = city.trim().to_lowercase();
                        if let Ok(data) = fetch_weather_for_city(&city) {
                            Self::post_bg(&tx, hwnd_raw, BgEvent::WeatherLoaded { city_key: key, data });
                        }
                    }
                    _ => {}
                }
            }
            if want_recent {
                let items = list_recent_items(&launched, 12);
                Self::post_bg(&tx, hwnd_raw, BgEvent::RecentItemsLoaded(items));
            }
            if want_calendar && !ics_url.trim().is_empty() {
                if let Ok(events) = fetch_google_calendar_events(&ics_url) {
                    Self::post_bg(&tx, hwnd_raw, BgEvent::CalendarEventsLoaded(events));
                }
            }
        });
    }

    pub fn spawn_weather_fetch(&self, city: String) {
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            let key = city.trim().to_lowercase();
            if let Ok(data) = fetch_weather_for_city(&city) {
                Self::post_bg(&tx, hwnd_raw, BgEvent::WeatherLoaded { city_key: key, data });
            }
        });
    }

    pub fn spawn_calendar_fetch(&self) {
        let urls = self.layout.settings.google_calendar_ics_url.clone();
        if urls.trim().is_empty() {
            return;
        }
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            if let Ok(events) = fetch_google_calendar_events(&urls) {
                Self::post_bg(&tx, hwnd_raw, BgEvent::CalendarEventsLoaded(events));
            }
        });
    }

    pub fn spawn_folder_scan(&self, folder_path: String) {
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            let entries = list_directory_entries(Path::new(&folder_path));
            Self::post_bg(
                &tx,
                hwnd_raw,
                BgEvent::FolderEntriesLoaded {
                    path: folder_path,
                    entries,
                },
            );
        });
    }

    pub fn spawn_container_scan(&self, panel_id: String, items: Vec<String>) {
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            let entries = entries_from_paths(&items);
            Self::post_bg(
                &tx,
                hwnd_raw,
                BgEvent::ContainerEntriesLoaded { panel_id, entries },
            );
        });
    }

    pub fn spawn_recent_scan(&self) {
        let launched = self.layout.recent_launched.clone();
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            let items = list_recent_items(&launched, 12);
            Self::post_bg(&tx, hwnd_raw, BgEvent::RecentItemsLoaded(items));
        });
    }

    pub fn spawn_installed_apps_scan(&self) {
        let tx = self.bg_tx.clone();
        let hwnd_raw = self.canvas_hwnd;
        std::thread::spawn(move || {
            let apps = discover_installed_apps();
            Self::post_bg(&tx, hwnd_raw, BgEvent::InstalledAppsLoaded(apps));
        });
    }

    pub fn rebuild_folder_watchers(&mut self) {
        self.watchers.clear();
        let mut seen = HashSet::new();
        for p in &self.layout.panels {
            if p.kind == PanelKind::FolderPortal {
                if let Some(ref fp) = p.folder_path {
                    if seen.insert(fp.clone()) && Path::new(fp).exists() {
                        let tx = self.bg_tx.clone();
                        let hwnd_raw = self.canvas_hwnd;
                        let watched_path = fp.clone();
                        let mut watcher = notify::recommended_watcher(
                            move |res: Result<Event, notify::Error>| {
                                if res.is_ok() {
                                    Self::post_bg(
                                        &tx,
                                        hwnd_raw,
                                        BgEvent::FolderFsChanged(watched_path.clone()),
                                    );
                                }
                            },
                        );
                        if let Ok(ref mut w) = watcher {
                            if w.watch(Path::new(fp), RecursiveMode::NonRecursive).is_ok() {
                                self.watchers.push(watcher.unwrap());
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn record_recent_launch(&mut self, path: &str) {
        self.layout.recent_launched.retain(|p| p != path);
        self.layout.recent_launched.push(path.to_string());
        if self.layout.recent_launched.len() > 25 {
            let drain = self.layout.recent_launched.len() - 25;
            self.layout.recent_launched.drain(0..drain);
        }
        self.mark_dirty();
        self.spawn_recent_scan();
    }

    pub fn push_clipboard_text(&mut self, text: String) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }
        if self
            .layout
            .clipboard_history
            .first()
            .map(|c| c.text == text)
            .unwrap_or(false)
        {
            return false;
        }
        self.layout
            .clipboard_history
            .retain(|c| c.pinned || c.text != text);
        self.layout.clipboard_history.insert(
            0,
            ClipboardEntry {
                id: Uuid::new_v4().to_string(),
                text,
                pinned: false,
                timestamp: Utc::now().timestamp(),
            },
        );
        // Keep up to 25 unpinned + all pinned
        let mut unpinned_count = 0usize;
        self.layout.clipboard_history.retain(|c| {
            if c.pinned {
                true
            } else {
                unpinned_count += 1;
                unpinned_count <= 25
            }
        });
        self.mark_dirty();
        true
    }

    pub fn panel_by_id(&self, id: &str) -> Option<&PanelConfig> {
        self.layout.panels.iter().find(|p| p.id == id)
    }

    pub fn panel_by_id_mut(&mut self, id: &str) -> Option<&mut PanelConfig> {
        self.layout.panels.iter_mut().find(|p| p.id == id)
    }

    pub fn sync_hit_snapshot(
        &self,
        work_x: f64,
        work_y: f64,
        work_w: f64,
        work_h: f64,
        scale: f64,
        peek_mode: bool,
        interactive_override: bool,
    ) {
        if let Ok(mut snap) = self.hit_snapshot.lock() {
            snap.panels_visible = self.layout.panels_visible;
            snap.peek_mode = peek_mode;
            snap.taskbar_reactive = self.layout.settings.taskbar_reactive_enabled;
            snap.interactive_override = interactive_override;
            snap.work_x = work_x;
            snap.work_y = work_y;
            snap.work_w = work_w;
            snap.work_h = work_h;
            snap.scale = scale;
            snap.panel_rects = self
                .layout
                .panels
                .iter()
                .map(|p| {
                    let h = if p.collapsed { 38.0 } else { p.height };
                    (p.x, p.y, p.width, h)
                })
                .collect();
        }
    }
}
