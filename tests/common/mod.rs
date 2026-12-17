#![allow(dead_code)]

use std::sync::Arc;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use http_body_util::BodyExt;
use migration::MigratorTrait;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, Set};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use aurexai_backend::{
    app::{AppState, create_router},
    config::Config,
    db,
    models::{otp, user},
    services::{economic_calendar::EconomicCalendarService, email::EmailService},
    utils::hash::hmac_sha256_hex,
};

pub fn test_config(database_url: String) -> Config {
    Config {
        app_env: "test".to_string(),
        app_host: "127.0.0.1".to_string(),
        app_port: 0,
        database_url,
        frontend_origin: "http://localhost:3000".to_string(),
        frontend_reset_password_url: "http://localhost:3000/reset-password".to_string(),
        allowed_origins: vec!["http://localhost:3000".to_string()],
        // In-process oneshot requests have no Host header; allow empty so
        // allowed-host middleware does not mask the behavior under test.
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
        finnhub_api_key: None,
        finnhub_api_base_url: "https://finnhub.io/api/v1".to_string(),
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

pub async fn setup() -> Option<(axum::Router, sea_orm::DatabaseConnection)> {
    let Ok(database_url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("skipping integration test: TEST_DATABASE_URL not set");
        return None;
    };

    let config = test_config(database_url);
    let db = db::connect(&config.database_url).await.expect("db connect");
    migration::Migrator::up(&db, None)
        .await
        .expect("migrations");

    // Clean tables for deterministic runs
    let _ = password_reset_tokens_cleanup(&db).await;
    let _ = refresh_tokens_cleanup(&db).await;
    let _ = otps_cleanup(&db).await;
    let _ = users_cleanup(&db).await;

    let state = AppState {
        db: db.clone(),
        config: Arc::new(config.clone()),
        email_service: EmailService::new(&config),
        notification_manager: aurexai_backend::services::notification::NotificationManager::new(),
        economic_calendar_service: EconomicCalendarService::new(&config),
        price_alert_monitor:
            aurexai_backend::services::price_alert_monitor::PriceAlertMonitorHandle::noop(),
        market_stream: aurexai_backend::services::market_stream::MarketStream::new(),
    };

    Some((create_router(state), db))
}

pub async fn users_cleanup(db: &sea_orm::DatabaseConnection) {
    use aurexai_backend::models::user;
    let users = user::Entity::find().all(db).await.unwrap_or_default();
    for u in users {
        let _ = user::Entity::delete_by_id(u.id).exec(db).await;
    }
}
pub async fn otps_cleanup(db: &sea_orm::DatabaseConnection) {
    let rows = otp::Entity::find().all(db).await.unwrap_or_default();
    for r in rows {
        let _ = otp::Entity::delete_by_id(r.id).exec(db).await;
    }
}
pub async fn refresh_tokens_cleanup(db: &sea_orm::DatabaseConnection) {
    use aurexai_backend::models::refresh_token;
    let rows = refresh_token::Entity::find()
        .all(db)
        .await
        .unwrap_or_default();
    for r in rows {
        let _ = refresh_token::Entity::delete_by_id(r.id).exec(db).await;
    }
}
pub async fn password_reset_tokens_cleanup(db: &sea_orm::DatabaseConnection) {
    use aurexai_backend::models::password_reset_token;
    let rows = password_reset_token::Entity::find()
        .all(db)
        .await
        .unwrap_or_default();
    for r in rows {
        let _ = password_reset_token::Entity::delete_by_id(r.id)
            .exec(db)
            .await;
    }
}

pub async fn body_json(body: Body) -> Value {
    let bytes = body.collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).expect("json")
}

pub fn cookie_header(set_cookie_headers: &[String]) -> String {
    set_cookie_headers
        .iter()
        .filter_map(|v| v.split(';').next())
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn get_set_cookies(response: &axum::http::Response<Body>) -> Vec<String> {
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
        .collect()
}

pub fn get_csrf(set_cookies: &[String]) -> Option<String> {
    for c in set_cookies {
        if let Some(rest) = c.strip_prefix("csrf_token=") {
            return rest.split(';').next().map(|s| s.to_string());
        }
    }
    None
}

/// Sign up and verify a user, returning its cookies, CSRF token, and id.
pub async fn create_confirmed_user(
    app: &axum::Router,
    db: &sea_orm::DatabaseConnection,
    email: &str,
    make_admin: bool,
) -> (String, String, Uuid) {
    let signup_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/signup/")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "Test",
                "surname": "User",
                "email": email,
                "password": "password123",
                "confirm_password": "password123",
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(signup_req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);

    let user_model = user::Entity::find()
        .filter(user::Column::Email.eq(email))
        .one(db)
        .await
        .unwrap()
        .expect("user exists");
    let otp_model = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_model.id))
        .one(db)
        .await
        .unwrap()
        .expect("otp exists");
    let mut otp_active: otp::ActiveModel = otp_model.into();
    otp_active.code_hash = Set(hmac_sha256_hex("test-otp-secret", "123456"));
    otp::Entity::update(otp_active).exec(db).await.unwrap();

    let confirm_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/confirm-otp/")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"email": email, "code": "123456"}).to_string(),
        ))
        .unwrap();
    let confirm_res = app.clone().oneshot(confirm_req).await.unwrap();
    assert_eq!(confirm_res.status(), StatusCode::OK);

    let set_cookies = get_set_cookies(&confirm_res);
    let cookie = cookie_header(&set_cookies);
    let csrf = String::new();

    if make_admin {
        let mut active: user::ActiveModel = user_model.clone().into();
        active.is_admin = Set(true);
        user::Entity::update(active).exec(db).await.unwrap();
    }

    (cookie, csrf, user_model.id)
}
