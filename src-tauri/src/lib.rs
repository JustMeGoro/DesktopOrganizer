mod files;
mod icons;
mod models;
mod store;
mod weather;
mod win32_desktop;

use files::{entries_from_paths, list_directory_entries, scan_and_categorize_desktop};
use models::{AppLayout, FileEntry, PanelConfig, PanelKind, TaskItem, WeatherData};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use uuid::Uuid;

struct AppState {
    layout: Mutex<AppLayout>,
    watchers: Mutex<Vec<RecommendedWatcher>>,
}

fn spawn_panel_window(app: &AppHandle, panel: &PanelConfig) -> Result<(), String> {
    if app.get_webview_window(&panel.id).is_some() {
        return Ok(());
    }

    let url = format!("index.html?panel={}", panel.id);
    let height = if panel.collapsed { 44.0 } else { panel.height };

    let win = WebviewWindowBuilder::new(app, &panel.id, WebviewUrl::App(url.into()))
        .title(&panel.title)
        .inner_size(panel.width, height)
        .position(panel.x, panel.y)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_bottom(true)
        .build()
        .map_err(|e| format!("Chyba vytvoření okna {}: {}", panel.id, e))?;

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32_desktop::configure_desktop_panel_window(hwnd.0);
    }

    let app_handle = app.clone();
    let panel_id = panel.id.clone();
    let win_clone = win.clone();

    win.on_window_event(move |event| match event {
        WindowEvent::Moved(pos) => {
            if let Some(state) = app_handle.try_state::<AppState>() {
                if let Ok(mut layout) = state.layout.lock() {
                    if let Some(p) = layout.panels.iter_mut().find(|p| p.id == panel_id) {
                        let scale = win_clone.scale_factor().unwrap_or(1.0);
                        p.x = pos.x as f64 / scale;
                        p.y = pos.y as f64 / scale;
                        let _ = store::save_layout(&layout);
                    }
                }
            }
        }
        WindowEvent::Resized(size) => {
            if let Some(state) = app_handle.try_state::<AppState>() {
                if let Ok(mut layout) = state.layout.lock() {
                    if let Some(p) = layout.panels.iter_mut().find(|p| p.id == panel_id) {
                        if !p.collapsed && size.width > 120 && size.height > 60 {
                            let scale = win_clone.scale_factor().unwrap_or(1.0);
                            p.width = size.width as f64 / scale;
                            p.height = size.height as f64 / scale;
                            let _ = store::save_layout(&layout);
                        }
                    }
                }
            }
        }
        WindowEvent::Focused(false) => {
            #[cfg(windows)]
            if let Ok(hwnd) = win_clone.hwnd() {
                win32_desktop::send_to_desktop_bottom(hwnd.0);
            }
        }
        _ => {}
    });

    Ok(())
}

fn setup_folder_watchers(app: &AppHandle, layout: &AppLayout) -> Vec<RecommendedWatcher> {
    let mut watched_paths = HashSet::new();
    let mut watchers = Vec::new();

    for panel in &layout.panels {
        if panel.kind == PanelKind::FolderPortal {
            if let Some(folder) = &panel.folder_path {
                if watched_paths.insert(folder.clone()) {
                    let app_handle = app.clone();
                    let folder_clone = folder.clone();
                    if let Ok(mut watcher) =
                        notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
                            if res.is_ok() {
                                let _ = app_handle.emit("folder-changed", &folder_clone);
                            }
                        })
                    {
                        if watcher
                            .watch(Path::new(folder), RecursiveMode::NonRecursive)
                            .is_ok()
                        {
                            watchers.push(watcher);
                        }
                    }
                }
            }
        }
    }

    watchers
}

#[tauri::command]
fn get_panel_config(panel_id: String, state: State<AppState>) -> Option<PanelConfig> {
    let layout = state.layout.lock().ok()?;
    layout.panels.iter().find(|p| p.id == panel_id).cloned()
}

#[tauri::command]
fn get_panel_files(panel_id: String, state: State<AppState>) -> Vec<FileEntry> {
    let panel = {
        let Ok(layout) = state.layout.lock() else {
            return Vec::new();
        };
        layout.panels.iter().find(|p| p.id == panel_id).cloned()
    };

    let Some(panel) = panel else {
        return Vec::new();
    };

    match panel.kind {
        PanelKind::FolderPortal => {
            if let Some(dir) = panel.folder_path {
                list_directory_entries(Path::new(&dir))
            } else {
                Vec::new()
            }
        }
        PanelKind::IconContainer => entries_from_paths(&panel.items),
        _ => Vec::new(),
    }
}

#[tauri::command]
fn update_panel_config(
    panel: PanelConfig,
    app: AppHandle,
    state: State<AppState>,
) -> Result<(), String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    if let Some(existing) = layout.panels.iter_mut().find(|p| p.id == panel.id) {
        *existing = panel.clone();
    } else {
        layout.panels.push(panel.clone());
    }
    store::save_layout(&layout)?;

    // Refresh watchers if a folder portal changed
    let new_watchers = setup_folder_watchers(&app, &layout);
    if let Ok(mut guard) = state.watchers.lock() {
        *guard = new_watchers;
    }

    let _ = app.emit("panel-updated", &panel.id);
    Ok(())
}

#[tauri::command]
fn add_paths_to_panel(
    panel_id: String,
    paths: Vec<String>,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<FileEntry>, String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    let panel = layout
        .panels
        .iter_mut()
        .find(|p| p.id == panel_id)
        .ok_or_else(|| "Panel nebyl nalezen".to_string())?;

    for path in paths {
        if !panel.items.contains(&path) {
            panel.items.push(path);
        }
    }
    let items_snapshot = panel.items.clone();
    store::save_layout(&layout)?;
    let _ = app.emit("panel-updated", &panel_id);
    Ok(entries_from_paths(&items_snapshot))
}

#[tauri::command]
fn remove_path_from_panel(
    panel_id: String,
    path: String,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<FileEntry>, String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    let panel = layout
        .panels
        .iter_mut()
        .find(|p| p.id == panel_id)
        .ok_or_else(|| "Panel nebyl nalezen".to_string())?;

    panel.items.retain(|p| p != &path);
    let items_snapshot = panel.items.clone();
    store::save_layout(&layout)?;
    let _ = app.emit("panel-updated", &panel_id);
    Ok(entries_from_paths(&items_snapshot))
}

#[tauri::command]
fn delete_panel(panel_id: String, app: AppHandle, state: State<AppState>) -> Result<(), String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    layout.panels.retain(|p| p.id != panel_id);
    store::save_layout(&layout)?;

    if let Some(win) = app.get_webview_window(&panel_id) {
        let _ = win.close();
    }
    Ok(())
}

#[tauri::command]
fn open_file_path(path: String) -> Result<(), String> {
    win32_desktop::open_path_with_shell(&path)
}

#[tauri::command]
fn reveal_file_path(path: String) -> Result<(), String> {
    win32_desktop::reveal_in_explorer(&path)
}

#[tauri::command]
fn get_tasks(state: State<AppState>) -> Vec<TaskItem> {
    state
        .layout
        .lock()
        .map(|l| l.tasks.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn save_tasks(tasks: Vec<TaskItem>, state: State<AppState>) -> Result<(), String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    layout.tasks = tasks;
    store::save_layout(&layout)
}

#[tauri::command]
async fn get_weather(city: String) -> Result<WeatherData, String> {
    weather::fetch_weather_for_city(&city).await
}

fn create_new_panel(app: &AppHandle, kind: PanelKind) {
    let id = format!("panel-{}", &Uuid::new_v4().to_string()[..8]);
    let panel = match kind {
        PanelKind::IconContainer => PanelConfig {
            id,
            kind,
            title: "Nový kontejner".to_string(),
            x: 180.0,
            y: 140.0,
            width: 440.0,
            height: 240.0,
            collapsed: false,
            opacity: 0.56,
            accent_color: Some("#60a5fa".to_string()),
            items: vec![],
            folder_path: None,
            view_mode: "grid".to_string(),
            city: None,
        },
        PanelKind::FolderPortal => PanelConfig {
            id,
            kind,
            title: "Živá složka".to_string(),
            x: 220.0,
            y: 180.0,
            width: 520.0,
            height: 280.0,
            collapsed: false,
            opacity: 0.60,
            accent_color: Some("#38bdf8".to_string()),
            items: vec![],
            folder_path: Some(files::downloads_directory().to_string_lossy().to_string()),
            view_mode: "list".to_string(),
            city: None,
        },
        PanelKind::ClockWeather => PanelConfig {
            id,
            kind,
            title: "Hodiny a počasí".to_string(),
            x: 240.0,
            y: 220.0,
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
        PanelKind::CalendarTasks => PanelConfig {
            id,
            kind,
            title: "Kalendář a úkoly".to_string(),
            x: 260.0,
            y: 120.0,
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
    };

    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut layout) = state.layout.lock() {
            layout.panels.push(panel.clone());
            let _ = store::save_layout(&layout);
            let new_watchers = setup_folder_watchers(app, &layout);
            if let Ok(mut guard) = state.watchers.lock() {
                *guard = new_watchers;
            }
        }
    }

    let _ = spawn_panel_window(app, &panel);
}

fn auto_organize_desktop(app: &AppHandle) {
    let categorized = scan_and_categorize_desktop();
    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut layout) = state.layout.lock() {
            for panel in &mut layout.panels {
                match panel.id.as_str() {
                    "programs" => panel.items = categorized.programs.clone(),
                    "folders" => panel.items = categorized.folders.clone(),
                    "documents" => panel.items = categorized.documents.clone(),
                    _ => {}
                }
            }
            let _ = store::save_layout(&layout);
        }
    }
    let _ = app.emit("panel-updated", "all");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_layout = store::load_or_create_layout();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            layout: Mutex::new(initial_layout.clone()),
            watchers: Mutex::new(Vec::new()),
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            // Setup System Tray
            let new_box = MenuItem::with_id(&handle, "new_box", "Nový kontejner na ikony", true, None::<&str>)?;
            let new_portal = MenuItem::with_id(&handle, "new_portal", "Nová živá složka (Portal)", true, None::<&str>)?;
            let new_clock = MenuItem::with_id(&handle, "new_clock", "Přidat widget: Hodiny a počasí", true, None::<&str>)?;
            let new_calendar = MenuItem::with_id(&handle, "new_calendar", "Přidat widget: Kalendář a úkoly", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(&handle)?;
            let auto_sort = MenuItem::with_id(&handle, "auto_sort", "Automaticky roztřídit plochu", true, None::<&str>)?;
            let toggle_panels = MenuItem::with_id(&handle, "toggle_panels", "Skrýt / Zobrazit kontejnery", true, None::<&str>)?;
            let toggle_native = MenuItem::with_id(&handle, "toggle_native", "Skrýt / Zobrazit ikony Windows", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(&handle)?;
            let quit = MenuItem::with_id(&handle, "quit", "Ukončit DesktopOrganizer", true, None::<&str>)?;

            let menu = Menu::with_items(
                &handle,
                &[
                    &new_box,
                    &new_portal,
                    &new_clock,
                    &new_calendar,
                    &sep1,
                    &auto_sort,
                    &toggle_panels,
                    &toggle_native,
                    &sep2,
                    &quit,
                ],
            )?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("DesktopOrganizer")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "new_box" => create_new_panel(app, PanelKind::IconContainer),
                    "new_portal" => create_new_panel(app, PanelKind::FolderPortal),
                    "new_clock" => create_new_panel(app, PanelKind::ClockWeather),
                    "new_calendar" => create_new_panel(app, PanelKind::CalendarTasks),
                    "auto_sort" => auto_organize_desktop(app),
                    "toggle_panels" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            if let Ok(mut layout) = state.layout.lock() {
                                layout.panels_visible = !layout.panels_visible;
                                let visible = layout.panels_visible;
                                for p in &layout.panels {
                                    if let Some(w) = app.get_webview_window(&p.id) {
                                        if visible {
                                            let _ = w.show();
                                        } else {
                                            let _ = w.hide();
                                        }
                                    }
                                }
                                let _ = store::save_layout(&layout);
                            }
                        }
                    }
                    "toggle_native" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            if let Ok(mut layout) = state.layout.lock() {
                                layout.hide_native_icons = !layout.hide_native_icons;
                                win32_desktop::set_native_desktop_icons_visible(!layout.hide_native_icons);
                                let _ = store::save_layout(&layout);
                            }
                        }
                    }
                    "quit" => {
                        // Restore native Windows desktop icons cleanly before exit
                        win32_desktop::set_native_desktop_icons_visible(true);
                        app.exit(0);
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            // Restore native desktop icon preference
            if initial_layout.hide_native_icons {
                win32_desktop::set_native_desktop_icons_visible(false);
            }

            // Spawn all configured panels
            for panel in &initial_layout.panels {
                let _ = spawn_panel_window(&handle, panel);
            }

            // Start live folder watchers
            let watchers = setup_folder_watchers(&handle, &initial_layout);
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut guard) = state.watchers.lock() {
                    *guard = watchers;
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_panel_config,
            get_panel_files,
            update_panel_config,
            add_paths_to_panel,
            remove_path_from_panel,
            delete_panel,
            open_file_path,
            reveal_file_path,
            get_tasks,
            save_tasks,
            get_weather
        ])
        .run(tauri::generate_context!())
        .expect("error while running DesktopOrganizer");
}
