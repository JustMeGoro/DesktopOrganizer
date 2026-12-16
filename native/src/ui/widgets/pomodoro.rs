use crate::app::state::RuntimeState;
use crate::render::d2d::{D2dPainter, FontWeight, RectF, TextAlign, VAlign};
use crate::render::lucide_data::LucideIcon;
use crate::render::theme::{ResolvedTheme, Rgba};
use crate::ui::hit::{HitAction, HitList};

pub fn draw(
    p: &D2dPainter<'_>,
    body: RectF,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    let pomo = &state.pomodoro;
    let progress = if pomo.total_secs > 0 {
        1.0 - (pomo.remaining_secs as f32 / pomo.total_secs as f32)
    } else {
        0.0
    };

    let mins = pomo.remaining_secs / 60;
    let secs = pomo.remaining_secs % 60;
    let time_str = format!("{:02}:{:02}", mins, secs);

    let controls_h = 56.0;
    let ring_area_h = (body.h - controls_h).max(56.0);
    let r = ((ring_area_h.min(body.w) * 0.5) - 6.0).clamp(24.0, 56.0);
    let cx = body.x + body.w * 0.5;
    let cy = body.y + ring_area_h * 0.5;

    let ring_color = if pomo.running {
        Rgba::from_u8(56, 189, 248, 0.95)
    } else {
        Rgba::from_u8(167, 139, 250, 0.9)
    };
    p.stroke_circle(cx, cy, r, theme.card_bg_hover, 5.0);
    p.stroke_progress_arc(cx, cy, r, progress, ring_color, 5.0);

    p.draw_text(
        &time_str,
        RectF::new(cx - r, cy - 16.0, r * 2.0, 24.0),
        (r * 0.42).clamp(15.0, 24.0),
        FontWeight::Bold,
        theme.text_primary,
        TextAlign::Center,
        VAlign::Center,
        false,
    );
    p.draw_text(
        pomo.label,
        RectF::new(cx - r, cy + 8.0, r * 2.0, 14.0),
        9.5,
        FontWeight::Medium,
        theme.text_muted,
        TextAlign::Center,
        VAlign::Center,
        false,
    );

    let btn_y = body.y + ring_area_h + 2.0;
    let start_w = (body.w * 0.60).clamp(74.0, 140.0);
    let reset_w = 40.0;
    let total_w = start_w + 6.0 + reset_w;
    let bx = body.x + (body.w - total_w) * 0.5;

    let start_r = RectF::new(bx, btn_y, start_w, 24.0);
    let start_hov = hovered_pt.map(|(hx, hy)| start_r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(
        start_r,
        7.0,
        if pomo.running {
            Rgba::from_u8(245, 158, 11, if start_hov { 0.95 } else { 0.8 })
        } else {
            Rgba::from_u8(56, 189, 248, if start_hov { 0.95 } else { 0.8 })
        },
    );
    let icon = if pomo.running { LucideIcon::Pause } else { LucideIcon::Play };
    p.draw_lucide(
        icon,
        RectF::new(start_r.x + 12.0, start_r.y + 6.0, 12.0, 12.0),
        Rgba::WHITE,
        2.1,
    );
    p.draw_text(
        if pomo.running { "Pauza" } else { "Start" },
        RectF::new(start_r.x + 26.0, start_r.y, start_r.w - 30.0, start_r.h),
        11.5,
        FontWeight::SemiBold,
        Rgba::WHITE,
        TextAlign::Left,
        VAlign::Center,
        false,
    );
    hits.push(start_r, HitAction::PomodoroToggle);

    let reset_r = RectF::new(start_r.right() + 6.0, btn_y, reset_w, 24.0);
    let reset_hov = hovered_pt.map(|(hx, hy)| reset_r.contains(hx, hy)).unwrap_or(false);
    p.fill_rounded_rect(
        reset_r,
        7.0,
        if reset_hov { theme.card_bg_hover } else { theme.card_bg },
    );
    p.draw_lucide_centered(LucideIcon::RotateCcw, reset_r, 13.0, theme.text_primary, 2.0);
    hits.push(reset_r, HitAction::PomodoroReset);

    let py = btn_y + 30.0;
    if py + 20.0 <= body.bottom() + 2.0 {
        let presets = [(25u32, "25m"), (45, "45m"), (5, "5m"), (15, "15m")];
        let gap = 4.0;
        let pw = (body.w - 3.0 * gap) / 4.0;
        for (i, (mins_val, label)) in presets.iter().enumerate() {
            let pr = RectF::new(body.x + i as f32 * (pw + gap), py, pw, 20.0);
            let active = pomo.total_secs == mins_val * 60;
            let hov = hovered_pt.map(|(hx, hy)| pr.contains(hx, hy)).unwrap_or(false);
            p.fill_rounded_rect(
                pr,
                6.0,
                if active {
                    theme.accent.with_alpha(0.35)
                } else if hov {
                    theme.card_bg_hover
                } else {
                    theme.card_bg
                },
            );
            p.draw_text(
                label,
                pr,
                10.0,
                FontWeight::SemiBold,
                if active { theme.text_primary } else { theme.text_secondary },
                TextAlign::Center,
                VAlign::Center,
                false,
            );
            hits.push(pr, HitAction::PomodoroPreset(*mins_val));
        }
    }
}
