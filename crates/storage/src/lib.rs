pub mod postgres;
pub mod traits;

pub use postgres::{PostgresClientRepository, PostgresOrderRepository, PostgresUserRepository};
pub use traits::{ClientRepository, OrderRepository, UserRepository};

pub async fn run_migrations(pool: &sqlx::PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    sqlx::migrate!("src/migrations").run(pool).await
}
