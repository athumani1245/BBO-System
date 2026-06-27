use async_trait::async_trait;
use brokerage_core::entities::order::{Order, OrderStatus, OrderType, PriceType};
use brokerage_core::errors::CoreError;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::traits::OrderRepository;

pub struct PostgresOrderRepository {
    pool: PgPool,
}

impl PostgresOrderRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct OrderRow {
    id: Uuid,
    order_number: String,
    client_id: Option<Uuid>,
    client_name: Option<String>,
    order_type: String,
    equity_symbol: String,
    equity_name: String,
    quantity: i64,
    price_type: String,
    order_price: f64,
    market_price_at_order: f64,
    total_value: f64,
    commission: f64,
    net_value: f64,
    status: String,
    filled_quantity: i64,
    filled_price: Option<f64>,
    dse_reference: Option<String>,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    filled_at: Option<DateTime<Utc>>,
}

impl TryFrom<OrderRow> for Order {
    type Error = CoreError;

    fn try_from(r: OrderRow) -> Result<Self, Self::Error> {
        let map = |e: String| CoreError::Database(e);
        Ok(Order {
            id: r.id,
            order_number: r.order_number,
            client_id: r.client_id,
            client_name: r.client_name,
            order_type: OrderType::try_from(r.order_type.as_str()).map_err(map)?,
            equity_symbol: r.equity_symbol,
            equity_name: r.equity_name,
            quantity: r.quantity,
            price_type: PriceType::try_from(r.price_type.as_str()).map_err(map)?,
            order_price: r.order_price,
            market_price_at_order: r.market_price_at_order,
            total_value: r.total_value,
            commission: r.commission,
            net_value: r.net_value,
            status: OrderStatus::try_from(r.status.as_str()).map_err(map)?,
            filled_quantity: r.filled_quantity,
            filled_price: r.filled_price,
            dse_reference: r.dse_reference,
            notes: r.notes,
            created_at: r.created_at,
            updated_at: r.updated_at,
            filled_at: r.filled_at,
        })
    }
}

#[async_trait]
impl OrderRepository for PostgresOrderRepository {
    async fn find_all(&self) -> Result<Vec<Order>, CoreError> {
        let rows = sqlx::query_as::<_, OrderRow>(
            "SELECT * FROM orders ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        rows.into_iter().map(Order::try_from).collect()
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<Order>, CoreError> {
        let row = sqlx::query_as::<_, OrderRow>("SELECT * FROM orders WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| CoreError::Database(e.to_string()))?;

        row.map(Order::try_from).transpose()
    }

    async fn create(&self, o: Order) -> Result<Order, CoreError> {
        let row = sqlx::query_as::<_, OrderRow>(
            r#"
            INSERT INTO orders (
                id, order_number, client_id, client_name,
                order_type, equity_symbol, equity_name, quantity, price_type,
                order_price, market_price_at_order, total_value, commission, net_value,
                status, filled_quantity, filled_price, dse_reference, notes,
                created_at, updated_at, filled_at
            ) VALUES (
                $1, $2, $3, $4,
                $5, $6, $7, $8, $9,
                $10, $11, $12, $13, $14,
                $15, $16, $17, $18, $19,
                $20, $21, $22
            ) RETURNING *
            "#,
        )
        .bind(o.id)
        .bind(&o.order_number)
        .bind(o.client_id)
        .bind(&o.client_name)
        .bind(o.order_type.to_string())
        .bind(&o.equity_symbol)
        .bind(&o.equity_name)
        .bind(o.quantity)
        .bind(o.price_type.to_string())
        .bind(o.order_price)
        .bind(o.market_price_at_order)
        .bind(o.total_value)
        .bind(o.commission)
        .bind(o.net_value)
        .bind(o.status.to_string())
        .bind(o.filled_quantity)
        .bind(o.filled_price)
        .bind(&o.dse_reference)
        .bind(&o.notes)
        .bind(o.created_at)
        .bind(o.updated_at)
        .bind(o.filled_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Order::try_from(row)
    }

    async fn update_status(
        &self,
        id: Uuid,
        status: OrderStatus,
        filled_qty: i64,
        filled_price: Option<f64>,
        dse_reference: Option<String>,
    ) -> Result<Order, CoreError> {
        let filled_at = match status {
            OrderStatus::Fulfilled
            | OrderStatus::PartiallyFulfilled
            | OrderStatus::Failed => Some(Utc::now()),
            _ => None,
        };

        let row = sqlx::query_as::<_, OrderRow>(
            r#"
            UPDATE orders SET
                status = $2, filled_quantity = $3, filled_price = $4,
                dse_reference = $5, filled_at = $6, updated_at = $7
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(id)
        .bind(status.to_string())
        .bind(filled_qty)
        .bind(filled_price)
        .bind(dse_reference)
        .bind(filled_at)
        .bind(Utc::now())
        .fetch_one(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;

        Order::try_from(row)
    }

    async fn cancel(&self, id: Uuid) -> Result<(), CoreError> {
        sqlx::query(
            "UPDATE orders SET status = 'Cancelled', updated_at = NOW() WHERE id = $1",
        )
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(())
    }
}
