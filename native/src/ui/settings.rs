use crate::app::state::RuntimeState;
use crate::core::models::PanelKind;
use crate::core::win32_desktop::{
    configure_settings_window, format_hotkey_from_vk, get_window_scale,
    is_start_with_windows_enabled,
};
use crate::render::d2d::{D2dPainter, FontWeight, GraphicsEngine, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{format_hex_color, hsl_to_rgb, parse_hex_color, parse_hex_rgba, rgb_to_hsl, Rgba};
use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::DirectComposition::{IDCompositionSurface, IDCompositionTarget, IDCompositionVisual},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, LoadCursorW, LoadIconW,
            RegisterClassExW, SetForegroundWindow, ShowWindow, CS_HREDRAW, CS_VREDRAW,
            CW_USEDEFAULT, IDC_ARROW, SW_SHOW, WM_CHAR, WM_CLOSE, WM_KEYDOWN, WM_LBUTTONDOWN,
            WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_SIZE, WNDCLASSEXW,
            WS_EX_NOREDIRECTIONBITMAP, WS_OVERLAPPEDWINDOW,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSlot {
    Custom1,
    Custom2,
    Accent,
}

#[derive(Debug, Clone)]
pub enum SettingsAction {
    SelectTab(u8),
    ToggleWidget(PanelKind),
    ToggleWidgetConfig(PanelKind),
    ToggleBatteryInMonitor,
    ToggleDisksInMonitor,
    ToggleTempInMonitor,
    ToggleGpuInMonitor,
    ToggleNetworkInMonitor,
    ToggleUptimeInMonitor,
    ToggleScheduleMode,
    PickScheduleImage,
    FocusIcsUrl,
    SyncIcsNow,
    MoveQuickActionUp(String),
    MoveQuickActionDown(String),
    ToggleQuickActionEnabled(String),
    DeleteQuickAction(String),
    FocusQuickActionLabel,
    FocusQuickActionTarget,
    SetQuickActionIcon(&'static str),
    BrowseQuickActionTarget,
    AddCustomQuickAction,
    ResetQuickActions,

    CreateIconContainer,
    CreateFolderPortal,
    DeletePanel(String),
    AutoOrganizeDesktop,

    ToggleGridSnap,
    ToggleGridOverlay,
    SetGridCols(u32),
    SetGridRows(u32),
    SetGridGap(u32),
    SetGridMargin(u32),
    SetTaskbarPadding(u32),
    ToggleTaskbarReactive,
    SetTaskbarAnimInMs(u32),
    SetTaskbarAnimOutMs(u32),
    AutoPackPanels,

    SetTheme(&'static str),
    SetCustomFillMode(&'static str),
    SetCustomColor1(&'static str),
    SetCustomColor2(&'static str),
    SetCustomAngle(u32),
    SetCustomTextMode(&'static str),
    SetColorHex(ColorSlot, String),
    SetColorHsl(ColorSlot, Option<f32>, Option<f32>, Option<f32>), // (slot, h, s, l)
    SelectColorSlot(ColorSlot),
    OpenColorDialog(ColorSlot),
    FocusHexInput(ColorSlot),
    SetOpacity(f64),
    SetCornerRadius(u32),
    SetIconSize(u32),
    SetBorderStyle(&'static str),
    SetFontScale(&'static str),
    SetGridDensity(&'static str),
    SetHeaderStyle(&'static str),
    SetAccentColor(&'static str),
    ToggleAccentDot,

    ToggleLockLayout,
    ToggleHideNativeIcons,
    ToggleStartWithWindows,
    StartCapturePeekHotkey,
    SetPeekHotkey(String),
    ExportLayout,
    ImportLayout,
    ResetAllMonitorsToPrimary,
    LoadProfile(String),
    OverwriteProfile(String),
    DeleteProfile(String),
    FocusNewProfileName,
    SaveNewProfile,
}

#[derive(Debug, Clone)]
struct SHit {
    rect: RectF,
    action: SettingsAction,
    slider: Option<SliderKind>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SliderKind {
    Opacity,
    CornerRadius,
    CustomAngle,
    ColorHue(ColorSlot),
    ColorSat(ColorSlot),
    ColorLight(ColorSlot),
    GridCols,
    GridRows,
    GridGap,
    GridMargin,
    TaskbarPadding,
    TaskbarAnimInMs,
    TaskbarAnimOutMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTextField {
    IcsUrl,
    NewProfileName,
    HexColor(ColorSlot),
    QuickActionLabel,
    QuickActionTarget,
}

pub struct SettingsWindow {
    pub hwnd: HWND,
    _target: IDCompositionTarget,
    _root_visual: IDCompositionVisual,
    surface: IDCompositionSurface,
    surf_w: u32,
    surf_h: u32,
    pub scale: f32,
    pub active_tab: u8,
    pub scroll_y: f32,
    pub hovered_pt: Option<(f32, f32)>,
    hits: Vec<SHit>,
    dragging_slider: Option<(SliderKind, RectF)>,
    pub active_field: Option<SettingsTextField>,
    pub ics_buf: String,
    pub profile_name_buf: String,
    pub hex_buf: String,
    pub active_color_slot: ColorSlot,
    pub expanded_widget_cfg: Option<PanelKind>,
    pub capturing_hotkey: bool,
    pub qa_label_buf: String,
    pub qa_target_buf: String,
    pub qa_icon: &'static str,
}

const SETTINGS_CLASS: windows::core::PCWSTR = w!("DesktopOrganizerNativeSettings");

static mut SETTINGS_REGISTERED: bool = false;

/// Callback bridge stored on main thread — SettingsWindow dispatches events back to Canvas controller.
pub type SettingsMsgCallback = unsafe fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT>;
static mut SETTINGS_CB: Option<SettingsMsgCallback> = None;

pub fn set_settings_wndproc_callback(cb: SettingsMsgCallback) {
    unsafe {
        SETTINGS_CB = Some(cb);
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(cb) = SETTINGS_CB {
        if let Some(res) = cb(hwnd, msg, wparam, lparam) {
            return res;
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

impl SettingsWindow {
    pub fn open(gfx: &GraphicsEngine, state: &RuntimeState) -> Result<Self, String> {
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            if !SETTINGS_REGISTERED {
                let hicon = LoadIconW(hinst, windows::core::PCWSTR(1 as *const u16)).unwrap_or_default();
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_HREDRAW | CS_VREDRAW,
                    lpfnWndProc: Some(settings_wnd_proc),
                    hInstance: hinst.into(),
                    hIcon: hicon,
                    hIconSm: hicon,
                    hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                    lpszClassName: SETTINGS_CLASS,
                    ..Default::default()
                };
                RegisterClassExW(&wc);
                SETTINGS_REGISTERED = true;
            }

            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                SETTINGS_CLASS,
                w!("DesktopOrganizer — Ovládací centrum"),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                920,
                660,
                None,
                None,
                hinst,
                None,
            )
            .map_err(|e| format!("CreateWindowExW(Settings) failed: {}", e))?;

            configure_settings_window(hwnd);
            let scale = get_window_scale(hwnd) as f32;

            let mut cr = RECT::default();
            let _ = GetClientRect(hwnd, &mut cr);
            let sw = (cr.right - cr.left).max(320) as u32;
            let sh = (cr.bottom - cr.top).max(240) as u32;

            let target = gfx.create_target_for_hwnd(hwnd)?;
            let root_visual = gfx.create_visual()?;
            let surface = gfx.create_surface(sw, sh)?;
            let _ = root_visual.SetContent(&surface);
            let _ = target.SetRoot(&root_visual);

            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);

            Ok(Self {
                hwnd,
                _target: target,
                _root_visual: root_visual,
                surface,
                surf_w: sw,
                surf_h: sh,
                scale,
                active_tab: 0,
                scroll_y: 0.0,
                hovered_pt: None,
                hits: Vec::new(),
                dragging_slider: None,
                active_field: None,
                ics_buf: state.layout.settings.google_calendar_ics_url.clone(),
                profile_name_buf: String::new(),
                hex_buf: state.layout.settings.custom_color_1.clone(),
                active_color_slot: ColorSlot::Custom1,
                expanded_widget_cfg: None,
                capturing_hotkey: false,
                qa_label_buf: String::new(),
                qa_target_buf: String::new(),
                qa_icon: "zap",
            })
        }
    }

    pub fn resize_if_needed(&mut self, gfx: &GraphicsEngine) {
        let mut cr = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut cr);
        }
        self.scale = get_window_scale(self.hwnd) as f32;
        let w = (cr.right - cr.left).max(1) as u32;
        let h = (cr.bottom - cr.top).max(1) as u32;
        if w != self.surf_w || h != self.surf_h {
            if let Ok(new_s) = gfx.create_surface(w, h) {
                unsafe {
                    let _ = self._root_visual.SetContent(&new_s);
                }
                self.surface = new_s;
                self.surf_w = w;
                self.surf_h = h;
            }
        }
    }

    pub fn destroy(self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }

    pub fn on_mouse_move(&mut self, x_px: f32, y_px: f32) -> Option<SettingsAction> {
        let lx = x_px / self.scale;
        let ly = y_px / self.scale;
        self.hovered_pt = Some((lx, ly));
        if let Some((kind, rect)) = self.dragging_slider {
            return Some(slider_action_for_x(kind, rect, lx));
        }
        None
    }

    pub fn on_mouse_down(&mut self, x_px: f32, y_px: f32) -> Option<SettingsAction> {
        let lx = x_px / self.scale;
        let ly = y_px / self.scale;
        self.hovered_pt = Some((lx, ly));

        for hit in self.hits.iter().rev() {
            if hit.rect.contains(lx, ly) {
                if let Some(sk) = hit.slider {
                    self.dragging_slider = Some((sk, hit.rect));
                    return Some(slider_action_for_x(sk, hit.rect, lx));
                }
                return Some(hit.action.clone());
            }
        }
        self.active_field = None;
        None
    }

    pub fn on_mouse_up(&mut self) {
        self.dragging_slider = None;
    }

    pub fn on_scroll(&mut self, delta: i16) {
        self.scroll_y = (self.scroll_y - (delta as f32 / 120.0) * 42.0).clamp(0.0, 1200.0);
    }

    pub fn on_char(&mut self, ch: char) -> bool {
        let Some(field) = self.active_field else {
            return false;
        };
        let buf = match field {
            SettingsTextField::IcsUrl => &mut self.ics_buf,
            SettingsTextField::NewProfileName => &mut self.profile_name_buf,
            SettingsTextField::HexColor(_) => &mut self.hex_buf,
            SettingsTextField::QuickActionLabel => &mut self.qa_label_buf,
            SettingsTextField::QuickActionTarget => &mut self.qa_target_buf,
        };
        if ch == '\x08' {
            buf.pop();
            return true;
        }
        if ch == '\x16' {
            if let Some(clip) = crate::core::clipboard::read_clipboard_text() {
                if matches!(field, SettingsTextField::HexColor(_)) {
                    let clean = clip.replace(['\r', '\n', ' '], "");
                    buf.clear();
                    buf.push_str(&clean.chars().take(7).collect::<String>());
                } else {
                    let clean = clip.replace(['\r', '\n'], "");
                    buf.push_str(&clean);
                }
                return true;
            }
            return false;
        }
        if !ch.is_control() {
            if matches!(field, SettingsTextField::HexColor(_)) {
                if buf.len() < 7 && (ch == '#' || ch.is_ascii_hexdigit()) {
                    buf.push(ch);
                    return true;
                }
                return false;
            }
            buf.push(ch);
            return true;
        }
        false
    }

    pub fn render(&mut self, gfx: &GraphicsEngine, state: &RuntimeState) {
        self.hits.clear();
        let w = self.surf_w as f32 / self.scale;
        let h = self.surf_h as f32 / self.scale;
        let hovered = self.hovered_pt;
        let active_tab = self.active_tab;
        let scroll_y = self.scroll_y;
        let active_field = self.active_field;
        let ics_buf = self.ics_buf.clone();
        let profile_buf = self.profile_name_buf.clone();
        let hex_buf = self.hex_buf.clone();
        let active_color_slot = self.active_color_slot;
        let expanded_widget_cfg = self.expanded_widget_cfg.clone();
        let capturing_hotkey = self.capturing_hotkey;
        let qa_label_buf = self.qa_label_buf.clone();
        let qa_target_buf = self.qa_target_buf.clone();
        let qa_icon = self.qa_icon;
        let mut hits_local = Vec::new();

        gfx.draw_to_surface(&self.surface, self.scale, |p| {
            // Sleek Windows 11 dark backdrop
            let bg = Rgba::from_u8(20, 22, 28, 1.0);
            let sidebar_bg = Rgba::from_u8(15, 17, 22, 1.0);
            let card_bg = Rgba::from_u8(30, 33, 42, 1.0);
            let card_hov = Rgba::from_u8(42, 46, 58, 1.0);
            let border = Rgba::from_u8(255, 255, 255, 0.10);
            let accent = Rgba::from_u8(56, 189, 248, 1.0);
            let text_pri = Rgba::from_u8(245, 247, 252, 0.96);
            let text_sec = Rgba::from_u8(190, 198, 214, 0.85);
            let text_mut = Rgba::from_u8(130, 140, 160, 0.80);

            p.fill_rect(RectF::new(0.0, 0.0, w, h), bg);

            // Left Sidebar (196px)
            let sb_w = 196.0;
            p.fill_rect(RectF::new(0.0, 0.0, sb_w, h), sidebar_bg);
            p.draw_line(sb_w, 0.0, sb_w, h, border, 1.0);

            p.draw_text(
                "DesktopOrganizer",
                RectF::new(16.0, 16.0, sb_w - 24.0, 24.0),
                15.0,
                FontWeight::Bold,
                text_pri,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                concat!("v", env!("CARGO_PKG_VERSION"), " · Native Direct2D"),
                RectF::new(16.0, 38.0, sb_w - 24.0, 16.0),
                10.5,
                FontWeight::Medium,
                accent,
                TextAlign::Left,
                VAlign::Center,
                false,
            );

            let tabs = [
                (0u8, LucideIcon::LayoutGrid, "Widgety"),
                (1u8, LucideIcon::FolderOpen, "Kontejnery"),
                (2u8, LucideIcon::Grid3x3, "Mřížka plochy"),
                (3u8, LucideIcon::Palette, "Vzhled a styl"),
                (4u8, LucideIcon::Layers, "Profily a plocha"),
            ];
            for (i, (tid, icon, lbl)) in tabs.iter().enumerate() {
                let r = RectF::new(10.0, 72.0 + i as f32 * 40.0, sb_w - 20.0, 34.0);
                let active = active_tab == *tid;
                let hov = hovered.map(|(hx, hy)| r.contains(hx, hy)).unwrap_or(false);
                if active {
                    p.fill_rounded_rect(r, 8.0, accent.with_alpha(0.22));
                    p.stroke_rounded_rect(r, 8.0, accent.with_alpha(0.55), 1.0);
                } else if hov {
                    p.fill_rounded_rect(r, 8.0, card_bg);
                }
                p.draw_lucide(
                    *icon,
                    RectF::new(r.x + 11.0, r.y + (r.h - 15.0) * 0.5, 15.0, 15.0),
                    if active { accent } else { text_sec },
                    1.9,
                );
                p.draw_text(
                    lbl,
                    RectF::new(r.x + 34.0, r.y, r.w - 40.0, r.h),
                    12.5,
                    if active { FontWeight::SemiBold } else { FontWeight::Medium },
                    if active { text_pri } else { text_sec },
                    TextAlign::Left,
                    VAlign::Center,
                    false,
                );
                hits_local.push(SHit {
                    rect: r,
                    action: SettingsAction::SelectTab(*tid),
                    slider: None,
                });
            }

            // Bottom sidebar info pill
            let info_r = RectF::new(12.0, h - 54.0, sb_w - 24.0, 40.0);
            p.fill_rounded_rect(info_r, 8.0, card_bg);
            p.draw_text(
                "0 WebView2 · 100% Native",
                RectF::new(info_r.x + 8.0, info_r.y + 4.0, info_r.w - 16.0, 16.0),
                10.0,
                FontWeight::SemiBold,
                Rgba::from_u8(74, 222, 128, 0.95),
                TextAlign::Center,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &format!("Aktivních panelů: {}", state.layout.panels.len()),
                RectF::new(info_r.x + 8.0, info_r.y + 20.0, info_r.w - 16.0, 16.0),
                10.0,
                FontWeight::Normal,
                text_mut,
                TextAlign::Center,
                VAlign::Center,
                false,
            );

            // Right content area
            let content = RectF::new(sb_w + 20.0, 16.0, (w - sb_w - 40.0).max(200.0), (h - 32.0).max(100.0));
            p.push_clip(content);
            let mut y = content.y - scroll_y;

            match active_tab {
                0 => draw_tab_widgets(
                    p, content, &mut y, state, hovered, active_field, &ics_buf, expanded_widget_cfg.as_ref(),
                    &qa_label_buf, &qa_target_buf, qa_icon,
                    card_bg, card_hov, border, accent, text_pri, text_sec, text_mut, &mut hits_local,
                ),
                1 => draw_tab_containers(
                    p, content, &mut y, state, hovered,
                    card_bg, card_hov, border, accent, text_pri, text_sec, text_mut, &mut hits_local,
                ),
                2 => draw_tab_grid(
                    p, content, &mut y, state, hovered,
                    card_bg, card_hov, border, accent, text_pri, text_sec, text_mut, &mut hits_local,
                ),
                3 => draw_tab_visuals(
                    p, content, &mut y, state, hovered, active_field, &hex_buf, active_color_slot,
                    card_bg, card_hov, border, accent, text_pri, text_sec, text_mut, &mut hits_local,
                ),
                _ => draw_tab_profiles(
                    p, content, &mut y, state, hovered, active_field, &profile_buf, capturing_hotkey,
                    card_bg, card_hov, border, accent, text_pri, text_sec, text_mut, &mut hits_local,
                ),
            }

            p.pop_clip();
        });

        self.hits = hits_local;
        gfx.commit();
    }
}

fn slider_action_for_x(kind: SliderKind, rect: RectF, lx: f32) -> SettingsAction {
    let t = ((lx - rect.x) / rect.w.max(1.0)).clamp(0.0, 1.0);
    match kind {
        SliderKind::Opacity => {
            // Left = 0% transparency (1.0 opacity), Right = 100% transparency (0.0 opacity)
            SettingsAction::SetOpacity((1.0 - t as f64).clamp(0.0, 1.0))
        }
        SliderKind::CornerRadius => SettingsAction::SetCornerRadius((4.0 + t * 18.0).round() as u32),
        SliderKind::CustomAngle => SettingsAction::SetCustomAngle((t * 360.0).round() as u32),
        SliderKind::ColorHue(slot) => SettingsAction::SetColorHsl(slot, Some(t * 360.0), None, None),
        SliderKind::ColorSat(slot) => SettingsAction::SetColorHsl(slot, None, Some(t), None),
        SliderKind::ColorLight(slot) => {
            SettingsAction::SetColorHsl(slot, None, None, Some(0.05 + t * 0.90))
        }
        SliderKind::GridCols => SettingsAction::SetGridCols((3.0 + t * 9.0).round() as u32),
        SliderKind::GridRows => SettingsAction::SetGridRows((2.0 + t * 6.0).round() as u32),
        SliderKind::GridGap => SettingsAction::SetGridGap((4.0 + t * 28.0).round() as u32),
        SliderKind::GridMargin => SettingsAction::SetGridMargin((6.0 + t * 42.0).round() as u32),
        SliderKind::TaskbarPadding => SettingsAction::SetTaskbarPadding((t * 96.0).round() as u32),
        SliderKind::TaskbarAnimInMs => {
            let ms = ((60.0 + t * 540.0) / 10.0).round() as u32 * 10;
            SettingsAction::SetTaskbarAnimInMs(ms.clamp(60, 600))
        }
        SliderKind::TaskbarAnimOutMs => {
            let ms = ((60.0 + t * 540.0) / 10.0).round() as u32 * 10;
            SettingsAction::SetTaskbarAnimOutMs(ms.clamp(60, 600))
        }
    }
}

fn draw_section_title(p: &D2dPainter<'_>, x: f32, y: &mut f32, w: f32, title: &str, color: Rgba) {
    p.draw_text(
        title,
        RectF::new(x, *y, w, 26.0),
        16.0,
        FontWeight::Bold,
        color,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    *y += 32.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_toggle_row(
    p: &D2dPainter<'_>,
    x: f32,
    y: &mut f32,
    w: f32,
    label: &str,
    sub: &str,
    checked: bool,
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_mut: Rgba,
    action: SettingsAction,
    hits: &mut Vec<SHit>,
) {
    let r = RectF::new(x, *y, w, 46.0);
    let hov = hovered.map(|(hx, hy)| r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(r, 9.0, if hov { card_hov } else { card_bg });
    p.draw_text(
        label,
        RectF::new(r.x + 12.0, r.y + 4.0, r.w - 80.0, 20.0),
        12.5,
        FontWeight::SemiBold,
        text_pri,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_text(
        sub,
        RectF::new(r.x + 12.0, r.y + 24.0, r.w - 80.0, 16.0),
        10.5,
        FontWeight::Normal,
        text_mut,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    let sw = RectF::new(r.right() - 52.0, r.y + 12.0, 40.0, 22.0);
    p.fill_rounded_rect(
        sw,
        11.0,
        if checked { accent } else { Rgba::from_u8(80, 86, 102, 1.0) },
    );
    let knob_x = if checked { sw.right() - 11.0 } else { sw.x + 11.0 };
    p.fill_circle(knob_x, sw.y + 11.0, 8.0, Rgba::WHITE);

    hits.push(SHit {
        rect: r,
        action,
        slider: None,
    });
    *y += 52.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_slider_row(
    p: &D2dPainter<'_>,
    x: f32,
    y: &mut f32,
    w: f32,
    label: &str,
    val_label: &str,
    norm: f32,
    kind: SliderKind,
    card_bg: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    _text_sec: Rgba,
    hits: &mut Vec<SHit>,
) {
    let r = RectF::new(x, *y, w, 52.0);
    p.fill_rounded_rect(r, 9.0, card_bg);
    p.draw_text(
        label,
        RectF::new(r.x + 12.0, r.y + 5.0, r.w * 0.65, 18.0),
        12.0,
        FontWeight::SemiBold,
        text_pri,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_text(
        val_label,
        RectF::new(r.x + r.w * 0.65, r.y + 5.0, r.w * 0.35 - 12.0, 18.0),
        12.0,
        FontWeight::Bold,
        accent,
        TextAlign::Right,
        VAlign::Center,
        false,
    );

    let track = RectF::new(r.x + 12.0, r.y + 30.0, r.w - 24.0, 8.0);
    p.fill_rounded_rect(track, 4.0, Rgba::from_u8(60, 66, 82, 1.0));
    let fw = (track.w * norm.clamp(0.0, 1.0)).max(6.0);
    p.fill_rounded_rect(RectF::new(track.x, track.y, fw, track.h), 4.0, accent);
    p.fill_circle(track.x + track.w * norm.clamp(0.0, 1.0), track.y + 4.0, 7.5, Rgba::WHITE);

    let hit_r = RectF::new(track.x, track.y - 8.0, track.w, 24.0);
    hits.push(SHit {
        rect: hit_r,
        action: slider_action_for_x(kind, hit_r, track.x + fw),
        slider: Some(kind),
    });
    *y += 58.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_button(
    p: &D2dPainter<'_>,
    rect: RectF,
    label: &str,
    primary: bool,
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    action: SettingsAction,
    hits: &mut Vec<SHit>,
) {
    let hov = hovered.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
    let bg = if primary {
        if hov { accent } else { accent.with_alpha(0.82) }
    } else if hov {
        card_hov
    } else {
        card_bg
    };
    p.fill_rounded_rect(rect, 8.0, bg);
    p.draw_text(
        label,
        rect,
        12.0,
        FontWeight::SemiBold,
        if primary { Rgba::WHITE } else { text_pri },
        TextAlign::Center,
        VAlign::Center,
        false,
    );
    hits.push(SHit {
        rect,
        action,
        slider: None,
    });
}

fn panel_monitor_badge(monitor_id: Option<&str>, monitor_ids: &[String]) -> String {
    match monitor_id {
        None => "M1".to_string(),
        Some(id) => match monitor_ids.iter().position(|m| m == id) {
            Some(idx) => format!("M{}", idx + 1),
            None => "M?".to_string(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_widgets(
    p: &D2dPainter<'_>,
    content: RectF,
    y: &mut f32,
    state: &RuntimeState,
    hovered: Option<(f32, f32)>,
    active_field: Option<SettingsTextField>,
    ics_buf: &str,
    expanded_cfg: Option<&PanelKind>,
    qa_label_buf: &str,
    qa_target_buf: &str,
    qa_icon: &str,
    card_bg: Rgba,
    card_hov: Rgba,
    border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    text_mut: Rgba,
    hits: &mut Vec<SHit>,
) {
    draw_section_title(p, content.x, y, content.w, "Widgety na ploše", text_pri);

    let cols = 2usize;
    let gap = 8.0;
    let cw = (content.w - gap) / cols as f32;
    let ch = 44.0;
    let kinds = PanelKind::all_widget_kinds();

    for (idx, kind) in kinds.iter().enumerate() {
        let c = idx % cols;
        let r_idx = idx / cols;
        let rect = RectF::new(
            content.x + c as f32 * (cw + gap),
            *y + r_idx as f32 * (ch + gap),
            cw,
            ch,
        );
        let enabled_panel = state.layout.panels.iter().find(|pn| pn.kind == *kind);
        let enabled = enabled_panel.is_some();
        let has_cfg = matches!(
            kind,
            PanelKind::SystemMonitor
                | PanelKind::CalendarTasks
                | PanelKind::SchoolSchedule
                | PanelKind::QuickDock
        );
        let cfg_open = expanded_cfg == Some(kind);

        let gear_r = RectF::new(rect.right() - 34.0, rect.y + 9.0, 26.0, 26.0);
        let gear_hov = has_cfg && hovered.map(|(hx, hy)| gear_r.contains(hx, hy)).unwrap_or(false);
        let hov = hovered.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false) && !gear_hov;

        p.fill_rounded_rect(
            rect,
            9.0,
            if enabled {
                accent.with_alpha(if hov { 0.28 } else { 0.18 })
            } else if hov {
                card_hov
            } else {
                card_bg
            },
        );
        if enabled || cfg_open {
            p.stroke_rounded_rect(
                rect,
                9.0,
                accent.with_alpha(if cfg_open { 0.9 } else { 0.65 }),
                1.0,
            );
        }

        let show_mon_badge = enabled && (state.monitor_ids.len() > 1 || enabled_panel.and_then(|pn| pn.monitor_id.as_ref()).is_some());
        let right_reserve = (if has_cfg { 82.0 } else { 58.0 }) + if show_mon_badge { 32.0 } else { 0.0 };
        p.draw_text(
            kind.display_label(),
            RectF::new(rect.x + 12.0, rect.y, (rect.w - right_reserve).max(40.0), rect.h),
            12.0,
            FontWeight::SemiBold,
            text_pri,
            TextAlign::Left,
            VAlign::Center,
            false,
        );

        let status_right = if has_cfg { rect.right() - 40.0 } else { rect.right() - 10.0 };
        if let Some(pn) = enabled_panel {
            if show_mon_badge {
                let badge = panel_monitor_badge(pn.monitor_id.as_deref(), &state.monitor_ids);
                let br = RectF::new(status_right - 66.0, rect.y + 13.0, 26.0, 18.0);
                p.fill_rounded_rect(br, 5.0, Rgba::from_u8(255, 255, 255, 0.12));
                p.draw_text(
                    &badge,
                    br,
                    9.5,
                    FontWeight::Bold,
                    text_sec,
                    TextAlign::Center,
                    VAlign::Center,
                    false,
                );
            }
        }
        p.draw_text(
            if enabled { "ZAP" } else { "VYP" },
            RectF::new(status_right - 36.0, rect.y, 36.0, rect.h),
            10.5,
            FontWeight::Bold,
            if enabled { accent } else { text_mut },
            TextAlign::Right,
            VAlign::Center,
            false,
        );

        // Register main card toggle FIRST
        hits.push(SHit {
            rect,
            action: SettingsAction::ToggleWidget(kind.clone()),
            slider: None,
        });

        // Draw & register gear button right next to ZAP/VYP (registered AFTER card so it intercepts clicks)
        if has_cfg {
            p.fill_rounded_rect(
                gear_r,
                7.0,
                if cfg_open {
                    accent.with_alpha(0.32)
                } else if gear_hov {
                    Rgba::from_u8(255, 255, 255, 0.14)
                } else {
                    Rgba::from_u8(255, 255, 255, 0.06)
                },
            );
            p.draw_lucide_centered(
                LucideIcon::Settings,
                gear_r,
                13.5,
                if cfg_open || gear_hov { text_pri } else { text_sec },
                1.9,
            );
            hits.push(SHit {
                rect: gear_r,
                action: SettingsAction::ToggleWidgetConfig(kind.clone()),
                slider: None,
            });
        }
    }

    *y += (kinds.len().div_ceil(cols) as f32) * (ch + gap) + 12.0;

    // Collapsible per-widget settings drawer opened via the gear button next to ZAP/VYP
    if let Some(cfg_kind) = expanded_cfg {
        let box_x = content.x;
        let box_w = content.w;
        let hdr_h = 30.0;
        let inner_h = match cfg_kind {
            PanelKind::SystemMonitor => 316.0,
            PanelKind::CalendarTasks => 66.0,
            PanelKind::SchoolSchedule => 98.0,
            PanelKind::QuickDock => (state.layout.quick_actions.len() as f32) * 36.0 + 186.0,
            _ => 0.0,
        };
        if inner_h > 0.0 {
            let panel_r = RectF::new(box_x, *y, box_w, hdr_h + inner_h + 12.0);
            p.fill_rounded_rect(panel_r, 10.0, Rgba::from_u8(24, 28, 37, 1.0));
            p.stroke_rounded_rect(panel_r, 10.0, accent.with_alpha(0.55), 1.0);

            p.draw_lucide(
                LucideIcon::Settings,
                RectF::new(panel_r.x + 12.0, panel_r.y + 9.0, 14.0, 14.0),
                accent,
                2.0,
            );
            p.draw_text(
                &format!("Nastavení widgetu: {}", cfg_kind.display_label()),
                RectF::new(panel_r.x + 32.0, panel_r.y + 4.0, panel_r.w - 72.0, 24.0),
                12.5,
                FontWeight::Bold,
                text_pri,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            let close_r = RectF::new(panel_r.right() - 30.0, panel_r.y + 5.0, 22.0, 22.0);
            let close_hov = hovered.map(|(hx, hy)| close_r.contains(hx, hy)).unwrap_or(false);
            if close_hov {
                p.fill_rounded_rect(close_r, 6.0, card_hov);
            }
            p.draw_lucide_centered(LucideIcon::X, close_r, 12.5, text_sec, 2.0);
            hits.push(SHit {
                rect: close_r,
                action: SettingsAction::ToggleWidgetConfig(cfg_kind.clone()),
                slider: None,
            });

            let mut iy = panel_r.y + hdr_h + 4.0;
            let ix = panel_r.x + 12.0;
            let iw = panel_r.w - 24.0;

            match cfg_kind {
                PanelKind::SystemMonitor => {
                    let s = &state.layout.settings;
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit baterii ve Stavu počítače",
                        "Vypni, pokud používáš samostatný widget Baterie",
                        s.show_battery_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleBatteryInMonitor, hits,
                    );
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit disky (C:, D:, …)",
                        "Obsazené místo pevných disků v GB",
                        s.show_disks_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleDisksInMonitor, hits,
                    );
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit teplotu (CPU / systém)",
                        "Teplotní senzory systému (°C) bez nároků na RAM",
                        s.show_temp_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleTempInMonitor, hits,
                    );
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit využití grafiky (GPU)",
                        "Aktuální 3D zatížení grafické karty v %",
                        s.show_gpu_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleGpuInMonitor, hits,
                    );
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit síťový provoz (↓ / ↑)",
                        "Aktuální rychlost stahování a odesílání dat",
                        s.show_network_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleNetworkInMonitor, hits,
                    );
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Zobrazit dobu běhu počítače (Uptime)",
                        "Jak dlouho je systém zapnutý od posledního startu",
                        s.show_uptime_in_monitor,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleUptimeInMonitor, hits,
                    );
                }
                PanelKind::CalendarTasks => {
                    p.draw_text(
                        "Google Kalendář (.ics adresa):",
                        RectF::new(ix, iy, iw, 20.0),
                        11.5,
                        FontWeight::SemiBold,
                        text_sec,
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    iy += 24.0;
                    let ics_r = RectF::new(ix, iy, iw - 110.0, 32.0);
                    let editing_ics = active_field == Some(SettingsTextField::IcsUrl);
                    p.fill_rounded_rect(ics_r, 7.0, Rgba::from_u8(12, 14, 18, 1.0));
                    p.stroke_rounded_rect(ics_r, 7.0, if editing_ics { accent } else { border }, 1.0);
                    let ics_disp = if editing_ics {
                        format!("{}|", ics_buf)
                    } else if ics_buf.is_empty() {
                        "Vlož tajnou iCal (.ics) URL…".to_string()
                    } else {
                        ics_buf.to_string()
                    };
                    p.draw_text(
                        &ics_disp,
                        ics_r.inset(6.0),
                        11.5,
                        FontWeight::Normal,
                        if ics_buf.is_empty() && !editing_ics { text_mut } else { text_pri },
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    hits.push(SHit {
                        rect: ics_r,
                        action: SettingsAction::FocusIcsUrl,
                        slider: None,
                    });
                    draw_button(
                        p, RectF::new(ics_r.right() + 8.0, iy, 102.0, 32.0), "Synchronizovat", true,
                        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::SyncIcsNow, hits,
                    );
                }
                PanelKind::SchoolSchedule => {
                    let is_img = state.layout.settings.schedule_display_mode == "image";
                    draw_toggle_row(
                        p, ix, &mut iy, iw,
                        "Školní rozvrh jako vlastní obrázek",
                        if state.layout.settings.schedule_image_path.is_empty() {
                            "Zatím není vybrán žádný obrázek"
                        } else {
                            &state.layout.settings.schedule_image_path
                        },
                        is_img,
                        hovered, card_bg, card_hov, accent, text_pri, text_mut,
                        SettingsAction::ToggleScheduleMode, hits,
                    );
                    draw_button(
                        p, RectF::new(ix, iy, 210.0, 32.0), "Vybrat obrázek rozvrhu…", false,
                        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::PickScheduleImage, hits,
                    );
                }
                PanelKind::QuickDock => {
                    let count = state.layout.quick_actions.len();
                    for (idx, qa) in state.layout.quick_actions.iter().enumerate() {
                        let row_r = RectF::new(ix, iy, iw, 32.0);
                        p.fill_rounded_rect(row_r, 7.0, card_bg);
                        let icon = crate::ui::widgets::quick_dock::quick_action_icon(&qa.icon);
                        p.draw_lucide(
                            icon,
                            RectF::new(row_r.x + 8.0, row_r.y + 9.0, 14.0, 14.0),
                            if qa.enabled { text_pri } else { text_mut },
                            1.9,
                        );
                        let is_custom = qa.action.starts_with("custom:");
                        let right_ctrl_w = if is_custom { 156.0 } else { 126.0 };
                        let title_txt = if is_custom {
                            let tgt = qa.action.trim_start_matches("custom:");
                            format!("{}  ·  {}", qa.label, tgt)
                        } else {
                            qa.label.clone()
                        };
                        p.draw_text(
                            &title_txt,
                            RectF::new(row_r.x + 28.0, row_r.y, (row_r.w - right_ctrl_w - 32.0).max(40.0), row_r.h),
                            11.5,
                            FontWeight::Medium,
                            if qa.enabled { text_pri } else { text_mut },
                            TextAlign::Left,
                            VAlign::Center,
                            false,
                        );

                        let mut bx = row_r.right() - 4.0;
                        if is_custom {
                            bx -= 26.0;
                            draw_button(
                                p,
                                RectF::new(bx, row_r.y + 4.0, 26.0, 24.0),
                                "×",
                                false,
                                hovered,
                                Rgba::from_u8(120, 35, 42, 0.8),
                                Rgba::from_u8(190, 45, 55, 0.95),
                                accent,
                                Rgba::WHITE,
                                SettingsAction::DeleteQuickAction(qa.id.clone()),
                                hits,
                            );
                            bx -= 4.0;
                        }
                        bx -= 46.0;
                        draw_button(
                            p,
                            RectF::new(bx, row_r.y + 4.0, 46.0, 24.0),
                            if qa.enabled { "ZAP" } else { "VYP" },
                            qa.enabled,
                            hovered,
                            Rgba::from_u8(42, 46, 58, 1.0),
                            card_hov,
                            accent,
                            text_pri,
                            SettingsAction::ToggleQuickActionEnabled(qa.id.clone()),
                            hits,
                        );
                        bx -= 4.0;
                        bx -= 26.0;
                        if idx + 1 < count {
                            draw_button(
                                p,
                                RectF::new(bx, row_r.y + 4.0, 26.0, 24.0),
                                "↓",
                                false,
                                hovered,
                                Rgba::from_u8(42, 46, 58, 1.0),
                                card_hov,
                                accent,
                                text_pri,
                                SettingsAction::MoveQuickActionDown(qa.id.clone()),
                                hits,
                            );
                        }
                        bx -= 4.0;
                        bx -= 26.0;
                        if idx > 0 {
                            draw_button(
                                p,
                                RectF::new(bx, row_r.y + 4.0, 26.0, 24.0),
                                "↑",
                                false,
                                hovered,
                                Rgba::from_u8(42, 46, 58, 1.0),
                                card_hov,
                                accent,
                                text_pri,
                                SettingsAction::MoveQuickActionUp(qa.id.clone()),
                                hits,
                            );
                        }
                        iy += 36.0;
                    }

                    // Add custom Quick Action section
                    iy += 6.0;
                    p.draw_line(ix, iy, ix + iw, iy, Rgba::from_u8(255, 255, 255, 0.08), 1.0);
                    iy += 8.0;
                    p.draw_text(
                        "Přidat vlastní tlačítko (aplikace, složka, URL nebo příkaz):",
                        RectF::new(ix, iy, iw, 18.0),
                        11.5,
                        FontWeight::SemiBold,
                        text_sec,
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    iy += 22.0;

                    // Row 1: Label input + Target input + Browse button
                    let lbl_w = (iw * 0.30).clamp(110.0, 170.0);
                    let browse_w = 88.0;
                    let tgt_w = (iw - lbl_w - browse_w - 16.0).max(100.0);

                    let lbl_r = RectF::new(ix, iy, lbl_w, 30.0);
                    let ed_lbl = active_field == Some(SettingsTextField::QuickActionLabel);
                    p.fill_rounded_rect(lbl_r, 7.0, Rgba::from_u8(12, 14, 18, 1.0));
                    p.stroke_rounded_rect(lbl_r, 7.0, if ed_lbl { accent } else { border }, 1.0);
                    let lbl_disp = if ed_lbl {
                        format!("{}|", qa_label_buf)
                    } else if qa_label_buf.is_empty() {
                        "Název (např. YouTube)".to_string()
                    } else {
                        qa_label_buf.to_string()
                    };
                    p.draw_text(
                        &lbl_disp,
                        lbl_r.inset(6.0),
                        11.0,
                        FontWeight::Normal,
                        if qa_label_buf.is_empty() && !ed_lbl { text_mut } else { text_pri },
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    hits.push(SHit {
                        rect: lbl_r,
                        action: SettingsAction::FocusQuickActionLabel,
                        slider: None,
                    });

                    let tgt_r = RectF::new(lbl_r.right() + 8.0, iy, tgt_w, 30.0);
                    let ed_tgt = active_field == Some(SettingsTextField::QuickActionTarget);
                    p.fill_rounded_rect(tgt_r, 7.0, Rgba::from_u8(12, 14, 18, 1.0));
                    p.stroke_rounded_rect(tgt_r, 7.0, if ed_tgt { accent } else { border }, 1.0);
                    let tgt_disp = if ed_tgt {
                        format!("{}|", qa_target_buf)
                    } else if qa_target_buf.is_empty() {
                        "https://… nebo cesta k .exe".to_string()
                    } else {
                        qa_target_buf.to_string()
                    };
                    p.draw_text(
                        &tgt_disp,
                        tgt_r.inset(6.0),
                        11.0,
                        FontWeight::Normal,
                        if qa_target_buf.is_empty() && !ed_tgt { text_mut } else { text_pri },
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    hits.push(SHit {
                        rect: tgt_r,
                        action: SettingsAction::FocusQuickActionTarget,
                        slider: None,
                    });

                    draw_button(
                        p,
                        RectF::new(tgt_r.right() + 8.0, iy, browse_w, 30.0),
                        "Vybrat…",
                        false,
                        hovered,
                        card_bg,
                        card_hov,
                        accent,
                        text_pri,
                        SettingsAction::BrowseQuickActionTarget,
                        hits,
                    );
                    iy += 38.0;

                    // Row 2: Icon picker
                    p.draw_text(
                        "Ikona:",
                        RectF::new(ix, iy, 46.0, 28.0),
                        11.0,
                        FontWeight::SemiBold,
                        text_sec,
                        TextAlign::Left,
                        VAlign::Center,
                        false,
                    );
                    let icon_opts: [(&'static str, LucideIcon); 8] = [
                        ("zap", LucideIcon::Zap),
                        ("external", LucideIcon::ExternalLink),
                        ("folder", LucideIcon::FolderOpen),
                        ("terminal", LucideIcon::Terminal),
                        ("music", LucideIcon::Music2),
                        ("calendar", LucideIcon::Calendar),
                        ("sparkles", LucideIcon::Sparkles),
                        ("settings", LucideIcon::Settings),
                    ];
                    for (i, (key, ic)) in icon_opts.iter().enumerate() {
                        let ir = RectF::new(ix + 50.0 + i as f32 * 32.0, iy, 28.0, 28.0);
                        let sel = qa_icon == *key;
                        let ihov = hovered.map(|(hx, hy)| ir.contains(hx, hy)).unwrap_or(false);
                        p.fill_rounded_rect(
                            ir,
                            7.0,
                            if sel {
                                accent.with_alpha(0.28)
                            } else if ihov {
                                card_hov
                            } else {
                                card_bg
                            },
                        );
                        if sel {
                            p.stroke_rounded_rect(ir, 7.0, accent, 1.0);
                        }
                        p.draw_lucide_centered(*ic, ir, 13.5, if sel { text_pri } else { text_sec }, 1.9);
                        hits.push(SHit {
                            rect: ir,
                            action: SettingsAction::SetQuickActionIcon(key),
                            slider: None,
                        });
                    }
                    iy += 36.0;

                    // Row 3: Add button + Reset defaults button
                    draw_button(
                        p,
                        RectF::new(ix, iy, 150.0, 32.0),
                        "+ Přidat akci",
                        true,
                        hovered,
                        card_bg,
                        card_hov,
                        accent,
                        text_pri,
                        SettingsAction::AddCustomQuickAction,
                        hits,
                    );
                    draw_button(
                        p,
                        RectF::new(ix + 158.0, iy, 146.0, 32.0),
                        "Obnovit výchozí",
                        false,
                        hovered,
                        card_bg,
                        card_hov,
                        accent,
                        text_pri,
                        SettingsAction::ResetQuickActions,
                        hits,
                    );
                }
                _ => {}
            }
            *y += panel_r.h + 10.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_containers(
    p: &D2dPainter<'_>,
    content: RectF,
    y: &mut f32,
    state: &RuntimeState,
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    _border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    _text_sec: Rgba,
    text_mut: Rgba,
    hits: &mut Vec<SHit>,
) {
    draw_section_title(p, content.x, y, content.w, "Kontejnery a živé složky", text_pri);

    let bw = (content.w - 16.0) / 3.0;
    draw_button(
        p, RectF::new(content.x, *y, bw, 36.0), "+ Nový kontejner", true,
        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::CreateIconContainer, hits,
    );
    draw_button(
        p, RectF::new(content.x + bw + 8.0, *y, bw, 36.0), "+ Nová živá složka", false,
        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::CreateFolderPortal, hits,
    );
    draw_button(
        p, RectF::new(content.x + (bw + 8.0) * 2.0, *y, bw, 36.0), "Auto-třídění plochy", false,
        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::AutoOrganizeDesktop, hits,
    );
    *y += 48.0;

    for panel in &state.layout.panels {
        if !matches!(panel.kind, PanelKind::IconContainer | PanelKind::FolderPortal) {
            continue;
        }
        let r = RectF::new(content.x, *y, content.w, 46.0);
        p.fill_rounded_rect(r, 9.0, card_bg);
        let sub = match panel.kind {
            PanelKind::FolderPortal => panel
                .folder_path
                .clone()
                .unwrap_or_else(|| "Nevybraná složka".to_string()),
            _ => format!("{} položek", panel.items.len()),
        };
        let mon_badge = panel_monitor_badge(panel.monitor_id.as_deref(), &state.monitor_ids);
        p.draw_text(
            &panel.title,
            RectF::new(r.x + 12.0, r.y + 4.0, r.w - 138.0, 20.0),
            12.5,
            FontWeight::SemiBold,
            text_pri,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        let br = RectF::new(r.right() - 118.0, r.y + 13.0, 28.0, 20.0);
        p.fill_rounded_rect(br, 5.0, accent.with_alpha(0.18));
        p.draw_text(
            &mon_badge,
            br,
            10.0,
            FontWeight::Bold,
            accent,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        p.draw_text(
            &sub,
            RectF::new(r.x + 12.0, r.y + 24.0, r.w - 138.0, 16.0),
            10.5,
            FontWeight::Normal,
            text_mut,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        draw_button(
            p, RectF::new(r.right() - 82.0, r.y + 9.0, 72.0, 28.0), "Smazat", false,
            hovered, Rgba::from_u8(120, 35, 42, 0.8), Rgba::from_u8(190, 45, 55, 0.95),
            accent, Rgba::WHITE, SettingsAction::DeletePanel(panel.id.clone()), hits,
        );
        *y += 52.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_grid(
    p: &D2dPainter<'_>,
    content: RectF,
    y: &mut f32,
    state: &RuntimeState,
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    text_mut: Rgba,
    hits: &mut Vec<SHit>,
) {
    let s = &state.layout.settings;
    let inner_bg = Rgba::from_u8(18, 21, 28, 1.0);
    draw_section_title(p, content.x, y, content.w, "Chytrá mřížka a hlavní panel", text_pri);

    // 1. Grid & snap card
    let grid_card_h = 434.0;
    let (gx, mut gy, gw) = draw_group_box(
        p, content.x, *y, content.w, grid_card_h, "Mřížka a přichytávání", border, text_pri,
    );
    draw_toggle_row(
        p, gx, &mut gy, gw,
        "Přichytávání do mřížky (Grid Snap)",
        "Panely se automaticky rovnají a nikdy se nepřekrývají",
        s.grid_snap_enabled, hovered, inner_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleGridSnap, hits,
    );
    draw_toggle_row(
        p, gx, &mut gy, gw,
        "Zobrazit vodící linky mřížky trvale",
        "Jinak se linky zobrazí jen při přesunu nebo změně velikosti",
        s.show_grid_overlay, hovered, inner_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleGridOverlay, hits,
    );
    draw_slider_row(
        p, gx, &mut gy, gw, "Sloupce mřížky", &format!("{}", s.grid_columns),
        (s.grid_columns.saturating_sub(3) as f32) / 9.0, SliderKind::GridCols,
        inner_bg, accent, text_pri, text_sec, hits,
    );
    draw_slider_row(
        p, gx, &mut gy, gw, "Řádky mřížky", &format!("{}", s.grid_rows),
        (s.grid_rows.saturating_sub(2) as f32) / 6.0, SliderKind::GridRows,
        inner_bg, accent, text_pri, text_sec, hits,
    );
    draw_slider_row(
        p, gx, &mut gy, gw, "Mezera mezi panely", &format!("{} px", s.grid_gap),
        (s.grid_gap.saturating_sub(4) as f32) / 28.0, SliderKind::GridGap,
        inner_bg, accent, text_pri, text_sec, hits,
    );
    draw_slider_row(
        p, gx, &mut gy, gw, "Vnější okraj plochy", &format!("{} px", s.grid_margin),
        (s.grid_margin.saturating_sub(6) as f32) / 42.0, SliderKind::GridMargin,
        inner_bg, accent, text_pri, text_sec, hits,
    );
    draw_button(
        p, RectF::new(gx, gy + 2.0, 240.0, 34.0), "Automaticky srovnat panely", true,
        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::AutoPackPanels, hits,
    );
    *y += grid_card_h + 12.0;

    // 2. Reactive auto-hide taskbar card
    let tb_card_h = if s.taskbar_reactive_enabled { 278.0 } else { 162.0 };
    let (tx, mut ty, tw) = draw_group_box(
        p, content.x, *y, content.w, tb_card_h, "Hlavní panel (automatické skrývání)", border, text_pri,
    );
    draw_toggle_row(
        p, tx, &mut ty, tw,
        "Reaktivní animace při vyjetí lišty",
        "Plynule zmenší spodní panely, když vyjede skrytý hlavní panel",
        s.taskbar_reactive_enabled,
        hovered, inner_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleTaskbarReactive, hits,
    );
    draw_slider_row(
        p, tx, &mut ty, tw, "Rezerva pro skrytý hlavní panel", &format!("{} px", s.taskbar_padding),
        (s.taskbar_padding as f32) / 96.0, SliderKind::TaskbarPadding,
        inner_bg, accent, text_pri, text_sec, hits,
    );
    if s.taskbar_reactive_enabled {
        draw_slider_row(
            p, tx, &mut ty, tw,
            "Rychlost vysunutí lišty (zmenšení panelů)",
            &format!("{} ms", s.taskbar_anim_in_ms),
            (s.taskbar_anim_in_ms.saturating_sub(60) as f32) / 540.0,
            SliderKind::TaskbarAnimInMs,
            inner_bg, accent, text_pri, text_sec, hits,
        );
        draw_slider_row(
            p, tx, &mut ty, tw,
            "Rychlost zasunutí lišty (návrat panelů)",
            &format!("{} ms", s.taskbar_anim_out_ms),
            (s.taskbar_anim_out_ms.saturating_sub(60) as f32) / 540.0,
            SliderKind::TaskbarAnimOutMs,
            inner_bg, accent, text_pri, text_sec, hits,
        );
    }
    *y += tb_card_h + 12.0;
}

/// Draws a clean labeled setting row with a compact right-aligned segmented control pill.
#[allow(clippy::too_many_arguments)]
fn draw_segmented_row(
    p: &D2dPainter<'_>,
    x: f32,
    y: &mut f32,
    w: f32,
    label: &str,
    options: &[(&str, bool, SettingsAction)],
    hovered: Option<(f32, f32)>,
    card_hov: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    hits: &mut Vec<SHit>,
) {
    let row_h = 34.0;
    let seg_w = (w * 0.56).clamp(180.0, 310.0);
    let seg_x = x + w - seg_w;

    p.draw_text(
        label,
        RectF::new(x + 2.0, *y, (seg_x - x - 10.0).max(60.0), row_h),
        12.0,
        FontWeight::Medium,
        text_sec,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    let track = RectF::new(seg_x, *y + 3.0, seg_w, row_h - 6.0);
    p.fill_rounded_rect(track, 8.0, Rgba::from_u8(14, 16, 22, 0.95));
    p.stroke_rounded_rect(track.inset(0.5), 7.5, Rgba::from_u8(255, 255, 255, 0.08), 1.0);

    let n = options.len().max(1);
    let pad = 3.0;
    let opt_w = (track.w - pad * 2.0) / n as f32;
    for (i, (lbl, active, action)) in options.iter().enumerate() {
        let r = RectF::new(
            track.x + pad + i as f32 * opt_w,
            track.y + pad,
            opt_w,
            track.h - pad * 2.0,
        );
        let hov = hovered.map(|(hx, hy)| r.contains(hx, hy)).unwrap_or(false);
        if *active {
            p.fill_rounded_rect(r, 6.0, accent.with_alpha(0.28));
            p.stroke_rounded_rect(r.inset(0.5), 5.5, accent.with_alpha(0.75), 1.0);
        } else if hov {
            p.fill_rounded_rect(r, 6.0, card_hov);
        }
        p.draw_text(
            lbl,
            r,
            11.0,
            if *active { FontWeight::SemiBold } else { FontWeight::Medium },
            if *active { text_pri } else { text_sec },
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(SHit {
            rect: r,
            action: action.clone(),
            slider: None,
        });
    }
    *y += row_h + 6.0;
}

/// Draws a titled elevated section card ("okínko") wrapping related controls.
fn draw_group_box(
    p: &D2dPainter<'_>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    border: Rgba,
    text_pri: Rgba,
) -> (f32, f32, f32) {
    let r = RectF::new(x, y, w, h);
    p.fill_rounded_rect(r, 12.0, Rgba::from_u8(25, 28, 36, 1.0));
    p.stroke_rounded_rect(r.inset(0.5), 11.5, border, 1.0);
    p.draw_text(
        title,
        RectF::new(x + 14.0, y + 10.0, w - 28.0, 20.0),
        12.5,
        FontWeight::Bold,
        text_pri,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_line(
        x + 14.0,
        y + 34.0,
        x + w - 14.0,
        y + 34.0,
        Rgba::from_u8(255, 255, 255, 0.06),
        1.0,
    );
    (x + 14.0, y + 44.0, w - 28.0)
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_visuals(
    p: &D2dPainter<'_>,
    content: RectF,
    y: &mut f32,
    state: &RuntimeState,
    hovered: Option<(f32, f32)>,
    active_field: Option<SettingsTextField>,
    hex_buf: &str,
    active_slot: ColorSlot,
    card_bg: Rgba,
    card_hov: Rgba,
    border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    text_mut: Rgba,
    hits: &mut Vec<SHit>,
) {
    let s = &state.layout.settings;
    draw_section_title(p, content.x, y, content.w, "Vzhled a skleněný styl (živý náhled)", text_pri);

    // ── OKÍNKO 1: Barevný motiv ──────────────────────────────────────────────
    let custom_extra_h = if s.theme == "custom" {
        let grad_extra = if s.custom_fill_mode != "solid" { 34.0 + 58.0 } else { 0.0 };
        38.0 + 34.0 + grad_extra + 162.0 + 40.0
    } else {
        0.0
    };
    let g1_h = 44.0 + 42.0 + custom_extra_h + 10.0;
    let (gx, mut gy, gw) = draw_group_box(p, content.x, *y, content.w, g1_h, "Barevný motiv", border, text_pri);

    let themes = [
        ("gray", "Šedé sklo"),
        ("dark", "Tmavé"),
        ("light", "Světlé"),
        ("blue", "Modré"),
        ("custom", "Vlastní"),
    ];
    let gap = 6.0;
    let tw = (gw - 4.0 * gap) / 5.0;
    for (i, (key, lbl)) in themes.iter().enumerate() {
        let r = RectF::new(gx + i as f32 * (tw + gap), gy, tw, 32.0);
        let active = s.theme == *key;
        draw_button(
            p, r, lbl, active, hovered, card_bg, card_hov, accent, text_pri,
            SettingsAction::SetTheme(key), hits,
        );
    }
    gy += 42.0;

    if s.theme == "custom" {
        draw_segmented_row(
            p, gx, &mut gy, gw, "Typ výplně",
            &[
                ("Jednolitá", s.custom_fill_mode == "solid", SettingsAction::SetCustomFillMode("solid")),
                ("Přechod", s.custom_fill_mode != "solid", SettingsAction::SetCustomFillMode("gradient")),
            ],
            hovered, card_hov, accent, text_pri, text_sec, hits,
        );

        let swatches = ["#0f172a", "#1e293b", "#3b82f6", "#6366f1", "#8b5cf6", "#ec4899", "#10b981", "#f59e0b", "#ef4444", "#f8fafc"];
        draw_color_picker_row(
            p, gx, &mut gy, gw, "Barva 1:", &s.custom_color_1, ColorSlot::Custom1,
            &swatches, hovered, card_bg, card_hov, accent, text_pri, text_sec, hits,
        );

        if s.custom_fill_mode != "solid" {
            draw_color_picker_row(
                p, gx, &mut gy, gw, "Barva 2:", &s.custom_color_2, ColorSlot::Custom2,
                &swatches, hovered, card_bg, card_hov, accent, text_pri, text_sec, hits,
            );
            draw_slider_row(
                p, gx, &mut gy, gw, "Úhel přechodu", &format!("{}°", s.custom_gradient_angle),
                s.custom_gradient_angle as f32 / 360.0, SliderKind::CustomAngle,
                card_bg, accent, text_pri, text_sec, hits,
            );
        }

        let effective_slot = if s.custom_fill_mode == "solid" && active_slot == ColorSlot::Custom2 {
            ColorSlot::Custom1
        } else {
            active_slot
        };
        draw_live_color_studio(
            p, gx, &mut gy, gw, s, effective_slot, active_field, hex_buf,
            hovered, card_bg, card_hov, border, accent, text_pri, text_sec, hits,
        );

        draw_segmented_row(
            p, gx, &mut gy, gw, "Barva textu",
            &[
                ("Auto", s.custom_text_mode == "auto", SettingsAction::SetCustomTextMode("auto")),
                ("Světlý", s.custom_text_mode == "light", SettingsAction::SetCustomTextMode("light")),
                ("Tmavý", s.custom_text_mode == "dark", SettingsAction::SetCustomTextMode("dark")),
            ],
            hovered, card_hov, accent, text_pri, text_sec, hits,
        );
    }
    *y += g1_h + 14.0;

    // ── OKÍNKO 2: Sklo a tvar panelů ─────────────────────────────────────────
    let g2_h = 44.0 + 58.0 + 58.0 + 40.0 + 40.0 + 10.0;
    let (gx, mut gy, gw) = draw_group_box(p, content.x, *y, content.w, g2_h, "Sklo a tvar panelů", border, text_pri);

    let transp_pct = ((1.0 - s.opacity) * 100.0).round() as i32;
    draw_slider_row(
        p, gx, &mut gy, gw,
        "Průhlednost pozadí (0% plné → 100% čiré sklo)",
        &format!("{}%", transp_pct),
        (1.0 - s.opacity) as f32,
        SliderKind::Opacity,
        card_bg, accent, text_pri, text_sec, hits,
    );
    draw_slider_row(
        p, gx, &mut gy, gw,
        "Zaoblení rohů panelů",
        &format!("{} px", s.corner_radius),
        (s.corner_radius.saturating_sub(4) as f32) / 18.0,
        SliderKind::CornerRadius,
        card_bg, accent, text_pri, text_sec, hits,
    );
    draw_segmented_row(
        p, gx, &mut gy, gw, "Síla okraje",
        &[
            ("Jemný", s.border_style == "subtle", SettingsAction::SetBorderStyle("subtle")),
            ("Normální", s.border_style == "normal", SettingsAction::SetBorderStyle("normal")),
            ("Výrazný", s.border_style == "strong", SettingsAction::SetBorderStyle("strong")),
        ],
        hovered, card_hov, accent, text_pri, text_sec, hits,
    );
    draw_segmented_row(
        p, gx, &mut gy, gw, "Styl hlavičky",
        &[
            ("Klasická", s.header_style != "minimal", SettingsAction::SetHeaderStyle("classic")),
            ("Minimální", s.header_style == "minimal", SettingsAction::SetHeaderStyle("minimal")),
        ],
        hovered, card_hov, accent, text_pri, text_sec, hits,
    );
    *y += g2_h + 14.0;

    // ── OKÍNKO 3: Rozložení a typografie ─────────────────────────────────────
    let g3_h = 44.0 + 40.0 * 3.0 + 10.0;
    let (gx, mut gy, gw) = draw_group_box(p, content.x, *y, content.w, g3_h, "Rozložení a typografie", border, text_pri);

    draw_segmented_row(
        p, gx, &mut gy, gw, "Velikost ikon",
        &[
            ("Malé", s.icon_size == 28, SettingsAction::SetIconSize(28)),
            ("Střední", s.icon_size == 36, SettingsAction::SetIconSize(36)),
            ("Velké", s.icon_size == 46, SettingsAction::SetIconSize(46)),
        ],
        hovered, card_hov, accent, text_pri, text_sec, hits,
    );
    draw_segmented_row(
        p, gx, &mut gy, gw, "Velikost písma",
        &[
            ("Malé", s.font_scale == "small", SettingsAction::SetFontScale("small")),
            ("Střední", s.font_scale == "normal", SettingsAction::SetFontScale("normal")),
            ("Velké", s.font_scale == "large", SettingsAction::SetFontScale("large")),
        ],
        hovered, card_hov, accent, text_pri, text_sec, hits,
    );
    draw_segmented_row(
        p, gx, &mut gy, gw, "Hustota mřížky",
        &[
            ("Kompaktní", s.grid_density == "compact", SettingsAction::SetGridDensity("compact")),
            ("Normální", s.grid_density == "normal", SettingsAction::SetGridDensity("normal")),
            ("Prostorná", s.grid_density == "spacious", SettingsAction::SetGridDensity("spacious")),
        ],
        hovered, card_hov, accent, text_pri, text_sec, hits,
    );
    *y += g3_h + 14.0;

    // ── OKÍNKO 4: Akcent a detaily ───────────────────────────────────────────
    let g4_h = 44.0 + 36.0 + 52.0 + 10.0;
    let (gx, mut gy, gw) = draw_group_box(p, content.x, *y, content.w, g4_h, "Akcent a detaily", border, text_pri);

    let acc_swatches = ["#a1a1aa", "#38bdf8", "#818cf8", "#a78bfa", "#f472b6", "#34d399", "#fbbf24", "#fb7185"];
    draw_color_picker_row(
        p, gx, &mut gy, gw, "Akcent:", &s.accent_color, ColorSlot::Accent,
        &acc_swatches, hovered, card_bg, card_hov, accent, text_pri, text_sec, hits,
    );
    gy += 2.0;
    draw_toggle_row(
        p, gx, &mut gy, gw,
        "Zobrazit barevnou tečku v hlavičce",
        "Barevný indikátor vedle názvu každého panelu",
        s.show_accent_dot, hovered, card_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleAccentDot, hits,
    );
    *y += g4_h + 14.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_color_picker_row(
    p: &D2dPainter<'_>,
    x: f32,
    y: &mut f32,
    w: f32,
    label: &str,
    current_hex: &str,
    slot: ColorSlot,
    swatches: &[&'static str],
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    hits: &mut Vec<SHit>,
) {
    p.draw_text(
        label,
        RectF::new(x, *y, 64.0, 28.0),
        11.5,
        FontWeight::SemiBold,
        text_sec,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    let pal_w = 104.0;
    let sw_max_x = x + w - pal_w - 8.0;
    for (i, hex) in swatches.iter().enumerate() {
        let sx = x + 66.0 + i as f32 * 28.0;
        if sx + 22.0 > sw_max_x {
            break;
        }
        let sr = RectF::new(sx, *y + 3.0, 22.0, 22.0);
        p.fill_rounded_rect(sr, 6.0, parse_hex_rgba(hex, 1.0, (59, 130, 246)));
        if current_hex.eq_ignore_ascii_case(hex) {
            p.stroke_rounded_rect(sr, 6.0, Rgba::WHITE, 2.0);
        }
        let act = match slot {
            ColorSlot::Custom1 => SettingsAction::SetCustomColor1(hex),
            ColorSlot::Custom2 => SettingsAction::SetCustomColor2(hex),
            ColorSlot::Accent => SettingsAction::SetAccentColor(hex),
        };
        hits.push(SHit { rect: sr, action: act, slider: None });
    }

    // Native Windows full-spectrum color dialog button with live preview swatch
    let pal_r = RectF::new(x + w - pal_w, *y + 1.0, pal_w, 26.0);
    let hov = hovered.map(|(hx, hy)| pal_r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(pal_r, 7.0, if hov { card_hov } else { card_bg });
    p.stroke_rounded_rect(pal_r, 7.0, if hov { accent } else { Rgba::from_u8(255, 255, 255, 0.14) }, 1.0);
    let preview = RectF::new(pal_r.x + 5.0, pal_r.y + 5.0, 16.0, 16.0);
    p.fill_rounded_rect(preview, 4.0, parse_hex_rgba(current_hex, 1.0, (59, 130, 246)));
    p.stroke_rounded_rect(preview, 4.0, Rgba::from_u8(255, 255, 255, 0.45), 1.0);
    p.draw_lucide(
        LucideIcon::Palette,
        RectF::new(pal_r.x + 26.0, pal_r.y + 6.5, 13.0, 13.0),
        text_pri,
        1.9,
    );
    p.draw_text(
        "Paleta…",
        RectF::new(pal_r.x + 42.0, pal_r.y, pal_r.w - 46.0, pal_r.h),
        11.0,
        FontWeight::SemiBold,
        text_pri,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(SHit {
        rect: pal_r,
        action: SettingsAction::OpenColorDialog(slot),
        slider: None,
    });
    *y += 34.0;
}

/// Interactive live full-spectrum HSL + Hex mixer card inside the Visuals tab.
#[allow(clippy::too_many_arguments)]
fn draw_live_color_studio(
    p: &D2dPainter<'_>,
    x: f32,
    y: &mut f32,
    w: f32,
    s: &crate::core::models::AppearanceSettings,
    active_slot: ColorSlot,
    active_field: Option<SettingsTextField>,
    hex_buf: &str,
    hovered: Option<(f32, f32)>,
    card_bg: Rgba,
    card_hov: Rgba,
    border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    text_sec: Rgba,
    hits: &mut Vec<SHit>,
) {
    let card_h = 152.0;
    let card = RectF::new(x, *y, w, card_h);
    p.fill_rounded_rect(card, 10.0, card_bg);
    p.stroke_rounded_rect(card, 10.0, border, 1.0);

    let current_hex = match active_slot {
        ColorSlot::Custom1 => &s.custom_color_1,
        ColorSlot::Custom2 => &s.custom_color_2,
        ColorSlot::Accent => &s.accent_color,
    };
    let rgb = parse_hex_color(current_hex, (59, 130, 246));
    let (h_deg, sat, light) = rgb_to_hsl(rgb);

    // Top bar: slot selector (Barva 1 | Barva 2 | Akcent) + live swatch + editable #RRGGBB hex box
    let top_y = card.y + 10.0;
    let slots: &[(ColorSlot, &str)] = if s.custom_fill_mode == "solid" {
        &[(ColorSlot::Custom1, "Barva 1"), (ColorSlot::Accent, "Akcent")]
    } else {
        &[
            (ColorSlot::Custom1, "Barva 1"),
            (ColorSlot::Custom2, "Barva 2"),
            (ColorSlot::Accent, "Akcent"),
        ]
    };
    let mut sx = card.x + 12.0;
    for &(slot, lbl) in slots {
        let br = RectF::new(sx, top_y, 70.0, 24.0);
        draw_button(
            p, br, lbl, active_slot == slot, hovered,
            Rgba::from_u8(20, 22, 28, 0.9), card_hov, accent, text_pri,
            SettingsAction::SelectColorSlot(slot), hits,
        );
        sx += 76.0;
    }

    // Editable #RRGGBB hex input on top-right
    let hex_w = 92.0;
    let hex_r = RectF::new(card.right() - hex_w - 12.0, top_y, hex_w, 24.0);
    let editing_hex = active_field == Some(SettingsTextField::HexColor(active_slot));
    p.fill_rounded_rect(hex_r, 6.0, Rgba::from_u8(12, 14, 18, 1.0));
    p.stroke_rounded_rect(hex_r, 6.0, if editing_hex { accent } else { border }, 1.0);
    let hex_disp = if editing_hex {
        format!("{}|", hex_buf)
    } else {
        format_hex_color(rgb).to_uppercase()
    };
    p.draw_text(
        &hex_disp,
        hex_r.inset(4.0),
        11.0,
        FontWeight::SemiBold,
        text_pri,
        TextAlign::Center,
        VAlign::Center,
        false,
    );
    hits.push(SHit {
        rect: hex_r,
        action: SettingsAction::FocusHexInput(active_slot),
        slider: None,
    });

    // Live big color swatch next to hex box
    let sw_r = RectF::new(hex_r.x - 30.0, top_y, 24.0, 24.0);
    p.fill_rounded_rect(sw_r, 6.0, Rgba::from_u8(rgb.0, rgb.1, rgb.2, 1.0));
    p.stroke_rounded_rect(sw_r, 6.0, Rgba::from_u8(255, 255, 255, 0.5), 1.0);
    hits.push(SHit {
        rect: sw_r,
        action: SettingsAction::OpenColorDialog(active_slot),
        slider: None,
    });

    // 1. Live Rainbow Hue bar (36 smooth spectrum steps!)
    let track_x = card.x + 80.0;
    let track_w = (card.w - 96.0).max(80.0);

    let hue_y = card.y + 48.0;
    p.draw_text("Odstín", RectF::new(card.x + 12.0, hue_y - 4.0, 64.0, 20.0), 11.0, FontWeight::SemiBold, text_sec, TextAlign::Left, VAlign::Center, false);
    let hue_track = RectF::new(track_x, hue_y + 1.0, track_w, 12.0);
    let steps = 36usize;
    let seg_w = track_w / steps as f32;
    for i in 0..steps {
        let deg = (i as f32 / steps as f32) * 360.0;
        let (r, g, b) = hsl_to_rgb(deg, 0.92, 0.55);
        let seg = RectF::new(hue_track.x + i as f32 * seg_w, hue_track.y, seg_w + 0.6, hue_track.h);
        p.fill_rect(seg, Rgba::from_u8(r, g, b, 1.0));
    }
    p.stroke_rounded_rect(hue_track, 4.0, Rgba::from_u8(255, 255, 255, 0.25), 1.0);
    let hue_knob_x = hue_track.x + (h_deg / 360.0).clamp(0.0, 1.0) * hue_track.w;
    p.fill_circle(hue_knob_x, hue_track.y + 6.0, 7.5, Rgba::WHITE);
    let (hr, hg, hb) = hsl_to_rgb(h_deg, 1.0, 0.5);
    p.fill_circle(hue_knob_x, hue_track.y + 6.0, 4.5, Rgba::from_u8(hr, hg, hb, 1.0));
    let hue_hit = RectF::new(hue_track.x, hue_track.y - 6.0, hue_track.w, 24.0);
    hits.push(SHit {
        rect: hue_hit,
        action: SettingsAction::SetColorHsl(active_slot, Some(h_deg), None, None),
        slider: Some(SliderKind::ColorHue(active_slot)),
    });

    // 2. Live Saturation bar
    let sat_y = card.y + 82.0;
    p.draw_text("Sytost", RectF::new(card.x + 12.0, sat_y - 4.0, 64.0, 20.0), 11.0, FontWeight::SemiBold, text_sec, TextAlign::Left, VAlign::Center, false);
    let sat_track = RectF::new(track_x, sat_y + 2.0, track_w, 10.0);
    let (sr0, sg0, sb0) = hsl_to_rgb(h_deg, 0.0, light);
    let (sr1, sg1, sb1) = hsl_to_rgb(h_deg, 1.0, light);
    p.fill_rounded_gradient(
        sat_track,
        5.0,
        Rgba::from_u8(sr0, sg0, sb0, 1.0),
        Rgba::from_u8(sr1, sg1, sb1, 1.0),
        90.0,
    );
    p.stroke_rounded_rect(sat_track, 5.0, Rgba::from_u8(255, 255, 255, 0.2), 1.0);
    let sat_knob_x = sat_track.x + sat.clamp(0.0, 1.0) * sat_track.w;
    p.fill_circle(sat_knob_x, sat_track.y + 5.0, 7.0, Rgba::WHITE);
    let sat_hit = RectF::new(sat_track.x, sat_track.y - 7.0, sat_track.w, 24.0);
    hits.push(SHit {
        rect: sat_hit,
        action: SettingsAction::SetColorHsl(active_slot, None, Some(sat), None),
        slider: Some(SliderKind::ColorSat(active_slot)),
    });

    // 3. Live Lightness bar
    let lit_y = card.y + 116.0;
    p.draw_text("Jas", RectF::new(card.x + 12.0, lit_y - 4.0, 64.0, 20.0), 11.0, FontWeight::SemiBold, text_sec, TextAlign::Left, VAlign::Center, false);
    let lit_track = RectF::new(track_x, lit_y + 2.0, track_w, 10.0);
    let (lr0, lg0, lb0) = hsl_to_rgb(h_deg, sat, 0.06);
    let (lr1, lg1, lb1) = hsl_to_rgb(h_deg, sat, 0.94);
    p.fill_rounded_gradient(
        lit_track,
        5.0,
        Rgba::from_u8(lr0, lg0, lb0, 1.0),
        Rgba::from_u8(lr1, lg1, lb1, 1.0),
        90.0,
    );
    p.stroke_rounded_rect(lit_track, 5.0, Rgba::from_u8(255, 255, 255, 0.2), 1.0);
    let lit_norm = ((light - 0.05) / 0.90).clamp(0.0, 1.0);
    let lit_knob_x = lit_track.x + lit_norm * lit_track.w;
    p.fill_circle(lit_knob_x, lit_track.y + 5.0, 7.0, Rgba::WHITE);
    let lit_hit = RectF::new(lit_track.x, lit_track.y - 7.0, lit_track.w, 24.0);
    hits.push(SHit {
        rect: lit_hit,
        action: SettingsAction::SetColorHsl(active_slot, None, None, Some(light)),
        slider: Some(SliderKind::ColorLight(active_slot)),
    });

    *y += card_h + 10.0;
}

#[allow(clippy::too_many_arguments)]
fn draw_tab_profiles(
    p: &D2dPainter<'_>,
    content: RectF,
    y: &mut f32,
    state: &RuntimeState,
    hovered: Option<(f32, f32)>,
    active_field: Option<SettingsTextField>,
    profile_buf: &str,
    capturing_hotkey: bool,
    card_bg: Rgba,
    card_hov: Rgba,
    border: Rgba,
    accent: Rgba,
    text_pri: Rgba,
    _text_sec: Rgba,
    text_mut: Rgba,
    hits: &mut Vec<SHit>,
) {
    draw_section_title(p, content.x, y, content.w, "Plocha a systém", text_pri);

    draw_toggle_row(
        p, content.x, y, content.w,
        "Zamknout rozložení panelů",
        "Zabrání nechtěnému přesunu nebo změně velikosti panelů",
        state.layout.settings.lock_layout, hovered, card_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleLockLayout, hits,
    );
    draw_toggle_row(
        p, content.x, y, content.w,
        "Skrýt původní ikony plochy Windows",
        "Skryje pouze SysListView32 — tapeta plochy zůstane nedotčená",
        state.layout.hide_native_icons, hovered, card_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleHideNativeIcons, hits,
    );
    draw_toggle_row(
        p, content.x, y, content.w,
        "Spouštět automaticky s Windows",
        "Zapíše produkční aplikaci do HKCU\\...\\Run",
        is_start_with_windows_enabled(), hovered, card_bg, card_hov, accent, text_pri, text_mut,
        SettingsAction::ToggleStartWithWindows, hits,
    );

    // Global Hotkey card for Desktop Peek
    let hk_r = RectF::new(content.x, *y, content.w, 54.0);
    p.fill_rounded_rect(hk_r, 9.0, card_bg);
    if capturing_hotkey {
        p.stroke_rounded_rect(hk_r, 9.0, accent, 1.3);
    }
    p.draw_text(
        "Klávesová zkratka (Desktop Peek)",
        RectF::new(hk_r.x + 12.0, hk_r.y + 6.0, hk_r.w - 245.0, 20.0),
        12.5,
        FontWeight::SemiBold,
        text_pri,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    let hk_sub = if capturing_hotkey {
        "Stiskni požadovanou kombinaci kláves (Esc = zrušit)…"
    } else {
        "Globální zkratka pro rychlé schování / zobrazení panelů"
    };
    p.draw_text(
        hk_sub,
        RectF::new(hk_r.x + 12.0, hk_r.y + 27.0, hk_r.w - 245.0, 18.0),
        10.5,
        FontWeight::Normal,
        if capturing_hotkey { accent } else { text_mut },
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    let cur_hk = if capturing_hotkey {
        "Čekám…".to_string()
    } else if state.layout.settings.peek_hotkey.is_empty() {
        "Vypnuto".to_string()
    } else {
        state.layout.settings.peek_hotkey.clone()
    };
    draw_button(
        p,
        RectF::new(hk_r.right() - 228.0, hk_r.y + 12.0, 140.0, 30.0),
        &cur_hk,
        capturing_hotkey,
        hovered,
        Rgba::from_u8(16, 20, 28, 1.0),
        card_hov,
        accent,
        text_pri,
        SettingsAction::StartCapturePeekHotkey,
        hits,
    );
    draw_button(
        p,
        RectF::new(hk_r.right() - 82.0, hk_r.y + 12.0, 72.0, 30.0),
        "Vypnout",
        false,
        hovered,
        Rgba::from_u8(42, 46, 58, 1.0),
        card_hov,
        accent,
        text_pri,
        SettingsAction::SetPeekHotkey(String::new()),
        hits,
    );
    *y += 62.0;

    // Backup (Export / Import) & Multi-monitor recovery row
    let has_sec = state.monitor_ids.len() > 1
        || state.layout.panels.iter().any(|pn| pn.monitor_id.is_some());
    let cols_n = if has_sec { 3.0 } else { 2.0 };
    let bw = (content.w - 8.0 * (cols_n - 1.0)) / cols_n;
    draw_button(
        p,
        RectF::new(content.x, *y, bw, 34.0),
        "Exportovat rozložení…",
        false,
        hovered,
        card_bg,
        card_hov,
        accent,
        text_pri,
        SettingsAction::ExportLayout,
        hits,
    );
    draw_button(
        p,
        RectF::new(content.x + bw + 8.0, *y, bw, 34.0),
        "Importovat rozložení…",
        false,
        hovered,
        card_bg,
        card_hov,
        accent,
        text_pri,
        SettingsAction::ImportLayout,
        hits,
    );
    if has_sec {
        draw_button(
            p,
            RectF::new(content.x + (bw + 8.0) * 2.0, *y, bw, 34.0),
            "Vše na Monitor 1",
            false,
            hovered,
            card_bg,
            card_hov,
            accent,
            text_pri,
            SettingsAction::ResetAllMonitorsToPrimary,
            hits,
        );
    }
    *y += 46.0;

    *y += 8.0;
    draw_section_title(p, content.x, y, content.w, "Profily rozložení", text_pri);

    // New profile input
    let inp_r = RectF::new(content.x, *y, content.w - 130.0, 32.0);
    let editing = active_field == Some(SettingsTextField::NewProfileName);
    p.fill_rounded_rect(inp_r, 7.0, Rgba::from_u8(12, 14, 18, 1.0));
    p.stroke_rounded_rect(inp_r, 7.0, if editing { accent } else { border }, 1.0);
    let txt = if editing {
        format!("{}|", profile_buf)
    } else if profile_buf.is_empty() {
        "Název nového profilu (např. Práce / Hraní)…".to_string()
    } else {
        profile_buf.to_string()
    };
    p.draw_text(
        &txt,
        inp_r.inset(6.0),
        11.5,
        FontWeight::Normal,
        if profile_buf.is_empty() && !editing { text_mut } else { text_pri },
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(SHit {
        rect: inp_r,
        action: SettingsAction::FocusNewProfileName,
        slider: None,
    });
    draw_button(
        p, RectF::new(inp_r.right() + 8.0, *y, 122.0, 32.0), "Uložit profil", true,
        hovered, card_bg, card_hov, accent, text_pri, SettingsAction::SaveNewProfile, hits,
    );
    *y += 44.0;

    for prof in &state.layout.profiles {
        let active = state.layout.active_profile_id.as_deref() == Some(&prof.id);
        let r = RectF::new(content.x, *y, content.w, 46.0);
        p.fill_rounded_rect(r, 9.0, if active { accent.with_alpha(0.18) } else { card_bg });
        if active {
            p.stroke_rounded_rect(r, 9.0, accent.with_alpha(0.65), 1.0);
        }
        p.draw_text(
            &prof.name,
            RectF::new(r.x + 12.0, r.y + 4.0, r.w - 230.0, 20.0),
            12.5,
            FontWeight::SemiBold,
            text_pri,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        p.draw_text(
            &format!("{} panelů", prof.panels.len()),
            RectF::new(r.x + 12.0, r.y + 24.0, r.w - 230.0, 16.0),
            10.5,
            FontWeight::Normal,
            text_mut,
            TextAlign::Left,
            VAlign::Center,
            false,
        );

        draw_button(
            p, RectF::new(r.right() - 216.0, r.y + 9.0, 66.0, 28.0), "Načíst", true,
            hovered, card_bg, card_hov, accent, text_pri, SettingsAction::LoadProfile(prof.id.clone()), hits,
        );
        draw_button(
            p, RectF::new(r.right() - 144.0, r.y + 9.0, 74.0, 28.0), "Přepsat", false,
            hovered, card_bg, card_hov, accent, text_pri, SettingsAction::OverwriteProfile(prof.id.clone()), hits,
        );
        draw_button(
            p, RectF::new(r.right() - 64.0, r.y + 9.0, 56.0, 28.0), "×", false,
            hovered, Rgba::from_u8(120, 35, 42, 0.8), Rgba::from_u8(190, 45, 55, 0.95),
            accent, Rgba::WHITE, SettingsAction::DeleteProfile(prof.id.clone()), hits,
        );
        *y += 52.0;
    }
}

pub fn handle_settings_window_msg(
    win: &mut SettingsWindow,
    gfx: &GraphicsEngine,
    state: &RuntimeState,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> (Option<SettingsAction>, bool) {
    let mut should_close = false;
    let mut action = None;

    match msg {
        WM_SIZE => {
            win.resize_if_needed(gfx);
            win.render(gfx, state);
        }
        WM_MOUSEMOVE => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            action = win.on_mouse_move(x, y);
            if action.is_none() {
                win.render(gfx, state);
            }
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as f32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
            action = win.on_mouse_down(x, y);
        }
        WM_LBUTTONUP => {
            win.on_mouse_up();
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            win.on_scroll(delta);
            win.render(gfx, state);
        }
        WM_CHAR => {
            if let Some(ch) = char::from_u32(wparam.0 as u32) {
                if ch == '\r' {
                    match win.active_field {
                        Some(SettingsTextField::IcsUrl) => {
                            win.active_field = None;
                            action = Some(SettingsAction::SyncIcsNow);
                        }
                        Some(SettingsTextField::NewProfileName) => {
                            win.active_field = None;
                            action = Some(SettingsAction::SaveNewProfile);
                        }
                        Some(SettingsTextField::HexColor(slot)) => {
                            let val = win.hex_buf.clone();
                            win.active_field = None;
                            action = Some(SettingsAction::SetColorHex(slot, val));
                        }
                        Some(SettingsTextField::QuickActionLabel) => {
                            win.active_field = Some(SettingsTextField::QuickActionTarget);
                            win.render(gfx, state);
                        }
                        Some(SettingsTextField::QuickActionTarget) => {
                            win.active_field = None;
                            action = Some(SettingsAction::AddCustomQuickAction);
                        }
                        None => {}
                    }
                } else if ch == '\x1b' {
                    win.active_field = None;
                    win.render(gfx, state);
                } else if win.on_char(ch) {
                    // Live-apply valid 6-digit hex codes as soon as typed/pasted!
                    if let Some(SettingsTextField::HexColor(slot)) = win.active_field {
                        let cleaned = win.hex_buf.trim().trim_start_matches('#');
                        if cleaned.len() == 6 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
                            action = Some(SettingsAction::SetColorHex(slot, format!("#{}", cleaned)));
                        }
                    }
                    if action.is_none() {
                        win.render(gfx, state);
                    }
                }
            }
        }
        WM_KEYDOWN => {
            if win.capturing_hotkey {
                if wparam.0 == 0x1B {
                    win.capturing_hotkey = false;
                    win.render(gfx, state);
                } else if let Some(spec) = format_hotkey_from_vk(wparam.0 as u32) {
                    win.capturing_hotkey = false;
                    action = Some(SettingsAction::SetPeekHotkey(spec));
                }
            } else if wparam.0 == 0x1B {
                win.active_field = None;
                win.render(gfx, state);
            }
        }
        WM_CLOSE => {
            should_close = true;
        }
        _ => {}
    }
    (action, should_close)
}
