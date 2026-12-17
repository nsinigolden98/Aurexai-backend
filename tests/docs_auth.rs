mod common;

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serial_test::serial;
use tower::ServiceExt;

use common::{create_confirmed_user, setup};

async fn get(app: &axum::Router, uri: &str, cookie: Option<&str>) -> axum::http::Response<Body> {
    let mut builder = Request::builder().method("GET").uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    app.clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
#[serial]
async fn docs_require_admin_session() {
    let Some((app, db)) = setup().await else {
        return;
    };

    let (user_cookie, _, _) =
        create_confirmed_user(&app, &db, "docs-user@example.com", false).await;
    let (admin_cookie, _, _) =
        create_confirmed_user(&app, &db, "docs-admin@example.com", true).await;

    // No session: redirect HTML pages to admin login.
    let res = get(&app, "/docs", None).await;
    assert_eq!(res.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(res.headers().get(header::LOCATION).unwrap(), "/admin/login");

    // No session: spec returns 401 so Swagger/Redoc/Scalar cannot fetch it.
    let res = get(&app, "/api-docs/openapi.json", None).await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);

    // Non-admin is forbidden everywhere.
    let res = get(&app, "/redoc", Some(&user_cookie)).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    let res = get(&app, "/api-docs/openapi.json", Some(&user_cookie)).await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // Admin can access the pages and the spec.
    for uri in ["/docs/", "/redoc", "/redoc/", "/scalar", "/scalar/"] {
        let res = get(&app, uri, Some(&admin_cookie)).await;
        assert_eq!(res.status(), StatusCode::OK, "failed for {uri}");
    }
    let res = get(&app, "/api-docs/openapi.json", Some(&admin_cookie)).await;
    assert_eq!(res.status(), StatusCode::OK);
}
