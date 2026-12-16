use crate::core::clipboard::read_clipboard_text;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputTarget {
    PanelTitle(String),        // panel_id
    WeatherCity(String),       // panel_id
    CalendarNewTask(String),   // panel_id
    StickyNewReminder(String), // panel_id
    StickyFreeNote(String),    // panel_id
}

#[derive(Debug, Clone)]
pub struct ActiveInput {
    pub target: InputTarget,
    pub text: String,
    pub multiline: bool,
}

impl ActiveInput {
    pub fn new(target: InputTarget, initial: String, multiline: bool) -> Self {
        Self {
            target,
            text: initial,
            multiline,
        }
    }

    pub fn panel_id(&self) -> &str {
        match &self.target {
            InputTarget::PanelTitle(id)
            | InputTarget::WeatherCity(id)
            | InputTarget::CalendarNewTask(id)
            | InputTarget::StickyNewReminder(id)
            | InputTarget::StickyFreeNote(id) => id,
        }
    }

    pub fn push_char(&mut self, ch: char) -> bool {
        if ch == '\r' || ch == '\n' {
            if self.multiline {
                self.text.push('\n');
                return true;
            }
            return false;
        }
        if ch == '\x08' {
            // Backspace
            self.text.pop();
            return true;
        }
        if ch == '\x16' {
            // Ctrl+V paste
            if let Some(clip) = read_clipboard_text() {
                let sanitized = if self.multiline {
                    clip.replace("\r\n", "\n")
                } else {
                    clip.replace(['\r', '\n'], " ")
                };
                self.text.push_str(&sanitized);
                return true;
            }
            return false;
        }
        if !ch.is_control() {
            self.text.push(ch);
            return true;
        }
        false
    }
}
