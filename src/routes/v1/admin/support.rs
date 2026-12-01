use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::AdminUser,
    serializer::support::{
        SupportReplyRequest, SupportTicketListResponse, SupportTicketQuery, SupportTicketResponse,
        UpdateTicketStatusRequest,
    },
    services::support::SupportService,
    utils::validation::validate_payload,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list_tickets))
        .route("/{id}/", get(get_ticket).patch(update_status))
        .route("/{id}/messages/", post(admin_reply))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/support/",
    tag = "Admin",
    params(
        ("page" = Option<u64>, Query, description = "Page number (default: 1)"),
        ("per_page" = Option<u64>, Query, description = "Items per page (default: 20, max: 100)"),
        ("status" = Option<String>, Query, description = "Filter by status")
    ),
    responses(
        (status = 200, description = "List support tickets", body = SupportTicketListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn list_tickets(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Query(query): Query<SupportTicketQuery>,
) -> Result<Json<SupportTicketListResponse>, AppError> {
    let response = SupportService::list_all(&state.db, query).await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/support/{id}/",
    tag = "Admin",
    params(("id" = Uuid, Path, description = "Ticket ID")),
    responses(
        (status = 200, description = "Ticket detail", body = SupportTicketResponse),
        (status = 404, description = "Ticket not found", body = ErrorResponse)
    )
)]
pub async fn get_ticket(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<SupportTicketResponse>, AppError> {
    let response = SupportService::get_any(&state.db, id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/support/{id}/",
    tag = "Admin",
    params(("id" = Uuid, Path, description = "Ticket ID")),
    request_body = UpdateTicketStatusRequest,
    responses(
        (status = 200, description = "Status updated", body = SupportTicketResponse),
        (status = 404, description = "Ticket not found", body = ErrorResponse)
    )
)]
pub async fn update_status(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateTicketStatusRequest>,
) -> Result<Json<SupportTicketResponse>, AppError> {
    validate_payload(&payload)?;
    let response =
        SupportService::update_status(&state.db, &state.notification_manager, id, payload).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/support/{id}/messages/",
    tag = "Admin",
    params(("id" = Uuid, Path, description = "Ticket ID")),
    request_body = SupportReplyRequest,
    responses(
        (status = 200, description = "Reply added", body = SupportTicketResponse),
        (status = 404, description = "Ticket not found", body = ErrorResponse)
    )
)]
pub async fn admin_reply(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<SupportReplyRequest>,
) -> Result<Json<SupportTicketResponse>, AppError> {
    validate_payload(&payload)?;
    let response = SupportService::admin_reply(
        &state.db,
        &state.email_service,
        &state.notification_manager,
        admin.id,
        id,
        payload,
    )
    .await?;
    Ok(Json(response))
}
