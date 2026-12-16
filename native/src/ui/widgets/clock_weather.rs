use crate::app::state::RuntimeState;
use crate::core::models::PanelConfig;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};
use crate::ui::text_input::InputTarget;
use chrono::{Datelike, Local};

const CZ_DAYS: [&str; 7] = [
    "Pondělí",
    "Úterý",
    "Středa",
    "Čtvrtek",
    "Pátek",
    "Sobota",
    "Neděle",
];

const CZ_MONTHS: [&str; 12] = [
    "ledna",
    "února",
    "března",
    "dubna",
    "května",
    "června",
    "července",
    "srpna",
    "září",
    "října",
    "listopadu",
    "prosince",
];

fn weather_lucide_icon(code: i32, is_day: bool) -> (LucideIcon, Rgba) {
    match code {
        0 => {
            if is_day {
                (LucideIcon::Sun, Rgba::from_u8(251, 191, 36, 0.98))
            } else {
                (LucideIcon::Moon, Rgba::from_u8(147, 197, 253, 0.98))
            }
        }
        1 | 2 => {
            if is_day {
                (LucideIcon::CloudSun, Rgba::from_u8(253, 224, 71, 0.95))
            } else {
                (LucideIcon::CloudMoon, Rgba::from_u8(147, 197, 253, 0.95))
            }
        }
        3 | 45 | 48 => (LucideIcon::Cloud, Rgba::from_u8(203, 213, 225, 0.95)),
        51..=65 | 80..=82 => (LucideIcon::CloudRain, Rgba::from_u8(56, 189, 248, 0.98)),
        71..=77 => (LucideIcon::CloudSnow, Rgba::from_u8(224, 242, 254, 0.98)),
        95..=99 => (LucideIcon::CloudLightning, Rgba::from_u8(250, 204, 21, 0.98)),
        _ => (LucideIcon::CloudSun, Rgba::from_u8(203, 213, 225, 0.95)),
    }
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    panel: &PanelConfig,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let now = Local::now();
    let time_str = now.format("%H:%M").to_string();
    let day_name = CZ_DAYS[now.weekday().num_days_from_monday() as usize];
    let month_name = CZ_MONTHS[(now.month().saturating_sub(1) as usize).min(11)];
    let date_str = format!("{} {}. {}", day_name, now.day(), month_name);

    let city_name = panel.city.as_deref().unwrap_or("Praha");
    let weather = state.weather_by_city.get(&city_name.trim().to_lowercase());

    let wide = body.w >= 230.0 && body.h < 180.0;
    let (clock_rect, weather_rect) = if wide {
        let gap = 8.0;
        let cw = (body.w - gap) * 0.54;
        (
            RectF::new(body.x, body.y, cw, body.h),
            RectF::new(body.x + cw + gap, body.y, body.w - cw - gap, body.h),
        )
    } else if body.h >= 120.0 {
        let gap = 8.0;
        let ch = (body.h - gap) * 0.52;
        (
            RectF::new(body.x, body.y, body.w, ch),
            RectF::new(body.x, body.y + ch + gap, body.w, body.h - ch - gap),
        )
    } else {
        (body, RectF::default())
    };

    // Clock card
    p.fill_rounded_rect(clock_rect, 10.0, theme.card_bg);
    p.stroke_rounded_rect(clock_rect, 10.0, theme.card_border, 1.0);

    let time_size = (clock_rect.h * 0.44).clamp(20.0, 40.0);
    p.draw_text(
        &time_str,
        RectF::new(
            clock_rect.x + 10.0,
            clock_rect.y + 4.0,
            clock_rect.w - 20.0,
            clock_rect.h * 0.62,
        ),
        time_size,
        FontWeight::Bold,
        theme.text_primary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_text(
        &date_str,
        RectF::new(
            clock_rect.x + 10.0,
            clock_rect.y + clock_rect.h * 0.60,
            clock_rect.w - 20.0,
            clock_rect.h * 0.34,
        ),
        (theme.font_label + 0.5).clamp(10.0, 13.0),
        FontWeight::Medium,
        theme.text_secondary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );

    if weather_rect.w <= 20.0 || weather_rect.h <= 20.0 {
        return;
    }

    let is_editing_city = state
        .active_input
        .as_ref()
        .map(|i| i.target == InputTarget::WeatherCity(panel.id.clone()))
        .unwrap_or(false);
    let is_hov = hovered_pt
        .map(|(hx, hy)| weather_rect.contains(hx, hy))
        .unwrap_or(false);

    p.fill_rounded_rect(
        weather_rect,
        10.0,
        if is_hov || is_editing_city {
            theme.card_bg_hover
        } else {
            theme.card_bg
        },
    );
    p.stroke_rounded_rect(
        weather_rect,
        10.0,
        if is_editing_city {
            theme.accent
        } else {
            theme.card_border
        },
        1.0,
    );
    hits.push(weather_rect, HitAction::EditCity);

    if is_editing_city {
        let input_txt = state
            .active_input
            .as_ref()
            .map(|i| format!("{}|", i.text))
            .unwrap_or_default();
        p.draw_text(
            "Město (Enter uloží):",
            RectF::new(weather_rect.x + 8.0, weather_rect.y + 6.0, weather_rect.w - 16.0, 16.0),
            10.5,
            FontWeight::Medium,
            theme.text_muted,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        let box_r = RectF::new(
            weather_rect.x + 8.0,
            weather_rect.y + 26.0,
            weather_rect.w - 16.0,
            26.0,
        );
        p.fill_rounded_rect(box_r, 6.0, theme.input_bg);
        p.stroke_rounded_rect(box_r, 6.0, theme.accent, 1.0);
        p.draw_text(
            &input_txt,
            box_r.inset(4.0),
            12.0,
            FontWeight::Medium,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
    } else if let Some(w) = weather {
        let (icon, icon_col) = weather_lucide_icon(w.weather_code, w.is_day);
        let top_h = weather_rect.h * 0.48;
        let icon_sz = (top_h * 0.62).clamp(18.0, 28.0);
        p.draw_lucide(
            icon,
            RectF::new(
                weather_rect.x + 10.0,
                weather_rect.y + 4.0 + (top_h - icon_sz) * 0.5,
                icon_sz,
                icon_sz,
            ),
            icon_col,
            2.0,
        );
        let temp_str = format!("{:.0}°C", w.temperature_c.round());
        let temp_size = (weather_rect.h * 0.30).clamp(16.0, 26.0);
        p.draw_text(
            &temp_str,
            RectF::new(
                weather_rect.x + 16.0 + icon_sz,
                weather_rect.y + 4.0,
                (weather_rect.w - 24.0 - icon_sz).max(30.0),
                top_h,
            ),
            temp_size,
            FontWeight::Bold,
            theme.text_primary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        p.draw_text(
            &w.description,
            RectF::new(
                weather_rect.x + 10.0,
                weather_rect.y + weather_rect.h * 0.48,
                weather_rect.w - 20.0,
                weather_rect.h * 0.24,
            ),
            theme.font_label,
            FontWeight::Medium,
            theme.text_secondary,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
        let pin_y = weather_rect.y + weather_rect.h * 0.72;
        let pin_h = weather_rect.h * 0.24;
        p.draw_lucide(
            LucideIcon::MapPin,
            RectF::new(weather_rect.x + 10.0, pin_y + (pin_h - 11.0) * 0.5, 11.0, 11.0),
            theme.text_muted,
            2.0,
        );
        p.draw_text(
            &w.city,
            RectF::new(weather_rect.x + 24.0, pin_y, weather_rect.w - 32.0, pin_h),
            10.5,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Left,
            VAlign::Center,
            false,
        );
    } else {
        p.draw_text(
            &format!("Načítám počasí\n({})…", city_name),
            weather_rect.inset(8.0),
            11.5,
            FontWeight::Normal,
            Rgba::from_u8(200, 210, 225, 0.75),
            TextAlign::Center,
            VAlign::Center,
            true,
        );
    }
}
