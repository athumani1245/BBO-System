use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    widgets::{Block, Borders, Paragraph},
};

use crate::components::input_field::InputField;

pub enum RegisterAction {
    Submit {
        username: String,
        email: String,
        password: String,
    },
    GoToLogin,
}

enum Focus {
    Username,
    Email,
    Password,
}

pub struct RegisterScreen {
    username: InputField,
    email: InputField,
    password: InputField,
    focus: Focus,
    error: Option<String>,
}

impl RegisterScreen {
    pub fn new() -> Self {
        let mut username = InputField::new("Username", false);
        username.focused = true;
        Self {
            username,
            email: InputField::new("Email", false),
            password: InputField::new("Password", true),
            focus: Focus::Username,
            error: None,
        }
    }

    pub fn set_error(&mut self, msg: String) {
        self.error = Some(msg);
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<RegisterAction> {
        match key.code {
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Username => {
                        self.username.focused = false;
                        self.email.focused = true;
                        Focus::Email
                    }
                    Focus::Email => {
                        self.email.focused = false;
                        self.password.focused = true;
                        Focus::Password
                    }
                    Focus::Password => {
                        self.password.focused = false;
                        self.username.focused = true;
                        Focus::Username
                    }
                };
                None
            }
            KeyCode::Enter => {
                self.error = None;
                Some(RegisterAction::Submit {
                    username: self.username.value.clone(),
                    email: self.email.value.clone(),
                    password: self.password.value.clone(),
                })
            }
            KeyCode::Esc => Some(RegisterAction::GoToLogin),
            _ => {
                match self.focus {
                    Focus::Username => self.username.handle_key(key),
                    Focus::Email => self.email.handle_key(key),
                    Focus::Password => self.password.handle_key(key),
                };
                None
            }
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let vert = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Percentage(25),
                Constraint::Length(14),
                Constraint::Min(0),
            ])
            .split(area);

        let horiz = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(25),
                Constraint::Percentage(50),
                Constraint::Percentage(25),
            ])
            .split(vert[1]);

        let form = horiz[1];
        frame.render_widget(
            Block::default().borders(Borders::ALL).title(" Register "),
            form,
        );

        let inner = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(form);

        self.username.render(frame, inner[0]);
        self.email.render(frame, inner[1]);
        self.password.render(frame, inner[2]);

        frame.render_widget(
            Paragraph::new("[Enter] Register  [Esc] Back  [Ctrl+C] Quit")
                .style(Style::default().fg(Color::DarkGray)),
            inner[3],
        );

        if let Some(err) = &self.error {
            frame.render_widget(
                Paragraph::new(err.as_str()).style(Style::default().fg(Color::Red)),
                inner[4],
            );
        }
    }
}
