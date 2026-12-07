use std::{collections::HashMap, sync::Arc, time::Duration};

use chrono::{Months, NaiveDate, Utc};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::{Mutex, RwLock};

use crate::{
    config::Config,
    error::AppError,
    serializer::economic_calendar::{
        CountryMetadata, EconomicCalendarEvent, EconomicCalendarQuery, EconomicCalendarResponse,
    },
};

const COUNTRY_CACHE_TTL_SECS: u64 = 24 * 60 * 60;

#[derive(Clone)]
pub struct EconomicCalendarService {
    client: Client,
    base_url: String,
    api_key: Option<String>,
    cache_ttl_seconds: u64,
    max_stale_seconds: u64,
    calendar_cache: Arc<Mutex<HashMap<String, CalendarEntry>>>,
    country_cache: Arc<RwLock<Option<CountryCacheEntry>>>,
}

#[derive(Clone)]
struct CalendarEntry {
    events: Vec<EconomicCalendarEvent>,
    fetched_at: chrono::DateTime<Utc>,
    refreshing: bool,
}

#[derive(Clone)]
struct CountryCacheEntry {
    countries: Vec<CountryMetadata>,
    fetched_at: chrono::DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
struct FinnhubEconomicCalendarResponse {
    #[serde(default, rename = "economicCalendar")]
    economic_calendar: Vec<FinnhubEconomicEvent>,
}

#[derive(Debug, Deserialize)]
struct FinnhubEconomicEvent {
    #[serde(default)]
    event: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    time: Option<String>,
    #[serde(default)]
    impact: Option<String>,
    #[serde(default)]
    actual: Option<f64>,
    #[serde(default)]
    estimate: Option<f64>,
    #[serde(default)]
    prev: Option<f64>,
    #[serde(default)]
    unit: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct FinnhubCountry {
    code2: Option<String>,
    code3: Option<String>,
    #[serde(rename = "codeNo")]
    code_no: Option<String>,
    country: Option<String>,
    #[serde(rename = "countryRiskPremium")]
    country_risk_premium: Option<f64>,
    currency: Option<String>,
    #[serde(rename = "currencyCode")]
    currency_code: Option<String>,
    #[serde(rename = "defaultSpread")]
    default_spread: Option<f64>,
    #[serde(rename = "equityRiskPremium")]
    equity_risk_premium: Option<f64>,
    rating: Option<String>,
    region: Option<String>,
    #[serde(rename = "subRegion")]
    sub_region: Option<String>,
    logo: Option<String>,
}

impl EconomicCalendarService {
    pub fn new(config: &Config) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest client");

        Self {
            client,
            base_url: config
                .finnhub_api_base_url
                .trim_end_matches('/')
                .to_string(),
            api_key: config.finnhub_api_key.clone(),
            cache_ttl_seconds: config.economic_calendar_cache_ttl_seconds,
            max_stale_seconds: config
                .economic_calendar_max_stale_seconds
                .max(config.economic_calendar_cache_ttl_seconds),
            calendar_cache: Arc::new(Mutex::new(HashMap::new())),
            country_cache: Arc::new(RwLock::new(None)),
        }
    }

    pub async fn get_calendar(
        &self,
        query: EconomicCalendarQuery,
    ) -> Result<EconomicCalendarResponse, AppError> {
        let now = Utc::now();
        let today = now.date_naive();
        let (from, to) = resolve_date_range(today, query.from.as_deref(), query.to.as_deref())?;

        let country_filter = normalize_opt(query.country);
        let event_filter = normalize_opt(query.event);
        let impact_filter = normalize_opt(query.impact);

        let (events_result, country_result) = if country_filter.is_some() {
            let events_fut = self.get_calendar_events_cached(from, to);
            let countries_fut = self.get_countries_cached();
            tokio::join!(events_fut, countries_fut)
        } else {
            let events = self.get_calendar_events_cached(from, to).await;
            (events, Ok(Vec::new()))
        };

        let events = events_result?;
        let mut filtered = events;

        let selected_country_metadata = if let Some(country_code) = country_filter.as_deref() {
            let countries = country_result?;
            let metadata = countries.into_iter().find(|c| {
                c.code2
                    .as_deref()
                    .map(|v| v.eq_ignore_ascii_case(country_code))
                    .unwrap_or(false)
            });

            let Some(metadata) = metadata else {
                return Err(AppError::bad_request(
                    "Unknown country code. Use a valid Finnhub alpha-2 country code (e.g. US).",
                ));
            };

            let code2 = metadata
                .code2
                .clone()
                .unwrap_or_else(|| country_code.to_uppercase());
            filtered.retain(|e| e.country.eq_ignore_ascii_case(&code2));

            Some(metadata)
        } else {
            None
        };

        if let Some(event_q) = event_filter.as_deref() {
            let needle = event_q.to_lowercase();
            filtered.retain(|e| e.event.to_lowercase().contains(&needle));
        }

        if let Some(impact_q) = impact_filter.as_deref() {
            filtered.retain(|e| e.impact.eq_ignore_ascii_case(impact_q));
        }

        Ok(EconomicCalendarResponse {
            from: from.to_string(),
            to: to.to_string(),
            events: filtered,
            country_metadata: selected_country_metadata,
        })
    }

    async fn get_calendar_events_cached(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<EconomicCalendarEvent>, AppError> {
        let key = format!("{}:{}", from, to);
        let now = Utc::now();

        {
            let cache = self.calendar_cache.lock().await;
            if let Some(entry) = cache.get(&key) {
                let age = (now - entry.fetched_at).num_seconds().max(0) as u64;
                if age <= self.cache_ttl_seconds {
                    return Ok(entry.events.clone());
                }
                if age <= self.max_stale_seconds {
                    let stale = entry.events.clone();
                    let should_refresh = !entry.refreshing;
                    if should_refresh {
                        drop(cache);
                        self.spawn_calendar_refresh(key.clone(), from, to).await;
                    }
                    return Ok(stale);
                }
            }
        }

        // Miss or too stale: fetch synchronously with single-flight guard.
        let should_fetch = {
            let mut cache = self.calendar_cache.lock().await;
            if let Some(entry) = cache.get(&key) {
                let age = (Utc::now() - entry.fetched_at).num_seconds().max(0) as u64;
                if age <= self.cache_ttl_seconds {
                    return Ok(entry.events.clone());
                }
                // if refreshing, wait briefly by falling through to fetch (simple)
                // but avoid stampede by checking refreshing flag.
                if entry.refreshing && age <= self.max_stale_seconds {
                    return Ok(entry.events.clone());
                }
            }
            // mark refreshing placeholder if exists
            if let Some(entry) = cache.get_mut(&key) {
                entry.refreshing = true;
            } else {
                cache.insert(
                    key.clone(),
                    CalendarEntry {
                        events: Vec::new(),
                        fetched_at: Utc::now()
                            - chrono::Duration::seconds(self.max_stale_seconds as i64 + 1),
                        refreshing: true,
                    },
                );
            }
            true
        };

        if !should_fetch {
            unreachable!();
        }

        match self.fetch_calendar_from_finnhub(from, to).await {
            Ok(events) => {
                let mut cache = self.calendar_cache.lock().await;
                cache.insert(
                    key,
                    CalendarEntry {
                        events: events.clone(),
                        fetched_at: Utc::now(),
                        refreshing: false,
                    },
                );
                Ok(events)
            }
            Err(err) => {
                let mut cache = self.calendar_cache.lock().await;
                if let Some(entry) = cache.get(&key) {
                    let age = (Utc::now() - entry.fetched_at).num_seconds().max(0) as u64;
                    if age <= self.max_stale_seconds && !entry.events.is_empty() {
                        let stale = entry.events.clone();
                        if let Some(e) = cache.get_mut(&key) {
                            e.refreshing = false;
                        }
                        return Ok(stale);
                    }
                }
                cache.remove(&key);
                Err(err)
            }
        }
    }

    async fn spawn_calendar_refresh(&self, key: String, from: NaiveDate, to: NaiveDate) {
        {
            let mut cache = self.calendar_cache.lock().await;
            if let Some(entry) = cache.get_mut(&key) {
                if entry.refreshing {
                    return;
                }
                entry.refreshing = true;
            } else {
                return;
            }
        }

        let svc = self.clone();
        tokio::spawn(async move {
            let result = svc.fetch_calendar_from_finnhub(from, to).await;
            let mut cache = svc.calendar_cache.lock().await;
            match result {
                Ok(events) => {
                    cache.insert(
                        key,
                        CalendarEntry {
                            events,
                            fetched_at: Utc::now(),
                            refreshing: false,
                        },
                    );
                }
                Err(_) => {
                    if let Some(entry) = cache.get_mut(&key) {
                        entry.refreshing = false;
                    }
                }
            }
        });
    }

    async fn fetch_calendar_from_finnhub(
        &self,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Vec<EconomicCalendarEvent>, AppError> {
        let api_key = self
            .api_key
            .as_deref()
            .ok_or_else(|| AppError::service_unavailable("Economic calendar is not configured"))?;

        let url = format!("{}/calendar/economic", self.base_url);
        let response = self
            .client
            .get(&url)
            .header("X-Finnhub-Token", api_key)
            .query(&[("from", from.to_string()), ("to", to.to_string())])
            .send()
            .await
            .map_err(|e| {
                tracing::warn!(error = %e, "finnhub economic calendar request failed");
                AppError::service_unavailable("Economic calendar provider is unavailable")
            })?;

        let status = response.status();
        let body = response.text().await.map_err(|e| {
            tracing::warn!(error = %e, "finnhub economic calendar response read failed");
            AppError::service_unavailable("Economic calendar provider is unavailable")
        })?;

        if !status.is_success() {
            tracing::warn!(status = %status, "finnhub economic calendar returned error status");
            return Err(AppError::service_unavailable(
                "Economic calendar provider is unavailable",
            ));
        }

        let parsed: FinnhubEconomicCalendarResponse = serde_json::from_str(&body).map_err(|e| {
            tracing::warn!(error = %e, "finnhub economic calendar payload parse failed");
            AppError::service_unavailable("Economic calendar provider is unavailable")
        })?;

        Ok(parsed
            .economic_calendar
            .into_iter()
            .filter_map(map_finnhub_event)
            .collect())
    }

    async fn get_countries_cached(&self) -> Result<Vec<CountryMetadata>, AppError> {
        {
            let cache = self.country_cache.read().await;
            if let Some(entry) = cache.as_ref() {
                let age = (Utc::now() - entry.fetched_at).num_seconds().max(0) as u64;
                if age <= COUNTRY_CACHE_TTL_SECS {
                    return Ok(entry.countries.clone());
                }
            }
        }

        let countries = self.fetch_countries_from_finnhub().await?;
        let mut cache = self.country_cache.write().await;
        *cache = Some(CountryCacheEntry {
            countries: countries.clone(),
            fetched_at: Utc::now(),
        });
        Ok(countries)
    }

    async fn fetch_countries_from_finnhub(&self) -> Result<Vec<CountryMetadata>, AppError> {
        let api_key = self
            .api_key
            .as_deref()
            .ok_or_else(|| AppError::service_unavailable("Economic calendar is not configured"))?;

        let url = format!("{}/country", self.base_url);
        let response = self
            .client
            .get(&url)
            .header("X-Finnhub-Token", api_key)
            .send()
            .await
            .map_err(|e| {
                tracing::warn!(error = %e, "finnhub country request failed");
                AppError::service_unavailable("Economic calendar provider is unavailable")
            })?;

        let status = response.status();
        let body = response.text().await.map_err(|e| {
            tracing::warn!(error = %e, "finnhub country response read failed");
            AppError::service_unavailable("Economic calendar provider is unavailable")
        })?;

        if !status.is_success() {
            tracing::warn!(status = %status, "finnhub country returned error status");
            return Err(AppError::service_unavailable(
                "Economic calendar provider is unavailable",
            ));
        }

        let parsed: Vec<FinnhubCountry> = serde_json::from_str(&body).map_err(|e| {
            tracing::warn!(error = %e, "finnhub country payload parse failed");
            AppError::service_unavailable("Economic calendar provider is unavailable")
        })?;

        Ok(parsed.into_iter().map(map_country).collect())
    }
}

fn map_finnhub_event(e: FinnhubEconomicEvent) -> Option<EconomicCalendarEvent> {
    Some(EconomicCalendarEvent {
        event: e.event?,
        country: e.country?,
        time: e.time?,
        impact: e.impact.unwrap_or_default(),
        actual: e.actual,
        estimate: e.estimate,
        prev: e.prev,
        unit: e.unit.map(value_to_string).filter(|s| !s.is_empty()),
    })
}

fn map_country(c: FinnhubCountry) -> CountryMetadata {
    CountryMetadata {
        code2: c.code2,
        code3: c.code3,
        code_no: c.code_no,
        country: c.country,
        country_risk_premium: c.country_risk_premium,
        currency: c.currency,
        currency_code: c.currency_code,
        default_spread: c.default_spread,
        equity_risk_premium: c.equity_risk_premium,
        rating: c.rating,
        region: c.region,
        sub_region: c.sub_region,
        logo: c.logo,
    }
}

fn value_to_string(v: serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s,
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn normalize_opt(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

pub fn resolve_date_range(
    today: NaiveDate,
    from: Option<&str>,
    to: Option<&str>,
) -> Result<(NaiveDate, NaiveDate), AppError> {
    let from_raw = from.map(str::trim).filter(|s| !s.is_empty());
    let to_raw = to.map(str::trim).filter(|s| !s.is_empty());

    let resolved_from = match from_raw {
        Some(v) => parse_date(v, "from")?,
        None => today
            .checked_sub_months(Months::new(1))
            .ok_or_else(|| AppError::bad_request("Invalid default from date"))?,
    };

    let resolved_to = match to_raw {
        Some(v) => parse_date(v, "to")?,
        None => today
            .checked_add_months(Months::new(1))
            .ok_or_else(|| AppError::bad_request("Invalid default to date"))?,
    };

    if resolved_to < resolved_from {
        return Err(AppError::bad_request(
            "`to` must be greater than or equal to `from`",
        ));
    }

    Ok((resolved_from, resolved_to))
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| {
        AppError::bad_request(format!(
            "`{field}` must be a valid date in YYYY-MM-DD format"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn defaults_to_one_month_before_and_after_when_omitted() {
        let today = d(2026, 12, 7);
        let (from, to) = resolve_date_range(today, None, None).unwrap();
        assert_eq!(from, d(2026, 11, 7));
        assert_eq!(to, d(2027, 1, 7));
    }

    #[test]
    fn fills_missing_from_only() {
        let today = d(2026, 12, 7);
        let (from, to) = resolve_date_range(today, None, Some("2026-12-31")).unwrap();
        assert_eq!(from, d(2026, 11, 7));
        assert_eq!(to, d(2026, 12, 31));
    }

    #[test]
    fn fills_missing_to_only() {
        let today = d(2026, 12, 7);
        let (from, to) = resolve_date_range(today, Some("2026-12-01"), None).unwrap();
        assert_eq!(from, d(2026, 12, 1));
        assert_eq!(to, d(2027, 1, 7));
    }

    #[test]
    fn keeps_explicit_range() {
        let today = d(2026, 12, 7);
        let (from, to) = resolve_date_range(today, Some("2026-01-01"), Some("2026-01-31")).unwrap();
        assert_eq!(from, d(2026, 1, 1));
        assert_eq!(to, d(2026, 1, 31));
    }

    #[test]
    fn rejects_invalid_or_reversed_dates() {
        let today = d(2026, 12, 7);
        assert!(resolve_date_range(today, Some("bad"), None).is_err());
        assert!(resolve_date_range(today, Some("2026-12-31"), Some("2026-12-01")).is_err());
    }

    #[test]
    fn handles_month_end_clamping() {
        let today = d(2024, 1, 31);
        let (from, to) = resolve_date_range(today, None, None).unwrap();
        assert_eq!(from, d(2023, 12, 31));
        assert_eq!(to, d(2024, 2, 29));
    }
}
