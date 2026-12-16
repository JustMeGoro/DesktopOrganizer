use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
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
    if state.layout.clipboard_history.is_empty() {
        p.draw_text(
            "Zkopíruj libovolný text (Ctrl+C)\na objeví se tady",
            body,
            theme.font_label + 0.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            true,
        );
        return;
    }

    let footer_h = 22.0;
    let list_r = RectF::new(body.x, body.y, body.w, (body.h - footer_h - 4.0).max(20.0));
    let scroll = state.scroll_y.get(panel_id).copied().unwrap_or(0.0);

    // Show pinned first, then unpinned
    let mut ordered: Vec<_> = state.layout.clipboard_history.iter().collect();
    ordered.sort_by_key(|e| !e.pinned);

    p.push_clip(list_r);
    let mut y = list_r.y - scroll;
    for entry in ordered {
        let row = RectF::new(list_r.x, y, list_r.w, 34.0);
        if row.bottom() >= list_r.y && row.y <= list_r.bottom() {
            let hov = hovered_pt.map(|(hx, hy)| row.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(
                row,
                7.0,
                if hov {
                    theme.card_bg_hover
                } else if entry.pinned {
                    theme.accent.with_alpha(0.16)
                } else {
                    theme.card_bg
                },
            );
            let single_line = entry.text.replace(['\r', '\n'], " ");
            p.draw_text(
                &single_line,
                RectF::new(row.x + 8.0, row.y, (row.w - 56.0).max(30.0), 34.0),
                11.0,
                FontWeight::Normal,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            hits.push(row, HitAction::ClipboardCopy(entry.text.clone()));

            let pin_r = RectF::new(row.right() - 44.0, row.y + 6.0, 20.0, 22.0);
            p.draw_lucide_centered(
                LucideIcon::Pin,
                pin_r,
                12.0,
                if entry.pinned {
                    Rgba::from_u8(251, 191, 36, 1.0)
                } else {
                    theme.text_muted.with_alpha(0.55)
                },
                2.0,
            );
            hits.push(pin_r, HitAction::ClipboardTogglePin(entry.id.clone()));

            let del_r = RectF::new(row.right() - 22.0, row.y + 6.0, 18.0, 22.0);
            if hov {
                p.draw_lucide_centered(
                    LucideIcon::Trash2,
                    del_r,
                    12.0,
                    Rgba::from_u8(248, 113, 113, 0.9),
                    2.0,
                );
            }
            hits.push(del_r, HitAction::ClipboardDelete(entry.id.clone()));
        }
        y += 38.0;
    }
    p.pop_clip();

    let clr_r = RectF::new(body.x, body.bottom() - footer_h, body.w, footer_h);
    let clr_hov = hovered_pt.map(|(hx, hy)| clr_r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(clr_r, 6.0, if clr_hov { theme.card_bg_hover } else { theme.card_bg });
    p.draw_text(
        "Vyčistit nepřipnuté",
        clr_r,
        10.5,
        FontWeight::SemiBold,
        theme.text_secondary,
        TextAlign::Center,
        VAlign::Center,
        false,
    );
    hits.push(clr_r, HitAction::ClipboardClearUnpinned);
}
