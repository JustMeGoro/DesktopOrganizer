use crate::app::state::RuntimeState;
use crate::core::models::PanelConfig;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::theme::{parse_hex_rgba, ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};
use chrono::{Datelike, Local, Timelike};

struct PeriodTime {
    period: usize,
    start: &'static str,
    end: &'static str,
    start_min: u32,
    end_min: u32,
}

struct LessonSlot {
    period: usize,
    subject: &'static str,
    short: &'static str,
    room: &'static str,
    teacher: &'static str,
    color: &'static str,
}

const DAY_KEYS: [&str; 5] = ["Po", "Út", "St", "Čt", "Pá"];

const PERIODS: [PeriodTime; 9] = [
    PeriodTime { period: 0, start: "07:00", end: "07:45", start_min: 420, end_min: 465 },
    PeriodTime { period: 1, start: "07:50", end: "08:35", start_min: 470, end_min: 515 },
    PeriodTime { period: 2, start: "08:45", end: "09:30", start_min: 525, end_min: 570 },
    PeriodTime { period: 3, start: "09:50", end: "10:35", start_min: 590, end_min: 635 },
    PeriodTime { period: 4, start: "10:45", end: "11:30", start_min: 645, end_min: 690 },
    PeriodTime { period: 5, start: "11:40", end: "12:25", start_min: 700, end_min: 745 },
    PeriodTime { period: 6, start: "12:30", end: "13:15", start_min: 750, end_min: 795 },
    PeriodTime { period: 7, start: "13:20", end: "14:05", start_min: 800, end_min: 845 },
    PeriodTime { period: 8, start: "14:10", end: "14:55", start_min: 850, end_min: 895 },
];

fn day_lessons(day: usize) -> &'static [LessonSlot] {
    match day {
        0 => &[
            LessonSlot { period: 1, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
            LessonSlot { period: 2, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
            LessonSlot { period: 3, subject: "Anglický jazyk", short: "A", room: "161", teacher: "Zgz", color: "#34d399" },
            LessonSlot { period: 4, subject: "GPC", short: "GPC", room: "315", teacher: "Sla", color: "#38bdf8" },
            LessonSlot { period: 5, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
            LessonSlot { period: 6, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
            LessonSlot { period: 8, subject: "APC", short: "APC", room: "411", teacher: "Jan", color: "#fbbf24" },
        ],
        1 => &[
            LessonSlot { period: 1, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", color: "#38bdf8" },
            LessonSlot { period: 2, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", color: "#38bdf8" },
            LessonSlot { period: 3, subject: "MAP", short: "MAP", room: "411", teacher: "Fjt", color: "#818cf8" },
            LessonSlot { period: 4, subject: "MAP", short: "MAP", room: "411", teacher: "Fjt", color: "#818cf8" },
            LessonSlot { period: 5, subject: "Databáze", short: "DTB", room: "411", teacher: "Val", color: "#2dd4bf" },
            LessonSlot { period: 6, subject: "KBP", short: "KBP", room: "504", teacher: "Ruš", color: "#f472b6" },
            LessonSlot { period: 7, subject: "KBP", short: "KBP", room: "504", teacher: "Ruš", color: "#f472b6" },
        ],
        2 => &[
            LessonSlot { period: 0, subject: "PT", short: "PT", room: "504", teacher: "Val", color: "#fb923c" },
            LessonSlot { period: 1, subject: "PT", short: "PT", room: "504", teacher: "Val", color: "#fb923c" },
            LessonSlot { period: 2, subject: "PT", short: "PT", room: "504", teacher: "Val", color: "#fb923c" },
            LessonSlot { period: 3, subject: "Databáze", short: "DTB", room: "315", teacher: "Val", color: "#2dd4bf" },
            LessonSlot { period: 4, subject: "Tělesná výchova", short: "TV", room: "048", teacher: "Fun", color: "#4ade80" },
            LessonSlot { period: 5, subject: "Matematika", short: "M", room: "260", teacher: "Nvá", color: "#60a5fa" },
            LessonSlot { period: 6, subject: "TEA", short: "TEA", room: "532", teacher: "Kle", color: "#c084fc" },
            LessonSlot { period: 8, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz", color: "#34d399" },
        ],
        3 => &[
            LessonSlot { period: 1, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
            LessonSlot { period: 2, subject: "Matematika", short: "M", room: "321", teacher: "Nvá", color: "#60a5fa" },
            LessonSlot { period: 3, subject: "Programování", short: "PRG", room: "316", teacher: "Fjt", color: "#38bdf8" },
            LessonSlot { period: 4, subject: "GPC", short: "GPC", room: "315", teacher: "Sla", color: "#38bdf8" },
            LessonSlot { period: 5, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz / NS", color: "#34d399" },
        ],
        4 => &[
            LessonSlot { period: 1, subject: "Český jazyk", short: "Č", room: "433", teacher: "Sze", color: "#a78bfa" },
            LessonSlot { period: 2, subject: "Tělesná výchova", short: "TV", room: "048", teacher: "Fun", color: "#4ade80" },
            LessonSlot { period: 3, subject: "Anglický jazyk", short: "A", room: "163", teacher: "Zgz", color: "#34d399" },
            LessonSlot { period: 4, subject: "PT", short: "PT", room: "411", teacher: "Val", color: "#fb923c" },
            LessonSlot { period: 5, subject: "APC", short: "APC", room: "411", teacher: "Jan", color: "#fbbf24" },
            LessonSlot { period: 6, subject: "TEA", short: "TEA", room: "532", teacher: "Kle", color: "#c084fc" },
        ],
        _ => &[],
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
    // Custom uploaded timetable image mode (decoded via native WIC!)
    if state.layout.settings.schedule_display_mode == "image" {
        let path = &state.layout.settings.schedule_image_path;
        if let Some(bmp) = p.engine.get_image_bitmap(path) {
            p.with_rounded_clip(body, 8.0, || {
                p.draw_bitmap(&bmp, body, 1.0);
            });
            return;
        } else {
            p.draw_text(
                "Obrázek rozvrhu není nahraný.\nVyber ho v Nastavení → Widgety → Školní rozvrh.",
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
    }

    let now = Local::now();
    let wd = now.weekday().num_days_from_monday() as usize;
    let now_min = now.hour() * 60 + now.minute();

    // Wide weekly grid view when view_mode == "grid" or panel is very wide
    if panel.view_mode == "grid" && body.w >= 380.0 {
        let day_col_w = 28.0;
        let hdr_h = 24.0;
        let col_w = (body.w - day_col_w) / 9.0;
        let row_h = ((body.h - hdr_h) / 5.0).max(24.0);

        for (i, pt) in PERIODS.iter().enumerate() {
            let x = body.x + day_col_w + i as f32 * col_w;
            p.draw_text(
                &format!("{}.", pt.period),
                RectF::new(x, body.y, col_w, 12.0),
                9.5,
                FontWeight::Bold,
                theme.text_secondary,
                TextAlign::Center,
                VAlign::Center,
                false,
            );
            p.draw_text(
                pt.start,
                RectF::new(x, body.y + 11.0, col_w, 11.0),
                8.0,
                FontWeight::Normal,
                theme.text_muted,
                TextAlign::Center,
                VAlign::Center,
                false,
            );
        }

        for day in 0..5 {
            let y = body.y + hdr_h + day as f32 * row_h;
            let is_today = wd == day;
            p.draw_text(
                DAY_KEYS[day],
                RectF::new(body.x, y, day_col_w - 2.0, row_h),
                10.5,
                if is_today { FontWeight::Bold } else { FontWeight::SemiBold },
                if is_today { Rgba::from_u8(56, 189, 248, 1.0) } else { theme.text_secondary },
                TextAlign::Center,
                VAlign::Center,
                false,
            );

            let lessons = day_lessons(day);
            for slot in lessons {
                let x = body.x + day_col_w + slot.period as f32 * col_w + 1.5;
                let cell = RectF::new(x, y + 1.5, col_w - 3.0, row_h - 3.0);
                let pt = &PERIODS[slot.period];
                let live = is_today && now_min >= pt.start_min && now_min <= pt.end_min;
                let col = parse_hex_rgba(slot.color, if live { 0.42 } else { 0.22 }, (56, 189, 248));
                p.fill_rounded_rect(cell, 5.0, col);
                p.stroke_rounded_rect(
                    cell,
                    5.0,
                    parse_hex_rgba(slot.color, if live { 0.95 } else { 0.45 }, (56, 189, 248)),
                    if live { 1.5 } else { 0.8 },
                );
                p.draw_text(
                    slot.short,
                    RectF::new(cell.x, cell.y + 1.0, cell.w, cell.h * 0.56),
                    10.5,
                    FontWeight::Bold,
                    theme.text_primary,
                    TextAlign::Center,
                    VAlign::Center,
                    false,
                );
                p.draw_text(
                    slot.room,
                    RectF::new(cell.x, cell.y + cell.h * 0.54, cell.w, cell.h * 0.42),
                    8.5,
                    FontWeight::Normal,
                    theme.text_secondary,
                    TextAlign::Center,
                    VAlign::Center,
                    false,
                );
            }
        }
        return;
    }

    // Compact vertical daily view with Po–Pá day pills
    let pill_h = 24.0;
    let gap = 4.0;
    let pill_w = (body.w - 4.0 * gap) / 5.0;
    for (idx, day_lbl) in DAY_KEYS.iter().enumerate() {
        let pr = RectF::new(body.x + idx as f32 * (pill_w + gap), body.y, pill_w, pill_h);
        let sel = state.schedule_day == idx;
        let hov = hovered_pt.map(|(hx, hy)| pr.contains(hx, hy)).unwrap_or(false);
        p.fill_rounded_rect(
            pr,
            6.0,
            if sel {
                Rgba::from_u8(56, 189, 248, 0.36)
            } else if hov {
                theme.card_bg_hover
            } else {
                theme.card_bg
            },
        );
        p.draw_text(
            day_lbl,
            pr,
            11.0,
            FontWeight::SemiBold,
            if sel { theme.text_primary } else { theme.text_secondary },
            TextAlign::Center,
            VAlign::Center,
            false,
        );
        hits.push(pr, HitAction::ScheduleSelectDay(idx));
    }

    let list_r = RectF::new(body.x, body.y + pill_h + 6.0, body.w, (body.h - pill_h - 6.0).max(20.0));
    let scroll = state.scroll_y.get(&panel.id).copied().unwrap_or(0.0);
    let lessons = day_lessons(state.schedule_day);

    p.push_clip(list_r);
    let mut y = list_r.y - scroll;
    for slot in lessons {
        let pt = &PERIODS[slot.period];
        let live = wd == state.schedule_day && now_min >= pt.start_min && now_min <= pt.end_min;
        let row = RectF::new(list_r.x, y, list_r.w, 34.0);
        if row.bottom() >= list_r.y && row.y <= list_r.bottom() {
            let accent = parse_hex_rgba(slot.color, 0.95, (56, 189, 248));
            p.fill_rounded_rect(
                row,
                7.0,
                if live { accent.with_alpha(0.24) } else { theme.card_bg },
            );
            p.fill_rounded_rect(RectF::new(row.x + 2.0, row.y + 5.0, 3.0, 24.0), 1.5, accent);

            p.draw_text(
                &format!("{}. {}", slot.period, slot.subject),
                RectF::new(row.x + 12.0, row.y + 2.0, row.w - 88.0, 17.0),
                11.5,
                FontWeight::SemiBold,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &format!("{}–{} · {}", pt.start, pt.end, slot.teacher),
                RectF::new(row.x + 12.0, row.y + 18.0, row.w - 88.0, 14.0),
                9.5,
                FontWeight::Normal,
                theme.text_muted,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &format!("uč. {}", slot.room),
                RectF::new(row.right() - 72.0, row.y, 64.0, 34.0),
                10.5,
                FontWeight::SemiBold,
                theme.text_secondary,
                TextAlign::Right,
                VAlign::Center,
                false,
            );
        }
        y += 38.0;
    }
    p.pop_clip();
}
