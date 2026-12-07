use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateTradingJournalEntryRequest {
    #[validate(length(min = 1, max = 100, message = "Instrument is required"))]
    pub instrument: String,
    #[validate(length(min = 1, message = "Outcome is required"))]
    pub outcome: String,
    #[validate(length(min = 1, message = "Amount is required"))]
    pub amount: String,
    #[validate(length(min = 3, max = 3, message = "Currency must be 3 characters"))]
    pub currency: Option<String>,
    #[validate(length(max = 10000, message = "Note is too long"))]
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TradingJournalQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TradingJournalEntryResponse {
    pub id: Uuid,
    pub instrument: String,
    pub outcome: String,
    pub amount: String,
    pub currency: String,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TradingJournalListResponse {
    pub entries: Vec<TradingJournalEntryResponse>,
    pub page: u64,
    pub per_page: u64,
    pub total: u64,
    pub total_pages: u64,
}
