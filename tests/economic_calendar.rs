use std::sync::Arc;

use axum::{
    Json, Router,
    body::Body,
    http::{Request, StatusCode, header},
    routing::get,
};
use migration::MigratorTrait;
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;

use aurexai_backend::{
    app::{AppState, create_router},
    config::Config,
    db,
    services::{
        economic_calendar::EconomicCalendarService, email::EmailService,
        notification::NotificationManager,
    },
};

mod common;
use common::{body_json, create_confirmed_user};

async fn mock_finnhub() -> String {
    let app = Router::new()
        .route(
            "/calendar/economic",
            get(|| async {
                Json(json!({
                    "economicCalendar": [
                        {
                            "actual": 0.2,
                            "country": "US",
                            "estimate": 0.3,
                            "event": "Consumer Price Index",
                            "impact": "high",
                            "prev": 0.4,
                            "time": "2026-12-10 13:30:00",
                            "unit": "%"
                        },
                        {
                            "actual": null,
                            "country": "GB",
                            "estimate": 1.1,
                            "event": "GDP Growth Rate",
                            "impact": "medium",
                            "prev": 1.0,
                            "time": "2026-12-11 09:00:00",
                            "unit": "%"
                        }
                    ]
                }))
            }),
        )
        .route(
            "/country",
            get(|| async {
                Json(json!([
                    {
                        "code2": "US",
                        "code3": "USA",
                        "codeNo": "840",
                        "country": "United States",
                        "countryRiskPremium": 0.0,
                        "currency": "US Dollar",
                        "currencyCode": "USD",
                        "defaultSpread": 0.0,
                        "equityRiskPremium": 5.0,
                        "rating": "AA+",
                        "region": "Americas",
                        "subRegion": "Northern America",
                        "logo": "https://static2.finnhub.io/file/publicdatany/finnhubimage/country_logo/us.svg"
                    },
                    {
                        "code2": "GB",
                        "code3": "GBR",
                        "codeNo": "826",
                        "country": "United Kingdom of Great Britain and Northern Ireland",
                        "countryRiskPremium": 0.91,
                        "currency": "Sterling",
                        "currencyCode": "GBP",
                        "defaultSpread": 0.64,
                        "equityRiskPremium": 5.91,
                        "rating": "Aa3",
                        "region": "Europe",
                        "subRegion": "Northern Europe",
                        "logo": "https://static2.finnhub.io/file/publicdatany/finnhubimage/country_logo/gb.svg"
                    }
                ]))
            }),
        );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{}", addr)
}

fn test_config(database_url: String, finnhub_base_url: String) -> Config {
    Config {
        app_env: "test".to_string(),
        app_host: "127.0.0.1".to_string(),
        app_port: 0,
        database_url,
        frontend_origin: "http://localhost:3000".to_string(),
        frontend_reset_password_url: "http://localhost:3000/reset-password".to_string(),
        allowed_origins: vec!["http://localhost:3000".to_string()],
        allowed_hosts: vec![
            String::new(),
            "localhost:8080".to_string(),
            "127.0.0.1:8080".to_string(),
        ],
        trusted_proxies: Vec::new(),
        access_token_secret: "test-access-secret".to_string(),
        refresh_token_secret: "test-refresh-secret".to_string(),
        access_token_ttl_minutes: 15,
        refresh_token_ttl_days: 7,
        cookie_secure: false,
        cookie_samesite: "Lax".to_string(),
        cookie_domain: None,
        brevo_api_key: "".to_string(),
        brevo_sender_email: "test@example.com".to_string(),
        brevo_sender_name: "Test".to_string(),
        support_email: None,
        google_client_id: "".to_string(),
        finnhub_api_key: Some("test-key".to_string()),
        finnhub_api_base_url: finnhub_base_url,
        finnhub_websocket_url: "wss://ws.finnhub.io".to_string(),
        economic_calendar_cache_ttl_seconds: 60,
        economic_calendar_max_stale_seconds: 300,
        reset_token_ttl_minutes: 30,
        otp_ttl_minutes: 10,
        otp_resend_cooldown_seconds: 60,
        otp_max_attempts: 5,
        otp_hash_secret: "test-otp-secret".to_string(),
        admin_session_ttl_minutes: 60,
        admin_login_otp_ttl_minutes: 15,
    }
}

async fn setup() -> Option<(axum::Router, sea_orm::DatabaseConnection)> {
    let Ok(database_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipping integration test: TEST_DATABASE_URL not set");
        return None;
    };

    let finnhub_base_url = mock_finnhub().await;
    let config = test_config(database_url, finnhub_base_url);
    let db = db::connect(&config.database_url).await.expect("db connect");
    migration::Migrator::up(&db, None)
        .await
        .expect("migrations");

    // Clean tables for deterministic runs.
    {
        use sea_orm::{ConnectionTrait, Statement};
        let _ = db
            .execute(Statement::from_string(
                db.get_database_backend(),
                "TRUNCATE TABLE broadcast_deliveries, broadcasts, support_messages, support_tickets, trading_journal_entries, notifications, refresh_tokens, password_reset_tokens, otps, users CASCADE".to_string(),
            ))
            .await;
    }

    let state = AppState {
        db: db.clone(),
        config: Arc::new(config.clone()),
        email_service: EmailService::new(&config),
        notification_manager: NotificationManager::new(),
        economic_calendar_service: EconomicCalendarService::new(&config),
        price_alert_monitor:
            aurexai_backend::services::price_alert_monitor::PriceAlertMonitorHandle::noop(),
        market_stream: aurexai_backend::services::market_stream::MarketStream::new(),
    };

    Some((create_router(state), db))
}

#[tokio::test]
#[serial]
async fn economic_calendar_requires_auth() {
    let Some((app, _db)) = setup().await else {
        return;
    };

    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/economic-calendar/?from=2026-12-01&to=2026-12-31")
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
#[serial]
async fn economic_calendar_returns_events_and_filters_by_country() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (cookie, _csrf, _user) =
        create_confirmed_user(&app, &db, "calendar-user@example.com", false).await;

    // explicit range
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/economic-calendar/?from=2026-12-01&to=2026-12-31")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["from"], "2026-12-01");
    assert_eq!(body["to"], "2026-12-31");
    assert_eq!(body["events"].as_array().unwrap().len(), 2);
    assert!(body.get("country_metadata").is_none());

    // country filter + metadata
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/economic-calendar/?from=2026-12-01&to=2026-12-31&country=us&impact=high&event=consumer")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    let events = body["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["country"], "US");
    assert_eq!(events[0]["event"], "Consumer Price Index");
    assert_eq!(body["country_metadata"]["code2"], "US");
    assert_eq!(body["country_metadata"]["country"], "United States");

    // invalid date
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/economic-calendar/?from=bad-date&to=2026-12-31")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
