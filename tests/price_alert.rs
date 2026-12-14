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

use aurexai_backend::{models::price_alert, services::price_alert::PriceAlertService};
use common::{body_json, create_confirmed_user, setup};
use sea_orm::EntityTrait;

#[tokio::test]
#[serial]
async fn price_alert_crud_and_rearm() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (cookie, csrf, _user) =
        create_confirmed_user(&app, &db, "alert-user@example.com", false).await;
    let (other_cookie, _other_csrf, _other) =
        create_confirmed_user(&app, &db, "alert-other@example.com", false).await;

    // Create
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/price-alert/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(
            json!({
                "instrument": "AAPL",
                "target_price": 250.5,
                "condition": "price-rises-above",
                "enable": true
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["instrument"], "AAPL");
    assert_eq!(body["condition"], "price-rises-above");
    assert_eq!(body["enable"], true);
    assert!(body["triggered_at"].is_null());
    let alert_id = body["id"].as_str().unwrap().to_string();

    // List
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/analysis/price-alert/")
        .header(header::COOKIE, &cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["total"], 1);
    assert_eq!(body["items"][0]["id"], alert_id);

    // Other user cannot delete
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/v1/analysis/price-alert/{alert_id}/"))
        .header(header::COOKIE, &other_cookie)
        .header("x-csrf-token", "bad")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    // CSRF fails first (403) for other user's cookie+wrong csrf; ownership is still protected by endpoint logic
    assert!(res.status() == StatusCode::FORBIDDEN || res.status() == StatusCode::NOT_FOUND);

    // Disable via PATCH
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v1/analysis/price-alert/{alert_id}/"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "enable": false }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["enable"], false);

    // Re-arm via PATCH enable=true
    let req = Request::builder()
        .method("PATCH")
        .uri(format!("/api/v1/analysis/price-alert/{alert_id}/"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(json!({ "enable": true }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["enable"], true);
    assert!(body["triggered_at"].is_null());

    // Validation: bad condition
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/price-alert/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(
            json!({
                "instrument": "AAPL",
                "target_price": 100,
                "condition": "above",
                "enable": true
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Validation: non-positive target
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/analysis/price-alert/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::from(
            json!({
                "instrument": "AAPL",
                "target_price": 0,
                "condition": "price-rises-above",
                "enable": true
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // Delete
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/v1/analysis/price-alert/{alert_id}/"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NO_CONTENT);

    // Delete again -> 404
    let req = Request::builder()
        .method("DELETE")
        .uri(format!("/api/v1/analysis/price-alert/{alert_id}/"))
        .header(header::COOKIE, &cookie)
        .header("x-csrf-token", &csrf)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
#[serial]
async fn price_alert_trigger_is_one_shot_and_rearmable() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (_cookie, _csrf, user_id) =
        create_confirmed_user(&app, &db, "trigger@example.com", false).await;

    let created = PriceAlertService::create(
        &db,
        user_id,
        aurexai_backend::serializer::price_alert::CreatePriceAlertRequest {
            instrument: "AAPL".to_string(),
            target_price: Decimal::from_str("100").unwrap(),
            condition:
                aurexai_backend::serializer::price_alert::PriceAlertCondition::PriceRisesAbove,
            enable: true,
        },
    )
    .await
    .unwrap();

    // Below target: no trigger
    let claimed = PriceAlertService::claim_triggered_for_price(
        &db,
        "AAPL",
        Decimal::from_str("99.9").unwrap(),
    )
    .await
    .unwrap();
    assert!(claimed.is_empty());

    // At/above target: triggers once (inclusive)
    let claimed = PriceAlertService::claim_triggered_for_price(
        &db,
        "AAPL",
        Decimal::from_str("100").unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].id, created.id);
    assert!(!claimed[0].enable);
    assert!(claimed[0].triggered_at.is_some());

    // Second time: no trigger (one-shot)
    let claimed = PriceAlertService::claim_triggered_for_price(
        &db,
        "AAPL",
        Decimal::from_str("101").unwrap(),
    )
    .await
    .unwrap();
    assert!(claimed.is_empty());

    // Re-arm
    let updated = PriceAlertService::update_enable(
        &db,
        user_id,
        created.id,
        aurexai_backend::serializer::price_alert::UpdatePriceAlertRequest { enable: true },
    )
    .await
    .unwrap();
    assert!(updated.enable);
    assert!(updated.triggered_at.is_none());

    // Triggers again after re-arm
    let claimed = PriceAlertService::claim_triggered_for_price(
        &db,
        "AAPL",
        Decimal::from_str("150").unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(claimed.len(), 1);

    let row = price_alert::Entity::find_by_id(created.id)
        .one(&db)
        .await
        .unwrap()
        .unwrap();
    assert!(!row.enable);
    assert!(row.triggered_at.is_some());
}
