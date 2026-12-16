use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::ResolvedTheme;
use crate::ui::hit::{HitAction, HitList};

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    panel_id: &str,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    if state.recent_items.is_empty() {
        p.draw_text(
            "Zatím žádné nedávné položky",
            body,
            theme.font_base,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            true,
        );
        return;
    }

    let scroll = state.scroll_y.get(panel_id).copied().unwrap_or(0.0);
    let row_h = 34.0;
    let gap = 4.0;

    p.push_clip(body);
    for (idx, item) in state.recent_items.iter().enumerate() {
        let y = body.y + idx as f32 * (row_h + gap) - scroll;
        if y + row_h < body.y || y > body.bottom() {
            continue;
        }
        let rect = RectF::new(body.x, y, body.w, row_h);
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        p.fill_rounded_rect(
            rect,
            7.0,
            if hov { theme.card_bg_hover } else { theme.card_bg },
        );

        let icon_rect = RectF::new(rect.x + 6.0, rect.y + 6.0, 22.0, 22.0);
        if !p.draw_icon_for_path(&item.path, icon_rect) {
            p.draw_lucide_centered(
                if item.is_dir { LucideIcon::Folder } else { LucideIcon::File },
                icon_rect,
                16.0,
                theme.text_secondary,
                1.9,
            );
        }

        p.draw_text(
            &item.display_name,
            RectF::new(rect.x + 34.0, rect.y + 2.0, (rect.w - 92.0).max(40.0), 18.0),
            theme.font_base - 0.5,
            FontWeight::Medium,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        p.draw_text(
            &item.file_type,
            RectF::new(rect.x + 34.0, rect.y + 18.0, (rect.w - 92.0).max(40.0), 14.0),
            9.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Left,
            VAlign::Center,
            false,
        );

        let reveal_r = RectF::new(rect.right() - 28.0, rect.y + 5.0, 24.0, 24.0);
        if hov {
            p.draw_lucide_centered(LucideIcon::ExternalLink, reveal_r, 12.0, theme.text_secondary, 2.0);
        }

        hits.push(rect, HitAction::OpenFile(item.path.clone()));
        hits.push(reveal_r, HitAction::RevealFile(item.path.clone()));
    }
    p.pop_clip();
}
