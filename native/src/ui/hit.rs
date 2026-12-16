use crate::render::d2d::RectF;

/// Semantic UI actions emitted when clicking/interacting with elements inside a panel.
#[derive(Debug, Clone, PartialEq)]
pub enum HitAction {
    // Panel chrome
    ToggleCollapse,
    DeletePanel,
    TogglePanelSettings,
    OpenSettings,
    TogglePanelViewMode, // grid <-> list
    ToggleMonitorBattery,
    ToggleScheduleImageMode,
    PickFolderForPortal,

    // Clock & Weather
    EditCity,
    RefreshWeather,

    // Quick Dock
    QuickAction(String),
    DesktopPeek,

    // Media Control
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    MediaOpenSource,

    // Pomodoro
    PomodoroToggle,
    PomodoroReset,
    PomodoroPreset(u32), // minutes

    // Files / Containers / Recent / Favorites
    OpenFile(String),
    RevealFile(String),
    RemoveContainerItem(String),
    AddFilesToContainer,

    // Favorites Dock
    FavoritesOpenFolder(Option<String>),
    FavoritesTogglePicker,
    FavoritesPinApp(String),
    FavoritesUnpinApp(String),
    FavoritesAddAppToFolder(String, String), // (folder_id, path)
    FavoritesRemoveFromFolder(String, String),
    FavoritesDeleteFolder(String),
    FavoritesBrowseApp,

    // Calendar & Tasks
    CalendarPrevMonth,
    CalendarNextMonth,
    CalendarSelectDate(String),
    CalendarToggleTask(String),
    CalendarDeleteTask(String),
    CalendarFocusNewTask,
    CalendarRefreshIcs,

    // Sticky Notes & Reminders
    StickySwitchTab(u8),
    StickyToggleReminder(String),
    StickyDeleteReminder(String),
    StickyFocusNewReminder,
    StickyFocusNoteEditor,

    // Clipboard History
    ClipboardCopy(String),
    ClipboardTogglePin(String),
    ClipboardDelete(String),
    ClipboardClearUnpinned,

    // School Schedule
    ScheduleSelectDay(usize),
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: RectF,
    pub action: HitAction,
    pub tooltip: Option<&'static str>,
}

#[derive(Debug, Default, Clone)]
pub struct HitList {
    pub regions: Vec<HitRegion>,
}

impl HitList {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, rect: RectF, action: HitAction) {
        self.regions.push(HitRegion {
            rect,
            action,
            tooltip: None,
        });
    }

    /// Returns the top-most (last-pushed) matching action at panel-local logical `(x, y)`.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<&HitAction> {
        self.regions
            .iter()
            .rev()
            .find(|r| r.rect.contains(x, y))
            .map(|r| &r.action)
    }
}
