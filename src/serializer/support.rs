use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateSupportTicketRequest {
    #[validate(length(min = 3, max = 200, message = "Subject must be 3-200 characters"))]
    pub subject: String,
    #[validate(length(min = 1, max = 10000, message = "Message must be 1-10000 characters"))]
    pub message: String,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct SupportReplyRequest {
    #[validate(length(min = 1, max = 10000, message = "Message must be 1-10000 characters"))]
    pub message: String,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct UpdateTicketStatusRequest {
    #[validate(length(min = 1, message = "Status is required"))]
    pub status: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SupportTicketQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
    pub status: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupportMessageResponse {
    pub id: Uuid,
    pub sender_id: Uuid,
    pub body: String,
    pub is_admin_reply: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupportTicketResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub requester_name: String,
    pub requester_email: String,
    pub subject: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub messages: Vec<SupportMessageResponse>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SupportTicketListResponse {
    pub tickets: Vec<SupportTicketResponse>,
    pub page: u64,
    pub per_page: u64,
    pub total: u64,
    pub total_pages: u64,
}
