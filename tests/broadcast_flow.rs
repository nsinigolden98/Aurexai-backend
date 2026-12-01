mod common;

use std::time::Duration;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::json;
use serial_test::serial;
use tower::ServiceExt;
use uuid::Uuid;

use aurexai_backend::models::broadcast;
use common::{body_json, create_confirmed_user, setup};

#[tokio::test]
#[serial]
async fn admin_broadcast_queues_and_delivers_to_all_users() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (_admin_cookie, admin_csrf, _) =
        create_confirmed_user(&app, &db, "broadcast-admin@example.com", true).await;
    let (user_cookie, user_csrf, _) =
        create_confirmed_user(&app, &db, "broadcast-user@example.com", false).await;

    // Non-admin cannot queue a broadcast
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/admin/broadcasts/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &user_cookie)
        .header("x-csrf-token", &user_csrf)
        .body(Body::from(
            json!({
                "title": "Nope",
                "message": "Should fail",
                "email_subject": null,
                "cta_link": null,
                "channels": {"email": true, "notification": true},
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    if status != StatusCode::FORBIDDEN {
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        panic!(
            "expected 403 from non-admin broadcast, got {status}: {}",
            String::from_utf8_lossy(&bytes)
        );
    }

    // Admin queues a broadcast
    let req = Request::builder()
        .method("POST")
        .uri("/api/v1/admin/broadcasts/")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::COOKIE, &_admin_cookie)
        .header("x-csrf-token", &admin_csrf)
        .body(Body::from(
            json!({
                "title": "Maintenance",
                "message": "Service will be unavailable.",
                "email_subject": "Maintenance notice",
                "cta_link": null,
                "channels": {"email": true, "notification": true},
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::ACCEPTED);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["status"], "queued");
    let broadcast_id = Uuid::parse_str(body["id"].as_str().unwrap()).unwrap();

    // Wait for background delivery
    let mut final_status = String::new();
    for _ in 0..100 {
        let model = broadcast::Entity::find_by_id(broadcast_id)
            .one(&db)
            .await
            .unwrap()
            .expect("broadcast exists");
        if model.status != "queued" && model.status != "processing" {
            final_status = model.status.clone();
            assert_eq!(model.recipient_count, 2);
            assert_eq!(model.email_sent_count, 2);
            assert_eq!(model.notification_sent_count, 2);
            assert_eq!(model.failed_count, 0);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(final_status, "completed");

    // Delivery records exist
    let req = Request::builder()
        .method("GET")
        .uri(format!(
            "/api/v1/admin/broadcasts/{broadcast_id}/deliveries/"
        ))
        .header(header::COOKIE, &_admin_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    assert_eq!(body["deliveries"].as_array().unwrap().len(), 2);

    // Recipient received the in-app notification
    let req = Request::builder()
        .method("GET")
        .uri("/api/v1/notifications/")
        .header(header::COOKIE, &user_cookie)
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = body_json(res.into_body()).await;
    let has_broadcast = body["notifications"]
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["kind"] == "broadcast.announcement");
    assert!(has_broadcast);

    // Sanity: filter query compiles and can be reused by the admin client
    let _ = broadcast::Entity::find()
        .filter(broadcast::Column::Id.eq(broadcast_id))
        .one(&db)
        .await
        .unwrap();
}
