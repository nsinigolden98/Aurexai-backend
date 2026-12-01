mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;
use uuid::Uuid;

use common::{body_json, create_confirmed_user, setup};

#[tokio::test]
#[serial]
async fn support_ticket_user_and_admin_flow() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (user_cookie, user_csrf, _) =
        create_confirmed_user(&app, &db, "support-user@example.com", false).await;
    let (admin_cookie, admin_csrf, _) =
        create_confirmed_user(&app, &db, "support-admin@example.com", true).await;

    // User creates a ticket
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/support/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &user_cookie)
        .header("x-csrf-token", &user_csrf)
        .body(Body::from(
            json!({
                "subject": "Cannot sign in",
                "message": "I never received my OTP.",
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let body = body_json(res.into_body()).await;
    let ticket_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();
    assert_eq!(body["status"], "open");
    assert_eq!(body["messages"].as_array().unwrap().len(), 1);

    // User lists tickets
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/support/")
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert!(!body["tickets"].as_array().unwrap().is_empty());

    // Non-admin cannot use admin endpoint
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/admin/support/{ticket_id}/messages/"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &user_cookie)
        .header("x-csrf-token", &user_csrf)
        .body(Body::from(json!({"message": "hack"}).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Admin replies
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/admin/support/{ticket_id}/messages/"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &admin_cookie)
        .header("x-csrf-token", &admin_csrf)
        .body(Body::from(
            json!({"message": "We resent your OTP."}).to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["status"], "in_progress");
    let messages = body["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[1]["is_admin_reply"], true);

    // User sees the reply
    let req = Request::builder()
        .method("GET")
        .uri(format!("/api/v1/support/{ticket_id}/"))
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["messages"].as_array().unwrap().len(), 2);
}
