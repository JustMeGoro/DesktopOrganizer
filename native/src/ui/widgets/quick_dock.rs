use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::ResolvedTheme;
use crate::ui::hit::{HitAction, HitList};

struct QuickTile {
    icon: LucideIcon,
    label: &'static str,
    action: fn() -> HitAction,
}

const TILES: [QuickTile; 8] = [
    QuickTile { icon: LucideIcon::FolderOpen, label: "Průzkumník", action: || HitAction::QuickAction("explorer".into()) },
    QuickTile { icon: LucideIcon::Terminal, label: "Terminál", action: || HitAction::QuickAction("terminal".into()) },
    QuickTile { icon: LucideIcon::Monitor, label: "Plocha", action: || HitAction::DesktopPeek },
    QuickTile { icon: LucideIcon::Trash, label: "Koš", action: || HitAction::QuickAction("recycle_bin".into()) },
    QuickTile { icon: LucideIcon::Trash2, label: "Vysypat", action: || HitAction::QuickAction("empty_recycle".into()) },
    QuickTile { icon: LucideIcon::SlidersHorizontal, label: "Win Nast.", action: || HitAction::QuickAction("settings_win".into()) },
    QuickTile { icon: LucideIcon::Lock, label: "Zamknout", action: || HitAction::QuickAction("lock_pc".into()) },
    QuickTile { icon: LucideIcon::Settings, label: "Nastavení", action: || HitAction::OpenSettings },
];

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let aspect = if body.h > 1.0 { body.w / body.h } else { 2.0 };
    let (cols, rows) = if aspect >= 4.2 {
        (8usize, 1usize)
    } else if aspect >= 1.3 {
        (4, 2)
    } else if aspect >= 0.45 {
        (2, 4)
    } else {
        (1, 8)
    };

    let gap = 6.0;
    let tile_w = ((body.w - (cols - 1) as f32 * gap) / cols as f32).max(24.0);
    let tile_h = ((body.h - (rows - 1) as f32 * gap) / rows as f32).max(24.0);
    let show_label = tile_h >= 42.0 && tile_w >= 46.0;

    for (idx, tile) in TILES.iter().enumerate() {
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

        let icon_sz = (tile_h * 0.34).clamp(15.0, 20.0);
        if show_label {
            let icon_area = RectF::new(rect.x, rect.y + 5.0, rect.w, rect.h * 0.48);
            p.draw_lucide_centered(tile.icon, icon_area, icon_sz, theme.text_primary, 1.9);
            p.draw_text(
                tile.label,
                RectF::new(rect.x + 2.0, rect.y + rect.h * 0.54, rect.w - 4.0, rect.h * 0.40),
                10.0,
                FontWeight::Medium,
                theme.text_secondary,
                TextAlign::Center,
                VAlign::Center,
                false,
            );
        } else {
            p.draw_lucide_centered(tile.icon, rect, icon_sz, theme.text_primary, 1.9);
        }

        hits.push(rect, (tile.action)());
    }
}
