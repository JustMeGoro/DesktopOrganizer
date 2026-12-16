use crate::core::{
    models::{AppearanceSettings, PanelConfig, PanelKind},
    win32_desktop::MonitorInfo,
};
use crate::render::{
    d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign},
    lucide_data::LucideIcon,
    theme::{ResolvedTheme, Rgba},
};

pub const POPOVER_WIDTH: f32 = 258.0;

#[derive(Debug, Clone, PartialEq)]
pub enum PanelPopoverAction {
    Close,
    RenamePanel,
    MoveToMonitor(Option<String>), // None = primary, Some(id) = specific monitor
    ToggleMonitorBattery,
    ToggleMonitorDisks,
    ToggleMonitorTemp,
    ToggleMonitorGpu,
    ToggleMonitorNetwork,
    ToggleMonitorUptime,
    TogglePanelViewMode,
    PickPortalFolder,
    AddFilesToContainer,
    EditWeatherCity,
    RefreshWeather,
    ToggleScheduleMode,
    PickScheduleImage,
    CalendarRefreshIcs,
    FavoritesBrowseApp,
    ClipboardClearUnpinned,
    PomodoroPreset(u32),
    PomodoroReset,
    OpenQuickActionsConfig,
    OpenGlobalSettings,
}

#[derive(Debug, Clone)]
pub struct PanelPopoverHit {
    pub rect: RectF,
    pub action: PanelPopoverAction,
}

fn widget_section_row_count(kind: &PanelKind) -> usize {
    match kind {
        PanelKind::SystemMonitor => 6,
        PanelKind::SchoolSchedule => 3,
        PanelKind::ClockWeather
        | PanelKind::FolderPortal
        | PanelKind::IconContainer
        | PanelKind::PomodoroTimer => 2,
        PanelKind::CalendarTasks
        | PanelKind::FavoritesDock
        | PanelKind::ClipboardHistory
        | PanelKind::QuickDock => 1,
        _ => 0,
    }
}

/// Computes exact popover `(width, height)` in logical DIPs for a given panel and monitor list.
pub fn compute_popover_size(panel: &PanelConfig, monitors: &[MonitorInfo]) -> (f32, f32) {
    let mon_count = monitors.len().max(1);
    let single_hint_h = if mon_count <= 1 { 18.0 } else { 0.0 };
    let widget_rows = widget_section_row_count(&panel.kind);
    let widget_section_h = if widget_rows > 0 {
        24.0 + widget_rows as f32 * 30.0 + 8.0
    } else {
        0.0
    };

    // Header (36) + Monitor label (22) + Monitor rows (mon_count * 30) + hint + widget section + rename (30) + footer (38) + padding (14)
    let h = 36.0 + 22.0 + mon_count as f32 * 30.0 + single_hint_h + widget_section_h + 30.0 + 38.0 + 14.0;
    (POPOVER_WIDTH, h)
}

/// Draws the per-panel floating settings popover and returns its clickable hit regions.
#[allow(clippy::too_many_arguments)]
pub fn draw_panel_settings_popover(
    p: &D2dPainter<'_>,
    width: f32,
    height: f32,
    panel: &PanelConfig,
    settings: &AppearanceSettings,
    monitors: &[MonitorInfo],
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
) -> Vec<PanelPopoverHit> {
    let mut hits = Vec::new();
    let outer = RectF::new(1.0, 1.0, (width - 2.0).max(40.0), (height - 2.0).max(40.0));

    // Crisp dark glassmorphic card background
    p.fill_rounded_gradient(
        outer,
        12.0,
        Rgba::from_u8(22, 26, 35, 0.96),
        Rgba::from_u8(15, 18, 25, 0.97),
        160.0,
    );
    p.stroke_rounded_rect(outer.inset(0.5), 11.5, Rgba::from_u8(255, 255, 255, 0.16), 1.0);

    let pad = 12.0;
    let inner_w = outer.w - pad * 2.0;
    let mut y = outer.y + 8.0;

    // 1. Header bar
    p.draw_lucide(
        LucideIcon::Settings,
        RectF::new(outer.x + pad, y + 4.0, 14.0, 14.0),
        theme.accent,
        2.0,
    );
    p.draw_text(
        &panel.title,
        RectF::new(outer.x + pad + 20.0, y, inner_w - 44.0, 22.0),
        12.5,
        FontWeight::SemiBold,
        Rgba::WHITE,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    let close_r = RectF::new(outer.right() - pad - 22.0, y, 22.0, 22.0);
    let close_hov = hovered_pt.map(|(hx, hy)| close_r.contains(hx, hy)).unwrap_or(false);
    if close_hov {
        p.fill_rounded_rect(close_r, 6.0, Rgba::from_u8(255, 255, 255, 0.12));
    }
    p.draw_lucide_centered(
        LucideIcon::X,
        close_r,
        12.0,
        if close_hov { Rgba::WHITE } else { Rgba::from_u8(180, 188, 200, 0.9) },
        2.0,
    );
    hits.push(PanelPopoverHit {
        rect: close_r,
        action: PanelPopoverAction::Close,
    });

    y += 26.0;
    p.draw_line(
        outer.x + pad,
        y,
        outer.right() - pad,
        y,
        Rgba::from_u8(255, 255, 255, 0.10),
        1.0,
    );
    y += 8.0;

    // 2. Monitor selector section
    p.draw_text(
        "MONITOR",
        RectF::new(outer.x + pad, y, inner_w, 16.0),
        9.5,
        FontWeight::SemiBold,
        Rgba::from_u8(148, 163, 184, 0.9),
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    y += 18.0;

    let active_mon_id = panel.monitor_id.as_deref();
    for (idx, mon) in monitors.iter().enumerate() {
        let is_selected = match active_mon_id {
            None => idx == 0,
            Some(id) => mon.id == id,
        };
        let row_r = RectF::new(outer.x + pad, y, inner_w, 26.0);
        let is_hov = hovered_pt.map(|(hx, hy)| row_r.contains(hx, hy)).unwrap_or(false);

        let bg = if is_selected {
            theme.accent.with_alpha(0.20)
        } else if is_hov {
            Rgba::from_u8(255, 255, 255, 0.09)
        } else {
            Rgba::from_u8(255, 255, 255, 0.04)
        };
        p.fill_rounded_rect(row_r, 7.0, bg);
        if is_selected {
            p.stroke_rounded_rect(row_r.inset(0.5), 6.5, theme.accent.with_alpha(0.55), 1.0);
        }

        p.draw_lucide(
            LucideIcon::Monitor,
            RectF::new(row_r.x + 8.0, row_r.y + 6.0, 14.0, 14.0),
            if is_selected { theme.accent } else { Rgba::from_u8(180, 190, 205, 0.85) },
            1.9,
        );
        p.draw_text(
            &mon.label,
            RectF::new(row_r.x + 28.0, row_r.y, row_r.w - 52.0, row_r.h),
            11.5,
            if is_selected { FontWeight::SemiBold } else { FontWeight::Normal },
            Rgba::WHITE,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        if is_selected {
            p.draw_lucide(
                LucideIcon::Check,
                RectF::new(row_r.right() - 22.0, row_r.y + 6.0, 14.0, 14.0),
                theme.accent,
                2.2,
            );
        }

        let target_id = if mon.is_primary {
            None
        } else {
            Some(mon.id.clone())
        };
        hits.push(PanelPopoverHit {
            rect: row_r,
            action: PanelPopoverAction::MoveToMonitor(target_id),
        });
        y += 30.0;
    }

    if monitors.len() <= 1 {
        p.draw_text(
            "Připoj druhý monitor pro přepnutí",
            RectF::new(outer.x + pad + 2.0, y - 2.0, inner_w - 4.0, 16.0),
            10.0,
            FontWeight::Normal,
            Rgba::from_u8(148, 163, 184, 0.72),
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        y += 18.0;
    }

    // Helper closures for widget-specific toggle & action rows
    let draw_toggle_row = |p: &D2dPainter<'_>,
                           hits: &mut Vec<PanelPopoverHit>,
                           y: &mut f32,
                           label: &str,
                           checked: bool,
                           action: PanelPopoverAction| {
        let row_r = RectF::new(outer.x + pad, *y, inner_w, 26.0);
        let is_hov = hovered_pt.map(|(hx, hy)| row_r.contains(hx, hy)).unwrap_or(false);
        if is_hov {
            p.fill_rounded_rect(row_r, 7.0, Rgba::from_u8(255, 255, 255, 0.08));
        }
        p.draw_text(
            label,
            RectF::new(row_r.x + 6.0, row_r.y, row_r.w - 46.0, row_r.h),
            11.5,
            FontWeight::Normal,
            Rgba::from_u8(235, 240, 248, 0.95),
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        // Compact pill switch
        let sw_w = 30.0;
        let sw_h = 16.0;
        let sw_r = RectF::new(
            row_r.right() - sw_w - 4.0,
            row_r.y + (row_r.h - sw_h) * 0.5,
            sw_w,
            sw_h,
        );
        p.fill_rounded_rect(
            sw_r,
            sw_h * 0.5,
            if checked {
                theme.accent
            } else {
                Rgba::from_u8(255, 255, 255, 0.16)
            },
        );
        let knob_cx = if checked {
            sw_r.right() - 8.0
        } else {
            sw_r.x + 8.0
        };
        p.fill_circle(knob_cx, sw_r.y + sw_h * 0.5, 5.5, Rgba::WHITE);

        hits.push(PanelPopoverHit {
            rect: row_r,
            action,
        });
        *y += 30.0;
    };

    let draw_action_row = |p: &D2dPainter<'_>,
                           hits: &mut Vec<PanelPopoverHit>,
                           y: &mut f32,
                           icon: LucideIcon,
                           label: &str,
                           action: PanelPopoverAction| {
        let row_r = RectF::new(outer.x + pad, *y, inner_w, 26.0);
        let is_hov = hovered_pt.map(|(hx, hy)| row_r.contains(hx, hy)).unwrap_or(false);
        p.fill_rounded_rect(
            row_r,
            7.0,
            if is_hov {
                Rgba::from_u8(255, 255, 255, 0.11)
            } else {
                Rgba::from_u8(255, 255, 255, 0.05)
            },
        );
        p.draw_lucide(
            icon,
            RectF::new(row_r.x + 8.0, row_r.y + 6.0, 13.5, 13.5),
            if is_hov { Rgba::WHITE } else { Rgba::from_u8(180, 192, 210, 0.9) },
            1.9,
        );
        p.draw_text(
            label,
            RectF::new(row_r.x + 28.0, row_r.y, row_r.w - 34.0, row_r.h),
            11.5,
            FontWeight::Normal,
            Rgba::from_u8(235, 240, 248, 0.95),
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        hits.push(PanelPopoverHit {
            rect: row_r,
            action,
        });
        *y += 30.0;
    };

    // 3. Widget-specific settings section (if any)
    if widget_section_row_count(&panel.kind) > 0 {
        y += 4.0;
        p.draw_line(
            outer.x + pad,
            y,
            outer.right() - pad,
            y,
            Rgba::from_u8(255, 255, 255, 0.08),
            1.0,
        );
        y += 8.0;
        p.draw_text(
            "NASTAVENÍ OKÉNKA",
            RectF::new(outer.x + pad, y, inner_w, 16.0),
            9.5,
            FontWeight::SemiBold,
            Rgba::from_u8(148, 163, 184, 0.9),
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        y += 18.0;

        match panel.kind {
            PanelKind::SystemMonitor => {
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Zobrazit baterii",
                    settings.show_battery_in_monitor,
                    PanelPopoverAction::ToggleMonitorBattery,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Zobrazit disky",
                    settings.show_disks_in_monitor,
                    PanelPopoverAction::ToggleMonitorDisks,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Teplota CPU",
                    settings.show_temp_in_monitor,
                    PanelPopoverAction::ToggleMonitorTemp,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Využití GPU",
                    settings.show_gpu_in_monitor,
                    PanelPopoverAction::ToggleMonitorGpu,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Síť (Down / Up)",
                    settings.show_network_in_monitor,
                    PanelPopoverAction::ToggleMonitorNetwork,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Doba běhu (Uptime)",
                    settings.show_uptime_in_monitor,
                    PanelPopoverAction::ToggleMonitorUptime,
                );
            }
            PanelKind::ClockWeather => {
                let city = panel.city.as_deref().unwrap_or("Praha");
                let city_lbl = format!("Změnit město ({})", city);
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::MapPin,
                    &city_lbl,
                    PanelPopoverAction::EditWeatherCity,
                );
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::RefreshCw,
                    "Aktualizovat počasí",
                    PanelPopoverAction::RefreshWeather,
                );
            }
            PanelKind::FolderPortal => {
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Zobrazení mřížkou",
                    panel.view_mode == "grid",
                    PanelPopoverAction::TogglePanelViewMode,
                );
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::FolderOpen,
                    "Vybrat jinou složku…",
                    PanelPopoverAction::PickPortalFolder,
                );
            }
            PanelKind::IconContainer => {
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Zobrazení mřížkou",
                    panel.view_mode == "grid",
                    PanelPopoverAction::TogglePanelViewMode,
                );
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::Plus,
                    "Přidat soubory…",
                    PanelPopoverAction::AddFilesToContainer,
                );
            }
            PanelKind::SchoolSchedule => {
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Režim obrázku",
                    settings.schedule_display_mode == "image",
                    PanelPopoverAction::ToggleScheduleMode,
                );
                draw_toggle_row(
                    p,
                    &mut hits,
                    &mut y,
                    "Zobrazení mřížkou",
                    panel.view_mode == "grid",
                    PanelPopoverAction::TogglePanelViewMode,
                );
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::Image,
                    "Vybrat obrázek rozvrhu…",
                    PanelPopoverAction::PickScheduleImage,
                );
            }
            PanelKind::CalendarTasks => {
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::RefreshCw,
                    "Synchronizovat kalendář",
                    PanelPopoverAction::CalendarRefreshIcs,
                );
            }
            PanelKind::FavoritesDock => {
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::Plus,
                    "Přidat aplikaci…",
                    PanelPopoverAction::FavoritesBrowseApp,
                );
            }
            PanelKind::ClipboardHistory => {
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::Eraser,
                    "Smazat nepřipnuté",
                    PanelPopoverAction::ClipboardClearUnpinned,
                );
            }
            PanelKind::PomodoroTimer => {
                // Row 1: 4 preset pills
                let presets: [(u32, &str); 4] = [(25, "25m"), (45, "45m"), (5, "5m"), (15, "15m")];
                let gap = 6.0;
                let pill_w = (inner_w - gap * 3.0) / 4.0;
                for (i, (mins, lbl)) in presets.iter().enumerate() {
                    let r = RectF::new(outer.x + pad + i as f32 * (pill_w + gap), y, pill_w, 26.0);
                    let hov = hovered_pt.map(|(hx, hy)| r.contains(hx, hy)).unwrap_or(false);
                    p.fill_rounded_rect(
                        r,
                        7.0,
                        if hov {
                            theme.accent.with_alpha(0.28)
                        } else {
                            Rgba::from_u8(255, 255, 255, 0.06)
                        },
                    );
                    p.draw_text(
                        lbl,
                        r,
                        11.5,
                        FontWeight::SemiBold,
                        Rgba::WHITE,
                        TextAlign::Center,
                        VAlign::Center,
                        false,
                    );
                    hits.push(PanelPopoverHit {
                        rect: r,
                        action: PanelPopoverAction::PomodoroPreset(*mins),
                    });
                }
                y += 30.0;
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::RotateCcw,
                    "Resetovat časovač",
                    PanelPopoverAction::PomodoroReset,
                );
            }
            PanelKind::QuickDock => {
                draw_action_row(
                    p,
                    &mut hits,
                    &mut y,
                    LucideIcon::Zap,
                    "Přeskládat / přidat akce…",
                    PanelPopoverAction::OpenQuickActionsConfig,
                );
            }
            _ => {}
        }
    }

    // 4. Rename panel & Footer button -> Global Settings
    y += 4.0;
    p.draw_line(
        outer.x + pad,
        y,
        outer.right() - pad,
        y,
        Rgba::from_u8(255, 255, 255, 0.08),
        1.0,
    );
    y += 8.0;
    draw_action_row(
        p,
        &mut hits,
        &mut y,
        LucideIcon::StickyNote,
        "Přejmenovat okénko…",
        PanelPopoverAction::RenamePanel,
    );
    let footer_r = RectF::new(outer.x + pad, y, inner_w, 26.0);
    let footer_hov = hovered_pt.map(|(hx, hy)| footer_r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(
        footer_r,
        7.0,
        if footer_hov {
            Rgba::from_u8(255, 255, 255, 0.10)
        } else {
            Rgba::TRANSPARENT
        },
    );
    p.draw_lucide(
        LucideIcon::SlidersHorizontal,
        RectF::new(footer_r.x + 8.0, footer_r.y + 6.0, 13.0, 13.0),
        Rgba::from_u8(160, 174, 192, 0.9),
        1.9,
    );
    p.draw_text(
        "Hlavní nastavení aplikace…",
        RectF::new(footer_r.x + 28.0, footer_r.y, footer_r.w - 34.0, footer_r.h),
        11.0,
        FontWeight::Medium,
        Rgba::from_u8(180, 192, 210, 0.95),
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(PanelPopoverHit {
        rect: footer_r,
        action: PanelPopoverAction::OpenGlobalSettings,
    });

    hits
}
