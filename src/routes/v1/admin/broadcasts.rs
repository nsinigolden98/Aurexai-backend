use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::StrictAdminUser,
    serializer::broadcast::{
        BroadcastAcceptedResponse, BroadcastDeliveryListResponse, BroadcastListResponse,
        BroadcastQuery, BroadcastResponse, CreateBroadcastRequest,
    },
    services::broadcast::BroadcastService,
    utils::validation::validate_payload,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(queue))
        .route("/{id}/", get(get_broadcast))
        .route("/{id}/deliveries/", get(list_deliveries))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/broadcasts/",
    tag = "Admin",
    request_body = CreateBroadcastRequest,
    responses(
        (status = 202, description = "Broadcast queued", body = BroadcastAcceptedResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn queue(
    State(state): State<AppState>,
    StrictAdminUser(admin): StrictAdminUser,
    Json(payload): Json<CreateBroadcastRequest>,
) -> Result<(StatusCode, Json<BroadcastAcceptedResponse>), AppError> {
    validate_payload(&payload)?;
    let response = BroadcastService::queue(state, &admin, payload).await?;
    Ok((StatusCode::ACCEPTED, Json(response)))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/broadcasts/",
    tag = "Admin",
    params(
        ("page" = Option<u64>, Query, description = "Page number (default: 1)"),
        ("per_page" = Option<u64>, Query, description = "Items per page (default: 20, max: 100)")
    ),
    responses(
        (status = 200, description = "List broadcasts", body = BroadcastListResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn list(
    State(state): State<AppState>,
    StrictAdminUser(_admin): StrictAdminUser,
    Query(query): Query<BroadcastQuery>,
) -> Result<Json<BroadcastListResponse>, AppError> {
    let response = BroadcastService::list(&state.db, query).await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/broadcasts/{id}/",
    tag = "Admin",
    params(("id" = Uuid, Path, description = "Broadcast ID")),
    responses(
        (status = 200, description = "Broadcast detail", body = BroadcastResponse),
        (status = 404, description = "Broadcast not found", body = ErrorResponse)
    )
)]
pub async fn get_broadcast(
    State(state): State<AppState>,
    StrictAdminUser(_admin): StrictAdminUser,
    Path(id): Path<Uuid>,
) -> Result<Json<BroadcastResponse>, AppError> {
    let response = BroadcastService::get(&state.db, id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/broadcasts/{id}/deliveries/",
    tag = "Admin",
    params(
        ("id" = Uuid, Path, description = "Broadcast ID"),
        ("page" = Option<u64>, Query, description = "Page number (default: 1)"),
        ("per_page" = Option<u64>, Query, description = "Items per page (default: 20, max: 100)")
    ),
    responses(
        (status = 200, description = "List broadcast deliveries", body = BroadcastDeliveryListResponse),
        (status = 404, description = "Broadcast not found", body = ErrorResponse)
    )
)]
pub async fn list_deliveries(
    State(state): State<AppState>,
    StrictAdminUser(_admin): StrictAdminUser,
    Path(id): Path<Uuid>,
    Query(query): Query<BroadcastQuery>,
) -> Result<Json<BroadcastDeliveryListResponse>, AppError> {
    let response = BroadcastService::list_deliveries(
        &state.db,
        id,
        query.page.unwrap_or(1),
        query.per_page.unwrap_or(20),
    )
    .await?;
    Ok(Json(response))
}
