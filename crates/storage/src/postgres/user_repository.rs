use async_trait::async_trait;
use brokerage_core::{
    entities::{User, UserRole, UserStatus},
    errors::CoreError,
};
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::traits::UserRepository;

pub struct PostgresUserRepository {
    pool: PgPool,
}

impl PostgresUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    username: String,
    email: String,
    password_hash: String,
    role: String,
    status: String,
    created_at: DateTime<Utc>,
}

impl TryFrom<UserRow> for User {
    type Error = CoreError;

    fn try_from(row: UserRow) -> Result<Self, Self::Error> {
        let role = match row.role.as_str() {
            "admin" => UserRole::Admin,
            "trader" => UserRole::Trader,
            other => return Err(CoreError::Validation(format!("unknown role: {other}"))),
        };
        let status = match row.status.as_str() {
            "active" => UserStatus::Active,
            "inactive" => UserStatus::Inactive,
            "suspended" => UserStatus::Suspended,
            other => return Err(CoreError::Validation(format!("unknown status: {other}"))),
        };
        Ok(User {
            id: row.id,
            username: row.username,
            email: row.email,
            password_hash: row.password_hash,
            role,
            status,
            created_at: row.created_at,
        })
    }
}

fn role_str(role: &UserRole) -> &'static str {
    match role {
        UserRole::Admin => "admin",
        UserRole::Trader => "trader",
    }
}

fn status_str(status: &UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "active",
        UserStatus::Inactive => "inactive",
        UserStatus::Suspended => "suspended",
    }
}

#[async_trait]
impl UserRepository for PostgresUserRepository {
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, CoreError> {
        sqlx::query_as::<_, UserRow>(
            "SELECT id, username, email, password_hash, role, status, created_at \
             FROM users WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?
        .map(User::try_from)
        .transpose()
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>, CoreError> {
        sqlx::query_as::<_, UserRow>(
            "SELECT id, username, email, password_hash, role, status, created_at \
             FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?
        .map(User::try_from)
        .transpose()
    }

    async fn find_by_username(&self, username: &str) -> Result<Option<User>, CoreError> {
        sqlx::query_as::<_, UserRow>(
            "SELECT id, username, email, password_hash, role, status, created_at \
             FROM users WHERE username = $1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?
        .map(User::try_from)
        .transpose()
    }

    async fn create(&self, user: User) -> Result<User, CoreError> {
        sqlx::query_as::<_, UserRow>(
            "INSERT INTO users (id, username, email, password_hash, role, status, created_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             RETURNING id, username, email, password_hash, role, status, created_at",
        )
        .bind(user.id)
        .bind(&user.username)
        .bind(&user.email)
        .bind(&user.password_hash)
        .bind(role_str(&user.role))
        .bind(status_str(&user.status))
        .bind(user.created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))
        .and_then(User::try_from)
    }

    async fn update(&self, user: User) -> Result<User, CoreError> {
        sqlx::query_as::<_, UserRow>(
            "UPDATE users \
             SET username = $2, email = $3, password_hash = $4, role = $5, status = $6 \
             WHERE id = $1 \
             RETURNING id, username, email, password_hash, role, status, created_at",
        )
        .bind(user.id)
        .bind(&user.username)
        .bind(&user.email)
        .bind(&user.password_hash)
        .bind(role_str(&user.role))
        .bind(status_str(&user.status))
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?
        .ok_or_else(|| CoreError::NotFound(format!("user {}", user.id)))
        .and_then(User::try_from)
    }

    async fn delete(&self, id: Uuid) -> Result<(), CoreError> {
        sqlx::query("DELETE FROM users WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }
}
