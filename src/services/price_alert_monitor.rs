use std::{collections::HashSet, sync::Arc, time::Duration};

use futures::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use sea_orm::{DatabaseConnection, EntityTrait};
use serde::Deserialize;
use std::str::FromStr;
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::{
    config::Config,
    models::user,
    serializer::price_alert::PriceAlertCondition,
    services::{
        email::EmailService, market_data::MarketDataService, market_stream::MarketStream,
        notification::NotificationService, price_alert::PriceAlertService,
    },
};

#[derive(Debug, Clone)]
pub enum PriceAlertMonitorCommand {
    Sync,
}

#[derive(Clone, Debug)]
pub struct PriceAlertMonitorHandle {
    tx: Option<mpsc::Sender<PriceAlertMonitorCommand>>,
}

impl PriceAlertMonitorHandle {
    pub fn noop() -> Self {
        Self { tx: None }
    }

    pub fn new(tx: mpsc::Sender<PriceAlertMonitorCommand>) -> Self {
        Self { tx: Some(tx) }
    }

    pub fn notify_sync(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(PriceAlertMonitorCommand::Sync);
        }
    }
}

#[derive(Debug, Deserialize)]
struct FinnhubWsMessage {
    #[serde(rename = "type")]
    msg_type: String,
    #[serde(default)]
    data: Vec<FinnhubTrade>,
}

#[derive(Debug, Deserialize)]
struct FinnhubTrade {
    #[serde(default)]
    s: String,
    #[serde(default)]
    p: f64,
}

pub fn spawn(
    db: DatabaseConnection,
    config: Arc<Config>,
    email_service: EmailService,
    notification_manager: crate::services::notification::NotificationManager,
    market_stream: MarketStream,
) -> PriceAlertMonitorHandle {
    let Some(api_key) = config.finnhub_api_key.clone() else {
        tracing::info!("FINNHUB_API_KEY not set; price alert monitor disabled");
        return PriceAlertMonitorHandle::noop();
    };
    if api_key.trim().is_empty() {
        tracing::info!("FINNHUB_API_KEY is empty; price alert monitor disabled");
        return PriceAlertMonitorHandle::noop();
    }

    let (tx, rx) = mpsc::channel::<PriceAlertMonitorCommand>(128);
    let handle = PriceAlertMonitorHandle::new(tx);

    tokio::spawn(async move {
        run_loop(
            db,
            config,
            api_key,
            email_service,
            notification_manager,
            market_stream,
            rx,
        )
        .await;
    });

    handle
}

async fn run_loop(
    db: DatabaseConnection,
    config: Arc<Config>,
    api_key: String,
    email_service: EmailService,
    notification_manager: crate::services::notification::NotificationManager,
    market_stream: MarketStream,
    mut rx: mpsc::Receiver<PriceAlertMonitorCommand>,
) {
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(30);

    loop {
        match connect_and_run(
            &db,
            &config,
            &api_key,
            &email_service,
            &notification_manager,
            &market_stream,
            &mut rx,
        )
        .await
        {
            Ok(()) => {
                tracing::info!("price alert monitor stopped");
                return;
            }
            Err(e) => {
                tracing::warn!(error = %e, "price alert websocket disconnected; reconnecting");
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(max_backoff);
            }
        }
    }
}

async fn connect_and_run(
    db: &DatabaseConnection,
    config: &Config,
    api_key: &str,
    email_service: &EmailService,
    notification_manager: &crate::services::notification::NotificationManager,
    market_stream: &MarketStream,
    rx: &mut mpsc::Receiver<PriceAlertMonitorCommand>,
) -> Result<(), String> {
    let base = config.finnhub_websocket_url.trim_end_matches('/');
    let url = format!("{base}?token={api_key}");
    tracing::info!("connecting price alert monitor to Finnhub websocket");

    let (ws_stream, _) = connect_async(&url).await.map_err(|e| {
        let safe = e.to_string().replace(api_key, "[REDACTED]");
        format!("websocket connect failed: {safe}")
    })?;

    let (mut write, mut read) = ws_stream.split();
    let mut subscribed: HashSet<String> = HashSet::new();

    sync_subscriptions(db, &mut write, &mut subscribed).await?;

    let mut periodic = tokio::time::interval(Duration::from_secs(30));
    periodic.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

    loop {
        tokio::select! {
            maybe_cmd = rx.recv() => {
                match maybe_cmd {
                    Some(PriceAlertMonitorCommand::Sync) => {
                        sync_subscriptions(db, &mut write, &mut subscribed).await?;
                    }
                    None => return Ok(()),
                }
            }
            _ = periodic.tick() => {
                sync_subscriptions(db, &mut write, &mut subscribed).await?;
            }
            msg = read.next() => {
                let Some(msg) = msg else {
                    return Err("websocket stream ended".to_string());
                };
                let msg = msg.map_err(|e| format!("websocket receive error: {e}"))?;
                match msg {
                    Message::Text(text) => {
                        handle_text_message(db, email_service, notification_manager, market_stream, &text).await;
                    }
                    Message::Ping(payload) => {
                        write
                            .send(Message::Pong(payload))
                            .await
                            .map_err(|e| format!("websocket pong failed: {e}"))?;
                    }
                    Message::Close(_) => return Err("websocket closed by server".to_string()),
                    _ => {}
                }
            }
        }
    }
}

async fn sync_subscriptions<S>(
    db: &DatabaseConnection,
    write: &mut S,
    subscribed: &mut HashSet<String>,
) -> Result<(), String>
where
    S: futures::Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let instruments = PriceAlertService::active_instruments(db)
        .await
        .map_err(|e| e.message.clone())?;
    let watchlist = crate::models::workspace_watchlist::Entity::find()
        .all(db)
        .await
        .map_err(|e| format!("db error: {e}"))?;
    let mut desired: HashSet<String> = instruments.into_iter().collect();
    for item in watchlist {
        if let Some(symbol) = MarketDataService::finnhub_symbol(&item.symbol) {
            desired.insert(symbol.to_string());
        } else {
            desired.insert(item.symbol.to_uppercase());
        }
    }

    let to_remove: Vec<String> = subscribed.difference(&desired).cloned().collect();
    for symbol in to_remove {
        let payload = serde_json::json!({"type":"unsubscribe","symbol": symbol});
        write
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(|e| format!("websocket unsubscribe failed: {e}"))?;
        subscribed.remove(&symbol);
    }

    let to_add: Vec<String> = desired.difference(subscribed).cloned().collect();
    for symbol in to_add {
        let payload = serde_json::json!({"type":"subscribe","symbol": symbol});
        write
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(|e| format!("websocket subscribe failed: {e}"))?;
        subscribed.insert(symbol);
    }

    Ok(())
}

async fn handle_text_message(
    db: &DatabaseConnection,
    email_service: &EmailService,
    notification_manager: &crate::services::notification::NotificationManager,
    market_stream: &MarketStream,
    text: &str,
) {
    let parsed: FinnhubWsMessage = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return,
    };

    if parsed.msg_type != "trade" {
        return;
    }

    for trade in parsed.data {
        if trade.s.trim().is_empty() || !trade.p.is_finite() || trade.p <= 0.0 {
            continue;
        }

        let current_price = match Decimal::from_str(&trade.p.to_string()) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if current_price <= Decimal::ZERO {
            continue;
        }

        let symbol = trade.s.trim().to_uppercase();
        market_stream.publish(&symbol, trade.p).await;
        if let Some(pair) = MarketDataService::workspace_pair(&symbol) {
            market_stream.publish(pair, trade.p).await;
        }
        let claimed = match PriceAlertService::claim_triggered_for_price(db, &symbol, current_price)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::error!(error = %e.message, symbol = %symbol, "failed to evaluate price alerts");
                continue;
            }
        };

        for alert in claimed {
            if let Err(e) = notify_triggered(
                db,
                email_service,
                notification_manager,
                &alert,
                current_price,
            )
            .await
            {
                tracing::error!(error = %e, alert_id = %alert.id, "failed to deliver price alert notification");
            }
        }
    }
}

async fn notify_triggered(
    db: &DatabaseConnection,
    email_service: &EmailService,
    notification_manager: &crate::services::notification::NotificationManager,
    alert: &crate::models::price_alert::Model,
    current_price: Decimal,
) -> Result<(), String> {
    let condition = PriceAlertCondition::parse(&alert.condition)
        .map(|c| c.as_str().to_string())
        .unwrap_or_else(|| alert.condition.clone());

    let target = alert.target_price.normalize().to_string();
    let current = current_price.normalize().to_string();

    let title = "Price alert reached".to_string();
    let message = format!(
        "{} reached {} ({} target {}).",
        alert.instrument, current, condition, target
    );

    NotificationService::create_and_publish(
        db,
        notification_manager,
        alert.user_id,
        &title,
        &message,
        "price_alert",
    )
    .await
    .map_err(|e| e.message.clone())?;

    let user = user::Entity::find_by_id(alert.user_id)
        .one(db)
        .await
        .map_err(|e| format!("db error: {e}"))?;

    if let Some(user) = user {
        let to_name = format!("{} {}", user.name, user.surname).trim().to_string();
        let to_name = if to_name.is_empty() {
            user.email.clone()
        } else {
            to_name
        };
        if let Err(e) = email_service
            .send_price_alert_email(
                &user.email,
                &to_name,
                &alert.instrument,
                &condition,
                &target,
                &current,
            )
            .await
        {
            tracing::error!(error = %e.message, user_id = %alert.user_id, "failed to send price alert email");
        }
    }

    Ok(())
}
