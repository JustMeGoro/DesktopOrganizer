use crate::app::state::RuntimeState;
use crate::core::models::QuickActionItem;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::ResolvedTheme;
use crate::ui::hit::{HitAction, HitList};

pub fn quick_action_icon(name: &str) -> LucideIcon {
    match name {
        "folder" => LucideIcon::FolderOpen,
        "terminal" => LucideIcon::Terminal,
        "monitor" => LucideIcon::Monitor,
        "trash" => LucideIcon::Trash,
        "trash2" => LucideIcon::Trash2,
        "sliders" => LucideIcon::SlidersHorizontal,
        "lock" => LucideIcon::Lock,
        "settings" => LucideIcon::Settings,
        "zap" => LucideIcon::Zap,
        "external" => LucideIcon::ExternalLink,
        "sparkles" => LucideIcon::Sparkles,
        "music" => LucideIcon::Music2,
        "calendar" => LucideIcon::Calendar,
        "clock" => LucideIcon::Clock,
        "wifi" => LucideIcon::Wifi,
        "sun" => LucideIcon::Sun,
        _ => LucideIcon::Zap,
    }
}

fn action_to_hit(item: &QuickActionItem) -> HitAction {
    match item.action.as_str() {
        "desktop_peek" => HitAction::DesktopPeek,
        "app_settings" => HitAction::OpenSettings,
        _ => HitAction::QuickAction(item.action.clone()),
    }
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let visible: Vec<&QuickActionItem> = state
        .layout
        .quick_actions
        .iter()
        .filter(|q| q.enabled)
        .collect();
    if visible.is_empty() {
        p.draw_text(
            "Žádné aktivní akce — přidej je v Nastavení",
            body,
            11.0,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            true,
        );
        return;
    }

    let n = visible.len();
    let aspect = if body.h > 1.0 { body.w / body.h } else { 2.0 };
    let (cols, rows) = if n == 8 {
        if aspect >= 4.2 {
            (8usize, 1usize)
        } else if aspect >= 1.3 {
            (4, 2)
        } else if aspect >= 0.45 {
            (2, 4)
        } else {
            (1, 8)
        }
    } else {
        // Choose (cols, rows) that best matches the panel's aspect ratio for any tile count
        let mut best = (n.min(4).max(1), n.div_ceil(n.min(4).max(1)));
        let mut best_score = f32::MAX;
        for c in 1..=n {
            let r = n.div_ceil(c);
            let tile_aspect = (body.w / c as f32) / (body.h / r as f32).max(1.0);
            let waste = (c * r - n) as f32 * 0.18;
            let score = (tile_aspect.ln()).abs() + waste;
            if score < best_score {
                best_score = score;
                best = (c, r);
            }
        }
        best
    };

    let gap = 6.0;
    let tile_w = ((body.w - (cols - 1) as f32 * gap) / cols as f32).max(24.0);
    let tile_h = ((body.h - (rows - 1) as f32 * gap) / rows as f32).max(24.0);
    let show_label = tile_h >= 42.0 && tile_w >= 46.0;

    for (idx, tile) in visible.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        if r >= rows {
            break;
        }
        let rect = RectF::new(
            body.x + c as f32 * (tile_w + gap),
            body.y + r as f32 * (tile_h + gap),
            tile_w,
            tile_h,
        );
        let is_hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        p.fill_rounded_rect(
            rect,
            8.0,
            if is_hov { theme.card_bg_hover } else { theme.card_bg },
        );
        p.stroke_rounded_rect(
            rect,
            8.0,
            if is_hov { theme.accent.with_alpha(0.6) } else { theme.card_border },
            1.0,
        );

        let icon = quick_action_icon(&tile.icon);
        let icon_sz = (tile_h * 0.34).clamp(15.0, 20.0);
        if show_label {
            let icon_area = RectF::new(rect.x, rect.y + 5.0, rect.w, rect.h * 0.48);
            p.draw_lucide_centered(icon, icon_area, icon_sz, theme.text_primary, 1.9);
            p.draw_text(
                &tile.label,
                RectF::new(rect.x + 2.0, rect.y + rect.h * 0.54, rect.w - 4.0, rect.h * 0.40),
                10.0,
                FontWeight::Medium,
                theme.text_secondary,
                TextAlign::Center,
                VAlign::Center,
                false,
            );
        } else {
            p.draw_lucide_centered(icon, rect, icon_sz, theme.text_primary, 1.9);
        }

        hits.push(rect, action_to_hit(tile));
    }
}
