use crate::core::models::{MediaInfo, PanelConfig, PanelKind};
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{parse_hex_rgba, ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};

pub const HEADER_HEIGHT: f32 = 34.0;
pub const PANEL_INSET: f32 = 1.0;

pub struct PanelChromeLayout {
    pub outer: RectF,
    pub header: RectF,
    pub body: RectF,
}

pub fn compute_panel_chrome(width: f32, height: f32, collapsed: bool) -> PanelChromeLayout {
    let h = if collapsed { HEADER_HEIGHT + 2.0 } else { height };
    let outer = RectF::new(
        PANEL_INSET,
        PANEL_INSET,
        (width - 2.0 * PANEL_INSET).max(20.0),
        (h - 2.0 * PANEL_INSET).max(20.0),
    );
    let header = RectF::new(outer.x, outer.y, outer.w, HEADER_HEIGHT.min(outer.h));
    let body = RectF::new(
        outer.x + 10.0,
        header.bottom() + 6.0,
        (outer.w - 20.0).max(0.0),
        (outer.bottom() - header.bottom() - 14.0).max(0.0),
    );
    PanelChromeLayout {
        outer,
        header,
        body,
    }
}

/// Draws the signature Windows 11 glassmorphic panel frame + header bar and registers header buttons.
#[allow(clippy::too_many_arguments)]
pub fn draw_panel_chrome(
    p: &D2dPainter<'_>,
    panel: &PanelConfig,
    media: &MediaInfo,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    panel_hovered: bool,
    settings_open: bool,
    editing_title: Option<&str>,
    locked: bool,
    hits: &mut HitList,
) -> PanelChromeLayout {
    let layout = compute_panel_chrome(panel.width as f32, panel.height as f32, panel.collapsed);
    let r = theme.radius;

    // 1. Main glassmorphic gradient fill
    p.fill_rounded_gradient(
        layout.outer,
        r,
        theme.bg_top,
        theme.bg_bottom,
        theme.bg_angle_deg,
    );

    // 2. Header sheen + divider
    if !theme.minimal_header && theme.header_top.a > 0.005 {
        p.fill_rounded_gradient(
            RectF::new(layout.outer.x, layout.outer.y, layout.outer.w, HEADER_HEIGHT),
            r,
            theme.header_top,
            Rgba::TRANSPARENT,
            180.0,
        );
    }
    if !panel.collapsed && theme.header_divider.a > 0.005 {
        p.draw_line(
            layout.outer.x + 10.0,
            layout.header.bottom(),
            layout.outer.right() - 10.0,
            layout.header.bottom(),
            theme.header_divider,
            1.0,
        );
    }

    // 3. Crisp uniform outer border on all 4 sides
    let border_col = if panel_hovered {
        theme.border_hover
    } else {
        theme.border
    };
    p.stroke_rounded_rect(layout.outer.inset(0.5), (r - 0.5).max(0.0), border_col, 1.0);

    // 5. Header accent dot & title
    let mut title_x = layout.header.x + 12.0;
    if theme.show_accent_dot {
        let dot_color = panel
            .accent_color
            .as_deref()
            .map(|h| parse_hex_rgba(h, 0.95, (161, 161, 170)))
            .unwrap_or(theme.accent);
        p.fill_circle(title_x + 3.5, layout.header.y + HEADER_HEIGHT * 0.5, 3.5, dot_color);
        title_x += 14.0;
    }

    // 6. Right-side header controls (built right-to-left)
    let btn_sz = 22.0;
    let btn_y = layout.header.y + (HEADER_HEIGHT - btn_sz) * 0.5;
    let mut rx = layout.header.right() - 8.0;

    let draw_hdr_btn = |rx: &mut f32,
                        icon: LucideIcon,
                        action: HitAction,
                        danger: bool,
                        hits: &mut HitList| {
        *rx -= btn_sz;
        let rect = RectF::new(*rx, btn_y, btn_sz, btn_sz);
        let is_hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        if is_hov {
            let bg = if danger {
                Rgba::from_u8(239, 68, 68, 0.35)
            } else {
                theme.card_bg_hover
            };
            p.fill_rounded_rect(rect, 6.0, bg);
        }
        let col = if is_hov {
            theme.text_primary
        } else {
            theme.text_muted
        };
        p.draw_lucide_centered(icon, rect, 13.0, col, 2.0);
        hits.push(rect, action);
        *rx -= 4.0;
    };

    if panel_hovered || panel.collapsed || settings_open {
        draw_hdr_btn(&mut rx, LucideIcon::X, HitAction::DeletePanel, true, hits);
        draw_hdr_btn(
            &mut rx,
            if panel.collapsed {
                LucideIcon::ChevronDown
            } else {
                LucideIcon::ChevronUp
            },
            HitAction::ToggleCollapse,
            false,
            hits,
        );
        // Small per-panel settings button (gear icon)
        rx -= btn_sz;
        let gear_rect = RectF::new(rx, btn_y, btn_sz, btn_sz);
        let gear_hov = hovered_pt
            .map(|(hx, hy)| gear_rect.contains(hx, hy))
            .unwrap_or(false);
        if settings_open {
            p.fill_rounded_rect(gear_rect, 6.0, theme.accent.with_alpha(0.28));
        } else if gear_hov {
            p.fill_rounded_rect(gear_rect, 6.0, theme.card_bg_hover);
        }
        let gear_col = if settings_open {
            theme.accent
        } else if gear_hov {
            theme.text_primary
        } else {
            theme.text_muted
        };
        p.draw_lucide_centered(LucideIcon::Settings, gear_rect, 13.0, gear_col, 2.0);
        hits.push(gear_rect, HitAction::TogglePanelSettings);
        rx -= 4.0;
    }

    // Widget-specific header action buttons
    match panel.kind {
        PanelKind::FolderPortal => {
            draw_hdr_btn(
                &mut rx,
                if panel.view_mode == "grid" {
                    LucideIcon::List
                } else {
                    LucideIcon::LayoutGrid
                },
                HitAction::TogglePanelViewMode,
                false,
                hits,
            );
            draw_hdr_btn(
                &mut rx,
                LucideIcon::FolderOpen,
                HitAction::PickFolderForPortal,
                false,
                hits,
            );
        }
        PanelKind::IconContainer => {
            draw_hdr_btn(&mut rx, LucideIcon::Plus, HitAction::AddFilesToContainer, false, hits);
        }
        PanelKind::SystemMonitor => {
            draw_hdr_btn(&mut rx, LucideIcon::Battery, HitAction::ToggleMonitorBattery, false, hits);
        }
        PanelKind::SchoolSchedule => {
            draw_hdr_btn(
                &mut rx,
                if panel.view_mode == "grid" {
                    LucideIcon::List
                } else {
                    LucideIcon::Table2
                },
                HitAction::TogglePanelViewMode,
                false,
                hits,
            );
            draw_hdr_btn(
                &mut rx,
                LucideIcon::Image,
                HitAction::ToggleScheduleImageMode,
                false,
                hits,
            );
        }
        PanelKind::FavoritesDock => {
            draw_hdr_btn(&mut rx, LucideIcon::Plus, HitAction::FavoritesTogglePicker, false, hits);
        }
        PanelKind::ClockWeather => {
            if panel_hovered {
                draw_hdr_btn(&mut rx, LucideIcon::RefreshCw, HitAction::RefreshWeather, false, hits);
            }
        }
        _ => {}
    }

    // Optional v1.1 Media Control source badge pill right next to "Právě hraje"
    let mut title_max_x = rx - 4.0;
    if panel.kind == PanelKind::MediaControl && media.available {
        let label = if media.source_label.is_empty() {
            "Média"
        } else {
            &media.source_label
        };
        let lower = format!("{} {}", media.source_app, label).to_lowercase();
        let dot_col = if lower.contains("spotify") {
            Rgba::from_u8(34, 197, 94, 1.0)
        } else if lower.contains("youtube")
            || lower.contains("chrome")
            || lower.contains("edge")
            || lower.contains("firefox")
        {
            Rgba::from_u8(251, 113, 133, 1.0)
        } else {
            theme.accent
        };

        let approx_title_w = (panel.title.chars().count() as f32 * 7.2).clamp(58.0, 120.0);
        let pill_w = (36.0 + label.chars().count() as f32 * 6.2).clamp(64.0, 118.0);
        let pill_x = (title_x + approx_title_w + 8.0).min(rx - pill_w - 4.0);
        if pill_x > title_x + 48.0 {
            let pill_r = RectF::new(pill_x, layout.header.y + 6.0, pill_w, HEADER_HEIGHT - 12.0);
            let pill_hov = hovered_pt
                .map(|(hx, hy)| pill_r.contains(hx, hy))
                .unwrap_or(false);
            p.fill_rounded_rect(
                pill_r,
                pill_r.h * 0.5,
                if pill_hov {
                    Rgba::from_u8(255, 255, 255, 0.18)
                } else {
                    Rgba::from_u8(255, 255, 255, 0.08)
                },
            );
            p.stroke_rounded_rect(
                pill_r,
                pill_r.h * 0.5,
                if pill_hov {
                    Rgba::from_u8(255, 255, 255, 0.32)
                } else {
                    Rgba::from_u8(255, 255, 255, 0.16)
                },
                1.0,
            );
            // Soft outer glow halo + live dot
            if media.is_playing {
                p.fill_circle(pill_r.x + 11.0, pill_r.y + pill_r.h * 0.5, 5.0, dot_col.with_alpha(0.28));
            }
            p.fill_circle(pill_r.x + 11.0, pill_r.y + pill_r.h * 0.5, 3.0, dot_col);
            p.draw_text(
                label,
                RectF::new(pill_r.x + 18.0, pill_r.y, (pill_r.w - 34.0).max(20.0), pill_r.h),
                10.5,
                FontWeight::Medium,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_lucide(
                LucideIcon::ExternalLink,
                RectF::new(pill_r.right() - 16.0, pill_r.y + (pill_r.h - 10.0) * 0.5, 10.0, 10.0),
                theme.text_secondary,
                1.9,
            );
            hits.push(pill_r, HitAction::MediaOpenSource);
            title_max_x = pill_x - 6.0;
        }
    }

    let title_rect = RectF::new(
        title_x,
        layout.header.y,
        (title_max_x - title_x).max(20.0),
        HEADER_HEIGHT,
    );
    if let Some(buf) = editing_title {
        let inp_r = RectF::new(
            title_rect.x - 4.0,
            layout.header.y + 5.0,
            (title_rect.w + 4.0).max(60.0),
            HEADER_HEIGHT - 10.0,
        );
        p.fill_rounded_rect(inp_r, 6.0, Rgba::from_u8(10, 12, 18, 0.92));
        p.stroke_rounded_rect(inp_r, 6.0, theme.accent, 1.2);
        let disp = format!("{}|", buf);
        p.draw_text(
            &disp,
            RectF::new(inp_r.x + 6.0, inp_r.y, (inp_r.w - 12.0).max(20.0), inp_r.h),
            theme.font_base,
            FontWeight::SemiBold,
            Rgba::WHITE,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
    } else {
        p.draw_text(
            &panel.title,
            title_rect,
            theme.font_base,
            FontWeight::SemiBold,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
    }

    // Subtle bottom-right resize indicator when hovered and unlocked
    if panel_hovered && !locked && !panel.collapsed {
        let gx = layout.outer.right() - 10.0;
        let gy = layout.outer.bottom() - 10.0;
        let c = theme.text_muted.with_alpha(0.45);
        p.draw_line(gx + 2.0, gy + 7.0, gx + 7.0, gy + 2.0, c, 1.2);
        p.draw_line(gx + 5.0, gy + 7.0, gx + 7.0, gy + 5.0, c, 1.2);
    }

    layout
}
