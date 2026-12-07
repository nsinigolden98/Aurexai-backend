use std::str::FromStr;

use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::trading_journal_entry,
    serializer::trading_journal::{
        CreateTradingJournalEntryRequest, TradingJournalEntryResponse, TradingJournalListResponse,
    },
};

const OUTCOMES: [&str; 3] = ["win", "loss", "breakeven"];
const DEFAULT_CURRENCY: &str = "USD";
const MAX_SCALE: u32 = 4;

pub struct TradingJournalService;

impl TradingJournalService {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: CreateTradingJournalEntryRequest,
    ) -> Result<TradingJournalEntryResponse, AppError> {
        let instrument = payload.instrument.trim();
        if instrument.is_empty() {
            return Err(AppError::bad_request("Instrument is required"));
        }

        let outcome = payload.outcome.trim().to_lowercase();
        if !OUTCOMES.contains(&outcome.as_str()) {
            return Err(AppError::bad_request(
                "Outcome must be win, loss, or breakeven",
            ));
        }

        let amount = Decimal::from_str(payload.amount.trim())
            .map_err(|_| AppError::bad_request("Amount must be a valid decimal"))?;
        if amount.scale() > MAX_SCALE {
            return Err(AppError::bad_request(
                "Amount cannot have more than 4 decimal places",
            ));
        }

        let currency = payload
            .currency
            .map(|c| c.trim().to_uppercase())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| DEFAULT_CURRENCY.to_string());
        if !is_valid_currency(&currency) {
            return Err(AppError::bad_request("Currency must be a 3-letter code"));
        }

        let note = payload
            .note
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());

        let model = trading_journal_entry::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_id),
            instrument: Set(instrument.to_string()),
            outcome: Set(outcome),
            amount: Set(amount),
            currency: Set(currency),
            note: Set(note),
            created_at: Set(Utc::now()),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        Ok(to_response(&model))
    }

    pub async fn list(
        db: &DatabaseConnection,
        user_id: Uuid,
        page: u64,
        per_page: u64,
    ) -> Result<TradingJournalListResponse, AppError> {
        let page = page.max(1);
        let per_page = per_page.clamp(1, 100);

        let paginator = trading_journal_entry::Entity::find()
            .filter(trading_journal_entry::Column::UserId.eq(user_id))
            .order_by_desc(trading_journal_entry::Column::CreatedAt)
            .paginate(db, per_page);

        let total = paginator
            .num_items()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let total_pages = paginator
            .num_pages()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let entries = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        Ok(TradingJournalListResponse {
            entries: entries.iter().map(to_response).collect(),
            page,
            per_page,
            total,
            total_pages,
        })
    }

    pub async fn get(
        db: &DatabaseConnection,
        user_id: Uuid,
        entry_id: Uuid,
    ) -> Result<TradingJournalEntryResponse, AppError> {
        let model = trading_journal_entry::Entity::find_by_id(entry_id)
            .filter(trading_journal_entry::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Trading journal entry not found"))?;
        Ok(to_response(&model))
    }

    pub async fn delete(
        db: &DatabaseConnection,
        user_id: Uuid,
        entry_id: Uuid,
    ) -> Result<(), AppError> {
        let result = trading_journal_entry::Entity::delete_many()
            .filter(trading_journal_entry::Column::Id.eq(entry_id))
            .filter(trading_journal_entry::Column::UserId.eq(user_id))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        if result.rows_affected == 0 {
            return Err(AppError::not_found("Trading journal entry not found"));
        }
        Ok(())
    }
}

fn is_valid_currency(currency: &str) -> bool {
    currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase())
}

fn to_response(model: &trading_journal_entry::Model) -> TradingJournalEntryResponse {
    TradingJournalEntryResponse {
        id: model.id,
        instrument: model.instrument.clone(),
        outcome: model.outcome.clone(),
        amount: model.amount.to_string(),
        currency: model.currency.clone(),
        note: model.note.clone(),
        created_at: model.created_at,
    }
}
