use axum::{Json, Router, extract::State, http::StatusCode, routing::get};

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::risk_management::{
        CreateRiskManagementRequest, RiskManagementResponse, UpdateRiskManagementRequest,
    },
    services::risk_management::RiskManagementService,
};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/",
        get(get_settings)
            .post(create_settings)
            .patch(update_settings)
            .delete(delete_settings),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/analysis/risk-management/",
    tag = "Risk Management",
    responses(
        (status = 200, description = "Current user's risk management settings", body = RiskManagementResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Risk management settings not found", body = ErrorResponse)
    )
)]
pub async fn get_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<RiskManagementResponse>, AppError> {
    let response = RiskManagementService::get(&state.db, user.id).await?;
    Ok(Json(response))
}

#[utoipa::path(
    post,
    path = "/api/v1/analysis/risk-management/",
    tag = "Risk Management",
    request_body = CreateRiskManagementRequest,
    responses(
        (status = 201, description = "Risk management settings created", body = RiskManagementResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Settings already exist for this user", body = ErrorResponse)
    )
)]
pub async fn create_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreateRiskManagementRequest>,
) -> Result<(StatusCode, Json<RiskManagementResponse>), AppError> {
    let response = RiskManagementService::create(&state.db, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(
    patch,
    path = "/api/v1/analysis/risk-management/",
    tag = "Risk Management",
    request_body = UpdateRiskManagementRequest,
    responses(
        (status = 200, description = "Risk management settings updated", body = RiskManagementResponse),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Risk management settings not found", body = ErrorResponse)
    )
)]
pub async fn update_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<UpdateRiskManagementRequest>,
) -> Result<Json<RiskManagementResponse>, AppError> {
    let response = RiskManagementService::update(&state.db, user.id, payload).await?;
    Ok(Json(response))
}

#[utoipa::path(
    delete,
    path = "/api/v1/analysis/risk-management/",
    tag = "Risk Management",
    responses(
        (status = 204, description = "Risk management settings deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Risk management settings not found", body = ErrorResponse)
    )
)]
pub async fn delete_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<StatusCode, AppError> {
    RiskManagementService::delete(&state.db, user.id).await?;
    Ok(StatusCode::NO_CONTENT)
}
