use async_trait::async_trait;
use brokerage_core::entities::client::Client;
use brokerage_core::errors::CoreError;
use uuid::Uuid;

#[async_trait]
pub trait ClientRepository: Send + Sync {
    async fn find_all(&self) -> Result<Vec<Client>, CoreError>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Client>, CoreError>;
    async fn find_by_account(&self, account: &str) -> Result<Option<Client>, CoreError>;
    async fn create(&self, client: Client) -> Result<Client, CoreError>;
    async fn update(&self, client: Client) -> Result<Client, CoreError>;
    async fn delete(&self, id: Uuid) -> Result<(), CoreError>;
}
