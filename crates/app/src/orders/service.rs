use std::sync::Arc;

use brokerage_core::entities::order::{Order, OrderStatus};
use brokerage_storage::OrderRepository;
use uuid::Uuid;

use crate::errors::AppError;
use super::OrderFormData;

pub struct OrderService {
    repo: Arc<dyn OrderRepository>,
}

impl OrderService {
    pub fn new(repo: Arc<dyn OrderRepository>) -> Self {
        Self { repo }
    }

    pub async fn list_all(&self) -> Result<Vec<Order>, AppError> {
        Ok(self.repo.find_all().await?)
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<Order>, AppError> {
        Ok(self.repo.find_by_id(id).await?)
    }

    pub async fn create(&self, form: OrderFormData) -> Result<Order, AppError> {
        let id  = Uuid::new_v4();
        let num = generate_order_number(&id);
        let order = form.into_order(id, num).map_err(AppError::Internal)?;
        Ok(self.repo.create(order).await?)
    }

    pub async fn update_status(
        &self,
        id: Uuid,
        status: OrderStatus,
        filled_qty: i64,
        filled_price: Option<f64>,
        dse_reference: Option<String>,
    ) -> Result<Order, AppError> {
        Ok(self.repo.update_status(id, status, filled_qty, filled_price, dse_reference).await?)
    }

    pub async fn cancel(&self, id: Uuid) -> Result<(), AppError> {
        Ok(self.repo.cancel(id).await?)
    }
}

fn generate_order_number(id: &Uuid) -> String {
    let now = chrono::Utc::now();
    let short = id.to_string().replace('-', "");
    format!("ORD-{}-{}", now.format("%Y%m%d"), &short[..6].to_uppercase())
}


// June 27 - Athumani aka MM
// Trust me.... Rust is Joke, my best decision ever to understand software and machine its in.

// Soki ezalaki mbisi ya la mer _______ MM - cle Boa