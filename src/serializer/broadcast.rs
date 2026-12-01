use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Clone, Deserialize, ToSchema, Validate)]
pub struct BroadcastChannels {
    pub email: bool,
    pub notification: bool,
}

#[derive(Debug, Deserialize, ToSchema, Validate)]
pub struct CreateBroadcastRequest {
    #[validate(length(min = 1, max = 200, message = "Title is required"))]
    pub title: String,
    #[validate(length(min = 1, max = 10000, message = "Message is required"))]
    pub message: String,
    #[validate(length(max = 200, message = "Email subject is too long"))]
    pub email_subject: Option<String>,
    #[validate(url(message = "CTA link must be a valid URL"))]
    pub cta_link: Option<String>,
    pub channels: BroadcastChannels,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BroadcastQuery {
    pub page: Option<u64>,
    pub per_page: Option<u64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BroadcastResponse {
    pub id: Uuid,
    pub created_by: Uuid,
    pub title: String,
    pub message: String,
    pub email_subject: Option<String>,
    pub cta_link: Option<String>,
    pub send_email: bool,
    pub send_notification: bool,
    pub status: String,
    pub recipient_count: i32,
    pub email_sent_count: i32,
    pub notification_sent_count: i32,
    pub failed_count: i32,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BroadcastListResponse {
    pub broadcasts: Vec<BroadcastResponse>,
    pub page: u64,
    pub per_page: u64,
    pub total: u64,
    pub total_pages: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BroadcastDeliveryResponse {
    pub id: Uuid,
    pub user_id: Uuid,
    pub email_status: String,
    pub notification_status: String,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BroadcastDeliveryListResponse {
    pub deliveries: Vec<BroadcastDeliveryResponse>,
    pub page: u64,
    pub per_page: u64,
    pub total: u64,
    pub total_pages: u64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BroadcastAcceptedResponse {
    pub id: Uuid,
    pub status: String,
    pub message: String,
}
