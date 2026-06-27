use async_trait::async_trait;
use brokerage_core::{entities::User, errors::CoreError};
use uuid::Uuid;

#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, CoreError>;
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, CoreError>;
    async fn find_by_username(&self, username: &str) -> Result<Option<User>, CoreError>;
    async fn create(&self, user: User) -> Result<User, CoreError>;
    async fn update(&self, user: User) -> Result<User, CoreError>;
    async fn delete(&self, id: Uuid) -> Result<(), CoreError>;
}
