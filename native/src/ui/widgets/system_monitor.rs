use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};

fn bar_color(pct: f32) -> Rgba {
    if pct >= 85.0 {
        Rgba::from_u8(248, 113, 113, 0.95)
    } else if pct >= 65.0 {
        Rgba::from_u8(251, 191, 36, 0.95)
    } else {
        Rgba::from_u8(56, 189, 248, 0.95)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_metric_row(
    p: &D2dPainter<'_>,
    rect: RectF,
    icon: LucideIcon,
    label: &str,
    value: &str,
    percent: f32,
    fill_color: Rgba,
    theme: &ResolvedTheme,
) {
    p.draw_lucide(
        icon,
        RectF::new(rect.x, rect.y + 3.0, 13.0, 13.0),
        fill_color,
        2.0,
    );
    p.draw_text(
        label,
        RectF::new(rect.x + 18.0, rect.y, rect.w * 0.50, 18.0),
        theme.font_label + 0.5,
        FontWeight::SemiBold,
        theme.text_secondary,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    p.draw_text(
        value,
        RectF::new(rect.x + rect.w * 0.45, rect.y, rect.w * 0.55, 18.0),
        theme.font_label + 0.5,
        FontWeight::Medium,
        theme.text_primary,
        TextAlign::Right,
        VAlign::Center,
        false,
    );

    let bar_bg = RectF::new(rect.x, rect.y + 21.0, rect.w, 6.0);
    p.fill_rounded_rect(bar_bg, 3.0, theme.card_bg_hover);
    let fill_w = (bar_bg.w * (percent.clamp(0.0, 100.0) / 100.0))
        .max(if percent > 0.5 { 4.0 } else { 0.0 });
    if fill_w > 0.0 {
        p.fill_rounded_rect(RectF::new(bar_bg.x, bar_bg.y, fill_w, bar_bg.h), 3.0, fill_color);
    }
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    state: &RuntimeState,
    theme: &ResolvedTheme,
) {
    let stats = &state.system_stats;
    let mut y = body.y;
    let row_h = 34.0;

    if y + row_h <= body.bottom() + 4.0 {
        draw_metric_row(
            p,
            RectF::new(body.x, y, body.w, row_h),
            LucideIcon::Cpu,
            "CPU",
            &format!("{:.0}%", stats.cpu_percent),
            stats.cpu_percent,
            bar_color(stats.cpu_percent),
            theme,
        );
        y += row_h + 4.0;
    }

    if y + row_h <= body.bottom() + 4.0 {
        draw_metric_row(
            p,
            RectF::new(body.x, y, body.w, row_h),
            LucideIcon::MemoryStick,
            "Paměť RAM",
            &format!(
                "{:.1} / {:.1} GB ({:.0}%)",
                stats.ram_used_gb, stats.ram_total_gb, stats.ram_percent
            ),
            stats.ram_percent as f32,
            Rgba::from_u8(167, 139, 250, 0.95),
            theme,
        );
        y += row_h + 4.0;
    }

    if state.layout.settings.show_battery_in_monitor
        && stats.battery.present
        && y + row_h <= body.bottom() + 4.0
    {
        let bat = &stats.battery;
        let bat_col = if bat.charging {
            Rgba::from_u8(74, 222, 128, 0.95)
        } else if bat.percent <= 20 {
            Rgba::from_u8(248, 113, 113, 0.95)
        } else {
            Rgba::from_u8(52, 211, 153, 0.95)
        };
        let (icon, status) = if bat.charging {
            (LucideIcon::BatteryCharging, "Nabíjení")
        } else {
            (LucideIcon::Battery, "Baterie")
        };
        draw_metric_row(
            p,
            RectF::new(body.x, y, body.w, row_h),
            icon,
            status,
            &format!("{}%", bat.percent),
            bat.percent as f32,
            bat_col,
            theme,
        );
        y += row_h + 4.0;
    }

    for disk in &stats.disks {
        if y + row_h > body.bottom() + 4.0 {
            break;
        }
        draw_metric_row(
            p,
            RectF::new(body.x, y, body.w, row_h),
            LucideIcon::HardDrive,
            &format!("Disk {}", disk.mount.trim_end_matches('\\')),
            &format!("{:.0} / {:.0} GB", disk.used_gb, disk.total_gb),
            disk.percent as f32,
            bar_color(disk.percent as f32),
            theme,
        );
        y += row_h + 4.0;
    }
}
