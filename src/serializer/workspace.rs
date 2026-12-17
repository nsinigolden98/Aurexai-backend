use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

mod decimal_as_f64 {
    use rust_decimal::Decimal;
    use rust_decimal::prelude::ToPrimitive;
    use serde::{Deserialize, Deserializer, Serializer};
    use std::str::FromStr;

    pub fn serialize<S>(value: &Decimal, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let f = value
            .to_f64()
            .ok_or_else(|| serde::ser::Error::custom("invalid decimal value"))?;
        serializer.serialize_f64(f)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Decimal, D::Error>
    where
        D: Deserializer<'de>,
    {
        let f = f64::deserialize(deserializer)?;
        if !f.is_finite() {
            return Err(serde::de::Error::custom("value must be a finite number"));
        }
        Decimal::from_str(&f.to_string()).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateSignalRequest {
    pub pair: String,
    pub direction: String,
    pub timeframe: String,
    #[schema(value_type = f64)]
    #[serde(with = "decimal_as_f64")]
    pub entry: Decimal,
    #[schema(value_type = f64)]
    #[serde(with = "decimal_as_f64")]
    pub stop_loss: Decimal,
    pub take_profits: Vec<f64>,
    pub confidence: i32,
    pub strategy: String,
    pub rationale: String,
    pub status: String,
    pub risk_reward: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SignalResponse {
    pub id: Uuid,
    pub pair: String,
    pub direction: String,
    pub timeframe: String,
    #[schema(value_type = f64)]
    #[serde(with = "decimal_as_f64")]
    pub entry: Decimal,
    #[schema(value_type = f64)]
    #[serde(with = "decimal_as_f64")]
    pub stop_loss: Decimal,
    pub take_profits: Vec<f64>,
    pub confidence: i32,
    pub strategy: String,
    pub rationale: String,
    pub status: String,
    pub risk_reward: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateSignalStatusRequest {
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StrategyResponse {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub category: String,
    pub enabled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateStrategyRequest {
    pub enabled: bool,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct AutomationSettingsResponse {
    pub enabled: bool,
    pub run_time: String,
    pub timezone: String,
    pub frequency: String,
    pub mode: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateAutomationRequest {
    pub enabled: bool,
    pub run_time: String,
    pub timezone: String,
    pub frequency: String,
    pub mode: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct WatchlistItemResponse {
    pub symbol: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddWatchlistRequest {
    pub symbol: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MarketQuoteResponse {
    pub pair: String,
    pub name: String,
    pub price: f64,
    pub change: f64,
    pub spread: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CandlePointResponse {
    pub time: String,
    pub price: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct InstrumentSearchItem {
    pub symbol: String,
    pub description: String,
    pub display_symbol: String,
    pub kind: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OverviewResponse {
    pub total_signals: u64,
    pub active_signals: u64,
    pub strategies: u64,
    pub journal_entries: u64,
    pub notifications: u64,
    pub watchlist: u64,
    pub risk_per_trade: Option<f64>,
}
