use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Table},
};

use crate::components::input_field::InputField;
use crate::market::{FetchStatus, MarketState};

pub enum LoginAction {
    Submit { email: String, password: String },
    GoToRegister,
}

enum Focus {
    Email,
    Password,
}

pub struct LoginScreen {
    email: InputField,
    password: InputField,
    focus: Focus,
    error: Option<String>,
}

impl LoginScreen {
    pub fn new() -> Self {
        let mut email = InputField::new("Email", false);
        email.focused = true;
        Self {
            email,
            password: InputField::new("Password", true),
            focus: Focus::Email,
            error: None,
        }
    }

    pub fn set_error(&mut self, msg: String) {
        self.error = Some(msg);
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<LoginAction> {
        match key.code {
            KeyCode::Tab => {
                match self.focus {
                    Focus::Email => {
                        self.email.focused = false;
                        self.password.focused = true;
                        self.focus = Focus::Password;
                    }
                    Focus::Password => {
                        self.password.focused = false;
                        self.email.focused = true;
                        self.focus = Focus::Email;
                    }
                }
                None
            }
            KeyCode::Enter => {
                self.error = None;
                Some(LoginAction::Submit {
                    email: self.email.value.clone(),
                    password: self.password.value.clone(),
                })
            }
            KeyCode::F(2) => Some(LoginAction::GoToRegister),
            _ => {
                match self.focus {
                    Focus::Email => self.email.handle_key(key),
                    Focus::Password => self.password.handle_key(key),
                };
                None
            }
        }
    }

    pub fn render(&self, frame: &mut Frame, area: Rect, market: &MarketState, tick: u64) {
        let chunks = Layout::horizontal([
            Constraint::Percentage(60),
            Constraint::Percentage(40),
        ])
        .split(area);

        self.render_ticker(frame, chunks[0], market, tick);
        self.render_form(frame, chunks[1]);
    }

    // ── left panel: DSE market ticker ────────────────────────────────────────

    fn render_ticker(&self, frame: &mut Frame, area: Rect, market: &MarketState, tick: u64) {
        let pulse = if (tick / 10) % 2 == 0 { "●" } else { "○" };

        let status_span = match market.status {
            FetchStatus::Live => {
                Span::styled(format!("{pulse} Live"), Style::default().fg(Color::Green))
            }
            FetchStatus::Loading => {
                Span::styled("◌ Loading", Style::default().fg(Color::Yellow))
            }
            FetchStatus::Error => {
                Span::styled("✗ Unavailable", Style::default().fg(Color::Red))
            }
        };

        let block = Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(Line::from(vec![
                Span::styled(
                    " DSE Market  ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                status_span,
                Span::raw(" "),
            ]));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        if market.entries.is_empty() {
            let msg = match market.status {
                FetchStatus::Loading => "Connecting to Dar es Salaam Stock Exchange…",
                FetchStatus::Error => "Market data currently unavailable",
                FetchStatus::Live => "No entries received",
            };
            frame.render_widget(
                Paragraph::new(msg)
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(Color::DarkGray)),
                inner,
            );
            return;
        }

        let header = Row::new(vec![
            Cell::from("SYM").style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Cell::from("PRICE (TZS)").style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Cell::from("CHG").style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Cell::from("VOLUME").style(
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ])
        .bottom_margin(1);

        // Subtract 2 rows: 1 for header text + 1 for header bottom_margin
        let visible = (inner.height as usize).saturating_sub(2);
        if visible == 0 {
            return;
        }

        let total = market.entries.len();
        let offset = if total > visible {
            (tick as usize / 30) % total
        } else {
            0
        };
        let show = total.min(visible);

        let rows: Vec<Row> = market
            .entries
            .iter()
            .cycle()
            .skip(offset)
            .take(show)
            .map(|e| {
                let price = e.market_price.unwrap_or(0.0);
                let change = e.change.unwrap_or(0.0);
                let vol = e.volume.unwrap_or(0);

                let (change_str, change_style) = if change > 0.0 {
                    (
                        format!("+{change:.2}"),
                        Style::default().fg(Color::Green),
                    )
                } else if change < 0.0 {
                    (
                        format!("{change:.2}"),
                        Style::default().fg(Color::Red),
                    )
                } else {
                    (
                        format!(" {change:.2}"),
                        Style::default().fg(Color::DarkGray),
                    )
                };

                Row::new(vec![
                    Cell::from(e.symbol().to_string())
                        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Cell::from(format!("{price:>12.2}"))
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(change_str).style(change_style),
                    Cell::from(format!("{vol:>10}"))
                        .style(Style::default().fg(Color::Gray)),
                ])
            })
            .collect();

        let table = Table::new(
            rows,
            [
                Constraint::Length(6),
                Constraint::Length(14),
                Constraint::Length(9),
                Constraint::Min(6),
            ],
        )
        .header(header)
        .column_spacing(1);

        frame.render_widget(table, inner);
    }

    // ── right panel: minimal login form ──────────────────────────────────────

    fn render_form(&self, frame: &mut Frame, area: Rect) {
        // Vertically center the form block (13 rows needed)
        let vchunks = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(13),
            Constraint::Min(0),
        ])
        .split(area);
        let form_area = vchunks[1];

        // Horizontal padding
        let hchunks = Layout::horizontal([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(form_area);
        let inner = hchunks[1];

        // Per-row allocation (total = 13)
        let c = Layout::vertical([
            Constraint::Length(1), // [0]  title
            Constraint::Length(1), // [1]  blank
            Constraint::Length(1), // [2]  blank
            Constraint::Length(1), // [3]  "Email" label
            Constraint::Length(2), // [4]  email input + underline
            Constraint::Length(1), // [5]  blank
            Constraint::Length(1), // [6]  "Password" label
            Constraint::Length(2), // [7]  password input + underline
            Constraint::Length(1), // [8]  blank
            Constraint::Length(1), // [9]  hint
            Constraint::Length(1), // [10] error
        ])
        .split(inner);

        // Title
        frame.render_widget(
            Paragraph::new("B R O K E R A G E")
                .alignment(Alignment::Center)
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            c[0],
        );

        let email_active = matches!(self.focus, Focus::Email);
        let pass_active = matches!(self.focus, Focus::Password);

        let active_style = Style::default().fg(Color::Yellow);
        let idle_style = Style::default().fg(Color::DarkGray);

        // ── Email ─────────────────────────────────────────────────────────────
        frame.render_widget(
            Paragraph::new("Email")
                .style(if email_active { active_style } else { idle_style }),
            c[3],
        );
        frame.render_widget(
            Paragraph::new(self.email.value.as_str()).block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(if email_active { active_style } else { idle_style }),
            ),
            c[4],
        );

        // ── Password ──────────────────────────────────────────────────────────
        frame.render_widget(
            Paragraph::new("Password")
                .style(if pass_active { active_style } else { idle_style }),
            c[6],
        );
        let pass_display = "•".repeat(self.password.value.len());
        frame.render_widget(
            Paragraph::new(pass_display).block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(if pass_active { active_style } else { idle_style }),
            ),
            c[7],
        );

        // ── Hint ──────────────────────────────────────────────────────────────
        frame.render_widget(
            Paragraph::new("[↵] Login   [F2] Register   [Tab] Switch")
                .alignment(Alignment::Center)
                .style(idle_style),
            c[9],
        );

        // ── Error ─────────────────────────────────────────────────────────────
        if let Some(err) = &self.error {
            frame.render_widget(
                Paragraph::new(err.as_str())
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(Color::Red)),
                c[10],
            );
        }
    }
}
