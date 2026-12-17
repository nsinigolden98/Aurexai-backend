use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::Next,
    response::{Html, IntoResponse, Redirect, Response},
};
use axum_extra::extract::CookieJar;

use crate::{app::AppState, services::auth::authenticate_access_token};

/// Admin-only gate for Swagger, ReDoc, Scalar and the OpenAPI JSON document.
pub async fn require_admin_docs(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let is_spec = req.uri().path() == "/api-docs/openapi.json";
    let jar = CookieJar::from_headers(req.headers());
    let token = jar.get("access_token").map(|c| c.value().to_string());

    match authenticate_access_token(&state.db, &state.config, token).await {
        Ok(user) if user.is_admin => next.run(req).await,
        Ok(_) => {
            if is_spec {
                (
                    StatusCode::FORBIDDEN,
                    axum::Json(serde_json::json!({"message": "Admin access required"})),
                )
                    .into_response()
            } else {
                (
                    StatusCode::FORBIDDEN,
                    Html("<!doctype html><title>Forbidden</title><h1>Admin access required</h1>"),
                )
                    .into_response()
            }
        }
        Err(_) => {
            if is_spec {
                (
                    StatusCode::UNAUTHORIZED,
                    axum::Json(serde_json::json!({"message": "Authentication required"})),
                )
                    .into_response()
            } else {
                Redirect::temporary("/admin/login").into_response()
            }
        }
    }
}
