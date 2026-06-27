use anyhow::Result;
use brokerage_app::auth::AuthService;
use brokerage_app::clients::ClientService;
use brokerage_app::orders::OrderService;
use brokerage_storage::{
    PostgresClientRepository, PostgresOrderRepository, PostgresUserRepository, run_migrations,
};
use sqlx::PgPool;
use std::sync::Arc;

mod app;
mod components;
mod data;
mod events;
mod market;
mod screens;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let database_url =
        std::env::var("DATABASE_URL").expect("DATABASE_URL must be set in .env");
    let jwt_secret =
        std::env::var("JWT_SECRET").expect("JWT_SECRET must be set in .env");

    ensure_database_exists(&database_url).await?;

    let pool = PgPool::connect(&database_url).await?;
    run_migrations(&pool).await?;

    let user_repo   = Arc::new(PostgresUserRepository::new(pool.clone()));
    let client_repo = Arc::new(PostgresClientRepository::new(pool.clone()));
    let order_repo  = Arc::new(PostgresOrderRepository::new(pool));

    let auth_service   = Arc::new(AuthService::new(user_repo, jwt_secret));
    let client_service = Arc::new(ClientService::new(client_repo));
    let order_service  = Arc::new(OrderService::new(order_repo));

    let shared_market = market::new_shared();
    market::spawn_fetcher(shared_market.clone());

    app::App::new(auth_service, client_service, order_service, shared_market).run().await
}

async fn ensure_database_exists(database_url: &str) -> Result<()> {
    let db_name = extract_db_name(database_url);
    let admin_url = replace_db_name(database_url, "postgres");

    let admin_pool = PgPool::connect(&admin_url).await?;

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname = $1)",
    )
    .bind(&db_name)
    .fetch_one(&admin_pool)
    .await?;

    if !exists {
        sqlx::query(&format!("CREATE DATABASE \"{db_name}\""))
            .execute(&admin_pool)
            .await?;
    }

    admin_pool.close().await;
    Ok(())
}

fn extract_db_name(url: &str) -> String {
    url.rsplit('/')
        .next()
        .and_then(|s| s.split('?').next())
        .unwrap_or("brokerage")
        .to_string()
}

fn replace_db_name(url: &str, new_db: &str) -> String {
    match url.rfind('/') {
        Some(pos) => format!("{}/{}", &url[..pos], new_db),
        None => url.to_string(),
    }
}
