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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum PriceAlertCondition {
    PriceRisesAbove,
    PriceFallsBelow,
}

impl PriceAlertCondition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PriceRisesAbove => "price-rises-above",
            Self::PriceFallsBelow => "price-falls-below",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "price-rises-above" => Some(Self::PriceRisesAbove),
            "price-falls-below" => Some(Self::PriceFallsBelow),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreatePriceAlertRequest {
    /// Instrument/symbol to watch (e.g. "AAPL", "BINANCE:BTCUSDT").
    #[schema(example = "AAPL")]
    pub instrument: String,
    /// Target price. Stored as PostgreSQL NUMERIC.
    #[schema(value_type = f64, example = 250.5)]
    #[serde(with = "decimal_as_f64")]
    pub target_price: Decimal,
    /// Alert condition.
    pub condition: PriceAlertCondition,
    /// Whether the alert is enabled.
    #[schema(example = true)]
    pub enable: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePriceAlertRequest {
    /// Enable or disable the alert. When set to true on a triggered alert, it is re-armed.
    #[schema(example = true)]
    pub enable: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PriceAlertResponse {
    pub id: Uuid,
    pub instrument: String,
    #[schema(value_type = f64, example = 250.5)]
    #[serde(with = "decimal_as_f64")]
    pub target_price: Decimal,
    pub condition: PriceAlertCondition,
    pub enable: bool,
    pub triggered_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PriceAlertListResponse {
    pub items: Vec<PriceAlertResponse>,
    pub total: u64,
}
