use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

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
        // Convert via string to preserve decimal representation as much as possible.
        Decimal::from_str(&f.to_string()).map_err(serde::de::Error::custom)
    }
}

mod option_decimal_as_f64 {
    use rust_decimal::Decimal;
    use serde::{Deserialize, Deserializer};
    use std::str::FromStr;

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Decimal>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt = Option::<f64>::deserialize(deserializer)?;
        match opt {
            Some(f) => {
                if !f.is_finite() {
                    return Err(serde::de::Error::custom("value must be a finite number"));
                }
                Decimal::from_str(&f.to_string())
                    .map(Some)
                    .map_err(serde::de::Error::custom)
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateRiskManagementRequest {
    /// Risk per trade as a percentage (e.g. 1.5 means 1.5%). Stored as PostgreSQL NUMERIC.
    #[schema(value_type = f64, example = 1.5)]
    #[serde(with = "decimal_as_f64")]
    pub risk_per_trade: Decimal,
    /// Daily loss limit as a percentage (e.g. 3.0 means 3%).
    #[schema(value_type = f64, example = 3.0)]
    #[serde(with = "decimal_as_f64")]
    pub daily_loss_limit: Decimal,
    /// Maximum drawdown as a percentage (e.g. 10.0 means 10%).
    #[schema(value_type = f64, example = 10.0)]
    #[serde(with = "decimal_as_f64")]
    pub max_drawdown: Decimal,
    /// Maximum number of open trades at the same time.
    #[schema(example = 5, minimum = 0)]
    pub max_open_trade: u64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateRiskManagementRequest {
    /// Risk per trade as a percentage (e.g. 1.5 means 1.5%). Omit to keep current value.
    #[schema(value_type = Option<f64>, example = 1.5, nullable = true)]
    #[serde(default, with = "option_decimal_as_f64")]
    pub risk_per_trade: Option<Decimal>,
    /// Daily loss limit as a percentage. Omit to keep current value.
    #[schema(value_type = Option<f64>, example = 3.0, nullable = true)]
    #[serde(default, with = "option_decimal_as_f64")]
    pub daily_loss_limit: Option<Decimal>,
    /// Maximum drawdown as a percentage. Omit to keep current value.
    #[schema(value_type = Option<f64>, example = 10.0, nullable = true)]
    #[serde(default, with = "option_decimal_as_f64")]
    pub max_drawdown: Option<Decimal>,
    /// Maximum number of open trades. Omit to keep current value.
    #[schema(example = 5, minimum = 0, nullable = true)]
    pub max_open_trade: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RiskManagementResponse {
    /// Risk per trade as a percentage (e.g. 1.5 means 1.5%).
    #[schema(value_type = f64, example = 1.5)]
    #[serde(with = "decimal_as_f64")]
    pub risk_per_trade: Decimal,
    /// Daily loss limit as a percentage.
    #[schema(value_type = f64, example = 3.0)]
    #[serde(with = "decimal_as_f64")]
    pub daily_loss_limit: Decimal,
    /// Maximum drawdown as a percentage.
    #[schema(value_type = f64, example = 10.0)]
    #[serde(with = "decimal_as_f64")]
    pub max_drawdown: Decimal,
    /// Maximum number of open trades.
    #[schema(example = 5)]
    pub max_open_trade: u64,
}
