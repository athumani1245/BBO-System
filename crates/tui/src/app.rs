use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use brokerage_app::auth::AuthService;
use brokerage_app::clients::ClientService;
use brokerage_app::orders::OrderService;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers, MouseEvent};
use crossterm::execute;
use ratatui::{DefaultTerminal, Frame};

use crate::market::SharedMarket;
use crate::screens::{
    dashboard::{DashboardAction, DashboardScreen},
    login::{LoginAction, LoginScreen},
    register::{RegisterAction, RegisterScreen},
};

enum Screen {
    Login,
    Register,
    Dashboard,
}

pub struct App {
    auth_service: Arc<AuthService>,
    client_service: Arc<ClientService>,
    order_service: Arc<OrderService>,
    market: SharedMarket,
    tick: u64,
    screen: Screen,
    login: LoginScreen,
    register: RegisterScreen,
    dashboard: DashboardScreen,
    #[allow(dead_code)]
    token: Option<String>,
    running: bool,
}

impl App {
    pub fn new(
        auth_service: Arc<AuthService>,
        client_service: Arc<ClientService>,
        order_service: Arc<OrderService>,
        market: SharedMarket,
    ) -> Self {
        Self {
            auth_service,
            client_service,
            order_service,
            market,
            tick: 0,
            screen: Screen::Login,
            login: LoginScreen::new(),
            register: RegisterScreen::new(),
            dashboard: DashboardScreen::new(),
            token: None,
            running: true,
        }
    }

    pub async fn run(&mut self) -> Result<()> {
        let mut terminal = ratatui::init();
        execute!(std::io::stdout(), EnableMouseCapture)?;
        let result = self.event_loop(&mut terminal).await;
        execute!(std::io::stdout(), DisableMouseCapture).ok();
        ratatui::restore();
        result
    }

    async fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while self.running {
            terminal.draw(|f| self.render(f))?;
            self.tick = self.tick.wrapping_add(1);

            // Auto-load clients when navigating to that section
            if matches!(self.screen, Screen::Dashboard)
                && self.dashboard.selected == 1
                && self.dashboard.clients_screen.needs_load
            {
                self.dashboard.clients_screen.needs_load = false;
                match self.client_service.list_all().await {
                    Ok(list) => self.dashboard.set_clients(list),
                    Err(e) => self.dashboard.client_error(e.to_string()),
                }
            }

            // Auto-load orders when navigating to that section
            if matches!(self.screen, Screen::Dashboard)
                && self.dashboard.selected == 4
                && self.dashboard.orders_screen.needs_load
            {
                self.dashboard.orders_screen.needs_load = false;
                match self.order_service.list_all().await {
                    Ok(list) => self.dashboard.orders_screen.set_orders(list),
                    Err(e) => self.dashboard.orders_screen.set_error(e.to_string()),
                }
            }

            // Auto-load clients into orders screen when needed (for client picker)
            if matches!(self.screen, Screen::Dashboard)
                && self.dashboard.selected == 4
                && self.dashboard.orders_screen.needs_clients
            {
                self.dashboard.orders_screen.needs_clients = false;
                if let Ok(list) = self.client_service.list_all().await {
                    self.dashboard.set_clients(list);
                }
            }

            if event::poll(Duration::from_millis(50))? {
                match event::read()? {
                    Event::Key(key) => self.handle_key(key).await?,
                    Event::Mouse(mouse) => self.handle_mouse(mouse).await?,
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn render(&mut self, frame: &mut Frame) {
        let area = frame.area();
        match self.screen {
            Screen::Login => {
                let market = self.market.lock().unwrap();
                self.login.render(frame, area, &market, self.tick);
            }
            Screen::Register => self.register.render(frame, area),
            Screen::Dashboard => {
                let market = self.market.lock().unwrap();
                self.dashboard.render(frame, area, &market, self.tick);
            }
        }
    }

    async fn handle_key(&mut self, key: crossterm::event::KeyEvent) -> Result<()> {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.running = false;
            return Ok(());
        }

        match self.screen {
            Screen::Login => {
                if let Some(action) = self.login.handle_key(key) {
                    match action {
                        LoginAction::Submit { email, password } => {
                            match self.auth_service.login(&email, &password).await {
                                Ok(token) => {
                                    self.token = Some(token);
                                    self.screen = Screen::Dashboard;
                                }
                                Err(e) => self.login.set_error(e.to_string()),
                            }
                        }
                        LoginAction::GoToRegister => self.screen = Screen::Register,
                    }
                }
            }
            Screen::Register => {
                if let Some(action) = self.register.handle_key(key) {
                    match action {
                        RegisterAction::Submit { username, email, password } => {
                            match self.auth_service.register(username, email, password).await {
                                Ok(_) => self.screen = Screen::Login,
                                Err(e) => self.register.set_error(e.to_string()),
                            }
                        }
                        RegisterAction::GoToLogin => self.screen = Screen::Login,
                    }
                }
            }
            Screen::Dashboard => {
                if let Some(action) = self.dashboard.handle_key(key) {
                    self.apply_dashboard_action(action).await?;
                }
            }
        }

        Ok(())
    }

    async fn handle_mouse(&mut self, mouse: MouseEvent) -> Result<()> {
        if let Screen::Dashboard = self.screen {
            if let Some(action) = self.dashboard.handle_mouse(mouse) {
                self.apply_dashboard_action(action).await?;
            }
        }
        Ok(())
    }

    async fn apply_dashboard_action(&mut self, action: DashboardAction) -> Result<()> {
        match action {
            DashboardAction::Logout => {
                self.token = None;
                self.screen = Screen::Login;
            }
            DashboardAction::CreateClient(data) => {
                match self.client_service.create(*data).await {
                    Ok(client) => {
                        self.dashboard.on_client_saved(&client);
                        self.dashboard.clients_screen.needs_load = true;
                    }
                    Err(e) => self.dashboard.client_error(e.to_string()),
                }
            }
            DashboardAction::UpdateClient(id, data) => {
                match self.client_service.update(id, *data).await {
                    Ok(client) => {
                        self.dashboard.on_client_saved(&client);
                        self.dashboard.clients_screen.needs_load = true;
                    }
                    Err(e) => self.dashboard.client_error(e.to_string()),
                }
            }
            DashboardAction::DeleteClient(id) => {
                match self.client_service.delete(id).await {
                    Ok(()) => {
                        self.dashboard.on_client_deleted();
                        self.dashboard.clients_screen.needs_load = true;
                    }
                    Err(e) => self.dashboard.client_error(e.to_string()),
                }
            }
            DashboardAction::SubmitOrder(data) => {
                match self.order_service.create(*data).await {
                    Ok(order) => self.dashboard.orders_screen.on_submit_success(order),
                    Err(e)    => self.dashboard.orders_screen.set_error(e.to_string()),
                }
            }
            DashboardAction::CancelOrder(id) => {
                match self.order_service.cancel(id).await {
                    Ok(()) => self.dashboard.orders_screen.on_cancel_success(),
                    Err(e) => self.dashboard.orders_screen.set_error(e.to_string()),
                }
            }
        }
        Ok(())
    }
}
