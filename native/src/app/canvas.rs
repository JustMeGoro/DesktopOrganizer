use crate::app::drop_target::{CanvasDropTarget, FileDropPayload, WM_APP_FILES_DROPPED};
use crate::app::state::{BgEvent, MonitorHitInfo, RuntimeState, WM_APP_BG_EVENT};
use crate::app::tray::{
    TrayIcon, CMD_TRAY_AUTO_PACK, CMD_TRAY_PEEK, CMD_TRAY_QUIT, CMD_TRAY_SETTINGS,
    CMD_TRAY_TOGGLE_VISIBLE, WM_TRAY_ICON,
};
use crate::core::{
    clipboard::write_clipboard_text,
    files::{downloads_directory, scan_and_categorize_desktop},
    grid::GridMetrics,
    media::{open_media_source, MediaCmd},
    models::{
        default_quick_actions, AppLayout, LayoutProfile, PanelConfig, PanelKind, QuickActionItem,
        ReminderItem, TaskItem,
    },
    quick_actions::run_quick_action,
    store::default_panel_for_kind,
    win32_desktop::{
        configure_desktop_canvas_window, enumerate_monitors, get_autohide_taskbar_intrusion_px,
        get_cursor_pos_px, get_window_scale, hide_window_no_activate,
        is_canvas_stranded_above_apps, is_cursor_in_taskbar_zone, open_path_with_shell,
        pick_color_dialog, pick_json_file_dialog, pick_path_dialog, pin_canvas_to_bottom,
        register_global_hotkey, reveal_in_explorer, set_native_desktop_icons_visible,
        set_start_with_windows, set_window_click_through, show_window_no_activate,
        trim_process_memory, unregister_global_hotkey, MonitorInfo,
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
    panel_settings::{
        compute_popover_size, draw_panel_settings_popover, PanelPopoverAction, PanelPopoverHit,
    },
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
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
use uuid::Uuid;
use windows::{
    core::w,
    Win32::{
        Foundation::{HMODULE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::DirectComposition::{IDCompositionSurface, IDCompositionTarget, IDCompositionVisual},
        System::{
            LibraryLoader::GetModuleHandleW,
            Ole::{OleInitialize, RegisterDragDrop, RevokeDragDrop},
        },
        UI::{
            Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
            Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
                KillTimer, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor,
                SetForegroundWindow, SetTimer, SetWindowPos, TranslateMessage, CS_DBLCLKS,
                EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_SWITCHEND,
                HWND_BOTTOM, IDC_ARROW, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
                MA_NOACTIVATE, MSG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
                WINDOWPOS, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_ACTIVATE, WM_APP,
                WM_CHAR, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_HOTKEY, WM_KEYDOWN,
                WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
                WM_MOUSEWHEEL, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WM_WINDOWPOSCHANGING,
                WNDCLASSEXW,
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
const WM_APP_CLOSE_POPOVER: u32 = WM_APP + 15;
const HOTKEY_PEEK_ID: i32 = 1001;

static CANVAS_HWNDS_GLOBAL: std::sync::Mutex<Vec<isize>> = std::sync::Mutex::new(Vec::new());

fn set_global_canvas_hwnds(hwnds: Vec<isize>) {
    if let Ok(mut g) = CANVAS_HWNDS_GLOBAL.lock() {
        *g = hwnds;
    }
}

unsafe extern "system" fn win_event_zorder_hook(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _event_time: u32,
) {
    let hwnds = CANVAS_HWNDS_GLOBAL
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    if event == EVENT_SYSTEM_FOREGROUND {
        if let Some(&primary_raw) = hwnds.first() {
            if primary_raw != 0 {
                let _ = PostMessageW(
                    HWND(primary_raw as *mut std::ffi::c_void),
                    WM_APP_CLOSE_POPOVER,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        }
    }
    for raw in hwnds {
        if raw != 0 {
            let canvas = HWND(raw as *mut std::ffi::c_void);
            if is_canvas_stranded_above_apps(canvas) {
                pin_canvas_to_bottom(canvas);
            }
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
    monitor_idx: usize,
    edge: Option<ResizeEdge>, // None = moving header, Some = resizing edge
    start_mouse_x: f64,
    start_mouse_y: f64,
    orig_x: f64,
    orig_y: f64,
    orig_w: f64,
    orig_h: f64,
}

struct PanelVisualEntry {
    monitor_idx: usize,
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

struct MonitorCanvas {
    info: MonitorInfo,
    hwnd: HWND,
    _target: IDCompositionTarget,
    root_visual: IDCompositionVisual,
    work_x: f64,
    work_y: f64,
    work_w: f64,
    work_h: f64,
    scale: f64,
    grid_overlay: Option<OverlaySurface>,
    peek_pill: Option<OverlaySurface>,
}

struct PanelSettingsPopover {
    panel_id: String,
    monitor_idx: usize,
    x: f64,
    y: f64,
    w: f32,
    h: f32,
    overlay: OverlaySurface,
    hits: Vec<PanelPopoverHit>,
    hovered_local: Option<(f32, f32)>,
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
    ExportLayout,
    ImportLayout,
    BrowseQuickActionTarget,
}

pub struct DesktopApp {
    hinst: HMODULE,
    gfx: GraphicsEngine,
    monitors: Vec<MonitorCanvas>,
    _tray: TrayIcon,
    state: RuntimeState,
    drop_tx: Sender<FileDropPayload>,
    drop_rx: Receiver<FileDropPayload>,

    panel_visuals: HashMap<String, PanelVisualEntry>,
    popover: Option<PanelSettingsPopover>,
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

fn create_monitor_canvas(
    hinst: HMODULE,
    gfx: &GraphicsEngine,
    info: MonitorInfo,
    drop_tx: Sender<FileDropPayload>,
    show: bool,
) -> Result<MonitorCanvas, String> {
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CANVAS_CLASS,
            w!("DesktopOrganizer Native Canvas"),
            WS_POPUP,
            info.work_x_px,
            info.work_y_px,
            info.work_w_px,
            info.work_h_px,
            None,
            None,
            hinst,
            None,
        )
        .map_err(|e| format!("CreateWindowExW(Canvas) failed: {}", e))?
    };

    configure_desktop_canvas_window(hwnd);
    let win_scale = get_window_scale(hwnd);
    let scale = if win_scale > 0.5 { win_scale } else { info.scale.max(1.0) };

    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_BOTTOM,
            info.work_x_px,
            info.work_y_px,
            info.work_w_px,
            info.work_h_px,
            SWP_NOACTIVATE,
        );
    }

    let target = gfx.create_target_for_hwnd(hwnd)?;
    let root_visual = gfx.create_visual()?;
    unsafe {
        let _ = target.SetRoot(&root_visual);
    }

    let drop_target: windows::Win32::System::Ole::IDropTarget =
        CanvasDropTarget::new(hwnd, drop_tx).into();
    unsafe {
        let _ = RegisterDragDrop(hwnd, &drop_target);
    }

    if show {
        show_window_no_activate(hwnd);
    } else {
        hide_window_no_activate(hwnd);
    }

    let (work_x, work_y) = if info.is_primary {
        (info.work_x_px as f64 / scale, info.work_y_px as f64 / scale)
    } else {
        (0.0, 0.0)
    };
    let work_w = info.work_w_px as f64 / scale;
    let work_h = info.work_h_px as f64 / scale;

    Ok(MonitorCanvas {
        info,
        hwnd,
        _target: target,
        root_visual,
        work_x,
        work_y,
        work_w,
        work_h,
        scale,
        grid_overlay: None,
        peek_pill: None,
    })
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

    let mut state = RuntimeState::new();
    let gfx = GraphicsEngine::new()?;
    let (drop_tx, drop_rx) = mpsc::channel();
    let mon_infos = enumerate_monitors(state.layout.settings.taskbar_padding);
    state.monitor_ids = mon_infos.iter().map(|m| m.id.clone()).collect();
    let mut monitors = Vec::with_capacity(mon_infos.len());
    for info in mon_infos {
        monitors.push(create_monitor_canvas(
            hinst,
            &gfx,
            info,
            drop_tx.clone(),
            state.layout.panels_visible,
        )?);
    }

    let primary_hwnd = monitors[0].hwnd;
    let tray = TrayIcon::add(primary_hwnd);

    let mut app = Box::new(DesktopApp {
        hinst,
        gfx,
        monitors,
        _tray: tray,
        state,
        drop_tx,
        drop_rx,
        panel_visuals: HashMap::new(),
        popover: None,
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

    app.state.start_background_workers(primary_hwnd);
    app.sync_all_panels();
    app.sync_hit_snapshot();

    // Start ultra-lightweight click-through cursor + Z-order safety-net worker
    set_global_canvas_hwnds(app.monitors.iter().map(|m| m.hwnd.0 as isize).collect());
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
    start_click_through_worker(primary_hwnd, app.state.hit_snapshot.clone());

    // Register configured global hotkey for Desktop Peek
    register_global_hotkey(primary_hwnd, HOTKEY_PEEK_ID, &app.state.layout.settings.peek_hotkey);

    // 1-second low-overhead maintenance timer (clock minute, pomodoro, debounced JSON save)
    unsafe {
        SetTimer(primary_hwnd, TIMER_TICK_ID, 1000, None);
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
    }

    APP_CELL.with(|cell| {
        if let Some(mut app) = cell.borrow_mut().take() {
            unregister_global_hotkey(app.primary_hwnd(), HOTKEY_PEEK_ID);
            for m in &app.monitors {
                unsafe {
                    let _ = RevokeDragDrop(m.hwnd);
                }
            }
            app.state.flush_if_due(true);
            set_native_desktop_icons_visible(true);
        }
    });

    Ok(())
}

fn start_click_through_worker(
    primary_hwnd: HWND,
    snapshot: std::sync::Arc<std::sync::Mutex<crate::app::state::HitSnapshot>>,
) {
    let primary_raw = primary_hwnd.0 as isize;
    std::thread::spawn(move || {
        let mut last_ct: HashMap<isize, bool> = HashMap::new();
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
                for mon in &snap.monitors {
                    if last_ct.get(&mon.hwnd_raw).copied() != Some(true) {
                        set_window_click_through(
                            HWND(mon.hwnd_raw as *mut std::ffi::c_void),
                            true,
                        );
                        last_ct.insert(mon.hwnd_raw, true);
                    }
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
                        let canvas_h = HWND(primary_raw as *mut std::ffi::c_void);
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
                    let canvas_h = HWND(primary_raw as *mut std::ffi::c_void);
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

            // Safety net every ~75ms: if Win+D / Alt+Tab / Win+Tab spam left any owned canvas
            // stranded above a visible app window, immediately re-pin it to HWND_BOTTOM!
            if zorder_tick % 6 == 0 {
                for mon in &snap.monitors {
                    let canvas_h = HWND(mon.hwnd_raw as *mut std::ffi::c_void);
                    if is_canvas_stranded_above_apps(canvas_h) {
                        unsafe {
                            let _ = PostMessageW(canvas_h, WM_APP_ENSURE_BOTTOM, WPARAM(0), LPARAM(0));
                        }
                    }
                }
            }

            let cursor = get_cursor_pos_px();
            for mon in &snap.monitors {
                let over_interactive = if snap.interactive_override {
                    true
                } else if let Some((px, py)) = cursor {
                    let inside_mon = px >= mon.work_x_px
                        && px < mon.work_x_px + mon.work_w_px
                        && py >= mon.work_y_px
                        && py < mon.work_y_px + mon.work_h_px;
                    if !inside_mon {
                        false
                    } else if mon.is_primary
                        && is_autohide
                        && is_cursor_in_taskbar_zone(px, py, tb_edge, tb_intr_px)
                    {
                        false
                    } else {
                        let s = mon.scale.max(1.0);
                        let lx = (px - mon.work_x_px) as f64 / s + mon.work_x;
                        let ly = (py - mon.work_y_px) as f64 / s + mon.work_y;

                        if snap.peek_mode {
                            let pill_x = mon.work_x + mon.work_w - 196.0;
                            let pill_y = mon.work_y + 14.0;
                            lx >= pill_x
                                && lx <= pill_x + 182.0
                                && ly >= pill_y
                                && ly <= pill_y + 42.0
                        } else {
                            mon.panel_rects.iter().any(|&(rx, ry, rw, rh)| {
                                lx >= rx - 6.0
                                    && lx <= rx + rw + 6.0
                                    && ly >= ry - 6.0
                                    && ly <= ry + rh + 6.0
                            })
                        }
                    }
                } else {
                    false
                };

                let click_through = !over_interactive;
                if last_ct.get(&mon.hwnd_raw).copied() != Some(click_through) {
                    set_window_click_through(
                        HWND(mon.hwnd_raw as *mut std::ffi::c_void),
                        click_through,
                    );
                    last_ct.insert(mon.hwnd_raw, click_through);
                }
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
                if let Some(mon_idx) = app.monitor_index_for_hwnd(hwnd) {
                    handled = app.handle_canvas_msg(mon_idx, hwnd, msg, wparam, lparam);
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
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.primary_hwnd())).unwrap_or_default());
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
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.primary_hwnd())).unwrap_or_default());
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
            let owner = APP_CELL.with(|c| c.try_borrow().ok().and_then(|b| b.as_ref().map(|a| a.primary_hwnd())).unwrap_or_default());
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
                    b.as_ref().map(|a| a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or_else(|| a.primary_hwnd()))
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
                    b.as_ref().map(|a| a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or_else(|| a.primary_hwnd()))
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
                        app.place_new_panel_on_monitor(0, &id);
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
                            let h = a.settings_win.as_ref().map(|w| w.hwnd).unwrap_or_else(|| a.primary_hwnd());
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
        PendingModal::ExportLayout => {
            let owner = APP_CELL.with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| {
                        b.as_ref().map(|a| {
                            a.settings_win
                                .as_ref()
                                .map(|w| w.hwnd)
                                .unwrap_or_else(|| a.primary_hwnd())
                        })
                    })
                    .unwrap_or_default()
            });
            if let Some(path) = pick_json_file_dialog(owner, true) {
                APP_CELL.with(|c| {
                    if let Ok(b) = c.try_borrow() {
                        if let Some(app) = b.as_ref() {
                            if let Ok(json) = serde_json::to_string_pretty(&app.state.layout) {
                                let _ = std::fs::write(path, json);
                            }
                        }
                    }
                });
            }
        }
        PendingModal::ImportLayout => {
            let owner = APP_CELL.with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| {
                        b.as_ref().map(|a| {
                            a.settings_win
                                .as_ref()
                                .map(|w| w.hwnd)
                                .unwrap_or_else(|| a.primary_hwnd())
                        })
                    })
                    .unwrap_or_default()
            });
            if let Some(path) = pick_json_file_dialog(owner, false) {
                if let Ok(raw) = std::fs::read_to_string(&path) {
                    if let Ok(imported) = serde_json::from_str::<AppLayout>(&raw) {
                        APP_CELL.with(|c| {
                            if let Ok(mut b) = c.try_borrow_mut() {
                                if let Some(app) = b.as_mut() {
                                    app.close_panel_popover();
                                    app.state.layout = imported;
                                    let phwnd = app.primary_hwnd();
                                    register_global_hotkey(
                                        phwnd,
                                        HOTKEY_PEEK_ID,
                                        &app.state.layout.settings.peek_hotkey,
                                    );
                                    app.state.mark_dirty();
                                    app.state.rebuild_folder_watchers();
                                    app.state.refresh_all_panels_data();
                                    app.sync_all_panels();
                                    app.sync_hit_snapshot();
                                    app.refresh_settings_if_open();
                                }
                            }
                        });
                    }
                }
            }
        }
        PendingModal::BrowseQuickActionTarget => {
            let owner = APP_CELL.with(|c| {
                c.try_borrow()
                    .ok()
                    .and_then(|b| {
                        b.as_ref().map(|a| {
                            a.settings_win
                                .as_ref()
                                .map(|w| w.hwnd)
                                .unwrap_or_else(|| a.primary_hwnd())
                        })
                    })
                    .unwrap_or_default()
            });
            if let Some(path) = pick_path_dialog(owner, false, false) {
                APP_CELL.with(|c| {
                    if let Ok(mut b) = c.try_borrow_mut() {
                        if let Some(app) = b.as_mut() {
                            if let Some(ref mut win) = app.settings_win {
                                win.qa_target_buf = path.clone();
                                if win.qa_label_buf.trim().is_empty() {
                                    if let Some(stem) = std::path::Path::new(&path).file_stem() {
                                        win.qa_label_buf = stem.to_string_lossy().to_string();
                                    }
                                }
                            }
                            app.refresh_settings_if_open();
                        }
                    }
                });
            }
        }
    }
}

impl DesktopApp {
    fn primary_hwnd(&self) -> HWND {
        self.monitors[0].hwnd
    }

    fn monitor_index_for_hwnd(&self, hwnd: HWND) -> Option<usize> {
        self.monitors.iter().position(|m| m.hwnd == hwnd)
    }

    fn panel_monitor_idx(&self, panel: &PanelConfig) -> Option<usize> {
        match panel.monitor_id.as_deref() {
            None => Some(0),
            Some(id) => self.monitors.iter().position(|m| m.info.id == id),
        }
    }

    fn grid_metrics_for_monitor(&self, mon_idx: usize) -> GridMetrics {
        let m = &self.monitors[mon_idx];
        GridMetrics::from_work_area(
            m.work_x,
            m.work_y,
            m.work_w,
            m.work_h,
            &self.state.layout.settings,
        )
    }

    fn place_new_panel_on_monitor(&mut self, mon_idx: usize, panel_id: &str) {
        let metrics = self.grid_metrics_for_monitor(mon_idx);
        let mut mon_panels: Vec<PanelConfig> = self
            .state
            .layout
            .panels
            .iter()
            .filter(|p| self.panel_monitor_idx(p) == Some(mon_idx))
            .cloned()
            .collect();
        metrics.place_new_panel(&mut mon_panels, panel_id);
        for updated in mon_panels {
            if let Some(orig) = self.state.panel_by_id_mut(&updated.id) {
                orig.x = updated.x;
                orig.y = updated.y;
                orig.width = updated.width;
                orig.height = updated.height;
            }
        }
    }

    fn resolve_collisions_on_monitor(&mut self, mon_idx: usize, priority_id: Option<&str>) {
        let metrics = self.grid_metrics_for_monitor(mon_idx);
        let mut mon_panels: Vec<PanelConfig> = self
            .state
            .layout
            .panels
            .iter()
            .filter(|p| self.panel_monitor_idx(p) == Some(mon_idx))
            .cloned()
            .collect();
        metrics.resolve_collisions(&mut mon_panels, priority_id);
        for updated in mon_panels {
            if let Some(orig) = self.state.panel_by_id_mut(&updated.id) {
                orig.x = updated.x;
                orig.y = updated.y;
                orig.width = updated.width;
                orig.height = updated.height;
            }
        }
    }

    fn sync_hit_snapshot(&self) {
        let mut mon_hits = Vec::with_capacity(self.monitors.len());
        for (idx, mon) in self.monitors.iter().enumerate() {
            let mut rects: Vec<(f64, f64, f64, f64)> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| self.panel_monitor_idx(p) == Some(idx))
                .map(|p| {
                    let h = if p.collapsed { 38.0 } else { p.height };
                    (p.x, p.y, p.width, h)
                })
                .collect();
            if let Some(ref pop) = self.popover {
                if pop.monitor_idx == idx {
                    rects.push((pop.x, pop.y, pop.w as f64, pop.h as f64));
                }
            }
            mon_hits.push(MonitorHitInfo {
                hwnd_raw: mon.hwnd.0 as isize,
                is_primary: mon.info.is_primary,
                work_x_px: mon.info.work_x_px,
                work_y_px: mon.info.work_y_px,
                work_w_px: mon.info.work_w_px,
                work_h_px: mon.info.work_h_px,
                work_x: mon.work_x,
                work_y: mon.work_y,
                work_w: mon.work_w,
                work_h: mon.work_h,
                scale: mon.scale,
                panel_rects: rects,
            });
        }
        self.state.sync_hit_snapshot(
            mon_hits,
            self.peek_mode,
            self.drag.is_some() || self.state.active_input.is_some(),
        );
    }

    fn sync_work_area(&mut self) {
        self.close_panel_popover();
        let new_infos = enumerate_monitors(self.state.layout.settings.taskbar_padding);
        if new_infos.is_empty() {
            return;
        }

        // 1. Update primary monitor (index 0) in-place so tray & timers stay bound to it
        let primary_info = new_infos[0].clone();
        {
            let m0 = &mut self.monitors[0];
            m0.info = primary_info.clone();
            let ws = get_window_scale(m0.hwnd);
            m0.scale = if ws > 0.5 { ws } else { primary_info.scale.max(1.0) };
            m0.work_x = primary_info.work_x_px as f64 / m0.scale;
            m0.work_y = primary_info.work_y_px as f64 / m0.scale;
            m0.work_w = primary_info.work_w_px as f64 / m0.scale;
            m0.work_h = primary_info.work_h_px as f64 / m0.scale;
            unsafe {
                let _ = SetWindowPos(
                    m0.hwnd,
                    HWND_BOTTOM,
                    primary_info.work_x_px,
                    primary_info.work_y_px,
                    primary_info.work_w_px,
                    primary_info.work_h_px,
                    SWP_NOACTIVATE,
                );
            }
        }

        // 2. Reconcile secondary monitors (indices 1..)
        let mut old_secondary: Vec<MonitorCanvas> = self.monitors.drain(1..).collect();
        // Detach any panel visuals currently attached to secondary monitors so we can re-attach cleanly
        let sec_panel_ids: Vec<String> = self
            .panel_visuals
            .iter()
            .filter(|(_, e)| e.monitor_idx > 0)
            .map(|(id, _)| id.clone())
            .collect();
        for id in sec_panel_ids {
            if let Some(entry) = self.panel_visuals.remove(&id) {
                if let Some(old_m) = old_secondary.get(entry.monitor_idx - 1) {
                    unsafe {
                        let _ = old_m.root_visual.RemoveVisual(&entry.visual);
                    }
                }
            }
        }

        for info in new_infos.into_iter().skip(1) {
            if let Some(pos) = old_secondary.iter().position(|m| m.info.id == info.id) {
                let mut existing = old_secondary.remove(pos);
                existing.info = info.clone();
                let ws = get_window_scale(existing.hwnd);
                existing.scale = if ws > 0.5 { ws } else { info.scale.max(1.0) };
                existing.work_x = 0.0;
                existing.work_y = 0.0;
                existing.work_w = info.work_w_px as f64 / existing.scale;
                existing.work_h = info.work_h_px as f64 / existing.scale;
                unsafe {
                    let _ = SetWindowPos(
                        existing.hwnd,
                        HWND_BOTTOM,
                        info.work_x_px,
                        info.work_y_px,
                        info.work_w_px,
                        info.work_h_px,
                        SWP_NOACTIVATE,
                    );
                }
                self.monitors.push(existing);
            } else if let Ok(created) = create_monitor_canvas(
                self.hinst,
                &self.gfx,
                info,
                self.drop_tx.clone(),
                self.state.layout.panels_visible,
            ) {
                self.monitors.push(created);
            }
        }

        // Destroy any disconnected secondary monitor windows cleanly
        for removed in old_secondary {
            unsafe {
                let _ = RevokeDragDrop(removed.hwnd);
                let _ = DestroyWindow(removed.hwnd);
            }
        }

        self.state.monitor_ids = self.monitors.iter().map(|m| m.info.id.clone()).collect();
        set_global_canvas_hwnds(self.monitors.iter().map(|m| m.hwnd.0 as isize).collect());
        self.sync_all_panels();
        self.sync_hit_snapshot();
        self.refresh_settings_if_open();
    }

    /// Reconciles per-panel DirectComposition visuals with `self.state.layout.panels`
    /// and redraws every visible panel cleanly across all connected monitors.
    fn sync_all_panels(&mut self) {
        self.state.sync_active_widget_flags();
        let current_ids: Vec<String> = self
            .state
            .layout
            .panels
            .iter()
            .filter(|p| self.panel_monitor_idx(p).is_some())
            .map(|p| p.id.clone())
            .collect();

        // Remove visuals for deleted or disconnected-monitor panels
        let stale: Vec<String> = self
            .panel_visuals
            .keys()
            .filter(|id| !current_ids.contains(id))
            .cloned()
            .collect();
        for id in stale {
            if let Some(entry) = self.panel_visuals.remove(&id) {
                if let Some(mon) = self.monitors.get(entry.monitor_idx) {
                    unsafe {
                        let _ = mon.root_visual.RemoveVisual(&entry.visual);
                    }
                }
            }
        }

        for id in &current_ids {
            self.redraw_panel(id);
        }

        self.sync_grid_overlay_visual();
        self.sync_peek_pill_visual();
        self.redraw_popover();
        self.gfx.commit();
    }

    fn panel_peek_offset(&self, mon_idx: usize, panel: &PanelConfig) -> (f64, f64) {
        if self.peek_progress <= 0.001 {
            return (0.0, 0.0);
        }
        let m = &self.monitors[mon_idx];
        let t = self.peek_progress as f64;
        // Ease-out cubic
        let eased = 1.0 - (1.0 - t).powi(3);
        let cx = panel.x + panel.width * 0.5;
        let cy = panel.y + panel.height * 0.5;
        let dl = cx - m.work_x;
        let dr = (m.work_x + m.work_w) - cx;
        let dt = cy - m.work_y;
        let db = (m.work_y + m.work_h) - cy;
        let min_d = dl.min(dr).min(dt).min(db);
        if (min_d - dl).abs() < 0.5 {
            (-(panel.x - m.work_x + panel.width + 40.0) * eased, 0.0)
        } else if (min_d - dr).abs() < 0.5 {
            (((m.work_x + m.work_w) - panel.x + 40.0) * eased, 0.0)
        } else if (min_d - dt).abs() < 0.5 {
            (0.0, -(panel.y - m.work_y + panel.height + 40.0) * eased)
        } else {
            (0.0, ((m.work_y + m.work_h) - panel.y + 40.0) * eased)
        }
    }

    /// Computes effective rendered `(x, y, w, h)` for a panel, cleanly shrinking any panel that
    /// reaches into a popped-up auto-hide taskbar WITHOUT shifting it into panels above it!
    fn effective_panel_rect(&self, mon_idx: usize, panel: &PanelConfig) -> (f64, f64, f64, f64) {
        let mut x = panel.x;
        let mut y = panel.y;
        let mut w = panel.width;
        let mut h = if panel.collapsed {
            (HEADER_HEIGHT + 2.0) as f64
        } else {
            panel.height
        };

        let m = &self.monitors[mon_idx];
        if mon_idx == 0 && self.taskbar_intrusion_cur > 0.5 && !self.peek_mode && !panel.collapsed {
            let intr = self.taskbar_intrusion_cur;
            let margin = (self.state.layout.settings.grid_margin as f64).clamp(6.0, 20.0);
            match self.taskbar_edge {
                // ABE_BOTTOM = 3: shrink bottom panels so they never overlap upper panels!
                3 => {
                    let tb_top = (m.work_y + m.work_h) - intr - margin * 0.5;
                    if y + h > tb_top {
                        h = (tb_top - y).max(76.0);
                    }
                }
                // ABE_TOP = 1
                1 => {
                    let tb_bot = m.work_y + intr + margin * 0.5;
                    if y < tb_bot {
                        let trim = (tb_bot - y).min((h - 76.0).max(0.0));
                        y += trim;
                        h -= trim;
                    }
                }
                // ABE_LEFT = 0
                0 => {
                    let tb_right = m.work_x + intr + margin * 0.5;
                    if x < tb_right {
                        let trim = (tb_right - x).min((w - 140.0).max(0.0));
                        x += trim;
                        w -= trim;
                    }
                }
                // ABE_RIGHT = 2
                2 => {
                    let tb_left = (m.work_x + m.work_w) - intr - margin * 0.5;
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
            let Some(mon_idx) = self.panel_monitor_idx(panel) else {
                continue;
            };
            let m = &self.monitors[mon_idx];
            let (px, py) = self.panel_peek_offset(mon_idx, panel);
            let (ex, ey, _, _) = self.effective_panel_rect(mon_idx, panel);
            if let Some(entry) = self.panel_visuals.get_mut(&panel.id) {
                let x_px = ((ex - m.work_x + px) * m.scale).round() as f32;
                let y_px = ((ey - m.work_y + py) * m.scale).round() as f32;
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
        let Some(mon_idx) = self.panel_monitor_idx(&panel) else {
            return;
        };
        let (work_x, work_y, scale) = {
            let m = &self.monitors[mon_idx];
            (m.work_x, m.work_y, m.scale)
        };

        // Keep the backing GPU surface allocated at the panel's FULL saved size so smooth
        // taskbar shrink/expand animations NEVER reallocate IDCompositionSurface (zero flicker!).
        let full_h = if panel.collapsed {
            (HEADER_HEIGHT + 2.0) as f64
        } else {
            panel.height
        };
        let sw = ((panel.width * scale).ceil() as u32).max(20);
        let sh = ((full_h * scale).ceil() as u32).max(20);

        let (ex, ey, ew, eh) = self.effective_panel_rect(mon_idx, &panel);
        panel.x = ex;
        panel.y = ey;
        panel.width = ew;
        if !panel.collapsed {
            panel.height = eh;
        }

        // If panel moved to a different monitor, detach from old monitor's root_visual first
        if let Some(existing_mon) = self.panel_visuals.get(panel_id).map(|e| e.monitor_idx) {
            if existing_mon != mon_idx {
                if let Some(old_entry) = self.panel_visuals.remove(panel_id) {
                    if let Some(old_m) = self.monitors.get(existing_mon) {
                        unsafe {
                            let _ = old_m.root_visual.RemoveVisual(&old_entry.visual);
                        }
                    }
                }
            }
        }

        // Ensure visual + surface exist and match full saved size
        if !self.panel_visuals.contains_key(panel_id) {
            if let (Ok(visual), Ok(surface)) = (self.gfx.create_visual(), self.gfx.create_surface(sw, sh)) {
                unsafe {
                    let _ = visual.SetContent(&surface);
                    let _ = self.monitors[mon_idx].root_visual.AddVisual(&visual, true, None);
                }
                self.panel_visuals.insert(
                    panel_id.to_string(),
                    PanelVisualEntry {
                        monitor_idx: mon_idx,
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

        let (ox, oy) = self.panel_peek_offset(mon_idx, &panel);
        let theme = ResolvedTheme::from_settings(&self.state.layout.settings);
        let is_hovered = self.hovered_panel.as_deref() == Some(panel_id);
        let hovered_pt = if is_hovered { self.hovered_local } else { None };
        let settings_open = self
            .popover
            .as_ref()
            .map(|pop| pop.panel_id == panel_id)
            .unwrap_or(false);
        let editing_title = self.state.active_input.as_ref().and_then(|inp| {
            if matches!(inp.target, InputTarget::PanelTitle(ref id) if id == panel_id) {
                Some(inp.text.as_str())
            } else {
                None
            }
        });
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

            let x_px = ((panel.x - work_x + ox) * scale).round() as f32;
            let y_px = ((panel.y - work_y + oy) * scale).round() as f32;
            unsafe {
                let _ = entry.visual.SetOffsetX2(x_px);
                let _ = entry.visual.SetOffsetY2(y_px);
            }

            entry.hits.clear();
            let hits_ref = &mut entry.hits;
            self.gfx
                .draw_to_surface(&entry.surface, scale as f32, |p| {
                    let chrome = draw_panel_chrome(
                        p,
                        &panel,
                        &self.state.media_info,
                        &theme,
                        hovered_pt,
                        is_hovered,
                        settings_open,
                        editing_title,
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

    fn open_panel_popover(&mut self, panel_id: &str) {
        // Toggle off if already open for this panel
        if self
            .popover
            .as_ref()
            .map(|p| p.panel_id == panel_id)
            .unwrap_or(false)
        {
            self.close_panel_popover();
            self.gfx.commit();
            self.sync_hit_snapshot();
            return;
        }
        self.close_panel_popover();

        let Some(panel) = self.state.panel_by_id(panel_id).cloned() else {
            return;
        };
        let Some(mon_idx) = self.panel_monitor_idx(&panel) else {
            return;
        };

        let mon_infos: Vec<MonitorInfo> = self.monitors.iter().map(|m| m.info.clone()).collect();
        let (pw, ph) = compute_popover_size(&panel, &mon_infos);
        let m = &self.monitors[mon_idx];

        // Anchor below the right side of the panel header, clamped cleanly inside monitor work area
        let raw_x = panel.x + panel.width - pw as f64 - 8.0;
        let raw_y = panel.y + HEADER_HEIGHT as f64 + 6.0;
        let x = raw_x
            .clamp(m.work_x + 8.0, (m.work_x + m.work_w - pw as f64 - 8.0).max(m.work_x + 8.0));
        let y = if raw_y + ph as f64 <= m.work_y + m.work_h - 8.0 {
            raw_y
        } else {
            (panel.y - ph as f64 - 6.0)
                .clamp(m.work_y + 8.0, (m.work_y + m.work_h - ph as f64 - 8.0).max(m.work_y + 8.0))
        };

        let sw = ((pw as f64 * m.scale).ceil() as u32).max(40);
        let sh = ((ph as f64 * m.scale).ceil() as u32).max(40);

        if let (Ok(visual), Ok(surface)) = (self.gfx.create_visual(), self.gfx.create_surface(sw, sh)) {
            unsafe {
                let _ = visual.SetContent(&surface);
                // DirectComposition: insertAbove=false + referenceVisual=None puts visual ON TOP of all siblings!
                let _ = self.monitors[mon_idx].root_visual.AddVisual(&visual, false, None);
            }
            self.popover = Some(PanelSettingsPopover {
                panel_id: panel_id.to_string(),
                monitor_idx: mon_idx,
                x,
                y,
                w: pw,
                h: ph,
                overlay: OverlaySurface {
                    visual,
                    surface,
                    surf_w: sw,
                    surf_h: sh,
                },
                hits: Vec::new(),
                hovered_local: None,
            });
            self.redraw_panel(panel_id);
            self.redraw_popover();
            self.gfx.commit();
            self.sync_hit_snapshot();
        }
    }

    fn close_panel_popover(&mut self) {
        if let Some(pop) = self.popover.take() {
            if let Some(mon) = self.monitors.get(pop.monitor_idx) {
                unsafe {
                    let _ = mon.root_visual.RemoveVisual(&pop.overlay.visual);
                }
            }
            self.redraw_panel(&pop.panel_id);
        }
    }

    fn redraw_popover(&mut self) {
        let Some(ref mut pop) = self.popover else {
            return;
        };
        let Some(panel) = self.state.panel_by_id(&pop.panel_id).cloned() else {
            self.close_panel_popover();
            return;
        };
        let Some(mon) = self.monitors.get(pop.monitor_idx) else {
            self.close_panel_popover();
            return;
        };

        let mon_infos: Vec<MonitorInfo> = self.monitors.iter().map(|m| m.info.clone()).collect();
        let theme = ResolvedTheme::from_settings(&self.state.layout.settings);
        let x_px = ((pop.x - mon.work_x) * mon.scale).round() as f32;
        let y_px = ((pop.y - mon.work_y) * mon.scale).round() as f32;
        unsafe {
            let _ = pop.overlay.visual.SetOffsetX2(x_px);
            let _ = pop.overlay.visual.SetOffsetY2(y_px);
        }

        let pw = pop.w;
        let ph = pop.h;
        let hov = pop.hovered_local;
        let mut new_hits = Vec::new();
        self.gfx
            .draw_to_surface(&pop.overlay.surface, mon.scale as f32, |p| {
                new_hits = draw_panel_settings_popover(
                    p,
                    pw,
                    ph,
                    &panel,
                    &self.state.layout.settings,
                    &mon_infos,
                    &theme,
                    hov,
                );
            });
        pop.hits = new_hits;
    }

    fn move_panel_to_monitor(&mut self, panel_id: &str, target_monitor_id: Option<String>) {
        let target_idx = match target_monitor_id.as_deref() {
            None => 0,
            Some(id) => match self.monitors.iter().position(|m| m.info.id == id) {
                Some(i) => i,
                None => return,
            },
        };
        let already_there = self
            .state
            .panel_by_id(panel_id)
            .and_then(|p| self.panel_monitor_idx(p))
            == Some(target_idx);
        if already_there {
            self.close_panel_popover();
            self.gfx.commit();
            self.sync_hit_snapshot();
            return;
        }

        self.close_panel_popover();
        if let Some(p) = self.state.panel_by_id_mut(panel_id) {
            p.monitor_id = target_monitor_id;
            let m = &self.monitors[target_idx];
            // Clamp panel size so moving from a larger display to a smaller one never overflows
            let max_w = (m.work_w - 32.0).max(160.0);
            let max_h = (m.work_h - 32.0).max(90.0);
            p.width = p.width.clamp(160.0, max_w).round();
            p.height = p.height.clamp(90.0, max_h).round();
            p.x = (m.work_x + 16.0).round();
            p.y = (m.work_y + 16.0).round();
        }
        if self.state.layout.settings.grid_snap_enabled {
            self.place_new_panel_on_monitor(target_idx, panel_id);
        }
        self.state.mark_dirty();
        self.sync_all_panels();
        self.sync_hit_snapshot();
        self.refresh_settings_if_open();
    }

    fn execute_popover_action(&mut self, panel_id: &str, action: PanelPopoverAction) {
        match action {
            PanelPopoverAction::Close => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            PanelPopoverAction::RenamePanel => {
                self.close_panel_popover();
                let cur_title = self
                    .state
                    .panel_by_id(panel_id)
                    .map(|p| p.title.clone())
                    .unwrap_or_default();
                self.state.active_input = Some(ActiveInput::new(
                    InputTarget::PanelTitle(panel_id.to_string()),
                    cur_title,
                    false,
                ));
                self.focus_canvas_for_typing();
                self.redraw_panel(panel_id);
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            PanelPopoverAction::MoveToMonitor(mon_id) => {
                self.move_panel_to_monitor(panel_id, mon_id);
            }
            PanelPopoverAction::ToggleMonitorBattery => {
                self.state.layout.settings.show_battery_in_monitor =
                    !self.state.layout.settings.show_battery_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::ToggleMonitorDisks => {
                self.state.layout.settings.show_disks_in_monitor =
                    !self.state.layout.settings.show_disks_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::ToggleMonitorTemp => {
                self.state.layout.settings.show_temp_in_monitor =
                    !self.state.layout.settings.show_temp_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::ToggleMonitorGpu => {
                self.state.layout.settings.show_gpu_in_monitor =
                    !self.state.layout.settings.show_gpu_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::ToggleMonitorNetwork => {
                self.state.layout.settings.show_network_in_monitor =
                    !self.state.layout.settings.show_network_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::ToggleMonitorUptime => {
                self.state.layout.settings.show_uptime_in_monitor =
                    !self.state.layout.settings.show_uptime_in_monitor;
                self.state.mark_dirty();
                self.sync_all_panels();
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::TogglePanelViewMode => {
                self.execute_hit_action(panel_id, HitAction::TogglePanelViewMode);
                self.redraw_popover();
                self.gfx.commit();
            }
            PanelPopoverAction::PickPortalFolder => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.pending_modal = Some(PendingModal::PickPortalFolder(panel_id.to_string()));
            }
            PanelPopoverAction::AddFilesToContainer => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.pending_modal = Some(PendingModal::PickContainerFile(panel_id.to_string()));
            }
            PanelPopoverAction::EditWeatherCity => {
                self.close_panel_popover();
                self.execute_hit_action(panel_id, HitAction::EditCity);
            }
            PanelPopoverAction::RefreshWeather => {
                self.execute_hit_action(panel_id, HitAction::RefreshWeather);
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            PanelPopoverAction::ToggleScheduleMode => {
                self.execute_hit_action(panel_id, HitAction::ToggleScheduleImageMode);
                self.redraw_popover();
                self.gfx.commit();
            }
            PanelPopoverAction::PickScheduleImage => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.pending_modal = Some(PendingModal::PickScheduleImage);
            }
            PanelPopoverAction::CalendarRefreshIcs => {
                self.execute_hit_action(panel_id, HitAction::CalendarRefreshIcs);
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            PanelPopoverAction::FavoritesBrowseApp => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.pending_modal = Some(PendingModal::PickFavoritesApp(panel_id.to_string()));
            }
            PanelPopoverAction::ClipboardClearUnpinned => {
                self.execute_hit_action(panel_id, HitAction::ClipboardClearUnpinned);
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
            PanelPopoverAction::PomodoroPreset(m) => {
                self.execute_hit_action(panel_id, HitAction::PomodoroPreset(m));
            }
            PanelPopoverAction::PomodoroReset => {
                self.execute_hit_action(panel_id, HitAction::PomodoroReset);
            }
            PanelPopoverAction::OpenQuickActionsConfig => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.open_or_focus_settings();
                if let Some(ref mut win) = self.settings_win {
                    win.active_tab = 0;
                    win.expanded_widget_cfg = Some(PanelKind::QuickDock);
                    win.scroll_y = 180.0;
                }
                self.refresh_settings_if_open();
            }
            PanelPopoverAction::OpenGlobalSettings => {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
                self.open_or_focus_settings();
            }
        }
    }

    fn sync_grid_overlay_visual(&mut self) {
        let show_global = self.state.layout.settings.show_grid_overlay
            && !self.state.layout.settings.lock_layout;
        let drag_mon = self.drag.as_ref().map(|d| d.monitor_idx);
        let show_drag = self.drag.is_some() && self.state.layout.settings.grid_snap_enabled;

        let mon_count = self.monitors.len();
        for idx in 0..mon_count {
            let show_this = !self.peek_mode
                && (show_global || (show_drag && drag_mon == Some(idx)));

            if !show_this {
                if let Some(ov) = self.monitors[idx].grid_overlay.take() {
                    unsafe {
                        let _ = self.monitors[idx].root_visual.RemoveVisual(&ov.visual);
                    }
                }
                continue;
            }

            let (wx, wy, ww, wh, scale) = {
                let m = &self.monitors[idx];
                (m.work_x, m.work_y, m.work_w, m.work_h, m.scale)
            };
            let sw = ((ww * scale).ceil() as u32).max(100);
            let sh = ((wh * scale).ceil() as u32).max(100);

            let needs_recreate = self.monitors[idx]
                .grid_overlay
                .as_ref()
                .map(|o| o.surf_w != sw || o.surf_h != sh)
                .unwrap_or(true);
            if needs_recreate {
                if let Some(old) = self.monitors[idx].grid_overlay.take() {
                    unsafe {
                        let _ = self.monitors[idx].root_visual.RemoveVisual(&old.visual);
                    }
                }
                if let (Ok(visual), Ok(surface)) =
                    (self.gfx.create_visual(), self.gfx.create_surface(sw, sh))
                {
                    unsafe {
                        let _ = visual.SetContent(&surface);
                        // insertAbove=true + referenceVisual=None puts grid overlay BEHIND all panels
                        let _ = self.monitors[idx].root_visual.AddVisual(&visual, true, None);
                    }
                    self.monitors[idx].grid_overlay = Some(OverlaySurface {
                        visual,
                        surface,
                        surf_w: sw,
                        surf_h: sh,
                    });
                }
            }

            let metrics = GridMetrics::from_work_area(
                wx,
                wy,
                ww,
                wh,
                &self.state.layout.settings,
            );
            let snap_preview = self.drag.as_ref().and_then(|d| {
                if d.monitor_idx != idx {
                    return None;
                }
                self.state
                    .panel_by_id(&d.panel_id)
                    .map(|pn| metrics.snap_cells(pn.x, pn.y, pn.width, pn.height))
            });

            if let Some(ref ov) = self.monitors[idx].grid_overlay {
                let r = self.state.layout.settings.corner_radius as f32;
                self.gfx.draw_to_surface(&ov.surface, scale as f32, |p| {
                    for row in 0..metrics.rows {
                        for col in 0..metrics.cols {
                            let (cx, cy, cw, ch) = metrics.cell_rect(col, row, 1, 1);
                            let rect =
                                RectF::new((cx - wx) as f32, (cy - wy) as f32, cw as f32, ch as f32);
                            p.stroke_rounded_rect(rect, r, Rgba::from_u8(255, 255, 255, 0.12), 1.0);
                        }
                    }
                    if let Some((sc, sr, scs, srs)) = snap_preview {
                        let (cx, cy, cw, ch) = metrics.cell_rect(sc, sr, scs, srs);
                        let rect =
                            RectF::new((cx - wx) as f32, (cy - wy) as f32, cw as f32, ch as f32);
                        p.fill_rounded_rect(rect, r, Rgba::from_u8(56, 189, 248, 0.18));
                        p.stroke_rounded_rect(rect, r, Rgba::from_u8(56, 189, 248, 0.78), 2.0);
                    }
                });
            }
        }
    }

    fn sync_peek_pill_visual(&mut self) {
        let mon_count = self.monitors.len();
        for idx in 0..mon_count {
            if !self.peek_mode {
                if let Some(pill) = self.monitors[idx].peek_pill.take() {
                    unsafe {
                        let _ = self.monitors[idx].root_visual.RemoveVisual(&pill.visual);
                    }
                }
                continue;
            }

            let pw = 182.0f32;
            let ph = 42.0f32;
            let scale = self.monitors[idx].scale;
            let sw = (pw * scale as f32).ceil() as u32;
            let sh = (ph * scale as f32).ceil() as u32;

            if self.monitors[idx].peek_pill.is_none() {
                if let (Ok(visual), Ok(surface)) =
                    (self.gfx.create_visual(), self.gfx.create_surface(sw, sh))
                {
                    unsafe {
                        let _ = visual.SetContent(&surface);
                        // insertAbove=false + referenceVisual=None puts peek pill ON TOP of all panels
                        let _ = self.monitors[idx].root_visual.AddVisual(&visual, false, None);
                    }
                    self.monitors[idx].peek_pill = Some(OverlaySurface {
                        visual,
                        surface,
                        surf_w: sw,
                        surf_h: sh,
                    });
                }
            }

            if let Some(ref pill) = self.monitors[idx].peek_pill {
                let x_px = ((self.monitors[idx].work_w - pw as f64 - 14.0) * scale).round() as f32;
                let y_px = (14.0 * scale).round() as f32;
                unsafe {
                    let _ = pill.visual.SetOffsetX2(x_px);
                    let _ = pill.visual.SetOffsetY2(y_px);
                }
                self.gfx.draw_to_surface(&pill.surface, scale as f32, |p| {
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
    }

    fn toggle_desktop_peek(&mut self) {
        self.close_panel_popover();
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
        let phwnd = self.primary_hwnd();
        unsafe {
            SetTimer(phwnd, TIMER_ANIM_ID, 16, None);
        }

        self.sync_peek_pill_visual();
        self.sync_hit_snapshot();
        self.gfx.commit();
    }

    fn hit_test_panel(&self, mon_idx: usize, lx: f64, ly: f64) -> Option<(String, f32, f32)> {
        for p in self.state.layout.panels.iter().rev() {
            if self.panel_monitor_idx(p) != Some(mon_idx) {
                continue;
            }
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

    fn handle_canvas_msg(
        &mut self,
        mon_idx: usize,
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> bool {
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
                pin_canvas_to_bottom(hwnd);
                true
            }
            WM_APP_CLOSE_POPOVER => {
                if self.popover.is_some() {
                    self.close_panel_popover();
                    self.gfx.commit();
                    self.sync_hit_snapshot();
                }
                true
            }
            WM_HOTKEY => {
                if wparam.0 as i32 == HOTKEY_PEEK_ID {
                    self.toggle_desktop_peek();
                }
                true
            }
            WM_APP_TASKBAR_CHANGED => {
                self.taskbar_edge = wparam.0 as u32;
                let primary_scale = self.monitors[0].scale.max(1.0);
                let target_dip = (lparam.0 as f64) / primary_scale;
                if (target_dip - self.taskbar_anim_to).abs() > 0.5 {
                    self.taskbar_anim_from = self.taskbar_intrusion_cur;
                    self.taskbar_anim_to = target_dip;
                    self.taskbar_anim_start = Instant::now();
                    self.taskbar_anim_active = true;
                    let phwnd = self.primary_hwnd();
                    unsafe {
                        SetTimer(phwnd, TIMER_ANIM_ID, 8, None);
                    }
                    self.step_peek_animation();
                }
                true
            }
            WM_TRAY_ICON => {
                let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                if mouse_msg == WM_RBUTTONUP {
                    self.pending_modal = Some(PendingModal::TrayMenu {
                        hwnd: self.primary_hwnd(),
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
                        self.close_panel_popover();
                        self.state.layout.panels_visible = !self.state.layout.panels_visible;
                        self.state.paused.store(
                            !self.state.layout.panels_visible || self.peek_mode,
                            std::sync::atomic::Ordering::Relaxed,
                        );
                        if self.state.layout.panels_visible {
                            for m in &self.monitors {
                                show_window_no_activate(m.hwnd);
                            }
                            if self.state.layout.hide_native_icons && !self.peek_mode {
                                set_native_desktop_icons_visible(false);
                            }
                        } else {
                            for m in &self.monitors {
                                hide_window_no_activate(m.hwnd);
                            }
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
                if mon_idx == 0 {
                    self.sync_work_area();
                }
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
                let m = &self.monitors[mon_idx];
                let mx = (lparam.0 & 0xFFFF) as i16 as f64 / m.scale + m.work_x;
                let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f64 / m.scale + m.work_y;
                self.on_canvas_mouse_move(mon_idx, mx, my);
                true
            }
            WM_LBUTTONDOWN => {
                let m = &self.monitors[mon_idx];
                let mx = (lparam.0 & 0xFFFF) as i16 as f64 / m.scale + m.work_x;
                let my = ((lparam.0 >> 16) & 0xFFFF) as i16 as f64 / m.scale + m.work_y;
                self.on_canvas_mouse_down(mon_idx, mx, my);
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
                if wparam.0 == 0x1B {
                    if self.popover.is_some() {
                        self.close_panel_popover();
                        self.gfx.commit();
                        self.sync_hit_snapshot();
                    } else if self.state.active_input.is_some() {
                        let pid = self.state.active_input.as_ref().map(|i| i.panel_id().to_string());
                        self.state.active_input = None;
                        if let Some(p) = pid {
                            self.redraw_panel(&p);
                            self.gfx.commit();
                        }
                        self.sync_hit_snapshot();
                    }
                }
                true
            }
            WM_DESTROY => {
                if mon_idx == 0 {
                    unsafe {
                        PostQuitMessage(0);
                    }
                }
                true
            }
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

            // Redraw ONLY primary-monitor panels that touch the taskbar zone onto their ALREADY-ALLOCATED surfaces
            // (zero surface reallocation -> butter-smooth 60 FPS shrink/expand with crisp rounded corners!)
            let (wx, wy, ww, wh) = {
                let m0 = &self.monitors[0];
                (m0.work_x, m0.work_y, m0.work_w, m0.work_h)
            };
            let max_intr = self.taskbar_anim_from.max(self.taskbar_anim_to) + 18.0;
            let affected: Vec<String> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| {
                    if p.collapsed || self.panel_monitor_idx(p) != Some(0) {
                        return false;
                    }
                    match self.taskbar_edge {
                        3 => p.y + p.height > (wy + wh) - max_intr,
                        1 => p.y < wy + max_intr,
                        0 => p.x < wx + max_intr,
                        2 => p.x + p.width > (wx + ww) - max_intr,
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
            let phwnd = self.primary_hwnd();
            unsafe {
                let _ = KillTimer(phwnd, TIMER_ANIM_ID);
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
            let drop_mon = self
                .monitors
                .iter()
                .position(|m| {
                    payload.screen_x >= m.info.work_x_px
                        && payload.screen_x < m.info.work_x_px + m.info.work_w_px
                        && payload.screen_y >= m.info.work_y_px
                        && payload.screen_y < m.info.work_y_px + m.info.work_h_px
                })
                .unwrap_or(0);
            let m = &self.monitors[drop_mon];
            let lx = (payload.screen_x - m.info.work_x_px) as f64 / m.scale + m.work_x;
            let ly = (payload.screen_y - m.info.work_y_px) as f64 / m.scale + m.work_y;
            if let Some((pid, _, _)) = self.hit_test_panel(drop_mon, lx, ly) {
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

    fn on_canvas_mouse_move(&mut self, mon_idx: usize, mx: f64, my: f64) {
        // 0. Hover inside open per-panel settings popover
        if let Some(ref mut pop) = self.popover {
            if pop.monitor_idx == mon_idx
                && mx >= pop.x
                && mx <= pop.x + pop.w as f64
                && my >= pop.y
                && my <= pop.y + pop.h as f64
            {
                let lx = (mx - pop.x) as f32;
                let ly = (my - pop.y) as f32;
                pop.hovered_local = Some((lx, ly));
                unsafe {
                    if let Ok(c) = LoadCursorW(None, IDC_ARROW) {
                        SetCursor(c);
                    }
                }
                self.redraw_popover();
                self.gfx.commit();
                return;
            } else if pop.hovered_local.is_some() {
                pop.hovered_local = None;
                self.redraw_popover();
                self.gfx.commit();
            }
        }

        if let Some(drag) = self.drag.clone() {
            let (wx, wy, ww, wh) = {
                let m = &self.monitors[drag.monitor_idx];
                (m.work_x, m.work_y, m.work_w, m.work_h)
            };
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
                            nw = (drag.orig_w + dx).clamp(160.0, ww - 16.0);
                        }
                        ResizeEdge::W | ResizeEdge::NW | ResizeEdge::SW => {
                            let clamped = (drag.orig_w - dx).clamp(160.0, ww - 16.0);
                            nx = drag.orig_x + (drag.orig_w - clamped);
                            nw = clamped;
                        }
                        _ => {}
                    }
                    match edge {
                        ResizeEdge::S | ResizeEdge::SE | ResizeEdge::SW => {
                            nh = (drag.orig_h + dy).clamp(90.0, wh - 16.0);
                        }
                        ResizeEdge::N | ResizeEdge::NE | ResizeEdge::NW => {
                            let clamped = (drag.orig_h - dy).clamp(90.0, wh - 16.0);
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
                        .clamp(wx + 4.0, wx + ww - p.width - 4.0)
                        .round();
                    p.y = (drag.orig_y + dy)
                        .clamp(wy + 4.0, wy + wh - 42.0)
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
        let hit = self.hit_test_panel(mon_idx, mx, my);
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

    fn on_canvas_mouse_down(&mut self, mon_idx: usize, mx: f64, my: f64) {
        // 0. Check open per-panel settings popover first!
        if let Some(pop_hit) = self.popover.as_ref().and_then(|pop| {
            if pop.monitor_idx == mon_idx
                && mx >= pop.x
                && mx <= pop.x + pop.w as f64
                && my >= pop.y
                && my <= pop.y + pop.h as f64
            {
                let lx = (mx - pop.x) as f32;
                let ly = (my - pop.y) as f32;
                let act = pop
                    .hits
                    .iter()
                    .rev()
                    .find(|h| h.rect.contains(lx, ly))
                    .map(|h| h.action.clone());
                Some((pop.panel_id.clone(), act))
            } else {
                None
            }
        }) {
            if let Some(act) = pop_hit.1 {
                self.execute_popover_action(&pop_hit.0, act);
            }
            return;
        }

        // Clicked outside an open popover -> close it before processing normal click
        let had_popover = self.popover.is_some();
        if had_popover {
            // Check if the user clicked the exact same panel's gear button (let TogglePanelSettings handle it)
            let clicked_gear = self
                .hit_test_panel(mon_idx, mx, my)
                .and_then(|(pid, lx, ly)| {
                    self.panel_visuals
                        .get(&pid)
                        .and_then(|v| v.hits.hit_test(lx, ly))
                        .map(|act| *act == HitAction::TogglePanelSettings)
                })
                .unwrap_or(false);
            if !clicked_gear {
                self.close_panel_popover();
                self.gfx.commit();
                self.sync_hit_snapshot();
            }
        }

        // Peek Return Pill click
        if self.peek_mode {
            let m = &self.monitors[mon_idx];
            let pill_x = m.work_x + m.work_w - 196.0;
            let pill_y = m.work_y + 14.0;
            if mx >= pill_x && mx <= pill_x + 182.0 && my >= pill_y && my <= pill_y + 42.0 {
                self.toggle_desktop_peek();
            }
            return;
        }

        let Some((pid, lx, ly)) = self.hit_test_panel(mon_idx, mx, my) else {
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
                    monitor_idx: mon_idx,
                    edge: Some(edge),
                    start_mouse_x: mx,
                    start_mouse_y: my,
                    orig_x: panel.x,
                    orig_y: panel.y,
                    orig_w: panel.width,
                    orig_h: panel.height,
                });
                let mon_hwnd = self.monitors[mon_idx].hwnd;
                unsafe {
                    SetCapture(mon_hwnd);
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
                    monitor_idx: mon_idx,
                    edge: None,
                    start_mouse_x: mx,
                    start_mouse_y: my,
                    orig_x: panel.x,
                    orig_y: panel.y,
                    orig_w: panel.width,
                    orig_h: panel.height,
                });
                let mon_hwnd = self.monitors[mon_idx].hwnd;
                unsafe {
                    SetCapture(mon_hwnd);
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
                self.resolve_collisions_on_monitor(drag.monitor_idx, Some(&drag.panel_id));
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
                InputTarget::PanelTitle(ref panel_id) => {
                    if !text.is_empty() {
                        if let Some(p) = self.state.panel_by_id_mut(panel_id) {
                            p.title = text;
                        }
                        self.state.mark_dirty();
                        self.refresh_settings_if_open();
                    }
                }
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
                if self.popover.as_ref().map(|p| p.panel_id.as_str()) == Some(panel_id) {
                    self.close_panel_popover();
                }
                self.state.layout.panels.retain(|p| p.id != panel_id);
                self.state.mark_dirty();
                self.state.rebuild_folder_watchers();
                self.sync_all_panels();
                self.sync_hit_snapshot();
                self.refresh_settings_if_open();
            }
            HitAction::TogglePanelSettings => self.open_panel_popover(panel_id),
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
            HitAction::FavoritesDeleteFolder(fid) => {
                self.state.layout.favorites_dock.folders.retain(|f| f.id != fid);
                if self.state.favorites_open_folder.as_deref() == Some(fid.as_str()) {
                    self.state.favorites_open_folder = None;
                    self.state.scroll_y.insert(panel_id.to_string(), 0.0);
                }
                self.state.mark_dirty();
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
        let mon_count = self.monitors.len();
        for idx in 0..mon_count {
            let metrics = self.grid_metrics_for_monitor(idx);
            let mut mon_panels: Vec<PanelConfig> = self
                .state
                .layout
                .panels
                .iter()
                .filter(|p| self.panel_monitor_idx(p) == Some(idx))
                .cloned()
                .collect();
            if mon_panels.is_empty() {
                continue;
            }
            metrics.auto_pack_panels(&mut mon_panels);
            for updated in mon_panels {
                if let Some(orig) = self.state.panel_by_id_mut(&updated.id) {
                    orig.x = updated.x;
                    orig.y = updated.y;
                    orig.width = updated.width;
                    orig.height = updated.height;
                }
            }
        }
        self.state.mark_dirty();
        self.sync_all_panels();
        self.sync_hit_snapshot();
    }

    fn focus_canvas_for_typing(&self) {
        let target_hwnd = self
            .state
            .active_input
            .as_ref()
            .and_then(|inp| self.state.panel_by_id(inp.panel_id()))
            .and_then(|p| self.panel_monitor_idx(p))
            .and_then(|idx| self.monitors.get(idx))
            .map(|m| m.hwnd)
            .unwrap_or_else(|| self.primary_hwnd());
        // Give keyboard focus only when user explicitly clicks a text field,
        // while keeping canvas strictly pinned at HWND_BOTTOM (never raised over apps).
        unsafe {
            let _ = SetForegroundWindow(target_hwnd);
            let _ = SetFocus(target_hwnd);
            let _ = SetWindowPos(
                target_hwnd,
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
                    let removed_id = self.state.layout.panels[pos].id.clone();
                    if self.popover.as_ref().map(|p| p.panel_id.as_str()) == Some(removed_id.as_str()) {
                        self.close_panel_popover();
                    }
                    self.state.layout.panels.remove(pos);
                } else {
                    let id = format!("{:?}-{}", kind, &Uuid::new_v4().to_string()[..6]).to_lowercase();
                    let panel = default_panel_for_kind(kind.clone(), id.clone());
                    self.state.layout.panels.push(panel);
                    self.place_new_panel_on_monitor(0, &id);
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
            SettingsAction::MoveQuickActionUp(id) => {
                let list = &mut self.state.layout.quick_actions;
                if let Some(pos) = list.iter().position(|q| q.id == id) {
                    if pos > 0 {
                        list.swap(pos, pos - 1);
                        self.state.mark_dirty();
                        self.sync_all_panels();
                    }
                }
            }
            SettingsAction::MoveQuickActionDown(id) => {
                let list = &mut self.state.layout.quick_actions;
                if let Some(pos) = list.iter().position(|q| q.id == id) {
                    if pos + 1 < list.len() {
                        list.swap(pos, pos + 1);
                        self.state.mark_dirty();
                        self.sync_all_panels();
                    }
                }
            }
            SettingsAction::ToggleQuickActionEnabled(id) => {
                if let Some(qa) = self.state.layout.quick_actions.iter_mut().find(|q| q.id == id) {
                    qa.enabled = !qa.enabled;
                    self.state.mark_dirty();
                    self.sync_all_panels();
                }
            }
            SettingsAction::DeleteQuickAction(id) => {
                self.state.layout.quick_actions.retain(|q| q.id != id);
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::FocusQuickActionLabel => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_field = Some(SettingsTextField::QuickActionLabel);
                }
            }
            SettingsAction::FocusQuickActionTarget => {
                if let Some(ref mut win) = self.settings_win {
                    win.active_field = Some(SettingsTextField::QuickActionTarget);
                }
            }
            SettingsAction::SetQuickActionIcon(ic) => {
                if let Some(ref mut win) = self.settings_win {
                    win.qa_icon = ic;
                }
            }
            SettingsAction::BrowseQuickActionTarget => {
                self.pending_modal = Some(PendingModal::BrowseQuickActionTarget);
            }
            SettingsAction::AddCustomQuickAction => {
                let (label, target, icon) = if let Some(ref mut win) = self.settings_win {
                    (
                        win.qa_label_buf.trim().to_string(),
                        win.qa_target_buf.trim().to_string(),
                        win.qa_icon.to_string(),
                    )
                } else {
                    (String::new(), String::new(), "zap".to_string())
                };
                if !target.is_empty() {
                    let final_label = if label.is_empty() {
                        std::path::Path::new(&target)
                            .file_stem()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Akce".to_string())
                    } else {
                        label
                    };
                    self.state.layout.quick_actions.push(QuickActionItem {
                        id: format!("qa-custom-{}", &Uuid::new_v4().to_string()[..6]),
                        label: final_label,
                        action: format!("custom:{}", target),
                        icon,
                        enabled: true,
                    });
                    if let Some(ref mut win) = self.settings_win {
                        win.qa_label_buf.clear();
                        win.qa_target_buf.clear();
                        win.active_field = None;
                    }
                    self.state.mark_dirty();
                    self.sync_all_panels();
                }
            }
            SettingsAction::ResetQuickActions => {
                self.state.layout.quick_actions = default_quick_actions();
                self.state.mark_dirty();
                self.sync_all_panels();
            }
            SettingsAction::CreateIconContainer => {
                let id = format!("container-{}", &Uuid::new_v4().to_string()[..6]);
                let p = default_panel_for_kind(PanelKind::IconContainer, id.clone());
                self.state.layout.panels.push(p);
                self.place_new_panel_on_monitor(0, &id);
                self.state.mark_dirty();
                self.sync_all_panels();
                self.sync_hit_snapshot();
            }
            SettingsAction::CreateFolderPortal => {
                self.pending_modal = Some(PendingModal::CreateFolderPortal);
            }
            SettingsAction::DeletePanel(pid) => {
                if self.popover.as_ref().map(|p| p.panel_id.as_str()) == Some(pid.as_str()) {
                    self.close_panel_popover();
                }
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
            SettingsAction::StartCapturePeekHotkey => {
                if let Some(ref mut win) = self.settings_win {
                    win.capturing_hotkey = !win.capturing_hotkey;
                    win.active_field = None;
                }
            }
            SettingsAction::SetPeekHotkey(spec) => {
                if let Some(ref mut win) = self.settings_win {
                    win.capturing_hotkey = false;
                }
                self.state.layout.settings.peek_hotkey = spec.clone();
                let phwnd = self.primary_hwnd();
                register_global_hotkey(phwnd, HOTKEY_PEEK_ID, &spec);
                self.state.mark_dirty();
            }
            SettingsAction::ExportLayout => {
                self.pending_modal = Some(PendingModal::ExportLayout);
            }
            SettingsAction::ImportLayout => {
                self.pending_modal = Some(PendingModal::ImportLayout);
            }
            SettingsAction::ResetAllMonitorsToPrimary => {
                self.close_panel_popover();
                for p in &mut self.state.layout.panels {
                    p.monitor_id = None;
                }
                self.auto_pack_panels();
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
