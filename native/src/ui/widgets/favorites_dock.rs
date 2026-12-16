use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};
use std::path::Path;

fn short_app_name(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string())
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    panel_id: &str,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let scroll = state.scroll_y.get(panel_id).copied().unwrap_or(0.0);

    // Mode 1: App Picker overlay (from Start Menu or browse)
    if state.favorites_picker_open {
        let top_h = 26.0;
        let back_r = RectF::new(body.x, body.y, 68.0, top_h);
        p.fill_rounded_rect(back_r, 6.0, theme.card_bg_hover);
        p.draw_lucide(LucideIcon::ArrowLeft, RectF::new(back_r.x + 8.0, back_r.y + 7.0, 12.0, 12.0), theme.text_primary, 2.0);
        p.draw_text(
            "Zpět",
            RectF::new(back_r.x + 22.0, back_r.y, back_r.w - 26.0, back_r.h),
            11.0,
            FontWeight::SemiBold,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        hits.push(back_r, HitAction::FavoritesTogglePicker);

        let browse_r = RectF::new(body.right() - 108.0, body.y, 108.0, top_h);
        p.fill_rounded_rect(browse_r, 6.0, theme.accent.with_alpha(0.32));
        p.draw_text(
            "Vybrat .exe…",
            browse_r,
            11.0,
            FontWeight::SemiBold,
            theme.text_primary,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(browse_r, HitAction::FavoritesBrowseApp);

        let list_r = RectF::new(body.x, body.y + top_h + 6.0, body.w, (body.h - top_h - 6.0).max(0.0));
        let row_h = 28.0;
        let gap = 4.0;
        p.push_clip(list_r);
        for (idx, app) in state.installed_apps.iter().enumerate() {
            let y = list_r.y + idx as f32 * (row_h + gap) - scroll;
            if y + row_h < list_r.y || y > list_r.bottom() {
                continue;
            }
            let r = RectF::new(list_r.x, y, list_r.w, row_h);
            let hov = hovered_pt.map(|(hx, hy)| r.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(r, 6.0, if hov { theme.card_bg_hover } else { theme.card_bg });
            let ir = RectF::new(r.x + 6.0, r.y + 4.0, 20.0, 20.0);
            let _ = p.draw_icon_for_path(&app.path, ir);
            p.draw_text(
                &app.display_name,
                RectF::new(r.x + 32.0, r.y, r.w - 64.0, row_h),
                11.5,
                FontWeight::Medium,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_lucide_centered(LucideIcon::Plus, RectF::new(r.right() - 26.0, r.y, 22.0, row_h), 13.0, theme.accent, 2.1);
            let action = if let Some(ref fid) = state.favorites_open_folder {
                HitAction::FavoritesAddAppToFolder(fid.clone(), app.path.clone())
            } else {
                HitAction::FavoritesPinApp(app.path.clone())
            };
            hits.push(r, action);
        }
        p.pop_clip();
        return;
    }

    // Mode 2: Expanded iOS-style App Folder
    if let Some(ref open_fid) = state.favorites_open_folder {
        if let Some(folder) = state.layout.favorites_dock.folders.iter().find(|f| &f.id == open_fid) {
            let top_h = 26.0;
            let back_r = RectF::new(body.x, body.y, 64.0, top_h);
            p.fill_rounded_rect(back_r, 6.0, theme.card_bg_hover);
            p.draw_text(
                "← Zpět",
                back_r,
                11.0,
                FontWeight::SemiBold,
                theme.text_primary,
                TextAlign::Center,
                VAlign::Center,
                false,
            );
            hits.push(back_r, HitAction::FavoritesOpenFolder(None));

            p.draw_text(
                &folder.name,
                RectF::new(back_r.right() + 8.0, body.y, (body.w - 108.0).max(40.0), top_h),
                theme.font_base,
                FontWeight::Bold,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );

            let del_r = RectF::new(body.right() - 28.0, body.y, 28.0, top_h);
            let del_hov = hovered_pt.map(|(hx, hy)| del_r.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(
                del_r,
                6.0,
                if del_hov {
                    Rgba::from_u8(239, 68, 68, 0.82)
                } else {
                    Rgba::from_u8(239, 68, 68, 0.25)
                },
            );
            p.draw_lucide_centered(LucideIcon::Trash2, del_r, 13.0, Rgba::WHITE, 2.0);
            hits.push(del_r, HitAction::FavoritesDeleteFolder(folder.id.clone()));

            let grid_r = RectF::new(body.x, body.y + top_h + 6.0, body.w, (body.h - top_h - 6.0).max(0.0));
            draw_app_grid(p, grid_r, &folder.paths, Some(open_fid), scroll, theme, hovered_pt, hits);
            return;
        }
    }

    // Mode 3: Main Dock (2x2 expandable folders + pinned apps)
    let gap = 8.0;
    let icon_sz = theme.icon_size.min(40.0);
    let tile_w = (icon_sz + 32.0).max(66.0);
    let tile_h = icon_sz + 26.0;
    let cols = ((body.w + gap) / (tile_w + gap)).floor().max(1.0) as usize;
    let actual_w = (body.w - (cols - 1) as f32 * gap) / cols as f32;

    let dock = &state.layout.favorites_dock;
    let total_folders = dock.folders.len();

    p.push_clip(body);

    // Draw 2x2 iOS-style folder tiles first
    for (idx, folder) in dock.folders.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let rect = RectF::new(
            body.x + c as f32 * (actual_w + gap),
            body.y + r as f32 * (tile_h + gap) - scroll,
            actual_w,
            tile_h,
        );
        if rect.bottom() < body.y || rect.y > body.bottom() {
            continue;
        }
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        p.fill_rounded_rect(rect, 10.0, if hov { theme.card_bg_hover } else { theme.card_bg });
        p.stroke_rounded_rect(rect, 10.0, theme.card_border, 1.0);

        // Mini 2x2 icon box
        let box_sz = icon_sz;
        let box_r = RectF::new(rect.x + (rect.w - box_sz) * 0.5, rect.y + 4.0, box_sz, box_sz);
        p.fill_rounded_rect(box_r, 8.0, theme.input_bg);
        let mini = (box_sz - 8.0) * 0.5;
        for (mi, pth) in folder.paths.iter().take(4).enumerate() {
            let mc = (mi % 2) as f32;
            let mr = (mi / 2) as f32;
            let ir = RectF::new(
                box_r.x + 3.0 + mc * (mini + 2.0),
                box_r.y + 3.0 + mr * (mini + 2.0),
                mini,
                mini,
            );
            let _ = p.draw_icon_for_path(pth, ir);
        }

        p.draw_text(
            &folder.name,
            RectF::new(rect.x + 2.0, box_r.bottom() + 2.0, rect.w - 4.0, 18.0),
            theme.font_label,
            FontWeight::SemiBold,
            theme.text_primary,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(rect, HitAction::FavoritesOpenFolder(Some(folder.id.clone())));

        if hov {
            let rm_r = RectF::new(rect.right() - 16.0, rect.y + 2.0, 14.0, 14.0);
            p.fill_rounded_rect(rm_r, 4.0, Rgba::from_u8(239, 68, 68, 0.78));
            p.draw_lucide_centered(LucideIcon::X, rm_r, 9.5, Rgba::WHITE, 2.2);
            hits.push(rm_r, HitAction::FavoritesDeleteFolder(folder.id.clone()));
        }
    }

    // Draw pinned apps
    for (pidx, app_path) in dock.pinned_apps.iter().enumerate() {
        let idx = total_folders + pidx;
        let c = idx % cols;
        let r = idx / cols;
        let rect = RectF::new(
            body.x + c as f32 * (actual_w + gap),
            body.y + r as f32 * (tile_h + gap) - scroll,
            actual_w,
            tile_h,
        );
        if rect.bottom() < body.y || rect.y > body.bottom() {
            continue;
        }
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        if hov {
            p.fill_rounded_rect(rect, 10.0, theme.card_bg_hover);
        }
        let ir = RectF::new(rect.x + (rect.w - icon_sz) * 0.5, rect.y + 4.0, icon_sz, icon_sz);
        if !p.draw_icon_for_path(app_path, ir) {
            p.draw_lucide_centered(LucideIcon::Zap, ir, 18.0, theme.accent, 2.0);
        }
        p.draw_text(
            &short_app_name(app_path),
            RectF::new(rect.x + 2.0, ir.bottom() + 2.0, rect.w - 4.0, 18.0),
            theme.font_label,
            FontWeight::Medium,
            theme.text_primary,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(rect, HitAction::OpenFile(app_path.clone()));

        if hov {
            let rm_r = RectF::new(rect.right() - 16.0, rect.y + 2.0, 14.0, 14.0);
            p.fill_rounded_rect(rm_r, 4.0, Rgba::from_u8(239, 68, 68, 0.7));
            p.draw_lucide_centered(LucideIcon::X, rm_r, 9.5, Rgba::WHITE, 2.2);
            hits.push(rm_r, HitAction::FavoritesUnpinApp(app_path.clone()));
        }
    }

    p.pop_clip();
}

fn draw_app_grid(
    p: &D2dPainter<'_>,
    area: RectF,
    paths: &[String],
    folder_id: Option<&str>,
    scroll: f32,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let gap = 8.0;
    let icon_sz = theme.icon_size.min(38.0);
    let cols = ((area.w + gap) / (icon_sz + 32.0 + gap)).floor().max(1.0) as usize;
    let cw = (area.w - (cols - 1) as f32 * gap) / cols as f32;
    let ch = icon_sz + 26.0;

    p.push_clip(area);
    for (idx, path) in paths.iter().enumerate() {
        let c = idx % cols;
        let r = idx / cols;
        let rect = RectF::new(
            area.x + c as f32 * (cw + gap),
            area.y + r as f32 * (ch + gap) - scroll,
            cw,
            ch,
        );
        if rect.bottom() < area.y || rect.y > area.bottom() {
            continue;
        }
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);
        if hov {
            p.fill_rounded_rect(rect, 8.0, theme.card_bg_hover);
        }
        let ir = RectF::new(rect.x + (rect.w - icon_sz) * 0.5, rect.y + 4.0, icon_sz, icon_sz);
        let _ = p.draw_icon_for_path(path, ir);
        p.draw_text(
            &short_app_name(path),
            RectF::new(rect.x + 2.0, ir.bottom() + 2.0, rect.w - 4.0, 18.0),
            theme.font_label,
            FontWeight::Medium,
            theme.text_primary,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(rect, HitAction::OpenFile(path.clone()));
        if hov {
            if let Some(fid) = folder_id {
                let rm_r = RectF::new(rect.right() - 16.0, rect.y + 2.0, 14.0, 14.0);
                p.fill_rounded_rect(rm_r, 4.0, Rgba::from_u8(239, 68, 68, 0.7));
                p.draw_text("×", rm_r, 9.5, FontWeight::Bold, Rgba::WHITE, TextAlign::Center, VAlign::Center, false);
                hits.push(rm_r, HitAction::FavoritesRemoveFromFolder(fid.to_string(), path.clone()));
            }
        }
    }
    p.pop_clip();
}
