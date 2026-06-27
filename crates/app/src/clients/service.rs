use std::sync::Arc;

use brokerage_core::entities::client::Client;
use brokerage_storage::ClientRepository;
use uuid::Uuid;

use crate::errors::AppError;
use super::ClientFormData;

pub struct ClientService {
    repo: Arc<dyn ClientRepository>,
}

impl ClientService {
    pub fn new(repo: Arc<dyn ClientRepository>) -> Self {
        Self { repo }
    }

    pub async fn list_all(&self) -> Result<Vec<Client>, AppError> {
        self.repo.find_all().await.map_err(AppError::Core)
    }

    pub async fn get(&self, id: Uuid) -> Result<Client, AppError> {
        self.repo
            .find_by_id(id)
            .await
            .map_err(AppError::Core)?
            .ok_or_else(|| AppError::Core(brokerage_core::errors::CoreError::NotFound(
                format!("Client {id} not found"),
            )))
    }

    pub async fn create(&self, data: ClientFormData) -> Result<Client, AppError> {
        data.validate().map_err(|e| {
            AppError::Core(brokerage_core::errors::CoreError::Validation(e))
        })?;

        let id = Uuid::new_v4();
        let account_number = generate_account(id);

        let client = data.into_client(id, account_number).map_err(|e| {
            AppError::Core(brokerage_core::errors::CoreError::Validation(e))
        })?;

        self.repo.create(client).await.map_err(AppError::Core)
    }

    pub async fn update(&self, id: Uuid, data: ClientFormData) -> Result<Client, AppError> {
        data.validate().map_err(|e| {
            AppError::Core(brokerage_core::errors::CoreError::Validation(e))
        })?;

        let existing = self.get(id).await?;

        let updated = data.into_client(id, existing.account_number).map_err(|e| {
            AppError::Core(brokerage_core::errors::CoreError::Validation(e))
        })?;

        let mut client = updated;
        client.created_at = existing.created_at;
        client.status = existing.status;

        self.repo.update(client).await.map_err(AppError::Core)
    }

    pub async fn delete(&self, id: Uuid) -> Result<(), AppError> {
        self.repo.delete(id).await.map_err(AppError::Core)
    }
}

fn generate_account(id: Uuid) -> String {
    let short = id.to_string().replace('-', "");
    format!("BRK-{}", short[..8].to_uppercase())
}



// Dying for your country is a Patriotic fairy tale....
// ========= In Reality =========
// YOU WILL BLEED OUT IN A MUD LIKE A BUTCHERED DOG FOR ABSOLUTELY NOTHING

// Inspired by Mopao Mokonzi - Jeune Pato guardiola
