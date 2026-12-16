use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};

pub fn draw(p: &D2dPainter<'_>, body: RectF, state: &RuntimeState, theme: &ResolvedTheme) {
    let bat = &state.system_stats.battery;

    if !bat.present {
        p.draw_lucide_centered(
            LucideIcon::Plug,
            RectF::new(body.x, body.y, body.w, body.h * 0.48),
            22.0,
            theme.text_secondary,
            2.0,
        );
        p.draw_text(
            "Napájeno ze sítě (bez baterie)",
            RectF::new(body.x, body.y + body.h * 0.48, body.w, body.h * 0.46),
            theme.font_label + 0.5,
            FontWeight::Medium,
            theme.text_secondary,
            TextAlign::Center,
            VAlign::Top,
            true,
        );
        return;
    }

    let accent = if bat.charging {
        Rgba::from_u8(74, 222, 128, 0.95)
    } else if bat.percent <= 20 {
        Rgba::from_u8(248, 113, 113, 0.95)
    } else if bat.percent <= 40 {
        Rgba::from_u8(251, 191, 36, 0.95)
    } else {
        Rgba::from_u8(52, 211, 153, 0.95)
    };

    let top_h = (body.h * 0.48).clamp(24.0, 44.0);
    let icon = if bat.charging {
        LucideIcon::BatteryCharging
    } else {
        LucideIcon::Battery
    };
    let icon_sz = (top_h * 0.62).clamp(18.0, 26.0);
    p.draw_lucide(
        icon,
        RectF::new(body.x, body.y + (top_h - icon_sz) * 0.5, icon_sz, icon_sz),
        accent,
        2.0,
    );
    p.draw_text(
        &format!("{}%", bat.percent),
        RectF::new(body.x + icon_sz + 8.0, body.y, (body.w - icon_sz - 8.0).max(40.0), top_h),
        (top_h * 0.68).clamp(18.0, 30.0),
        FontWeight::Bold,
        theme.text_primary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    let bar_y = body.y + top_h + 4.0;
    let bar_rect = RectF::new(body.x, bar_y, body.w, 10.0);
    p.fill_rounded_rect(bar_rect, 5.0, theme.card_bg_hover);
    let fill_w = (bar_rect.w * (bat.percent as f32 / 100.0)).max(6.0);
    p.fill_rounded_rect(RectF::new(bar_rect.x, bar_rect.y, fill_w, bar_rect.h), 5.0, accent);

    let sub = if bat.charging {
        "Nabíjení ze sítě".to_string()
    } else if let Some(mins) = bat.remaining_minutes {
        let h = mins / 60;
        let m = mins % 60;
        if h > 0 {
            format!("Zbývá cca {} h {} min", h, m)
        } else {
            format!("Zbývá cca {} min", m)
        }
    } else {
        "Provoz na baterii".to_string()
    };

    p.draw_text(
        &sub,
        RectF::new(body.x, bar_y + 14.0, body.w, (body.bottom() - bar_y - 14.0).max(16.0)),
        theme.font_label,
        FontWeight::Normal,
        theme.text_secondary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
}
