use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
};

pub struct InputField {
    pub label: String,
    pub value: String,
    pub masked: bool,
    pub focused: bool,
}

impl InputField {
    pub fn new(label: impl Into<String>, masked: bool) -> Self {
        Self {
            label: label.into(),
            value: String::new(),
            masked,
            focused: false,
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char(c) => {
                self.value.push(c);
                true
            }
            KeyCode::Backspace => {
                self.value.pop();
                true
            }
            _ => false,
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let display = if self.masked {
            "*".repeat(self.value.len())
        } else {
            self.value.clone()
        };

        let border_style = if self.focused {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };

        let paragraph = Paragraph::new(display).block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(self.label.as_str()),
        );
        frame.render_widget(paragraph, area);
    }

    pub fn clear(&mut self) {
        self.value.clear();
    }
}
