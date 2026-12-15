mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use serial_test::serial;
use tower::ServiceExt;

use common::{body_json, create_confirmed_user, setup};

async fn request(
    app: &axum::Router,
    method: &str,
    uri: &str,
    cookie: &str,
    csrf: Option<&str>,
    body: Option<Value>,
) -> axum::http::Response<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookie);
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some(csrf) = csrf {
        builder = builder.header("x-csrf-token", csrf);
    }
    let body = body
        .map(|v| Body::from(v.to_string()))
        .unwrap_or(Body::empty());
    app.clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
#[serial]
async fn admin_records_crud_and_dashboard() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (cookie, csrf, _user) =
        create_confirmed_user(&app, &db, "records-admin@example.com", true).await;
    let (other_cookie, _other_csrf, _other) =
        create_confirmed_user(&app, &db, "records-user@example.com", false).await;

    // Dashboard and health
    let res = request(&app, "GET", "/api/v1/admin/dashboard/", &cookie, None, None).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert!(body["total_users"].as_u64().unwrap() >= 2);

    let res = request(
        &app,
        "GET",
        "/api/v1/admin/system/health/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);

    // Non-admin is forbidden
    let res = request(
        &app,
        "GET",
        "/api/v1/admin/signals/",
        &other_cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Create signal
    let res = request(
        &app,
        "POST",
        "/api/v1/admin/signals/",
        &cookie,
        Some(&csrf),
        Some(json!({ "instrument": "EUR/USD", "status": "Draft" })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    let id = body["id"].as_str().unwrap().to_string();
    assert_eq!(body["instrument"], "EUR/USD");

    // List
    let res = request(&app, "GET", "/api/v1/admin/signals/", &cookie, None, None).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert!(body.as_array().unwrap().iter().any(|v| v["id"] == id));

    // Publish
    let res = request(
        &app,
        "POST",
        &format!("/api/v1/admin/signals/{id}/publish/"),
        &cookie,
        Some(&csrf),
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["status"], "Published");

    // Patch
    let res = request(
        &app,
        "PATCH",
        &format!("/api/v1/admin/signals/{id}/"),
        &cookie,
        Some(&csrf),
        Some(json!({ "confidence": "90%" })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["confidence"], "90%");
    assert_eq!(body["status"], "Published");

    // Delete
    let res = request(
        &app,
        "DELETE",
        &format!("/api/v1/admin/signals/{id}/"),
        &cookie,
        Some(&csrf),
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let res = request(
        &app,
        "GET",
        &format!("/api/v1/admin/signals/{id}/"),
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // Settings singleton
    let res = request(
        &app,
        "PATCH",
        "/api/v1/admin/settings/",
        &cookie,
        Some(&csrf),
        Some(json!({ "maintenance_mode": false, "site_name": "Aurex" })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let res = request(&app, "GET", "/api/v1/admin/settings/", &cookie, None, None).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["site_name"], "Aurex");

    // Report
    let res = request(
        &app,
        "GET",
        "/api/v1/admin/reports/users/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["report"], "users");

    // Oversized payload is rejected
    let long_value = "x".repeat(1000);
    let res = request(
        &app,
        "POST",
        "/api/v1/admin/strategies/",
        &cookie,
        Some(&csrf),
        Some(json!({ "name": long_value })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);
}
