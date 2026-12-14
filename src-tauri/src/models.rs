use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum PanelKind {
    IconContainer,
    FolderPortal,
    ClockWeather,
    CalendarTasks,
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
    /// For IconContainer: pinned file/folder paths displayed inside
    #[serde(default)]
    pub items: Vec<String>,
    /// For FolderPortal: path to the live-watched directory (e.g. Downloads)
    #[serde(default)]
    pub folder_path: Option<String>,
    /// For FolderPortal: "list" or "grid"
    #[serde(default = "default_view_mode")]
    pub view_mode: String,
    /// For ClockWeather: city name
    #[serde(default)]
    pub city: Option<String>,
}

fn default_opacity() -> f64 {
    0.58
}

fn default_view_mode() -> String {
    "list".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskItem {
    pub id: String,
    pub title: String,
    pub date: String, // YYYY-MM-DD
    pub time_range: String,
    pub completed: bool,
    pub accent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppLayout {
    pub panels: Vec<PanelConfig>,
    #[serde(default)]
    pub tasks: Vec<TaskItem>,
    #[serde(default)]
    pub hide_native_icons: bool,
    #[serde(default = "default_true")]
    pub panels_visible: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub name: String,
    pub display_name: String,
    pub path: String,
    pub is_dir: bool,
    pub extension: String,
    pub file_type: String,
    pub size: u64,
    pub modified_ts: i64,
    pub icon_data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherData {
    pub city: String,
    pub temperature_c: f64,
    pub weather_code: i32,
    pub description: String,
    pub is_day: bool,
}
