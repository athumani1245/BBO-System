pub mod service;
pub use service::OrderService;

use brokerage_core::entities::order::{Order, OrderStatus, OrderType, PriceType};
use uuid::Uuid;

// ── form DTO ──────────────────────────────────────────────────────────────────

#[derive(Default, Clone, Debug)]
pub struct OrderFormData {
    pub order_type: String,     // "Buy" | "Sell"
    pub equity_symbol: String,
    pub equity_name: String,
    pub market_price: String,   // numeric string — snapshot from DSE
    pub quantity: String,       // numeric string
    pub price_type: String,     // "Market" | "Off-Market"
    pub order_price: String,    // editable for Off-Market sell
    pub client_id: Option<Uuid>,
    pub client_name: String,    // display name (from selected client)
    pub notes: String,
}

/// Computed totals returned from `compute()`.
/// (qty, price, subtotal, commission, net)
pub type OrderTotals = (f64, f64, f64, f64, f64);

impl OrderFormData {
    pub fn validate(&self) -> Result<(), String> {
        if self.client_id.is_none() {
            return Err("Please select a client from the client list".to_string());
        }
        if self.equity_symbol.trim().is_empty() {
            return Err("Please select a security from the DSE list".to_string());
        }
        let qty = self.quantity.trim().parse::<i64>().unwrap_or(0);
        if qty <= 0 {
            return Err("Quantity must be greater than zero".to_string());
        }
        let price = self.order_price.trim().parse::<f64>().unwrap_or(0.0);
        if price <= 0.0 {
            return Err("Order price must be greater than zero".to_string());
        }
        Ok(())
    }

    /// Returns (qty, price, subtotal, commission, net).
    pub fn compute(&self) -> OrderTotals {
        let qty   = self.quantity.trim().parse::<f64>().unwrap_or(0.0);
        let mkt   = self.market_price.trim().parse::<f64>().unwrap_or(0.0);
        let price = if self.order_price.trim().is_empty() {
            mkt
        } else {
            self.order_price.trim().parse::<f64>().unwrap_or(mkt)
        };
        let total = qty * price;
        let comm  = (total * 0.003 * 100.0).round() / 100.0;
        let net   = total + comm;
        (qty, price, total, comm, net)
    }

    pub fn into_order(self, id: Uuid, order_number: String) -> Result<Order, String> {
        self.validate()?;

        let qty    = self.quantity.trim().parse::<i64>().map_err(|_| "Invalid quantity")?;
        let mkt    = self.market_price.trim().parse::<f64>().unwrap_or(0.0);
        let price  = if self.order_price.trim().is_empty() { mkt }
                     else { self.order_price.trim().parse::<f64>().map_err(|_| "Invalid price")? };
        let total  = qty as f64 * price;
        let comm   = (total * 0.003 * 100.0).round() / 100.0;
        let net    = total + comm;
        let now    = chrono::Utc::now();

        let order_type = OrderType::try_from(self.order_type.as_str())
            .map_err(|e| e)?;
        let price_type = PriceType::try_from(self.price_type.as_str())
            .unwrap_or(PriceType::Market);

        Ok(Order {
            id,
            order_number,
            client_id: self.client_id,
            client_name: if self.client_name.trim().is_empty() {
                None
            } else {
                Some(self.client_name.trim().to_string())
            },
            order_type,
            equity_symbol: self.equity_symbol.to_uppercase(),
            equity_name: self.equity_name,
            quantity: qty,
            price_type,
            order_price: price,
            market_price_at_order: mkt,
            total_value: total,
            commission: comm,
            net_value: net,
            status: OrderStatus::Submitted,
            filled_quantity: 0,
            filled_price: None,
            dse_reference: None,
            notes: if self.notes.trim().is_empty() { None } else { Some(self.notes) },
            created_at: now,
            updated_at: now,
            filled_at: None,
        })
    }
}
