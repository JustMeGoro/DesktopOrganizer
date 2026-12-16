use crate::app::state::RuntimeState;
use crate::core::files::format_file_size;
use crate::core::models::PanelConfig;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::ResolvedTheme;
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
    let folder = panel.folder_path.as_deref().unwrap_or("");
    let entries = state
        .folder_entries
        .get(folder)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    // Path bar
    let path_h = 20.0;
    let path_rect = RectF::new(body.x, body.y, body.w, path_h);
    p.draw_text(
        if folder.is_empty() {
            "Nevybrána složka"
        } else {
            folder
        },
        path_rect,
        10.0,
        FontWeight::Normal,
        theme.text_muted,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(path_rect, HitAction::OpenFile(folder.to_string()));

    let list_body = RectF::new(body.x, body.y + path_h + 4.0, body.w, (body.h - path_h - 4.0).max(0.0));
    if entries.is_empty() {
        p.draw_text(
            "Složka je prázdná",
            list_body,
            theme.font_base,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        return;
    }

    let scroll = state.scroll_y.get(&panel.id).copied().unwrap_or(0.0);
    p.push_clip(list_body);

    if panel.view_mode == "grid" {
        let gap = theme.grid_gap;
        let min_cell = theme.grid_cell_min;
        let cols = ((list_body.w + gap) / (min_cell + gap)).floor().max(1.0) as usize;
        let cell_w = (list_body.w - (cols - 1) as f32 * gap) / cols as f32;
        let icon_sz = theme.icon_size;
        let cell_h = icon_sz + 30.0;

        for (idx, item) in entries.iter().enumerate() {
            let c = idx % cols;
            let r = idx / cols;
            let x = list_body.x + c as f32 * (cell_w + gap);
            let y = list_body.y + r as f32 * (cell_h + gap) - scroll;
            if y + cell_h < list_body.y || y > list_body.bottom() {
                continue;
            }
            let rect = RectF::new(x, y, cell_w, cell_h);
            let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
            if hov {
                p.fill_rounded_rect(rect, 8.0, theme.card_bg_hover);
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
                RectF::new(rect.x + 2.0, icon_r.bottom() + 2.0, rect.w - 4.0, 22.0),
                theme.font_label,
                FontWeight::Medium,
                theme.text_primary,
                TextAlign::Center,
                VAlign::Top,
                false,
            );
            hits.push(rect, HitAction::OpenFile(item.path.clone()));
        }
    } else {
        let row_h = 32.0;
        let gap = 4.0;
        for (idx, item) in entries.iter().enumerate() {
            let y = list_body.y + idx as f32 * (row_h + gap) - scroll;
            if y + row_h < list_body.y || y > list_body.bottom() {
                continue;
            }
            let rect = RectF::new(list_body.x, y, list_body.w, row_h);
            let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(
                rect,
                7.0,
                if hov { theme.card_bg_hover } else { theme.card_bg },
            );

            let icon_r = RectF::new(rect.x + 6.0, rect.y + 5.0, 22.0, 22.0);
            if !p.draw_icon_for_path(&item.path, icon_r) {
                p.draw_lucide_centered(
                    if item.is_dir { LucideIcon::Folder } else { LucideIcon::File },
                    icon_r,
                    16.0,
                    theme.text_secondary,
                    1.9,
                );
            }

            let size_txt = format_file_size(item.size);
            p.draw_text(
                &item.display_name,
                RectF::new(rect.x + 34.0, rect.y, (rect.w - 110.0).max(40.0), row_h),
                theme.font_base - 0.5,
                FontWeight::Medium,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                if size_txt.is_empty() {
                    &item.file_type
                } else {
                    &size_txt
                },
                RectF::new(rect.right() - 74.0, rect.y, 46.0, row_h),
                10.0,
                FontWeight::Normal,
                theme.text_muted,
                TextAlign::Right,
                VAlign::Center,
                false,
            );

            let rev_r = RectF::new(rect.right() - 24.0, rect.y + 4.0, 20.0, 24.0);
            if hov {
                p.draw_lucide_centered(LucideIcon::ExternalLink, rev_r, 12.0, theme.text_secondary, 2.0);
            }
            hits.push(rect, HitAction::OpenFile(item.path.clone()));
            hits.push(rev_r, HitAction::RevealFile(item.path.clone()));
        }
    }

    p.pop_clip();
}
