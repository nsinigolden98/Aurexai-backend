use axum::{
    Json, Router,
    extract::{
        Path, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::IntoResponse,
    routing::{delete, get, patch},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::CurrentUser,
    serializer::workspace::{
        AddWatchlistRequest, AutomationSettingsResponse, CandlePointResponse, CreateSignalRequest,
        InstrumentSearchItem, MarketQuoteResponse, OverviewResponse, SignalResponse,
        StrategyResponse, UpdateSignalStatusRequest, UpdateStrategyRequest, WatchlistItemResponse,
    },
    services::{
        market_data::MarketDataService, market_stream::MarketStream, workspace::WorkspaceService,
    },
};

#[derive(Debug, Deserialize)]
pub struct CandleQuery {
    pub symbol: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct QuoteQuery {
    pub symbol: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/overview/", get(overview))
        .route("/signals/", get(list_signals).post(create_signal))
        .route(
            "/signals/{id}/",
            get(get_signal)
                .patch(update_signal_status)
                .delete(delete_signal),
        )
        .route("/strategies/", get(list_strategies))
        .route("/strategies/{id}/", patch(update_strategy))
        .route("/automation/", get(get_automation).patch(update_automation))
        .route("/watchlist/", get(list_watchlist).post(add_watchlist))
        .route("/watchlist/{symbol}/", delete(remove_watchlist))
        .route("/markets/quotes/", get(market_quotes))
        .route("/markets/search/", get(search_instruments))
        .route("/markets/quote/", get(symbol_quote))
        .route("/markets/candles/", get(market_candles))
        .route("/markets/stream/", get(market_stream_ws))
}

#[utoipa::path(get, path = "/api/v1/workspace/overview/", tag = "Workspace",
    responses((status = 200, description = "Workspace summary", body = OverviewResponse),
              (status = 401, description = "Unauthorized", body = ErrorResponse)))]
pub async fn overview(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<OverviewResponse>, AppError> {
    Ok(Json(WorkspaceService::overview(&state.db, user.id).await?))
}

#[utoipa::path(get, path = "/api/v1/workspace/signals/", tag = "Workspace",
    responses((status = 200, description = "List signals", body = Vec<SignalResponse>)))]
pub async fn list_signals(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<SignalResponse>>, AppError> {
    Ok(Json(
        WorkspaceService::list_signals(&state.db, user.id).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/workspace/signals/{id}/", tag = "Workspace",
    params(("id" = Uuid, Path, description = "Signal ID")),
    responses((status = 200, description = "Signal detail", body = SignalResponse),
              (status = 404, description = "Not found", body = ErrorResponse)))]
pub async fn get_signal(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<SignalResponse>, AppError> {
    Ok(Json(
        WorkspaceService::get_signal(&state.db, user.id, id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/workspace/signals/", tag = "Workspace",
    request_body = CreateSignalRequest,
    responses((status = 201, description = "Signal created", body = SignalResponse)))]
pub async fn create_signal(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<CreateSignalRequest>,
) -> Result<(StatusCode, Json<SignalResponse>), AppError> {
    let response = WorkspaceService::create_signal(&state.db, user.id, payload).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(patch, path = "/api/v1/workspace/signals/{id}/", tag = "Workspace",
    params(("id" = Uuid, Path, description = "Signal ID")),
    request_body = UpdateSignalStatusRequest,
    responses((status = 200, description = "Signal updated", body = SignalResponse)))]
pub async fn update_signal_status(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateSignalStatusRequest>,
) -> Result<Json<SignalResponse>, AppError> {
    Ok(Json(
        WorkspaceService::update_signal_status(&state.db, user.id, id, payload.status).await?,
    ))
}

#[utoipa::path(delete, path = "/api/v1/workspace/signals/{id}/", tag = "Workspace",
    params(("id" = Uuid, Path, description = "Signal ID")),
    responses((status = 204, description = "Signal deleted")))]
pub async fn delete_signal(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    WorkspaceService::delete_signal(&state.db, user.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/workspace/strategies/", tag = "Workspace",
    responses((status = 200, description = "List strategies", body = Vec<StrategyResponse>)))]
pub async fn list_strategies(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<StrategyResponse>>, AppError> {
    Ok(Json(
        WorkspaceService::list_strategies(&state.db, user.id).await?,
    ))
}

#[utoipa::path(patch, path = "/api/v1/workspace/strategies/{id}/", tag = "Workspace",
    params(("id" = Uuid, Path, description = "Strategy ID")),
    request_body = UpdateStrategyRequest,
    responses((status = 200, description = "Strategy updated", body = StrategyResponse)))]
pub async fn update_strategy(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Json(payload): Json<UpdateStrategyRequest>,
) -> Result<Json<StrategyResponse>, AppError> {
    Ok(Json(
        WorkspaceService::update_strategy(&state.db, user.id, id, payload.enabled).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/workspace/automation/", tag = "Workspace",
    responses((status = 200, description = "Automation settings", body = AutomationSettingsResponse)))]
pub async fn get_automation(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<AutomationSettingsResponse>, AppError> {
    Ok(Json(
        WorkspaceService::get_automation(&state.db, user.id).await?,
    ))
}

#[utoipa::path(patch, path = "/api/v1/workspace/automation/", tag = "Workspace",
    request_body = AutomationSettingsResponse,
    responses((status = 200, description = "Automation settings updated", body = AutomationSettingsResponse)))]
pub async fn update_automation(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<AutomationSettingsResponse>,
) -> Result<Json<AutomationSettingsResponse>, AppError> {
    Ok(Json(
        WorkspaceService::update_automation(&state.db, user.id, payload).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/workspace/watchlist/", tag = "Workspace",
    responses((status = 200, description = "Watchlist", body = Vec<WatchlistItemResponse>)))]
pub async fn list_watchlist(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<WatchlistItemResponse>>, AppError> {
    Ok(Json(
        WorkspaceService::list_watchlist(&state.db, user.id).await?,
    ))
}

#[utoipa::path(post, path = "/api/v1/workspace/watchlist/", tag = "Workspace",
    request_body = AddWatchlistRequest,
    responses((status = 201, description = "Watchlist item added", body = WatchlistItemResponse)))]
pub async fn add_watchlist(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Json(payload): Json<AddWatchlistRequest>,
) -> Result<(StatusCode, Json<WatchlistItemResponse>), AppError> {
    let response = WorkspaceService::add_watchlist(&state.db, user.id, payload.symbol).await?;
    Ok((StatusCode::CREATED, Json(response)))
}

#[utoipa::path(delete, path = "/api/v1/workspace/watchlist/{symbol}/", tag = "Workspace",
    params(("symbol" = String, Path, description = "Instrument symbol")),
    responses((status = 204, description = "Watchlist item removed")))]
pub async fn remove_watchlist(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Path(symbol): Path<String>,
) -> Result<StatusCode, AppError> {
    WorkspaceService::remove_watchlist(&state.db, user.id, &symbol).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/workspace/markets/quotes/", tag = "Workspace",
    responses((status = 200, description = "Market quotes", body = Vec<MarketQuoteResponse>)))]
pub async fn market_quotes(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
) -> Result<Json<Vec<MarketQuoteResponse>>, AppError> {
    Ok(Json(MarketDataService::quotes(&state.config).await))
}

#[utoipa::path(get, path = "/api/v1/workspace/markets/candles/", tag = "Workspace",
    params(("symbol" = Option<String>, Query, description = "Instrument symbol")),
    responses((status = 200, description = "Candle points", body = Vec<CandlePointResponse>)))]
pub async fn market_candles(
    Query(query): Query<CandleQuery>,
    CurrentUser(_user): CurrentUser,
) -> Result<Json<Vec<CandlePointResponse>>, AppError> {
    Ok(Json(WorkspaceService::candles(
        query.symbol.as_deref().unwrap_or("EUR/USD"),
    )))
}

#[utoipa::path(get, path = "/api/v1/workspace/markets/search/", tag = "Workspace",
    params(("q" = Option<String>, Query, description = "Instrument search query")),
    responses((status = 200, description = "Instrument search results", body = Vec<InstrumentSearchItem>)))]
pub async fn search_instruments(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<InstrumentSearchItem>>, AppError> {
    Ok(Json(
        MarketDataService::search(&state.config, query.q.as_deref().unwrap_or("")).await,
    ))
}

#[utoipa::path(get, path = "/api/v1/workspace/markets/quote/", tag = "Workspace",
    params(("symbol" = Option<String>, Query, description = "Finnhub symbol")),
    responses((status = 200, description = "Live quote", body = MarketQuoteResponse),
              (status = 503, description = "Provider unavailable", body = ErrorResponse)))]
pub async fn symbol_quote(
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
    Query(query): Query<QuoteQuery>,
) -> Result<Json<MarketQuoteResponse>, AppError> {
    let symbol = query
        .symbol
        .as_deref()
        .ok_or_else(|| AppError::bad_request("symbol is required"))?;
    Ok(Json(
        MarketDataService::quote_for_symbol(&state.config, symbol).await?,
    ))
}

#[utoipa::path(get, path = "/api/v1/workspace/markets/stream/", tag = "Workspace",
    responses((status = 101, description = "WebSocket stream of live price updates")))]
pub async fn market_stream_ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    CurrentUser(_user): CurrentUser,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_market_socket(socket, state.market_stream.clone()))
}

async fn handle_market_socket(mut socket: WebSocket, stream: MarketStream) {
    for update in stream.snapshot().await {
        if socket
            .send(Message::Text(
                serde_json::to_string(&update).unwrap_or_default().into(),
            ))
            .await
            .is_err()
        {
            return;
        }
    }

    let mut rx = stream.subscribe();
    loop {
        tokio::select! {
            update = rx.recv() => {
                match update {
                    Ok(update) => {
                        let text = serde_json::to_string(&update).unwrap_or_default();
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            return;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                }
            }
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Close(_))) | None => return,
                    _ => {}
                }
            }
        }
    }
}
