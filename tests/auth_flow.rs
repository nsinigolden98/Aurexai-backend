mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;

use aurexai_backend::{
    models::{otp, user},
    utils::hash::hmac_sha256_hex,
};
use common::{body_json, cookie_header, get_csrf, get_set_cookies, setup};

#[tokio::test]
#[serial]
async fn auth_flow_signup_confirm_login_me_refresh_logout() {
    let Some((app, db)) = setup().await else {
        return;
    };

    // Signup
    let signup_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/signup/")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "name": "John",
                "surname": "Doe",
                "email": "john@example.com",
                "password": "password123",
                "confirm_password": "password123"
            })
            .to_string(),
        ))
        .unwrap();
    let signup_res = app.clone().oneshot(signup_req).await.unwrap();
    assert_eq!(signup_res.status(), StatusCode::CREATED);

    // Get user and set a known OTP hash for testing
    let user_model = user::Entity::find()
        .filter(user::Column::Email.eq("john@example.com"))
        .one(&db)
        .await
        .unwrap()
        .expect("user exists");

    let otp_model = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_model.id))
        .one(&db)
        .await
        .unwrap()
        .expect("otp exists");

    let mut otp_active: otp::ActiveModel = otp_model.into();
    otp_active.code_hash = sea_orm::Set(hmac_sha256_hex("test-otp-secret", "123456"));
    otp::Entity::update(otp_active).exec(&db).await.unwrap();

    // Confirm OTP
    let confirm_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/confirm-otp/")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({"email":"john@example.com","code":"123456"}).to_string(),
        ))
        .unwrap();
    let confirm_res = app.clone().oneshot(confirm_req).await.unwrap();
    assert_eq!(confirm_res.status(), StatusCode::OK);
    let cookies = get_set_cookies(&confirm_res);
    let cookie = cookie_header(&cookies);
    let csrf = get_csrf(&cookies).expect("csrf cookie");
    let body = body_json(confirm_res.into_body()).await;
    assert_eq!(body["user"]["email"], "john@example.com");
    assert!(body["user"]["referral_code"].as_str().is_some());

    // Me
    let me_req = Request::builder()
        .method("GET")
        .uri("/api/v1/auth/me/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let me_res = app.clone().oneshot(me_req).await.unwrap();
    assert_eq!(me_res.status(), StatusCode::OK);

    // Refresh (needs CSRF)
    let refresh_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/refresh/")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let refresh_res = app.clone().oneshot(refresh_req).await.unwrap();
    assert_eq!(refresh_res.status(), StatusCode::OK);
    let refresh_cookies = get_set_cookies(&refresh_res);
    let refresh_cookie = cookie_header(&refresh_cookies);
    let refresh_csrf = get_csrf(&refresh_cookies).unwrap_or(csrf);

    // Logout (needs CSRF)
    let logout_req = Request::builder()
        .method("POST")
        .uri("/api/v1/auth/logout/")
        .header(header::COOKIE, &refresh_cookie)
        .header("x-csrf-token", &refresh_csrf)
        .body(Body::empty())
        .unwrap();
    let logout_res = app.clone().oneshot(logout_req).await.unwrap();
    assert_eq!(logout_res.status(), StatusCode::OK);
}

fn cookie_value(set_cookies: &[String], name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    set_cookies.iter().find_map(|c| {
        c.strip_prefix(&prefix)
            .map(|rest| rest.split(';').next().unwrap_or("").to_string())
    })
}

#[tokio::test]
#[serial]
async fn bearer_and_refresh_header_fallback() {
    let Some((app, db)) = setup().await else {
        return;
    };
    let _ = common::create_confirmed_user(&app, &db, "header-auth@example.com", false).await;

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/login/")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"email":"header-auth@example.com","password":"password123"}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cookies = get_set_cookies(&res);
    let access = cookie_value(&cookies, "access_token").expect("access cookie");
    let refresh = cookie_value(&cookies, "refresh_token").expect("refresh cookie");
    let csrf = get_csrf(&cookies).expect("csrf cookie");

    // No Cookie header: authentication must use Authorization: Bearer.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/api/v1/auth/me/")
                .header(header::AUTHORIZATION, format!("Bearer {access}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    println!(
        "ME STATUS={status} BODY={}",
        String::from_utf8_lossy(&bytes)
    );
    assert_eq!(status, StatusCode::OK);

    // No refresh cookie: use x-refresh-token, with CSRF cookie/header.
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/refresh/")
                .header("x-refresh-token", &refresh)
                .header("x-csrf-token", &csrf)
                .header(header::COOKIE, format!("csrf_token={csrf}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}
