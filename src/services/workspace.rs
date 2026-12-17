use chrono::Utc;
use rust_decimal::prelude::ToPrimitive;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    error::AppError,
    models::{
        notification, risk_management, trading_journal_entry, workspace_automation,
        workspace_signal, workspace_strategy, workspace_watchlist,
    },
    serializer::workspace::{
        AutomationSettingsResponse, CandlePointResponse, CreateSignalRequest, MarketQuoteResponse,
        OverviewResponse, SignalResponse, StrategyResponse, WatchlistItemResponse,
    },
};

const DEFAULT_STRATEGIES: [(&str, &str, &str, bool); 5] = [
    (
        "Trend following",
        "Identify directional bias using moving averages and market structure.",
        "Trend",
        true,
    ),
    (
        "RSI divergence",
        "Look for momentum divergence around key support and resistance.",
        "Momentum",
        true,
    ),
    (
        "Breakout retest",
        "Wait for a confirmed breakout and retest of a key price level.",
        "Price action",
        true,
    ),
    (
        "Supply & demand",
        "Map institutional zones and evaluate rejection or continuation.",
        "Price action",
        false,
    ),
    (
        "Moving average crossover",
        "Use fast and slow moving-average alignment for trend shifts.",
        "Trend",
        false,
    ),
];

const FALLBACK_QUOTES: [(&str, &str, f64, f64, &str); 10] = [
    ("EUR/USD", "Euro / US Dollar", 1.08426, 0.24, "0.8"),
    (
        "GBP/USD",
        "British Pound / US Dollar",
        1.26714,
        -0.18,
        "1.1",
    ),
    ("USD/JPY", "US Dollar / Japanese Yen", 149.382, 0.31, "0.9"),
    ("XAU/USD", "Gold / US Dollar", 2034.82, 0.62, "2.4"),
    (
        "AUD/USD",
        "Australian Dollar / US Dollar",
        0.65382,
        -0.11,
        "1.0",
    ),
    ("BTC/USD", "Bitcoin / US Dollar", 67428.5, 1.42, "8.5"),
    ("ETH/USD", "Ethereum / US Dollar", 3520.4, 0.88, "1.8"),
    ("SOL/USD", "Solana / US Dollar", 172.35, -0.42, "0.6"),
    (
        "USD/CAD",
        "US Dollar / Canadian Dollar",
        1.3612,
        0.12,
        "1.2",
    ),
    ("USD/CHF", "US Dollar / Swiss Franc", 0.8914, -0.08, "1.4"),
];

pub struct WorkspaceService;

impl WorkspaceService {
    // Signals

    pub async fn list_signals(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<Vec<SignalResponse>, AppError> {
        let rows = workspace_signal::Entity::find()
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .order_by_desc(workspace_signal::Column::CreatedAt)
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        rows.iter().map(signal_response).collect()
    }

    pub async fn get_signal(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<SignalResponse, AppError> {
        let row = workspace_signal::Entity::find_by_id(id)
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Signal not found"))?;
        signal_response(&row)
    }

    pub async fn create_signal(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: CreateSignalRequest,
    ) -> Result<SignalResponse, AppError> {
        let pair = required(&payload.pair, "pair")?.to_uppercase();
        let direction = required(&payload.direction, "direction")?.to_uppercase();
        let timeframe = required(&payload.timeframe, "timeframe")?.to_uppercase();
        let status = required(&payload.status, "status")?.to_uppercase();
        if payload.confidence < 0 || payload.confidence > 100 {
            return Err(AppError::bad_request(
                "confidence must be between 0 and 100",
            ));
        }

        let now = Utc::now();
        let model = workspace_signal::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_id),
            pair: Set(pair),
            direction: Set(direction),
            timeframe: Set(timeframe),
            entry: Set(payload.entry),
            stop_loss: Set(payload.stop_loss),
            take_profits: Set(json!(payload.take_profits)),
            confidence: Set(payload.confidence),
            strategy: Set(payload.strategy.trim().to_string()),
            rationale: Set(payload.rationale.trim().to_string()),
            status: Set(status),
            risk_reward: Set(payload.risk_reward.trim().to_string()),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("failed to create signal: {e}")))?;

        signal_response(&model)
    }

    pub async fn update_signal_status(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
        status: String,
    ) -> Result<SignalResponse, AppError> {
        let model = workspace_signal::Entity::find_by_id(id)
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Signal not found"))?;

        let mut active: workspace_signal::ActiveModel = model.into();
        active.status = Set(required(&status, "status")?.to_uppercase());
        active.updated_at = Set(Utc::now());
        let updated = active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to update signal: {e}")))?;
        signal_response(&updated)
    }

    pub async fn delete_signal(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
    ) -> Result<(), AppError> {
        let result = workspace_signal::Entity::delete_many()
            .filter(workspace_signal::Column::Id.eq(id))
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        if result.rows_affected == 0 {
            return Err(AppError::not_found("Signal not found"));
        }
        Ok(())
    }

    // Strategies

    pub async fn ensure_seeded(db: &DatabaseConnection, user_id: Uuid) -> Result<(), AppError> {
        let existing = workspace_strategy::Entity::find()
            .filter(workspace_strategy::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        if existing > 0 {
            return Ok(());
        }

        let now = Utc::now();
        for (name, description, category, enabled) in DEFAULT_STRATEGIES {
            workspace_strategy::ActiveModel {
                id: Set(Uuid::new_v4()),
                user_id: Set(user_id),
                name: Set(name.to_string()),
                description: Set(description.to_string()),
                category: Set(category.to_string()),
                enabled: Set(enabled),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to seed strategies: {e}")))?;
        }
        Ok(())
    }

    pub async fn list_strategies(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<Vec<StrategyResponse>, AppError> {
        Self::ensure_seeded(db, user_id).await?;
        let rows = workspace_strategy::Entity::find()
            .filter(workspace_strategy::Column::UserId.eq(user_id))
            .order_by_asc(workspace_strategy::Column::CreatedAt)
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        Ok(rows.iter().map(strategy_response).collect())
    }

    pub async fn update_strategy(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
        enabled: bool,
    ) -> Result<StrategyResponse, AppError> {
        let row = workspace_strategy::Entity::find_by_id(id)
            .filter(workspace_strategy::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Strategy not found"))?;
        let mut active: workspace_strategy::ActiveModel = row.into();
        active.enabled = Set(enabled);
        active.updated_at = Set(Utc::now());
        let updated = active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to update strategy: {e}")))?;
        Ok(strategy_response(&updated))
    }

    // Automation

    pub async fn get_automation(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<AutomationSettingsResponse, AppError> {
        let row = workspace_automation::Entity::find()
            .filter(workspace_automation::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        Ok(match row {
            Some(row) => AutomationSettingsResponse {
                enabled: row.enabled,
                run_time: row.run_time,
                timezone: row.timezone,
                frequency: row.frequency,
                mode: row.mode,
            },
            None => AutomationSettingsResponse {
                enabled: false,
                run_time: "08:00".to_string(),
                timezone: "UTC".to_string(),
                frequency: "Daily".to_string(),
                mode: "Generate signals only".to_string(),
            },
        })
    }

    pub async fn update_automation(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: AutomationSettingsResponse,
    ) -> Result<AutomationSettingsResponse, AppError> {
        let now = Utc::now();
        let existing = workspace_automation::Entity::find()
            .filter(workspace_automation::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let model = match existing {
            Some(row) => {
                let mut active: workspace_automation::ActiveModel = row.into();
                active.enabled = Set(payload.enabled);
                active.run_time = Set(payload.run_time.clone());
                active.timezone = Set(payload.timezone.clone());
                active.frequency = Set(payload.frequency.clone());
                active.mode = Set(payload.mode.clone());
                active.updated_at = Set(now);
                active
                    .update(db)
                    .await
                    .map_err(|e| AppError::internal(format!("failed to update automation: {e}")))?
            }
            None => workspace_automation::ActiveModel {
                id: Set(Uuid::new_v4()),
                user_id: Set(user_id),
                enabled: Set(payload.enabled),
                run_time: Set(payload.run_time.clone()),
                timezone: Set(payload.timezone.clone()),
                frequency: Set(payload.frequency.clone()),
                mode: Set(payload.mode.clone()),
                created_at: Set(now),
                updated_at: Set(now),
            }
            .insert(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to create automation: {e}")))?,
        };

        Ok(AutomationSettingsResponse {
            enabled: model.enabled,
            run_time: model.run_time,
            timezone: model.timezone,
            frequency: model.frequency,
            mode: model.mode,
        })
    }

    // Watchlist

    pub async fn list_watchlist(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<Vec<WatchlistItemResponse>, AppError> {
        let rows = workspace_watchlist::Entity::find()
            .filter(workspace_watchlist::Column::UserId.eq(user_id))
            .order_by_asc(workspace_watchlist::Column::Symbol)
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        Ok(rows
            .iter()
            .map(|row| WatchlistItemResponse {
                symbol: row.symbol.clone(),
                created_at: row.created_at,
            })
            .collect())
    }

    pub async fn add_watchlist(
        db: &DatabaseConnection,
        user_id: Uuid,
        symbol: String,
    ) -> Result<WatchlistItemResponse, AppError> {
        let symbol = required(&symbol, "symbol")?.to_uppercase();
        let existing = workspace_watchlist::Entity::find()
            .filter(workspace_watchlist::Column::UserId.eq(user_id))
            .filter(workspace_watchlist::Column::Symbol.eq(&symbol))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        if let Some(row) = existing {
            return Ok(WatchlistItemResponse {
                symbol: row.symbol,
                created_at: row.created_at,
            });
        }

        let model = workspace_watchlist::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_id),
            symbol: Set(symbol),
            created_at: Set(Utc::now()),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("failed to add watchlist item: {e}")))?;

        Ok(WatchlistItemResponse {
            symbol: model.symbol,
            created_at: model.created_at,
        })
    }

    pub async fn remove_watchlist(
        db: &DatabaseConnection,
        user_id: Uuid,
        symbol: &str,
    ) -> Result<(), AppError> {
        let result = workspace_watchlist::Entity::delete_many()
            .filter(workspace_watchlist::Column::UserId.eq(user_id))
            .filter(workspace_watchlist::Column::Symbol.eq(symbol.to_uppercase()))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        if result.rows_affected == 0 {
            return Err(AppError::not_found("Watchlist item not found"));
        }
        Ok(())
    }

    // Market fallback dataset

    pub fn fallback_quotes() -> Vec<MarketQuoteResponse> {
        FALLBACK_QUOTES
            .iter()
            .map(|(pair, name, price, change, spread)| MarketQuoteResponse {
                pair: pair.to_string(),
                name: name.to_string(),
                price: *price,
                change: *change,
                spread: spread.to_string(),
            })
            .collect()
    }

    pub fn candles(symbol: &str) -> Vec<CandlePointResponse> {
        let symbol = symbol.to_uppercase();
        let base = FALLBACK_QUOTES
            .iter()
            .find(|(pair, _, _, _, _)| *pair == symbol)
            .map(|(_, _, price, _, _)| *price)
            .unwrap_or(1.0);
        let scale = if base > 1000.0 { 1.0 } else { base * 0.002 };
        (1..=28)
            .map(|i| CandlePointResponse {
                time: format!("{:02}:00", i),
                price: base + (i as f64 * 0.55).sin() * scale + (i as f64) * scale * 0.09,
            })
            .collect()
    }

    // Overview aggregate

    pub async fn overview(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<OverviewResponse, AppError> {
        let total_signals = workspace_signal::Entity::find()
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let active_signals = workspace_signal::Entity::find()
            .filter(workspace_signal::Column::UserId.eq(user_id))
            .filter(workspace_signal::Column::Status.eq("ACTIVE"))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let strategies = workspace_strategy::Entity::find()
            .filter(workspace_strategy::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let journal_entries = trading_journal_entry::Entity::find()
            .filter(trading_journal_entry::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let notifications = notification::Entity::find()
            .filter(notification::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let watchlist = workspace_watchlist::Entity::find()
            .filter(workspace_watchlist::Column::UserId.eq(user_id))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let risk = risk_management::Entity::find()
            .filter(risk_management::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let risk_per_trade = risk.and_then(|row| row.risk_per_trade.to_f64());

        Ok(OverviewResponse {
            total_signals,
            active_signals,
            strategies,
            journal_entries,
            notifications,
            watchlist,
            risk_per_trade,
        })
    }
}

fn required<'a>(value: &'a str, field: &str) -> Result<&'a str, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request(format!("`{field}` is required")));
    }
    Ok(trimmed)
}

fn signal_response(model: &workspace_signal::Model) -> Result<SignalResponse, AppError> {
    let take_profits = model
        .take_profits
        .as_array()
        .map(|items| items.iter().filter_map(|v| v.as_f64()).collect::<Vec<_>>())
        .unwrap_or_default();
    Ok(SignalResponse {
        id: model.id,
        pair: model.pair.clone(),
        direction: model.direction.clone(),
        timeframe: model.timeframe.clone(),
        entry: model.entry,
        stop_loss: model.stop_loss,
        take_profits,
        confidence: model.confidence,
        strategy: model.strategy.clone(),
        rationale: model.rationale.clone(),
        status: model.status.clone(),
        risk_reward: model.risk_reward.clone(),
        created_at: model.created_at,
    })
}

fn strategy_response(model: &workspace_strategy::Model) -> StrategyResponse {
    StrategyResponse {
        id: model.id,
        name: model.name.clone(),
        description: model.description.clone(),
        category: model.category.clone(),
        enabled: model.enabled,
    }
}
