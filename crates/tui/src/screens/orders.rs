use brokerage_app::orders::OrderFormData;
use brokerage_core::entities::client::Client;
use brokerage_core::entities::order::{Order, OrderStatus, OrderType};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table},
};
use uuid::Uuid;

use crate::market::MarketEntry;

// ── public action returned to the app layer ───────────────────────────────────

pub enum OrdersAction {
    Submit(Box<OrderFormData>),
    Cancel(Uuid),
}

// ── modes ─────────────────────────────────────────────────────────────────────

enum OrdersMode {
    List,
    Detail(Order),
    Form(FormState),
    Confirm(Uuid, String), // (id, order_number) for cancel confirmation
}

// ── form state ────────────────────────────────────────────────────────────────

const FIELD_COUNT: usize = 7;

// Field indices
const FLD_ORDER_TYPE: usize  = 0;
const FLD_EQUITY: usize      = 1;
const FLD_QUANTITY: usize    = 2;
const FLD_PRICE_TYPE: usize  = 3;
const FLD_ORDER_PRICE: usize = 4;
const FLD_CLIENT: usize      = 5;
const FLD_NOTES: usize       = 6;

struct FormState {
    active: usize,
    values: [String; FIELD_COUNT],
    // Equity picker
    picker_open: bool,
    picker_filter: String,
    picker_cursor: usize,
    // Derived from DSE selection
    equity_name: String,
    market_price: String,
    market_high: String,
    market_low: String,
    market_vol: String,
    // Client picker
    client_id: Option<Uuid>,
    client_picker_open: bool,
    client_picker_filter: String,
    client_picker_cursor: usize,
    error: Option<String>,
}

impl FormState {
    fn new() -> Self {
        let mut values: [String; FIELD_COUNT] = Default::default();
        values[FLD_ORDER_TYPE] = "Buy".to_string();
        values[FLD_PRICE_TYPE] = "Market".to_string();
        Self {
            active: FLD_ORDER_TYPE,
            values,
            picker_open: false,
            picker_filter: String::new(),
            picker_cursor: 0,
            equity_name: String::new(),
            market_price: String::new(),
            market_high: String::new(),
            market_low: String::new(),
            market_vol: String::new(),
            client_id: None,
            client_picker_open: false,
            client_picker_filter: String::new(),
            client_picker_cursor: 0,
            error: None,
        }
    }

    fn is_buy(&self) -> bool    { self.values[FLD_ORDER_TYPE] == "Buy" }
    fn is_market(&self) -> bool { self.values[FLD_PRICE_TYPE] == "Market" }

    fn can_edit_price(&self) -> bool {
        !self.is_buy() && !self.is_market()
    }

    fn effective_price(&self) -> String {
        if self.can_edit_price() {
            self.values[FLD_ORDER_PRICE].clone()
        } else {
            self.market_price.clone()
        }
    }

    fn compute(&self) -> (f64, f64, f64, f64, f64) {
        let qty   = self.values[FLD_QUANTITY].parse::<f64>().unwrap_or(0.0);
        let mkt   = self.market_price.parse::<f64>().unwrap_or(0.0);
        let price = self.effective_price().parse::<f64>().unwrap_or(mkt);
        let total = qty * price;
        let comm  = (total * 0.003 * 100.0).round() / 100.0;
        let net   = total + comm;
        (qty, price, total, comm, net)
    }

    fn to_form_data(&self) -> OrderFormData {
        OrderFormData {
            order_type:    self.values[FLD_ORDER_TYPE].clone(),
            equity_symbol: self.values[FLD_EQUITY].clone(),
            equity_name:   self.equity_name.clone(),
            market_price:  self.market_price.clone(),
            quantity:      self.values[FLD_QUANTITY].clone(),
            price_type:    self.values[FLD_PRICE_TYPE].clone(),
            order_price:   self.effective_price(),
            client_id:     self.client_id,
            client_name:   self.values[FLD_CLIENT].clone(),
            notes:         self.values[FLD_NOTES].clone(),
        }
    }

    fn push_char(&mut self, c: char) {
        self.values[self.active].push(c);
    }

    fn pop_char(&mut self) {
        self.values[self.active].pop();
    }

    // Select equity from picker
    fn select_equity(&mut self, entry: &MarketEntry) {
        self.values[FLD_EQUITY] = entry.symbol().to_string();
        self.equity_name        = entry.name().to_string();
        self.market_price       = entry.market_price.map(|p| format!("{:.2}", p)).unwrap_or_default();
        self.market_high        = entry.high.map(|p| format!("{:.2}", p)).unwrap_or_default();
        self.market_low         = entry.low.map(|p| format!("{:.2}", p)).unwrap_or_default();
        self.market_vol         = entry.volume.map(|v| fmt_vol(v)).unwrap_or_default();
        // For market orders, auto-fill the price display
        if self.is_market() || self.is_buy() {
            self.values[FLD_ORDER_PRICE] = self.market_price.clone();
        }
        self.picker_open   = false;
        self.picker_filter = String::new();
        self.picker_cursor = 0;
    }

    fn filtered_entries<'a>(&self, entries: &'a [MarketEntry]) -> Vec<&'a MarketEntry> {
        let q = self.picker_filter.to_lowercase();
        entries
            .iter()
            .filter(|e| {
                e.symbol().to_lowercase().contains(&q)
                    || e.name().to_lowercase().contains(&q)
            })
            .collect()
    }
}

// ── screen ────────────────────────────────────────────────────────────────────

pub struct OrdersScreen {
    mode: OrdersMode,
    pub orders: Vec<Order>,
    pub clients: Vec<Client>,
    pub list_cursor: usize,
    pub needs_load: bool,
    pub needs_clients: bool,
    pub error: Option<String>,
}

impl OrdersScreen {
    pub fn new() -> Self {
        Self {
            mode: OrdersMode::List,
            orders: Vec::new(),
            clients: Vec::new(),
            list_cursor: 0,
            needs_load: true,
            needs_clients: true,
            error: None,
        }
    }

    fn filtered_clients<'a>(&'a self, filter: &str) -> Vec<&'a Client> {
        let q = filter.to_lowercase();
        self.clients
            .iter()
            .filter(|c| {
                c.first_name.to_lowercase().contains(&q)
                    || c.last_name.to_lowercase().contains(&q)
                    || c.account_number.to_lowercase().contains(&q)
                    || c.cds_number.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn set_orders(&mut self, orders: Vec<Order>) {
        self.orders = orders;
        if self.list_cursor >= self.orders.len() && !self.orders.is_empty() {
            self.list_cursor = self.orders.len() - 1;
        }
    }

    pub fn on_submit_success(&mut self, order: Order) {
        self.orders.insert(0, order);
        self.list_cursor = 0;
        self.mode = OrdersMode::List;
        self.needs_load = true;
    }

    pub fn on_cancel_success(&mut self) {
        self.mode = OrdersMode::List;
        self.needs_load = true;
    }

    pub fn set_error(&mut self, err: String) {
        self.error = Some(err);
        if let OrdersMode::Form(ref mut fs) = self.mode {
            fs.error = Some(self.error.clone().unwrap_or_default());
        }
    }

    // Called by topnav "New Order" button / `n` key from list
    pub fn start_new(&mut self) {
        self.mode = OrdersMode::Form(FormState::new());
        self.error = None;
    }

    // ── key handler ───────────────────────────────────────────────────────────

    pub fn handle_key(
        &mut self,
        key: KeyEvent,
        market_entries: &[MarketEntry],
    ) -> Option<OrdersAction> {
        match &self.mode {
            OrdersMode::List     => self.key_list(key),
            OrdersMode::Detail(_) => self.key_detail(key),
            OrdersMode::Form(_)  => self.key_form(key, market_entries),
            OrdersMode::Confirm(_, _) => self.key_confirm(key),
        }
    }

    fn key_list(&mut self, key: KeyEvent) -> Option<OrdersAction> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.list_cursor > 0 { self.list_cursor -= 1; }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.list_cursor + 1 < self.orders.len() { self.list_cursor += 1; }
            }
            KeyCode::Enter => {
                if let Some(o) = self.orders.get(self.list_cursor).cloned() {
                    self.mode = OrdersMode::Detail(o);
                }
            }
            KeyCode::Char('n') => self.start_new(),
            KeyCode::Char('r') | KeyCode::F(5) => { self.needs_load = true; }
            KeyCode::Char('x') => {
                // Cancel selected order if it is Submitted
                if let Some(o) = self.orders.get(self.list_cursor) {
                    if o.status == OrderStatus::Submitted {
                        let id  = o.id;
                        let num = o.order_number.clone();
                        self.mode = OrdersMode::Confirm(id, num);
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn key_detail(&mut self, key: KeyEvent) -> Option<OrdersAction> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Backspace => {
                self.mode = OrdersMode::List;
            }
            _ => {}
        }
        None
    }

    fn key_form(&mut self, key: KeyEvent, market_entries: &[MarketEntry]) -> Option<OrdersAction> {
        // Handle open equity picker
        if matches!(&self.mode, OrdersMode::Form(fs) if fs.picker_open) {
            return self.key_form_picker(key, market_entries);
        }
        // Handle open client picker
        if matches!(&self.mode, OrdersMode::Form(fs) if fs.client_picker_open) {
            return self.key_form_client_picker(key);
        }

        let OrdersMode::Form(ref mut fs) = self.mode else { return None; };

        match key.code {
            KeyCode::Esc => { self.mode = OrdersMode::List; return None; }

            KeyCode::Tab => {
                let next = fs.active + 1;
                fs.active = if next >= FIELD_COUNT { 0 } else { next };
                // Skip price fields when not applicable
                if fs.active == FLD_PRICE_TYPE && fs.is_buy() { fs.active += 1; }
                if fs.active == FLD_ORDER_PRICE && (fs.is_buy() || fs.is_market()) { fs.active += 1; }
                if fs.active >= FIELD_COUNT { fs.active = 0; }
            }
            KeyCode::BackTab => {
                fs.active = if fs.active == 0 { FIELD_COUNT - 1 } else { fs.active - 1 };
                if fs.active == FLD_ORDER_PRICE && (fs.is_buy() || fs.is_market()) {
                    fs.active = if fs.active == 0 { FIELD_COUNT - 1 } else { fs.active - 1 };
                }
                if fs.active == FLD_PRICE_TYPE && fs.is_buy() {
                    fs.active = if fs.active == 0 { FIELD_COUNT - 1 } else { fs.active - 1 };
                }
            }

            // Toggle order type with ← →
            KeyCode::Left | KeyCode::Right if fs.active == FLD_ORDER_TYPE => {
                fs.values[FLD_ORDER_TYPE] = if fs.is_buy() {
                    "Sell".to_string()
                } else {
                    "Buy".to_string()
                };
                // Buy always uses market price
                if fs.is_buy() {
                    fs.values[FLD_PRICE_TYPE] = "Market".to_string();
                    fs.values[FLD_ORDER_PRICE] = fs.market_price.clone();
                }
            }
            // Toggle price type with ← →
            KeyCode::Left | KeyCode::Right if fs.active == FLD_PRICE_TYPE => {
                if !fs.is_buy() {
                    fs.values[FLD_PRICE_TYPE] = if fs.is_market() {
                        "Off-Market".to_string()
                    } else {
                        "Market".to_string()
                    };
                    if fs.is_market() {
                        fs.values[FLD_ORDER_PRICE] = fs.market_price.clone();
                    }
                }
            }

            // Open equity picker
            KeyCode::Enter if fs.active == FLD_EQUITY => {
                fs.picker_open = true;
            }
            // Open client picker
            KeyCode::Enter if fs.active == FLD_CLIENT => {
                fs.client_picker_open = true;
                fs.client_picker_filter = String::new();
                fs.client_picker_cursor = 0;
            }

            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let data = fs.to_form_data();
                match data.validate() {
                    Ok(()) => return Some(OrdersAction::Submit(Box::new(data))),
                    Err(e) => fs.error = Some(e),
                }
            }

            KeyCode::Backspace => {
                match fs.active {
                    FLD_QUANTITY | FLD_ORDER_PRICE => {
                        if !(fs.active == FLD_ORDER_PRICE && (fs.is_buy() || fs.is_market())) {
                            fs.pop_char();
                        }
                    }
                    FLD_CLIENT => {
                        // Clear the client selection
                        fs.client_id = None;
                        fs.values[FLD_CLIENT] = String::new();
                    }
                    FLD_NOTES => { fs.pop_char(); }
                    _ => {}
                }
            }
            KeyCode::Char(' ') => {
                if fs.active == FLD_NOTES { fs.push_char(' '); }
            }
            KeyCode::Char(c) => {
                match fs.active {
                    FLD_QUANTITY => { if c.is_ascii_digit() { fs.push_char(c); } }
                    FLD_ORDER_PRICE if fs.can_edit_price() => {
                        if c.is_ascii_digit() || c == '.' { fs.push_char(c); }
                    }
                    FLD_NOTES => { fs.push_char(c); }
                    _ => {}
                }
            }
            _ => {}
        }
        None
    }

    fn key_form_picker(&mut self, key: KeyEvent, market_entries: &[MarketEntry]) -> Option<OrdersAction> {
        let OrdersMode::Form(ref mut fs) = self.mode else { return None; };
        let filtered: Vec<&MarketEntry> = fs.filtered_entries(market_entries);

        match key.code {
            KeyCode::Esc => {
                fs.picker_open   = false;
                fs.picker_filter = String::new();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if fs.picker_cursor > 0 { fs.picker_cursor -= 1; }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if fs.picker_cursor + 1 < filtered.len() { fs.picker_cursor += 1; }
            }
            KeyCode::Enter => {
                if let Some(&entry) = filtered.get(fs.picker_cursor) {
                    let entry = entry.clone();
                    fs.select_equity(&entry);
                }
            }
            KeyCode::Backspace => { fs.picker_filter.pop(); fs.picker_cursor = 0; }
            KeyCode::Char(c)   => { fs.picker_filter.push(c); fs.picker_cursor = 0; }
            _ => {}
        }
        None
    }

    fn key_form_client_picker(&mut self, key: KeyEvent) -> Option<OrdersAction> {
        let OrdersMode::Form(ref mut fs) = self.mode else { return None; };
        let filtered: Vec<&Client> = self
            .clients
            .iter()
            .filter(|c| {
                let q = fs.client_picker_filter.to_lowercase();
                c.first_name.to_lowercase().contains(&q)
                    || c.last_name.to_lowercase().contains(&q)
                    || c.account_number.to_lowercase().contains(&q)
                    || c.cds_number.as_deref().unwrap_or("").to_lowercase().contains(&q)
            })
            .collect();

        match key.code {
            KeyCode::Esc => {
                fs.client_picker_open   = false;
                fs.client_picker_filter = String::new();
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if fs.client_picker_cursor > 0 { fs.client_picker_cursor -= 1; }
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if fs.client_picker_cursor + 1 < filtered.len() {
                    fs.client_picker_cursor += 1;
                }
            }
            KeyCode::Enter => {
                if let Some(&client) = filtered.get(fs.client_picker_cursor) {
                    fs.client_id = Some(client.id);
                    fs.values[FLD_CLIENT] = format!(
                        "{} {}  ({})",
                        client.first_name, client.last_name, client.account_number
                    );
                    fs.client_picker_open   = false;
                    fs.client_picker_filter = String::new();
                    fs.client_picker_cursor = 0;
                }
            }
            KeyCode::Backspace => {
                fs.client_picker_filter.pop();
                fs.client_picker_cursor = 0;
            }
            KeyCode::Char(c) => {
                fs.client_picker_filter.push(c);
                fs.client_picker_cursor = 0;
            }
            _ => {}
        }
        None
    }

    fn key_confirm(&mut self, key: KeyEvent) -> Option<OrdersAction> {
        let OrdersMode::Confirm(id, _) = self.mode else { return None; };
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                let action = OrdersAction::Cancel(id);
                self.mode = OrdersMode::List;
                return Some(action);
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                self.mode = OrdersMode::List;
            }
            _ => {}
        }
        None
    }

    // ── render ────────────────────────────────────────────────────────────────

    pub fn render(&self, frame: &mut Frame, area: Rect, market_entries: &[MarketEntry]) {
        match &self.mode {
            OrdersMode::List            => self.render_list(frame, area),
            OrdersMode::Detail(o)       => self.render_detail(frame, area, o),
            OrdersMode::Form(_)         => self.render_form(frame, area, market_entries),
            OrdersMode::Confirm(_, num) => {
                self.render_list(frame, area);
                self.render_cancel_confirm(frame, area, num);
            }
        }
    }

    // ── list view ─────────────────────────────────────────────────────────────

    fn render_list(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::DarkGray))
            .title(Span::styled(
                " Order Management  —  DSE Order Book ",
                Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        // Status summary bar
        let rows = Layout::vertical([
            Constraint::Length(1), // summary
            Constraint::Length(1), // sep
            Constraint::Min(0),    // table
        ])
        .split(inner);

        let sub  = self.orders.iter().filter(|o| o.status == OrderStatus::Submitted).count();
        let ful  = self.orders.iter().filter(|o| o.status == OrderStatus::Fulfilled).count();
        let par  = self.orders.iter().filter(|o| o.status == OrderStatus::PartiallyFulfilled).count();
        let fail = self.orders.iter().filter(|o| o.status == OrderStatus::Failed).count();

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Pending ", Style::default().fg(Color::Yellow)),
                Span::styled(format!("{sub}"), Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw("   "),
                Span::styled("Fulfilled ", Style::default().fg(Color::Green)),
                Span::styled(format!("{ful}"), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::raw("   "),
                Span::styled("Partial ", Style::default().fg(Color::Cyan)),
                Span::styled(format!("{par}"), Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                Span::raw("   "),
                Span::styled("Failed ", Style::default().fg(Color::Red)),
                Span::styled(format!("{fail}"), Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                Span::raw("      "),
                Span::styled("[n] New  [↵] Detail  [x] Cancel  [r] Refresh", Style::default().fg(Color::DarkGray)),
            ])),
            rows[0],
        );
        frame.render_widget(
            Paragraph::new("─".repeat(500)).style(Style::default().fg(Color::DarkGray)),
            rows[1],
        );

        if self.orders.is_empty() {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(
                        "  No orders yet.  Press  [n]  to place a new order.",
                        Style::default().fg(Color::DarkGray),
                    ),
                ]))
                .alignment(Alignment::Center),
                rows[2],
            );
            return;
        }

        let header = Row::new(vec![
            order_cell("ORDER NO.",  Color::Cyan),
            order_cell("TYPE",       Color::Cyan),
            order_cell("SECURITY",   Color::Cyan),
            order_cell("CLIENT",     Color::Cyan),
            order_cell("QTY",        Color::Cyan),
            order_cell("PRICE",      Color::Cyan),
            order_cell("NET (TZS)",  Color::Cyan),
            order_cell("STATUS",     Color::Cyan),
            order_cell("DATE",       Color::Cyan),
        ])
        .bottom_margin(1);

        let table_rows: Vec<Row> = self
            .orders
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let selected = i == self.list_cursor;
                let row_style = if selected {
                    Style::default().bg(Color::Rgb(30, 40, 60))
                } else {
                    Style::default()
                };

                let (type_c, type_str) = match o.order_type {
                    OrderType::Buy  => (Color::Green, "▲ BUY "),
                    OrderType::Sell => (Color::Red,   "▼ SELL"),
                };
                let (st_icon, st_col, st_str) = status_badge(&o.status);
                let client = o.client_name.as_deref().unwrap_or("—");
                let date = o.created_at.format("%Y-%m-%d").to_string();

                Row::new(vec![
                    Cell::from(format!("  {}", o.order_number))
                        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Cell::from(type_str)
                        .style(Style::default().fg(type_c).add_modifier(Modifier::BOLD)),
                    Cell::from(o.equity_symbol.clone())
                        .style(Style::default().fg(Color::White)),
                    Cell::from(client.to_string())
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(format!("{}", o.quantity))
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(format!("{:.2}", o.order_price))
                        .style(Style::default().fg(Color::White)),
                    Cell::from(fmt_money(o.net_value))
                        .style(Style::default().fg(Color::Yellow)),
                    Cell::from(format!("{} {}", st_icon, st_str))
                        .style(Style::default().fg(st_col).add_modifier(Modifier::BOLD)),
                    Cell::from(date)
                        .style(Style::default().fg(Color::DarkGray)),
                ])
                .style(row_style)
            })
            .collect();

        frame.render_widget(
            Table::new(table_rows, [
                Constraint::Length(18),
                Constraint::Length(8),
                Constraint::Length(10),
                Constraint::Length(18),
                Constraint::Length(10),
                Constraint::Length(12),
                Constraint::Length(18),
                Constraint::Length(20),
                Constraint::Length(12),
            ])
            .header(header)
            .column_spacing(1),
            rows[2],
        );
    }

    // ── detail view ───────────────────────────────────────────────────────────

    fn render_detail(&self, frame: &mut Frame, area: Rect, order: &Order) {
        let popup = centered_rect(80, 90, area);
        frame.render_widget(Clear, popup);

        let (type_c, type_str) = match order.order_type {
            OrderType::Buy  => (Color::Green, "▲  BUY  ORDER"),
            OrderType::Sell => (Color::Red,   "▼  SELL ORDER"),
        };
        let (_st_icon, _st_col, _) = status_badge(&order.status);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(type_c))
            .title(Span::styled(
                format!("  {type_str}  —  {} ", order.order_number),
                Style::default().fg(type_c).add_modifier(Modifier::BOLD),
            ))
            .title_bottom(Span::styled(
                "  [Esc] Back  ",
                Style::default().fg(Color::DarkGray),
            ));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let cols = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(inner);

        // Left column
        let left_items: Vec<Line> = vec![
            detail_row("Order Number",  &order.order_number),
            detail_row("Order Type",    &order.order_type.to_string()),
            detail_row("Security",      &format!("{}  ({})", order.equity_symbol, order.equity_name)),
            detail_row("Quantity",      &format!("{} shares", order.quantity)),
            detail_row("Price Type",    &order.price_type.to_string()),
            detail_row("Order Price",   &format!("TZS {:.2}", order.order_price)),
            detail_row("Market Price",  &format!("TZS {:.2}", order.market_price_at_order)),
            blank_row(),
            detail_row("Subtotal",      &format!("TZS {}", fmt_money(order.total_value))),
            detail_row("Commission",    &format!("TZS {}", fmt_money(order.commission))),
            detail_sep(),
            detail_row_bold("Net Amount", &format!("TZS {}", fmt_money(order.net_value))),
        ];

        // Right column
        let (fi, fc, _) = status_badge(&order.status);
        let right_items: Vec<Line> = vec![
            detail_row("Client",     order.client_name.as_deref().unwrap_or("—")),
            blank_row(),
            detail_row("Status",     &format!("{fi} {}", order.status)),
            detail_row("DSE Ref.",   order.dse_reference.as_deref().unwrap_or("Pending")),
            blank_row(),
            detail_row("Filled Qty",   &format!("{}/{}", order.filled_quantity, order.quantity)),
            detail_row("Filled Price", &order.filled_price
                .map(|p| format!("TZS {:.2}", p))
                .unwrap_or_else(|| "—".to_string())),
            blank_row(),
            detail_row("Submitted",  &order.created_at.format("%Y-%m-%d %H:%M UTC").to_string()),
            detail_row("Updated",    &order.updated_at.format("%Y-%m-%d %H:%M UTC").to_string()),
            detail_row("Filled At",  &order.filled_at
                .map(|t| t.format("%Y-%m-%d %H:%M UTC").to_string())
                .unwrap_or_else(|| "—".to_string())),
            blank_row(),
            detail_row("Notes", order.notes.as_deref().unwrap_or("—")),
        ];

        frame.render_widget(Paragraph::new(left_items), cols[0]);
        frame.render_widget(Paragraph::new(right_items).style(Style::default().fg(fc)), cols[1]);
    }

    // ── new order form ────────────────────────────────────────────────────────

    fn render_form(&self, frame: &mut Frame, area: Rect, market_entries: &[MarketEntry]) {
        let OrdersMode::Form(ref fs) = self.mode else { return; };

        let popup = centered_rect(84, 95, area);
        frame.render_widget(Clear, popup);

        let title_str = if fs.is_buy() {
            " ▲  New Buy Order  —  DSE Order Ticket "
        } else {
            " ▼  New Sell Order  —  DSE Order Ticket "
        };
        let title_col = if fs.is_buy() { Color::Green } else { Color::Red };

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(title_col))
            .title(Span::styled(
                title_str,
                Style::default().fg(title_col).add_modifier(Modifier::BOLD),
            ))
            .title_bottom(Span::styled(
                "  [Tab] Navigate   [←/→] Toggle   [Ctrl+S] Submit   [Esc] Cancel  ",
                Style::default().fg(Color::DarkGray),
            ));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        // If a picker is open, render its overlay and return
        if fs.picker_open {
            self.render_equity_picker(frame, inner, fs, market_entries);
            return;
        }
        if fs.client_picker_open {
            self.render_client_picker(frame, inner, fs);
            return;
        }

        let sections = Layout::vertical([
            Constraint::Length(3),  // order type selector
            Constraint::Length(1),  // sep
            Constraint::Length(4),  // security + market data
            Constraint::Length(1),  // sep
            Constraint::Length(6),  // qty / price-type / order-price
            Constraint::Length(1),  // sep
            Constraint::Length(6),  // calculation summary
            Constraint::Length(1),  // sep
            Constraint::Length(3),  // client + notes
            Constraint::Min(0),     // padding
        ])
        .split(inner);

        self.render_form_order_type(frame, sections[0], fs);
        form_rule(frame, sections[1]);
        self.render_form_security(frame, sections[2], fs);
        form_rule(frame, sections[3]);
        self.render_form_params(frame, sections[4], fs);
        form_rule(frame, sections[5]);
        self.render_form_calc(frame, sections[6], fs);
        form_rule(frame, sections[7]);
        self.render_form_extra(frame, sections[8], fs);

        // Error bar
        if let Some(ref err) = fs.error {
            frame.render_widget(
                Paragraph::new(format!("  ⚠  {err}"))
                    .style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                sections[9],
            );
        }
    }

    fn render_form_order_type(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let cols = Layout::horizontal([
            Constraint::Length(2),  // indent
            Constraint::Length(18), // BUY button
            Constraint::Length(2),  // gap
            Constraint::Length(18), // SELL button
            Constraint::Min(0),
        ])
        .split(area);

        let (buy_style, sell_style) = if fs.is_buy() {
            (
                Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD),
                Style::default().fg(Color::DarkGray),
            )
        } else {
            (
                Style::default().fg(Color::DarkGray),
                Style::default().fg(Color::Black).bg(Color::Red).add_modifier(Modifier::BOLD),
            )
        };

        let active = fs.active == FLD_ORDER_TYPE;
        let border_style = if active {
            Style::default().fg(Color::White)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled("  ▲  BUY   ", buy_style),
            ]))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(if fs.is_buy() { Style::default().fg(Color::Green) } else { border_style })
                    .title(if active { Span::styled(" Order Type ", Style::default().fg(Color::White)) } else { Span::raw("") }),
            ),
            cols[1],
        );
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled("  ▼  SELL  ", sell_style),
            ]))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(if !fs.is_buy() { Style::default().fg(Color::Red) } else { border_style }),
            ),
            cols[3],
        );
    }

    fn render_form_security(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let rows = Layout::vertical([Constraint::Length(2), Constraint::Length(2)]).split(area);

        // Equity picker button
        let active = fs.active == FLD_EQUITY;
        let sym    = if fs.values[FLD_EQUITY].is_empty() {
            "  Select a security from DSE list  ▾".to_string()
        } else {
            format!("  {}  —  {}  ▾", fs.values[FLD_EQUITY], fs.equity_name)
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                &sym,
                Style::default().fg(if active { Color::White } else { Color::Gray }),
            ))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(if active {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    })
                    .title(Span::styled(
                        " Security  [↵ to open picker] ",
                        Style::default().fg(Color::DarkGray),
                    )),
            ),
            rows[0],
        );

        // Market data row
        if !fs.market_price.is_empty() {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("  Market Price: ", Style::default().fg(Color::DarkGray)),
                    Span::styled(
                        format!("TZS {}  ", fs.market_price),
                        Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("│  High: ", Style::default().fg(Color::DarkGray)),
                    Span::styled(format!("{}  ", fs.market_high), Style::default().fg(Color::Green)),
                    Span::styled("Low: ", Style::default().fg(Color::DarkGray)),
                    Span::styled(format!("{}  ", fs.market_low), Style::default().fg(Color::Red)),
                    Span::styled("│  Volume: ", Style::default().fg(Color::DarkGray)),
                    Span::styled(format!("{} shares", fs.market_vol), Style::default().fg(Color::Yellow)),
                ])),
                rows[1],
            );
        } else {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    "  No security selected  —  choose from DSE list above",
                    Style::default().fg(Color::DarkGray),
                )),
                rows[1],
            );
        }
    }

    fn render_form_params(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let rows = Layout::vertical([
            Constraint::Length(2), // quantity
            Constraint::Length(2), // price type (hidden for buy)
            Constraint::Length(2), // order price
        ])
        .split(area);

        // Quantity
        let qty_active = fs.active == FLD_QUANTITY;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("  {}▌", fs.values[FLD_QUANTITY]),
                    Style::default().fg(Color::White),
                ),
                Span::styled("  shares", Style::default().fg(Color::DarkGray)),
            ]))
            .block(
                Block::default()
                    .borders(Borders::LEFT | Borders::TOP | Borders::BOTTOM)
                    .border_style(if qty_active {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    })
                    .title(Span::styled(
                        " Quantity (shares) ",
                        Style::default().fg(Color::DarkGray),
                    )),
            ),
            rows[0],
        );

        // Price type (only for sell)
        if !fs.is_buy() {
            let pt_active = fs.active == FLD_PRICE_TYPE;
            let (mkt_sty, off_sty) = if fs.is_market() {
                (
                    Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD),
                    Style::default().fg(Color::DarkGray),
                )
            } else {
                (
                    Style::default().fg(Color::DarkGray),
                    Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD),
                )
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(" Market Price ", mkt_sty),
                    Span::raw("  "),
                    Span::styled(" Off-Market Price ", off_sty),
                    Span::styled("   [←/→] to switch", Style::default().fg(Color::DarkGray)),
                ]))
                .block(
                    Block::default()
                        .borders(Borders::LEFT)
                        .border_style(if pt_active {
                            Style::default().fg(Color::Yellow)
                        } else {
                            Style::default().fg(Color::DarkGray)
                        })
                        .title(Span::styled(" Price Type ", Style::default().fg(Color::DarkGray))),
                ),
                rows[1],
            );
        }

        // Order price
        let price_active = fs.active == FLD_ORDER_PRICE;
        let can_edit     = fs.can_edit_price();
        let price_disp   = fs.effective_price();
        let price_label  = if can_edit {
            " Order Price  (editable — off-market) "
        } else {
            " Order Price  (fixed — using market price) "
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!("  TZS {}", price_disp),
                    if can_edit {
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    },
                ),
                if can_edit {
                    Span::styled("▌", Style::default().fg(Color::Yellow))
                } else {
                    Span::raw("")
                },
            ]))
            .block(
                Block::default()
                    .borders(Borders::LEFT | Borders::TOP | Borders::BOTTOM)
                    .border_style(if price_active && can_edit {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    })
                    .title(Span::styled(price_label, Style::default().fg(Color::DarkGray))),
            ),
            rows[2],
        );
    }

    fn render_form_calc(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let (qty, price, total, comm, net) = fs.compute();

        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(area);

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Calculation  ", Style::default().fg(Color::DarkGray).add_modifier(Modifier::BOLD)),
            ])),
            rows[0],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Quantity × Price  ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!("{:.0} × {:.2}", qty, price),
                    Style::default().fg(Color::Gray),
                ),
                Span::styled("  =  ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!("TZS  {:>16}", fmt_money(total)),
                    Style::default().fg(Color::White),
                ),
            ])),
            rows[1],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Commission  (0.3%)  ", Style::default().fg(Color::DarkGray)),
                Span::styled("                 ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("TZS  {:>16}", fmt_money(comm)),
                    Style::default().fg(Color::Yellow),
                ),
            ])),
            rows[2],
        );

        frame.render_widget(
            Paragraph::new("  ─────────────────────────────────────────────────────────────────")
                .style(Style::default().fg(Color::DarkGray)),
            rows[3],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Net Amount  ", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled("                          ", Style::default().fg(Color::Gray)),
                Span::styled(
                    format!("TZS  {:>16}", fmt_money(net)),
                    Style::default()
                        .fg(if fs.is_buy() { Color::Green } else { Color::Red })
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            rows[4],
        );
    }

    fn render_form_extra(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let OrdersMode::Form(_) = &self.mode else { return; };

        let rows = Layout::vertical([Constraint::Length(2), Constraint::Length(1)]).split(area);

        // Client picker button (required)
        let cl_active = fs.active == FLD_CLIENT;
        let (client_label, client_color, border_color) = if let Some(_) = fs.client_id {
            // Client selected
            (
                format!("  ✓  {}  [↵ change  /  ⌫ clear]", fs.values[FLD_CLIENT]),
                Color::Green,
                if cl_active { Color::Yellow } else { Color::Green },
            )
        } else {
            // No client — show prompt
            (
                "  Select a client from the list  ▾  [↵ to open]".to_string(),
                if cl_active { Color::White } else { Color::DarkGray },
                if cl_active { Color::Yellow } else { Color::Red },
            )
        };
        frame.render_widget(
            Paragraph::new(Span::styled(client_label, Style::default().fg(client_color)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(border_color))
                        .title(Span::styled(
                            " Client  (required — select from client list) ",
                            Style::default().fg(Color::DarkGray),
                        )),
                ),
            rows[0],
        );

        // Notes (optional free text)
        let nt_active = fs.active == FLD_NOTES;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    format!("{}▌", fs.values[FLD_NOTES]),
                    Style::default().fg(Color::Gray),
                ),
            ]))
            .block(
                Block::default()
                    .borders(Borders::LEFT)
                    .border_style(if nt_active {
                        Style::default().fg(Color::Yellow)
                    } else {
                        Style::default().fg(Color::DarkGray)
                    })
                    .title(Span::styled(
                        " Notes  (optional) ",
                        Style::default().fg(Color::DarkGray),
                    )),
            ),
            rows[1],
        );
    }

    fn render_equity_picker(
        &self,
        frame: &mut Frame,
        area: Rect,
        fs: &FormState,
        entries: &[MarketEntry],
    ) {
        let popup = centered_rect(70, 80, area);
        frame.render_widget(Clear, popup);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow))
            .title(Span::styled(
                " Select Security  —  DSE Listed Equities ",
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ))
            .title_bottom(Span::styled(
                "  [↑/↓] Navigate   [↵] Select   [Esc] Close  ",
                Style::default().fg(Color::DarkGray),
            ));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let sections = Layout::vertical([
            Constraint::Length(2), // search bar
            Constraint::Length(1), // sep
            Constraint::Min(0),    // list
        ])
        .split(inner);

        // Search bar
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  🔍 Search: ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!("{}▌", fs.picker_filter),
                    Style::default().fg(Color::White),
                ),
            ]))
            .block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(Style::default().fg(Color::DarkGray)),
            ),
            sections[0],
        );

        let filtered = fs.filtered_entries(entries);

        if filtered.is_empty() {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    "  No matching securities",
                    Style::default().fg(Color::DarkGray),
                )),
                sections[2],
            );
            return;
        }

        // Table
        let header = Row::new(vec![
            order_cell("SYMBOL", Color::Cyan),
            order_cell("COMPANY", Color::Cyan),
            order_cell("PRICE", Color::Cyan),
            order_cell("CHG %", Color::Cyan),
            order_cell("VOLUME", Color::Cyan),
        ])
        .bottom_margin(1);

        let rows_v: Vec<Row> = filtered
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let sel   = i == fs.picker_cursor;
                let chg   = e.change.unwrap_or(0.0);
                let (chg_str, chg_col) = if chg > 0.0 {
                    (format!("+{:.2}%", chg), Color::Green)
                } else if chg < 0.0 {
                    (format!("{:.2}%", chg), Color::Red)
                } else {
                    ("0.00%".to_string(), Color::DarkGray)
                };

                Row::new(vec![
                    Cell::from(e.symbol().to_string())
                        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Cell::from(e.name().to_string())
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(e.market_price.map(|p| format!("{:.2}", p)).unwrap_or_default())
                        .style(Style::default().fg(Color::Cyan)),
                    Cell::from(chg_str)
                        .style(Style::default().fg(chg_col)),
                    Cell::from(e.volume.map(|v| fmt_vol(v)).unwrap_or_default())
                        .style(Style::default().fg(Color::Yellow)),
                ])
                .style(if sel {
                    Style::default().bg(Color::Rgb(30, 50, 80))
                } else {
                    Style::default()
                })
            })
            .collect();

        frame.render_widget(
            Table::new(rows_v, [
                Constraint::Length(8),
                Constraint::Min(24),
                Constraint::Length(12),
                Constraint::Length(10),
                Constraint::Length(12),
            ])
            .header(header)
            .column_spacing(1),
            sections[2],
        );
    }

    fn render_client_picker(&self, frame: &mut Frame, area: Rect, fs: &FormState) {
        let popup = centered_rect(72, 80, area);
        frame.render_widget(Clear, popup);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Green))
            .title(Span::styled(
                " Select Client  —  Registered Clients ",
                Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
            ))
            .title_bottom(Span::styled(
                "  [↑/↓] Navigate   [↵] Select   [Esc] Close  ",
                Style::default().fg(Color::DarkGray),
            ));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let sections = Layout::vertical([
            Constraint::Length(2), // search bar
            Constraint::Length(1), // sep
            Constraint::Min(0),    // list
        ])
        .split(inner);

        // Search bar
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("  Search: ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!("{}▌", fs.client_picker_filter),
                    Style::default().fg(Color::White),
                ),
            ]))
            .block(
                Block::default()
                    .borders(Borders::BOTTOM)
                    .border_style(Style::default().fg(Color::DarkGray)),
            ),
            sections[0],
        );

        let filtered = self.filtered_clients(&fs.client_picker_filter);

        if filtered.is_empty() {
            frame.render_widget(
                Paragraph::new(if self.clients.is_empty() {
                    Span::styled(
                        "  No clients loaded — navigate to Clients section first",
                        Style::default().fg(Color::Red),
                    )
                } else {
                    Span::styled(
                        "  No matching clients",
                        Style::default().fg(Color::DarkGray),
                    )
                }),
                sections[2],
            );
            return;
        }

        let header = Row::new(vec![
            order_cell("ACCOUNT #",  Color::Cyan),
            order_cell("FULL NAME",  Color::Cyan),
            order_cell("CDS #",      Color::Cyan),
            order_cell("PHONE",      Color::Cyan),
            order_cell("KYC STATUS", Color::Cyan),
        ])
        .bottom_margin(1);

        let rows_v: Vec<Row> = filtered
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let sel      = i == fs.client_picker_cursor;
                let full     = format!("{} {}", c.first_name, c.last_name);
                let cds      = c.cds_number.as_deref().unwrap_or("—");
                let phone    = c.phone_primary.as_str();
                let kyc      = c.kyc_status.to_string();
                let kyc_col  = match kyc.as_str() {
                    "Approved" => Color::Green,
                    "Pending"  => Color::Yellow,
                    "Rejected" => Color::Red,
                    _          => Color::DarkGray,
                };

                Row::new(vec![
                    Cell::from(c.account_number.clone())
                        .style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
                    Cell::from(full)
                        .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                    Cell::from(cds.to_string())
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(phone.to_string())
                        .style(Style::default().fg(Color::Gray)),
                    Cell::from(kyc)
                        .style(Style::default().fg(kyc_col).add_modifier(Modifier::BOLD)),
                ])
                .style(if sel {
                    Style::default().bg(Color::Rgb(20, 55, 30))
                } else {
                    Style::default()
                })
            })
            .collect();

        frame.render_widget(
            Table::new(rows_v, [
                Constraint::Length(14),
                Constraint::Min(22),
                Constraint::Length(14),
                Constraint::Length(16),
                Constraint::Length(12),
            ])
            .header(header)
            .column_spacing(1),
            sections[2],
        );
    }

    fn render_cancel_confirm(&self, frame: &mut Frame, area: Rect, order_num: &str) {
        let popup = centered_rect(50, 22, area);
        frame.render_widget(Clear, popup);

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red))
            .title(Span::styled(
                " Cancel Order ",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ));
        let inner = block.inner(popup);
        frame.render_widget(block, popup);

        let rows = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(inner);

        frame.render_widget(
            Paragraph::new(format!(
                "  Cancel order {} and notify DSE?\n  This action cannot be undone.",
                order_num
            ))
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::White)),
            rows[1],
        );

        let btn_cols = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(rows[3]);

        frame.render_widget(
            Paragraph::new(Span::styled(
                "   [ Y ] Yes, Cancel",
                Style::default()
                    .fg(Color::White)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center),
            btn_cols[0],
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                "   [ N ] Keep Order ",
                Style::default().fg(Color::DarkGray),
            ))
            .alignment(Alignment::Center),
            btn_cols[1],
        );
    }
}

// ── helpers ───────────────────────────────────────────────────────────────────

fn status_badge(status: &OrderStatus) -> (&'static str, Color, &'static str) {
    match status {
        OrderStatus::Submitted          => ("⟳", Color::Yellow,   "Submitted"),
        OrderStatus::Fulfilled          => ("✓", Color::Green,    "Fulfilled"),
        OrderStatus::PartiallyFulfilled => ("◑", Color::Cyan,     "Partial"),
        OrderStatus::Failed             => ("✗", Color::Red,      "Failed"),
        OrderStatus::Cancelled          => ("✗", Color::DarkGray, "Cancelled"),
    }
}

fn order_cell(label: &str, color: Color) -> Cell<'static> {
    Cell::from(label.to_string()).style(Style::default().fg(color).add_modifier(Modifier::BOLD))
}

fn detail_row<'a>(label: &'static str, value: &str) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("  {:<20}", label), Style::default().fg(Color::DarkGray)),
        Span::styled(value.to_string(), Style::default().fg(Color::White)),
    ])
}

fn detail_row_bold<'a>(label: &'static str, value: &str) -> Line<'a> {
    Line::from(vec![
        Span::styled(
            format!("  {:<20}", label),
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            value.to_string(),
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn detail_sep<'a>() -> Line<'a> {
    Line::from(Span::styled(
        "  ─────────────────────────────────────────",
        Style::default().fg(Color::DarkGray),
    ))
}

fn blank_row<'a>() -> Line<'a> {
    Line::from("")
}

fn form_rule(frame: &mut Frame, area: Rect) {
    frame.render_widget(
        Paragraph::new("─".repeat(300)).style(Style::default().fg(Color::DarkGray)),
        area,
    );
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vert = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(area);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(vert[1])[1]
}

fn fmt_money(v: f64) -> String {
    let abs = v.abs() as u64;
    let cents = ((v.abs() * 100.0) as u64) % 100;
    let whole = format_thousands(abs);
    format!("{}.{:02}", whole, cents)
}

fn format_thousands(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::new();
    let len = bytes.len();
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 && (len - i) % 3 == 0 { out.push(','); }
        out.push(*b as char);
    }
    out
}

fn fmt_vol(v: i64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1_000_000.0)
    } else if v >= 1_000 {
        format!("{:.1}K", v as f64 / 1_000.0)
    } else {
        format!("{v}")
    }
}
