use chrono::{DateTime, Utc};
use std::fmt;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum OrderType {
    Buy,
    Sell,
}

impl fmt::Display for OrderType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrderType::Buy  => write!(f, "Buy"),
            OrderType::Sell => write!(f, "Sell"),
        }
    }
}

impl TryFrom<&str> for OrderType {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Buy"  => Ok(OrderType::Buy),
            "Sell" => Ok(OrderType::Sell),
            _      => Err(format!("Unknown order type: {s}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PriceType {
    Market,
    OffMarket,
}

impl fmt::Display for PriceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PriceType::Market    => write!(f, "Market"),
            PriceType::OffMarket => write!(f, "Off-Market"),
        }
    }
}

impl TryFrom<&str> for PriceType {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Market"                   => Ok(PriceType::Market),
            "Off-Market" | "OffMarket" => Ok(PriceType::OffMarket),
            _                          => Err(format!("Unknown price type: {s}")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrderStatus {
    Submitted,
    Fulfilled,
    PartiallyFulfilled,
    Failed,
    Cancelled,
}

impl fmt::Display for OrderStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OrderStatus::Submitted          => write!(f, "Submitted"),
            OrderStatus::Fulfilled          => write!(f, "Fulfilled"),
            OrderStatus::PartiallyFulfilled => write!(f, "Partially Fulfilled"),
            OrderStatus::Failed             => write!(f, "Failed"),
            OrderStatus::Cancelled          => write!(f, "Cancelled"),
        }
    }
}

impl TryFrom<&str> for OrderStatus {
    type Error = String;
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match s {
            "Submitted"                                    => Ok(OrderStatus::Submitted),
            "Fulfilled"                                    => Ok(OrderStatus::Fulfilled),
            "Partially Fulfilled" | "PartiallyFulfilled"  => Ok(OrderStatus::PartiallyFulfilled),
            "Failed"                                       => Ok(OrderStatus::Failed),
            "Cancelled"                                    => Ok(OrderStatus::Cancelled),
            _                                              => Err(format!("Unknown order status: {s}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Order {
    pub id: Uuid,
    pub order_number: String,
    pub client_id: Option<Uuid>,
    pub client_name: Option<String>,
    pub order_type: OrderType,
    pub equity_symbol: String,
    pub equity_name: String,
    pub quantity: i64,
    pub price_type: PriceType,
    pub order_price: f64,
    pub market_price_at_order: f64,
    pub total_value: f64,
    pub commission: f64,
    pub net_value: f64,
    pub status: OrderStatus,
    pub filled_quantity: i64,
    pub filled_price: Option<f64>,
    pub dse_reference: Option<String>,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub filled_at: Option<DateTime<Utc>>,
}
