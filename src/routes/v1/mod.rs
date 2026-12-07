use axum::Router;

use crate::app::AppState;

pub mod admin;
pub mod auth;
pub mod economic_calendar;
pub mod notifications;
pub mod support;
pub mod trading_journal;

pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .nest("/admin", admin::router())
        .nest("/notifications/", notifications::router())
        .nest("/support/", support::router())
        .nest("/trading-journal/", trading_journal::router())
        .nest("/economic-calendar/", economic_calendar::router())
}
