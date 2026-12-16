use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{parse_hex_rgba, ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};
use crate::ui::text_input::InputTarget;
use chrono::{Datelike, Local, NaiveDate};

const MONTH_NAMES: [&str; 12] = [
    "Leden", "Únor", "Březen", "Duben", "Květen", "Červen",
    "Červenec", "Srpen", "Září", "Říjen", "Listopad", "Prosinec",
];
const WEEKDAYS: [&str; 7] = ["Po", "Út", "St", "Čt", "Pá", "So", "Ne"];

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let first = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let next = NaiveDate::from_ymd_opt(ny, nm, 1).unwrap();
    (next - first).num_days() as u32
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
    let year = state.calendar_year;
    let month = state.calendar_month;
    let today_str = Local::now().format("%Y-%m-%d").to_string();

    // Month header navigation
    let nav_h = 24.0;
    let prev_r = RectF::new(body.x, body.y, 24.0, nav_h);
    let next_r = RectF::new(body.right() - 24.0, body.y, 24.0, nav_h);
    p.fill_rounded_rect(prev_r, 6.0, theme.card_bg);
    p.draw_lucide_centered(LucideIcon::ChevronLeft, prev_r, 14.0, theme.text_primary, 2.0);
    hits.push(prev_r, HitAction::CalendarPrevMonth);

    p.fill_rounded_rect(next_r, 6.0, theme.card_bg);
    p.draw_lucide_centered(LucideIcon::ChevronRight, next_r, 14.0, theme.text_primary, 2.0);
    hits.push(next_r, HitAction::CalendarNextMonth);

    let title = format!("{} {}", MONTH_NAMES[(month - 1) as usize], year);
    p.draw_text(
        &title,
        RectF::new(prev_r.right() + 4.0, body.y, body.w - 56.0, nav_h),
        theme.font_base,
        FontWeight::Bold,
        theme.text_primary,
        TextAlign::Center,
        VAlign::Center,
        false,
    );

    // Weekday row
    let wd_y = body.y + nav_h + 4.0;
    let col_w = body.w / 7.0;
    for (i, wd) in WEEKDAYS.iter().enumerate() {
        p.draw_text(
            wd,
            RectF::new(body.x + i as f32 * col_w, wd_y, col_w, 16.0),
            10.0,
            FontWeight::SemiBold,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
    }

    // Calendar grid (compact height so tasks & events fit below)
    let grid_y = wd_y + 18.0;
    let first_day = NaiveDate::from_ymd_opt(year, month, 1).unwrap();
    let start_offset = first_day.weekday().num_days_from_monday() as usize;
    let total_days = days_in_month(year, month) as usize;
    let rows_needed = (start_offset + total_days).div_ceil(7).max(4);
    let cell_h = ((body.h * 0.42) / rows_needed as f32).clamp(20.0, 28.0);

    for d in 1..=total_days {
        let slot = start_offset + d - 1;
        let c = slot % 7;
        let r = slot / 7;
        let rect = RectF::new(
            body.x + c as f32 * col_w + 1.0,
            grid_y + r as f32 * cell_h + 1.0,
            col_w - 2.0,
            cell_h - 2.0,
        );
        let date_key = format!("{:04}-{:02}-{:02}", year, month, d);
        let is_today = date_key == today_str;
        let is_sel = date_key == state.calendar_selected_date;
        let hov = hovered_pt.map(|(hx, hy)| rect.contains(hx, hy)).unwrap_or(false);

        if is_sel {
            p.fill_rounded_rect(rect, 6.0, Rgba::from_u8(56, 189, 248, 0.42));
            p.stroke_rounded_rect(rect, 6.0, Rgba::from_u8(56, 189, 248, 0.9), 1.0);
        } else if is_today {
            p.fill_rounded_rect(rect, 6.0, theme.card_bg_hover);
            p.stroke_rounded_rect(rect, 6.0, theme.accent, 1.0);
        } else if hov {
            p.fill_rounded_rect(rect, 6.0, theme.card_bg);
        }

        p.draw_text(
            &d.to_string(),
            rect,
            11.0,
            if is_today || is_sel { FontWeight::Bold } else { FontWeight::Normal },
            theme.text_primary,
            TextAlign::Center,
            VAlign::Center,
            false,
        );

        let has_item = state.layout.tasks.iter().any(|t| t.date == date_key)
            || state.calendar_events.iter().any(|e| e.date == date_key);
        if has_item {
            p.fill_circle(rect.x + rect.w * 0.5, rect.bottom() - 3.0, 2.0, Rgba::from_u8(56, 189, 248, 0.95));
        }

        hits.push(rect, HitAction::CalendarSelectDate(date_key));
    }

    // Selected day events & tasks list
    let list_top = grid_y + rows_needed as f32 * cell_h + 6.0;
    let input_h = 26.0;
    let list_h = (body.bottom() - list_top - input_h - 6.0).max(20.0);
    let list_rect = RectF::new(body.x, list_top, body.w, list_h);

    let scroll = state.scroll_y.get(panel_id).copied().unwrap_or(0.0);
    let sel = &state.calendar_selected_date;

    p.push_clip(list_rect);
    let mut y = list_rect.y - scroll;

    // Google Calendar events for selected day
    for ev in state.calendar_events.iter().filter(|e| &e.date == sel) {
        let row = RectF::new(list_rect.x, y, list_rect.w, 30.0);
        if row.bottom() >= list_rect.y && row.y <= list_rect.bottom() {
            p.fill_rounded_rect(row, 6.0, Rgba::from_u8(56, 189, 248, 0.14));
            p.fill_rounded_rect(RectF::new(row.x + 2.0, row.y + 5.0, 3.0, 20.0), 1.5, Rgba::from_u8(56, 189, 248, 0.95));
            p.draw_text(
                &ev.title,
                RectF::new(row.x + 10.0, row.y + 1.0, row.w - 16.0, 16.0),
                11.0,
                FontWeight::SemiBold,
                theme.text_primary,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            p.draw_text(
                &ev.time_range,
                RectF::new(row.x + 10.0, row.y + 16.0, row.w - 16.0, 12.0),
                9.5,
                FontWeight::Normal,
                theme.text_muted,
                TextAlign::Left,
                VAlign::Center,
                false,
            );
        }
        y += 34.0;
    }

    // Local tasks for selected day
    let mut any_for_day = state.calendar_events.iter().any(|e| &e.date == sel);
    for task in state.layout.tasks.iter().filter(|t| &t.date == sel) {
        any_for_day = true;
        let row = RectF::new(list_rect.x, y, list_rect.w, 28.0);
        if row.bottom() >= list_rect.y && row.y <= list_rect.bottom() {
            let hov = hovered_pt.map(|(hx, hy)| row.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(row, 6.0, if hov { theme.card_bg_hover } else { theme.card_bg });
            let acc = parse_hex_rgba(&task.accent, 0.95, (56, 189, 248));
            let chk_r = RectF::new(row.x + 6.0, row.y + 6.0, 16.0, 16.0);
            p.stroke_rounded_rect(chk_r, 4.0, acc, 1.3);
            if task.completed {
                p.fill_rounded_rect(chk_r.inset(1.0), 3.0, acc);
                p.draw_lucide_centered(LucideIcon::Check, chk_r, 11.0, Rgba::WHITE, 2.4);
            }
            p.draw_text(
                &task.title,
                RectF::new(row.x + 28.0, row.y, (row.w - 54.0).max(30.0), 28.0),
                11.5,
                FontWeight::Medium,
                if task.completed { theme.text_muted } else { theme.text_primary },
                TextAlign::Left,
                VAlign::Center,
                false,
            );
            hits.push(row, HitAction::CalendarToggleTask(task.id.clone()));

            if hov {
                let del_r = RectF::new(row.right() - 22.0, row.y + 4.0, 18.0, 20.0);
                p.draw_lucide_centered(LucideIcon::Trash2, del_r, 12.0, Rgba::from_u8(248, 113, 113, 0.9), 2.0);
                hits.push(del_r, HitAction::CalendarDeleteTask(task.id.clone()));
            }
        }
        y += 32.0;
    }

    if !any_for_day {
        p.draw_text(
            "Žádné úkoly pro tento den",
            list_rect,
            11.0,
            FontWeight::Normal,
            theme.text_muted,
            TextAlign::Center,
            VAlign::Center,
            false,
        );
    }
    p.pop_clip();

    // Bottom inline "Add task" input box
    let input_rect = RectF::new(body.x, body.bottom() - input_h, body.w, input_h);
    let is_editing = state
        .active_input
        .as_ref()
        .map(|i| i.target == InputTarget::CalendarNewTask(panel_id.to_string()))
        .unwrap_or(false);
    p.fill_rounded_rect(input_rect, 7.0, theme.input_bg);
    p.stroke_rounded_rect(
        input_rect,
        7.0,
        if is_editing { Rgba::from_u8(56, 189, 248, 0.9) } else { theme.card_border },
        1.0,
    );
    let label = if is_editing {
        format!("{}|", state.active_input.as_ref().map(|i| i.text.as_str()).unwrap_or(""))
    } else {
        "+ Přidat úkol (Enter)…".to_string()
    };
    p.draw_text(
        &label,
        RectF::new(input_rect.x + 8.0, input_rect.y, input_rect.w - 16.0, input_rect.h),
        11.0,
        FontWeight::Normal,
        if is_editing { theme.text_primary } else { theme.text_muted },
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(input_rect, HitAction::CalendarFocusNewTask);
}
