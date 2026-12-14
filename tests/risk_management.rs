mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;

use common::{body_json, create_confirmed_user, setup};

#[tokio::test]
#[serial]
async fn risk_management_crud_and_validation() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (cookie, csrf, _user) =
        create_confirmed_user(&app, &db, "risk-user@example.com", false).await;
    let (other_cookie, _other_csrf, _other) =
        create_confirmed_user(&app, &db, "risk-other@example.com", false).await;

    // GET missing -> 404
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // POST create
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(
            json!({
                "risk_per_trade": 1.5,
                "daily_loss_limit": 3.0,
                "max_drawdown": 10.0,
                "max_open_trade": 5
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["risk_per_trade"], 1.5);
    assert_eq!(body["daily_loss_limit"], 3.0);
    assert_eq!(body["max_drawdown"], 10.0);
    assert_eq!(body["max_open_trade"], 5);

    // POST duplicate -> 409
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(
            json!({
                "risk_per_trade": 1.0,
                "daily_loss_limit": 2.0,
                "max_drawdown": 9.0,
                "max_open_trade": 2
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CONFLICT);

    // GET existing
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["max_open_trade"], 5);

    // PATCH partial update
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "max_open_trade": 7 }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["risk_per_trade"], 1.5);
    assert_eq!(body["daily_loss_limit"], 3.0);
    assert_eq!(body["max_drawdown"], 10.0);
    assert_eq!(body["max_open_trade"], 7);

    // PATCH invalid
    let req = Request::builder()
        .method("PATCH")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "risk_per_trade": 0 }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // other user cannot see/delete
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::COOKIE, &other_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // DELETE
    let req = Request::builder()
        .method("DELETE")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // GET after delete -> 404
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/risk-management/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
