use std::sync::Arc;

use migration::MigratorTrait;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use aurexai_backend::{app::AppState, config::Config, db, services};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "aurexai_backend=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env().map_err(|e| {
        eprintln!("Configuration error: {e}");
        std::io::Error::new(std::io::ErrorKind::InvalidInput, e)
    })?;

    let db = db::connect(&config.database_url).await?;

    let mut last_err = None;
    for attempt in 1..=5 {
        match migration::Migrator::up(&db, None).await {
            Ok(_) => {
                last_err = None;
                break;
            }
            Err(e) => {
                tracing::warn!(attempt, error = %e, "migration failed, retrying");
                last_err = Some(e);
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
    }
    if let Some(e) = last_err {
        return Err(e.into());
    }

    let email_service = services::email::EmailService::new(&config);
    let notification_manager = services::notification::NotificationManager::new();
    let economic_calendar_service =
        services::economic_calendar::EconomicCalendarService::new(&config);
    let config = Arc::new(config);
    let market_stream = services::market_stream::MarketStream::new();
    let price_alert_monitor = services::price_alert_monitor::spawn(
        db.clone(),
        config.clone(),
        email_service.clone(),
        notification_manager.clone(),
        market_stream.clone(),
    );
    let state = AppState {
        db,
        config: config.clone(),
        email_service,
        notification_manager,
        economic_calendar_service,
        price_alert_monitor,
        market_stream,
    };

    let app = aurexai_backend::app::create_router(state);
    let addr = format!("{}:{}", config.app_host, config.app_port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    tracing::info!("listening on http://{addr}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}
