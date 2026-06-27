use brokerage_app::clients::ClientFormData;
use brokerage_core::entities::client::Client;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Clear, Paragraph, Row, Table},
};
use uuid::Uuid;

use crate::data::countries::filter_countries;

// ── field definitions ─────────────────────────────────────────────────────────

enum InputType {
    Text,
    Date,
    Select(&'static [&'static str]),
    Country,
    Toggle,
}

struct FieldDef {
    label: &'static str,
    hint: &'static str,
    required: bool,
    input: InputType,
}

macro_rules! field {
    (text, $label:expr, $hint:expr, $req:expr) => {
        FieldDef { label: $label, hint: $hint, required: $req, input: InputType::Text }
    };
    (date, $label:expr) => {
        FieldDef { label: $label, hint: "(YYYY-MM-DD)", required: true, input: InputType::Date }
    };
    (date_opt, $label:expr) => {
        FieldDef { label: $label, hint: "(YYYY-MM-DD, optional)", required: false, input: InputType::Date }
    };
    (select, $label:expr, $opts:expr) => {
        FieldDef { label: $label, hint: "  [←→] Change", required: false, input: InputType::Select($opts) }
    };
    (select_req, $label:expr, $opts:expr) => {
        FieldDef { label: $label, hint: "  [←→] Change", required: true, input: InputType::Select($opts) }
    };
    (country, $label:expr) => {
        FieldDef { label: $label, hint: "  [↵] Pick country", required: true, input: InputType::Country }
    };
    (toggle, $label:expr) => {
        FieldDef { label: $label, hint: "  [Space] Toggle", required: false, input: InputType::Toggle }
    };
}

const GENDERS:    &[&str] = &["Male", "Female", "Other"];
const MARITAL:    &[&str] = &["Single", "Married", "Divorced", "Widowed"];
const ID_TYPES:   &[&str] = &["National ID (NIDA)", "Passport", "Voter ID", "Driver's License"];
const INCOME:     &[&str] = &["< TZS 1M", "TZS 1M–5M", "TZS 5M–20M", "TZS 20M–100M", "> TZS 100M"];
const RISKS:      &[&str] = &["Conservative", "Moderate", "Aggressive"];
const FUNDS_SRC:  &[&str] = &["Salary", "Business", "Inheritance", "Investment", "Other"];
const BANK_TYPES: &[&str] = &["Savings", "Current", "Call"];
const NOK_REL:    &[&str] = &["Spouse", "Parent", "Child", "Sibling", "Other"];
const KYC_OPTS:   &[&str] = &["Pending", "Approved", "Rejected"];

static FORM_FIELDS: &[FieldDef] = &[
    // 0-10  Personal Details
    field!(text, "First Name",          "",           true),
    field!(text, "Middle Name",         "(optional)", false),
    field!(text, "Last Name",           "",           true),
    field!(date, "Date of Birth"),
    field!(select_req, "Gender",          GENDERS),
    field!(select_req, "Marital Status",  MARITAL),
    field!(country, "Nationality"),
    field!(country, "Country of Residence"),
    field!(text, "Occupation",          "(optional)", false),
    field!(text, "Employer",            "(optional)", false),
    field!(select, "Annual Income",       INCOME),
    // 11-16  Identity Documents
    field!(select_req, "ID Type",          ID_TYPES),
    field!(text, "ID Number / NIDA",    "",           true),
    field!(text, "NIDA Number",         "(20 digits, optional)", false),
    field!(text, "Passport Number",     "(optional)", false),
    field!(date_opt, "ID Expiry Date"),
    field!(text, "TIN Number",          "(optional)", false),
    // 17-21  CDS & Trading
    field!(text, "CDS Number",          "(CDSC account, optional)", false),
    field!(select_req, "Risk Profile",     RISKS),
    field!(text, "Investment Purpose",  "(optional)", false),
    field!(select, "Source of Funds",     FUNDS_SRC),
    field!(toggle, "Politically Exposed Person (PEP)"),
    // 22-28  Contact
    field!(text, "Email",               "(optional)", false),
    field!(text, "Phone (Primary)",     "",           true),
    field!(text, "Phone (Secondary)",   "(optional)", false),
    field!(text, "Physical Address",    "(optional)", false),
    field!(text, "Region / District",   "(optional)", false),
    field!(text, "Postal Code",         "(optional)", false),
    field!(text, "PO Box",              "(optional)", false),
    // 29-32  Banking
    field!(text, "Bank Name",           "(optional)", false),
    field!(text, "Bank Branch",         "(optional)", false),
    field!(text, "Bank Account Number", "(optional)", false),
    field!(select, "Bank Account Type",   BANK_TYPES),
    // 33-36  Next of Kin
    field!(text, "NOK Full Name",       "(optional)", false),
    field!(select, "NOK Relationship",    NOK_REL),
    field!(text, "NOK Phone",           "(optional)", false),
    field!(text, "NOK Email",           "(optional)", false),
    // 37-38  Status
    field!(select_req, "KYC Status",       KYC_OPTS),
    field!(text, "Notes",               "(optional)", false),
];

const TOTAL_FIELDS: usize = 39;

const SECTIONS: &[&str] = &[
    "Personal Details",
    "Identity Documents",
    "CDS & Trading",
    "Contact Information",
    "Banking & Settlement",
    "Next of Kin",
    "Status & Notes",
];

// section start indices (last element = TOTAL_FIELDS sentinel)
const SECTION_STARTS: &[usize] = &[0, 11, 17, 22, 29, 33, 37, 39];

fn field_section(idx: usize) -> usize {
    SECTION_STARTS
        .windows(2)
        .position(|w| idx >= w[0] && idx < w[1])
        .unwrap_or(0)
}

fn section_start(s: usize) -> usize {
    SECTION_STARTS[s.min(SECTIONS.len() - 1)]
}

fn section_end(s: usize) -> usize {
    SECTION_STARTS[(s + 1).min(SECTIONS.len())]
}

// ── form values  ──────────────────────────────────────────────────────────────

fn client_to_values(c: &Client) -> Vec<String> {
    vec![
        c.first_name.clone(),
        c.middle_name.clone().unwrap_or_default(),
        c.last_name.clone(),
        c.date_of_birth.format("%Y-%m-%d").to_string(),
        c.gender.to_string(),
        c.marital_status.to_string(),
        c.nationality.clone(),
        c.country_of_residence.clone(),
        c.occupation.clone().unwrap_or_default(),
        c.employer_name.clone().unwrap_or_default(),
        c.annual_income.clone().unwrap_or_default(),
        c.id_type.to_string(),
        c.id_number.clone(),
        c.nida_number.clone().unwrap_or_default(),
        c.passport_number.clone().unwrap_or_default(),
        c.id_expiry_date
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
        c.tin_number.clone().unwrap_or_default(),
        c.cds_number.clone().unwrap_or_default(),
        c.risk_profile.to_string(),
        c.investment_purpose.clone().unwrap_or_default(),
        c.source_of_funds.clone().unwrap_or_default(),
        if c.is_pep { "Yes".to_string() } else { "No".to_string() },
        c.email.clone().unwrap_or_default(),
        c.phone_primary.clone(),
        c.phone_secondary.clone().unwrap_or_default(),
        c.physical_address.clone().unwrap_or_default(),
        c.region.clone().unwrap_or_default(),
        c.postal_code.clone().unwrap_or_default(),
        c.po_box.clone().unwrap_or_default(),
        c.bank_name.clone().unwrap_or_default(),
        c.bank_branch.clone().unwrap_or_default(),
        c.bank_account_number.clone().unwrap_or_default(),
        c.bank_account_type.clone().unwrap_or_default(),
        c.nok_name.clone().unwrap_or_default(),
        c.nok_relationship.clone().unwrap_or_default(),
        c.nok_phone.clone().unwrap_or_default(),
        c.nok_email.clone().unwrap_or_default(),
        c.kyc_status.to_string(),
        c.notes.clone().unwrap_or_default(),
    ]
}

fn values_to_form_data(v: &[String]) -> ClientFormData {
    let g = |i: usize| v.get(i).cloned().unwrap_or_default();
    ClientFormData {
        first_name: g(0),
        middle_name: g(1),
        last_name: g(2),
        date_of_birth: g(3),
        gender: g(4),
        marital_status: g(5),
        nationality: g(6),
        country_of_residence: g(7),
        occupation: g(8),
        employer_name: g(9),
        annual_income: g(10),
        id_type: g(11),
        id_number: g(12),
        nida_number: g(13),
        passport_number: g(14),
        id_expiry_date: g(15),
        tin_number: g(16),
        cds_number: g(17),
        risk_profile: g(18),
        investment_purpose: g(19),
        source_of_funds: g(20),
        is_pep: g(21),
        email: g(22),
        phone_primary: g(23),
        phone_secondary: g(24),
        physical_address: g(25),
        region: g(26),
        postal_code: g(27),
        po_box: g(28),
        bank_name: g(29),
        bank_branch: g(30),
        bank_account_number: g(31),
        bank_account_type: g(32),
        nok_name: g(33),
        nok_relationship: g(34),
        nok_phone: g(35),
        nok_email: g(36),
        kyc_status: g(37),
        notes: g(38),
    }
}

// ── state types ───────────────────────────────────────────────────────────────

pub enum ClientsAction {
    Create(Box<ClientFormData>),
    Update(Uuid, Box<ClientFormData>),
    Delete(Uuid),
}

pub enum FormMode {
    Create,
    Edit(Uuid),
}

pub struct PickerState {
    pub search: String,
    pub cursor: usize,
    pub scroll: usize,
    pub for_field: usize,
}

impl PickerState {
    fn new(for_field: usize) -> Self {
        Self { search: String::new(), cursor: 0, scroll: 0, for_field }
    }

    fn filtered(&self) -> Vec<&'static str> {
        filter_countries(&self.search)
    }
}

pub struct FormState {
    pub mode: FormMode,
    pub values: Vec<String>,
    pub active_field: usize,
    pub picker: Option<PickerState>,
    pub error: Option<String>,
}

impl FormState {
    fn new_create() -> Self {
        let mut values = vec![String::new(); TOTAL_FIELDS];
        // Sensible defaults
        values[4]  = "Male".to_string();         // gender
        values[5]  = "Single".to_string();        // marital status
        values[6]  = "Tanzania".to_string();      // nationality
        values[7]  = "Tanzania".to_string();      // country of residence
        values[11] = "National ID (NIDA)".to_string();
        values[18] = "Moderate".to_string();      // risk profile
        values[21] = "No".to_string();            // is_pep
        values[37] = "Pending".to_string();       // kyc_status
        Self { mode: FormMode::Create, values, active_field: 0, picker: None, error: None }
    }

    fn new_edit(client: &Client) -> Self {
        Self {
            mode: FormMode::Edit(client.id),
            values: client_to_values(client),
            active_field: 0,
            picker: None,
            error: None,
        }
    }

    fn current_section(&self) -> usize {
        field_section(self.active_field)
    }

    fn next_field(&mut self) {
        if self.active_field + 1 < TOTAL_FIELDS {
            self.active_field += 1;
        }
    }

    fn prev_field(&mut self) {
        if self.active_field > 0 {
            self.active_field -= 1;
        }
    }

    fn next_section(&mut self) {
        let sec = self.current_section();
        if sec + 1 < SECTIONS.len() {
            self.active_field = section_start(sec + 1);
        }
    }

    fn prev_section(&mut self) {
        let sec = self.current_section();
        if sec > 0 {
            self.active_field = section_start(sec - 1);
        }
    }

    fn cycle_select_fwd(&mut self) {
        let fd = &FORM_FIELDS[self.active_field];
        if let InputType::Select(opts) = &fd.input {
            let cur = opts.iter().position(|&o| o == self.values[self.active_field]).unwrap_or(0);
            self.values[self.active_field] = opts[(cur + 1) % opts.len()].to_string();
        }
    }

    fn cycle_select_back(&mut self) {
        let fd = &FORM_FIELDS[self.active_field];
        if let InputType::Select(opts) = &fd.input {
            let cur = opts.iter().position(|&o| o == self.values[self.active_field]).unwrap_or(0);
            let prev = if cur == 0 { opts.len() - 1 } else { cur - 1 };
            self.values[self.active_field] = opts[prev].to_string();
        }
    }

    fn toggle(&mut self) {
        if matches!(FORM_FIELDS[self.active_field].input, InputType::Toggle) {
            self.values[self.active_field] =
                if self.values[self.active_field] == "Yes" { "No".to_string() } else { "Yes".to_string() };
        }
    }

    fn push_char(&mut self, c: char) {
        self.values[self.active_field].push(c);
    }

    fn pop_char(&mut self) {
        self.values[self.active_field].pop();
    }

    fn open_picker(&mut self) {
        self.picker = Some(PickerState::new(self.active_field));
    }
}

pub enum ClientsMode {
    List,
    Detail(usize),
    Form(FormState),
    Confirm { id: Uuid, name: String },
}

pub struct ClientsScreen {
    pub mode: ClientsMode,
    pub clients: Vec<Client>,
    pub list_cursor: usize,
    pub error: Option<String>,
    pub needs_load: bool,
    last_area: Rect,
}

impl ClientsScreen {
    pub fn new() -> Self {
        Self {
            mode: ClientsMode::List,
            clients: Vec::new(),
            list_cursor: 0,
            error: None,
            needs_load: true,
            last_area: Rect::default(),
        }
    }

    pub fn set_clients(&mut self, clients: Vec<Client>) {
        self.clients = clients;
        if self.list_cursor >= self.clients.len() && !self.clients.is_empty() {
            self.list_cursor = self.clients.len() - 1;
        }
        self.error = None;
    }

    pub fn on_save_success(&mut self, _: &Client) {
        self.mode = ClientsMode::List;
        self.needs_load = true;
    }

    pub fn on_delete_success(&mut self) {
        self.mode = ClientsMode::List;
        self.needs_load = true;
    }

    pub fn set_error(&mut self, err: String) {
        if let ClientsMode::Form(ref mut fs) = self.mode {
            fs.error = Some(err);
        } else {
            self.error = Some(err);
        }
    }

    pub fn start_new(&mut self) {
        self.mode = ClientsMode::Form(FormState::new_create());
    }

    pub fn start_edit(&mut self) {
        if let Some(c) = self.clients.get(self.list_cursor) {
            self.mode = ClientsMode::Form(FormState::new_edit(c));
        }
    }

    pub fn start_delete(&mut self) {
        if let Some(c) = self.clients.get(self.list_cursor) {
            let id = c.id;
            let name = c.full_name();
            self.mode = ClientsMode::Confirm { id, name };
        }
    }

    pub fn request_refresh(&mut self) {
        self.needs_load = true;
    }

    // ── key dispatch ──────────────────────────────────────────────────────────

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<ClientsAction> {
        // Global: Ctrl+C passthrough (handled by App)
        match &mut self.mode {
            ClientsMode::List => self.handle_list_key(key),
            ClientsMode::Detail(_) => self.handle_detail_key(key),
            ClientsMode::Form(_) => self.handle_form_key(key),
            ClientsMode::Confirm { .. } => self.handle_confirm_key(key),
        }
    }

    fn handle_list_key(&mut self, key: KeyEvent) -> Option<ClientsAction> {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                if self.list_cursor > 0 { self.list_cursor -= 1; }
                self.error = None;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.list_cursor + 1 < self.clients.len() {
                    self.list_cursor += 1;
                }
                self.error = None;
            }
            KeyCode::Enter => {
                if !self.clients.is_empty() {
                    self.mode = ClientsMode::Detail(self.list_cursor);
                }
            }
            KeyCode::Char('n') => {
                self.mode = ClientsMode::Form(FormState::new_create());
            }
            KeyCode::Char('e') => {
                if let Some(c) = self.clients.get(self.list_cursor) {
                    self.mode = ClientsMode::Form(FormState::new_edit(c));
                }
            }
            KeyCode::Char('d') => {
                if let Some(c) = self.clients.get(self.list_cursor) {
                    let id = c.id;
                    let name = c.full_name();
                    self.mode = ClientsMode::Confirm { id, name };
                }
            }
            KeyCode::Char('r') => {
                self.needs_load = true;
            }
            _ => {}
        }
        None
    }

    fn handle_detail_key(&mut self, key: KeyEvent) -> Option<ClientsAction> {
        match key.code {
            KeyCode::Esc => { self.mode = ClientsMode::List; }
            KeyCode::Char('e') => {
                if let ClientsMode::Detail(idx) = self.mode {
                    if let Some(c) = self.clients.get(idx) {
                        self.mode = ClientsMode::Form(FormState::new_edit(c));
                    }
                }
            }
            KeyCode::Char('d') => {
                if let ClientsMode::Detail(idx) = self.mode {
                    if let Some(c) = self.clients.get(idx) {
                        let id = c.id;
                        let name = c.full_name();
                        self.mode = ClientsMode::Confirm { id, name };
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn handle_form_key(&mut self, key: KeyEvent) -> Option<ClientsAction> {
        let ClientsMode::Form(ref mut fs) = self.mode else { return None; };

        // If picker is open, route keys to it
        if fs.picker.is_some() {
            let result = handle_picker_key(fs.picker.as_mut().unwrap(), key);
            match result {
                PickerEvent::Selected(v) => {
                    let fi = fs.picker.as_ref().unwrap().for_field;
                    fs.values[fi] = v.to_string();
                    fs.picker = None;
                }
                PickerEvent::Cancelled => { fs.picker = None; }
                PickerEvent::None => {}
            }
            return None;
        }

        match key.code {
            KeyCode::Esc => {
                self.mode = ClientsMode::List;
                return None;
            }
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                return self.submit_form();
            }
            KeyCode::Tab | KeyCode::Down => {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.next_field(); }
            }
            KeyCode::BackTab | KeyCode::Up => {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.prev_field(); }
            }
            KeyCode::PageDown => {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.next_section(); }
            }
            KeyCode::PageUp => {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.prev_section(); }
            }
            KeyCode::Right => {
                if let ClientsMode::Form(ref mut fs) = self.mode {
                    match &FORM_FIELDS[fs.active_field].input {
                        InputType::Select(_) => fs.cycle_select_fwd(),
                        InputType::Toggle => fs.toggle(),
                        _ => {}
                    }
                }
            }
            KeyCode::Left => {
                if let ClientsMode::Form(ref mut fs) = self.mode {
                    match &FORM_FIELDS[fs.active_field].input {
                        InputType::Select(_) => fs.cycle_select_back(),
                        _ => {}
                    }
                }
            }
            KeyCode::Char(' ') => {
                if let ClientsMode::Form(ref mut fs) = self.mode {
                    match &FORM_FIELDS[fs.active_field].input {
                        InputType::Toggle => fs.toggle(),
                        InputType::Text | InputType::Date => fs.push_char(' '),
                        _ => {}
                    }
                }
            }
            KeyCode::Enter => {
                if let ClientsMode::Form(ref mut fs) = self.mode {
                    match &FORM_FIELDS[fs.active_field].input {
                        InputType::Country => fs.open_picker(),
                        InputType::Select(_) => fs.cycle_select_fwd(),
                        _ => fs.next_field(),
                    }
                }
            }
            KeyCode::Backspace => {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.pop_char(); }
            }
            KeyCode::Char(c) => {
                if let ClientsMode::Form(ref mut fs) = self.mode {
                    match &FORM_FIELDS[fs.active_field].input {
                        InputType::Text | InputType::Date => fs.push_char(c),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) -> Option<ClientsAction> {
        let ClientsMode::Confirm { id, .. } = self.mode else { return None; };
        match key.code {
            KeyCode::Char('y') | KeyCode::Enter => {
                self.mode = ClientsMode::List;
                return Some(ClientsAction::Delete(id));
            }
            KeyCode::Char('n') | KeyCode::Esc => {
                self.mode = ClientsMode::List;
            }
            _ => {}
        }
        None
    }

    fn submit_form(&mut self) -> Option<ClientsAction> {
        let ClientsMode::Form(ref fs) = self.mode else { return None; };
        let data = values_to_form_data(&fs.values);

        if let Err(e) = data.validate() {
            if let ClientsMode::Form(ref mut fs) = self.mode {
                fs.error = Some(e);
            }
            return None;
        }

        let action = match &fs.mode {
            FormMode::Create => ClientsAction::Create(Box::new(data)),
            FormMode::Edit(id) => ClientsAction::Update(*id, Box::new(data)),
        };
        Some(action)
    }

    // ── rendering ─────────────────────────────────────────────────────────────

    pub fn render(&mut self, frame: &mut Frame, area: Rect) {
        self.last_area = area;
        match self.mode {
            ClientsMode::List => self.render_list(frame, area),
            ClientsMode::Detail(_) => self.render_detail(frame, area),
            ClientsMode::Form(_) => self.render_form(frame, area),
            ClientsMode::Confirm { .. } => self.render_confirm(frame, area),
        }
    }

    // ── list view ─────────────────────────────────────────────────────────────

    fn render_list(&self, frame: &mut Frame, area: Rect) {
        let rows = Layout::vertical([
            Constraint::Length(1),  // title + action hints
            Constraint::Length(1),  // gap
            Constraint::Min(0),
        ])
        .split(area);

        // title row
        let right_hint = "  [n] New  [e] Edit  [d] Delete  [r] Refresh  [↵] View";
        let right_len = right_hint.chars().count() as u16;
        let halves = Layout::horizontal([Constraint::Min(0), Constraint::Length(right_len)])
            .split(rows[0]);

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("Clients", Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
                Span::styled(
                    "  ─────────────────────────────────────────",
                    Style::default().fg(Color::DarkGray),
                ),
            ])),
            halves[0],
        );
        frame.render_widget(
            Paragraph::new(right_hint).style(Style::default().fg(Color::DarkGray)),
            halves[1],
        );

        // error banner
        if let Some(err) = &self.error {
            frame.render_widget(
                Paragraph::new(err.as_str()).style(Style::default().fg(Color::Red)),
                rows[1],
            );
        }

        if self.clients.is_empty() {
            frame.render_widget(
                Paragraph::new("No clients yet.  Press [n] to register the first client.")
                    .alignment(Alignment::Center)
                    .style(Style::default().fg(Color::DarkGray)),
                rows[2],
            );
            return;
        }

        let header = Row::new(vec![
            styled_cell("#",         Color::Cyan),
            styled_cell("NAME",      Color::Cyan),
            styled_cell("ACCOUNT",   Color::Cyan),
            styled_cell("CDS",       Color::Cyan),
            styled_cell("PHONE",     Color::Cyan),
            styled_cell("NIDA",      Color::Cyan),
            styled_cell("KYC",       Color::Cyan),
            styled_cell("STATUS",    Color::Cyan),
        ])
        .bottom_margin(1);

        let table_rows: Vec<Row> = self
            .clients
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let selected = i == self.list_cursor;
                let row_style = if selected {
                    Style::default().bg(Color::DarkGray)
                } else {
                    Style::default()
                };
                let kyc_color = match c.kyc_status {
                    brokerage_core::entities::client::KycStatus::Approved => Color::Green,
                    brokerage_core::entities::client::KycStatus::Rejected => Color::Red,
                    brokerage_core::entities::client::KycStatus::Pending => Color::Yellow,
                };
                let st_color = match c.status {
                    brokerage_core::entities::client::ClientStatus::Active => Color::Green,
                    brokerage_core::entities::client::ClientStatus::Suspended => Color::Red,
                    brokerage_core::entities::client::ClientStatus::Closed => Color::DarkGray,
                    brokerage_core::entities::client::ClientStatus::Pending => Color::Yellow,
                };
                Row::new(vec![
                    Cell::from(format!("{}", i + 1)).style(Style::default().fg(Color::DarkGray)),
                    Cell::from(c.full_name()).style(
                        Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                    ),
                    Cell::from(c.account_number.clone()).style(Style::default().fg(Color::Gray)),
                    Cell::from(c.cds_number.clone().unwrap_or_else(|| "—".to_string()))
                        .style(Style::default().fg(Color::DarkGray)),
                    Cell::from(c.phone_primary.clone()).style(Style::default().fg(Color::Gray)),
                    Cell::from(c.nida_number.clone().unwrap_or_else(|| "—".to_string()))
                        .style(Style::default().fg(Color::DarkGray)),
                    Cell::from(c.kyc_status.to_string())
                        .style(Style::default().fg(kyc_color).add_modifier(Modifier::BOLD)),
                    Cell::from(c.status.to_string())
                        .style(Style::default().fg(st_color)),
                ])
                .style(row_style)
            })
            .collect();

        frame.render_widget(
            Table::new(table_rows, [
                Constraint::Length(4),
                Constraint::Min(18),
                Constraint::Length(12),
                Constraint::Length(12),
                Constraint::Length(16),
                Constraint::Length(22),
                Constraint::Length(10),
                Constraint::Length(10),
            ])
            .header(header)
            .column_spacing(1),
            rows[2],
        );
    }

    // ── detail view ───────────────────────────────────────────────────────────

    fn render_detail(&self, frame: &mut Frame, area: Rect) {
        let idx = if let ClientsMode::Detail(i) = self.mode { i } else { return; };
        let Some(c) = self.clients.get(idx) else { return; };

        let rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .split(area);

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    c.full_name(),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  —  {}  —  {}", c.account_number, c.status),
                    Style::default().fg(Color::DarkGray),
                ),
            ])),
            rows[0],
        );
        frame.render_widget(
            Paragraph::new("[Esc] Back  [e] Edit  [d] Delete")
                .style(Style::default().fg(Color::DarkGray)),
            rows[1],
        );

        // Two-column detail layout
        let cols = Layout::horizontal([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(rows[2]);

        let left_items: &[(&str, String)] = &[
            ("Full Name",      c.full_name()),
            ("Date of Birth",  c.date_of_birth.format("%Y-%m-%d").to_string()),
            ("Gender",         c.gender.to_string()),
            ("Marital Status", c.marital_status.to_string()),
            ("Nationality",    c.nationality.clone()),
            ("Country",        c.country_of_residence.clone()),
            ("Occupation",     c.occupation.clone().unwrap_or_else(|| "—".to_string())),
            ("Employer",       c.employer_name.clone().unwrap_or_else(|| "—".to_string())),
            ("ID Type",        c.id_type.to_string()),
            ("ID Number",      c.id_number.clone()),
            ("NIDA",           c.nida_number.clone().unwrap_or_else(|| "—".to_string())),
            ("TIN",            c.tin_number.clone().unwrap_or_else(|| "—".to_string())),
            ("CDS Number",     c.cds_number.clone().unwrap_or_else(|| "—".to_string())),
            ("Risk Profile",   c.risk_profile.to_string()),
            ("Is PEP",         if c.is_pep { "Yes".to_string() } else { "No".to_string() }),
        ];

        let right_items: &[(&str, String)] = &[
            ("Account",        c.account_number.clone()),
            ("KYC Status",     c.kyc_status.to_string()),
            ("Status",         c.status.to_string()),
            ("Email",          c.email.clone().unwrap_or_else(|| "—".to_string())),
            ("Phone",          c.phone_primary.clone()),
            ("Phone 2",        c.phone_secondary.clone().unwrap_or_else(|| "—".to_string())),
            ("Address",        c.physical_address.clone().unwrap_or_else(|| "—".to_string())),
            ("Region",         c.region.clone().unwrap_or_else(|| "—".to_string())),
            ("Bank",           c.bank_name.clone().unwrap_or_else(|| "—".to_string())),
            ("Bank Acc No",    c.bank_account_number.clone().unwrap_or_else(|| "—".to_string())),
            ("NOK Name",       c.nok_name.clone().unwrap_or_else(|| "—".to_string())),
            ("NOK Phone",      c.nok_phone.clone().unwrap_or_else(|| "—".to_string())),
            ("Source Funds",   c.source_of_funds.clone().unwrap_or_else(|| "—".to_string())),
            ("Notes",          c.notes.clone().unwrap_or_else(|| "—".to_string())),
            ("Registered",     c.created_at.format("%Y-%m-%d").to_string()),
        ];

        render_kv_list(frame, cols[0], left_items);
        render_kv_list(frame, cols[1], right_items);
    }

    // ── form view ─────────────────────────────────────────────────────────────

    fn render_form(&self, frame: &mut Frame, area: Rect) {
        let ClientsMode::Form(ref fs) = self.mode else { return; };
        let title = match &fs.mode {
            FormMode::Create => " New Client Registration ".to_string(),
            FormMode::Edit(_) => " Edit Client ".to_string(),
        };

        // Layout: title(1) + section-tabs(1) + sep(1) + fields(min) + status(1)
        let layout = Layout::vertical([
            Constraint::Length(1),  // header line
            Constraint::Length(1),  // section tabs
            Constraint::Length(1),  // separator
            Constraint::Min(0),     // field area
            Constraint::Length(1),  // status bar
        ])
        .split(area);

        // Header
        let right = " [Esc] Cancel  [Ctrl+S] Save ";
        let right_len = right.chars().count() as u16;
        let header_halves =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(right_len)])
                .split(layout[0]);
        frame.render_widget(
            Paragraph::new(title.as_str())
                .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
            header_halves[0],
        );
        frame.render_widget(
            Paragraph::new(right).style(Style::default().fg(Color::DarkGray)),
            header_halves[1],
        );

        // Section tabs
        let active_sec = fs.current_section();
        let tab_line: Vec<Span> = SECTIONS
            .iter()
            .enumerate()
            .flat_map(|(i, name)| {
                let label = format!(" {} ", name);
                let style = if i == active_sec {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
                } else {
                    Style::default().fg(Color::DarkGray)
                };
                let sep = if i + 1 < SECTIONS.len() {
                    Span::styled(" │ ", Style::default().fg(Color::DarkGray))
                } else {
                    Span::raw("")
                };
                vec![Span::styled(label, style), sep]
            })
            .collect();
        frame.render_widget(Paragraph::new(Line::from(tab_line)), layout[1]);

        // Separator
        let sep = "─".repeat(area.width as usize);
        frame.render_widget(
            Paragraph::new(sep.as_str()).style(Style::default().fg(Color::DarkGray)),
            layout[2],
        );

        // Error banner in field area (top row)
        let field_area = layout[3];
        if let Some(err) = &fs.error {
            let err_area = Rect { height: 1, ..field_area };
            frame.render_widget(
                Paragraph::new(err.as_str())
                    .style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                err_area,
            );
        }

        // Fields for current section
        let sec_start = section_start(active_sec);
        let sec_end = section_end(active_sec);
        let fields_in_sec = sec_end - sec_start;

        // How many fields fit? Each field = 3 rows (label + value+border + spacer)
        // Reserve 1 row for error if shown
        let reserve = if fs.error.is_some() { 1u16 } else { 0 };
        let usable_h = field_area.height.saturating_sub(reserve);
        let fields_per_view = (usable_h / 3) as usize;

        let active_local = fs.active_field.saturating_sub(sec_start);
        let scroll = if active_local < fields_per_view {
            0
        } else {
            active_local.saturating_sub(fields_per_view.saturating_sub(1))
        };

        let y_start = field_area.y + reserve;

        for slot in 0..fields_per_view {
            let local = scroll + slot;
            if local >= fields_in_sec {
                break;
            }
            let fi = sec_start + local;
            let active = fi == fs.active_field;

            let y = y_start + (slot as u16) * 3;
            if y + 2 >= field_area.y + field_area.height {
                break;
            }

            let label_area = Rect { x: field_area.x, y, width: field_area.width, height: 1 };
            let value_area = Rect { x: field_area.x, y: y + 1, width: field_area.width, height: 2 };

            let fd = &FORM_FIELDS[fi];
            let active_style = Style::default().fg(Color::Yellow);
            let idle_style = Style::default().fg(Color::DarkGray);
            let cur_style = if active { active_style } else { idle_style };

            // Label row
            let req_marker = if fd.required { " *" } else { "" };
            let label_text = format!("{}{}{}", fd.label, req_marker, fd.hint);
            frame.render_widget(
                Paragraph::new(label_text.as_str()).style(cur_style),
                label_area,
            );

            // Value display
            let val = &fs.values[fi];
            let display = match &fd.input {
                InputType::Toggle => {
                    if val == "Yes" { "✓  Yes".to_string() } else { "✗  No".to_string() }
                }
                InputType::Select(opts) => {
                    let idx = opts.iter().position(|&o| o == val).unwrap_or(0);
                    format!("  {}  ({}/{})", val, idx + 1, opts.len())
                }
                InputType::Country => {
                    if val.is_empty() { "  (select country)".to_string() } else { format!("  {val}") }
                }
                _ => val.clone(),
            };

            frame.render_widget(
                Paragraph::new(display.as_str())
                    .style(Style::default().fg(if active { Color::White } else { Color::Gray }))
                    .block(
                        Block::default()
                            .borders(Borders::BOTTOM)
                            .border_style(cur_style),
                    ),
                value_area,
            );
        }

        // Status bar
        let sec = active_sec + 1;
        let total_secs = SECTIONS.len();
        let field_num = (fs.active_field - sec_start) + 1;
        let status = format!(
            " [Tab] Next  [S-Tab] Prev  [PgDn/PgUp] Sections  [Ctrl+S] Save  Section {sec}/{total_secs}  Field {field_num}/{fields_in_sec}"
        );
        frame.render_widget(
            Paragraph::new(status.as_str()).style(Style::default().fg(Color::DarkGray)),
            layout[4],
        );

        // Render country picker overlay if open
        if let Some(picker) = &fs.picker {
            self.render_picker(frame, area, picker);
        }
    }

    fn render_picker(&self, frame: &mut Frame, area: Rect, picker: &PickerState) {
        let popup_w = area.width.min(50);
        let popup_h = area.height.min(20);
        let popup_x = area.x + (area.width.saturating_sub(popup_w)) / 2;
        let popup_y = area.y + (area.height.saturating_sub(popup_h)) / 2;
        let popup_area = Rect::new(popup_x, popup_y, popup_w, popup_h);

        frame.render_widget(Clear, popup_area);

        let block = Block::default()
            .title(Span::styled(
                " Select Country ",
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow));

        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        // Search bar: top 2 rows
        let inner_layout = Layout::vertical([
            Constraint::Length(1),  // search label
            Constraint::Length(1),  // search input
            Constraint::Length(1),  // separator
            Constraint::Min(0),     // list
        ])
        .split(inner);

        frame.render_widget(
            Paragraph::new("Search:").style(Style::default().fg(Color::DarkGray)),
            inner_layout[0],
        );
        frame.render_widget(
            Paragraph::new(picker.search.as_str())
                .style(Style::default().fg(Color::White))
                .block(
                    Block::default()
                        .borders(Borders::BOTTOM)
                        .border_style(Style::default().fg(Color::Yellow)),
                ),
            inner_layout[1],
        );

        let sep = "─".repeat(inner.width as usize);
        frame.render_widget(
            Paragraph::new(sep.as_str()).style(Style::default().fg(Color::DarkGray)),
            inner_layout[2],
        );

        let list_area = inner_layout[3];
        let filtered = picker.filtered();
        let visible_count = list_area.height as usize;

        let scroll = picker.scroll;
        for (i, country) in filtered.iter().skip(scroll).take(visible_count).enumerate() {
            let global_i = scroll + i;
            let selected = global_i == picker.cursor;
            let style = if selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
                    .bg(Color::DarkGray)
            } else {
                Style::default().fg(Color::White)
            };
            let prefix = if selected { "▸ " } else { "  " };
            let item_area =
                Rect { x: list_area.x, y: list_area.y + i as u16, width: list_area.width, height: 1 };
            frame.render_widget(
                Paragraph::new(format!("{prefix}{country}")).style(style),
                item_area,
            );
        }

        // Hint at bottom of popup
        let hint_area = Rect {
            x: popup_area.x + 1,
            y: popup_area.y + popup_area.height - 1,
            width: popup_area.width.saturating_sub(2),
            height: 1,
        };
        frame.render_widget(
            Paragraph::new("[↑↓] Navigate  [↵] Select  [Esc] Cancel")
                .style(Style::default().fg(Color::DarkGray)),
            hint_area,
        );
    }

    // ── delete confirm ────────────────────────────────────────────────────────

    fn render_confirm(&self, frame: &mut Frame, area: Rect) {
        let ClientsMode::Confirm { ref name, .. } = self.mode else { return; };
        let popup_w = 52u16.min(area.width);
        let popup_h = 5u16;
        let popup_x = area.x + (area.width.saturating_sub(popup_w)) / 2;
        let popup_y = area.y + (area.height.saturating_sub(popup_h)) / 2;
        let popup_area = Rect::new(popup_x, popup_y, popup_w, popup_h);

        frame.render_widget(Clear, popup_area);

        let block = Block::default()
            .title(Span::styled(
                " Confirm Delete ",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red));

        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        let msg_rows = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

        let msg = format!("Delete client \"{}\"?", name);
        frame.render_widget(
            Paragraph::new(msg.as_str())
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::White)),
            msg_rows[0],
        );
        frame.render_widget(
            Paragraph::new("This action cannot be undone.")
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::DarkGray)),
            msg_rows[1],
        );
        frame.render_widget(
            Paragraph::new("[y] Yes, delete   [n / Esc] Cancel")
                .alignment(Alignment::Center)
                .style(Style::default().fg(Color::Yellow)),
            msg_rows[2],
        );
    }
    // ── mouse handling ────────────────────────────────────────────────────────

    pub fn handle_mouse(&mut self, mouse: MouseEvent) -> Option<ClientsAction> {
        let col = mouse.column;
        let row = mouse.row;
        match self.mode {
            ClientsMode::List => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.mouse_list_click(col, row),
                MouseEventKind::ScrollDown => {
                    if self.list_cursor + 1 < self.clients.len() { self.list_cursor += 1; }
                    None
                }
                MouseEventKind::ScrollUp => {
                    if self.list_cursor > 0 { self.list_cursor -= 1; }
                    None
                }
                _ => None,
            },
            ClientsMode::Detail(_) => None,
            ClientsMode::Form(_) => match mouse.kind {
                MouseEventKind::Down(MouseButton::Left) => self.mouse_form_click(col, row),
                MouseEventKind::ScrollDown => {
                    if let ClientsMode::Form(ref mut fs) = self.mode { fs.next_field(); }
                    None
                }
                MouseEventKind::ScrollUp => {
                    if let ClientsMode::Form(ref mut fs) = self.mode { fs.prev_field(); }
                    None
                }
                _ => None,
            },
            ClientsMode::Confirm { .. } => {
                if let MouseEventKind::Down(MouseButton::Left) = mouse.kind {
                    self.mouse_confirm_click(col, row)
                } else {
                    None
                }
            }
        }
    }

    fn mouse_list_click(&mut self, _col: u16, row: u16) -> Option<ClientsAction> {
        let area = self.last_area;
        // Layout: [Length(1), Length(1), Min(0)] → table at y+2, header=2 rows
        let data_start = area.y + 4;
        if row < data_start { return None; }
        let idx = (row - data_start) as usize;
        if idx < self.clients.len() {
            if idx == self.list_cursor {
                self.mode = ClientsMode::Detail(self.list_cursor);
            } else {
                self.list_cursor = idx;
            }
        }
        None
    }

    fn mouse_form_click(&mut self, col: u16, row: u16) -> Option<ClientsAction> {
        let area = self.last_area;

        // Handle open picker first
        let picker_open = matches!(self.mode, ClientsMode::Form(ref fs) if fs.picker.is_some());
        if picker_open {
            let popup_w = area.width.min(50);
            let popup_h = area.height.min(20);
            let popup_x = area.x + (area.width.saturating_sub(popup_w)) / 2;
            let popup_y = area.y + (area.height.saturating_sub(popup_h)) / 2;
            let popup = Rect::new(popup_x, popup_y, popup_w, popup_h);

            if !clients_hit(popup, col, row) {
                if let ClientsMode::Form(ref mut fs) = self.mode { fs.picker = None; }
                return None;
            }

            // list area starts at inner_y + 3 (search_label + search_input + sep)
            let list_y = popup_y + 1 + 3;
            if row >= list_y {
                let slot = (row - list_y) as usize;
                // extract needed values before mutating
                let selection: Option<(usize, String)> =
                    if let ClientsMode::Form(ref fs) = self.mode {
                        if let Some(ref picker) = fs.picker {
                            let global = picker.scroll + slot;
                            let filtered = picker.filtered();
                            filtered.get(global).map(|c| (picker.for_field, c.to_string()))
                        } else { None }
                    } else { None };

                if let Some((fi, country)) = selection {
                    if let ClientsMode::Form(ref mut fs) = self.mode {
                        fs.values[fi] = country;
                        fs.picker = None;
                    }
                }
            }
            return None;
        }

        // Form layout: [Length(1), Length(1), Length(1), Min(0), Length(1)]
        // field_area starts at area.y + 3
        let field_area_y = area.y + 3;
        let field_area_h = area.height.saturating_sub(4);

        // Extract what we need from fs immutably
        let (reserve, fields_per_view, sec_start, fields_in_sec, scroll, active_field) =
            if let ClientsMode::Form(ref fs) = self.mode {
                let r = if fs.error.is_some() { 1u16 } else { 0 };
                let fpv = (field_area_h.saturating_sub(r) / 3) as usize;
                let sec = fs.current_section();
                let ss = section_start(sec);
                let fis = section_end(sec) - ss;
                let al = fs.active_field.saturating_sub(ss);
                let scr = if al < fpv { 0 } else { al.saturating_sub(fpv.saturating_sub(1)) };
                (r, fpv, ss, fis, scr, fs.active_field)
            } else { return None; };

        let y_start = field_area_y + reserve;

        let mut clicked_fi: Option<usize> = None;
        for slot in 0..fields_per_view {
            let local = scroll + slot;
            if local >= fields_in_sec { break; }
            let fi = sec_start + local;
            let y = y_start + (slot as u16) * 3;
            if row >= y && row < y + 3 && col >= area.x && col < area.x + area.width {
                clicked_fi = Some(fi);
                break;
            }
        }
        let _ = active_field; // suppress unused warning

        if let Some(fi) = clicked_fi {
            if let ClientsMode::Form(ref mut fs) = self.mode {
                fs.active_field = fi;
                if matches!(FORM_FIELDS[fi].input, InputType::Country) {
                    fs.open_picker();
                }
            }
        }

        None
    }

    fn mouse_confirm_click(&mut self, col: u16, row: u16) -> Option<ClientsAction> {
        let id = if let ClientsMode::Confirm { id, .. } = self.mode { id } else { return None; };
        let area = self.last_area;

        let popup_w = 52u16.min(area.width);
        let popup_h = 5u16;
        let popup_x = area.x + (area.width.saturating_sub(popup_w)) / 2;
        let popup_y = area.y + (area.height.saturating_sub(popup_h)) / 2;
        let popup = Rect::new(popup_x, popup_y, popup_w, popup_h);

        if !clients_hit(popup, col, row) { return None; }

        // inner of border block: inner_y = popup_y+1, buttons at inner_y+2
        let btn_row = popup_y + 3;
        if row == btn_row {
            let mid = popup_x + popup_w / 2;
            self.mode = ClientsMode::List;
            if col < mid {
                return Some(ClientsAction::Delete(id));
            }
        }
        None
    }
}

// ── picker key handling ───────────────────────────────────────────────────────

enum PickerEvent {
    Selected(&'static str),
    Cancelled,
    None,
}

fn handle_picker_key(picker: &mut PickerState, key: KeyEvent) -> PickerEvent {
    match key.code {
        KeyCode::Esc => PickerEvent::Cancelled,
        KeyCode::Enter => {
            let filtered = picker.filtered();
            if let Some(country) = filtered.get(picker.cursor) {
                PickerEvent::Selected(country)
            } else {
                PickerEvent::Cancelled
            }
        }
        KeyCode::Up | KeyCode::Char('k') => {
            if picker.cursor > 0 {
                picker.cursor -= 1;
                if picker.cursor < picker.scroll {
                    picker.scroll = picker.cursor;
                }
            }
            PickerEvent::None
        }
        KeyCode::Down | KeyCode::Char('j') => {
            let max = picker.filtered().len().saturating_sub(1);
            if picker.cursor < max {
                picker.cursor += 1;
                // Visible area height ~14 (popup 20 - block/search overhead)
                if picker.cursor >= picker.scroll + 14 {
                    picker.scroll = picker.cursor.saturating_sub(13);
                }
            }
            PickerEvent::None
        }
        KeyCode::Backspace => {
            picker.search.pop();
            picker.cursor = 0;
            picker.scroll = 0;
            PickerEvent::None
        }
        KeyCode::Char(c) => {
            picker.search.push(c);
            picker.cursor = 0;
            picker.scroll = 0;
            PickerEvent::None
        }
        _ => PickerEvent::None,
    }
}

// ── private helpers ───────────────────────────────────────────────────────────

fn clients_hit(rect: Rect, col: u16, row: u16) -> bool {
    rect.width > 0 && rect.height > 0
        && col >= rect.x && col < rect.x + rect.width
        && row >= rect.y && row < rect.y + rect.height
}

fn styled_cell(label: &'static str, color: Color) -> Cell<'static> {
    Cell::from(label).style(Style::default().fg(color).add_modifier(Modifier::BOLD))
}

fn render_kv_list(frame: &mut Frame, area: Rect, items: &[(&str, String)]) {
    let rows: Vec<Row> = items
        .iter()
        .map(|(k, v)| {
            Row::new(vec![
                Cell::from(*k).style(Style::default().fg(Color::DarkGray)),
                Cell::from(v.clone())
                    .style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD)),
            ])
        })
        .collect();

    frame.render_widget(
        Table::new(
            rows,
            [Constraint::Length(14), Constraint::Min(16)],
        )
        .column_spacing(2),
        area,
    );
}
