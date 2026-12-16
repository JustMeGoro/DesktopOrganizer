use crate::app::state::RuntimeState;
use crate::core::models::PanelConfig;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    panel: &PanelConfig,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let entries = state
        .container_entries
        .get(&panel.id)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    if entries.is_empty() {
        p.stroke_rounded_rect(body.inset(4.0), 10.0, theme.card_border, 1.0);
        p.draw_text(
            "Přetáhni sem soubory nebo složky\n(nebo klikni na + v hlavičce)",
            body.inset(8.0),
            theme.font_label + 0.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            true,
        );
        return;
    }

    let scroll = state.scroll_y.get(&panel.id).copied().unwrap_or(0.0);
    let gap = theme.grid_gap;
    let min_cell = theme.grid_cell_min;
    let cols = ((body.w + gap) / (min_cell + gap)).floor().max(1.0) as usize;
    let cell_w = (body.w - (cols - 1) as f32 * gap) / cols as f32;
    let icon_sz = theme.icon_size;
    let cell_h = icon_sz + 32.0;

    p.push_clip(body);
    for (idx, item) in entries.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let x = body.x + c as f32 * (cell_w + gap);
        let y = body.y + r as f32 * (cell_h + gap) - scroll;
        if y + cell_h < body.y || y > body.bottom() {
            continue;
        }
        let rect = RectF::new(x, y, cell_w, cell_h);
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        if hov {
            p.fill_rounded_rect(rect, 8.0, theme.card_bg_hover);
            p.stroke_rounded_rect(rect, 8.0, theme.card_border, 1.0);
        }

        let icon_r = RectF::new(
            rect.x + (rect.w - icon_sz) * 0.5,
            rect.y + 4.0,
            icon_sz,
            icon_sz,
        );
        if !p.draw_icon_for_path(&item.path, icon_r) {
            p.draw_lucide_centered(
                if item.is_dir { LucideIcon::Folder } else { LucideIcon::File },
                icon_r,
                icon_sz * 0.72,
                theme.text_secondary,
                1.8,
            );
        }

        p.draw_text(
            &item.display_name,
            RectF::new(rect.x + 2.0, icon_r.bottom() + 2.0, rect.w - 4.0, 24.0),
            theme.font_label,
            FontWeight::Medium,
            theme.text_primary,
            TextAlign::Center,
            VAlign::Top,
            false,
        );

        hits.push(rect, HitAction::OpenFile(item.path.clone()));

        if hov {
            let rm_r = RectF::new(rect.right() - 18.0, rect.y + 2.0, 16.0, 16.0);
            let rm_hov = hovered_pt.map(|(hx, hy)| rm_r.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(
                rm_r,
                4.0,
                Rgba::from_u8(239, 68, 68, if rm_hov { 0.85 } else { 0.5 }),
            );
            p.draw_lucide_centered(LucideIcon::X, rm_r, 10.0, Rgba::WHITE, 2.2);
            hits.push(rm_r, HitAction::RemoveContainerItem(item.path.clone()));
        }
    }
    p.pop_clip();
}
