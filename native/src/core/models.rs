use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub enum PanelKind {
    IconContainer,
    FolderPortal,
    ClockWeather,
    CalendarTasks,
    SystemMonitor,
    Battery,
    RecentItems,
    MediaControl,
    QuickDock,
    StickyNotes,
    ClipboardHistory,
    PomodoroTimer,
    SchoolSchedule,
    FavoritesDock,
}

impl PanelKind {
    pub fn display_label(&self) -> &'static str {
        match self {
            PanelKind::IconContainer => "Kontejner ikon",
            PanelKind::FolderPortal => "Živá složka",
            PanelKind::ClockWeather => "Hodiny a počasí",
            PanelKind::CalendarTasks => "Kalendář a úkoly",
            PanelKind::SystemMonitor => "Stav počítače",
            PanelKind::Battery => "Baterie",
            PanelKind::RecentItems => "Poslední soubory",
            PanelKind::MediaControl => "Právě hraje",
            PanelKind::QuickDock => "Rychlé akce",
            PanelKind::StickyNotes => "Připomínky a poznámky",
            PanelKind::ClipboardHistory => "Historie schránky",
            PanelKind::PomodoroTimer => "Časovač soustředění",
            PanelKind::SchoolSchedule => "Školní rozvrh",
            PanelKind::FavoritesDock => "Oblíbené aplikace",
        }
    }

    pub fn all_widget_kinds() -> &'static [PanelKind] {
        &[
            PanelKind::ClockWeather,
            PanelKind::CalendarTasks,
            PanelKind::SystemMonitor,
            PanelKind::Battery,
            PanelKind::RecentItems,
            PanelKind::MediaControl,
            PanelKind::QuickDock,
            PanelKind::StickyNotes,
            PanelKind::ClipboardHistory,
            PanelKind::PomodoroTimer,
            PanelKind::SchoolSchedule,
            PanelKind::FavoritesDock,
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelConfig {
    pub id: String,
    pub kind: PanelKind,
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub collapsed: bool,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub items: Vec<String>,
    #[serde(default)]
    pub folder_path: Option<String>,
    #[serde(default = "default_view_mode")]
    pub view_mode: String,
    #[serde(default)]
    pub city: Option<String>,
    /// Target monitor device ID (e.g. `\\.\DISPLAY2`). `None` = primary monitor.
    #[serde(default)]
    pub monitor_id: Option<String>,
}

fn default_opacity() -> f64 {
    0.60
}

fn default_view_mode() -> String {
    "list".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub date: String,
    pub time_range: String,
    pub completed: bool,
    pub accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderItem {
    pub id: String,
    pub text: String,
    pub completed: bool,
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntry {
    pub id: String,
    pub text: String,
    pub pinned: bool,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppFolder {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FavoritesDockData {
    #[serde(default)]
    pub pinned_apps: Vec<String>,
    #[serde(default)]
    pub folders: Vec<AppFolder>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutProfile {
    pub id: String,
    pub name: String,
    pub panels: Vec<PanelConfig>,
    #[serde(default)]
    pub grid_columns: Option<u32>,
    #[serde(default)]
    pub grid_rows: Option<u32>,
    #[serde(default)]
    pub grid_gap: Option<u32>,
    #[serde(default)]
    pub grid_margin: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_custom_fill_mode")]
    pub custom_fill_mode: String,
    #[serde(default = "default_custom_color_1")]
    pub custom_color_1: String,
    #[serde(default = "default_custom_color_2")]
    pub custom_color_2: String,
    #[serde(default = "default_custom_gradient_angle")]
    pub custom_gradient_angle: u32,
    #[serde(default = "default_custom_text_mode")]
    pub custom_text_mode: String,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default = "default_corner_radius")]
    pub corner_radius: u32,
    #[serde(default = "default_icon_size")]
    pub icon_size: u32,
    #[serde(default = "default_accent_color")]
    pub accent_color: String,
    #[serde(default = "default_true")]
    pub show_accent_dot: bool,
    #[serde(default)]
    pub blur_enabled: bool,
    #[serde(default = "default_border_style")]
    pub border_style: String,
    #[serde(default = "default_font_scale")]
    pub font_scale: String,
    #[serde(default = "default_grid_density")]
    pub grid_density: String,
    #[serde(default = "default_header_style")]
    pub header_style: String,
    #[serde(default = "default_true")]
    pub show_battery_in_monitor: bool,
    #[serde(default = "default_true")]
    pub show_disks_in_monitor: bool,
    #[serde(default)]
    pub show_temp_in_monitor: bool,
    #[serde(default)]
    pub show_gpu_in_monitor: bool,
    #[serde(default)]
    pub show_network_in_monitor: bool,
    #[serde(default)]
    pub show_uptime_in_monitor: bool,
    #[serde(default)]
    pub lock_layout: bool,
    #[serde(default = "default_true")]
    pub grid_snap_enabled: bool,
    #[serde(default = "default_grid_columns")]
    pub grid_columns: u32,
    #[serde(default = "default_grid_rows")]
    pub grid_rows: u32,
    #[serde(default = "default_grid_gap")]
    pub grid_gap: u32,
    #[serde(default = "default_grid_margin")]
    pub grid_margin: u32,
    #[serde(default)]
    pub show_grid_overlay: bool,
    #[serde(default = "default_taskbar_padding")]
    pub taskbar_padding: u32,
    #[serde(default = "default_true")]
    pub taskbar_reactive_enabled: bool,
    #[serde(default = "default_taskbar_anim_in_ms")]
    pub taskbar_anim_in_ms: u32,
    #[serde(default = "default_taskbar_anim_out_ms")]
    pub taskbar_anim_out_ms: u32,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub google_calendar_ics_url: String,
    #[serde(default = "default_schedule_mode")]
    pub schedule_display_mode: String,
    #[serde(default)]
    pub schedule_image_path: String,
    #[serde(default = "default_peek_hotkey")]
    pub peek_hotkey: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: default_theme(),
            custom_fill_mode: default_custom_fill_mode(),
            custom_color_1: default_custom_color_1(),
            custom_color_2: default_custom_color_2(),
            custom_gradient_angle: default_custom_gradient_angle(),
            custom_text_mode: default_custom_text_mode(),
            opacity: default_opacity(),
            corner_radius: default_corner_radius(),
            icon_size: default_icon_size(),
            accent_color: default_accent_color(),
            show_accent_dot: true,
            blur_enabled: false,
            border_style: default_border_style(),
            font_scale: default_font_scale(),
            grid_density: default_grid_density(),
            header_style: default_header_style(),
            show_battery_in_monitor: true,
            show_disks_in_monitor: true,
            show_temp_in_monitor: false,
            show_gpu_in_monitor: false,
            show_network_in_monitor: false,
            show_uptime_in_monitor: false,
            lock_layout: false,
            grid_snap_enabled: true,
            grid_columns: default_grid_columns(),
            grid_rows: default_grid_rows(),
            grid_gap: default_grid_gap(),
            grid_margin: default_grid_margin(),
            show_grid_overlay: false,
            taskbar_padding: default_taskbar_padding(),
            taskbar_reactive_enabled: true,
            taskbar_anim_in_ms: default_taskbar_anim_in_ms(),
            taskbar_anim_out_ms: default_taskbar_anim_out_ms(),
            start_with_windows: false,
            google_calendar_ics_url: String::new(),
            schedule_display_mode: default_schedule_mode(),
            schedule_image_path: String::new(),
            peek_hotkey: default_peek_hotkey(),
        }
    }
}

fn default_theme() -> String { "gray".to_string() }
fn default_custom_fill_mode() -> String { "gradient".to_string() }
fn default_custom_color_1() -> String { "#3b82f6".to_string() }
fn default_custom_color_2() -> String { "#8b5cf6".to_string() }
fn default_custom_gradient_angle() -> u32 { 145 }
fn default_custom_text_mode() -> String { "auto".to_string() }
fn default_corner_radius() -> u32 { 12 }
fn default_icon_size() -> u32 { 36 }
fn default_accent_color() -> String { "#a1a1aa".to_string() }
fn default_border_style() -> String { "normal".to_string() }
fn default_font_scale() -> String { "normal".to_string() }
fn default_grid_density() -> String { "normal".to_string() }
fn default_header_style() -> String { "classic".to_string() }
fn default_taskbar_padding() -> u32 { 0 }
fn default_taskbar_anim_in_ms() -> u32 { 220 }
fn default_taskbar_anim_out_ms() -> u32 { 300 }
fn default_grid_columns() -> u32 { 6 }
fn default_grid_rows() -> u32 { 4 }
fn default_grid_gap() -> u32 { 14 }
fn default_grid_margin() -> u32 { 16 }
fn default_schedule_mode() -> String { "interactive".to_string() }
fn default_peek_hotkey() -> String { "Ctrl+Alt+P".to_string() }
fn default_true() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickActionItem {
    pub id: String,
    pub label: String,
    pub action: String,
    pub icon: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

pub fn default_quick_actions() -> Vec<QuickActionItem> {
    vec![
        QuickActionItem {
            id: "qa-explorer".into(),
            label: "Průzkumník".into(),
            action: "explorer".into(),
            icon: "folder".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-terminal".into(),
            label: "Terminál".into(),
            action: "terminal".into(),
            icon: "terminal".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-peek".into(),
            label: "Plocha".into(),
            action: "desktop_peek".into(),
            icon: "monitor".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-recycle".into(),
            label: "Koš".into(),
            action: "recycle_bin".into(),
            icon: "trash".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-empty".into(),
            label: "Vysypat".into(),
            action: "empty_recycle".into(),
            icon: "trash2".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-winset".into(),
            label: "Win Nast.".into(),
            action: "settings_win".into(),
            icon: "sliders".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-lock".into(),
            label: "Zamknout".into(),
            action: "lock_pc".into(),
            icon: "lock".into(),
            enabled: true,
        },
        QuickActionItem {
            id: "qa-settings".into(),
            label: "Nastavení".into(),
            action: "app_settings".into(),
            icon: "settings".into(),
            enabled: true,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLayout {
    pub panels: Vec<PanelConfig>,
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub reminders: Vec<ReminderItem>,
    #[serde(default)]
    pub note_text: String,
    #[serde(default)]
    pub recent_launched: Vec<String>,
    #[serde(default)]
    pub clipboard_history: Vec<ClipboardEntry>,
    #[serde(default)]
    pub favorites_dock: FavoritesDockData,
    #[serde(default = "default_quick_actions")]
    pub quick_actions: Vec<QuickActionItem>,
    #[serde(default)]
    pub profiles: Vec<LayoutProfile>,
    #[serde(default)]
    pub active_profile_id: Option<String>,
    #[serde(default)]
    pub hide_native_icons: bool,
    #[serde(default = "default_true")]
    pub panels_visible: bool,
    #[serde(default)]
    pub settings: AppearanceSettings,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: String,
    pub display_name: String,
    pub path: String,
    pub is_dir: bool,
    pub extension: String,
    pub file_type: String,
    pub size: u64,
    pub modified_ts: i64,
}

#[derive(Debug, Clone)]
pub struct WeatherData {
    pub city: String,
    pub temperature_c: f64,
    pub weather_code: i32,
    pub description: String,
    pub is_day: bool,
}

#[derive(Debug, Clone)]
pub struct CalendarEvent {
    pub id: String,
    pub title: String,
    pub date: String,
    pub time_range: String,
    pub all_day: bool,
    pub location: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct DiskStat {
    pub name: String,
    pub mount: String,
    pub used_gb: f64,
    pub total_gb: f64,
    pub percent: f64,
}

#[derive(Debug, Clone, Default)]
pub struct BatteryStat {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
    pub remaining_minutes: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct SystemStats {
    pub cpu_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub ram_percent: f64,
    pub disks: Vec<DiskStat>,
    pub battery: BatteryStat,
    pub temp_celsius: Option<f32>,
    pub gpu_percent: Option<f32>,
    pub net_down_kbps: f64,
    pub net_up_kbps: f64,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaInfo {
    pub available: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub is_playing: bool,
    pub source_app: String,
    pub source_label: String,
}
