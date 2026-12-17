use serde::Deserialize;

use crate::{
    config::Config,
    error::AppError,
    serializer::workspace::{InstrumentSearchItem, MarketQuoteResponse},
    services::workspace::WorkspaceService,
};

#[derive(Debug, Deserialize)]
struct FinnhubSearch {
    #[serde(default)]
    result: Vec<FinnhubSearchItem>,
}

#[derive(Debug, Deserialize)]
struct FinnhubSearchItem {
    #[serde(default)]
    symbol: String,
    #[serde(default)]
    description: String,
    #[serde(default, rename = "displaySymbol")]
    display_symbol: String,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct FinnhubQuote {
    /// Current price.
    c: f64,
    /// Percent change.
    dp: f64,
}

const CURATED_SEARCH: [(&str, &str); 14] = [
    ("AAPL", "Apple Inc."),
    ("MSFT", "Microsoft Corporation"),
    ("NVDA", "NVIDIA Corporation"),
    ("TSLA", "Tesla, Inc."),
    ("AMZN", "Amazon.com, Inc."),
    ("GOOGL", "Alphabet Inc."),
    ("META", "Meta Platforms, Inc."),
    ("BINANCE:BTCUSDT", "Bitcoin / US Dollar"),
    ("BINANCE:ETHUSDT", "Ethereum / US Dollar"),
    ("BINANCE:SOLUSDT", "Solana / US Dollar"),
    ("OANDA:EUR_USD", "Euro / US Dollar"),
    ("OANDA:GBP_USD", "British Pound / US Dollar"),
    ("OANDA:USD_JPY", "US Dollar / Japanese Yen"),
    ("OANDA:XAU_USD", "Gold / US Dollar"),
];

pub struct MarketDataService;

impl MarketDataService {
    /// Display pair for a Finnhub symbol, if known.
    pub fn workspace_pair(symbol: &str) -> Option<&'static str> {
        match symbol.to_uppercase().as_str() {
            "OANDA:EUR_USD" => Some("EUR/USD"),
            "OANDA:GBP_USD" => Some("GBP/USD"),
            "OANDA:USD_JPY" => Some("USD/JPY"),
            "OANDA:XAU_USD" => Some("XAU/USD"),
            "OANDA:AUD_USD" => Some("AUD/USD"),
            "BINANCE:BTCUSDT" => Some("BTC/USD"),
            "BINANCE:ETHUSDT" => Some("ETH/USD"),
            "BINANCE:SOLUSDT" => Some("SOL/USD"),
            "OANDA:USD_CAD" => Some("USD/CAD"),
            "OANDA:USD_CHF" => Some("USD/CHF"),
            _ => None,
        }
    }

    /// Finnhub-compatible symbol for each instrument shown in the workspace.
    pub fn finnhub_symbol(pair: &str) -> Option<&'static str> {
        match pair.to_uppercase().as_str() {
            "EUR/USD" => Some("OANDA:EUR_USD"),
            "GBP/USD" => Some("OANDA:GBP_USD"),
            "USD/JPY" => Some("OANDA:USD_JPY"),
            "XAU/USD" => Some("OANDA:XAU_USD"),
            "AUD/USD" => Some("OANDA:AUD_USD"),
            "BTC/USD" => Some("BINANCE:BTCUSDT"),
            "ETH/USD" => Some("BINANCE:ETHUSDT"),
            "SOL/USD" => Some("BINANCE:SOLUSDT"),
            "USD/CAD" => Some("OANDA:USD_CAD"),
            "USD/CHF" => Some("OANDA:USD_CHF"),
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

    /// Broad instrument search backed by Finnhub `/search`.
    pub async fn search(config: &Config, query: &str) -> Vec<InstrumentSearchItem> {
        let needle = query.trim();
        let api_key = config
            .finnhub_api_key
            .as_deref()
            .filter(|key| !key.is_empty());

        if let Some(api_key) = api_key
            && !needle.is_empty()
        {
            let url = format!(
                "{}/search",
                config.finnhub_api_base_url.trim_end_matches('/')
            );
            if let Ok(response) = reqwest::Client::new()
                .get(url)
                .header("X-Finnhub-Token", api_key)
                .query(&[("q", needle)])
                .send()
                .await
                && response.status().is_success()
                && let Ok(parsed) = response.json::<FinnhubSearch>().await
            {
                let results: Vec<InstrumentSearchItem> = parsed
                    .result
                    .into_iter()
                    .filter(|item| !item.symbol.is_empty())
                    .take(50)
                    .map(|item| InstrumentSearchItem {
                        symbol: item.symbol,
                        description: item.description,
                        display_symbol: item.display_symbol,
                        kind: item.kind,
                    })
                    .collect();
                if !results.is_empty() {
                    return results;
                }
            }
        }

        CURATED_SEARCH
            .iter()
            .filter(|(symbol, description)| {
                needle.is_empty()
                    || symbol.to_lowercase().contains(&needle.to_lowercase())
                    || description.to_lowercase().contains(&needle.to_lowercase())
            })
            .map(|(symbol, description)| InstrumentSearchItem {
                symbol: symbol.to_string(),
                description: description.to_string(),
                display_symbol: symbol.to_string(),
                kind: "Curated".to_string(),
            })
            .collect()
    }

    /// Single live quote for an arbitrary symbol, with no fallback price.
    pub async fn quote_for_symbol(
        config: &Config,
        symbol: &str,
    ) -> Result<MarketQuoteResponse, AppError> {
        let symbol = symbol.trim().to_uppercase();
        if symbol.is_empty() {
            return Err(AppError::bad_request("symbol is required"));
        }
        let quote = Self::fetch_quote(config, &symbol).await?;
        let pair = Self::workspace_pair(&symbol).unwrap_or(&symbol).to_string();
        let name = CURATED_SEARCH
            .iter()
            .find(|(candidate, _)| *candidate == symbol)
            .map(|(_, description)| description.to_string())
            .unwrap_or_else(|| symbol.clone());

        Ok(MarketQuoteResponse {
            pair,
            name,
            price: quote.c,
            change: quote.dp,
            spread: "—".to_string(),
        })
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
