mod calendar;
mod clipboard;
mod files;
mod grid;
mod icons;
mod media;
mod models;
mod quick_actions;
mod store;
mod system_info;
mod weather;
mod win32_desktop;

use chrono::Utc;
use files::{
    discover_installed_apps, entries_from_paths, list_directory_entries, list_recent_items,
    scan_and_categorize_desktop,
};
use grid::GridMetrics;
use models::{
    AppLayout, AppearanceSettings, BatteryStat, CalendarEvent, ClipboardEntry, FavoritesDockData,
    FileEntry, LayoutProfile, MediaInfo, PanelConfig, PanelKind, ReminderItem, SystemStats,
    TaskItem, WeatherData,
};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl,
    WebviewWindowBuilder, WindowEvent,
};
use uuid::Uuid;

const CANVAS_LABEL: &str = "desktop-canvas";

/// Lean Chromium/WebView2 arguments applied before the first WebView2 environment is created:
/// - Consolidates renderers into 1 process (`--renderer-process-limit=1 --process-per-site`)
/// - Disables unused browser features (sync, extensions, autofill, background networking, shader disk cache)
/// - Caps disk/media cache and V8 old-space heap to keep RSS minimal while preserving GPU compositing
const WEBVIEW2_LOW_MEM_ARGS: &str = concat!(
    "--renderer-process-limit=1 ",
    "--process-per-site ",
    "--disable-extensions ",
    "--disable-sync ",
    "--disable-background-networking ",
    "--disable-component-update ",
    "--disable-default-apps ",
    "--disable-features=Translate,BackForwardCache,MediaRouter,OptimizationHints,msEdgeAutofill ",
    "--disable-gpu-shader-disk-cache ",
    "--disk-cache-size=4194304 ",
    "--media-cache-size=2097152 ",
    "--js-flags=--max-old-space-size=64"
);

struct AppState {
    layout: Mutex<AppLayout>,
    watchers: Mutex<Vec<RecommendedWatcher>>,
    dirty: AtomicBool,
    peek_mode: AtomicBool,
    canvas_interactive_override: AtomicBool,
}

impl AppState {
    fn mark_dirty(&self) {
        self.dirty.store(true, Ordering::Relaxed);
    }

    fn flush_now(&self) {
        if let Ok(layout) = self.layout.lock() {
            let _ = store::save_layout(&layout);
            self.dirty.store(false, Ordering::Relaxed);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppSettingsPayload {
    pub settings: AppearanceSettings,
    pub hide_native_icons: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NotesStatePayload {
    pub reminders: Vec<ReminderItem>,
    pub note_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProfilesPayload {
    pub profiles: Vec<LayoutProfile>,
    pub active_profile_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkAreaRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CanvasStatePayload {
    pub panels: Vec<PanelConfig>,
    pub settings: AppearanceSettings,
    pub work_area: WorkAreaRect,
    pub peek_mode: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResolvedAppFolder {
    pub id: String,
    pub name: String,
    pub apps: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResolvedFavoritesDock {
    pub pinned_apps: Vec<FileEntry>,
    pub folders: Vec<ResolvedAppFolder>,
}

fn emit_canvas_panels(app: &AppHandle, panels: &[PanelConfig]) {
    if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
        let _ = canvas.emit("canvas-panels-changed", panels);
    }
    let _ = app.emit("panels-list-changed", true);
}

fn get_logical_work_area(app: &AppHandle, taskbar_padding: u32) -> (f64, f64, f64, f64) {
    let scale = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);

    if let Some((px, py, pw, ph)) = win32_desktop::get_primary_work_area_px(scale, taskbar_padding)
    {
        (px / scale, py / scale, pw / scale, ph / scale)
    } else if let Ok(Some(mon)) = app.primary_monitor() {
        let pos = mon.position();
        let size = mon.size();
        (
            pos.x as f64 / scale,
            pos.y as f64 / scale,
            size.width as f64 / scale,
            (size.height as f64 / scale - 48.0).max(300.0),
        )
    } else {
        (0.0, 0.0, 1280.0, 720.0)
    }
}

/// Spawns the SINGLE transparent desktop-layer WebView2 canvas hosting all widgets,
/// grid guide overlay, and Desktop Peek return pill in one renderer process (~85% RAM reduction!).
fn spawn_desktop_canvas_window(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(CANVAS_LABEL).is_some() {
        return Ok(());
    }

    let (settings, visible) = app
        .try_state::<AppState>()
        .and_then(|s| {
            s.layout
                .lock()
                .ok()
                .map(|l| (l.settings.clone(), l.panels_visible))
        })
        .unwrap_or_else(|| (AppearanceSettings::default(), true));

    let (wx, wy, ww, wh) = get_logical_work_area(app, settings.taskbar_padding);

    let win = WebviewWindowBuilder::new(
        app,
        CANVAS_LABEL,
        WebviewUrl::App("index.html?view=canvas".into()),
    )
    .title("DesktopOrganizer Canvas")
    .inner_size(ww, wh)
    .position(wx, wy)
    .decorations(false)
    .transparent(true)
    .resizable(false)
    .minimizable(false)
    .maximizable(false)
    .shadow(false)
    .skip_taskbar(true)
    .always_on_bottom(true)
    .visible(visible)
    .build()
    .map_err(|e| format!("Chyba vytvoření plochy DesktopOrganizer: {}", e))?;

    // Default to click-through until cursor enters a panel (hit-test worker toggles immediately)
    let _ = win.set_ignore_cursor_events(true);

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32_desktop::configure_desktop_panel_window(hwnd.0);
        win32_desktop::apply_panel_backdrop(
            hwnd.0,
            &settings.theme,
            settings.opacity,
            settings.blur_enabled,
            settings.corner_radius,
        );
    }

    Ok(())
}

fn sync_canvas_window_bounds(app: &AppHandle, taskbar_padding: u32) {
    let (wx, wy, ww, wh) = get_logical_work_area(app, taskbar_padding);
    if let Some(win) = app.get_webview_window(CANVAS_LABEL) {
        let _ = win.set_position(LogicalPosition::new(wx, wy));
        let _ = win.set_size(LogicalSize::new(ww, wh));
        let _ = win.emit(
            "canvas-work-area-changed",
            WorkAreaRect {
                x: wx,
                y: wy,
                width: ww,
                height: wh,
            },
        );
    }
}

/// Ultra-lightweight cursor hit-test worker for Single-Canvas click-through:
/// - Empty gaps between widgets pass 100% of clicks through to the Windows desktop/icons.
/// - Hovering over any widget (or active drag/resize/context-menu/modal, or Peek Return pill)
///   clears click-through in <25ms so mouse, scroll, and Explorer file drops work seamlessly.
fn start_canvas_hit_test_worker(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_click_through: Option<bool> = None;

        loop {
            let Some(state) = app.try_state::<AppState>() else {
                std::thread::sleep(Duration::from_millis(120));
                continue;
            };

            let Some(canvas) = app.get_webview_window(CANVAS_LABEL) else {
                std::thread::sleep(Duration::from_millis(120));
                continue;
            };

            let is_visible = state
                .layout
                .try_lock()
                .map(|l| l.panels_visible)
                .unwrap_or(true);
            if !is_visible {
                std::thread::sleep(Duration::from_millis(280));
                continue;
            }

            let interactive_override = state.canvas_interactive_override.load(Ordering::Relaxed);
            let should_capture = if interactive_override {
                true
            } else if let Some((px, py)) = win32_desktop::get_cursor_pos_px() {
                let scale = canvas.scale_factor().unwrap_or(1.0);
                let lx = px as f64 / scale;
                let ly = py as f64 / scale;

                if state.peek_mode.load(Ordering::Relaxed) {
                    let tb_pad = state
                        .layout
                        .try_lock()
                        .map(|l| l.settings.taskbar_padding)
                        .unwrap_or(56);
                    let (wx, wy, ww, _wh) = get_logical_work_area(&app, tb_pad);
                    // Top-right "Zpět na panely" return pill hitbox
                    lx >= (wx + ww - 204.0)
                        && lx <= (wx + ww - 4.0)
                        && ly >= (wy + 4.0)
                        && ly <= (wy + 64.0)
                } else if let Ok(layout) = state.layout.try_lock() {
                    let pad = 6.0;
                    layout.panels.iter().any(|p| {
                        let h = if p.collapsed { 42.0 } else { p.height };
                        lx >= (p.x - pad)
                            && lx <= (p.x + p.width + pad)
                            && ly >= (p.y - pad)
                            && ly <= (p.y + h + pad)
                    })
                } else {
                    !last_click_through.unwrap_or(true)
                }
            } else {
                false
            };

            let click_through = !should_capture;
            if last_click_through != Some(click_through) {
                last_click_through = Some(click_through);
                let _ = canvas.set_ignore_cursor_events(click_through);
            }

            std::thread::sleep(Duration::from_millis(25));
        }
    });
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

/// Debounced background layout saver — writes layout.json off the UI thread at most every 1.2s.
fn start_debounced_saver(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1200));
        let Some(state) = app.try_state::<AppState>() else {
            continue;
        };
        if state.dirty.swap(false, Ordering::AcqRel) {
            let snapshot = state.layout.lock().ok().map(|l| l.clone());
            if let Some(layout) = snapshot {
                let _ = store::save_layout(&layout);
            }
        }
    });
}

fn start_clipboard_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut last_seq = clipboard::sequence_number();
        loop {
            let has_clipboard_widget = app
                .try_state::<AppState>()
                .and_then(|st| {
                    st.layout.try_lock().ok().map(|l| {
                        l.panels
                            .iter()
                            .any(|p| p.kind == PanelKind::ClipboardHistory)
                    })
                })
                .unwrap_or(false);

            if !has_clipboard_widget {
                last_seq = clipboard::sequence_number();
                std::thread::sleep(Duration::from_millis(4000));
                continue;
            }

            std::thread::sleep(Duration::from_millis(1500));
            let seq = clipboard::sequence_number();
            if seq == last_seq {
                continue;
            }
            last_seq = seq;

            if let Some(text) = clipboard::read_clipboard_text() {
                let Some(state) = app.try_state::<AppState>() else {
                    continue;
                };
                let changed = {
                    let Ok(mut layout) = state.layout.try_lock() else {
                        continue;
                    };
                    let already_top = layout
                        .clipboard_history
                        .first()
                        .map(|e| e.text == text)
                        .unwrap_or(false);
                    if already_top {
                        false
                    } else {
                        let was_pinned = layout
                            .clipboard_history
                            .iter()
                            .find(|e| e.text == text)
                            .map(|e| e.pinned)
                            .unwrap_or(false);
                        layout.clipboard_history.retain(|e| e.text != text);
                        layout.clipboard_history.insert(
                            0,
                            ClipboardEntry {
                                id: Uuid::new_v4().to_string(),
                                text,
                                pinned: was_pinned,
                                timestamp: Utc::now().timestamp(),
                            },
                        );
                        let mut kept = Vec::new();
                        for entry in layout.clipboard_history.drain(..) {
                            if entry.pinned || kept.len() < 25 {
                                kept.push(entry);
                            }
                        }
                        layout.clipboard_history = kept;
                        state.mark_dirty();
                        true
                    }
                };

                if changed {
                    let _ = app.emit("clipboard-updated", true);
                }
            }
        }
    });
}

#[tauri::command]
fn get_canvas_state(app: AppHandle, state: State<AppState>) -> CanvasStatePayload {
    let (panels, settings) = state
        .layout
        .lock()
        .map(|l| (l.panels.clone(), l.settings.clone()))
        .unwrap_or_else(|_| (Vec::new(), AppearanceSettings::default()));
    let (wx, wy, ww, wh) = get_logical_work_area(&app, settings.taskbar_padding);
    CanvasStatePayload {
        panels,
        settings,
        work_area: WorkAreaRect {
            x: wx,
            y: wy,
            width: ww,
            height: wh,
        },
        peek_mode: state.peek_mode.load(Ordering::Acquire),
    }
}

#[tauri::command]
fn set_canvas_interactive_cmd(active: bool, app: AppHandle, state: State<AppState>) {
    state
        .canvas_interactive_override
        .store(active, Ordering::Release);
    if active {
        if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
            let _ = canvas.set_ignore_cursor_events(false);
        }
    }
}

#[tauri::command]
fn commit_panel_bounds_cmd(
    panel_id: String,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<PanelConfig>, String> {
    let panels_snapshot = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        if layout.settings.lock_layout {
            return Ok(layout.panels.clone());
        }
        let (wx, wy, ww, wh) = get_logical_work_area(&app, layout.settings.taskbar_padding);

        if let Some(p) = layout.panels.iter_mut().find(|p| p.id == panel_id) {
            let clamped_w = width.clamp(160.0, (ww - 16.0).max(200.0)).round();
            let clamped_h = height.clamp(80.0, (wh - 16.0).max(100.0)).round();
            let clamped_x = x
                .clamp(wx + 4.0, (wx + ww - clamped_w - 4.0).max(wx + 4.0))
                .round();
            let clamped_y = y
                .clamp(wy + 4.0, (wy + wh - clamped_h - 4.0).max(wy + 4.0))
                .round();
            p.x = clamped_x;
            p.y = clamped_y;
            p.width = clamped_w;
            if !p.collapsed {
                p.height = clamped_h;
            }
        }

        if layout.settings.grid_snap_enabled {
            let metrics = GridMetrics::from_work_area(wx, wy, ww, wh, &layout.settings);
            let _ = metrics.resolve_collisions(&mut layout.panels, Some(&panel_id));
        }

        state.mark_dirty();
        layout.panels.clone()
    };

    emit_canvas_panels(&app, &panels_snapshot);
    Ok(panels_snapshot)
}

#[tauri::command]
fn get_all_panels(state: State<AppState>) -> Vec<PanelConfig> {
    state
        .layout
        .lock()
        .map(|l| l.panels.clone())
        .unwrap_or_default()
}

#[tauri::command]
fn get_panel_config(panel_id: String, state: State<AppState>) -> Option<PanelConfig> {
    let layout = state.layout.lock().ok()?;
    layout.panels.iter().find(|p| p.id == panel_id).cloned()
}

#[tauri::command]
async fn get_panel_files(
    panel_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<FileEntry>, String> {
    let panel = {
        let Ok(layout) = state.layout.lock() else {
            return Ok(Vec::new());
        };
        layout.panels.iter().find(|p| p.id == panel_id).cloned()
    };

    let Some(panel) = panel else {
        return Ok(Vec::new());
    };

    tauri::async_runtime::spawn_blocking(move || match panel.kind {
        PanelKind::FolderPortal => {
            if let Some(dir) = panel.folder_path {
                list_directory_entries(Path::new(&dir))
            } else {
                Vec::new()
            }
        }
        PanelKind::IconContainer => entries_from_paths(&panel.items),
        _ => Vec::new(),
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn update_panel_config(
    panel: PanelConfig,
    app: AppHandle,
    state: State<AppState>,
) -> Result<(), String> {
    let (panels_snapshot, new_watchers) = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        if let Some(existing) = layout.panels.iter_mut().find(|p| p.id == panel.id) {
            *existing = panel.clone();
        } else {
            layout.panels.push(panel.clone());
        }
        state.mark_dirty();
        let watchers = setup_folder_watchers(&app, &layout);
        (layout.panels.clone(), watchers)
    };

    if let Ok(mut guard) = state.watchers.lock() {
        *guard = new_watchers;
    }

    emit_canvas_panels(&app, &panels_snapshot);
    let _ = app.emit("panel-updated", &panel.id);
    Ok(())
}

#[tauri::command]
async fn add_paths_to_panel(
    panel_id: String,
    paths: Vec<String>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<FileEntry>, String> {
    let items_snapshot = {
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
        state.mark_dirty();
        panel.items.clone()
    };

    let _ = app.emit("panel-updated", &panel_id);
    tauri::async_runtime::spawn_blocking(move || entries_from_paths(&items_snapshot))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn remove_path_from_panel(
    panel_id: String,
    path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<FileEntry>, String> {
    let items_snapshot = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        let panel = layout
            .panels
            .iter_mut()
            .find(|p| p.id == panel_id)
            .ok_or_else(|| "Panel nebyl nalezen".to_string())?;

        panel.items.retain(|p| p != &path);
        state.mark_dirty();
        panel.items.clone()
    };

    let _ = app.emit("panel-updated", &panel_id);
    tauri::async_runtime::spawn_blocking(move || entries_from_paths(&items_snapshot))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn delete_panel(
    panel_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let panels_snapshot = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.panels.retain(|p| p.id != panel_id);
        state.mark_dirty();
        layout.panels.clone()
    };

    emit_canvas_panels(&app, &panels_snapshot);
    Ok(())
}

#[tauri::command]
async fn toggle_widget_cmd(
    kind: PanelKind,
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<PanelConfig>, String> {
    let panels_snapshot = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        if enabled {
            let exists = layout.panels.iter().any(|p| p.kind == kind);
            if !exists {
                let id = format!("widget-{}", &Uuid::new_v4().to_string()[..8]);
                let mut new_panel = store::default_panel_for_kind(kind, id.clone());
                let (wx, wy, ww, wh) =
                    get_logical_work_area(&app, layout.settings.taskbar_padding);
                let offset = ((layout.panels.len() % 6) as f64) * 28.0;
                new_panel.x = (wx + 40.0 + offset).min((wx + ww - new_panel.width - 16.0).max(wx + 16.0));
                new_panel.y = (wy + 40.0 + offset).min((wy + wh - new_panel.height - 16.0).max(wy + 16.0));
                layout.panels.push(new_panel);

                if layout.settings.grid_snap_enabled {
                    let metrics = GridMetrics::from_work_area(wx, wy, ww, wh, &layout.settings);
                    let _ = metrics.place_new_panel(&mut layout.panels, &id);
                }

                state.mark_dirty();
            }
        } else {
            layout.panels.retain(|p| p.kind != kind);
            state.mark_dirty();
        }
        layout.panels.clone()
    };

    emit_canvas_panels(&app, &panels_snapshot);
    Ok(panels_snapshot)
}

#[tauri::command]
async fn open_file_path(
    path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let path_for_exec = path.clone();
    tauri::async_runtime::spawn_blocking(move || win32_desktop::open_path_with_shell(&path_for_exec))
        .await
        .map_err(|e| e.to_string())??;

    if let Ok(mut layout) = state.layout.lock() {
        layout.recent_launched.retain(|p| p != &path);
        layout.recent_launched.push(path);
        if layout.recent_launched.len() > 20 {
            let excess = layout.recent_launched.len() - 20;
            layout.recent_launched.drain(0..excess);
        }
        state.mark_dirty();
    }
    let _ = app.emit("recent-updated", true);
    Ok(())
}

#[tauri::command]
async fn reveal_file_path(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || win32_desktop::reveal_in_explorer(&path))
        .await
        .map_err(|e| e.to_string())?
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
    state.mark_dirty();
    Ok(())
}

#[tauri::command]
fn get_notes_state(state: State<AppState>) -> NotesStatePayload {
    if let Ok(layout) = state.layout.lock() {
        NotesStatePayload {
            reminders: layout.reminders.clone(),
            note_text: layout.note_text.clone(),
        }
    } else {
        NotesStatePayload {
            reminders: vec![],
            note_text: String::new(),
        }
    }
}

#[tauri::command]
fn save_notes_state(
    reminders: Vec<ReminderItem>,
    note_text: String,
    state: State<AppState>,
) -> Result<(), String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    layout.reminders = reminders;
    layout.note_text = note_text;
    state.mark_dirty();
    Ok(())
}

#[tauri::command]
fn get_clipboard_history(state: State<AppState>) -> Vec<ClipboardEntry> {
    state
        .layout
        .lock()
        .map(|l| l.clipboard_history.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn copy_clipboard_item(text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clipboard::write_clipboard_text(&text))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn toggle_pin_clipboard(
    id: String,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<ClipboardEntry>, String> {
    let list = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        if let Some(item) = layout.clipboard_history.iter_mut().find(|i| i.id == id) {
            item.pinned = !item.pinned;
        }
        state.mark_dirty();
        layout.clipboard_history.clone()
    };
    let _ = app.emit("clipboard-updated", true);
    Ok(list)
}

#[tauri::command]
fn delete_clipboard_item(
    id: String,
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<ClipboardEntry>, String> {
    let list = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.clipboard_history.retain(|i| i.id != id);
        state.mark_dirty();
        layout.clipboard_history.clone()
    };
    let _ = app.emit("clipboard-updated", true);
    Ok(list)
}

#[tauri::command]
fn clear_clipboard_history(
    app: AppHandle,
    state: State<AppState>,
) -> Result<Vec<ClipboardEntry>, String> {
    let list = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.clipboard_history.retain(|i| i.pinned);
        state.mark_dirty();
        layout.clipboard_history.clone()
    };
    let _ = app.emit("clipboard-updated", true);
    Ok(list)
}

#[tauri::command]
async fn get_system_stats() -> Result<SystemStats, String> {
    tauri::async_runtime::spawn_blocking(system_info::get_system_stats)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_battery_stat() -> Result<BatteryStat, String> {
    tauri::async_runtime::spawn_blocking(system_info::get_battery_stat)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_recent_items(state: State<'_, AppState>) -> Result<Vec<FileEntry>, String> {
    let launched = state
        .layout
        .lock()
        .map(|l| l.recent_launched.clone())
        .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || list_recent_items(&launched, 10))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_media_info() -> Result<MediaInfo, String> {
    tauri::async_runtime::spawn_blocking(media::get_current_media)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn media_action(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::control_media(&action))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_media_source_cmd(source_app: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || media::open_media_source(&source_app))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn run_quick_action_cmd(action: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || quick_actions::run_quick_action(&action))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_weather(city: String) -> Result<WeatherData, String> {
    weather::fetch_weather_for_city(&city).await
}

#[tauri::command]
async fn get_calendar_events(state: State<'_, AppState>) -> Result<Vec<CalendarEvent>, String> {
    let ics_url = state
        .layout
        .lock()
        .map(|l| l.settings.google_calendar_ics_url.clone())
        .unwrap_or_default();
    calendar::fetch_google_calendar_events(&ics_url).await
}

#[tauri::command]
async fn upload_schedule_image_cmd(
    source_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let src = std::path::PathBuf::from(&source_path);
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "png".to_string());

    let dest = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let base = dirs::config_dir()
            .or_else(dirs::data_dir)
            .unwrap_or_else(|| std::path::PathBuf::from("."));
        let dir = base.join("DesktopOrganizer");
        let _ = std::fs::create_dir_all(&dir);
        let target = dir.join(format!("schedule_image.{}", ext));
        std::fs::copy(&src, &target)
            .map_err(|e| format!("Nepodařilo se zkopírovat fotku rozvrhu: {}", e))?;
        Ok(target.to_string_lossy().to_string())
    })
    .await
    .map_err(|e| e.to_string())??;

    let payload = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.settings.schedule_image_path = dest.clone();
        layout.settings.schedule_display_mode = "image".to_string();
        AppSettingsPayload {
            settings: layout.settings.clone(),
            hide_native_icons: layout.hide_native_icons,
        }
    };
    state.flush_now();
    let _ = app.emit("settings-updated", &payload);
    Ok(dest)
}

#[tauri::command]
async fn clear_schedule_image_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let payload = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.settings.schedule_image_path.clear();
        layout.settings.schedule_display_mode = "interactive".to_string();
        AppSettingsPayload {
            settings: layout.settings.clone(),
            hide_native_icons: layout.hide_native_icons,
        }
    };
    state.flush_now();
    let _ = app.emit("settings-updated", &payload);
    Ok(())
}

#[tauri::command]
async fn get_schedule_image_data_url(
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let path_str = state
        .layout
        .lock()
        .map(|l| l.settings.schedule_image_path.clone())
        .unwrap_or_default();

    if path_str.trim().is_empty() {
        return Ok(None);
    }

    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path_str);
        let Ok(bytes) = std::fs::read(p) else {
            return None;
        };
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_else(|| "png".to_string());
        let mime = match ext.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        };
        use base64::{engine::general_purpose::STANDARD, Engine as _};
        Some(format!("data:{};base64,{}", mime, STANDARD.encode(&bytes)))
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_profiles(state: State<AppState>) -> ProfilesPayload {
    if let Ok(layout) = state.layout.lock() {
        ProfilesPayload {
            profiles: layout.profiles.clone(),
            active_profile_id: layout.active_profile_id.clone(),
        }
    } else {
        ProfilesPayload {
            profiles: vec![],
            active_profile_id: None,
        }
    }
}

#[tauri::command]
fn save_current_as_profile(
    name: String,
    state: State<AppState>,
) -> Result<ProfilesPayload, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Zadej název profilu".to_string());
    }
    let resp = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        let id = format!("prof-{}", &Uuid::new_v4().to_string()[..8]);
        let panels_copy = layout.panels.clone();
        let s = layout.settings.clone();
        layout.profiles.push(LayoutProfile {
            id: id.clone(),
            name: trimmed.to_string(),
            panels: panels_copy,
            grid_columns: Some(s.grid_columns),
            grid_rows: Some(s.grid_rows),
            grid_gap: Some(s.grid_gap),
            grid_margin: Some(s.grid_margin),
        });
        layout.active_profile_id = Some(id);
        ProfilesPayload {
            profiles: layout.profiles.clone(),
            active_profile_id: layout.active_profile_id.clone(),
        }
    };
    state.flush_now();
    Ok(resp)
}

#[tauri::command]
fn overwrite_profile(
    profile_id: String,
    state: State<AppState>,
) -> Result<ProfilesPayload, String> {
    let resp = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        let panels_copy = layout.panels.clone();
        let s = layout.settings.clone();

        let target = layout
            .profiles
            .iter_mut()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| "Profil nenalezen".to_string())?;

        target.panels = panels_copy;
        target.grid_columns = Some(s.grid_columns);
        target.grid_rows = Some(s.grid_rows);
        target.grid_gap = Some(s.grid_gap);
        target.grid_margin = Some(s.grid_margin);
        layout.active_profile_id = Some(profile_id);

        ProfilesPayload {
            profiles: layout.profiles.clone(),
            active_profile_id: layout.active_profile_id.clone(),
        }
    };
    state.flush_now();
    Ok(resp)
}

#[tauri::command]
async fn apply_profile(
    profile_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ProfilesPayload, String> {
    let (new_panels, settings_payload, resp) = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        let target = layout
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .cloned()
            .ok_or_else(|| "Profil nenalezen".to_string())?;

        // Restore profile's saved grid settings if present
        if let Some(c) = target.grid_columns {
            layout.settings.grid_columns = c;
        }
        if let Some(r) = target.grid_rows {
            layout.settings.grid_rows = r;
        }
        if let Some(g) = target.grid_gap {
            layout.settings.grid_gap = g;
        }
        if let Some(m) = target.grid_margin {
            layout.settings.grid_margin = m;
        }

        layout.panels = target.panels.clone();
        layout.active_profile_id = Some(profile_id);
        state.mark_dirty();

        let new_watchers = setup_folder_watchers(&app, &layout);
        if let Ok(mut guard) = state.watchers.lock() {
            *guard = new_watchers;
        }

        (
            layout.panels.clone(),
            AppSettingsPayload {
                settings: layout.settings.clone(),
                hide_native_icons: layout.hide_native_icons,
            },
            ProfilesPayload {
                profiles: layout.profiles.clone(),
                active_profile_id: layout.active_profile_id.clone(),
            },
        )
    };

    emit_canvas_panels(&app, &new_panels);
    let _ = app.emit("settings-updated", &settings_payload);
    let _ = app.emit("panel-updated", "all");
    Ok(resp)
}

#[tauri::command]
fn delete_profile(
    profile_id: String,
    state: State<AppState>,
) -> Result<ProfilesPayload, String> {
    let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
    layout.profiles.retain(|p| p.id != profile_id);
    if layout.active_profile_id.as_deref() == Some(&profile_id) {
        layout.active_profile_id = layout.profiles.first().map(|p| p.id.clone());
    }
    state.mark_dirty();
    Ok(ProfilesPayload {
        profiles: layout.profiles.clone(),
        active_profile_id: layout.active_profile_id.clone(),
    })
}

#[tauri::command]
fn get_app_settings(state: State<AppState>) -> AppSettingsPayload {
    if let Ok(layout) = state.layout.lock() {
        AppSettingsPayload {
            settings: layout.settings.clone(),
            hide_native_icons: layout.hide_native_icons,
        }
    } else {
        AppSettingsPayload {
            settings: AppearanceSettings::default(),
            hide_native_icons: false,
        }
    }
}

#[tauri::command]
async fn preview_appearance_cmd(
    settings: AppearanceSettings,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.settings.theme = settings.theme.clone();
        layout.settings.custom_fill_mode = settings.custom_fill_mode.clone();
        layout.settings.custom_color_1 = settings.custom_color_1.clone();
        layout.settings.custom_color_2 = settings.custom_color_2.clone();
        layout.settings.custom_gradient_angle = settings.custom_gradient_angle;
        layout.settings.custom_text_mode = settings.custom_text_mode.clone();
        layout.settings.opacity = settings.opacity;
        layout.settings.corner_radius = settings.corner_radius;
        layout.settings.icon_size = settings.icon_size;
        layout.settings.accent_color = settings.accent_color.clone();
        layout.settings.show_accent_dot = settings.show_accent_dot;
        layout.settings.blur_enabled = false;
        layout.settings.border_style = settings.border_style.clone();
        layout.settings.font_scale = settings.font_scale.clone();
        layout.settings.grid_density = settings.grid_density.clone();
        layout.settings.header_style = settings.header_style.clone();
        layout.settings.show_battery_in_monitor = settings.show_battery_in_monitor;
        state.mark_dirty();
    }

    let settings_json = serde_json::to_string(&settings).unwrap_or_default();
    let eval_js = format!(
        "if (window.__applyDesktopSettings) {{ window.__applyDesktopSettings({}); }}",
        settings_json
    );

    if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
        let _ = canvas.eval(&eval_js);
    }
    let _ = app.emit("settings-preview", &settings);
    Ok(())
}

#[tauri::command]
async fn update_app_settings(
    payload: AppSettingsPayload,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let (autostart_changed, grid_changed, taskbar_changed) = {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        let prev_autostart = layout.settings.start_with_windows;
        let prev_hide_native = layout.hide_native_icons;
        let prev_taskbar = layout.settings.taskbar_padding;
        let prev_grid = (
            layout.settings.grid_snap_enabled,
            layout.settings.grid_columns,
            layout.settings.grid_rows,
            layout.settings.grid_gap,
            layout.settings.grid_margin,
        );

        layout.settings = payload.settings.clone();
        layout.hide_native_icons = payload.hide_native_icons;

        if prev_hide_native != payload.hide_native_icons {
            win32_desktop::set_native_desktop_icons_visible(!payload.hide_native_icons);
        }

        let new_grid = (
            payload.settings.grid_snap_enabled,
            payload.settings.grid_columns,
            payload.settings.grid_rows,
            payload.settings.grid_gap,
            payload.settings.grid_margin,
        );

        (
            prev_autostart != payload.settings.start_with_windows,
            prev_grid != new_grid && payload.settings.grid_snap_enabled,
            prev_taskbar != payload.settings.taskbar_padding,
        )
    };

    // Flush settings to disk immediately so they are never lost
    state.flush_now();

    if autostart_changed {
        let enabled = payload.settings.start_with_windows;
        tauri::async_runtime::spawn_blocking(move || {
            let _ = win32_desktop::set_start_with_windows(enabled);
        });
    }

    if taskbar_changed {
        sync_canvas_window_bounds(&app, payload.settings.taskbar_padding);
    }

    let settings_json = serde_json::to_string(&payload.settings).unwrap_or_default();
    let eval_js = format!(
        "if (window.__applyDesktopSettings) {{ window.__applyDesktopSettings({}); }}",
        settings_json
    );

    if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
        #[cfg(windows)]
        if let Ok(hwnd) = canvas.hwnd() {
            win32_desktop::apply_panel_backdrop(
                hwnd.0,
                &payload.settings.theme,
                payload.settings.opacity,
                payload.settings.blur_enabled,
                payload.settings.corner_radius,
            );
        }
        let _ = canvas.eval(&eval_js);
        let _ = canvas.emit("settings-updated", &payload);
    }

    if grid_changed {
        snap_all_panels_to_grid(&app);
    }

    let _ = app.emit("settings-updated", &payload);
    Ok(())
}

#[tauri::command]
async fn snap_all_to_grid_cmd(app: AppHandle) -> Result<(), String> {
    snap_all_panels_to_grid(&app);
    Ok(())
}

fn snap_all_panels_to_grid(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };

    let settings = match state.layout.lock() {
        Ok(l) => l.settings.clone(),
        Err(_) => return,
    };

    let (wx, wy, ww, wh) = get_logical_work_area(app, settings.taskbar_padding);
    let metrics = GridMetrics::from_work_area(wx, wy, ww, wh, &settings);

    let panels_snapshot = {
        let Ok(mut layout) = state.layout.lock() else {
            return;
        };
        let u = metrics.resolve_collisions(&mut layout.panels, None);
        if !u.is_empty() {
            state.mark_dirty();
        }
        layout.panels.clone()
    };

    emit_canvas_panels(app, &panels_snapshot);
}

#[tauri::command]
async fn get_favorites_dock_resolved(
    state: State<'_, AppState>,
) -> Result<ResolvedFavoritesDock, String> {
    let raw = state
        .layout
        .lock()
        .map(|l| l.favorites_dock.clone())
        .unwrap_or_default();

    tauri::async_runtime::spawn_blocking(move || {
        let pinned_apps = entries_from_paths(&raw.pinned_apps);
        let folders = raw
            .folders
            .into_iter()
            .map(|f| ResolvedAppFolder {
                id: f.id,
                name: f.name,
                apps: entries_from_paths(&f.paths),
            })
            .collect();
        ResolvedFavoritesDock {
            pinned_apps,
            folders,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_favorites_dock(
    data: FavoritesDockData,
    app: AppHandle,
    state: State<AppState>,
) -> Result<(), String> {
    {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.favorites_dock = data;
        state.mark_dirty();
    }
    let _ = app.emit("favorites-updated", true);
    Ok(())
}

#[tauri::command]
async fn discover_installed_apps_cmd() -> Result<Vec<FileEntry>, String> {
    tauri::async_runtime::spawn_blocking(discover_installed_apps)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn enter_desktop_peek_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if state.peek_mode.swap(true, Ordering::AcqRel) {
        return Ok(());
    }

    {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.hide_native_icons = false;
        state.mark_dirty();
    }

    state
        .canvas_interactive_override
        .store(false, Ordering::Release);

    // Reveal ONLY the desktop icons (SysListView32) — wallpaper stays 100% untouched!
    win32_desktop::set_native_desktop_icons_visible(true);

    if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
        let _ = canvas.emit("peek-mode-changed", true);
        let _ = canvas.emit("panels-paused", true);
    }

    win32_desktop::trim_process_memory();
    Ok(())
}

fn exit_desktop_peek_inner(app: &AppHandle) -> Result<(), String> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    if !state.peek_mode.swap(false, Ordering::AcqRel) {
        return Ok(());
    }

    {
        let mut layout = state.layout.lock().map_err(|_| "Lock error".to_string())?;
        layout.hide_native_icons = true;
        layout.panels_visible = true;
        state.mark_dirty();
    }

    // Hide ONLY the desktop icons (SysListView32) — wallpaper stays 100% untouched!
    win32_desktop::set_native_desktop_icons_visible(false);

    if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
        #[cfg(windows)]
        if let Ok(hwnd) = canvas.hwnd() {
            win32_desktop::show_window_no_activate(hwnd.0);
        }
        #[cfg(not(windows))]
        let _ = canvas.show();
        let _ = canvas.emit("panels-paused", false);
        let _ = canvas.emit("peek-mode-changed", false);
    }

    Ok(())
}

#[tauri::command]
async fn exit_desktop_peek_cmd(app: AppHandle) -> Result<(), String> {
    exit_desktop_peek_inner(&app)
}

#[tauri::command]
async fn open_settings_cmd(app: AppHandle) -> Result<(), String> {
    open_settings_window(&app)
}

#[tauri::command]
async fn auto_organize_desktop_cmd(app: AppHandle) -> Result<(), String> {
    let categorized = tauri::async_runtime::spawn_blocking(scan_and_categorize_desktop)
        .await
        .map_err(|e| e.to_string())?;

    let panels_snapshot = if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut layout) = state.layout.lock() {
            for panel in &mut layout.panels {
                match panel.id.as_str() {
                    "programs" => panel.items = categorized.programs.clone(),
                    "folders" => panel.items = categorized.folders.clone(),
                    "documents" => panel.items = categorized.documents.clone(),
                    _ => {}
                }
            }
            state.mark_dirty();
            Some(layout.panels.clone())
        } else {
            None
        }
    } else {
        None
    };
    if let Some(panels) = panels_snapshot {
        emit_canvas_panels(&app, &panels);
    }
    let _ = app.emit("panel-updated", "all");
    Ok(())
}

fn open_settings_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(
        app,
        "settings",
        WebviewUrl::App("index.html?view=settings".into()),
    )
    .title("DesktopOrganizer — Nastavení")
    .inner_size(880.0, 650.0)
    .min_inner_size(720.0, 540.0)
    .center()
    .decorations(false)
    .transparent(false)
    .shadow(true)
    .resizable(true)
    .build()
    .map_err(|e| format!("Chyba otevření nastavení: {}", e))?;

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        win32_desktop::configure_settings_window(hwnd.0);
    }

    win.on_window_event(|event| {
        if matches!(event, WindowEvent::Destroyed) {
            win32_desktop::trim_process_memory();
        }
    });

    let _ = win.set_focus();
    Ok(())
}

#[tauri::command]
fn auto_arrange_windows(app: AppHandle) -> Result<(), String> {
    auto_arrange_panels(&app);
    Ok(())
}

#[tauri::command]
async fn create_panel_cmd(kind: PanelKind, app: AppHandle) -> Result<(), String> {
    create_new_panel(&app, kind)
}

fn widget_preferred_height(kind: &PanelKind) -> f64 {
    match kind {
        PanelKind::ClockWeather => 150.0,
        PanelKind::Battery => 118.0,
        PanelKind::QuickDock => 128.0,
        PanelKind::MediaControl => 158.0,
        PanelKind::PomodoroTimer => 210.0,
        PanelKind::SystemMonitor => 240.0,
        PanelKind::RecentItems => 260.0,
        PanelKind::ClipboardHistory => 260.0,
        PanelKind::StickyNotes => 280.0,
        PanelKind::CalendarTasks => 360.0,
        PanelKind::SchoolSchedule => 370.0,
        _ => 220.0,
    }
}

fn auto_arrange_panels(app: &AppHandle) {
    let settings = app
        .try_state::<AppState>()
        .and_then(|s| s.layout.lock().ok().map(|l| l.settings.clone()))
        .unwrap_or_default();

    let (wx, wy, ww, wh) = get_logical_work_area(app, settings.taskbar_padding);

    let Some(state) = app.try_state::<AppState>() else {
        return;
    };

    // If smartphone-style fixed Grid Snap is enabled, pack all panels directly onto the grid cells
    // with smooth simultaneous animation and zero overlap!
    if settings.grid_snap_enabled {
        let metrics = GridMetrics::from_work_area(wx, wy, ww, wh, &settings);
        let panels_snapshot = {
            let Ok(mut layout) = state.layout.lock() else {
                return;
            };
            metrics.auto_pack_panels(&mut layout.panels);
            state.mark_dirty();
            layout.panels.clone()
        };

        emit_canvas_panels(app, &panels_snapshot);
        return;
    }

    let margin = (ww * 0.012).clamp(12.0, 22.0).round();
    let gap = (wh * 0.014).clamp(10.0, 16.0).round();

    let left = wx + margin;
    let top = wy + margin;
    let right = wx + ww - margin;
    let usable_w = (right - left).max(400.0);
    let usable_h = (wh - 2.0 * margin).max(300.0);

    let updated_panels: Vec<PanelConfig> = {
        let Ok(mut layout) = state.layout.lock() else {
            return;
        };

        let container_idxs: Vec<usize> = layout
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                matches!(p.kind, PanelKind::IconContainer | PanelKind::FolderPortal)
            })
            .map(|(i, _)| i)
            .collect();

        let widget_idxs: Vec<usize> = layout
            .panels
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                !matches!(p.kind, PanelKind::IconContainer | PanelKind::FolderPortal)
            })
            .map(|(i, _)| i)
            .collect();

        let mut widget_columns: Vec<Vec<usize>> = Vec::new();
        if !widget_idxs.is_empty() {
            let mut cur_col = Vec::new();
            let mut cur_h = 0.0;
            for &idx in &widget_idxs {
                let pref = widget_preferred_height(&layout.panels[idx].kind);
                let add_h = if cur_col.is_empty() { pref } else { pref + gap };
                if !cur_col.is_empty() && cur_h + add_h > usable_h {
                    widget_columns.push(cur_col);
                    cur_col = vec![idx];
                    cur_h = pref;
                } else {
                    cur_col.push(idx);
                    cur_h += add_h;
                }
            }
            if !cur_col.is_empty() {
                widget_columns.push(cur_col);
            }
        }

        let container_cols = if container_idxs.is_empty() {
            0
        } else {
            ((container_idxs.len() + 3) / 4).max(1)
        };
        let widget_cols = widget_columns.len();

        let mut container_w = if container_cols > 0 {
            (usable_w * 0.29).clamp(270.0, 520.0).round()
        } else {
            0.0
        };
        let mut widget_w = if widget_cols > 0 {
            (usable_w * 0.20).clamp(240.0, 330.0).round()
        } else {
            0.0
        };

        let total_cols = container_cols + widget_cols;
        let total_gaps = if total_cols > 1 {
            (total_cols - 1) as f64 * gap
        } else {
            0.0
        };
        let needed_w =
            container_cols as f64 * container_w + widget_cols as f64 * widget_w + total_gaps;
        if needed_w > usable_w && needed_w > 0.0 {
            let ratio = ((usable_w - total_gaps).max(200.0))
                / (container_cols as f64 * container_w + widget_cols as f64 * widget_w).max(1.0);
            container_w = (container_w * ratio).floor().max(210.0);
            widget_w = (widget_w * ratio).floor().max(195.0);
        }

        let mut leftmost_x = right;
        if container_cols > 0 {
            let per_col = (container_idxs.len() + container_cols - 1) / container_cols;
            for col in 0..container_cols {
                let start = col * per_col;
                let end = (start + per_col).min(container_idxs.len());
                if start >= end {
                    break;
                }
                let slice = &container_idxs[start..end];
                let col_x = (right - (col as f64 + 1.0) * container_w - col as f64 * gap)
                    .max(left)
                    .round();
                leftmost_x = col_x;

                let weights: Vec<f64> = slice
                    .iter()
                    .map(|&idx| {
                        let p = &layout.panels[idx];
                        match p.kind {
                            PanelKind::FolderPortal => 1.25,
                            PanelKind::IconContainer if p.items.len() > 6 => 1.15,
                            _ => 0.95,
                        }
                    })
                    .collect();
                let total_weight: f64 = weights.iter().sum();
                let avail_h = (usable_h - (slice.len().saturating_sub(1)) as f64 * gap).max(120.0);

                let mut cur_y = top;
                for (i, &idx) in slice.iter().enumerate() {
                    let h = if i + 1 == slice.len() {
                        (top + usable_h - cur_y).max(110.0).round()
                    } else {
                        (avail_h * (weights[i] / total_weight)).max(110.0).round()
                    };

                    let p = &mut layout.panels[idx];
                    p.x = col_x;
                    p.y = cur_y;
                    p.width = container_w;
                    p.height = h;
                    p.collapsed = false;
                    cur_y += h + gap;
                }
            }
        }

        for (wcol_i, col_slice) in widget_columns.iter().enumerate() {
            let col_x = if container_cols > 0 {
                (leftmost_x - (wcol_i as f64 + 1.0) * (widget_w + gap))
                    .max(left)
                    .round()
            } else {
                (right - (wcol_i as f64 + 1.0) * widget_w - wcol_i as f64 * gap)
                    .max(left)
                    .round()
            };

            let preferred: Vec<f64> = col_slice
                .iter()
                .map(|&idx| widget_preferred_height(&layout.panels[idx].kind))
                .collect();
            let pref_sum: f64 = preferred.iter().sum();
            let total_gap = (col_slice.len().saturating_sub(1)) as f64 * gap;
            let height_scale = if pref_sum + total_gap > usable_h {
                ((usable_h - total_gap).max(160.0)) / pref_sum.max(1.0)
            } else {
                1.0
            };

            let mut cur_y = top;
            for (i, &idx) in col_slice.iter().enumerate() {
                let h = (preferred[i] * height_scale).max(105.0).round();
                let p = &mut layout.panels[idx];
                p.x = col_x;
                p.y = cur_y;
                p.width = widget_w;
                p.height = h;
                p.collapsed = false;
                cur_y += h + gap;
            }
        }

        state.mark_dirty();
        layout.panels.clone()
    };

    emit_canvas_panels(app, &updated_panels);
}

fn create_new_panel(app: &AppHandle, kind: PanelKind) -> Result<(), String> {
    let id = format!("panel-{}", &Uuid::new_v4().to_string()[..8]);
    let mut panel = store::default_panel_for_kind(kind, id.clone());

    let mut panels_snapshot: Option<Vec<PanelConfig>> = None;
    if let Some(state) = app.try_state::<AppState>() {
        let new_watchers = {
            if let Ok(mut layout) = state.layout.lock() {
                let (wx, wy, ww, wh) =
                    get_logical_work_area(app, layout.settings.taskbar_padding);
                let offset = ((layout.panels.len() % 6) as f64) * 28.0;
                panel.x = (wx + 60.0 + offset).min((wx + ww - panel.width - 16.0).max(wx + 16.0));
                panel.y = (wy + 60.0 + offset).min((wy + wh - panel.height - 16.0).max(wy + 16.0));
                layout.panels.push(panel);

                if layout.settings.grid_snap_enabled {
                    let metrics = GridMetrics::from_work_area(wx, wy, ww, wh, &layout.settings);
                    let _ = metrics.place_new_panel(&mut layout.panels, &id);
                }

                state.mark_dirty();
                panels_snapshot = Some(layout.panels.clone());
                Some(setup_folder_watchers(app, &layout))
            } else {
                None
            }
        };
        if let Some(w) = new_watchers {
            if let Ok(mut guard) = state.watchers.lock() {
                *guard = w;
            }
        }
    }

    if let Some(panels) = panels_snapshot {
        emit_canvas_panels(app, &panels);
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Level 1 RAM optimization: consolidate WebView2 renderers & disable unused Chromium services
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", WEBVIEW2_LOW_MEM_ARGS);
    }

    let mut initial_layout = store::load_or_create_layout();
    initial_layout.settings.start_with_windows = win32_desktop::is_start_with_windows_enabled();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            layout: Mutex::new(initial_layout.clone()),
            watchers: Mutex::new(Vec::new()),
            dirty: AtomicBool::new(false),
            peek_mode: AtomicBool::new(false),
            canvas_interactive_override: AtomicBool::new(false),
        })
        .setup(move |app| {
            let handle = app.handle().clone();

            let open_settings =
                MenuItem::with_id(&handle, "open_settings", "Nastavení...", true, None::<&str>)?;
            let toggle_panels = MenuItem::with_id(
                &handle,
                "toggle_panels",
                "Skrýt / Zobrazit plochu",
                true,
                None::<&str>,
            )?;
            let sep = PredefinedMenuItem::separator(&handle)?;
            let quit = MenuItem::with_id(
                &handle,
                "quit",
                "Ukončit DesktopOrganizer",
                true,
                None::<&str>,
            )?;

            let menu = Menu::with_items(&handle, &[&open_settings, &toggle_panels, &sep, &quit])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("DesktopOrganizer")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open_settings" => {
                        let _ = open_settings_window(app);
                    }
                    "toggle_panels" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            if state.peek_mode.load(Ordering::Acquire) {
                                let app_clone = app.clone();
                                tauri::async_runtime::spawn(async move {
                                    let _ = exit_desktop_peek_inner(&app_clone);
                                });
                            } else if let Ok(mut layout) = state.layout.lock() {
                                layout.panels_visible = !layout.panels_visible;
                                let visible = layout.panels_visible;
                                if let Some(canvas) = app.get_webview_window(CANVAS_LABEL) {
                                    #[cfg(windows)]
                                    if let Ok(hwnd) = canvas.hwnd() {
                                        if visible {
                                            win32_desktop::show_window_no_activate(hwnd.0);
                                        } else {
                                            win32_desktop::hide_window_no_activate(hwnd.0);
                                        }
                                    }
                                    #[cfg(not(windows))]
                                    {
                                        if visible {
                                            let _ = canvas.show();
                                        } else {
                                            let _ = canvas.hide();
                                        }
                                    }
                                    let _ = canvas.emit("panels-paused", !visible);
                                }
                                if !visible {
                                    win32_desktop::trim_process_memory();
                                }
                                state.mark_dirty();
                            }
                        }
                    }
                    "quit" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            state.flush_now();
                        }
                        win32_desktop::set_native_desktop_icons_visible(true);
                        app.exit(0);
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            if initial_layout.hide_native_icons {
                win32_desktop::set_native_desktop_icons_visible(false);
            }

            // Spawn the SINGLE desktop canvas window hosting all panels (~1 renderer process total!)
            let _ = spawn_desktop_canvas_window(&handle);

            let watchers = setup_folder_watchers(&handle, &initial_layout);
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut guard) = state.watchers.lock() {
                    *guard = watchers;
                }
            }

            start_debounced_saver(handle.clone());
            start_canvas_hit_test_worker(handle.clone());
            start_clipboard_watcher(handle);

            // Trim startup buffers once the canvas finishes hydrating
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(6));
                win32_desktop::trim_process_memory();
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_canvas_state,
            set_canvas_interactive_cmd,
            commit_panel_bounds_cmd,
            get_all_panels,
            get_panel_config,
            get_panel_files,
            update_panel_config,
            add_paths_to_panel,
            remove_path_from_panel,
            delete_panel,
            toggle_widget_cmd,
            open_file_path,
            reveal_file_path,
            get_tasks,
            save_tasks,
            get_notes_state,
            save_notes_state,
            get_clipboard_history,
            copy_clipboard_item,
            toggle_pin_clipboard,
            delete_clipboard_item,
            clear_clipboard_history,
            get_system_stats,
            get_battery_stat,
            get_recent_items,
            get_media_info,
            media_action,
            open_media_source_cmd,
            run_quick_action_cmd,
            get_weather,
            get_calendar_events,
            upload_schedule_image_cmd,
            clear_schedule_image_cmd,
            get_schedule_image_data_url,
            get_profiles,
            save_current_as_profile,
            overwrite_profile,
            apply_profile,
            delete_profile,
            get_app_settings,
            preview_appearance_cmd,
            update_app_settings,
            open_settings_cmd,
            enter_desktop_peek_cmd,
            exit_desktop_peek_cmd,
            auto_arrange_windows,
            snap_all_to_grid_cmd,
            get_favorites_dock_resolved,
            save_favorites_dock,
            discover_installed_apps_cmd,
            auto_organize_desktop_cmd,
            create_panel_cmd
        ])
        .run(tauri::generate_context!())
        .expect("error while running DesktopOrganizer");
}
