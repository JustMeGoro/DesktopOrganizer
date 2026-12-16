use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};

struct SourcePalette {
    card_top: Rgba,
    card_bottom: Rgba,
    card_border: Rgba,
    art_top: Rgba,
    art_bottom: Rgba,
    art_border: Rgba,
}

fn source_palette(source_app: &str, source_label: &str) -> SourcePalette {
    let s = format!("{} {}", source_app, source_label).to_lowercase();
    if s.contains("spotify") {
        SourcePalette {
            card_top: Rgba::from_u8(34, 197, 94, 0.18),
            card_bottom: Rgba::from_u8(255, 255, 255, 0.03),
            card_border: Rgba::from_u8(34, 197, 94, 0.28),
            art_top: Rgba::from_u8(34, 197, 94, 0.58),
            art_bottom: Rgba::from_u8(16, 185, 129, 0.24),
            art_border: Rgba::from_u8(74, 222, 128, 0.48),
        }
    } else if s.contains("youtube")
        || s.contains("chrome")
        || s.contains("edge")
        || s.contains("firefox")
    {
        SourcePalette {
            card_top: Rgba::from_u8(244, 63, 94, 0.18),
            card_bottom: Rgba::from_u8(255, 255, 255, 0.03),
            card_border: Rgba::from_u8(244, 63, 94, 0.28),
            art_top: Rgba::from_u8(244, 63, 94, 0.56),
            art_bottom: Rgba::from_u8(225, 29, 72, 0.24),
            art_border: Rgba::from_u8(251, 113, 133, 0.48),
        }
    } else {
        SourcePalette {
            card_top: Rgba::from_u8(255, 255, 255, 0.09),
            card_bottom: Rgba::from_u8(255, 255, 255, 0.03),
            card_border: Rgba::from_u8(255, 255, 255, 0.14),
            art_top: Rgba::from_u8(255, 255, 255, 0.22),
            art_bottom: Rgba::from_u8(255, 255, 255, 0.07),
            art_border: Rgba::from_u8(255, 255, 255, 0.26),
        }
    }
}

fn draw_art_box(
    p: &D2dPainter<'_>,
    rect: RectF,
    pal: &SourcePalette,
    is_playing: bool,
    hovered: bool,
) {
    let rad = (rect.w * 0.24).clamp(9.0, 16.0);
    let top = if hovered {
        pal.art_top.with_alpha((pal.art_top.a + 0.12).min(1.0))
    } else {
        pal.art_top
    };
    p.fill_rounded_gradient(rect, rad, top, pal.art_bottom, 135.0);
    p.stroke_rounded_rect(rect.inset(0.5), (rad - 0.5).max(1.0), pal.art_border, 1.0);

    if is_playing {
        // Signature v1.1 3-bar white equalizer
        let bar_w = (rect.w * 0.075).clamp(2.8, 4.5);
        let gap = (rect.w * 0.07).clamp(2.8, 4.5);
        let total_w = 3.0 * bar_w + 2.0 * gap;
        let max_h = rect.h * 0.36;
        let base_y = rect.y + (rect.h + max_h) * 0.5;
        let bx = rect.x + (rect.w - total_w) * 0.5;
        let heights = [max_h * 0.56, max_h, max_h * 0.72];
        for (i, h) in heights.iter().enumerate() {
            let br = RectF::new(bx + i as f32 * (bar_w + gap), base_y - h, bar_w, *h);
            p.fill_rounded_rect(br, bar_w * 0.5, Rgba::WHITE);
        }
    } else {
        p.draw_lucide_centered(
            LucideIcon::Disc3,
            rect,
            (rect.w * 0.48).clamp(16.0, 32.0),
            Rgba::from_u8(255, 255, 255, 0.92),
            1.9,
        );
    }
}

fn draw_transport_button(
    p: &D2dPainter<'_>,
    rect: RectF,
    icon: LucideIcon,
    primary: bool,
    hovered: bool,
    theme: &ResolvedTheme,
    action: HitAction,
    hits: &mut HitList,
) {
    let rad = rect.h.min(rect.w) * 0.5;
    if primary {
        let bg = if hovered {
            Rgba::WHITE
        } else {
            Rgba::from_u8(255, 255, 255, 0.94)
        };
        p.fill_rounded_rect(rect, rad, bg);
        p.stroke_rounded_rect(
            rect.inset(0.5),
            (rad - 0.5).max(1.0),
            Rgba::from_u8(255, 255, 255, 0.98),
            1.0,
        );
        // Subtle 1px optical right nudge for Play triangle
        let icon_rect = if icon == LucideIcon::Play {
            RectF::new(rect.x + 1.2, rect.y, rect.w, rect.h)
        } else {
            rect
        };
        p.draw_lucide_centered(
            icon,
            icon_rect,
            (rect.h * 0.44).clamp(15.0, 22.0),
            Rgba::from_u8(17, 19, 24, 0.96),
            2.1,
        );
    } else {
        let bg = if hovered {
            Rgba::from_u8(255, 255, 255, 0.18)
        } else {
            Rgba::from_u8(255, 255, 255, 0.08)
        };
        p.fill_rounded_rect(rect, rad, bg);
        p.stroke_rounded_rect(
            rect.inset(0.5),
            (rad - 0.5).max(1.0),
            Rgba::from_u8(255, 255, 255, if hovered { 0.28 } else { 0.14 }),
            1.0,
        );
        p.draw_lucide_centered(
            icon,
            rect,
            (rect.h * 0.42).clamp(14.0, 19.0),
            theme.text_primary,
            1.9,
        );
    }
    hits.push(rect, action);
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let media = &state.media_info;

    // 1. Sleek v1.1 Idle Card when nothing is playing
    if !media.available {
        let card = body;
        p.fill_rounded_rect(card, 11.0, Rgba::from_u8(255, 255, 255, 0.035));
        p.stroke_rounded_rect(card.inset(0.5), 10.5, theme.card_border, 1.0);

        let icon_sz = 34.0f32.min(card.h - 12.0).max(24.0);
        let group_w = (icon_sz + 10.0 + 150.0).min(card.w - 16.0);
        let gx = card.x + (card.w - group_w) * 0.5;
        let gy = card.y + (card.h - icon_sz) * 0.5;

        let icon_box = RectF::new(gx, gy, icon_sz, icon_sz);
        p.fill_rounded_rect(icon_box, 10.0, theme.card_bg);
        p.stroke_rounded_rect(icon_box.inset(0.5), 9.5, theme.card_border, 1.0);
        p.draw_lucide_centered(LucideIcon::Music2, icon_box, 17.0, theme.text_secondary, 1.9);

        let tx = icon_box.right() + 10.0;
        let tw = (card.right() - tx - 8.0).max(40.0);
        p.draw_text(
            "Nic právě nehraje",
            RectF::new(tx, gy, tw, icon_sz * 0.54),
            12.0,
            FontWeight::SemiBold,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Bottom,
            false,
        );
        p.draw_text(
            "Spotify • YouTube • Média",
            RectF::new(tx, gy + icon_sz * 0.54, tw, icon_sz * 0.46),
            10.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Left,
            VAlign::Top,
            false,
        );
        return;
    }

    let pal = source_palette(&media.source_app, &media.source_label);

    // 2. Source-tinted inner glass card (exact v1.1 .media-player-card)
    let card = body;
    p.fill_rounded_gradient(card, 12.0, pal.card_top, pal.card_bottom, 145.0);
    p.stroke_rounded_rect(card.inset(0.5), 11.5, pal.card_border, 1.0);

    let title_str = if media.title.is_empty() {
        "Bez názvu"
    } else {
        &media.title
    };
    let artist_str = if !media.artist.is_empty() {
        &media.artist
    } else if !media.album.is_empty() {
        &media.album
    } else {
        &media.source_label
    };
    let show_album = !media.album.is_empty()
        && media.album != media.title
        && media.album != media.artist
        && card.h >= 150.0;

    // 3. Compact horizontal bar mode when short & wide (zero clipping!)
    if card.h <= 96.0 && card.w >= 230.0 {
        let pad_x = 10.0;
        let art_sz = (card.h * 0.62).clamp(30.0, 44.0);
        let art_r = RectF::new(card.x + pad_x, card.y + (card.h - art_sz) * 0.5, art_sz, art_sz);
        let art_hov = hovered_pt.map(|(hx, hy)| art_r.contains(hx, hy)).unwrap_or(false);
        draw_art_box(p, art_r, &pal, media.is_playing, art_hov);
        hits.push(art_r, HitAction::MediaOpenSource);

        let pri_sz = (card.h * 0.54).clamp(30.0, 38.0);
        let sec_sz = (card.h * 0.46).clamp(26.0, 34.0);
        let gap = 6.0;
        let ctrl_w = sec_sz * 2.0 + pri_sz + gap * 2.0;
        let cx0 = card.right() - pad_x - ctrl_w;

        let prev_r = RectF::new(cx0, card.y + (card.h - sec_sz) * 0.5, sec_sz, sec_sz);
        let play_r = RectF::new(prev_r.right() + gap, card.y + (card.h - pri_sz) * 0.5, pri_sz, pri_sz);
        let next_r = RectF::new(play_r.right() + gap, card.y + (card.h - sec_sz) * 0.5, sec_sz, sec_sz);

        draw_transport_button(
            p, prev_r, LucideIcon::SkipBack, false,
            hovered_pt.map(|(x, y)| prev_r.contains(x, y)).unwrap_or(false),
            theme, HitAction::MediaPrev, hits,
        );
        draw_transport_button(
            p, play_r, if media.is_playing { LucideIcon::Pause } else { LucideIcon::Play }, true,
            hovered_pt.map(|(x, y)| play_r.contains(x, y)).unwrap_or(false),
            theme, HitAction::MediaPlayPause, hits,
        );
        draw_transport_button(
            p, next_r, LucideIcon::SkipForward, false,
            hovered_pt.map(|(x, y)| next_r.contains(x, y)).unwrap_or(false),
            theme, HitAction::MediaNext, hits,
        );

        let tx = art_r.right() + 10.0;
        let tw = (cx0 - tx - 8.0).max(30.0);
        p.draw_text(
            title_str,
            RectF::new(tx, card.y + card.h * 0.16, tw, card.h * 0.38),
            13.0,
            FontWeight::Bold,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        p.draw_text(
            artist_str,
            RectF::new(tx, card.y + card.h * 0.52, tw, card.h * 0.34),
            11.0,
            FontWeight::Normal,
            theme.text_secondary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        return;
    }

    // 4. Full signature v1.1 card layout (like docs/screenshots/widget-media-player.jpg!)
    let pad_x = (card.w * 0.048).clamp(12.0, 20.0);
    let pad_y = (card.h * 0.08).clamp(10.0, 18.0);

    let pri_sz = (card.h * 0.25).clamp(34.0, 48.0);
    let sec_sz = (pri_sz * 0.84).clamp(30.0, 40.0);
    let btn_gap = (card.w * 0.036).clamp(10.0, 16.0);
    let controls_y = card.bottom() - pad_y - pri_sz;

    // Track section occupies vertical space above transport buttons
    let track_top = card.y + pad_y;
    let track_h = (controls_y - track_top - 8.0).max(40.0);
    let art_sz = (track_h * 0.62).min(card.w * 0.24).clamp(40.0, 68.0);
    let art_r = RectF::new(
        card.x + pad_x,
        track_top + (track_h - art_sz) * 0.5,
        art_sz,
        art_sz,
    );
    let art_hov = hovered_pt.map(|(hx, hy)| art_r.contains(hx, hy)).unwrap_or(false);
    draw_art_box(p, art_r, &pal, media.is_playing, art_hov);
    hits.push(art_r, HitAction::MediaOpenSource);

    // Track title, artist & optional album aligned vertically with art box
    let meta_x = art_r.right() + (card.w * 0.038).clamp(10.0, 16.0);
    let meta_w = (card.right() - pad_x - meta_x).max(40.0);
    let title_sz = (card.h * 0.095).clamp(13.5, 19.0);
    let artist_sz = (card.h * 0.072).clamp(11.5, 14.5);

    let title_h = title_sz * 1.35;
    let artist_h = artist_sz * 1.35;
    let album_h = if show_album { 15.0 } else { 0.0 };
    let meta_total_h = title_h + 2.0 + artist_h + if show_album { 2.0 + album_h } else { 0.0 };
    let meta_y = track_top + (track_h - meta_total_h) * 0.5;

    p.draw_text(
        title_str,
        RectF::new(meta_x, meta_y, meta_w, title_h),
        title_sz,
        FontWeight::Bold,
        theme.text_primary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_text(
        artist_str,
        RectF::new(meta_x, meta_y + title_h + 2.0, meta_w, artist_h),
        artist_sz,
        FontWeight::Normal,
        theme.text_secondary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    if show_album {
        p.draw_text(
            &media.album,
            RectF::new(meta_x, meta_y + title_h + artist_h + 4.0, meta_w, album_h),
            10.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
    }

    // Centered circular transport buttons (frosted prev/next + crisp white circular play/pause!)
    let cx = card.x + card.w * 0.5;
    let play_r = RectF::new(cx - pri_sz * 0.5, controls_y, pri_sz, pri_sz);
    let prev_r = RectF::new(
        play_r.x - btn_gap - sec_sz,
        controls_y + (pri_sz - sec_sz) * 0.5,
        sec_sz,
        sec_sz,
    );
    let next_r = RectF::new(
        play_r.right() + btn_gap,
        controls_y + (pri_sz - sec_sz) * 0.5,
        sec_sz,
        sec_sz,
    );

    draw_transport_button(
        p, prev_r, LucideIcon::SkipBack, false,
        hovered_pt.map(|(x, y)| prev_r.contains(x, y)).unwrap_or(false),
        theme, HitAction::MediaPrev, hits,
    );
    draw_transport_button(
        p, play_r, if media.is_playing { LucideIcon::Pause } else { LucideIcon::Play }, true,
        hovered_pt.map(|(x, y)| play_r.contains(x, y)).unwrap_or(false),
        theme, HitAction::MediaPlayPause, hits,
    );
    draw_transport_button(
        p, next_r, LucideIcon::SkipForward, false,
        hovered_pt.map(|(x, y)| next_r.contains(x, y)).unwrap_or(false),
        theme, HitAction::MediaNext, hits,
    );
}
