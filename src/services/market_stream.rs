use std::{collections::HashMap, sync::Arc};

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{RwLock, broadcast};

#[derive(Clone, Debug, Serialize)]
pub struct PriceUpdate {
    pub symbol: String,
    pub price: f64,
    pub timestamp: String,
}

#[derive(Clone)]
pub struct MarketStream {
    prices: Arc<RwLock<HashMap<String, f64>>>,
    tx: broadcast::Sender<PriceUpdate>,
}

impl Default for MarketStream {
    fn default() -> Self {
        Self::new()
    }
}

impl MarketStream {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            prices: Arc::new(RwLock::new(HashMap::new())),
            tx,
        }
    }

    pub async fn publish(&self, symbol: &str, price: f64) {
        if !price.is_finite() || price <= 0.0 {
            return;
        }
        let key = symbol.trim().to_uppercase();
        if key.is_empty() {
            return;
        }

        {
            let mut prices = self.prices.write().await;
            prices.insert(key.clone(), price);
        }

        let _ = self.tx.send(PriceUpdate {
            symbol: key,
            price,
            timestamp: Utc::now().to_rfc3339(),
        });
    }

    pub async fn snapshot(&self) -> Vec<PriceUpdate> {
        let prices = self.prices.read().await;
        let timestamp = Utc::now().to_rfc3339();
        prices
            .iter()
            .map(|(symbol, price)| PriceUpdate {
                symbol: symbol.clone(),
                price: *price,
                timestamp: timestamp.clone(),
            })
            .collect()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PriceUpdate> {
        self.tx.subscribe()
    }
}
