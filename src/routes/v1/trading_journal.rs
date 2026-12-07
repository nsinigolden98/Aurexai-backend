use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::trading_journal::{
        CreateTradingJournalEntryRequest, TradingJournalEntryResponse, TradingJournalListResponse,
        TradingJournalQuery,
    },
    services::trading_journal::TradingJournalService,
    utils::validation::validate_payload,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", post(create).get(list))
        .route("/{id}/", get(detail).delete(delete))
}

#[utoipa::path(
    post,
    path = "/api/v1/analysis/trading-journal/",
    tag = "Trading Journal",
    request_body = CreateTradingJournalEntryRequest,
    responses(
        (status = 201, description = "Entry created", body = TradingJournalEntryResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreateTradingJournalEntryRequest>,
) -> Result<(StatusCode, Json<TradingJournalEntryResponse>), AppError> {
    validate_payload(&payload)?;
    let response = TradingJournalService::create(&state.db, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(
    get,
    path = "/api/v1/analysis/trading-journal/",
    tag = "Trading Journal",
    params(
        ("page" = Option<u64>, Query, description = "Page number (default: 1)"),
        ("per_page" = Option<u64>, Query, description = "Items per page (default: 20, max: 100)")
    ),
    responses(
        (status = 200, description = "List current user's entries", body = TradingJournalListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Query(query): Query<TradingJournalQuery>,
) -> Result<Json<TradingJournalListResponse>, AppError> {
    let response = TradingJournalService::list(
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
    path = "/api/v1/analysis/trading-journal/{id}/",
    tag = "Trading Journal",
    params(("id" = Uuid, Path, description = "Entry ID")),
    responses(
        (status = 200, description = "Entry detail", body = TradingJournalEntryResponse),
        (status = 404, description = "Entry not found", body = ErrorResponse)
    )
)]
pub async fn detail(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<TradingJournalEntryResponse>, AppError> {
    let response = TradingJournalService::get(&state.db, user.id, id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    delete,
    path = "/api/v1/analysis/trading-journal/{id}/",
    tag = "Trading Journal",
    params(("id" = Uuid, Path, description = "Entry ID")),
    responses(
        (status = 204, description = "Entry deleted"),
        (status = 404, description = "Entry not found", body = ErrorResponse)
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    TradingJournalService::delete(&state.db, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
