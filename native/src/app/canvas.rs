use crate::app::drop_target::{CanvasDropTarget, FileDropPayload, WM_APP_FILES_DROPPED};
use crate::app::state::{BgEvent, RuntimeState, WM_APP_BG_EVENT};
use crate::app::tray::{
    TrayIcon, CMD_TRAY_AUTO_PACK, CMD_TRAY_PEEK, CMD_TRAY_QUIT, CMD_TRAY_SETTINGS,
    CMD_TRAY_TOGGLE_VISIBLE, WM_TRAY_ICON,
};
use crate::core::{
    clipboard::write_clipboard_text,
    files::{downloads_directory, scan_and_categorize_desktop},
    grid::GridMetrics,
    media::{open_media_source, MediaCmd},
    models::{LayoutProfile, PanelConfig, PanelKind, ReminderItem, TaskItem},
    quick_actions::run_quick_action,
    store::default_panel_for_kind,
    win32_desktop::{
        configure_desktop_canvas_window, get_autohide_taskbar_intrusion_px, get_cursor_pos_px,
        get_primary_work_area_px, get_window_scale, hide_window_no_activate,
        is_canvas_stranded_above_apps, is_cursor_in_taskbar_zone, open_path_with_shell,
        pick_color_dialog, pick_path_dialog,
        pin_canvas_to_bottom, reveal_in_explorer, set_native_desktop_icons_visible,
        set_start_with_windows, set_window_click_through, show_window_no_activate,
        trim_process_memory,
    },
};
use crate::render::{
    d2d::{FontWeight, GraphicsEngine, RectF, TextAlign, VAlign},
    lucide_data::LucideIcon,
    theme::{format_hex_color, hsl_to_rgb, parse_hex_color, rgb_to_hsl, ResolvedTheme, Rgba},
};
use crate::ui::{
    hit::{HitAction, HitList},
    panel_chrome::{draw_panel_chrome, HEADER_HEIGHT},
    settings::{
        handle_settings_window_msg, set_settings_wndproc_callback, ColorSlot, SettingsAction,
        SettingsTextField, SettingsWindow,
    },
    text_input::{ActiveInput, InputTarget},
    widgets::draw_widget_body,
};
use chrono::Local;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use uuid::Uuid;
use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::DirectComposition::{IDCompositionSurface, IDCompositionTarget, IDCompositionVisual},
        System::{
            LibraryLoader::GetModuleHandleW,
            Ole::{OleInitialize, RegisterDragDrop, RevokeDragDrop},
        },
        UI::{
            Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer,
                LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor,
                SetForegroundWindow, SetTimer, SetWindowPos, TranslateMessage, CS_DBLCLKS,
                EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_SWITCHEND,
                HWND_BOTTOM, IDC_ARROW, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
                MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                WINDOWPOS, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_ACTIVATE, WM_APP,
                WM_CHAR, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_KEYDOWN, WM_LBUTTONDBLCLK,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
                WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSEXW,
                WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
};

const CANVAS_CLASS: windows::core::PCWSTR = w!("DesktopOrganizerNativeCanvas");
const TIMER_TICK_ID: usize = 1;
const TIMER_ANIM_ID: usize = 2;
const WM_APP_ENSURE_BOTTOM: u32 = WM_APP + 13;
const WM_APP_TASKBAR_CHANGED: u32 = WM_APP + 14;

static CANVAS_HWND_GLOBAL: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

unsafe extern "system" fn win_event_zorder_hook(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    let raw = CANVAS_HWND_GLOBAL.load(std::sync::atomic::Ordering::Relaxed);
    if raw != 0 {
        let canvas = HWND(raw as *mut std::ffi::c_void);
        if is_canvas_stranded_above_apps(canvas) {
            pin_canvas_to_bottom(canvas);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResizeEdge {
    N,
    S,
    E,
    W,
    NE,
    NW,
    SE,
    SW,
}

#[derive(Debug, Clone)]
struct DragState {
    panel_id: String,
    edge: Option<ResizeEdge>, // None = moving header, Some = resizing edge
    start_mouse_x: f64,
    start_mouse_y: f64,
    orig_x: f64,
    orig_y: f64,
    orig_w: f64,
    orig_h: f64,
}

struct PanelVisualEntry {
    visual: IDCompositionVisual,
    surface: IDCompositionSurface,
    surf_w: u32,
    surf_h: u32,
    hits: HitList,
    anim_x: f64,
    anim_y: f64,
}

struct OverlaySurface {
    visual: IDCompositionVisual,
    surface: IDCompositionSurface,
    surf_w: u32,
    surf_h: u32,
}

#[derive(Debug, Clone)]
enum PendingModal {
    TrayMenu { hwnd: HWND, visible: bool, peek: bool },
    PickPortalFolder(String),
    PickContainerFile(String),
    PickFavoritesApp(String),
    PickScheduleImage,
    CreateFolderPortal,
    PickColor(ColorSlot),
}

pub struct DesktopApp {
    hwnd: HWND,
    gfx: GraphicsEngine,
    _target: IDCompositionTarget,
    root_visual: IDCompositionVisual,
    _tray: TrayIcon,
    state: RuntimeState,
    drop_rx: Receiver<FileDropPayload>,

    work_x: f64,
    work_y: f64,
    work_w: f64,
    work_h: f64,
    scale: f64,

    panel_visuals: HashMap<String, PanelVisualEntry>,
    grid_overlay: Option<OverlaySurface>,
    peek_pill: Option<OverlaySurface>,
    peek_mode: bool,
    peek_progress: f32, // 0.0 = normal, 1.0 = slid off edges
    peek_anim_active: bool,
    peek_anim_start: Instant,
    peek_anim_from: f32,
    peek_anim_to: f32,

    // Reactive auto-hide taskbar dodge (zero-redraw DirectComposition GPU offset!)
    taskbar_edge: u32,
    taskbar_intrusion_cur: f64,
    taskbar_anim_active: bool,
    taskbar_anim_start: Instant,
    taskbar_anim_from: f64,
    taskbar_anim_to: f64,

    hovered_panel: Option<String>,
    hovered_local: Option<(f32, f32)>,
    drag: Option<DragState>,
    last_clock_minute: u32,
    tick_counter: u32,
    pending_modal: Option<PendingModal>,

    settings_win: Option<SettingsWindow>,
}

thread_local! {
    static APP_CELL: RefCell<Option<Box<DesktopApp>>> = const { RefCell::new(None) };
}

pub fn run_native_app() -> Result<(), String> {
    unsafe {
        let _ = OleInitialize(None);
    }

    set_settings_wndproc_callback(settings_bridge_proc);

    let hinst = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfnWndProc: Some(canvas_wnd_proc),
        hInstance: hinst.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() },
        lpszClassName: CANVAS_CLASS,
        ..Default::default()
    };
    unsafe {
        RegisterClassExW(&wc);
    }

    let state = RuntimeState::new();
    let init_scale = 1.0;
    let (wx_px, wy_px, ww_px, wh_px) =
        get_primary_work_area_px(init_scale, state.layout.settings.taskbar_padding);

    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CANVAS_CLASS,
            w!("DesktopOrganizer Native Canvas"),
            WS_POPUP,
            wx_px as i32,
            wy_px as i32,
            ww_px as i32,
            wh_px as i32,
            None,
            None,
            hinst,
            None,
        )
        .map_err(|e| format!("CreateWindowExW(Canvas) failed: {}", e))?
    };

    configure_desktop_canvas_window(hwnd);
    let scale = get_window_scale(hwnd);
    let (wx_px, wy_px, ww_px, wh_px) =
        get_primary_work_area_px(scale, state.layout.settings.taskbar_padding);
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            wx_px as i32,
            wy_px as i32,
            ww_px as i32,
            wh_px as i32,
            SWP_NOACTIVATE,
        );
    }

    let gfx = GraphicsEngine::new()?;
    let target = gfx.create_target_for_hwnd(hwnd)?;
    let root_visual = gfx.create_visual()?;
    unsafe {
        let _ = target.SetRoot(&root_visual);
    }

    let tray = TrayIcon::add(hwnd);
    let (drop_tx, drop_rx) = mpsc::channel();
    let drop_target: windows::Win32::System::Ole::IDropTarget =
        CanvasDropTarget::new(hwnd, drop_tx).into();
    unsafe {
        let _ = RegisterDragDrop(hwnd, &drop_target);
    }

    let mut app = Box::new(DesktopApp {
        hwnd,
        gfx,
        _target: target,
        root_visual,
        _tray: tray,
        state,
        drop_rx,
        work_x: wx_px / scale,
        work_y: wy_px / scale,
        work_w: ww_px / scale,
        work_h: wh_px / scale,
        scale,
        panel_visuals: HashMap::new(),
        grid_overlay: None,
        peek_pill: None,
        peek_mode: false,
        peek_progress: 0.0,
        peek_anim_active: false,
        peek_anim_start: Instant::now(),
        peek_anim_from: 0.0,
        peek_anim_to: 0.0,
        taskbar_edge: 3, // ABE_BOTTOM
        taskbar_intrusion_cur: 0.0,
        taskbar_anim_active: false,
        taskbar_anim_start: Instant::now(),
        taskbar_anim_from: 0.0,
        taskbar_anim_to: 0.0,
        hovered_panel: None,
        hovered_local: None,
        drag: None,
        last_clock_minute: 99,
        tick_counter: 0,
        pending_modal: None,
        settings_win: None,
    });

    // Apply initial native icon visibility preference
    if app.state.layout.hide_native_icons && app.state.layout.panels_visible {
        set_native_desktop_icons_visible(false);
    }

    app.state.start_background_workers(hwnd);
    app.sync_all_panels();
    app.sync_hit_snapshot();

    if app.state.layout.panels_visible {
        show_window_no_activate(hwnd);
    } else {
        hide_window_no_activate(hwnd);
    }

    // Start ultra-lightweight click-through cursor + Z-order safety-net worker
    CANVAS_HWND_GLOBAL.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    let hook_fg = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_zorder_hook),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    let hook_sw = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_SWITCHEND,
            EVENT_SYSTEM_SWITCHEND,
            None,
            Some(win_event_zorder_hook),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    let hook_min = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_MINIMIZEEND,
            EVENT_SYSTEM_MINIMIZEEND,
            None,
            Some(win_event_zorder_hook),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    start_click_through_worker(hwnd, app.state.hit_snapshot.clone());

    // 1-second low-overhead maintenance timer (clock minute, pomodoro, debounced JSON save)
    unsafe {
        SetTimer(hwnd, TIMER_TICK_ID, 1000, None);
    }

    // Trim startup working set right after first render for minimal RAM footprint!
    trim_process_memory();

    APP_CELL.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });

    // Standard zero-CPU-idle Win32 message loop
    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if !hook_fg.is_invalid() { let _ = UnhookWinEvent(hook_fg); }
        if !hook_sw.is_invalid() { let _ = UnhookWinEvent(hook_sw); }
        if !hook_min.is_invalid() { let _ = UnhookWinEvent(hook_min); }
        let _ = RevokeDragDrop(hwnd);
    }

    APP_CELL.with(|cell| {
        if let Some(mut app) = cell.borrow_mut().take() {
            app.state.flush_if_due(true);
            set_native_desktop_icons_visible(true);
        }
    });

    Ok(())
}

fn start_click_through_worker(
    hwnd: HWND,
    snapshot: std::sync::Arc<std::sync::Mutex<crate::app::state::HitSnapshot>>,
) {
    let hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut last_ct: Option<bool> = None;
        let mut zorder_tick: u32 = 0;
        let mut last_tb_edge: u32 = 3;
        let mut last_tb_px: i32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(12));
            zorder_tick = zorder_tick.wrapping_add(1);
            let snap = match snapshot.lock() {
                Ok(s) => s.clone(),
                Err(_) => continue,
            };
            if !snap.panels_visible {
                if last_ct != Some(true) {
                    set_window_click_through(HWND(hwnd_raw as *mut std::ffi::c_void), true);
                    last_ct = Some(true);
                }
                std::thread::sleep(Duration::from_millis(120));
                continue;
            }

            // Reactive auto-hide taskbar detector (~12ms cadence, zero IPC to Shell_TrayWnd!)
            let (is_autohide, tb_edge, tb_intr_px) = if !snap.peek_mode {
                let (ah, edge, intr_px) = get_autohide_taskbar_intrusion_px();
                if snap.taskbar_reactive {
                    let intr_i = intr_px.round() as i32;
                    if edge != last_tb_edge || intr_i != last_tb_px {
                        last_tb_edge = edge;
                        last_tb_px = intr_i;
                        let canvas_h = HWND(hwnd_raw as *mut std::ffi::c_void);
                        unsafe {
                            let _ = PostMessageW(
                                canvas_h,
                                WM_APP_TASKBAR_CHANGED,
                                WPARAM(edge as usize),
                                LPARAM(intr_i as isize),
                            );
                        }
                    }
                } else if last_tb_px != 0 {
                    last_tb_px = 0;
                    let canvas_h = HWND(hwnd_raw as *mut std::ffi::c_void);
                    unsafe {
                        let _ = PostMessageW(
                            canvas_h,
                            WM_APP_TASKBAR_CHANGED,
                            WPARAM(edge as usize),
                            LPARAM(0),
                        );
                    }
                }
                (ah, edge, intr_px)
            } else {
                (false, last_tb_edge, 0.0)
            };

            // Safety net every ~75ms: if Win+D / Alt+Tab / Win+Tab spam left the owned canvas
            // stranded above a visible app window, immediately re-pin it to HWND_BOTTOM!
            if zorder_tick % 6 == 0 {
                let canvas_h = HWND(hwnd_raw as *mut std::ffi::c_void);
                if is_canvas_stranded_above_apps(canvas_h) {
                    unsafe {
                        let _ = PostMessageW(canvas_h, WM_APP_ENSURE_BOTTOM, WPARAM(0), LPARAM(0));
                    }
                }
            }

            let over_interactive = if snap.interactive_override {
                true
            } else if let Some((px, py)) = get_cursor_pos_px() {
                if is_autohide && is_cursor_in_taskbar_zone(px, py, tb_edge, tb_intr_px) {
                    // Always stay click-through near the auto-hide taskbar edge & over the
                    // popped-up taskbar so Windows 11 reliably wakes and clicks the taskbar!
                    false
                } else {
                    let s = snap.scale.max(1.0);
                    let lx = px as f64 / s;
                    let ly = py as f64 / s;

                    if snap.peek_mode {
                        // Top-right "Zpět na panely" floating return pill
                        let pill_x = snap.work_x + snap.work_w - 196.0;
                        let pill_y = snap.work_y + 14.0;
                        lx >= pill_x && lx <= pill_x + 182.0 && ly >= pill_y && ly <= pill_y + 42.0
                    } else {
                        snap.panel_rects.iter().any(|&(rx, ry, rw, rh)| {
                            lx >= rx - 6.0 && lx <= rx + rw + 6.0 && ly >= ry - 6.0 && ly <= ry + rh + 6.0
                        })
                    }
                }
            } else {
                false
            };

            let click_through = !over_interactive;
            if last_ct != Some(click_through) {
                set_window_click_through(HWND(hwnd_raw as *mut std::ffi::c_void), click_through);
                last_ct = Some(click_through);
            }
        }
    });
}

unsafe fn settings_bridge_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> Option<LRESULT> {
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND {
        return Some(LRESULT(1));
    }
    let mut handled = false;
    let mut modal = None;
    APP_CELL.with(|cell| {
        if let Ok(mut borrow) = cell.try_borrow_mut() {
            if let Some(app) = borrow.as_mut() {
                if app.settings_win.as_ref().map(|w| w.hwnd == hwnd).unwrap_or(false) {
                    handled = app.handle_settings_msg(msg, wparam, lparam);
                    modal = app.pending_modal.take();
                }
            }
        }
    });
    if let Some(m) = modal {
        run_pending_modal(m);
    }
    if handled {
        Some(LRESULT(0))
    } else {
        None
    }
}

unsafe extern "system" fn canvas_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Hard kernel-level lock: Desktop canvas ALWAYS stays at HWND_BOTTOM (below all normal apps,
    // above its Progman/WorkerW desktop owner) — immune to Alt+Tab, Win+Tab, Task View & clicks!
    if msg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
        let wp = &mut *(lparam.0 as *mut WINDOWPOS);
        wp.hwndInsertAfter = HWND_BOTTOM;
        wp.flags |= SWP_NOACTIVATE;
        wp.flags &= !SWP_NOZORDER;
        return LRESULT(0);
    }
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    if msg == WM_ACTIVATE {
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    let mut handled = false;
    let mut modal = None;
    APP_CELL.with(|cell| {
        if let Ok(mut borrow) = cell.try_borrow_mut() {
            if let Some(app) = borrow.as_mut() {
                if app.hwnd == hwnd {
                    handled = app.handle_canvas_msg(msg, wparam, lparam);
                    modal = app.pending_modal.take();
                }
            }
        }
    });
    if let Some(m) = modal {
        run_pending_modal(m);
    }
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// Executes modal Win32 calls (TrackPopupMenu, IFileOpenDialog) strictly OUTSIDE any RefCell borrow
/// so nested Win32 message pumps can never trigger re-entrant RefCell panics!
fn run_pending_modal(modal: PendingModal) {
    match modal {
        PendingModal::TrayMenu { hwnd, visible, peek } => {
            TrayIcon::show_context_menu(hwnd, visible, peek);
        }
        PendingModal::PickPortalFolder(panel_id) => {
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.hwnd)).unwrap_or_default());
            if let Some(dir) = pick_path_dialog(owner, true, false) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            if let Some(p) = app.state.panel_by_id_mut(&panel_id) {
                                p.folder_path = Some(dir.clone());
                                if let Some(name) = std::path::Path::new(&dir).file_name() {
                                    p.title = name.to_string_lossy().to_string();
                                }
                            }
                            app.state.mark_dirty();
                            app.state.rebuild_folder_watchers();
                            app.state.spawn_folder_scan(dir);
                            app.redraw_panel(&panel_id);
                            app.gfx.commit();
                        }
                    }
                });
            }
        }
        PendingModal::PickContainerFile(panel_id) => {
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.hwnd)).unwrap_or_default());
            if let Some(file) = pick_path_dialog(owner, false, false) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            if let Some(p) = app.state.panel_by_id_mut(&panel_id) {
                                if !p.items.contains(&file) {
                                    p.items.push(file);
                                }
                                let items = p.items.clone();
                                app.state.mark_dirty();
                                app.state.spawn_container_scan(panel_id, items);
                            }
                        }
                    }
                });
            }
        }
        PendingModal::PickFavoritesApp(panel_id) => {
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.hwnd)).unwrap_or_default());
            if let Some(path) = pick_path_dialog(owner, false, false) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            if let Some(fid) = app.state.favorites_open_folder.clone() {
                                app.execute_hit_action(&panel_id, HitAction::FavoritesAddAppToFolder(fid, path));
                            } else {
                                app.execute_hit_action(&panel_id, HitAction::FavoritesPinApp(path));
                            }
                        }
                    }
                });
            }
        }
        PendingModal::PickScheduleImage => {
            let owner = APP_CELL.with(|c| {
                c.try_borrow().ok().and_then(|b| {
                    b.as_ref().map(|a| a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or(a.hwnd))
                }).unwrap_or_default()
            });
            if let Some(img) = pick_path_dialog(owner, false, true) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            app.state.layout.settings.schedule_image_path = img;
                            app.state.layout.settings.schedule_display_mode = "image".to_string();
                            app.gfx.clear_image_cache();
                            app.state.mark_dirty();
                            app.sync_all_panels();
                            app.refresh_settings_if_open();
                        }
                    }
                });
            }
        }
        PendingModal::CreateFolderPortal => {
            let owner = APP_CELL.with(|c| {
                c.try_borrow().ok().and_then(|b| {
                    b.as_ref().map(|a| a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or(a.hwnd))
                }).unwrap_or_default()
            });
            let dir = pick_path_dialog(owner, true, false)
                .unwrap_or_else(|| downloads_directory().to_string_lossy().to_string());
            APP_CELL.with(|c| {
                if let Ok(mut b) = c.try_borrow_mut() {
                    if let Some(app) = b.as_mut() {
                        let id = format!("portal-{}", &Uuid::new_v4().to_string()[..6]);
                        let mut p = default_panel_for_kind(PanelKind::FolderPortal, id.clone());
                        if let Some(name) = std::path::Path::new(&dir).file_name() {
                            p.title = name.to_string_lossy().to_string();
                        }
                        p.folder_path = Some(dir.clone());
                        app.state.layout.panels.push(p);
                        let metrics = GridMetrics::from_work_area(
                            app.work_x, app.work_y, app.work_w, app.work_h, &app.state.layout.settings,
                        );
                        metrics.place_new_panel(&mut app.state.layout.panels, &id);
                        app.state.mark_dirty();
                        app.state.rebuild_folder_watchers();
                        app.state.spawn_folder_scan(dir);
                        app.sync_all_panels();
                        app.sync_hit_snapshot();
                        app.refresh_settings_if_open();
                    }
                }
            });
        }
        PendingModal::PickColor(slot) => {
            let (owner, init_rgb) = APP_CELL.with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| {
                        b.as_ref().map(|a| {
                            let h = a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or(a.hwnd);
                            let hex = match slot {
                                ColorSlot::Custom1 => &a.state.layout.settings.custom_color_1,
                                ColorSlot::Custom2 => &a.state.layout.settings.custom_color_2,
                                ColorSlot::Accent => &a.state.layout.settings.accent_color,
                            };
                            (h, parse_hex_color(hex, (59, 130, 246)))
                        })
                    })
                    .unwrap_or((HWND::default(), (59, 130, 246)))
            });
            if let Some(hex) = pick_color_dialog(owner, init_rgb) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            app.apply_color_slot_hex(slot, hex);
                            app.refresh_settings_if_open();
                        }
                    }
                });
            }
        }
    }
}

impl DesktopApp {
    fn sync_hit_snapshot(&self) {
        self.state.sync_hit_snapshot(
            self.work_x,
            self.work_y,
            self.work_w,
            self.work_h,
            self.scale,
            self.peek_mode,
            self.drag.is_some() || self.state.active_input.is_some(),
        );
    }

    fn sync_work_area(&mut self) {
        self.scale = get_window_scale(self.hwnd);
        let (wx_px, wy_px, ww_px, wh_px) =
            get_primary_work_area_px(self.scale, self.state.layout.settings.taskbar_padding);
        self.work_x = wx_px / self.scale;
        self.work_y = wy_px / self.scale;
        self.work_w = ww_px / self.scale;
        self.work_h = wh_px / self.scale;

        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_BOTTOM,
                wx_px as i32,
                wy_px as i32,
                ww_px as i32,
                wh_px as i32,
                SWP_NOACTIVATE,
            );
        }
        self.sync_all_panels();
        self.sync_hit_snapshot();
    }

    /// Reconciles per-panel DirectComposition visuals with `self.state.layout.panels`
    /// and redraws every panel cleanly.
    fn sync_all_panels(&mut self) {
        self.state.sync_active_widget_flags();
        let current_ids: Vec<String> = self.state.layout.panels.iter().map(|p| p.id.clone()).collect();

        // Remove visuals for deleted panels
        let stale: Vec<String> = self
            .panel_visuals
            .keys()
            .filter(|id| !current_ids.contains(id))
            .cloned()
            .collect();
        for id in stale {
            if let Some(entry) = self.panel_visuals.remove(&id) {
                unsafe {
                    let _ = self.root_visual.RemoveVisual(&entry.visual);
                }
            }
        }

        for id in &current_ids {
            self.redraw_panel(id);
        }

        self.sync_grid_overlay_visual();
        self.sync_peek_pill_visual();
        self.gfx.commit();
    }

    fn panel_peek_offset(&self, panel: &PanelConfig) -> (f64, f64) {
        if self.peek_progress <= 0.001 {
            return (0.0, 0.0);
        }
        let t = self.peek_progress as f64;
        // Ease-out cubic
        let eased = 1.0 - (1.0 - t).powi(3);
        let cx = panel.x + panel.width * 0.5;
        let cy = panel.y + panel.height * 0.5;
        let dl = cx - self.work_x;
        let dr = (self.work_x + self.work_w) - cx;
        let dt = cy - self.work_y;
        let db = (self.work_y + self.work_h) - cy;
        let m = dl.min(dr).min(dt).min(db);
        if (m - dl).abs() < 0.5 {
            (-(panel.x - self.work_x + panel.width + 40.0) * eased, 0.0)
        } else if (m - dr).abs() < 0.5 {
            (((self.work_x + self.work_w) - panel.x + 40.0) * eased, 0.0)
        } else if (m - dt).abs() < 0.5 {
            (0.0, -(panel.y - self.work_y + panel.height + 40.0) * eased)
        } else {
            (0.0, ((self.work_y + self.work_h) - panel.y + 40.0) * eased)
        }
    }

    /// Computes effective rendered `(x, y, w, h)` for a panel, cleanly shrinking any panel that
    /// reaches into a popped-up auto-hide taskbar WITHOUT shifting it into panels above it!
    fn effective_panel_rect(&self, panel: &PanelConfig) -> (f64, f64, f64, f64) {
        let mut x = panel.x;
        let mut y = panel.y;
        let mut w = panel.width;
        let mut h = if panel.collapsed {
            (HEADER_HEIGHT + 2.0) as f64
        } else {
            panel.height
        };

        if self.taskbar_intrusion_cur > 0.5 && !self.peek_mode && !panel.collapsed {
            let intr = self.taskbar_intrusion_cur;
            let margin = (self.state.layout.settings.grid_margin as f64).clamp(6.0, 20.0);
            match self.taskbar_edge {
                // ABE_BOTTOM = 3: shrink bottom panels so they never overlap upper panels!
                3 => {
                    let tb_top = (self.work_y + self.work_h) - intr - margin * 0.5;
                    if y + h > tb_top {
                        h = (tb_top - y).max(76.0);
                    }
                }
                // ABE_TOP = 1
                1 => {
                    let tb_bot = self.work_y + intr + margin * 0.5;
                    if y < tb_bot {
                        let trim = (tb_bot - y).min((h - 76.0).max(0.0));
                        y += trim;
                        h -= trim;
                    }
                }
                // ABE_LEFT = 0
                0 => {
                    let tb_right = self.work_x + intr + margin * 0.5;
                    if x < tb_right {
                        let trim = (tb_right - x).min((w - 140.0).max(0.0));
                        x += trim;
                        w -= trim;
                    }
                }
                // ABE_RIGHT = 2
                2 => {
                    let tb_left = (self.work_x + self.work_w) - intr - margin * 0.5;
                    if x + w > tb_left {
                        w = (tb_left - x).max(140.0);
                    }
                }
                _ => {}
            }
        }
        (x, y, w, h)
    }

    fn update_all_panel_offsets_only(&mut self) {
        for panel in &self.state.layout.panels {
            let (px, py) = self.panel_peek_offset(panel);
            let (ex, ey, _, _) = self.effective_panel_rect(panel);
            if let Some(entry) = self.panel_visuals.get_mut(&panel.id) {
                let x_px = ((ex - self.work_x + px) * self.scale).round() as f32;
                let y_px = ((ey - self.work_y + py) * self.scale).round() as f32;
                entry.anim_x = ex + px;
                entry.anim_y = ey + py;
                unsafe {
                    let _ = entry.visual.SetOffsetX2(x_px);
                    let _ = entry.visual.SetOffsetY2(y_px);
                }
            }
        }
        self.gfx.commit();
    }

    fn redraw_panel(&mut self, panel_id: &str) {
        let Some(mut panel) = self.state.panel_by_id(panel_id).cloned() else {
            return;
        };
        // Keep the backing GPU surface allocated at the panel's FULL saved size so smooth
        // taskbar shrink/expand animations NEVER reallocate IDCompositionSurface (zero flicker!).
        let full_h = if panel.collapsed {
            (HEADER_HEIGHT + 2.0) as f64
        } else {
            panel.height
        };
        let sw = ((panel.width * self.scale).ceil() as u32).max(20);
        let sh = ((full_h * self.scale).ceil() as u32).max(20);

        let (ex, ey, ew, eh) = self.effective_panel_rect(&panel);
        panel.x = ex;
        panel.y = ey;
        panel.width = ew;
        if !panel.collapsed {
            panel.height = eh;
        }

        // Ensure visual + surface exist and match full saved size
        if !self.panel_visuals.contains_key(panel_id) {
            if let (Ok(visual), Ok(surface)) = (self.gfx.create_visual(), self.gfx.create_surface(sw, sh)) {
                unsafe {
                    let _ = visual.SetContent(&surface);
                    let _ = self.root_visual.AddVisual(&visual, true, None);
                }
                self.panel_visuals.insert(
                    panel_id.to_string(),
                    PanelVisualEntry {
                        visual,
                        surface,
                        surf_w: sw,
                        surf_h: sh,
                        hits: HitList::default(),
                        anim_x: ex,
                        anim_y: ey,
                    },
                );
            }
        }

        let (ox, oy) = self.panel_peek_offset(&panel);
        let theme = ResolvedTheme::from_settings(&self.state.layout.settings);
        let is_hovered = self.hovered_panel.as_deref() == Some(panel_id);
        let hovered_pt = if is_hovered { self.hovered_local } else { None };
        let locked = self.state.layout.settings.lock_layout;

        if let Some(entry) = self.panel_visuals.get_mut(panel_id) {
            if entry.surf_w != sw || entry.surf_h != sh {
                if let Ok(new_s) = self.gfx.create_surface(sw, sh) {
                    unsafe {
                        let _ = entry.visual.SetContent(&new_s);
                    }
                    entry.surface = new_s;
                    entry.surf_w = sw;
                    entry.surf_h = sh;
                }
            }

            let x_px = ((panel.x - self.work_x + ox) * self.scale).round() as f32;
            let y_px = ((panel.y - self.work_y + oy) * self.scale).round() as f32;
            unsafe {
                let _ = entry.visual.SetOffsetX2(x_px);
                let _ = entry.visual.SetOffsetY2(y_px);
            }

            entry.hits.clear();
            let hits_ref = &mut entry.hits;
            self.gfx
                .draw_to_surface(&entry.surface, self.scale as f32, |p| {
                    let chrome = draw_panel_chrome(
                        p,
                        &panel,
                        &self.state.media_info,
                        &theme,
                        hovered_pt,
                        is_hovered,
                        locked,
                        hits_ref,
                    );
                    if !panel.collapsed {
                        draw_widget_body(
                            p,
                            chrome.body,
                            &panel,
                            &self.state,
                            &theme,
                            hovered_pt,
                            hits_ref,
                        );
                    }
                });
        }
    }

    fn sync_grid_overlay_visual(&mut self) {
        let show = (self.drag.is_some() && self.state.layout.settings.grid_snap_enabled)
            || (self.state.layout.settings.show_grid_overlay && !self.state.layout.settings.lock_layout);

        if !show || self.peek_mode {
            if let Some(ov) = self.grid_overlay.take() {
                unsafe {
                    let _ = self.root_visual.RemoveVisual(&ov.visual);
                }
            }
            return;
        }

        let sw = ((self.work_w * self.scale).ceil() as u32).max(100);
        let sh = ((self.work_h * self.scale).ceil() as u32).max(100);
        if self
            .grid_overlay
            .as_ref()
            .map(|o| o.surf_w != sw || o.surf_h != sh)
            .unwrap_or(true)
        {
            if let Some(old) = self.grid_overlay.take() {
                unsafe {
                    let _ = self.root_visual.RemoveVisual(&old.visual);
                }
            }
            if let (Ok(visual), Ok(surface)) = (self.gfx.create_visual(), self.gfx.create_surface(sw, sh)) {
                unsafe {
                    let _ = visual.SetContent(&surface);
                    let _ = self.root_visual.AddVisual(&visual, false, None); // behind panels
                }
                self.grid_overlay = Some(OverlaySurface {
                    visual,
                    surface,
                    surf_w: sw,
                    surf_h: sh,
                });
            }
        }

        let metrics = GridMetrics::from_work_area(
            self.work_x,
            self.work_y,
            self.work_w,
            self.work_h,
            &self.state.layout.settings,
        );
        let snap_preview = self.drag.as_ref().and_then(|d| {
            self.state
                .panel_by_id(&d.panel_id)
                .map(|pn| metrics.snap_cells(pn.x, pn.y, pn.width, pn.height))
        });

        if let Some(ref ov) = self.grid_overlay {
            let wx = self.work_x;
            let wy = self.work_y;
            let r = self.state.layout.settings.corner_radius as f32;
            self.gfx.draw_to_surface(&ov.surface, self.scale as f32, |p| {
                for row in 0..metrics.rows {
                    for col in 0..metrics.cols {
                        let (cx, cy, cw, ch) = metrics.cell_rect(col, row, 1, 1);
                        let rect = RectF::new((cx - wx) as f32, (cy - wy) as f32, cw as f32, ch as f32);
                        p.stroke_rounded_rect(rect, r, Rgba::from_u8(255, 255, 255, 0.12), 1.0);
                    }
                }
                if let Some((sc, sr, scs, srs)) = snap_preview {
                    let (cx, cy, cw, ch) = metrics.cell_rect(sc, sr, scs, srs);
                    let rect = RectF::new((cx - wx) as f32, (cy - wy) as f32, cw as f32, ch as f32);
                    p.fill_rounded_rect(rect, r, Rgba::from_u8(56, 189, 248, 0.18));
                    p.stroke_rounded_rect(rect, r, Rgba::from_u8(56, 189, 248, 0.78), 2.0);
                }
            });
        }
    }

    fn sync_peek_pill_visual(&mut self) {
        if !self.peek_mode {
            if let Some(pill) = self.peek_pill.take() {
                unsafe {
                    let _ = self.root_visual.RemoveVisual(&pill.visual);
                }
            }
            return;
        }

        let pw = 182.0f32;
        let ph = 42.0f32;
        let sw = (pw * self.scale as f32).ceil() as u32;
        let sh = (ph * self.scale as f32).ceil() as u32;

        if self.peek_pill.is_none() {
            if let (Ok(visual), Ok(surface)) = (self.gfx.create_visual(), self.gfx.create_surface(sw, sh)) {
                unsafe {
                    let _ = visual.SetContent(&surface);
                    let _ = self.root_visual.AddVisual(&visual, true, None);
                }
                self.peek_pill = Some(OverlaySurface {
                    visual,
                    surface,
                    surf_w: sw,
                    surf_h: sh,
                });
            }
        }

        if let Some(ref pill) = self.peek_pill {
            let x_px = ((self.work_w - pw as f64 - 14.0) * self.scale).round() as f32;
            let y_px = (14.0 * self.scale).round() as f32;
            unsafe {
                let _ = pill.visual.SetOffsetX2(x_px);
                let _ = pill.visual.SetOffsetY2(y_px);
            }
            self.gfx.draw_to_surface(&pill.surface, self.scale as f32, |p| {
                let r = RectF::new(1.0, 1.0, pw - 2.0, ph - 2.0);
                p.fill_rounded_rect(r, 20.0, Rgba::from_u8(20, 24, 34, 0.88));
                p.stroke_rounded_rect(r, 20.0, Rgba::from_u8(56, 189, 248, 0.8), 1.3);
                p.draw_lucide(
                    LucideIcon::LayoutDashboard,
                    RectF::new(r.x + 18.0, r.y + (r.h - 15.0) * 0.5, 15.0, 15.0),
                    Rgba::from_u8(56, 189, 248, 0.98),
                    2.0,
                );
                p.draw_text(
                    "Zpět na panely",
                    RectF::new(r.x + 40.0, r.y, r.w - 50.0, r.h),
                    12.5,
                    FontWeight::SemiBold,
                    Rgba::WHITE,
                    TextAlign::Left,
                    VAlign::Center,
                    false,
                );
            });
        }
    }

    fn toggle_desktop_peek(&mut self) {
        self.peek_mode = !self.peek_mode;
        self.state
            .paused
            .store(self.peek_mode || !self.state.layout.panels_visible, std::sync::atomic::Ordering::Relaxed);

        if self.peek_mode {
            set_native_desktop_icons_visible(true);
            trim_process_memory();
        } else if self.state.layout.hide_native_icons {
            set_native_desktop_icons_visible(false);
        }

        self.peek_anim_from = self.peek_progress;
        self.peek_anim_to = if self.peek_mode { 1.0 } else { 0.0 };
        self.peek_anim_start = Instant::now();
        self.peek_anim_active = true;
        unsafe {
            SetTimer(self.hwnd, TIMER_ANIM_ID, 16, None);
        }

        self.sync_peek_pill_visual();
        self.sync_hit_snapshot();
        self.gfx.commit();
    }

    fn hit_test_panel(&self, lx: f64, ly: f64) -> Option<(String, f32, f32)> {
        for p in self.state.layout.panels.iter().rev() {
            let h = if p.collapsed { (HEADER_HEIGHT + 2.0) as f64 } else { p.height };
            if lx >= p.x && lx <= p.x + p.width && ly >= p.y && ly <= p.y + h {
                return Some((p.id.clone(), (lx - p.x) as f32, (ly - p.y) as f32));
            }
        }
        None
    }

    fn detect_resize_edge(&self, panel: &PanelConfig, local_x: f32, local_y: f32) -> Option<ResizeEdge> {
        if self.state.layout.settings.lock_layout || panel.collapsed {
            return None;
        }
        let m = 7.0;
        let w = panel.width as f32;
        let h = panel.height as f32;
        let left = local_x <= m;
        let right = local_x >= w - m;
        let top = local_y <= m;
        let bottom = local_y >= h - m;
        match (left, right, top, bottom) {
            (true, _, true, _) => Some(ResizeEdge::NW),
            (_, true, true, _) => Some(ResizeEdge::NE),
            (true, _, _, true) => Some(ResizeEdge::SW),
            (_, true, _, true) => Some(ResizeEdge::SE),
            (true, _, _, _) => Some(ResizeEdge::W),
            (_, true, _, _) => Some(ResizeEdge::E),
            (_, _, true, _) => Some(ResizeEdge::N),
            (_, _, _, true) => Some(ResizeEdge::S),
            _ => None,
        }
    }

    fn open_or_focus_settings(&mut self) {
        if let Some(ref win) = self.settings_win {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(win.hwnd);
            }
            return;
        }
        if let Ok(mut win) = SettingsWindow::open(&self.gfx, &self.state) {
            win.render(&self.gfx, &self.state);
            self.settings_win = Some(win);
        }
    }

    fn handle_canvas_msg(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        match msg {
            WM_APP_BG_EVENT => {
                self.drain_bg_events();
                true
            }
            WM_APP_FILES_DROPPED => {
                self.drain_file_drops();
                true
            }
            WM_APP_ENSURE_BOTTOM => {
                pin_canvas_to_bottom(self.hwnd);
                true
            }
            WM_APP_TASKBAR_CHANGED => {
                self.taskbar_edge = wparam.0 as u32;
                let target_dip = (lparam.0 as f64) / self.scale.max(1.0);
                if (target_dip - self.taskbar_anim_to).abs() > 0.5 {
                    self.taskbar_anim_from = self.taskbar_intrusion_cur;
                    self.taskbar_anim_to = target_dip;
                    self.taskbar_anim_start = Instant::now();
                    self.taskbar_anim_active = true;
                    unsafe {
                        SetTimer(self.hwnd, TIMER_ANIM_ID, 8, None);
                    }
                    self.step_peek_animation();
                }
                true
            }
            WM_TRAY_ICON => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                if mouse_msg == WM_RBUTTONUP {
                    self.pending_modal = Some(PendingModal::TrayMenu {
                        hwnd: self.hwnd,
                        visible: self.state.layout.panels_visible,
                        peek: self.peek_mode,
                    });
                } else if mouse_msg == WM_LBUTTONDBLCLK {
                    self.open_or_focus_settings();
                }
                true
            }
            WM_COMMAND => {
                let cmd = (wparam.0 & 0xFFFF) as u32;
                match cmd {
                    CMD_TRAY_SETTINGS => self.open_or_focus_settings(),
                    CMD_TRAY_TOGGLE_VISIBLE => {
                        self.state.layout.panels_visible = !self.state.layout.panels_visible;
                        self.state.paused.store(
                            !self.state.layout.panels_visible || self.peek_mode,
                            std::sync::atomic::Ordering::Relaxed,
                        );
                        if self.state.layout.panels_visible {
                            show_window_no_activate(self.hwnd);
                            if self.state.layout.hide_native_icons && !self.peek_mode {
                                set_native_desktop_icons_visible(false);
                            }
                        } else {
                            hide_window_no_activate(self.hwnd);
                            set_native_desktop_icons_visible(true);
                            trim_process_memory();
                        }
                        self.state.mark_dirty();
                        self.sync_hit_snapshot();
                    }
                    CMD_TRAY_PEEK => self.toggle_desktop_peek(),
                    CMD_TRAY_AUTO_PACK => self.auto_pack_panels(),
                    CMD_TRAY_QUIT => unsafe {
                        PostQuitMessage(0);
                    },
                    _ => {}
                }
                true
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                self.sync_work_area();
                true
            }
            WM_TIMER => {
                if wparam.0 == TIMER_ANIM_ID {
                    self.step_peek_animation();
                    return true;
                }
                if wparam.0 == TIMER_TICK_ID {
                    self.on_second_tick();
                    return true;
                }
                false
            }
            WM_MOUSEMOVE => {
                let mx = (lparam.0 & 0xFFFF) as i16 as f64 / self.scale + self.work_x;
                let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f64 / self.scale + self.work_y;
                self.on_canvas_mouse_move(mx, my);
                true
            }
            WM_LBUTTONDOWN => {
                let mx = (lparam.0 & 0xFFFF) as i16 as f64 / self.scale + self.work_x;
                let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f64 / self.scale + self.work_y;
                self.on_canvas_mouse_down(mx, my);
                true
            }
            WM_LBUTTONUP => {
                self.on_canvas_mouse_up();
                true
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
                if let Some(pid) = self.hovered_panel.clone() {
                    let cur = self.state.scroll_y.get(&pid).copied().unwrap_or(0.0);
                    let next = (cur - (delta as f32 / 120.0) * 34.0).clamp(0.0, 1200.0);
                    self.state.scroll_y.insert(pid.clone(), next);
                    self.redraw_panel(&pid);
                    self.gfx.commit();
                }
                true
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    self.on_canvas_char(ch);
                }
                true
            }
            WM_KEYDOWN => {
                if wparam.0 == 0x1B && self.state.active_input.is_some() {
                    let pid = self.state.active_input.as_ref().map(|i| i.panel_id().to_string());
                    self.state.active_input = None;
                    if let Some(p) = pid {
                        self.redraw_panel(&p);
                        self.gfx.commit();
                    }
                    self.sync_hit_snapshot();
                }
                true
            }
            WM_DESTROY => unsafe {
                PostQuitMessage(0);
                true
            },
            _ => false,
        }
    }

    fn step_peek_animation(&mut self) {
        let mut any_active = false;

        if self.peek_anim_active {
            let dur = 0.24f32;
            let t = (self.peek_anim_start.elapsed().as_secs_f32() / dur).clamp(0.0, 1.0);
            self.peek_progress = self.peek_anim_from + (self.peek_anim_to - self.peek_anim_from) * t;
            if t >= 1.0 {
                self.peek_anim_active = false;
            } else {
                any_active = true;
            }
            self.update_all_panel_offsets_only();
        }

        if self.taskbar_anim_active {
            let expanding_back = self.taskbar_anim_to < self.taskbar_anim_from;
            let dur_ms = if expanding_back {
                self.state.layout.settings.taskbar_anim_out_ms.clamp(60, 600)
            } else {
                self.state.layout.settings.taskbar_anim_in_ms.clamp(60, 600)
            };
            let dur = dur_ms as f64 / 1000.0;
            let t = (self.taskbar_anim_start.elapsed().as_secs_f64() / dur).clamp(0.0, 1.0);
            // Smooth cubic ease-out when shrinking for taskbar; gentle smoothstep glide when expanding back down
            let eased = if expanding_back {
                t * t * (3.0 - 2.0 * t)
            } else {
                1.0 - (1.0 - t).powi(3)
            };
            self.taskbar_intrusion_cur =
                self.taskbar_anim_from + (self.taskbar_anim_to - self.taskbar_anim_from) * eased;
            if t >= 1.0 {
                self.taskbar_intrusion_cur = self.taskbar_anim_to;
                self.taskbar_anim_active = false;
            } else {
                any_active = true;
            }

            // Redraw ONLY panels that touch the taskbar zone onto their ALREADY-ALLOCATED surfaces
            // (zero surface reallocation -> butter-smooth 60 FPS shrink/expand with crisp rounded corners!)
            let max_intr = self.taskbar_anim_from.max(self.taskbar_anim_to) + 18.0;
            let affected: Vec<String> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| {
                    if p.collapsed {
                        return false;
                    }
                    match self.taskbar_edge {
                        3 => p.y + p.height > (self.work_y + self.work_h) - max_intr,
                        1 => p.y < self.work_y + max_intr,
                        0 => p.x < self.work_x + max_intr,
                        2 => p.x + p.width > (self.work_x + self.work_w) - max_intr,
                        _ => false,
                    }
                })
                .map(|p| p.id.clone())
                .collect();

            for id in affected {
                self.redraw_panel(&id);
            }
            self.gfx.commit();
        }

        if !any_active {
            unsafe {
                let _ = KillTimer(self.hwnd, TIMER_ANIM_ID);
            }
        }
    }

    fn on_second_tick(&mut self) {
        self.tick_counter = self.tick_counter.wrapping_add(1);
        self.state.flush_if_due(false);
        // Trim working set right after initial hydration (t=2s) and every 60s when idle
        if self.tick_counter == 2 || (self.tick_counter % 60 == 0 && self.drag.is_none()) {
            trim_process_memory();
        }
        // Retry weather every 15s if not yet loaded, and refresh every 15 minutes
        if self.tick_counter % 15 == 0 {
            let cities: Vec<String> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| p.kind == PanelKind::ClockWeather)
                .map(|p| p.city.clone().unwrap_or_else(|| "Praha".to_string()))
                .collect();
            for city in cities {
                let key = city.trim().to_lowercase();
                if !self.state.weather_by_city.contains_key(&key) || self.tick_counter % 900 == 0 {
                    self.state.spawn_weather_fetch(city);
                }
            }
        }
        let mut need_commit = false;

        if self.state.pomodoro.tick() {
            let pomo_ids: Vec<String> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| p.kind == PanelKind::PomodoroTimer)
                .map(|p| p.id.clone())
                .collect();
            for id in pomo_ids {
                self.redraw_panel(&id);
                need_commit = true;
            }
        }

        let cur_min = Local::now().format("%M").to_string().parse::<u32>().unwrap_or(0);
        if cur_min != self.last_clock_minute {
            self.last_clock_minute = cur_min;
            let ids: Vec<String> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| matches!(p.kind, PanelKind::ClockWeather | PanelKind::SchoolSchedule))
                .map(|p| p.id.clone())
                .collect();
            for id in ids {
                self.redraw_panel(&id);
                need_commit = true;
            }
        }

        if need_commit {
            self.gfx.commit();
        }
    }

    fn drain_bg_events(&mut self) {
        let mut dirty_kinds: Vec<PanelKind> = Vec::new();
        let mut dirty_ids: Vec<String> = Vec::new();

        while let Ok(ev) = self.state.bg_rx.try_recv() {
            match ev {
                BgEvent::WeatherLoaded { city_key, data } => {
                    self.state.weather_by_city.insert(city_key, data);
                    dirty_kinds.push(PanelKind::ClockWeather);
                }
                BgEvent::SystemStatsUpdated(stats) => {
                    self.state.system_stats = stats;
                    dirty_kinds.push(PanelKind::SystemMonitor);
                    dirty_kinds.push(PanelKind::Battery);
                }
                BgEvent::MediaUpdated(media) => {
                    self.state.media_info = media;
                    dirty_kinds.push(PanelKind::MediaControl);
                }
                BgEvent::CalendarEventsLoaded(events) => {
                    self.state.calendar_events = events;
                    dirty_kinds.push(PanelKind::CalendarTasks);
                }
                BgEvent::FolderEntriesLoaded { path, entries } => {
                    self.state.folder_entries.insert(path, entries);
                    dirty_kinds.push(PanelKind::FolderPortal);
                }
                BgEvent::ContainerEntriesLoaded { panel_id, entries } => {
                    self.state.container_entries.insert(panel_id.clone(), entries);
                    dirty_ids.push(panel_id);
                }
                BgEvent::RecentItemsLoaded(items) => {
                    self.state.recent_items = items;
                    dirty_kinds.push(PanelKind::RecentItems);
                }
                BgEvent::InstalledAppsLoaded(apps) => {
                    self.state.installed_apps = apps;
                    dirty_kinds.push(PanelKind::FavoritesDock);
                }
                BgEvent::ClipboardChanged(text) => {
                    if self.state.push_clipboard_text(text) {
                        dirty_kinds.push(PanelKind::ClipboardHistory);
                    }
                }
                BgEvent::FolderFsChanged(path) => {
                    self.state.spawn_folder_scan(path);
                }
            }
        }

        let to_redraw: Vec<String> = self
            .state
            .layout
            .panels
            .iter()
            .filter(|p| dirty_ids.contains(&p.id) || dirty_kinds.contains(&p.kind))
            .map(|p| p.id.clone())
            .collect();

        if !to_redraw.is_empty() {
            for id in to_redraw {
                self.redraw_panel(&id);
            }
            self.gfx.commit();
        }
    }

    fn drain_file_drops(&mut self) {
        while let Ok(payload) = self.drop_rx.try_recv() {
            let lx = payload.screen_x as f64 / self.scale;
            let ly = payload.screen_y as f64 / self.scale;
            if let Some((pid, _, _)) = self.hit_test_panel(lx, ly) {
                if let Some(panel) = self.state.panel_by_id_mut(&pid) {
                    if panel.kind == PanelKind::IconContainer {
                        for p in payload.paths {
                            if !panel.items.contains(&p) {
                                panel.items.push(p);
                            }
                        }
                        let items = panel.items.clone();
                        self.state.mark_dirty();
                        self.state.spawn_container_scan(pid, items);
                    } else if panel.kind == PanelKind::FolderPortal {
                        if let Some(ref dest_dir) = panel.folder_path {
                            for src in payload.paths {
                                let src_p = std::path::Path::new(&src);
                                if let Some(fname) = src_p.file_name() {
                                    let dst = std::path::Path::new(dest_dir).join(fname);
                                    if src_p.is_file() {
                                        let _ = std::fs::copy(src_p, dst);
                                    }
                                }
                            }
                            let dir = dest_dir.clone();
                            self.state.spawn_folder_scan(dir);
                        }
                    }
                }
            }
        }
    }

    fn on_canvas_mouse_move(&mut self, mx: f64, my: f64) {
        if let Some(drag) = self.drag.clone() {
            let dx = mx - drag.start_mouse_x;
            let dy = my - drag.start_mouse_y;
            let mut resized = false;
            if let Some(p) = self.state.panel_by_id_mut(&drag.panel_id) {
                if let Some(edge) = drag.edge {
                    resized = true;
                    let mut nx = drag.orig_x;
                    let mut ny = drag.orig_y;
                    let mut nw = drag.orig_w;
                    let mut nh = drag.orig_h;
                    match edge {
                        ResizeEdge::E | ResizeEdge::NE | ResizeEdge::SE => {
                            nw = (drag.orig_w + dx).clamp(160.0, self.work_w - 16.0);
                        }
                        ResizeEdge::W | ResizeEdge::NW | ResizeEdge::SW => {
                            let clamped = (drag.orig_w - dx).clamp(160.0, self.work_w - 16.0);
                            nx = drag.orig_x + (drag.orig_w - clamped);
                            nw = clamped;
                        }
                        _ => {}
                    }
                    match edge {
                        ResizeEdge::S | ResizeEdge::SE | ResizeEdge::SW => {
                            nh = (drag.orig_h + dy).clamp(90.0, self.work_h - 16.0);
                        }
                        ResizeEdge::N | ResizeEdge::NE | ResizeEdge::NW => {
                            let clamped = (drag.orig_h - dy).clamp(90.0, self.work_h - 16.0);
                            ny = drag.orig_y + (drag.orig_h - clamped);
                            nh = clamped;
                        }
                        _ => {}
                    }
                    p.x = nx.round();
                    p.y = ny.round();
                    p.width = nw.round();
                    p.height = nh.round();
                } else {
                    p.x = (drag.orig_x + dx)
                        .clamp(self.work_x + 4.0, self.work_x + self.work_w - p.width - 4.0)
                        .round();
                    p.y = (drag.orig_y + dy)
                        .clamp(self.work_y + 4.0, self.work_y + self.work_h - 42.0)
                        .round();
                }
            }

            if resized {
                self.redraw_panel(&drag.panel_id);
            } else {
                // Zero-redraw DirectComposition visual move!
                self.update_all_panel_offsets_only();
            }
            self.sync_grid_overlay_visual();
            self.gfx.commit();
            return;
        }

        let prev_hov = self.hovered_panel.clone();
        let hit = self.hit_test_panel(mx, my);
        match hit {
            Some((pid, lx, ly)) => {
                // Update resize cursor
                if let Some(p) = self.state.panel_by_id(&pid) {
                    let cur_id = match self.detect_resize_edge(p, lx, ly) {
                        Some(ResizeEdge::E | ResizeEdge::W) => IDC_SIZEWE,
                        Some(ResizeEdge::N | ResizeEdge::S) => IDC_SIZENS,
                        Some(ResizeEdge::NW | ResizeEdge::SE) => IDC_SIZENWSE,
                        Some(ResizeEdge::NE | ResizeEdge::SW) => IDC_SIZENESW,
                        None => IDC_ARROW,
                    };
                    unsafe {
                        if let Ok(c) = LoadCursorW(None, cur_id) {
                            SetCursor(c);
                        }
                    }
                }
                self.hovered_panel = Some(pid.clone());
                self.hovered_local = Some((lx, ly));
                if prev_hov.as_deref() != Some(&pid) {
                    if let Some(old) = prev_hov {
                        self.redraw_panel(&old);
                    }
                }
                self.redraw_panel(&pid);
                self.gfx.commit();
            }
            None => {
                if let Some(old) = prev_hov {
                    self.hovered_panel = None;
                    self.hovered_local = None;
                    self.redraw_panel(&old);
                    self.gfx.commit();
                }
            }
        }
    }

    fn on_canvas_mouse_down(&mut self, mx: f64, my: f64) {
        // Peek Return Pill click
        if self.peek_mode {
            let pill_x = self.work_x + self.work_w - 196.0;
            let pill_y = self.work_y + 14.0;
            if mx >= pill_x && mx <= pill_x + 182.0 && my >= pill_y && my <= pill_y + 42.0 {
                self.toggle_desktop_peek();
            }
            return;
        }

        let Some((pid, lx, ly)) = self.hit_test_panel(mx, my) else {
            // Clicked outside panels -> blur active input
            if let Some(inp) = self.state.active_input.take() {
                let p = inp.panel_id().to_string();
                self.redraw_panel(&p);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            return;
        };

        // 1. Check resize edge first
        if let Some(panel) = self.state.panel_by_id(&pid).cloned() {
            if let Some(edge) = self.detect_resize_edge(&panel, lx, ly) {
                self.drag = Some(DragState {
                    panel_id: pid,
                    edge: Some(edge),
                    start_mouse_x: mx,
                    start_mouse_y: my,
                    orig_x: panel.x,
                    orig_y: panel.y,
                    orig_w: panel.width,
                    orig_h: panel.height,
                });
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.sync_hit_snapshot();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
                return;
            }
        }

        // 2. Check interactive hit regions inside panel
        let action = self
            .panel_visuals
            .get(&pid)
            .and_then(|v| v.hits.hit_test(lx, ly).cloned());
        if let Some(act) = action {
            self.execute_hit_action(&pid, act);
            return;
        }

        // 3. Header drag to move panel
        if ly <= HEADER_HEIGHT + 2.0 && !self.state.layout.settings.lock_layout {
            if let Some(panel) = self.state.panel_by_id(&pid).cloned() {
                self.drag = Some(DragState {
                    panel_id: pid,
                    edge: None,
                    start_mouse_x: mx,
                    start_mouse_y: my,
                    orig_x: panel.x,
                    orig_y: panel.y,
                    orig_w: panel.width,
                    orig_h: panel.height,
                });
                unsafe {
                    SetCapture(self.hwnd);
                }
                self.sync_hit_snapshot();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
        }
    }

    fn on_canvas_mouse_up(&mut self) {
        if let Some(drag) = self.drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            if self.state.layout.settings.grid_snap_enabled {
                let metrics = GridMetrics::from_work_area(
                    self.work_x,
                    self.work_y,
                    self.work_w,
                    self.work_h,
                    &self.state.layout.settings,
                );
                metrics.resolve_collisions(&mut self.state.layout.panels, Some(&drag.panel_id));
            }
            self.state.mark_dirty();
            self.sync_all_panels();
            self.sync_hit_snapshot();
        }
    }

    fn on_canvas_char(&mut self, ch: char) {
        let Some(mut inp) = self.state.active_input.take() else {
            return;
        };
        let pid = inp.panel_id().to_string();

        if ch == '\r' && !inp.multiline {
            // Submit single-line inline input
            let text = inp.text.trim().to_string();
            match inp.target {
                InputTarget::WeatherCity(ref panel_id) => {
                    if !text.is_empty() {
                        if let Some(p) = self.state.panel_by_id_mut(panel_id) {
                            p.city = Some(text.clone());
                        }
                        self.state.mark_dirty();
                        self.state.spawn_weather_fetch(text);
                    }
                }
                InputTarget::CalendarNewTask(_) => {
                    if !text.is_empty() {
                        let date = self.state.calendar_selected_date.clone();
                        self.state.layout.tasks.push(TaskItem {
                            id: Uuid::new_v4().to_string(),
                            title: text,
                            date,
                            time_range: String::new(),
                            completed: false,
                            accent: "#38bdf8".to_string(),
                        });
                        self.state.mark_dirty();
                    }
                }
                InputTarget::StickyNewReminder(_) => {
                    if !text.is_empty() {
                        self.state.layout.reminders.insert(
                            0,
                            ReminderItem {
                                id: Uuid::new_v4().to_string(),
                                text,
                                completed: false,
                                pinned: false,
                            },
                        );
                        self.state.mark_dirty();
                    }
                }
                InputTarget::StickyFreeNote(_) => {}
            }
            self.redraw_panel(&pid);
            self.gfx.commit();
            self.sync_hit_snapshot();
            return;
        }

        if inp.push_char(ch) {
            if matches!(inp.target, InputTarget::StickyFreeNote(_)) {
                self.state.layout.note_text = inp.text.clone();
                self.state.mark_dirty();
            }
            self.state.active_input = Some(inp);
            self.redraw_panel(&pid);
            self.gfx.commit();
        } else {
            self.state.active_input = Some(inp);
        }
    }

    fn execute_hit_action(&mut self, panel_id: &str, action: HitAction) {
        match action {
            HitAction::ToggleCollapse => {
                if let Some(p) = self.state.panel_by_id_mut(panel_id) {
                    p.collapsed = !p.collapsed;
                }
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.sync_hit_snapshot();
                self.gfx.commit();
            }
            HitAction::DeletePanel => {
                self.state.layout.panels.retain(|p| p.id != panel_id);
                self.state.mark_dirty();
                self.state.rebuild_folder_watchers();
                self.sync_all_panels();
                self.sync_hit_snapshot();
                self.refresh_settings_if_open();
            }
            HitAction::OpenSettings => self.open_or_focus_settings(),
            HitAction::TogglePanelViewMode => {
                if let Some(p) = self.state.panel_by_id_mut(panel_id) {
                    p.view_mode = if p.view_mode == "grid" {
                        "list".to_string()
                    } else {
                        "grid".to_string()
                    };
                }
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::ToggleMonitorBattery => {
                self.state.layout.settings.show_battery_in_monitor =
                    !self.state.layout.settings.show_battery_in_monitor;
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.refresh_settings_if_open();
            }
            HitAction::ToggleScheduleImageMode => {
                let s = &mut self.state.layout.settings;
                s.schedule_display_mode = if s.schedule_display_mode == "image" {
                    "interactive".to_string()
                } else {
                    "image".to_string()
                };
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::PickFolderForPortal => {
                self.pending_modal = Some(PendingModal::PickPortalFolder(panel_id.to_string()));
            }
            HitAction::EditCity => {
                let cur = self
                    .state
                    .panel_by_id(panel_id)
                    .and_then(|p| p.city.clone())
                    .unwrap_or_else(|| "Praha".to_string());
                self.state.active_input = Some(ActiveInput::new(
                    InputTarget::WeatherCity(panel_id.to_string()),
                    cur,
                    false,
                ));
                self.focus_canvas_for_typing();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            HitAction::RefreshWeather => {
                let city = self
                    .state
                    .panel_by_id(panel_id)
                    .and_then(|p| p.city.clone())
                    .unwrap_or_else(|| "Praha".to_string());
                self.state.spawn_weather_fetch(city);
            }
            HitAction::QuickAction(act) => {
                std::thread::spawn(move || {
                    let _ = run_quick_action(&act);
                });
            }
            HitAction::DesktopPeek => self.toggle_desktop_peek(),
            HitAction::MediaPrev | HitAction::MediaPlayPause | HitAction::MediaNext => {
                let cmd = match action {
                    HitAction::MediaPrev => MediaCmd::Previous,
                    HitAction::MediaNext => MediaCmd::Next,
                    _ => {
                        // Instant 0ms optimistic UI flip for Play/Pause!
                        if self.state.media_info.available {
                            self.state.media_info.is_playing = !self.state.media_info.is_playing;
                            self.redraw_panel(panel_id);
                            self.gfx.commit();
                        }
                        MediaCmd::PlayPause
                    }
                };
                self.state.send_media_cmd(cmd);
            }
            HitAction::MediaOpenSource => {
                let src = self.state.media_info.source_app.clone();
                std::thread::spawn(move || { let _ = open_media_source(&src); });
            }
            HitAction::PomodoroToggle => {
                self.state.pomodoro.running = !self.state.pomodoro.running;
                self.state.pomodoro.last_tick = Instant::now();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::PomodoroReset => {
                self.state.pomodoro.running = false;
                self.state.pomodoro.remaining_secs = self.state.pomodoro.total_secs;
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::PomodoroPreset(m) => {
                self.state.pomodoro.set_preset(m);
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::OpenFile(path) => {
                self.state.record_recent_launch(&path);
                std::thread::spawn(move || { let _ = open_path_with_shell(&path); });
            }
            HitAction::RevealFile(path) => {
                std::thread::spawn(move || { let _ = reveal_in_explorer(&path); });
            }
            HitAction::RemoveContainerItem(path) => {
                if let Some(p) = self.state.panel_by_id_mut(panel_id) {
                    p.items.retain(|i| i != &path);
                    let items = p.items.clone();
                    self.state.mark_dirty();
                    self.state.spawn_container_scan(panel_id.to_string(), items);
                }
            }
            HitAction::AddFilesToContainer => {
                self.pending_modal = Some(PendingModal::PickContainerFile(panel_id.to_string()));
            }
            HitAction::FavoritesOpenFolder(fid) => {
                self.state.favorites_open_folder = fid;
                self.state.scroll_y.insert(panel_id.to_string(), 0.0);
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesTogglePicker => {
                self.state.favorites_picker_open = !self.state.favorites_picker_open;
                if self.state.favorites_picker_open && self.state.installed_apps.is_empty() {
                    self.state.spawn_installed_apps_scan();
                }
                self.state.scroll_y.insert(panel_id.to_string(), 0.0);
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesPinApp(path) => {
                if !self.state.layout.favorites_dock.pinned_apps.contains(&path) {
                    self.state.layout.favorites_dock.pinned_apps.push(path);
                    self.state.mark_dirty();
                }
                self.state.favorites_picker_open = false;
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesUnpinApp(path) => {
                self.state.layout.favorites_dock.pinned_apps.retain(|p| p != &path);
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesAddAppToFolder(fid, path) => {
                if let Some(f) = self.state.layout.favorites_dock.folders.iter_mut().find(|f| f.id == fid) {
                    if !f.paths.contains(&path) {
                        f.paths.push(path);
                        self.state.mark_dirty();
                    }
                }
                self.state.favorites_picker_open = false;
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesRemoveFromFolder(fid, path) => {
                if let Some(f) = self.state.layout.favorites_dock.folders.iter_mut().find(|f| f.id == fid) {
                    f.paths.retain(|p| p != &path);
                    self.state.mark_dirty();
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::FavoritesBrowseApp => {
                self.pending_modal = Some(PendingModal::PickFavoritesApp(panel_id.to_string()));
            }
            HitAction::CalendarPrevMonth => {
                if self.state.calendar_month == 1 {
                    self.state.calendar_month = 12;
                    self.state.calendar_year -= 1;
                } else {
                    self.state.calendar_month -= 1;
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::CalendarNextMonth => {
                if self.state.calendar_month == 12 {
                    self.state.calendar_month = 1;
                    self.state.calendar_year += 1;
                } else {
                    self.state.calendar_month += 1;
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::CalendarSelectDate(d) => {
                self.state.calendar_selected_date = d;
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::CalendarToggleTask(tid) => {
                if let Some(t) = self.state.layout.tasks.iter_mut().find(|t| t.id == tid) {
                    t.completed = !t.completed;
                    self.state.mark_dirty();
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::CalendarDeleteTask(tid) => {
                self.state.layout.tasks.retain(|t| t.id != tid);
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::CalendarFocusNewTask => {
                self.state.active_input = Some(ActiveInput::new(
                    InputTarget::CalendarNewTask(panel_id.to_string()),
                    String::new(),
                    false,
                ));
                self.focus_canvas_for_typing();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            HitAction::CalendarRefreshIcs => self.state.spawn_calendar_fetch(),
            HitAction::StickySwitchTab(t) => {
                self.state.sticky_tab = t;
                self.state.active_input = None;
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::StickyToggleReminder(rid) => {
                if let Some(r) = self.state.layout.reminders.iter_mut().find(|r| r.id == rid) {
                    r.completed = !r.completed;
                    self.state.mark_dirty();
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::StickyDeleteReminder(rid) => {
                self.state.layout.reminders.retain(|r| r.id != rid);
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::StickyFocusNewReminder => {
                self.state.active_input = Some(ActiveInput::new(
                    InputTarget::StickyNewReminder(panel_id.to_string()),
                    String::new(),
                    false,
                ));
                self.focus_canvas_for_typing();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            HitAction::StickyFocusNoteEditor => {
                self.state.active_input = Some(ActiveInput::new(
                    InputTarget::StickyFreeNote(panel_id.to_string()),
                    self.state.layout.note_text.clone(),
                    true,
                ));
                self.focus_canvas_for_typing();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            HitAction::ClipboardCopy(text) => {
                let _ = write_clipboard_text(&text);
            }
            HitAction::ClipboardTogglePin(cid) => {
                if let Some(c) = self.state.layout.clipboard_history.iter_mut().find(|c| c.id == cid) {
                    c.pinned = !c.pinned;
                    self.state.mark_dirty();
                }
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::ClipboardDelete(cid) => {
                self.state.layout.clipboard_history.retain(|c| c.id != cid);
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::ClipboardClearUnpinned => {
                self.state.layout.clipboard_history.retain(|c| c.pinned);
                self.state.mark_dirty();
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
            HitAction::ScheduleSelectDay(day) => {
                self.state.schedule_day = day.min(4);
                self.redraw_panel(panel_id);
                self.gfx.commit();
            }
        }
    }

    fn auto_pack_panels(&mut self) {
        let metrics = GridMetrics::from_work_area(
            self.work_x,
            self.work_y,
            self.work_w,
            self.work_h,
            &self.state.layout.settings,
        );
        metrics.auto_pack_panels(&mut self.state.layout.panels);
        self.state.mark_dirty();
        self.sync_all_panels();
        self.sync_hit_snapshot();
    }

    fn focus_canvas_for_typing(&self) {
        // Give keyboard focus only when user explicitly clicks a text field,
        // while keeping canvas strictly pinned at HWND_BOTTOM (never raised over apps).
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(self.hwnd);
            let _ = SetWindowPos(
                self.hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    fn apply_color_slot_hex(&mut self, slot: ColorSlot, hex: String) {
        match slot {
            ColorSlot::Custom1 => {
                self.state.layout.settings.theme = "custom".to_string();
                self.state.layout.settings.custom_color_1 = hex;
            }
            ColorSlot::Custom2 => {
                self.state.layout.settings.theme = "custom".to_string();
                self.state.layout.settings.custom_color_2 = hex;
            }
            ColorSlot::Accent => {
                self.state.layout.settings.accent_color = hex;
            }
        }
        self.state.mark_dirty();
        self.sync_all_panels();
    }

    fn refresh_settings_if_open(&mut self) {
        if let Some(ref mut win) = self.settings_win {
            win.render(&self.gfx, &self.state);
        }
    }

    fn handle_settings_msg(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        let (action, should_close) = {
            let Some(ref mut win) = self.settings_win else {
                return false;
            };
            handle_settings_window_msg(win, &self.gfx, &self.state, msg, wparam, lparam)
        };

        if should_close {
            if let Some(win) = self.settings_win.take() {
                win.destroy();
            }
            self.state.flush_if_due(true);
            trim_process_memory();
            return true;
        }

        if let Some(act) = action {
            self.execute_settings_action(act);
            self.refresh_settings_if_open();
            return true;
        }
        false
    }

    fn execute_settings_action(&mut self, action: SettingsAction) {
        match action {
            SettingsAction::SelectTab(t) => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_tab = t;
                    win.scroll_y = 0.0;
                    win.active_field = None;
                }
            }
            SettingsAction::ToggleWidget(kind) => {
                if let Some(pos) = self.state.layout.panels.iter().position(|p| p.kind == kind) {
                    self.state.layout.panels.remove(pos);
                } else {
                    let id = format!("{:?}-{}", kind, &Uuid::new_v4().to_string()[..6]).to_lowercase();
                    let panel = default_panel_for_kind(kind.clone(), id.clone());
                    self.state.layout.panels.push(panel);
                    let metrics = GridMetrics::from_work_area(
                        self.work_x, self.work_y, self.work_w, self.work_h, &self.state.layout.settings,
                    );
                    metrics.place_new_panel(&mut self.state.layout.panels, &id);
                    self.state.refresh_all_panels_data();
                }
                self.state.mark_dirty();
                self.sync_all_panels();
                self.sync_hit_snapshot();
            }
            SettingsAction::ToggleWidgetConfig(kind) => {
                if let Some(ref mut win) = self.settings_win {
                    if win.expanded_widget_cfg.as_ref() == Some(&kind) {
                        win.expanded_widget_cfg = None;
                    } else {
                        win.expanded_widget_cfg = Some(kind);
                    }
                    win.active_field = None;
                }
            }
            SettingsAction::ToggleBatteryInMonitor => {
                self.state.layout.settings.show_battery_in_monitor =
                    !self.state.layout.settings.show_battery_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleDisksInMonitor => {
                self.state.layout.settings.show_disks_in_monitor =
                    !self.state.layout.settings.show_disks_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleTempInMonitor => {
                self.state.layout.settings.show_temp_in_monitor =
                    !self.state.layout.settings.show_temp_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleGpuInMonitor => {
                self.state.layout.settings.show_gpu_in_monitor =
                    !self.state.layout.settings.show_gpu_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleNetworkInMonitor => {
                self.state.layout.settings.show_network_in_monitor =
                    !self.state.layout.settings.show_network_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleUptimeInMonitor => {
                self.state.layout.settings.show_uptime_in_monitor =
                    !self.state.layout.settings.show_uptime_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleScheduleMode => {
                let s = &mut self.state.layout.settings;
                s.schedule_display_mode = if s.schedule_display_mode == "image" {
                    "interactive".to_string()
                } else {
                    "image".to_string()
                };
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::PickScheduleImage => {
                self.pending_modal = Some(PendingModal::PickScheduleImage);
            }
            SettingsAction::FocusIcsUrl => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_field = Some(SettingsTextField::IcsUrl);
                }
            }
            SettingsAction::SyncIcsNow => {
                if let Some(ref win) = self.settings_win {
                    self.state.layout.settings.google_calendar_ics_url = win.ics_buf.clone();
                }
                self.state.mark_dirty();
                self.state.spawn_calendar_fetch();
            }
            SettingsAction::CreateIconContainer => {
                let id = format!("container-{}", &Uuid::new_v4().to_string()[..6]);
                let p = default_panel_for_kind(PanelKind::IconContainer, id.clone());
                self.state.layout.panels.push(p);
                let metrics = GridMetrics::from_work_area(
                    self.work_x, self.work_y, self.work_w, self.work_h, &self.state.layout.settings,
                );
                metrics.place_new_panel(&mut self.state.layout.panels, &id);
                self.state.mark_dirty();
                self.sync_all_panels();
                self.sync_hit_snapshot();
            }
            SettingsAction::CreateFolderPortal => {
                self.pending_modal = Some(PendingModal::CreateFolderPortal);
            }
            SettingsAction::DeletePanel(pid) => {
                self.state.layout.panels.retain(|p| p.id != pid);
                self.state.mark_dirty();
                self.state.rebuild_folder_watchers();
                self.sync_all_panels();
                self.sync_hit_snapshot();
            }
            SettingsAction::AutoOrganizeDesktop => {
                let cat = scan_and_categorize_desktop();
                let groups = [
                    ("programs", "Programy", cat.programs),
                    ("folders", "Složky", cat.folders),
                    ("documents", "Soubory a dokumenty", cat.documents),
                ];
                for (id, title, items) in groups {
                    if let Some(p) = self.state.panel_by_id_mut(id) {
                        p.items = items.clone();
                    } else {
                        let mut p = default_panel_for_kind(PanelKind::IconContainer, id.to_string());
                        p.title = title.to_string();
                        p.items = items.clone();
                        self.state.layout.panels.push(p);
                    }
                    self.state.spawn_container_scan(id.to_string(), items);
                }
                self.auto_pack_panels();
            }
            SettingsAction::ToggleGridSnap => {
                self.state.layout.settings.grid_snap_enabled = !self.state.layout.settings.grid_snap_enabled;
                self.state.mark_dirty();
            }
            SettingsAction::ToggleGridOverlay => {
                self.state.layout.settings.show_grid_overlay = !self.state.layout.settings.show_grid_overlay;
                self.state.mark_dirty();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
            SettingsAction::SetGridCols(v) => {
                self.state.layout.settings.grid_columns = v.clamp(3, 12);
                self.state.mark_dirty();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
            SettingsAction::SetGridRows(v) => {
                self.state.layout.settings.grid_rows = v.clamp(2, 8);
                self.state.mark_dirty();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
            SettingsAction::SetGridGap(v) => {
                self.state.layout.settings.grid_gap = v.clamp(4, 32);
                self.state.mark_dirty();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
            SettingsAction::SetGridMargin(v) => {
                self.state.layout.settings.grid_margin = v.clamp(6, 48);
                self.state.mark_dirty();
                self.sync_grid_overlay_visual();
                self.gfx.commit();
            }
            SettingsAction::SetTaskbarPadding(v) => {
                self.state.layout.settings.taskbar_padding = v.min(96);
                self.state.mark_dirty();
                self.sync_work_area();
            }
            SettingsAction::ToggleTaskbarReactive => {
                let next = !self.state.layout.settings.taskbar_reactive_enabled;
                self.state.layout.settings.taskbar_reactive_enabled = next;
                if !next {
                    self.taskbar_intrusion_cur = 0.0;
                    self.taskbar_anim_from = 0.0;
                    self.taskbar_anim_to = 0.0;
                    self.taskbar_anim_active = false;
                }
                self.state.mark_dirty();
                self.sync_all_panels();
                self.sync_hit_snapshot();
            }
            SettingsAction::SetTaskbarAnimInMs(ms) => {
                self.state.layout.settings.taskbar_anim_in_ms = ms.clamp(60, 600);
                self.state.mark_dirty();
            }
            SettingsAction::SetTaskbarAnimOutMs(ms) => {
                self.state.layout.settings.taskbar_anim_out_ms = ms.clamp(60, 600);
                self.state.mark_dirty();
            }
            SettingsAction::AutoPackPanels => self.auto_pack_panels(),

            SettingsAction::SetTheme(t) => {
                self.state.layout.settings.theme = t.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCustomFillMode(m) => {
                self.state.layout.settings.custom_fill_mode = m.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCustomColor1(c) => {
                self.state.layout.settings.custom_color_1 = c.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCustomColor2(c) => {
                self.state.layout.settings.custom_color_2 = c.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCustomAngle(a) => {
                self.state.layout.settings.custom_gradient_angle = a.min(360);
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCustomTextMode(m) => {
                self.state.layout.settings.custom_text_mode = m.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SelectColorSlot(slot) => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_color_slot = slot;
                    win.active_field = None;
                }
            }
            SettingsAction::OpenColorDialog(slot) => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_color_slot = slot;
                    win.active_field = None;
                }
                self.pending_modal = Some(PendingModal::PickColor(slot));
            }
            SettingsAction::FocusHexInput(slot) => {
                let cur = match slot {
                    ColorSlot::Custom1 => self.state.layout.settings.custom_color_1.clone(),
                    ColorSlot::Custom2 => self.state.layout.settings.custom_color_2.clone(),
                    ColorSlot::Accent => self.state.layout.settings.accent_color.clone(),
                };
                if let Some(ref mut win) = self.settings_win {
                    win.active_color_slot = slot;
                    win.hex_buf = cur;
                    win.active_field = Some(SettingsTextField::HexColor(slot));
                }
            }
            SettingsAction::SetColorHex(slot, raw_hex) => {
                let rgb = parse_hex_color(&raw_hex, (59, 130, 246));
                self.apply_color_slot_hex(slot, format_hex_color(rgb));
            }
            SettingsAction::SetColorHsl(slot, new_h, new_s, new_l) => {
                let cur_hex = match slot {
                    ColorSlot::Custom1 => self.state.layout.settings.custom_color_1.as_str(),
                    ColorSlot::Custom2 => self.state.layout.settings.custom_color_2.as_str(),
                    ColorSlot::Accent => self.state.layout.settings.accent_color.as_str(),
                };
                let (h, s, l) = rgb_to_hsl(parse_hex_color(cur_hex, (59, 130, 246)));
                let rgb = hsl_to_rgb(
                    new_h.unwrap_or(h),
                    new_s.unwrap_or(s),
                    new_l.unwrap_or(l),
                );
                self.apply_color_slot_hex(slot, format_hex_color(rgb));
            }
            SettingsAction::SetOpacity(v) => {
                self.state.layout.settings.opacity = v.clamp(0.0, 1.0);
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetCornerRadius(r) => {
                self.state.layout.settings.corner_radius = r.clamp(4, 22);
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetIconSize(sz) => {
                self.state.layout.settings.icon_size = sz;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetBorderStyle(b) => {
                self.state.layout.settings.border_style = b.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetFontScale(f) => {
                self.state.layout.settings.font_scale = f.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetGridDensity(d) => {
                self.state.layout.settings.grid_density = d.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetHeaderStyle(h) => {
                self.state.layout.settings.header_style = h.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::SetAccentColor(c) => {
                self.state.layout.settings.accent_color = c.to_string();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleAccentDot => {
                self.state.layout.settings.show_accent_dot = !self.state.layout.settings.show_accent_dot;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleLockLayout => {
                self.state.layout.settings.lock_layout = !self.state.layout.settings.lock_layout;
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::ToggleHideNativeIcons => {
                self.state.layout.hide_native_icons = !self.state.layout.hide_native_icons;
                if self.state.layout.panels_visible && !self.peek_mode {
                    set_native_desktop_icons_visible(!self.state.layout.hide_native_icons);
                }
                self.state.mark_dirty();
            }
            SettingsAction::ToggleStartWithWindows => {
                let next = !crate::core::win32_desktop::is_start_with_windows_enabled();
                if set_start_with_windows(next).is_ok() {
                    self.state.layout.settings.start_with_windows = next;
                    self.state.mark_dirty();
                }
            }
            SettingsAction::LoadProfile(pid) => {
                if let Some(prof) = self.state.layout.profiles.iter().find(|p| p.id == pid).cloned() {
                    self.state.layout.panels = prof.panels;
                    self.state.layout.active_profile_id = Some(pid);
                    if let Some(c) = prof.grid_columns { self.state.layout.settings.grid_columns = c; }
                    if let Some(r) = prof.grid_rows { self.state.layout.settings.grid_rows = r; }
                    if let Some(g) = prof.grid_gap { self.state.layout.settings.grid_gap = g; }
                    if let Some(m) = prof.grid_margin { self.state.layout.settings.grid_margin = m; }
                    self.state.mark_dirty();
                    self.state.rebuild_folder_watchers();
                    self.state.refresh_all_panels_data();
                    self.sync_all_panels();
                    self.sync_hit_snapshot();
                }
            }
            SettingsAction::OverwriteProfile(pid) => {
                let panels = self.state.layout.panels.clone();
                let s = &self.state.layout.settings;
                let (gc, gr, gg, gm) = (Some(s.grid_columns), Some(s.grid_rows), Some(s.grid_gap), Some(s.grid_margin));
                if let Some(prof) = self.state.layout.profiles.iter_mut().find(|p| p.id == pid) {
                    prof.panels = panels;
                    prof.grid_columns = gc;
                    prof.grid_rows = gr;
                    prof.grid_gap = gg;
                    prof.grid_margin = gm;
                    self.state.mark_dirty();
                }
            }
            SettingsAction::DeleteProfile(pid) => {
                if self.state.layout.profiles.len() > 1 {
                    self.state.layout.profiles.retain(|p| p.id != pid);
                    self.state.mark_dirty();
                }
            }
            SettingsAction::FocusNewProfileName => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_field = Some(SettingsTextField::NewProfileName);
                }
            }
            SettingsAction::SaveNewProfile => {
                let name = self
                    .settings_win
                    .as_mut()
                    .map(|w| std::mem::take(&mut w.profile_name_buf))
                    .unwrap_or_default();
                let trimmed = name.trim();
                let final_name = if trimmed.is_empty() {
                    format!("Profil {}", self.state.layout.profiles.len() + 1)
                } else {
                    trimmed.to_string()
                };
                let id = format!("prof-{}", &Uuid::new_v4().to_string()[..6]);
                let s = &self.state.layout.settings;
                self.state.layout.profiles.push(LayoutProfile {
                    id: id.clone(),
                    name: final_name,
                    panels: self.state.layout.panels.clone(),
                    grid_columns: Some(s.grid_columns),
                    grid_rows: Some(s.grid_rows),
                    grid_gap: Some(s.grid_gap),
                    grid_margin: Some(s.grid_margin),
                });
                self.state.layout.active_profile_id = Some(id);
                self.state.mark_dirty();
            }
        }
    }
}
