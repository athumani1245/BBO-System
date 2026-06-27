use brokerage_app::clients::ClientFormData;
use brokerage_app::orders::OrderFormData;
use brokerage_core::entities::client::Client;
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Bar, BarChart, BarGroup, Block, Borders, Cell, Gauge, LineGauge, Paragraph, Row, Table},
};
use uuid::Uuid;

use crate::market::{FetchStatus, MarketEntry, MarketState};
use crate::screens::clients::{ClientsAction, ClientsScreen};
use crate::screens::orders::{OrdersAction, OrdersScreen};

// ── menu registry ─────────────────────────────────────────────────────────────

const MENU: &[(&str, &str)] = &[
    ("◈", "Dashboard"),
    ("◉", "Clients"),
    ("◎", "Portfolio"),
    ("⇅", "Trades"),
    ("≡", "Orders"),
    ("∿", "Market"),
    ("☰", "Reports"),
    // separator before index 7
    ("⚙", "Settings"),
    ("⏻", "Logout"),
];

const MENU_LEN: usize = MENU.len();
const SEPARATOR_AT: usize = 7; // visual separator before this index
const LOGOUT_IDX: usize = 8;
const NAV_WIDTH: u16 = 22;

pub enum DashboardAction {
    Logout,
    CreateClient(Box<ClientFormData>),
    UpdateClient(Uuid, Box<ClientFormData>),
    DeleteClient(Uuid),
    SubmitOrder(Box<OrderFormData>),
    CancelOrder(Uuid),
}

pub struct DashboardScreen {
    pub selected: usize,
    pub clients_screen: ClientsScreen,
    pub orders_screen: OrdersScreen,
    market_snapshot: Vec<MarketEntry>,
    sidenav_inner: Rect,
    content_inner: Rect,
    crud_btn_rects: Vec<Rect>,
}

impl DashboardScreen {
    pub fn new() -> Self {
        Self {
            selected: 0,
            clients_screen: ClientsScreen::new(),
            orders_screen: OrdersScreen::new(),
            market_snapshot: Vec::new(),
            sidenav_inner: Rect::default(),
            content_inner: Rect::default(),
            crud_btn_rects: Vec::new(),
        }
    }

    pub fn set_clients(&mut self, clients: Vec<Client>) {
        self.orders_screen.clients = clients.clone();
        self.orders_screen.needs_clients = false;
        self.clients_screen.set_clients(clients);
    }

    pub fn on_client_saved(&mut self, client: &Client) {
        self.clients_screen.on_save_success(client);
    }

    pub fn on_client_deleted(&mut self) {
        self.clients_screen.on_delete_success();
    }

    pub fn client_error(&mut self, err: String) {
        self.clients_screen.set_error(err);
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<DashboardAction> {
        // When in clients section, delegate everything to that screen
        if self.selected == 1 {
            return self.clients_screen.handle_key(key).map(|a| match a {
                ClientsAction::Create(d) => DashboardAction::CreateClient(d),
                ClientsAction::Update(id, d) => DashboardAction::UpdateClient(id, d),
                ClientsAction::Delete(id) => DashboardAction::DeleteClient(id),
            });
        }

        // When in orders section, delegate everything to that screen
        if self.selected == 4 {
            let snap = self.market_snapshot.clone();
            return self.orders_screen.handle_key(key, &snap).map(|a| match a {
                OrdersAction::Submit(d)    => DashboardAction::SubmitOrder(d),
                OrdersAction::Cancel(id)   => DashboardAction::CancelOrder(id),
            });
        }

        // Number keys 1–8 jump directly to that menu section
        if let KeyCode::Char(c) = key.code {
            if let Some(idx) = c.to_digit(10).map(|d| d as usize) {
                let target = idx.saturating_sub(1);
                if target < MENU_LEN && target != LOGOUT_IDX {
                    self.selected = target;
                    if target == 1 { self.clients_screen.needs_load = true; }
                    if target == 4 { self.orders_screen.needs_load  = true; }
                    return None;
                }
            }
        }

        match key.code {
            KeyCode::Char('q') => return Some(DashboardAction::Logout),
            KeyCode::Up | KeyCode::Char('k') => {
                if self.selected > 0 {
                    self.selected -= 1;
                    if self.selected == 1 { self.clients_screen.needs_load = true; }
                    if self.selected == 4 { self.orders_screen.needs_load  = true; }
                }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.selected < MENU_LEN - 1 {
                    self.selected += 1;
                    if self.selected == 1 { self.clients_screen.needs_load = true; }
                    if self.selected == 4 { self.orders_screen.needs_load  = true; }
                }
            }
            KeyCode::Enter => {
                if self.selected == LOGOUT_IDX {
                    return Some(DashboardAction::Logout);
                }
            }
            _ => {}
        }
        None
    }

    pub fn render(&mut self, frame: &mut Frame, area: Rect, market: &MarketState, tick: u64) {
        // Keep a snapshot for the orders equity picker
        if !market.entries.is_empty() {
            self.market_snapshot = market.entries.clone();
        }

        let rows = Layout::vertical([
            Constraint::Length(3), // ticker banner
            Constraint::Length(3), // top nav
            Constraint::Min(0),    // body
        ])
        .split(area);

        self.render_banner(frame, rows[0], market, tick);
        self.render_topnav(frame, rows[1]);

        let body = Layout::horizontal([
            Constraint::Length(NAV_WIDTH),
            Constraint::Min(0),
        ])
        .split(rows[2]);

        self.render_sidenav(frame, body[0]);
        self.render_content(frame, body[1], market);
    }

    // ── scrolling ticker banner (same logic as login) ─────────────────────────

    fn render_banner(&self, frame: &mut Frame, area: Rect, market: &MarketState, tick: u64) {
        let block = Block::default()
            .borders(Borders::TOP | Borders::BOTTOM)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(Span::styled(
                " Market Ticker ",
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        if market.entries.is_empty() {
            frame.render_widget(
                Paragraph::new(match market.status {
                    FetchStatus::Loading => "Fetching market data…",
                    FetchStatus::Error => "Market data unavailable",
                    FetchStatus::Live => "No data",
                })
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::DarkGray)),
                inner,
            );
            return;
        }

        let (line, single_width) = build_ticker_line(&market.entries);
        let offset = if single_width > 0 {
            ((tick / 2) % single_width as u64) as u16
        } else {
            0
        };
        frame.render_widget(Paragraph::new(line).scroll((0, offset)), inner);
    }

    // ── top nav ───────────────────────────────────────────────────────────────

    fn render_topnav(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(Color::DarkGray));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let section_label = MENU[self.selected.min(MENU_LEN - 1)].1;

        let breadcrumb = Line::from(vec![
            Span::raw("  "),
            Span::styled("◈ ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            Span::styled("Brokerage", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled("  /  ", Style::default().fg(Color::DarkGray)),
            Span::styled(section_label, Style::default().fg(Color::Cyan)),
        ]);

        if self.selected == 4 {
            // Orders section: render order action buttons
            const BTNS: &[&str] = &["[ + New Order ]", "[ ↺ Refresh ]", "[ ✕ Cancel ]"];
            let btn_widths: Vec<u16> = BTNS.iter().map(|s| s.chars().count() as u16).collect();
            let btn_bar_w: u16 = btn_widths.iter().sum::<u16>() + (BTNS.len() as u16 - 1) * 2;
            let right = "  ◉ trader    [q] Quit  ";
            let right_w = right.chars().count() as u16;
            let cols = Layout::horizontal([
                Constraint::Min(0),
                Constraint::Length(btn_bar_w),
                Constraint::Length(right_w),
            ])
            .split(inner);
            frame.render_widget(Paragraph::new(breadcrumb), cols[0]);
            let mut btn_constraints: Vec<Constraint> = Vec::new();
            for (i, &w) in btn_widths.iter().enumerate() {
                btn_constraints.push(Constraint::Length(w));
                if i + 1 < BTNS.len() { btn_constraints.push(Constraint::Length(2)); }
            }
            let btn_cells = Layout::horizontal(btn_constraints).split(cols[1]);
            self.crud_btn_rects.clear();
            for (i, &label) in BTNS.iter().enumerate() {
                let cell = btn_cells[i * 2];
                self.crud_btn_rects.push(Rect { height: 1, ..cell });
                frame.render_widget(
                    Paragraph::new(label)
                        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Rect { height: 1, ..cell },
                );
            }
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("  ◉ trader", Style::default().fg(Color::Yellow)),
                    Span::styled("    [q] Quit  ", Style::default().fg(Color::DarkGray)),
                ])),
                cols[2],
            );
        } else if self.selected == 1 {
            // Clients section: render CRUD action buttons in the topnav
            const BTNS: &[&str] = &["[ + New ]", "[ Edit ]", "[ Delete ]", "[ ↺ Refresh ]"];
            let btn_widths: Vec<u16> = BTNS.iter().map(|s| s.chars().count() as u16).collect();
            let btn_bar_w: u16 =
                btn_widths.iter().sum::<u16>() + (BTNS.len() as u16 - 1) * 2;

            let right = "  ◉ trader    [q] Quit  ";
            let right_w = right.chars().count() as u16;

            let cols = Layout::horizontal([
                Constraint::Min(0),
                Constraint::Length(btn_bar_w),
                Constraint::Length(right_w),
            ])
            .split(inner);

            frame.render_widget(Paragraph::new(breadcrumb), cols[0]);

            // Build per-button sub-columns: [btn0, gap, btn1, gap, btn2, gap, btn3]
            let mut btn_constraints: Vec<Constraint> = Vec::new();
            for (i, &w) in btn_widths.iter().enumerate() {
                btn_constraints.push(Constraint::Length(w));
                if i + 1 < BTNS.len() {
                    btn_constraints.push(Constraint::Length(2));
                }
            }
            let btn_cells = Layout::horizontal(btn_constraints).split(cols[1]);

            self.crud_btn_rects.clear();
            for (i, &label) in BTNS.iter().enumerate() {
                let cell = btn_cells[i * 2];
                let btn_rect = Rect { height: 1, ..cell };
                self.crud_btn_rects.push(btn_rect);
                frame.render_widget(
                    Paragraph::new(label).style(
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                    btn_rect,
                );
            }

            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("  ◉ trader", Style::default().fg(Color::Yellow)),
                    Span::styled("    [q] Quit  ", Style::default().fg(Color::DarkGray)),
                ])),
                cols[2],
            );
        } else {
            self.crud_btn_rects.clear();

            let right = "  ◉ trader    [↑↓/jk] Nav    [↵] Select    [q] Quit  ";
            let right_w = right.chars().count() as u16;

            let halves = Layout::horizontal([
                Constraint::Min(0),
                Constraint::Length(right_w),
            ])
            .split(inner);

            frame.render_widget(Paragraph::new(breadcrumb), halves[0]);

            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("  ◉ trader", Style::default().fg(Color::Yellow)),
                    Span::styled(
                        "    [↑↓/jk] Nav    [↵] Select    [q] Quit  ",
                        Style::default().fg(Color::DarkGray),
                    ),
                ])),
                halves[1],
            );
        }
    }

    // ── side navigation ───────────────────────────────────────────────────────

    fn render_sidenav(&mut self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::RIGHT)
            .border_style(Style::default().fg(Color::DarkGray));
        let inner = block.inner(area);
        self.sidenav_inner = inner;
        frame.render_widget(block, area);

        // Build row constraints dynamically:
        //   1  top padding
        //   1  brand
        //   1  separator
        //   7  items 0-6
        //   1  separator
        //   2  items 7-8
        //   0+ remainder
        let mut constraints: Vec<Constraint> = vec![
            Constraint::Length(1), // padding
            Constraint::Length(1), // brand
            Constraint::Length(1), // sep
        ];
        for _ in 0..SEPARATOR_AT {
            constraints.push(Constraint::Length(1));
        }
        constraints.push(Constraint::Length(1)); // sep
        for _ in SEPARATOR_AT..MENU_LEN {
            constraints.push(Constraint::Length(1));
        }
        constraints.push(Constraint::Min(0));

        let c = Layout::vertical(constraints).split(inner);

        // Brand
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ◈ ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::styled("BROKERAGE", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            ])),
            c[1],
        );

        let sep_line = "─".repeat(inner.width.saturating_sub(1) as usize);

        // First separator
        frame.render_widget(
            Paragraph::new(Span::styled(sep_line.as_str(), Style::default().fg(Color::DarkGray))),
            c[2],
        );

        // Items 0 to SEPARATOR_AT-1
        for i in 0..SEPARATOR_AT {
            self.render_menu_item(frame, c[3 + i], i);
        }

        // Second separator
        frame.render_widget(
            Paragraph::new(Span::styled(sep_line.as_str(), Style::default().fg(Color::DarkGray))),
            c[3 + SEPARATOR_AT],
        );

        // Items SEPARATOR_AT..MENU_LEN
        for i in SEPARATOR_AT..MENU_LEN {
            self.render_menu_item(frame, c[4 + i], i);
        }
    }

    fn render_menu_item(&self, frame: &mut Frame, area: Rect, idx: usize) {
        let (icon, label) = MENU[idx];
        let active = self.selected == idx;
        let is_logout = idx == LOGOUT_IDX;

        let (prefix, text_color) = if active {
            let color = if is_logout { Color::Red } else { Color::Yellow };
            (" ▸ ", color)
        } else {
            let color = if is_logout { Color::DarkGray } else { Color::Gray };
            ("   ", color)
        };

        let style = if active {
            Style::default().fg(text_color).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(text_color)
        };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw(prefix),
                Span::styled(icon, style.fg(if active { text_color } else { Color::DarkGray })),
                Span::raw(" "),
                Span::styled(label, style),
            ])),
            area,
        );
    }

    // ── content dispatcher ────────────────────────────────────────────────────

    fn render_content(&mut self, frame: &mut Frame, area: Rect, market: &MarketState) {
        // 1-row top + 2-col side padding
        let vpad = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(area);
        let pad = Layout::horizontal([
            Constraint::Length(2),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .split(vpad[1]);
        let inner = pad[1];
        self.content_inner = inner;

        let snap = self.market_snapshot.clone();
        match self.selected {
            0 => self.render_overview(frame, inner),
            1 => self.clients_screen.render(frame, inner),
            2 => self.render_portfolio(frame, inner),
            3 => self.render_trades(frame, inner),
            4 => self.orders_screen.render(frame, inner, &snap),
            5 => self.render_market(frame, inner, market),
            6 => self.render_reports(frame, inner),
            7 => self.render_settings(frame, inner),
            _ => {}
        }
    }

    // ── section: Dashboard overview ───────────────────────────────────────────

    fn render_overview(&self, frame: &mut Frame, area: Rect) {
        let rows = Layout::vertical([
            Constraint::Length(1), // section title
            Constraint::Length(1), // gap
            Constraint::Length(5), // stat cards row 1
            Constraint::Length(1), // gap
            Constraint::Length(5), // stat cards row 2
            Constraint::Length(1), // gap
            Constraint::Min(0),    // recent activity
        ])
        .split(area);

        section_title(frame, rows[0], "Overview");

        // Stat cards — two per row
        let row1 = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Length(2),
            Constraint::Percentage(50),
        ])
        .split(rows[2]);
        let row2 = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Length(2),
            Constraint::Percentage(50),
        ])
        .split(rows[4]);

        stat_card(frame, row1[0], "Portfolio Value", "TZS 4,250,000", Color::Cyan);
        stat_card(frame, row1[2], "Today's P&L", "▲  +TZS 45,200  (+1.08%)", Color::Green);
        stat_card(frame, row2[0], "Active Orders", "12", Color::Yellow);
        stat_card(frame, row2[2], "Cash Balance", "TZS 850,000", Color::White);

        // Recent activity table
        section_title(frame, rows[6], "Recent Activity");
        let activity_rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(rows[6]);

        let header = Row::new(vec![
            styled_cell("TIME", Color::Cyan),
            styled_cell("SYMBOL", Color::Cyan),
            styled_cell("TYPE", Color::Cyan),
            styled_cell("QTY", Color::Cyan),
            styled_cell("PRICE (TZS)", Color::Cyan),
            styled_cell("STATUS", Color::Cyan),
        ])
        .bottom_margin(1);

        let data: &[(&str, &str, &str, &str, &str, &str)] = &[
            ("09:32", "CRDB", "BUY",  "500",  "640.00",   "Filled"),
            ("09:45", "NMB",  "SELL", "200",  "5,600.00", "Filled"),
            ("10:01", "TBL",  "BUY",  "1000", "9,800.00", "Pending"),
            ("10:22", "TOL",  "BUY",  "300",  "620.00",   "Filled"),
            ("11:05", "DCB",  "SELL", "150",  "290.00",   "Cancelled"),
        ];

        let activity = data.iter().map(|(t, sym, ty, qty, price, status)| {
            let type_color = if *ty == "BUY" { Color::Green } else { Color::Red };
            let status_color = match *status {
                "Filled" => Color::Green,
                "Pending" => Color::Yellow,
                _ => Color::DarkGray,
            };
            Row::new(vec![
                Cell::from(*t).style(Style::default().fg(Color::DarkGray)),
                Cell::from(*sym).style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Cell::from(*ty).style(Style::default().fg(type_color).add_modifier(Modifier::BOLD)),
                Cell::from(*qty).style(Style::default().fg(Color::Gray)),
                Cell::from(*price).style(Style::default().fg(Color::Gray)),
                Cell::from(*status).style(Style::default().fg(status_color)),
            ])
        })
        .collect::<Vec<_>>();

        frame.render_widget(
            Table::new(activity, [
                Constraint::Length(6),
                Constraint::Length(8),
                Constraint::Length(6),
                Constraint::Length(6),
                Constraint::Length(13),
                Constraint::Min(10),
            ])
            .header(header)
            .column_spacing(1),
            activity_rows[1],
        );
    }

    // ── section: Portfolio ────────────────────────────────────────────────────

    fn render_portfolio(&self, frame: &mut Frame, area: Rect) {
        section_title(frame, first_row(area), "Portfolio  ·  TZS 4,250,000 total");

        let header = Row::new(vec![
            styled_cell("SYMBOL",      Color::Cyan),
            styled_cell("COMPANY",     Color::Cyan),
            styled_cell("SHARES",      Color::Cyan),
            styled_cell("AVG BUY",     Color::Cyan),
            styled_cell("CURRENT",     Color::Cyan),
            styled_cell("P&L (TZS)",   Color::Cyan),
            styled_cell("P&L %",       Color::Cyan),
        ])
        .bottom_margin(1);

        let rows: Vec<Row> = vec![
            ("CRDB", "CRDB Bank Ltd",      "500",  "610.00",   "640.00",  "+15,000",  "+4.92%",  true),
            ("NMB",  "NMB Bank PLC",       "200",  "5,550.00", "5,600.00","+10,000",  "+0.90%",  true),
            ("TBL",  "Tanzania Breweries", "1000", "9,900.00", "9,800.00","-100,000", "-1.01%",  false),
            ("TOL",  "TOL Gases Ltd",      "300",  "590.00",   "620.00",  "+9,000",   "+5.08%",  true),
            ("DCB",  "DCB Commercial",     "150",  "300.00",   "290.00",  "-1,500",   "-3.33%",  false),
        ]
        .into_iter()
        .map(|(sym, co, shares, avg, cur, pl, plp, up)| {
            let c = if up { Color::Green } else { Color::Red };
            Row::new(vec![
                Cell::from(sym).style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Cell::from(co).style(Style::default().fg(Color::Gray)),
                Cell::from(shares).style(Style::default().fg(Color::Gray)),
                Cell::from(avg).style(Style::default().fg(Color::Gray)),
                Cell::from(cur).style(Style::default().fg(Color::White)),
                Cell::from(pl).style(Style::default().fg(c).add_modifier(Modifier::BOLD)),
                Cell::from(plp).style(Style::default().fg(c)),
            ])
        })
        .collect();

        frame.render_widget(
            Table::new(rows, [
                Constraint::Length(6),
                Constraint::Min(20),
                Constraint::Length(8),
                Constraint::Length(10),
                Constraint::Length(10),
                Constraint::Length(12),
                Constraint::Length(8),
            ])
            .header(header)
            .column_spacing(1),
            body_below(area),
        );
    }

    // ── section: Trades ───────────────────────────────────────────────────────

    fn render_trades(&self, frame: &mut Frame, area: Rect) {
        section_title(frame, first_row(area), "Trade History");

        let header = Row::new(vec![
            styled_cell("DATE",         Color::Cyan),
            styled_cell("TIME",         Color::Cyan),
            styled_cell("SYMBOL",       Color::Cyan),
            styled_cell("TYPE",         Color::Cyan),
            styled_cell("QTY",          Color::Cyan),
            styled_cell("PRICE (TZS)",  Color::Cyan),
            styled_cell("TOTAL (TZS)",  Color::Cyan),
            styled_cell("STATUS",       Color::Cyan),
        ])
        .bottom_margin(1);

        let rows: Vec<Row> = vec![
            ("2026-06-26", "09:32", "CRDB", "BUY",  "500",  "640.00",   "320,000",   "Filled"),
            ("2026-06-26", "09:45", "NMB",  "SELL", "200",  "5,600.00", "1,120,000", "Filled"),
            ("2026-06-26", "10:01", "TBL",  "BUY",  "1000", "9,800.00", "9,800,000", "Pending"),
            ("2026-06-25", "14:20", "TOL",  "BUY",  "300",  "620.00",   "186,000",   "Filled"),
            ("2026-06-25", "11:05", "DCB",  "SELL", "150",  "290.00",   "43,500",    "Cancelled"),
            ("2026-06-24", "10:00", "CRDB", "BUY",  "200",  "630.00",   "126,000",   "Filled"),
        ]
        .into_iter()
        .map(|(date, time, sym, ty, qty, price, total, status)| {
            let tc = if ty == "BUY" { Color::Green } else { Color::Red };
            let sc = match status {
                "Filled" => Color::Green,
                "Pending" => Color::Yellow,
                _ => Color::DarkGray,
            };
            Row::new(vec![
                Cell::from(date).style(Style::default().fg(Color::DarkGray)),
                Cell::from(time).style(Style::default().fg(Color::DarkGray)),
                Cell::from(sym).style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Cell::from(ty).style(Style::default().fg(tc).add_modifier(Modifier::BOLD)),
                Cell::from(qty).style(Style::default().fg(Color::Gray)),
                Cell::from(price).style(Style::default().fg(Color::Gray)),
                Cell::from(total).style(Style::default().fg(Color::White)),
                Cell::from(status).style(Style::default().fg(sc)),
            ])
        })
        .collect();

        frame.render_widget(
            Table::new(rows, [
                Constraint::Length(12),
                Constraint::Length(6),
                Constraint::Length(7),
                Constraint::Length(5),
                Constraint::Length(6),
                Constraint::Length(12),
                Constraint::Length(13),
                Constraint::Min(10),
            ])
            .header(header)
            .column_spacing(1),
            body_below(area),
        );
    }

    // ── section: Orders ───────────────────────────────────────────────────────

    // ── section: Market (live DSE data) ───────────────────────────────────────

    fn render_market(&self, frame: &mut Frame, area: Rect, market: &MarketState) {
        if market.entries.is_empty() {
            let (msg, color) = match market.status {
                FetchStatus::Loading => ("Connecting to DSE exchange…", Color::Yellow),
                FetchStatus::Error   => ("Market data unavailable — check network connection", Color::Red),
                FetchStatus::Live    => ("No securities data received from DSE", Color::DarkGray),
            };
            mkt_title_bar(frame, first_row(area), &market.status);
            frame.render_widget(
                Paragraph::new(msg).alignment(Alignment::Center)
                    .style(Style::default().fg(color)),
                body_below(area),
            );
            return;
        }

        // ── derive analytics ────────────────────────────────────────────────
        let entries = &market.entries;
        let total = entries.len();

        let advancing = entries.iter().filter(|e| e.change.unwrap_or(0.0) > 0.0).count();
        let declining = entries.iter().filter(|e| e.change.unwrap_or(0.0) < 0.0).count();
        let unchanged = total.saturating_sub(advancing + declining);
        let total_vol: i64 = entries.iter().map(|e| e.volume.unwrap_or(0)).sum();

        let mut by_chg: Vec<&MarketEntry> = entries.iter().collect();
        by_chg.sort_by(|a, b| {
            let av = a.change.unwrap_or(f64::NEG_INFINITY);
            let bv = b.change.unwrap_or(f64::NEG_INFINITY);
            bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
        });
        let gainers: Vec<&MarketEntry> = by_chg.iter().take(5).copied().collect();
        let losers:  Vec<&MarketEntry> = by_chg.iter().rev().take(5).copied().collect();

        let mut by_vol: Vec<&MarketEntry> = entries.iter().collect();
        by_vol.sort_by(|a, b| b.volume.unwrap_or(0).cmp(&a.volume.unwrap_or(0)));
        let top_vol: Vec<&MarketEntry> = by_vol.iter().take(6).copied().collect();

        // ── page layout ─────────────────────────────────────────────────────
        let rows = Layout::vertical([
            Constraint::Length(1),  // title bar
            Constraint::Length(1),  // sep
            Constraint::Length(5),  // stat cards
            Constraint::Length(1),  // sep
            Constraint::Length(11), // gainers | losers | breadth
            Constraint::Length(1),  // sep
            Constraint::Length(8),  // volume bar chart
            Constraint::Length(1),  // sep
            Constraint::Min(0),     // full securities table
        ])
        .split(area);

        mkt_title_bar(frame, rows[0], &market.status);
        mkt_rule(frame, rows[1]);
        mkt_stat_cards(frame, rows[2], advancing, declining, unchanged, total_vol, total);
        mkt_rule(frame, rows[3]);
        mkt_analytics_row(frame, rows[4], &gainers, &losers, advancing, declining, unchanged, total);
        mkt_rule(frame, rows[5]);
        mkt_volume_chart(frame, rows[6], &top_vol);
        mkt_rule(frame, rows[7]);
        mkt_securities_table(frame, rows[8], entries);
    }

    // ── section: Reports ──────────────────────────────────────────────────────

    fn render_reports(&self, frame: &mut Frame, area: Rect) {
        section_title(frame, first_row(area), "Reports");

        let reports = [
            ("Portfolio Statement",  "Full breakdown of holdings and valuations"),
            ("Trade Confirmation",   "PDF confirmations for executed trades"),
            ("P&L Summary",          "Profit & loss by period and security"),
            ("Client Activity",      "Per-client transaction and balance report"),
            ("Market Summary",       "Daily DSE market statistics"),
            ("Tax Report",           "Capital gains summary for tax filing"),
            ("Dividend Report",      "Dividend income received per security"),
        ];

        let rows: Vec<Row> = reports
            .iter()
            .enumerate()
            .map(|(i, (name, desc))| {
                Row::new(vec![
                    Cell::from(format!("{}", i + 1))
                        .style(Style::default().fg(Color::DarkGray)),
                    Cell::from(*name)
                        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Cell::from(*desc)
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from("[↵] Generate")
                        .style(Style::default().fg(Color::DarkGray)),
                ])
            })
            .collect();

        let header = Row::new(vec![
            styled_cell("#",           Color::Cyan),
            styled_cell("REPORT",      Color::Cyan),
            styled_cell("DESCRIPTION", Color::Cyan),
            styled_cell("ACTION",      Color::Cyan),
        ])
        .bottom_margin(1);

        frame.render_widget(
            Table::new(rows, [
                Constraint::Length(3),
                Constraint::Length(22),
                Constraint::Min(30),
                Constraint::Length(14),
            ])
            .header(header)
            .column_spacing(1),
            body_below(area),
        );
    }

    // ── section: Settings ─────────────────────────────────────────────────────

    fn render_settings(&self, frame: &mut Frame, area: Rect) {
        section_title(frame, first_row(area), "Settings");

        let items: &[(&str, &str, &str)] = &[
            ("Account",   "Username",           "trader"),
            ("Account",   "Email",              "trader@brokerage.co.tz"),
            ("Account",   "Role",               "Trader"),
            ("Security",  "2FA",                "Disabled"),
            ("Security",  "Session Timeout",    "30 minutes"),
            ("Display",   "Theme",              "Dark (default)"),
            ("Display",   "Date Format",        "YYYY-MM-DD"),
            ("Market",    "Default Exchange",   "DSE — Dar es Salaam"),
            ("Market",    "Refresh Interval",   "60 seconds"),
            ("Market",    "Price Currency",     "TZS"),
        ];

        let header = Row::new(vec![
            styled_cell("CATEGORY", Color::Cyan),
            styled_cell("SETTING",  Color::Cyan),
            styled_cell("VALUE",    Color::Cyan),
        ])
        .bottom_margin(1);

        let rows: Vec<Row> = items
            .iter()
            .map(|(cat, key, val)| {
                Row::new(vec![
                    Cell::from(*cat).style(Style::default().fg(Color::DarkGray)),
                    Cell::from(*key).style(Style::default().fg(Color::Gray)),
                    Cell::from(*val).style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                ])
            })
            .collect();

        frame.render_widget(
            Table::new(rows, [
                Constraint::Length(10),
                Constraint::Length(20),
                Constraint::Min(20),
            ])
            .header(header)
            .column_spacing(2),
            body_below(area),
        );
    }

    // ── mouse handling ────────────────────────────────────────────────────────

    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> Option<DashboardAction> {
        let col = mouse.column;
        let row = mouse.row;

        // Scroll events always go to the active screen
        match mouse.kind {
            MouseEventKind::ScrollDown | MouseEventKind::ScrollUp => {
                if self.selected == 1 { return self.delegate_clients(mouse); }
                return None;
            }
            _ => {}
        }

        if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
            // Topnav action buttons
            if let Some(btn) = self.crud_btn_at(col, row) {
                match self.selected {
                    1 => match btn {
                        0 => self.clients_screen.start_new(),
                        1 => self.clients_screen.start_edit(),
                        2 => self.clients_screen.start_delete(),
                        3 => self.clients_screen.request_refresh(),
                        _ => {}
                    },
                    4 => match btn {
                        0 => self.orders_screen.start_new(),
                        1 => { self.orders_screen.needs_load = true; }
                        _ => {}
                    },
                    _ => {}
                }
                return None;
            }

            // Sidenav click
            if let Some(idx) = self.sidenav_item_at(col, row) {
                if idx == LOGOUT_IDX {
                    return Some(DashboardAction::Logout);
                }
                let was_same = idx == self.selected;
                self.selected = idx;
                if idx == 1 && !was_same { self.clients_screen.needs_load = true; }
                if idx == 4 && !was_same { self.orders_screen.needs_load  = true; }
                return None;
            }

            // Content area click
            if hit(self.content_inner, col, row) {
                if self.selected == 1 { return self.delegate_clients(mouse); }
            }
        }

        None
    }

    fn delegate_clients(&mut self, mouse: MouseEvent) -> Option<DashboardAction> {
        self.clients_screen.handle_mouse(mouse).map(|a| match a {
            ClientsAction::Create(d) => DashboardAction::CreateClient(d),
            ClientsAction::Update(id, d) => DashboardAction::UpdateClient(id, d),
            ClientsAction::Delete(id) => DashboardAction::DeleteClient(id),
        })
    }

    fn crud_btn_at(&self, col: u16, row: u16) -> Option<usize> {
        self.crud_btn_rects.iter().position(|r| hit(*r, col, row))
    }

    fn sidenav_item_at(&self, col: u16, row: u16) -> Option<usize> {
        let a = self.sidenav_inner;
        if a.width == 0 || col < a.x || col >= a.x + a.width { return None; }
        let r = row.checked_sub(a.y)? as usize;
        // Layout within inner: [0]=padding, [1]=brand, [2]=sep,
        // [3..3+SEP_AT]=items 0..SEP_AT, [3+SEP_AT]=sep2,
        // [4+SEP_AT..4+MENU_LEN-1]=items SEP_AT..MENU_LEN
        if r >= 3 && r < 3 + SEPARATOR_AT {
            return Some(r - 3);
        }
        let after = 4 + SEPARATOR_AT;
        if r >= after && r < after + (MENU_LEN - SEPARATOR_AT) {
            return Some(SEPARATOR_AT + (r - after));
        }
        None
    }
}

// ── layout helpers ────────────────────────────────────────────────────────────

fn hit(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0 && rect.height > 0
        && col >= rect.x && col < rect.x + rect.width
        && row >= rect.y && row < rect.y + rect.height
}

fn first_row(area: Rect) -> Rect {
    Layout::vertical([Constraint::Length(1), Constraint::Min(0)])
        .split(area)[0]
}

fn body_below(area: Rect) -> Rect {
    Layout::vertical([Constraint::Length(2), Constraint::Min(0)])
        .split(area)[1]
}

fn section_title(frame: &mut Frame, area: Rect, title: &str) {
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(title, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(
                "  ─────────────────────────────────────────",
                Style::default().fg(Color::DarkGray),
            ),
        ])),
        area,
    );
}

fn stat_card(frame: &mut Frame, area: Rect, title: &str, value: &str, color: Color) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(Color::DarkGray),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mid = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .split(inner);

    frame.render_widget(
        Paragraph::new(value)
            .alignment(Alignment::Center)
            .style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
        mid[1],
    );
}

fn styled_cell(label: &'static str, color: Color) -> Cell<'static> {
    Cell::from(label).style(Style::default().fg(color).add_modifier(Modifier::BOLD))
}

// ── market analytics helpers ──────────────────────────────────────────────────

fn mkt_title_bar(frame: &mut Frame, area: Rect, status: &FetchStatus) {
    let (badge, badge_color) = match status {
        FetchStatus::Live    => ("● LIVE",       Color::Green),
        FetchStatus::Loading => ("○ CONNECTING", Color::Yellow),
        FetchStatus::Error   => ("✗ OFFLINE",    Color::Red),
    };
    let badge_w = badge.chars().count() as u16 + 2;
    let halves = Layout::horizontal([Constraint::Min(0), Constraint::Length(badge_w)])
        .split(area);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("DSE", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(" Market Analytics", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            Span::styled(
                "  ─── Dar es Salaam Stock Exchange",
                Style::default().fg(Color::DarkGray),
            ),
        ])),
        halves[0],
    );
    frame.render_widget(
        Paragraph::new(Span::styled(badge, Style::default().fg(badge_color).add_modifier(Modifier::BOLD))),
        halves[1],
    );
}

fn mkt_rule(frame: &mut Frame, area: Rect) {
    frame.render_widget(
        Paragraph::new("─".repeat(300)).style(Style::default().fg(Color::DarkGray)),
        area,
    );
}

fn mkt_stat_cards(
    frame: &mut Frame, area: Rect,
    advancing: usize, declining: usize, unchanged: usize,
    total_vol: i64, total: usize,
) {
    let cols = Layout::horizontal([
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
        Constraint::Percentage(25),
    ])
    .split(area);

    let safe_pct = |n: usize| if total > 0 { n as f64 / total as f64 * 100.0 } else { 0.0 };

    mkt_card(frame, cols[0], "ADVANCING",
        &format!("{}  ▲", advancing),
        &format!("{:.0}% of {} securities", safe_pct(advancing), total),
        Color::Green);
    mkt_card(frame, cols[1], "DECLINING",
        &format!("{}  ▼", declining),
        &format!("{:.0}% of {} securities", safe_pct(declining), total),
        Color::Red);
    mkt_card(frame, cols[2], "UNCHANGED",
        &format!("{}  ━", unchanged),
        &format!("{:.0}% of {} securities", safe_pct(unchanged), total),
        Color::DarkGray);
    mkt_card(frame, cols[3], "TOTAL VOLUME",
        &mkt_fmt_vol(total_vol),
        "Total shares traded today",
        Color::Cyan);
}

fn mkt_card(frame: &mut Frame, area: Rect, title: &str, value: &str, subtitle: &str, color: Color) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(
            format!(" {} ", title),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .split(inner);

    frame.render_widget(
        Paragraph::new(value)
            .alignment(Alignment::Center)
            .style(Style::default().fg(color).add_modifier(Modifier::BOLD)),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(subtitle)
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::DarkGray)),
        rows[2],
    );
}

fn mkt_analytics_row(
    frame: &mut Frame, area: Rect,
    gainers: &[&MarketEntry], losers: &[&MarketEntry],
    advancing: usize, declining: usize, unchanged: usize, total: usize,
) {
    let cols = Layout::horizontal([
        Constraint::Percentage(35),
        Constraint::Percentage(35),
        Constraint::Percentage(30),
    ])
    .split(area);

    mkt_movers_panel(frame, cols[0], gainers, true);
    mkt_movers_panel(frame, cols[1], losers, false);
    mkt_breadth_panel(frame, cols[2], advancing, declining, unchanged, total);
}

fn mkt_movers_panel(frame: &mut Frame, area: Rect, entries: &[&MarketEntry], is_gainer: bool) {
    let (title, border_color, bar_color) = if is_gainer {
        (" ▲  Top Gainers ", Color::Green, Color::Green)
    } else {
        (" ▼  Top Losers  ", Color::Red, Color::Red)
    };

    let block = Block::default()
        .title(Span::styled(title, Style::default().fg(border_color).add_modifier(Modifier::BOLD)))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Header
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  SYMBOL", Style::default().fg(Color::DarkGray)),
            Span::styled("      PRICE", Style::default().fg(Color::DarkGray)),
            Span::styled("    CHANGE %", Style::default().fg(Color::DarkGray)),
        ])),
        Rect { height: 1, ..inner },
    );

    let max_chg = entries.iter()
        .map(|e| e.change.unwrap_or(0.0).abs())
        .fold(0.01f64, f64::max);
    // bar fills area after symbol(8) + price(12) + change(10) + padding(4) = 34 chars
    let bar_w = (inner.width as i32 - 34).max(2) as usize;

    for (i, e) in entries.iter().enumerate() {
        let label_y = inner.y + 1 + i as u16 * 2;
        let bar_y   = label_y + 1;
        if bar_y >= inner.y + inner.height { break; }

        let price = e.market_price.unwrap_or(0.0);
        let chg   = e.change.unwrap_or(0.0);
        let sym   = e.symbol();
        let sign  = if chg >= 0.0 { "+" } else { "" };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("  {:6}", sym),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(format!("  {:>10.2}", price),
                    Style::default().fg(Color::Gray)),
                Span::styled(format!("  {}{:.2}%", sign, chg),
                    Style::default().fg(bar_color).add_modifier(Modifier::BOLD)),
            ])),
            Rect { x: inner.x, y: label_y, width: inner.width, height: 1 },
        );

        let filled = ((chg.abs() / max_chg) * bar_w as f64).round() as usize;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled("█".repeat(filled), Style::default().fg(bar_color)),
            ])),
            Rect { x: inner.x, y: bar_y, width: inner.width, height: 1 },
        );
    }
}

fn mkt_breadth_panel(
    frame: &mut Frame, area: Rect,
    advancing: usize, declining: usize, unchanged: usize, total: usize,
) {
    let block = Block::default()
        .title(Span::styled(
            " ◉  Market Breadth ",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let safe = |n: usize| if total > 0 { (n as f64 / total as f64).clamp(0.0, 1.0) } else { 0.0 };
    let adv_r = safe(advancing);
    let dec_r = safe(declining);
    let unc_r = safe(unchanged);

    let rows = Layout::vertical([
        Constraint::Length(1), // A/D ratio label
        Constraint::Length(1), // combined gauge
        Constraint::Length(1), // spacer
        Constraint::Length(1), // advancing line
        Constraint::Length(1), // declining line
        Constraint::Length(1), // unchanged line
        Constraint::Min(0),    // push down
        Constraint::Length(1), // sentiment badge
    ])
    .split(inner);

    // A/D ratio header
    frame.render_widget(
        Paragraph::new(format!(
            "  A/D Ratio  {}/{}  ({} flat)",
            advancing, declining, unchanged
        ))
        .style(Style::default().fg(Color::DarkGray)),
        rows[0],
    );

    // Combined advancing/declining gauge (green = adv, red bg = dec)
    frame.render_widget(
        Gauge::default()
            .gauge_style(Style::default().fg(Color::Green).bg(Color::Red))
            .ratio(adv_r)
            .label(format!(
                " {}% ADV  /  {}% DEC ",
                (adv_r * 100.0).round() as u32,
                (dec_r * 100.0).round() as u32
            )),
        rows[1],
    );

    // Individual line gauges
    frame.render_widget(
        LineGauge::default()
            .filled_style(Style::default().fg(Color::Green))
            .unfilled_style(Style::default().fg(Color::DarkGray))
            .ratio(adv_r)
            .label(format!("  ▲ Advancing {:>3}", advancing)),
        rows[3],
    );
    frame.render_widget(
        LineGauge::default()
            .filled_style(Style::default().fg(Color::Red))
            .unfilled_style(Style::default().fg(Color::DarkGray))
            .ratio(dec_r)
            .label(format!("  ▼ Declining {:>3}", declining)),
        rows[4],
    );
    frame.render_widget(
        LineGauge::default()
            .filled_style(Style::default().fg(Color::DarkGray))
            .unfilled_style(Style::default().fg(Color::DarkGray))
            .ratio(unc_r)
            .label(format!("  ━ Unchanged {:>3}", unchanged)),
        rows[5],
    );

    // Sentiment badge
    let (sentiment, s_color) = if adv_r > 0.6 {
        ("  BULLISH MARKET  ", Color::Green)
    } else if dec_r > 0.6 {
        ("  BEARISH MARKET  ", Color::Red)
    } else if adv_r > dec_r {
        ("  SLIGHTLY BULLISH", Color::Green)
    } else if dec_r > adv_r {
        ("  SLIGHTLY BEARISH", Color::Red)
    } else {
        ("  NEUTRAL MARKET  ", Color::Yellow)
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            sentiment,
            Style::default().fg(s_color).add_modifier(Modifier::BOLD),
        )),
        rows[7],
    );
}

fn mkt_volume_chart(frame: &mut Frame, area: Rect, entries: &[&MarketEntry]) {
    if entries.is_empty() { return; }

    let bars: Vec<Bar<'static>> = entries
        .iter()
        .map(|e| {
            let vol = e.volume.unwrap_or(0) as u64;
            Bar::default()
                .value(vol)
                .label(Line::from(format!("{:6}", e.symbol())))
                .text_value(mkt_fmt_vol(e.volume.unwrap_or(0)))
                .style(Style::default().fg(Color::Cyan))
                .value_style(
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )
        })
        .collect();

    let group = BarGroup::default().bars(&bars);

    frame.render_widget(
        BarChart::default()
            .block(
                Block::default()
                    .title(Span::styled(
                        " Most Active  —  Volume Traded Today (shares) ",
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray)),
            )
            .direction(Direction::Horizontal)
            .bar_width(1)
            .bar_gap(0)
            .bar_style(Style::default().fg(Color::Cyan))
            .value_style(Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD))
            .label_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD))
            .data(group),
        area,
    );
}

fn mkt_securities_table(frame: &mut Frame, area: Rect, entries: &[MarketEntry]) {
    let block = Block::default()
        .title(Span::styled(
            " All Securities  —  DSE Live Prices ",
            Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let header = Row::new(vec![
        styled_cell("SYMBOL",      Color::Cyan),
        styled_cell("COMPANY",     Color::Cyan),
        styled_cell("PRICE (TZS)", Color::Cyan),
        styled_cell("CHG %",       Color::Cyan),
        styled_cell("HIGH",        Color::Cyan),
        styled_cell("LOW",         Color::Cyan),
        styled_cell("SPREAD",      Color::Cyan),
        styled_cell("VOLUME",      Color::Cyan),
    ])
    .bottom_margin(1);

    let table_rows: Vec<Row> = entries
        .iter()
        .map(|e| {
            let price  = e.market_price.unwrap_or(0.0);
            let change = e.change.unwrap_or(0.0);
            let high   = e.high.unwrap_or(0.0);
            let low    = e.low.unwrap_or(0.0);
            let spread = high - low;
            let vol    = e.volume.unwrap_or(0);

            let (chg_str, cc) = if change > 0.0 {
                (format!("▲ +{:.2}%", change), Color::Green)
            } else if change < 0.0 {
                (format!("▼ {:.2}%", change), Color::Red)
            } else {
                (format!("━  {:.2}%", change), Color::DarkGray)
            };

            Row::new(vec![
                Cell::from(e.symbol().to_string())
                    .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Cell::from(e.name().to_string())
                    .style(Style::default().fg(Color::Gray)),
                Cell::from(format!("{:.2}", price))
                    .style(Style::default().fg(Color::White)),
                Cell::from(chg_str)
                    .style(Style::default().fg(cc).add_modifier(Modifier::BOLD)),
                Cell::from(format!("{:.2}", high))
                    .style(Style::default().fg(Color::DarkGray)),
                Cell::from(format!("{:.2}", low))
                    .style(Style::default().fg(Color::DarkGray)),
                Cell::from(format!("{:.2}", spread))
                    .style(Style::default().fg(Color::Yellow)),
                Cell::from(mkt_fmt_vol(vol))
                    .style(Style::default().fg(Color::Gray)),
            ])
        })
        .collect();

    frame.render_widget(
        Table::new(table_rows, [
            Constraint::Length(8),
            Constraint::Min(18),
            Constraint::Length(13),
            Constraint::Length(12),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(10),
        ])
        .header(header)
        .column_spacing(1),
        inner,
    );
}

fn mkt_fmt_vol(v: i64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else {
        format!("{}", v)
    }
}

// ── ticker line builder (same as login) ───────────────────────────────────────

fn build_ticker_line(entries: &[MarketEntry]) -> (Line<'static>, usize) {
    let (single, width) = entry_spans(entries);
    let spans: Vec<Span<'static>> = single
        .iter()
        .cloned()
        .chain(single.iter().cloned())
        .collect();
    (Line::from(spans), width)
}

fn entry_spans(entries: &[MarketEntry]) -> (Vec<Span<'static>>, usize) {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut width = 0usize;

    for e in entries {
        let price = e.market_price.unwrap_or(0.0);
        let change = e.change.unwrap_or(0.0);
        let (arrow, color) = if change > 0.0 {
            ("▲", Color::Green)
        } else if change < 0.0 {
            ("▼", Color::Red)
        } else {
            ("━", Color::DarkGray)
        };

        let sym = format!("   {} ", e.symbol());
        let price_str = format!(" {price:.2}   │");
        width += sym.chars().count() + 1 + price_str.chars().count();

        spans.push(Span::styled(sym, Style::default().fg(Color::White).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(arrow.to_string(), Style::default().fg(color).add_modifier(Modifier::BOLD)));
        spans.push(Span::styled(price_str, Style::default().fg(color)));
    }
    (spans, width)
}
