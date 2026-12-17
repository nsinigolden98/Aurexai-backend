mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use serial_test::serial;
use tower::ServiceExt;

use common::{body_json, create_confirmed_user, setup};

async fn req(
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
async fn workspace_services_work() {
    let Some((app, db)) = setup().await else {
        return;
    };
    let (cookie, csrf, _) = create_confirmed_user(&app, &db, "workspace@example.com", false).await;

    // Strategies are seeded and can be toggled.
    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/strategies/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body.as_array().unwrap().len(), 5);
    let strategy_id = body[0]["id"].as_str().unwrap().to_string();

    let res = req(
        &app,
        "PATCH",
        &format!("/api/v1/workspace/strategies/{strategy_id}/"),
        &cookie,
        Some(&csrf),
        Some(json!({ "enabled": false })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["enabled"], false);

    // Automation defaults and update.
    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/automation/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["run_time"], "08:00");

    let res = req(
        &app,
        "PATCH",
        "/api/v1/workspace/automation/",
        &cookie,
        Some(&csrf),
        Some(json!({
            "enabled": true,
            "run_time": "09:30",
            "timezone": "Africa/Lagos",
            "frequency": "Weekdays",
            "mode": "Generate signals only"
        })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["run_time"], "09:30");

    // Watchlist add/list/remove.
    let res = req(
        &app,
        "POST",
        "/api/v1/workspace/watchlist/",
        &cookie,
        Some(&csrf),
        Some(json!({ "symbol": "eur/usd" })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["symbol"], "EUR/USD");

    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/watchlist/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body.as_array().unwrap().len(), 1);

    let res = req(
        &app,
        "DELETE",
        "/api/v1/workspace/watchlist/EUR%2FUSD/",
        &cookie,
        Some(&csrf),
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // Signal CRUD.
    let res = req(
        &app,
        "POST",
        "/api/v1/workspace/signals/",
        &cookie,
        Some(&csrf),
        Some(json!({
            "pair": "EUR/USD",
            "direction": "BUY",
            "timeframe": "1H",
            "entry": 1.0832,
            "stop_loss": 1.0798,
            "take_profits": [1.087, 1.091],
            "confidence": 82,
            "strategy": "Trend following",
            "rationale": "Retest of structure",
            "status": "ACTIVE",
            "risk_reward": "1:2.3"
        })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    let signal_id = body["id"].as_str().unwrap().to_string();
    assert_eq!(body["take_profits"].as_array().unwrap().len(), 2);

    let res = req(
        &app,
        "PATCH",
        &format!("/api/v1/workspace/signals/{signal_id}/"),
        &cookie,
        Some(&csrf),
        Some(json!({ "status": "HIT TP" })),
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["status"], "HIT TP");

    // Market snapshot and overview.
    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/markets/quotes/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body.as_array().unwrap().len(), 10);

    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/markets/candles/?symbol=EUR%2FUSD",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body.as_array().unwrap().len(), 28);

    let res = req(
        &app,
        "GET",
        "/api/v1/workspace/overview/",
        &cookie,
        None,
        None,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["total_signals"], 1);
}
