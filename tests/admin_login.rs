mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use chrono::{Duration, Utc};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;

use aurexai_backend::{
    models::{otp, user},
    utils::{hash::hmac_sha256_hex, token::decode_access_token},
};
use common::{body_json, create_confirmed_user, get_set_cookies, setup};

fn cookie_value(set_cookies: &[String], name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    set_cookies.iter().find_map(|c| {
        c.strip_prefix(&prefix)
            .map(|rest| rest.split(';').next().unwrap_or("").to_string())
    })
}

async fn set_known_otp(db: &sea_orm::DatabaseConnection, user_id: uuid::Uuid, code: &str) {
    let row = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq("admin_login"))
        .filter(otp::Column::ConsumedAt.is_null())
        .one(db)
        .await
        .unwrap()
        .expect("active admin login OTP");
    let mut active: otp::ActiveModel = row.into();
    active.code_hash = Set(hmac_sha256_hex("test-otp-secret", code));
    otp::Entity::update(active).exec(db).await.unwrap();
}

async fn post_json(
    app: &axum::Router,
    uri: &str,
    body: serde_json::Value,
) -> axum::http::Response<Body> {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
#[serial]
async fn admin_login_requires_otp_and_issues_one_hour_session() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (_cookie, _csrf, user_id) =
        create_confirmed_user(&app, &db, "admin-otp@example.com", true).await;

    // Step 1: password login -> OTP required, no tokens.
    let res = post_json(
        &app,
        "/api/v1/auth/admin/login/",
        json!({ "email": "admin-otp@example.com", "password": "password123" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let cookies = get_set_cookies(&res);
    assert!(cookie_value(&cookies, "access_token").is_none());
    assert!(cookie_value(&cookies, "refresh_token").is_none());
    let body = body_json(res.into_body()).await;
    assert_eq!(body["otp_required"], true);
    assert!(body["user"].is_null());
    assert_eq!(body["email"], "admin-otp@example.com");

    // Replace the random OTP hash with a known code.
    set_known_otp(&db, user_id, "123456").await;

    // Step 2: confirm OTP -> tokens issued.
    let res = post_json(
        &app,
        "/api/v1/auth/admin/confirm-otp/",
        json!({ "email": "admin-otp@example.com", "code": "123456" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let cookies = get_set_cookies(&res);
    let access = cookie_value(&cookies, "access_token").expect("access cookie");
    assert!(cookie_value(&cookies, "csrf_token").is_some());
    // No usable refresh cookie is issued.
    assert!(
        cookie_value(&cookies, "refresh_token")
            .map(|v| v.is_empty())
            .unwrap_or(true)
    );

    let claims = decode_access_token(&access, "test-access-secret").expect("valid token");
    assert_eq!(claims.exp - claims.iat, 3600);

    // Session works for an authenticated request.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/auth/me/")
                .header(header::COOKIE, format!("access_token={access}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
#[serial]
async fn admin_login_rejects_non_admin() {
    let Some((app, db)) = setup().await else {
        return;
    };
    let _ = create_confirmed_user(&app, &db, "not-admin@example.com", false).await;

    let res = post_json(
        &app,
        "/api/v1/auth/admin/login/",
        json!({ "email": "not-admin@example.com", "password": "password123" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
#[serial]
async fn staff_only_account_logs_in_directly() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (_cookie, _csrf, user_id) =
        create_confirmed_user(&app, &db, "staff-login@example.com", false).await;
    let model = user::Entity::find_by_id(user_id)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    let mut active: user::ActiveModel = model.into();
    active.is_staff = Set(true);
    user::Entity::update(active).exec(&db).await.unwrap();

    let res = post_json(
        &app,
        "/api/v1/auth/admin/login/",
        json!({ "email": "staff-login@example.com", "password": "password123" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let cookies = get_set_cookies(&res);
    assert!(cookie_value(&cookies, "access_token").is_some());
    assert!(cookie_value(&cookies, "refresh_token").is_some());
    let body = body_json(res.into_body()).await;
    assert_eq!(body["otp_required"], false);
    assert!(body["user"].is_object());
}

#[tokio::test]
#[serial]
async fn resend_endpoints_do_not_reveal_account_existence() {
    let Some((app, _db)) = setup().await else {
        return;
    };

    let res = post_json(
        &app,
        "/api/v1/auth/resend-otp/",
        json!({ "email": "does-not-exist@example.com" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("If the account exists")
    );

    let res = post_json(
        &app,
        "/api/v1/auth/admin/resend-otp/",
        json!({ "email": "does-not-exist@example.com" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("If the admin account exists")
    );
}

#[tokio::test]
#[serial]
async fn admin_otp_expires_and_resend_reissues() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (_cookie, _csrf, user_id) =
        create_confirmed_user(&app, &db, "admin-expiry@example.com", true).await;

    let res = post_json(
        &app,
        "/api/v1/auth/admin/login/",
        json!({ "email": "admin-expiry@example.com", "password": "password123" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    set_known_otp(&db, user_id, "111111").await;

    // Force expiry.
    let row = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq("admin_login"))
        .filter(otp::Column::ConsumedAt.is_null())
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    let mut active: otp::ActiveModel = row.into();
    active.expires_at = Set(Utc::now() - Duration::minutes(1));
    otp::Entity::update(active).exec(&db).await.unwrap();

    let res = post_json(
        &app,
        "/api/v1/auth/admin/confirm-otp/",
        json!({ "email": "admin-expiry@example.com", "code": "111111" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Clear cooldown so resend is allowed, then resend.
    let row = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq("admin_login"))
        .order_by_desc(otp::Column::CreatedAt)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    let mut active: otp::ActiveModel = row.into();
    active.created_at = Set(Utc::now() - Duration::minutes(5));
    otp::Entity::update(active).exec(&db).await.unwrap();

    let res = post_json(
        &app,
        "/api/v1/auth/admin/resend-otp/",
        json!({ "email": "admin-expiry@example.com" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);

    set_known_otp(&db, user_id, "222222").await;
    let res = post_json(
        &app,
        "/api/v1/auth/admin/confirm-otp/",
        json!({ "email": "admin-expiry@example.com", "code": "222222" }),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
}
