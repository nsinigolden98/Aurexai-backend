use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::support::{
        CreateSupportTicketRequest, SupportReplyRequest, SupportTicketListResponse,
        SupportTicketQuery, SupportTicketResponse,
    },
    services::support::SupportService,
    utils::validation::validate_payload,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", post(create_ticket).get(list_tickets))
        .route("/{id}/", get(get_ticket))
        .route("/{id}/messages/", post(reply))
}

#[utoipa::path(
    post,
    path = "/api/v1/support/",
    tag = "Support",
    request_body = CreateSupportTicketRequest,
    responses(
        (status = 201, description = "Support ticket created", body = SupportTicketResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn create_ticket(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreateSupportTicketRequest>,
) -> Result<impl axum::response::IntoResponse, AppError> {
    validate_payload(&payload)?;
    let response = SupportService::create_ticket(
        &state.db,
        &state.config,
        &state.email_service,
        &state.notification_manager,
        &user,
        payload,
    )
    .await?;
    Ok((axum::http::StatusCode::CREATED, Json(response)))
}

#[utoipa::path(
    get,
    path = "/api/v1/support/",
    tag = "Support",
    params(
        ("page" = Option<u64>, Query, description = "Page number (default: 1)"),
        ("per_page" = Option<u64>, Query, description = "Items per page (default: 20, max: 100)")
    ),
    responses(
        (status = 200, description = "List current user's tickets", body = SupportTicketListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn list_tickets(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<SupportTicketQuery>,
) -> Result<Json<SupportTicketListResponse>, AppError> {
    let response = SupportService::list_for_user(
        &state.db,
        user.id,
        query.page.unwrap_or(1),
        query.per_page.unwrap_or(20),
    )
    .await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/support/{id}/",
    tag = "Support",
    params(("id" = Uuid, Path, description = "Ticket ID")),
    responses(
        (status = 200, description = "Ticket detail", body = SupportTicketResponse),
        (status = 404, description = "Ticket not found", body = ErrorResponse)
    )
)]
pub async fn get_ticket(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<SupportTicketResponse>, AppError> {
    let response = SupportService::get_for_user(&state.db, id, user.id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/api/v1/support/{id}/messages/",
    tag = "Support",
    params(("id" = Uuid, Path, description = "Ticket ID")),
    request_body = SupportReplyRequest,
    responses(
        (status = 200, description = "Reply added", body = SupportTicketResponse),
        (status = 404, description = "Ticket not found", body = ErrorResponse)
    )
)]
pub async fn reply(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<SupportReplyRequest>,
) -> Result<Json<SupportTicketResponse>, AppError> {
    validate_payload(&payload)?;
    let response =
        SupportService::user_reply(&state.db, &state.notification_manager, &user, id, payload)
            .await?;
    Ok(Json(response))
}
