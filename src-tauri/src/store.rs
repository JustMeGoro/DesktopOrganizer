use crate::files::{downloads_directory, scan_and_categorize_desktop};
use crate::models::{AppLayout, PanelConfig, PanelKind, TaskItem};
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

fn layout_file_path() -> PathBuf {
    let base = dirs::config_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("DesktopOrganizer");
    let _ = fs::create_dir_all(&dir);
    dir.join("layout.json")
}

pub fn load_or_create_layout() -> AppLayout {
    let path = layout_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(layout) = serde_json::from_str::<AppLayout>(&content) {
            if !layout.panels.is_empty() {
                return layout;
            }
        }
    }

    let layout = build_default_layout();
    let _ = save_layout(&layout);
    layout
}

pub fn save_layout(layout: &AppLayout) -> Result<(), String> {
    let path = layout_file_path();
    let json = serde_json::to_string_pretty(layout)
        .map_err(|e| format!("Chyba serializace rozložení: {}", e))?;
    fs::write(path, json).map_err(|e| format!("Chyba uložení rozložení: {}", e))
}

pub fn build_default_layout() -> AppLayout {
    let categorized = scan_and_categorize_desktop();
    let downloads = downloads_directory().to_string_lossy().to_string();
    let today = Local::now().format("%Y-%m-%d").to_string();

    let panels = vec![
        PanelConfig {
            id: "programs".to_string(),
            kind: PanelKind::IconContainer,
            title: "Programy".to_string(),
            x: 1320.0,
            y: 28.0,
            width: 560.0,
            height: 250.0,
            collapsed: false,
            opacity: 0.56,
            accent_color: Some("#60a5fa".to_string()),
            items: categorized.programs,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
        },
        PanelConfig {
            id: "folders".to_string(),
            kind: PanelKind::IconContainer,
            title: "Složky".to_string(),
            x: 1320.0,
            y: 294.0,
            width: 560.0,
            height: 170.0,
            collapsed: false,
            opacity: 0.56,
            accent_color: Some("#fbbf24".to_string()),
            items: categorized.folders,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
        },
        PanelConfig {
            id: "downloads".to_string(),
            kind: PanelKind::FolderPortal,
            title: "Stažené soubory".to_string(),
            x: 1320.0,
            y: 480.0,
            width: 560.0,
            height: 270.0,
            collapsed: false,
            opacity: 0.60,
            accent_color: Some("#38bdf8".to_string()),
            items: vec![],
            folder_path: Some(downloads),
            view_mode: "list".to_string(),
            city: None,
        },
        PanelConfig {
            id: "documents".to_string(),
            kind: PanelKind::IconContainer,
            title: "Soubory a dokumenty".to_string(),
            x: 1320.0,
            y: 766.0,
            width: 560.0,
            height: 230.0,
            collapsed: false,
            opacity: 0.56,
            accent_color: Some("#a78bfa".to_string()),
            items: categorized.documents,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
        },
        PanelConfig {
            id: "calendar".to_string(),
            kind: PanelKind::CalendarTasks,
            title: "Kalendář a úkoly".to_string(),
            x: 964.0,
            y: 28.0,
            width: 340.0,
            height: 410.0,
            collapsed: false,
            opacity: 0.60,
            accent_color: Some("#3b82f6".to_string()),
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
        },
        PanelConfig {
            id: "clock-weather".to_string(),
            kind: PanelKind::ClockWeather,
            title: "Hodiny a počasí".to_string(),
            x: 964.0,
            y: 454.0,
            width: 340.0,
            height: 152.0,
            collapsed: false,
            opacity: 0.56,
            accent_color: Some("#38bdf8".to_string()),
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: Some("Praha".to_string()),
        },
    ];

    let tasks = vec![
        TaskItem {
            id: Uuid::new_v4().to_string(),
            title: "Přetáhni soubory do kontejnerů na ploše".to_string(),
            date: today.clone(),
            time_range: "09:00 - 10:00".to_string(),
            completed: false,
            accent: "#38bdf8".to_string(),
        },
        TaskItem {
            id: Uuid::new_v4().to_string(),
            title: "Uprav si rozložení podle sebe".to_string(),
            date: today,
            time_range: "14:00 - 15:00".to_string(),
            completed: false,
            accent: "#a78bfa".to_string(),
        },
    ];

    AppLayout {
        panels,
        tasks,
        hide_native_icons: false,
        panels_visible: true,
    }
}
