use axum::{
    Json, Router,
    extract::{Query, State},
    routing::get,
};

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::economic_calendar::{EconomicCalendarQuery, EconomicCalendarResponse},
};

pub fn router() -> Router<AppState> {
    Router::new().route("/", get(get_economic_calendar))
}

#[utoipa::path(
    get,
    path = "/api/v1/analysis/economic-calendar/",
    tag = "Economic Calendar",
    params(EconomicCalendarQuery),
    responses(
        (status = 200, description = "Economic calendar events for the effective date range. If `from`/`to` are omitted, defaults to the request UTC date minus 1 calendar month through plus 1 calendar month. When `country` is supplied, events are filtered to that country and `country_metadata` is included.", body = EconomicCalendarResponse),
        (status = 400, description = "Invalid query parameters (date format/range or unknown country code)", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 503, description = "Economic calendar provider unavailable or not configured", body = ErrorResponse)
    )
)]
pub async fn get_economic_calendar(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Query(query): Query<EconomicCalendarQuery>,
) -> Result<Json<EconomicCalendarResponse>, AppError> {
    let response = state.economic_calendar_service.get_calendar(query).await?;
    Ok(Json(response))
}
