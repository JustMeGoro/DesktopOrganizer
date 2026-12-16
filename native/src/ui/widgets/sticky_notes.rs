use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};
use crate::ui::text_input::InputTarget;

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    panel_id: &str,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    // Segmented tabs: Připomínky | Poznámka
    let tab_h = 24.0;
    let tab_w = (body.w - 6.0) * 0.5;
    let t0 = RectF::new(body.x, body.y, tab_w, tab_h);
    let t1 = RectF::new(body.x + tab_w + 6.0, body.y, tab_w, tab_h);

    for (idx, (rect, label)) in [(t0, "Připomínky"), (t1, "Poznámka")].into_iter().enumerate() {
        let active = state.sticky_tab == idx as u8;
        p.fill_rounded_rect(
            rect,
            6.0,
            if active { theme.accent.with_alpha(0.32) } else { theme.card_bg },
        );
        p.draw_text(
            label,
            rect,
            11.0,
            FontWeight::SemiBold,
            if active { theme.text_primary } else { theme.text_secondary },
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(rect, HitAction::StickySwitchTab(idx as u8));
    }

    let content = RectF::new(body.x, body.y + tab_h + 6.0, body.w, (body.h - tab_h - 6.0).max(20.0));

    if state.sticky_tab == 1 {
        // Free-form multiline quick note editor
        let is_editing = state
            .active_input
            .as_ref()
            .map(|i| i.target == InputTarget::StickyFreeNote(panel_id.to_string()))
            .unwrap_or(false);
        p.fill_rounded_rect(content, 8.0, theme.input_bg);
        p.stroke_rounded_rect(
            content,
            8.0,
            if is_editing { Rgba::from_u8(56, 189, 248, 0.9) } else { theme.card_border },
            1.0,
        );
        let text = if is_editing {
            format!(
                "{}|",
                state.active_input.as_ref().map(|i| i.text.as_str()).unwrap_or("")
            )
        } else if state.layout.note_text.is_empty() {
            "Klikni sem pro rychlou poznámku…".to_string()
        } else {
            state.layout.note_text.clone()
        };
        let col = if !is_editing && state.layout.note_text.is_empty() {
            theme.text_muted
        } else {
            theme.text_primary
        };
        p.draw_text(
            &text,
            content.inset(8.0),
            theme.font_base - 0.5,
            FontWeight::Normal,
            col,
            TextAlign::Left,
            VAlign::Top,
            true,
        );
        hits.push(content, HitAction::StickyFocusNoteEditor);
        return;
    }

    // Tab 0: Checklist reminders
    let input_h = 26.0;
    let list_r = RectF::new(content.x, content.y, content.w, (content.h - input_h - 6.0).max(10.0));
    let scroll = state.scroll_y.get(panel_id).copied().unwrap_or(0.0);

    p.push_clip(list_r);
    let mut y = list_r.y - scroll;
    for rem in &state.layout.reminders {
        let row = RectF::new(list_r.x, y, list_r.w, 30.0);
        if row.bottom() >= list_r.y && row.y <= list_r.bottom() {
            let hov = hovered_pt.map(|(hx, hy)| row.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(row, 6.0, if hov { theme.card_bg_hover } else { theme.card_bg });

            let chk = RectF::new(row.x + 7.0, row.y + 7.0, 16.0, 16.0);
            let acc = Rgba::from_u8(167, 139, 250, 0.95);
            p.stroke_rounded_rect(chk, 4.0, acc, 1.3);
            if rem.completed {
                p.fill_rounded_rect(chk.inset(1.0), 3.0, acc);
                p.draw_lucide_centered(LucideIcon::Check, chk, 11.0, Rgba::WHITE, 2.4);
            }

            p.draw_text(
                &rem.text,
                RectF::new(row.x + 28.0, row.y, (row.w - 52.0).max(30.0), 30.0),
                11.5,
                FontWeight::Medium,
                if rem.completed { theme.text_muted } else { theme.text_primary },
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            hits.push(row, HitAction::StickyToggleReminder(rem.id.clone()));

            if hov {
                let del_r = RectF::new(row.right() - 22.0, row.y + 5.0, 18.0, 20.0);
                p.draw_lucide_centered(LucideIcon::Trash2, del_r, 12.0, Rgba::from_u8(248, 113, 113, 0.9), 2.0);
                hits.push(del_r, HitAction::StickyDeleteReminder(rem.id.clone()));
            }
        }
        y += 34.0;
    }
    p.pop_clip();

    let input_r = RectF::new(content.x, content.bottom() - input_h, content.w, input_h);
    let is_editing = state
        .active_input
        .as_ref()
        .map(|i| i.target == InputTarget::StickyNewReminder(panel_id.to_string()))
        .unwrap_or(false);
    p.fill_rounded_rect(input_r, 7.0, theme.input_bg);
    p.stroke_rounded_rect(
        input_r,
        7.0,
        if is_editing { Rgba::from_u8(167, 139, 250, 0.9) } else { theme.card_border },
        1.0,
    );
    let label = if is_editing {
        format!("{}|", state.active_input.as_ref().map(|i| i.text.as_str()).unwrap_or(""))
    } else {
        "+ Nová připomínka (Enter)…".to_string()
    };
    p.draw_text(
        &label,
        RectF::new(input_r.x + 8.0, input_r.y, input_r.w - 16.0, input_r.h),
        11.0,
        FontWeight::Normal,
        if is_editing { theme.text_primary } else { theme.text_muted },
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(input_r, HitAction::StickyFocusNewReminder);
}
