use std::sync::Arc;

use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use brokerage_core::entities::{User, UserRole, UserStatus};
use brokerage_storage::traits::UserRepository;
use chrono::Utc;
use uuid::Uuid;

use super::jwt::{Claims, decode_token, encode_token};
use crate::errors::AppError;

pub struct AuthService {
    users: Arc<dyn UserRepository>,
    jwt_secret: String,
}

impl AuthService {
    pub fn new(users: Arc<dyn UserRepository>, jwt_secret: String) -> Self {
        Self { users, jwt_secret }
    }


    // truse me, claude helped me on this..... many thanks to koffi olomide<<the songs are inspiring to build>>
    pub async fn register(
        &self,
        username: String,
        email: String,
        password: String,
    ) -> Result<User, AppError> {
        if self.users.find_by_email(&email).await?.is_some() {
            return Err(AppError::AuthFailed("email already registered".into()));
        }
        if self.users.find_by_username(&username).await?.is_some() {
            return Err(AppError::AuthFailed("username already taken".into()));
        }

        let salt = SaltString::generate(&mut OsRng);
        let password_hash = Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map_err(|e| AppError::Internal(e.to_string()))?
            .to_string();

        let user = User {
            id: Uuid::new_v4(),
            username,
            email,
            password_hash,
            role: UserRole::Trader,
            status: UserStatus::Active,
            created_at: Utc::now(),
        };

        self.users.create(user).await.map_err(AppError::Core)
    }

    pub async fn login(&self, email: &str, password: &str) -> Result<String, AppError> {
        let user = self
            .users
            .find_by_email(email)
            .await?
            .ok_or_else(|| AppError::AuthFailed("invalid credentials".into()))?;

        let parsed_hash = PasswordHash::new(&user.password_hash)
            .map_err(|e| AppError::Internal(e.to_string()))?;

        Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .map_err(|_| AppError::AuthFailed("invalid credentials".into()))?;

        encode_token(user.id, &user.username, &self.jwt_secret)
    }

    pub fn validate_token(&self, token: &str) -> Result<Claims, AppError> {
        decode_token(token, &self.jwt_secret)
    }

    pub async fn logout(&self, _token: &str) -> Result<(), AppError> {
        // Stateless JWT — nothing to revoke server-side.
        Ok(())
    }
}
