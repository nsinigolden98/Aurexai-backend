mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use rust_decimal::Decimal;
use serde_json::json;
use serial_test::serial;
use std::str::FromStr;
use tower::ServiceExt;
use uuid::Uuid;

use common::{body_json, create_confirmed_user, setup};

async fn create_entry(
    app: &axum::Router,
    cookie: &str,
    csrf: &str,
    payload: serde_json::Value,
) -> axum::http::StatusCode {
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/trading-journal/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, cookie)
        .header("x-csrf-token", csrf)
        .body(Body::from(payload.to_string()))
        .unwrap();
    app.clone().oneshot(req).await.unwrap().status()
}

#[tokio::test]
#[serial]
async fn trading_journal_create_list_detail_delete() {
    let Some((app, _db)) = setup().await else {
        return;
    };

    let (user_cookie, user_csrf, _) =
        create_confirmed_user(&app, &_db, "journal-user@example.com", false).await;
    let (other_cookie, other_csrf, _) =
        create_confirmed_user(&app, &_db, "journal-other@example.com", false).await;

    // Create
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/trading-journal/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &user_cookie)
        .header("x-csrf-token", &user_csrf)
        .body(Body::from(
            json!({
                "instrument": "BTC/USD",
                "outcome": "win",
                "amount": "12.5000",
                "currency": "usd",
                "note": "  breakout  ",
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    let entry_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();
    assert_eq!(body["instrument"], "BTC/USD");
    assert_eq!(body["outcome"], "win");
    assert_eq!(body["currency"], "USD");
    assert_eq!(body["note"], "breakout");
    assert_eq!(
        Decimal::from_str(body["amount"].as_str().unwrap()).unwrap(),
        Decimal::from_str("12.5000").unwrap()
    );

    // Second entry with defaults
    assert_eq!(
        create_entry(
            &app,
            &user_cookie,
            &user_csrf,
            json!({
                "instrument": "AAPL",
                "outcome": "loss",
                "amount": "-4.2500",
                "currency": null,
                "note": null,
            }),
        )
        .await,
        StatusCode::CREATED
    );

    // List with pagination
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/trading-journal/?page=1&per_page=1")
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["total"], 2);
    assert_eq!(body["page"], 1);
    assert_eq!(body["per_page"], 1);
    assert_eq!(body["entries"].as_array().unwrap().len(), 1);

    // Detail
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/analysis/trading-journal/{entry_id}/"))
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // Other user cannot read or delete
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/analysis/trading-journal/{entry_id}/"))
        .header(header::COOKIE, &other_cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );

    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/v1/analysis/trading-journal/{entry_id}/"))
        .header(header::COOKIE, &other_cookie)
        .header("x-csrf-token", &other_csrf)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );

    // Invalid payloads
    assert_eq!(
        create_entry(
            &app,
            &user_cookie,
            &user_csrf,
            json!({
                "instrument": "EUR/USD",
                "outcome": "draw",
                "amount": "1.0000",
                "currency": null,
                "note": null,
            }),
        )
        .await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        create_entry(
            &app,
            &user_cookie,
            &user_csrf,
            json!({
                "instrument": "EUR/USD",
                "outcome": "win",
                "amount": "not-a-number",
                "currency": null,
                "note": null,
            }),
        )
        .await,
        StatusCode::BAD_REQUEST
    );

    // Delete
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/v1/analysis/trading-journal/{entry_id}/"))
        .header(header::COOKIE, &user_cookie)
        .header("x-csrf-token", &user_csrf)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/analysis/trading-journal/{entry_id}/"))
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(req).await.unwrap().status(),
        StatusCode::NOT_FOUND
    );
}
