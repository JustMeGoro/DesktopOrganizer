pub mod battery;
pub mod calendar_tasks;
pub mod clipboard_history;
pub mod clock_weather;
pub mod favorites_dock;
pub mod folder_portal;
pub mod icon_container;
pub mod media_control;
pub mod pomodoro;
pub mod quick_dock;
pub mod recent_items;
pub mod school_schedule;
pub mod sticky_notes;
pub mod system_monitor;

use crate::app::state::RuntimeState;
use crate::core::models::{PanelConfig, PanelKind};
use crate::render::d2d::{D2dPainter, RectF};
use crate::render::theme::ResolvedTheme;
use crate::ui::hit::HitList;

pub fn draw_widget_body(
    p: &D2dPainter<'_>,
    body: RectF,
    panel: &PanelConfig,
    state: &RuntimeState,
    theme: &ResolvedTheme,
    hovered_pt: Option<(f32, f32)>,
    hits: &mut HitList,
) {
    if body.w <= 4.0 || body.h <= 4.0 {
        return;
    }
    match panel.kind {
        PanelKind::ClockWeather => clock_weather::draw(p, body, panel, state, theme, hovered_pt, hits),
        PanelKind::SystemMonitor => system_monitor::draw(p, body, state, theme),
        PanelKind::Battery => battery::draw(p, body, state, theme),
        PanelKind::QuickDock => quick_dock::draw(p, body, state, theme, hovered_pt, hits),
        PanelKind::MediaControl => media_control::draw(p, body, state, theme, hovered_pt, hits),
        PanelKind::PomodoroTimer => pomodoro::draw(p, body, state, theme, hovered_pt, hits),
        PanelKind::RecentItems => recent_items::draw(p, body, &panel.id, state, theme, hovered_pt, hits),
        PanelKind::IconContainer => icon_container::draw(p, body, panel, state, theme, hovered_pt, hits),
        PanelKind::FolderPortal => folder_portal::draw(p, body, panel, state, theme, hovered_pt, hits),
        PanelKind::FavoritesDock => favorites_dock::draw(p, body, &panel.id, state, theme, hovered_pt, hits),
        PanelKind::CalendarTasks => calendar_tasks::draw(p, body, &panel.id, state, theme, hovered_pt, hits),
        PanelKind::StickyNotes => sticky_notes::draw(p, body, &panel.id, state, theme, hovered_pt, hits),
        PanelKind::ClipboardHistory => clipboard_history::draw(p, body, &panel.id, state, theme, hovered_pt, hits),
        PanelKind::SchoolSchedule => school_schedule::draw(p, body, panel, state, theme, hovered_pt, hits),
    }
}
