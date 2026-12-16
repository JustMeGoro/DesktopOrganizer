use crate::core::files::{discover_installed_apps, downloads_directory, scan_and_categorize_desktop};
use crate::core::models::{
    default_quick_actions, AppFolder, AppLayout, AppearanceSettings, FavoritesDockData,
    LayoutProfile, PanelConfig, PanelKind, ReminderItem, TaskItem,
};
use chrono::Local;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

pub fn app_data_dir() -> PathBuf {
    let base = dirs::config_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("DesktopOrganizer");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn layout_file_path() -> PathBuf {
    app_data_dir().join("layout.json")
}

pub fn load_or_create_layout() -> AppLayout {
    let path = layout_file_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut layout) = serde_json::from_str::<AppLayout>(&content) {
            if !layout.panels.is_empty() {
                if layout.profiles.is_empty() {
                    layout.profiles = build_default_profiles(&layout.panels);
                }
                if layout.favorites_dock.folders.is_empty()
                    && layout.favorites_dock.pinned_apps.is_empty()
                {
                    layout.favorites_dock = build_default_favorites_dock();
                }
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

pub fn default_panel_for_kind(kind: PanelKind, id: String) -> PanelConfig {
    let downloads = downloads_directory().to_string_lossy().to_string();
    match kind {
        PanelKind::IconContainer => PanelConfig {
            id,
            kind,
            title: "Nový kontejner".to_string(),
            x: 180.0,
            y: 140.0,
            width: 440.0,
            height: 240.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::FolderPortal => PanelConfig {
            id,
            kind,
            title: "Živá složka".to_string(),
            x: 220.0,
            y: 180.0,
            width: 520.0,
            height: 270.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: Some(downloads),
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::ClockWeather => PanelConfig {
            id,
            kind,
            title: "Hodiny a počasí".to_string(),
            x: 960.0,
            y: 450.0,
            width: 340.0,
            height: 152.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: Some("Praha".to_string()),
            monitor_id: None,
        },
        PanelKind::CalendarTasks => PanelConfig {
            id,
            kind,
            title: "Kalendář a úkoly".to_string(),
            x: 960.0,
            y: 28.0,
            width: 340.0,
            height: 400.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::SystemMonitor => PanelConfig {
            id,
            kind,
            title: "Stav počítače".to_string(),
            x: 610.0,
            y: 28.0,
            width: 330.0,
            height: 240.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::Battery => PanelConfig {
            id,
            kind,
            title: "Baterie".to_string(),
            x: 610.0,
            y: 284.0,
            width: 240.0,
            height: 122.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::RecentItems => PanelConfig {
            id,
            kind,
            title: "Poslední soubory a aplikace".to_string(),
            x: 610.0,
            y: 420.0,
            width: 330.0,
            height: 260.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::MediaControl => PanelConfig {
            id,
            kind,
            title: "Právě hraje".to_string(),
            x: 960.0,
            y: 620.0,
            width: 340.0,
            height: 158.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::QuickDock => PanelConfig {
            id,
            kind,
            title: "Rychlé akce".to_string(),
            x: 960.0,
            y: 794.0,
            width: 340.0,
            height: 126.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::StickyNotes => PanelConfig {
            id,
            kind,
            title: "Připomínky a poznámky".to_string(),
            x: 260.0,
            y: 28.0,
            width: 330.0,
            height: 300.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::ClipboardHistory => PanelConfig {
            id,
            kind,
            title: "Historie schránky".to_string(),
            x: 260.0,
            y: 344.0,
            width: 330.0,
            height: 270.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::PomodoroTimer => PanelConfig {
            id,
            kind,
            title: "Časovač soustředění".to_string(),
            x: 260.0,
            y: 630.0,
            width: 300.0,
            height: 215.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::SchoolSchedule => PanelConfig {
            id,
            kind,
            title: "Školní rozvrh".to_string(),
            x: 610.0,
            y: 28.0,
            width: 360.0,
            height: 390.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelKind::FavoritesDock => PanelConfig {
            id,
            kind,
            title: "Oblíbené aplikace".to_string(),
            x: 260.0,
            y: 40.0,
            width: 440.0,
            height: 175.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
    }
}

pub fn build_default_favorites_dock() -> FavoritesDockData {
    let installed = discover_installed_apps();

    let find_matching = |keywords: &[&str]| -> Vec<String> {
        let mut found = Vec::new();
        for kw in keywords {
            if let Some(app) = installed
                .iter()
                .find(|a| a.display_name.to_lowercase().contains(kw))
            {
                if !found.contains(&app.path) {
                    found.push(app.path.clone());
                }
            }
        }
        found
    };

    let office_apps = find_matching(&["excel", "word", "powerpoint", "onenote", "outlook"]);
    let school_apps = find_matching(&["notion", "blender", "hrot", "visual studio code", "figma"]);
    let pinned = find_matching(&["chrome", "edge", "spotify", "discord"]);

    FavoritesDockData {
        pinned_apps: pinned,
        folders: vec![
            AppFolder {
                id: "folder-office".to_string(),
                name: "Office".to_string(),
                paths: office_apps,
            },
            AppFolder {
                id: "folder-skola".to_string(),
                name: "Škola".to_string(),
                paths: school_apps,
            },
        ],
    }
}

pub fn build_default_profiles(base_panels: &[PanelConfig]) -> Vec<LayoutProfile> {
    let categorized = scan_and_categorize_desktop();
    let downloads = downloads_directory().to_string_lossy().to_string();

    let school_panels = vec![
        default_panel_for_kind(PanelKind::SchoolSchedule, "school-schedule".to_string()),
        default_panel_for_kind(PanelKind::CalendarTasks, "calendar".to_string()),
        default_panel_for_kind(PanelKind::StickyNotes, "sticky-notes".to_string()),
        default_panel_for_kind(PanelKind::PomodoroTimer, "pomodoro".to_string()),
        PanelConfig {
            id: "documents".to_string(),
            kind: PanelKind::IconContainer,
            title: "Škola a dokumenty".to_string(),
            x: 1320.0,
            y: 28.0,
            width: 500.0,
            height: 320.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: categorized.documents,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelConfig {
            id: "downloads".to_string(),
            kind: PanelKind::FolderPortal,
            title: "Stažené soubory".to_string(),
            x: 1320.0,
            y: 364.0,
            width: 500.0,
            height: 300.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: Some(downloads),
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
    ];

    vec![
        LayoutProfile {
            id: "default".to_string(),
            name: "Výchozí plocha".to_string(),
            panels: base_panels.to_vec(),
            grid_columns: None,
            grid_rows: None,
            grid_gap: None,
            grid_margin: None,
        },
        LayoutProfile {
            id: "school".to_string(),
            name: "Škola (šablona)".to_string(),
            panels: school_panels,
            grid_columns: None,
            grid_rows: None,
            grid_gap: None,
            grid_margin: None,
        },
    ]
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
            width: 540.0,
            height: 240.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: categorized.programs,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelConfig {
            id: "folders".to_string(),
            kind: PanelKind::IconContainer,
            title: "Složky".to_string(),
            x: 1320.0,
            y: 284.0,
            width: 540.0,
            height: 165.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: categorized.folders,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelConfig {
            id: "downloads".to_string(),
            kind: PanelKind::FolderPortal,
            title: "Stažené soubory".to_string(),
            x: 1320.0,
            y: 465.0,
            width: 540.0,
            height: 260.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: vec![],
            folder_path: Some(downloads),
            view_mode: "list".to_string(),
            city: None,
            monitor_id: None,
        },
        PanelConfig {
            id: "documents".to_string(),
            kind: PanelKind::IconContainer,
            title: "Soubory a dokumenty".to_string(),
            x: 1320.0,
            y: 741.0,
            width: 540.0,
            height: 220.0,
            collapsed: false,
            opacity: 0.35,
            accent_color: None,
            items: categorized.documents,
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
            monitor_id: None,
        },
        default_panel_for_kind(PanelKind::CalendarTasks, "calendar".to_string()),
        default_panel_for_kind(PanelKind::ClockWeather, "clock-weather".to_string()),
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
            title: "Uprav si widgety v Nastavení".to_string(),
            date: today,
            time_range: "14:00 - 15:00".to_string(),
            completed: false,
            accent: "#a78bfa".to_string(),
        },
    ];

    let reminders = vec![
        ReminderItem {
            id: Uuid::new_v4().to_string(),
            text: "Rychlá připomínka bez termínu (kliknutím odškrtneš)".to_string(),
            completed: false,
            pinned: true,
        },
        ReminderItem {
            id: Uuid::new_v4().to_string(),
            text: "Vyzkoušet profil Škola v Nastavení → Profily".to_string(),
            completed: false,
            pinned: false,
        },
    ];

    let profiles = build_default_profiles(&panels);

    AppLayout {
        panels,
        tasks,
        reminders,
        note_text: String::new(),
        recent_launched: vec![],
        clipboard_history: vec![],
        favorites_dock: build_default_favorites_dock(),
        quick_actions: default_quick_actions(),
        profiles,
        active_profile_id: Some("default".to_string()),
        hide_native_icons: false,
        panels_visible: true,
        settings: AppearanceSettings::default(),
    }
}
