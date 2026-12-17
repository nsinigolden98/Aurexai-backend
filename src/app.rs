use std::sync::Arc;

use axum::{
    Json, Router,
    http::{HeaderValue, Method},
    routing::get,
};
use sea_orm::DatabaseConnection;
use serde::Serialize;
use tower_http::{
    cors::{AllowOrigin, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use utoipa::OpenApi;
// Redoc served via custom HTML endpoint.
use utoipa_swagger_ui::SwaggerUi;

use crate::{
    config::Config,
    error::ErrorResponse,
    routes,
    services::{
        economic_calendar::EconomicCalendarService, email::EmailService,
        notification::NotificationManager, price_alert_monitor::PriceAlertMonitorHandle,
    },
};

/// Full CSRF guide shown in Swagger / ReDoc / Scalar.
///
/// This is intentionally kept in the OpenAPI docs (not the README) so every
/// generated API reference includes the cookie/header contract and a working
/// frontend example.
pub const CSRF_DOCS: &str = r##"# CSRF protection

This API uses a double-submit CSRF token. It protects unsafe requests made with
a browser session cookie.

## Rules

- Unsafe methods: `POST`, `PUT`, `PATCH`, `DELETE`.
- The server reads the `csrf_token` cookie and compares it to the
  `X-CSRF-Token` request header.
- The two values must match exactly. A missing or mismatched value returns
  `403` with `{"message":"Invalid or missing CSRF token"}`.
- `GET`, `HEAD`, and `OPTIONS` requests do not require CSRF.
- Public auth endpoints are exempt: `signup`, `login`, `confirm-otp`,
  `resend-otp`, `forgot-password`, `reset-password`, and `google`.
- Every other protected unsafe endpoint requires CSRF. This includes
  `refresh`, `logout`, admin, support, trading journal, risk management,
  price alerts, and notification mutations.
- `GET /api/v1/auth/csrf/` issues (or refreshes) the `csrf_token` cookie.
  Login, signup, refresh, and Google sign-in also set it automatically.

## Frontend implementation

Read the cookie and send it as a header on every unsafe request. Use a single
`fetch` wrapper so no mutation accidentally omits it.

```ts
function readCookie(name: string): string | null {
  const prefix = `${name}=`;
  const part = document.cookie.split('; ').find((c) => c.startsWith(prefix));
  return part ? decodeURIComponent(part.slice(prefix.length)) : null;
}

async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? 'GET').toUpperCase();
  const headers = new Headers(init.headers);

  if (init.body && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  if (['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) {
    const csrf = readCookie('csrf_token');
    if (csrf) headers.set('X-CSRF-Token', csrf);
  }

  const res = await fetch(path, {
    ...init,
    headers,
    credentials: 'include', // send and receive cookies
  });

  if (!res.ok) {
    const data = await res.json().catch(() => null);
    throw new Error(data?.message ?? 'Request failed');
  }

  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}
```

Example protected calls:

```ts
// GET needs no CSRF header
await api('/api/v1/analysis/price-alert/');

// POST / PATCH / DELETE automatically get X-CSRF-Token
await api('/api/v1/analysis/price-alert/', {
  method: 'POST',
  body: JSON.stringify({
    instrument: 'AAPL',
    target_price: 250.5,
    condition: 'price-rises-above',
    enable: true,
  }),
});

await api(`/api/v1/analysis/price-alert/${id}/`, {
  method: 'PATCH',
  body: JSON.stringify({ enable: true }),
});

await api(`/api/v1/analysis/price-alert/${id}/`, {
  method: 'DELETE',
});
```

If the app supports session restore or direct navigation, call
`GET /api/v1/auth/csrf/` once on startup to guarantee the cookie exists:

```ts
await api('/api/v1/auth/csrf/');
```

## Cross-origin frontends

If the frontend and backend are on different origins:

- Set backend `ALLOWED_ORIGINS` to include the frontend origin.
- Use `COOKIE_SAMESITE=None` and `COOKIE_SECURE=true`.
- Always use `credentials: 'include'` in `fetch`.

## CSRF token vs access token

The CSRF token is **not** the access token. The access token is an HttpOnly JWT
cookie used for authentication. The CSRF token is a separate random value in a
JavaScript-readable `csrf_token` cookie, copied into the `X-CSRF-Token` header
to prove the request came from your frontend.
"##;

#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: Arc<Config>,
    pub email_service: EmailService,
    pub notification_manager: NotificationManager,
    pub economic_calendar_service: EconomicCalendarService,
    pub price_alert_monitor: PriceAlertMonitorHandle,
}

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        crate::routes::v1::auth::signup,
        crate::routes::v1::auth::confirm_otp,
        crate::routes::v1::auth::resend_otp,
        crate::routes::v1::auth::login,
        crate::routes::v1::auth::admin_login,
        crate::routes::v1::auth::admin_confirm_otp,
        crate::routes::v1::auth::admin_resend_otp,
        crate::routes::v1::auth::refresh,
        crate::routes::v1::auth::logout,
        crate::routes::v1::auth::forgot_password,
        crate::routes::v1::auth::reset_password,
        crate::routes::v1::auth::google_auth,
        crate::routes::v1::auth::me,
        crate::routes::v1::auth::csrf_token,
        crate::routes::v1::admin::list_users,
        crate::routes::v1::admin::get_user,
        crate::routes::v1::admin::update_user,
        crate::routes::v1::notifications::list_notifications,
        crate::routes::v1::notifications::mark_read,
        crate::routes::v1::notifications::mark_all_read,
        crate::routes::v1::notifications::ws_notifications,
        crate::routes::v1::support::create_ticket,
        crate::routes::v1::support::list_tickets,
        crate::routes::v1::support::get_ticket,
        crate::routes::v1::support::reply,
        crate::routes::v1::admin::support::list_tickets,
        crate::routes::v1::admin::support::get_ticket,
        crate::routes::v1::admin::support::update_status,
        crate::routes::v1::admin::support::admin_reply,
        crate::routes::v1::admin::broadcasts::queue,
        crate::routes::v1::admin::broadcasts::list,
        crate::routes::v1::admin::broadcasts::get_broadcast,
        crate::routes::v1::admin::broadcasts::list_deliveries,
        crate::routes::v1::admin::records::dashboard,
        crate::routes::v1::admin::records::system_health,
        crate::routes::v1::admin::records::get_settings,
        crate::routes::v1::admin::records::update_settings,
        crate::routes::v1::admin::records::report,
        crate::routes::v1::admin::records::signals::list,
        crate::routes::v1::admin::records::signals::create,
        crate::routes::v1::admin::records::signals::get_one,
        crate::routes::v1::admin::records::signals::update,
        crate::routes::v1::admin::records::signals::delete,
        crate::routes::v1::admin::records::signals::publish,
        crate::routes::v1::admin::records::strategies::list,
        crate::routes::v1::admin::records::strategies::create,
        crate::routes::v1::admin::records::strategies::get_one,
        crate::routes::v1::admin::records::strategies::update,
        crate::routes::v1::admin::records::strategies::delete,
        crate::routes::v1::admin::records::markets::list,
        crate::routes::v1::admin::records::markets::create,
        crate::routes::v1::admin::records::markets::get_one,
        crate::routes::v1::admin::records::markets::update,
        crate::routes::v1::admin::records::markets::delete,
        crate::routes::v1::admin::records::risk_controls::list,
        crate::routes::v1::admin::records::risk_controls::create,
        crate::routes::v1::admin::records::risk_controls::get_one,
        crate::routes::v1::admin::records::risk_controls::update,
        crate::routes::v1::admin::records::risk_controls::delete,
        crate::routes::v1::admin::records::subscriptions::list,
        crate::routes::v1::admin::records::subscriptions::create,
        crate::routes::v1::admin::records::subscriptions::get_one,
        crate::routes::v1::admin::records::subscriptions::update,
        crate::routes::v1::admin::records::subscriptions::delete,
        crate::routes::v1::admin::records::payments::list,
        crate::routes::v1::admin::records::payments::create,
        crate::routes::v1::admin::records::payments::get_one,
        crate::routes::v1::admin::records::payments::update,
        crate::routes::v1::admin::records::payments::delete,
        crate::routes::v1::admin::records::referrals::list,
        crate::routes::v1::admin::records::referrals::create,
        crate::routes::v1::admin::records::referrals::get_one,
        crate::routes::v1::admin::records::referrals::update,
        crate::routes::v1::admin::records::referrals::delete,
        crate::routes::v1::admin::records::compliance::list,
        crate::routes::v1::admin::records::compliance::create,
        crate::routes::v1::admin::records::compliance::get_one,
        crate::routes::v1::admin::records::compliance::update,
        crate::routes::v1::admin::records::compliance::delete,
        crate::routes::v1::admin::records::audit::list,
        crate::routes::v1::admin::records::audit::create,
        crate::routes::v1::admin::records::audit::get_one,
        crate::routes::v1::admin::records::audit::update,
        crate::routes::v1::admin::records::audit::delete,
        crate::routes::v1::admin::records::roles::list,
        crate::routes::v1::admin::records::roles::create,
        crate::routes::v1::admin::records::roles::get_one,
        crate::routes::v1::admin::records::roles::update,
        crate::routes::v1::admin::records::roles::delete,
        crate::routes::v1::admin::records::permissions::list,
        crate::routes::v1::admin::records::permissions::create,
        crate::routes::v1::admin::records::permissions::get_one,
        crate::routes::v1::admin::records::permissions::update,
        crate::routes::v1::admin::records::permissions::delete,
        crate::routes::v1::admin::records::admins::list,
        crate::routes::v1::admin::records::admins::create,
        crate::routes::v1::admin::records::admins::get_one,
        crate::routes::v1::admin::records::admins::update,
        crate::routes::v1::admin::records::admins::delete,
        crate::routes::v1::admin::records::ai_usage::list,
        crate::routes::v1::admin::records::ai_usage::create,
        crate::routes::v1::admin::records::ai_usage::get_one,
        crate::routes::v1::admin::records::ai_usage::update,
        crate::routes::v1::admin::records::ai_usage::delete,
        crate::routes::v1::admin::records::ai_config::list,
        crate::routes::v1::admin::records::ai_config::create,
        crate::routes::v1::admin::records::ai_config::get_one,
        crate::routes::v1::admin::records::ai_config::update,
        crate::routes::v1::admin::records::ai_config::delete,
        crate::routes::v1::trading_journal::create,
        crate::routes::v1::trading_journal::list,
        crate::routes::v1::trading_journal::detail,
        crate::routes::v1::trading_journal::delete,
        crate::routes::v1::economic_calendar::get_economic_calendar,
        crate::routes::v1::risk_management::get_settings,
        crate::routes::v1::risk_management::create_settings,
        crate::routes::v1::risk_management::update_settings,
        crate::routes::v1::risk_management::delete_settings,
        crate::routes::v1::price_alert::list,
        crate::routes::v1::price_alert::create,
        crate::routes::v1::price_alert::update_enable,
        crate::routes::v1::price_alert::delete,
        crate::routes::v1::workspace::overview,
        crate::routes::v1::workspace::list_signals,
        crate::routes::v1::workspace::get_signal,
        crate::routes::v1::workspace::create_signal,
        crate::routes::v1::workspace::update_signal_status,
        crate::routes::v1::workspace::delete_signal,
        crate::routes::v1::workspace::list_strategies,
        crate::routes::v1::workspace::update_strategy,
        crate::routes::v1::workspace::get_automation,
        crate::routes::v1::workspace::update_automation,
        crate::routes::v1::workspace::list_watchlist,
        crate::routes::v1::workspace::add_watchlist,
        crate::routes::v1::workspace::remove_watchlist,
        crate::routes::v1::workspace::market_quotes,
        crate::routes::v1::workspace::market_candles,
    ),
    components(schemas(
        ErrorResponse,
        HealthResponse,
        crate::routes::v1::admin::records::DashboardResponse,
        crate::routes::v1::admin::records::SystemHealthResponse,
        crate::serializer::auth::SignupRequest,
        crate::serializer::auth::LoginRequest,
        crate::serializer::auth::ConfirmOtpRequest,
        crate::serializer::auth::ResendOtpRequest,
        crate::serializer::auth::ForgotPasswordRequest,
        crate::serializer::auth::ResetPasswordRequest,
        crate::serializer::auth::GoogleAuthRequest,
        crate::serializer::auth::MessageResponse,
        crate::serializer::auth::AuthUserResponse,
        crate::serializer::auth::AuthResponse,
        crate::serializer::auth::AdminLoginResponse,
        crate::serializer::admin::AdminUserResponse,
        crate::serializer::admin::AdminUsersListResponse,
        crate::serializer::admin::UpdateUserRoleRequest,
        crate::serializer::notification::NotificationResponse,
        crate::serializer::notification::NotificationListResponse,
        crate::serializer::notification::NotificationQuery,
        crate::serializer::notification::MarkReadRequest,
        crate::serializer::support::CreateSupportTicketRequest,
        crate::serializer::support::SupportReplyRequest,
        crate::serializer::support::UpdateTicketStatusRequest,
        crate::serializer::support::SupportTicketQuery,
        crate::serializer::support::SupportMessageResponse,
        crate::serializer::support::SupportTicketResponse,
        crate::serializer::support::SupportTicketListResponse,
        crate::serializer::broadcast::BroadcastChannels,
        crate::serializer::broadcast::CreateBroadcastRequest,
        crate::serializer::broadcast::BroadcastQuery,
        crate::serializer::broadcast::BroadcastResponse,
        crate::serializer::broadcast::BroadcastListResponse,
        crate::serializer::broadcast::BroadcastDeliveryResponse,
        crate::serializer::broadcast::BroadcastDeliveryListResponse,
        crate::serializer::broadcast::BroadcastAcceptedResponse,
        crate::serializer::trading_journal::CreateTradingJournalEntryRequest,
        crate::serializer::trading_journal::TradingJournalQuery,
        crate::serializer::trading_journal::TradingJournalEntryResponse,
        crate::serializer::trading_journal::TradingJournalListResponse,
        crate::serializer::economic_calendar::EconomicCalendarEvent,
        crate::serializer::economic_calendar::CountryMetadata,
        crate::serializer::economic_calendar::EconomicCalendarResponse,
        crate::serializer::risk_management::CreateRiskManagementRequest,
        crate::serializer::risk_management::UpdateRiskManagementRequest,
        crate::serializer::risk_management::RiskManagementResponse,
        crate::serializer::price_alert::PriceAlertCondition,
        crate::serializer::price_alert::CreatePriceAlertRequest,
        crate::serializer::price_alert::UpdatePriceAlertRequest,
        crate::serializer::price_alert::PriceAlertResponse,
        crate::serializer::price_alert::PriceAlertListResponse,
        crate::serializer::workspace::CreateSignalRequest,
        crate::serializer::workspace::SignalResponse,
        crate::serializer::workspace::UpdateSignalStatusRequest,
        crate::serializer::workspace::StrategyResponse,
        crate::serializer::workspace::UpdateStrategyRequest,
        crate::serializer::workspace::AutomationSettingsResponse,
        crate::serializer::workspace::WatchlistItemResponse,
        crate::serializer::workspace::AddWatchlistRequest,
        crate::serializer::workspace::MarketQuoteResponse,
        crate::serializer::workspace::CandlePointResponse,
        crate::serializer::workspace::OverviewResponse,
    )),
    tags(
        (name = "Health", description = "Health check endpoints"),
        (name = "Auth", description = "Authentication endpoints"),
        (name = "Admin Auth", description = "Admin dashboard login with per-login email OTP. Admin accounts receive a 15-minute OTP; confirming it issues a 60-minute session with no refresh token."),
        (name = "Admin", description = "Admin endpoints including support tickets and broadcasts"),
        (name = "Support", description = "Support ticket endpoints for authenticated users"),
        (name = "Trading Journal", description = "Create, list, view, and delete personal trading journal entries"),
        (name = "Economic Calendar", description = "Authenticated economic calendar proxy backed by Finnhub. The frontend must call this backend endpoint (not Finnhub directly) because the Finnhub API key is server-side only. Supports `from`/`to` (YYYY-MM-DD), defaults to request UTC date minus 1 calendar month through plus 1 calendar month when omitted, and optional local filters: `country` (alpha-2), `event` (case-insensitive contains), `impact` (exact). When `country` is supplied, response includes `country_metadata` for the selected country."),
        (name = "Risk Management", description = "Per-user risk management settings (singleton). Percentages are stored as PostgreSQL NUMERIC and represented as decimal numbers where 1.5 means 1.5%. Supports create, read, partial update, and delete."),
        (name = "Workspace", description = "User workspace services: signals, strategies, automation, watchlist, market snapshots and overview."),
        (name = "Price Alert", description = "Per-user price alerts backed by Finnhub real-time WebSocket prices. Conditions: `price-rises-above` (triggers when price >= target) and `price-falls-below` (triggers when price <= target). Alerts are one-shot: on trigger the alert is disabled (`enable=false`) and `triggered_at` is set; PATCH `enable=true` re-arms it. Notifications are delivered as in-app + WebSocket notifications and email."),
        (name = "CSRF", description = CSRF_DOCS),
        (name = "Notifications", description = "In-app notifications and WebSocket stream. Connect to /api/v1/notifications/ws/ with an authenticated browser/session cookie; the server pushes JSON notification objects as text frames.")
    )
)]
pub struct ApiDoc;

#[derive(Serialize, utoipa::ToSchema)]
pub struct HealthResponse {
    pub status: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/health/",
    tag = "Health",
    responses(
        (status = 200, description = "Service is healthy", body = HealthResponse)
    )
)]
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
    })
}

pub async fn redoc() -> axum::response::Html<&'static str> {
    axum::response::Html(
        r#"<!DOCTYPE html>
<html>
  <head>
    <title>Aurexai API Docs</title>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <style>body { margin: 0; padding: 0; }</style>
  </head>
  <body>
    <redoc spec-url="/api-docs/openapi.json"></redoc>
    <script src="https://cdn.jsdelivr.net/npm/redoc@2.4.0/bundles/redoc.standalone.js"></script>
  </body>
</html>"#,
    )
}

pub async fn scalar() -> axum::response::Html<&'static str> {
    axum::response::Html(
        r#"<!doctype html>
<html>
  <head>
    <title>Aurexai API Reference</title>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
  </head>
  <body>
    <script
      id="api-reference"
      data-url="/api-docs/openapi.json"></script>
    <script src="https://cdn.jsdelivr.net/npm/@scalar/api-reference"></script>
  </body>
</html>"#,
    )
}

pub fn create_router(state: AppState) -> Router {
    let allowed_origins: Vec<HeaderValue> = state
        .config
        .allowed_origins
        .iter()
        .filter_map(|o| o.parse::<HeaderValue>().ok())
        .collect();

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::ACCEPT,
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ORIGIN,
            axum::http::HeaderName::from_static("x-csrf-token"),
        ])
        .allow_credentials(true);

    let api_v1 = Router::new()
        .route("/health/", get(health))
        .merge(routes::v1::router())
        .layer(axum::middleware::from_fn(
            crate::middleware::csrf::require_csrf,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::rate_limit::limit_sensitive_auth,
        ));

    let docs = Router::new()
        .merge(SwaggerUi::new("/docs").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .route("/redoc", get(redoc))
        .route("/redoc/", get(redoc))
        .route("/scalar", get(scalar))
        .route("/scalar/", get(scalar))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::admin_docs::require_admin_docs,
        ));

    let mut router = Router::new().merge(docs).nest("/api/v1", api_v1);

    let admin_dist = std::path::Path::new("admin/dist");
    if admin_dist.exists() {
        let index = admin_dist.join("index.html");
        let serve_admin = ServeDir::new(admin_dist).not_found_service(ServeFile::new(index));
        router = router.nest_service("/admin", serve_admin);
    }

    router
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            crate::middleware::allowed_hosts::enforce_allowed_hosts,
        ))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use utoipa::OpenApi;

    #[test]
    fn openapi_includes_csrf_documentation() {
        let value = serde_json::to_value(ApiDoc::openapi()).expect("valid OpenAPI JSON");

        let tags = value["tags"].as_array().expect("tags array");
        let csrf_tag = tags
            .iter()
            .find(|tag| tag["name"] == "CSRF")
            .expect("CSRF tag");
        let tag_description = csrf_tag["description"].as_str().expect("tag description");
        assert!(tag_description.contains("X-CSRF-Token"));
        assert!(tag_description.contains("Frontend implementation"));

        let operation_description = value["paths"]["/api/v1/auth/csrf/"]["get"]["description"]
            .as_str()
            .expect("operation description");
        assert!(operation_description.contains("X-CSRF-Token"));
        assert!(operation_description.contains("credentials: 'include'"));
    }
}
