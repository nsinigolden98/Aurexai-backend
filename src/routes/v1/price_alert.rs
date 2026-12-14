use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::get,
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::price_alert::{
        CreatePriceAlertRequest, PriceAlertListResponse, PriceAlertResponse,
        UpdatePriceAlertRequest,
    },
    services::price_alert::PriceAlertService,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}/", axum::routing::patch(update_enable).delete(delete))
}

#[utoipa::path(
    get,
    path = "/api/v1/analysis/price-alert/",
    tag = "Price Alert",
    responses(
        (status = 200, description = "List current user's price alerts", body = PriceAlertListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<PriceAlertListResponse>, AppError> {
    let response = PriceAlertService::list(&state.db, user.id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/api/v1/analysis/price-alert/",
    tag = "Price Alert",
    request_body = CreatePriceAlertRequest,
    responses(
        (status = 201, description = "Price alert created", body = PriceAlertResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    )
)]
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreatePriceAlertRequest>,
) -> Result<(StatusCode, Json<PriceAlertResponse>), AppError> {
    let response = PriceAlertService::create(&state.db, user.id, payload).await?;
    state.price_alert_monitor.notify_sync();
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/analysis/price-alert/{id}/",
    tag = "Price Alert",
    params(("id" = Uuid, Path, description = "Price alert ID")),
    request_body = UpdatePriceAlertRequest,
    responses(
        (status = 200, description = "Price alert updated (enable/disable/re-arm)", body = PriceAlertResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Price alert not found", body = ErrorResponse)
    )
)]
pub async fn update_enable(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdatePriceAlertRequest>,
) -> Result<Json<PriceAlertResponse>, AppError> {
    let response = PriceAlertService::update_enable(&state.db, user.id, id, payload).await?;
    state.price_alert_monitor.notify_sync();
    Ok(Json(response))
}

#[utoipa::path(
    delete,
    path = "/api/v1/analysis/price-alert/{id}/",
    tag = "Price Alert",
    params(("id" = Uuid, Path, description = "Price alert ID")),
    responses(
        (status = 204, description = "Price alert deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Price alert not found", body = ErrorResponse)
    )
)]
pub async fn delete(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    PriceAlertService::delete(&state.db, user.id, id).await?;
    state.price_alert_monitor.notify_sync();
    Ok(StatusCode::NO_CONTENT)
}
