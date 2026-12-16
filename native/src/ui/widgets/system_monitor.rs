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

fn temp_color(celsius: f32) -> Rgba {
    if celsius >= 80.0 {
        Rgba::from_u8(248, 113, 113, 0.95)
    } else if celsius >= 65.0 {
        Rgba::from_u8(251, 191, 36, 0.95)
    } else {
        Rgba::from_u8(52, 211, 153, 0.95)
    }
}

fn format_rate(kbps: f64) -> String {
    if kbps >= 1024.0 {
        format!("{:.1} MB/s", kbps / 1024.0)
    } else if kbps >= 1.0 {
        format!("{:.0} KB/s", kbps)
    } else {
        "0 KB/s".to_string()
    }
}

fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    if days > 0 {
        format!("{} d {} h {} m", days, hours, mins)
    } else if hours > 0 {
        format!("{} h {} min", hours, mins)
    } else {
        format!("{} min", mins)
    }
}

struct MetricRow {
    icon: LucideIcon,
    label: String,
    value: String,
    percent: Option<f32>, // None = compact info row (e.g. Uptime)
    color: Rgba,
}

fn draw_metric_row(
    p: &D2dPainter<'_>,
    rect: RectF,
    row: &MetricRow,
    theme: &ResolvedTheme,
    spacious: bool,
) {
    // Subtle card container when rows are stretched vertically to fill the panel
    let inner = if spacious {
        p.fill_rounded_rect(rect, 8.0, theme.card_bg);
        RectF::new(rect.x + 10.0, rect.y + 4.0, (rect.w - 20.0).max(20.0), (rect.h - 8.0).max(18.0))
    } else {
        rect
    };

    let icon_sz = if inner.h >= 36.0 { 14.0 } else { 13.0 };
    let font_sz = if inner.h >= 40.0 {
        theme.font_label + 1.0
    } else {
        theme.font_label + 0.5
    };

    match row.percent {
        Some(pct) => {
            let bar_h = if inner.h >= 40.0 { 7.0 } else { 6.0 };
            let text_h = 18.0f32;
            let gap_tb = if inner.h >= 36.0 { 6.0 } else { 3.0 };
            let group_h = text_h + gap_tb + bar_h;
            let top = inner.y + ((inner.h - group_h) * 0.5).max(0.0);

            p.draw_lucide(
                row.icon,
                RectF::new(inner.x, top + (text_h - icon_sz) * 0.5, icon_sz, icon_sz),
                row.color,
                2.0,
            );
            p.draw_text(
                &row.label,
                RectF::new(inner.x + icon_sz + 6.0, top, inner.w * 0.48, text_h),
                font_sz,
                FontWeight::SemiBold,
                theme.text_secondary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &row.value,
                RectF::new(inner.x + inner.w * 0.40, top, inner.w * 0.60, text_h),
                font_sz,
                FontWeight::Medium,
                theme.text_primary,
                TextAlign::Right,
                VAlign::Center,
                false,
            );

            let bar_bg = RectF::new(inner.x, top + text_h + gap_tb, inner.w, bar_h);
            p.fill_rounded_rect(bar_bg, bar_h * 0.5, theme.card_bg_hover);
            let fill_w = (bar_bg.w * (pct.clamp(0.0, 100.0) / 100.0))
                .max(if pct > 0.5 { bar_h } else { 0.0 });
            if fill_w > 0.0 {
                p.fill_rounded_rect(
                    RectF::new(bar_bg.x, bar_bg.y, fill_w, bar_bg.h),
                    bar_h * 0.5,
                    row.color,
                );
            }
        }
        None => {
            // Single-line info row (e.g. Uptime), vertically centered inside its stretched slot
            let text_h = inner.h;
            p.draw_lucide(
                row.icon,
                RectF::new(inner.x, inner.y + (text_h - icon_sz) * 0.5, icon_sz, icon_sz),
                row.color,
                2.0,
            );
            p.draw_text(
                &row.label,
                RectF::new(inner.x + icon_sz + 6.0, inner.y, inner.w * 0.50, text_h),
                font_sz,
                FontWeight::SemiBold,
                theme.text_secondary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &row.value,
                RectF::new(inner.x + inner.w * 0.45, inner.y, inner.w * 0.55, text_h),
                font_sz,
                FontWeight::SemiBold,
                theme.text_primary,
                TextAlign::Right,
                VAlign::Center,
                false,
            );
        }
    }
}

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    state: &RuntimeState,
    theme: &ResolvedTheme,
) {
    let stats = &state.system_stats;
    let cfg = &state.layout.settings;

    let mut rows: Vec<MetricRow> = Vec::with_capacity(8);

    // 1. CPU
    rows.push(MetricRow {
        icon: LucideIcon::Cpu,
        label: "CPU".to_string(),
        value: format!("{:.0}%", stats.cpu_percent),
        percent: Some(stats.cpu_percent),
        color: bar_color(stats.cpu_percent),
    });

    // 2. RAM
    rows.push(MetricRow {
        icon: LucideIcon::MemoryStick,
        label: "Paměť RAM".to_string(),
        value: format!(
            "{:.1} / {:.1} GB ({:.0}%)",
            stats.ram_used_gb, stats.ram_total_gb, stats.ram_percent
        ),
        percent: Some(stats.ram_percent as f32),
        color: Rgba::from_u8(167, 139, 250, 0.95),
    });

    // 3. GPU (optional)
    if cfg.show_gpu_in_monitor {
        let (val, pct) = match stats.gpu_percent {
            Some(g) => (format!("{:.0}%", g), g),
            None => ("—".to_string(), 0.0),
        };
        rows.push(MetricRow {
            icon: LucideIcon::Monitor,
            label: "Grafika GPU".to_string(),
            value: val,
            percent: Some(pct),
            color: bar_color(pct),
        });
    }

    // 4. Temperature (optional)
    if cfg.show_temp_in_monitor {
        let (val, pct, col) = match stats.temp_celsius {
            Some(c) => {
                let p_norm = ((c - 20.0) / 80.0 * 100.0).clamp(0.0, 100.0);
                (format!("{:.0} °C", c), p_norm, temp_color(c))
            }
            None => (
                "Nedostupná".to_string(),
                0.0,
                Rgba::from_u8(148, 163, 184, 0.85),
            ),
        };
        rows.push(MetricRow {
            icon: LucideIcon::Thermometer,
            label: "Teplota".to_string(),
            value: val,
            percent: Some(pct),
            color: col,
        });
    }

    // 5. Network (optional)
    if cfg.show_network_in_monitor {
        let total_kbps = stats.net_down_kbps + stats.net_up_kbps;
        // Smooth logarithmic scale (0..~25 MB/s -> 0..100%)
        let pct = if total_kbps > 0.5 {
            ((total_kbps + 1.0).log10() / 4.4 * 100.0).clamp(4.0, 100.0) as f32
        } else {
            0.0
        };
        rows.push(MetricRow {
            icon: LucideIcon::Wifi,
            label: "Síť".to_string(),
            value: format!(
                "↓ {}  ↑ {}",
                format_rate(stats.net_down_kbps),
                format_rate(stats.net_up_kbps)
            ),
            percent: Some(pct),
            color: Rgba::from_u8(56, 189, 248, 0.95),
        });
    }

    // 6. Battery (optional)
    if cfg.show_battery_in_monitor && stats.battery.present {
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
        rows.push(MetricRow {
            icon,
            label: status.to_string(),
            value: format!("{}%", bat.percent),
            percent: Some(bat.percent as f32),
            color: bat_col,
        });
    }

    // 7. Disks (optional)
    if cfg.show_disks_in_monitor {
        for disk in &stats.disks {
            rows.push(MetricRow {
                icon: LucideIcon::HardDrive,
                label: format!("Disk {}", disk.mount.trim_end_matches('\\')),
                value: format!("{:.0} / {:.0} GB", disk.used_gb, disk.total_gb),
                percent: Some(disk.percent as f32),
                color: bar_color(disk.percent as f32),
            });
        }
    }

    // 8. Uptime (optional)
    if cfg.show_uptime_in_monitor && stats.uptime_secs > 0 {
        rows.push(MetricRow {
            icon: LucideIcon::Clock,
            label: "Doba běhu".to_string(),
            value: format_uptime(stats.uptime_secs),
            percent: None,
            color: Rgba::from_u8(148, 163, 184, 0.95),
        });
    }

    if rows.is_empty() || body.h <= 10.0 {
        return;
    }

    // Determine how many rows fit cleanly (min 28px per row), then stretch ALL fitting rows
    // evenly across 100% of body.h so the widget fills the entire panel from top to bottom!
    let min_row_h = 28.0f32;
    let base_gap = if rows.len() <= 4 { 8.0 } else { 6.0 };
    let max_fit = (((body.h + base_gap) / (min_row_h + base_gap)).floor() as usize).max(1);
    let visible_count = rows.len().min(max_fit);

    let gap = if visible_count > 1 {
        base_gap.min((body.h - visible_count as f32 * min_row_h).max(0.0) / (visible_count - 1) as f32)
    } else {
        0.0
    };
    let row_h = ((body.h - gap * (visible_count.saturating_sub(1) as f32)) / visible_count as f32)
        .max(min_row_h);
    let spacious = row_h >= 38.0;

    let mut y = body.y;
    for row in rows.iter().take(visible_count) {
        draw_metric_row(
            p,
            RectF::new(body.x, y, body.w, row_h),
            row,
            theme,
            spacious,
        );
        y += row_h + gap;
    }
}
