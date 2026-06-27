use async_trait::async_trait;
use brokerage_core::entities::order::{Order, OrderStatus};
use brokerage_core::errors::CoreError;
use uuid::Uuid;

#[async_trait]
pub trait OrderRepository: Send + Sync {
    async fn find_all(&self) -> Result<Vec<Order>, CoreError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Order>, CoreError>;
    async fn create(&self, order: Order) -> Result<Order, CoreError>;
    async fn update_status(
        &self,
        id: Uuid,
        status: OrderStatus,
        filled_qty: i64,
        filled_price: Option<f64>,
        dse_reference: Option<String>,
    ) -> Result<Order, CoreError>;
    async fn cancel(&self, id: Uuid) -> Result<(), CoreError>;
}
