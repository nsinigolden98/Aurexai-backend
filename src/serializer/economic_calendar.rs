use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EconomicCalendarQuery {
    /// Start date (YYYY-MM-DD). If both `from` and `to` are omitted, defaults to the request UTC date minus 1 calendar month.
    #[param(example = "2026-11-07")]
    pub from: Option<String>,
    /// End date (YYYY-MM-DD). If both `from` and `to` are omitted, defaults to the request UTC date plus 1 calendar month.
    #[param(example = "2027-01-07")]
    pub to: Option<String>,
    /// Country filter as Finnhub alpha-2 code (e.g. `US`). Case-insensitive. When supplied, events are filtered to this country and `country_metadata` is returned for the selected country.
    #[param(example = "US")]
    pub country: Option<String>,
    /// Event name filter. Case-insensitive substring match applied after calendar data is fetched/cached.
    #[param(example = "CPI")]
    pub event: Option<String>,
    /// Impact filter (e.g. `low`, `medium`, `high`). Case-insensitive exact match.
    #[param(example = "high")]
    pub impact: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct EconomicCalendarEvent {
    /// Event name.
    #[schema(example = "Consumer Price Index")]
    pub event: String,
    /// Country alpha-2 code.
    #[schema(example = "US")]
    pub country: String,
    /// Release time as provided by Finnhub (calendar/release timestamp string).
    #[schema(example = "2026-12-07 13:30:00")]
    pub time: String,
    /// Impact level (e.g. low, medium, high).
    #[schema(example = "high")]
    pub impact: String,
    /// Actual released value. May be null when not yet released.
    #[schema(nullable = true, example = 0.2)]
    pub actual: Option<f64>,
    /// Market estimate. May be null.
    #[schema(nullable = true, example = 0.3)]
    pub estimate: Option<f64>,
    /// Previous release value. May be null.
    #[schema(nullable = true, example = 0.4)]
    pub prev: Option<f64>,
    /// Unit for the value (e.g. %, k, USD). May be null.
    #[schema(nullable = true, example = "%")]
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CountryMetadata {
    /// Alpha-2 country code.
    #[schema(example = "US")]
    pub code2: Option<String>,
    /// Alpha-3 country code.
    #[schema(example = "USA")]
    pub code3: Option<String>,
    /// UN country code.
    #[schema(example = "840")]
    pub code_no: Option<String>,
    /// Country name.
    #[schema(example = "United States")]
    pub country: Option<String>,
    /// Country risk premium.
    pub country_risk_premium: Option<f64>,
    /// Currency name.
    #[schema(example = "US Dollar")]
    pub currency: Option<String>,
    /// Currency code.
    #[schema(example = "USD")]
    pub currency_code: Option<String>,
    /// Default spread.
    pub default_spread: Option<f64>,
    /// Equity risk premium.
    pub equity_risk_premium: Option<f64>,
    /// Credit rating.
    #[schema(nullable = true)]
    pub rating: Option<String>,
    /// Region.
    #[schema(example = "Americas")]
    pub region: Option<String>,
    /// Sub-region.
    #[schema(example = "Northern America")]
    pub sub_region: Option<String>,
    /// Flag/logo image URL.
    #[schema(
        example = "https://static2.finnhub.io/file/publicdatany/finnhubimage/country_logo/us.svg"
    )]
    pub logo: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EconomicCalendarResponse {
    /// Effective start date used for the query (YYYY-MM-DD).
    #[schema(example = "2026-11-07")]
    pub from: String,
    /// Effective end date used for the query (YYYY-MM-DD).
    #[schema(example = "2027-01-07")]
    pub to: String,
    /// Economic calendar events matching the effective range and local filters.
    pub events: Vec<EconomicCalendarEvent>,
    /// Metadata for the selected `country` query param. Omitted when `country` is not supplied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_metadata: Option<CountryMetadata>,
}
