use std::sync::{Arc, Mutex};

use serde::Deserialize;
use tokio::time::{Duration, interval};

// ── shared state ─────────────────────────────────────────────────────────────

pub struct MarketState {
    pub entries: Vec<MarketEntry>,
    pub status: FetchStatus,
}

pub enum FetchStatus {
    Loading,
    Live,
    Error,
}

impl Default for MarketState {
    fn default() -> Self {
        Self { entries: Vec::new(), status: FetchStatus::Loading }
    }
}

pub type SharedMarket = Arc<Mutex<MarketState>>;

pub fn new_shared() -> SharedMarket {
    Arc::new(Mutex::new(MarketState::default()))
}

// ── background fetcher ────────────────────────────────────────────────────────

pub fn spawn_fetcher(shared: SharedMarket) {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(60));
        loop {
            ticker.tick().await;
            // Await outside the lock — MutexGuard must not cross await points
            match fetch().await {
                Ok(entries) => {
                    let mut s = shared.lock().unwrap();
                    s.entries = entries;
                    s.status = FetchStatus::Live;
                }
                Err(_) => {
                    let mut s = shared.lock().unwrap();
                    if matches!(s.status, FetchStatus::Loading) {
                        s.status = FetchStatus::Error;
                    }
                }
            }
        }
    });
}

async fn fetch() -> anyhow::Result<Vec<MarketEntry>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;
    let entries = client
        .get("https://api.dse.co.tz/api/market-data")
        .send()
        .await?
        .json::<Vec<MarketEntry>>()
        .await?;
    Ok(entries)
}

// ── data types ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize, Default)]
pub struct MarketEntry {
    pub company: Option<CompanyInfo>,
    pub security: Option<SecurityInfo>,
    #[serde(rename = "marketPrice", default, deserialize_with = "de_f64")]
    pub market_price: Option<f64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub change: Option<f64>,
    #[serde(default, deserialize_with = "de_i64")]
    pub volume: Option<i64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub high: Option<f64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub low: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CompanyInfo {
    pub symbol: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SecurityInfo {
    pub symbol: Option<String>,
}

impl MarketEntry {
    pub fn symbol(&self) -> &str {
        self.company
            .as_ref()
            .and_then(|c| c.symbol.as_deref())
            .or_else(|| self.security.as_ref().and_then(|s| s.symbol.as_deref()))
            .unwrap_or("???")
    }

    pub fn name(&self) -> &str {
        self.company
            .as_ref()
            .and_then(|c| c.name.as_deref())
            .unwrap_or("")
    }
}

// ── flexible numeric deserializers (handles null + string-encoded numbers) ────

fn de_f64<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|val| match val {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    }))
}

fn de_i64<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    let v = Option::<serde_json::Value>::deserialize(d)?;
    Ok(v.and_then(|val| match val {
        serde_json::Value::Number(n) => n.as_i64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    }))
}
