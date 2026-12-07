use axum::Router;

use crate::app::AppState;

use super::{economic_calendar, price_alert, risk_management, trading_journal};

pub fn router() -> Router<AppState> {
    Router::new()
        .nest("/trading-journal/", trading_journal::router())
        .nest("/economic-calendar/", economic_calendar::router())
        .nest("/risk-management/", risk_management::router())
        .nest("/price-alert/", price_alert::router())
}
