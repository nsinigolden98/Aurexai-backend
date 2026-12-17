use serde::Deserialize;

use crate::{
    config::Config, error::AppError, serializer::workspace::MarketQuoteResponse,
    services::workspace::WorkspaceService,
};

#[derive(Debug, Deserialize)]
struct FinnhubQuote {
    /// Current price.
    c: f64,
    /// Percent change.
    dp: f64,
}

pub struct MarketDataService;

impl MarketDataService {
    /// Finnhub-compatible symbol for each instrument shown in the workspace.
    pub fn finnhub_symbol(pair: &str) -> Option<&'static str> {
        match pair.to_uppercase().as_str() {
            "EUR/USD" => Some("OANDA:EUR_USD"),
            "GBP/USD" => Some("OANDA:GBP_USD"),
            "USD/JPY" => Some("OANDA:USD_JPY"),
            "XAU/USD" => Some("OANDA:XAU_USD"),
            "AUD/USD" => Some("OANDA:AUD_USD"),
            "BTC/USD" => Some("BINANCE:BTCUSDT"),
            _ => None,
        }
    }

    async fn fetch_quote(config: &Config, symbol: &str) -> Result<FinnhubQuote, AppError> {
        let api_key = config
            .finnhub_api_key
            .as_deref()
            .filter(|key| !key.is_empty())
            .ok_or_else(|| {
                AppError::service_unavailable("Market data provider is not configured")
            })?;

        let url = format!(
            "{}/quote",
            config.finnhub_api_base_url.trim_end_matches('/')
        );
        let response = reqwest::Client::new()
            .get(url)
            .header("X-Finnhub-Token", api_key)
            .query(&[("symbol", symbol)])
            .send()
            .await
            .map_err(|_| AppError::service_unavailable("Market data provider is unavailable"))?;

        if !response.status().is_success() {
            return Err(AppError::service_unavailable(
                "Market data provider is unavailable",
            ));
        }

        let quote: FinnhubQuote = response
            .json()
            .await
            .map_err(|_| AppError::service_unavailable("Market data response is invalid"))?;

        if !quote.c.is_finite() || quote.c <= 0.0 || !quote.dp.is_finite() {
            return Err(AppError::service_unavailable(
                "Market data response is invalid",
            ));
        }

        Ok(quote)
    }

    /// Returns live quotes where Finnhub supports the instrument, falling back
    /// to the static snapshot for unsupported symbols or provider failures.
    pub async fn quotes(config: &Config) -> Vec<MarketQuoteResponse> {
        let mut output = WorkspaceService::fallback_quotes();

        for item in output.iter_mut() {
            let Some(symbol) = Self::finnhub_symbol(&item.pair) else {
                continue;
            };
            if let Ok(quote) = Self::fetch_quote(config, symbol).await {
                item.price = quote.c;
                item.change = quote.dp;
            }
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_workspace_pairs_to_finnhub_symbols() {
        assert_eq!(
            MarketDataService::finnhub_symbol("eur/usd"),
            Some("OANDA:EUR_USD")
        );
        assert_eq!(
            MarketDataService::finnhub_symbol("BTC/USD"),
            Some("BINANCE:BTCUSDT")
        );
        assert_eq!(MarketDataService::finnhub_symbol("UNKNOWN"), None);
    }
}
