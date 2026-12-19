use axum::Router;

use crate::app::AppState;

pub mod admin;
pub mod analysis;
pub mod auth;
pub mod economic_calendar;
pub mod notifications;
pub mod price_alert;
pub mod risk_management;
pub mod support;
pub mod trading_journal;
pub mod workspace;

pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest("/admin", admin::router())
        .nest("/notifications/", notifications::router())
        .nest("/support/", support::router())
        .nest("/analysis/", an  alysis::router())
        .nest("/workspace/", workspace::router())
}
