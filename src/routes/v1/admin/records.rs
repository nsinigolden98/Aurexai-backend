use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::Utc;
use sea_orm::{EntityTrait, PaginatorTrait};
use serde::Serialize;
use serde_json::{Map, Value, json};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    app::AppState,
    error::{AppError, ErrorResponse},
    middleware::auth::AdminUser,
    models::{notification, price_alert, support_ticket, user},
    services::admin_records::AdminRecordService,
};

#[derive(Debug, Serialize, ToSchema)]
pub struct DashboardResponse {
    pub total_users: u64,
    pub support_tickets: u64,
    pub notifications: u64,
    pub price_alerts: u64,
    pub admin_records: u64,
    pub generated_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SystemHealthResponse {
    pub status: String,
    pub database: String,
    pub generated_at: String,
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/dashboard/",
    tag = "Admin",
    responses(
        (status = 200, description = "Admin dashboard summary", body = DashboardResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn dashboard(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<DashboardResponse>, AppError> {
    let total_users = user::Entity::find()
        .count(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;
    let support_tickets = support_ticket::Entity::find()
        .count(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;
    let notifications = notification::Entity::find()
        .count(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;
    let price_alerts = price_alert::Entity::find()
        .count(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;
    let admin_records = admin_record_count(&state.db).await?;

    Ok(Json(DashboardResponse {
        total_users,
        support_tickets,
        notifications,
        price_alerts,
        admin_records,
        generated_at: Utc::now().to_rfc3339(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/system/health/",
    tag = "Admin",
    responses(
        (status = 200, description = "System health", body = SystemHealthResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn system_health(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<SystemHealthResponse>, AppError> {
    let database = match state.db.ping().await {
        Ok(()) => "ok",
        Err(_) => "unavailable",
    };
    Ok(Json(SystemHealthResponse {
        status: if database == "ok" { "ok" } else { "degraded" }.to_string(),
        database: database.to_string(),
        generated_at: Utc::now().to_rfc3339(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/settings/",
    tag = "Admin",
    responses(
        (status = 200, description = "Admin settings", body = Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn get_settings(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
) -> Result<Json<Value>, AppError> {
    Ok(Json(
        AdminRecordService::get_singleton(&state.db, "settings").await?,
    ))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/settings/",
    tag = "Admin",
    request_body = Value,
    responses(
        (status = 200, description = "Admin settings updated", body = Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn update_settings(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Json(payload): Json<Value>,
) -> Result<Json<Value>, AppError> {
    Ok(Json(
        AdminRecordService::upsert_singleton(&state.db, "settings", payload).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/reports/{report}/",
    tag = "Admin",
    params(("report" = String, Path, description = "Report name")),
    responses(
        (status = 200, description = "Generated report", body = Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    )
)]
pub async fn report(
    State(state): State<AppState>,
    AdminUser(_admin): AdminUser,
    Path(report): Path<String>,
) -> Result<Json<Value>, AppError> {
    let items = AdminRecordService::list(&state.db, &report).await?;
    Ok(Json(json!({
        "report": report,
        "generated_at": Utc::now().to_rfc3339(),
        "items": items,
    })))
}

macro_rules! record_module {
    ($name:ident, $module:literal, $route:literal, $path:literal, $item_path:literal, $tag:literal) => {
        pub mod $name {
            use super::*;

            const MODULE: &str = $module;

            #[utoipa::path(
                        get,
                        path = $path,
                        tag = $tag,
                        responses(
                            (status = 200, description = "List records", body = Vec<Value>),
                            (status = 401, description = "Unauthorized", body = ErrorResponse),
                            (status = 403, description = "Forbidden", body = ErrorResponse)
                        )
                    )]
            pub async fn list(
                State(state): State<AppState>,
                AdminUser(_admin): AdminUser,
            ) -> Result<Json<Vec<Value>>, AppError> {
                Ok(Json(AdminRecordService::list(&state.db, MODULE).await?))
            }

            #[utoipa::path(
                        post,
                        path = $path,
                        tag = $tag,
                        request_body = Value,
                        responses(
                            (status = 201, description = "Record created", body = Value),
                            (status = 400, description = "Invalid input", body = ErrorResponse),
                            (status = 401, description = "Unauthorized", body = ErrorResponse),
                            (status = 403, description = "Forbidden", body = ErrorResponse)
                        )
                    )]
            pub async fn create(
                State(state): State<AppState>,
                AdminUser(_admin): AdminUser,
                Json(payload): Json<Value>,
            ) -> Result<(axum::http::StatusCode, Json<Value>), AppError> {
                let value = AdminRecordService::create(&state.db, MODULE, payload).await?;
                Ok((axum::http::StatusCode::CREATED, Json(value)))
            }

            #[utoipa::path(
                        get,
                        path = $item_path,
                        tag = $tag,
                        params(("id" = Uuid, Path, description = "Record ID")),
                        responses(
                            (status = 200, description = "Record detail", body = Value),
                            (status = 404, description = "Not found", body = ErrorResponse)
                        )
                    )]
            pub async fn get_one(
                State(state): State<AppState>,
                AdminUser(_admin): AdminUser,
                Path(id): Path<Uuid>,
            ) -> Result<Json<Value>, AppError> {
                Ok(Json(AdminRecordService::get(&state.db, MODULE, id).await?))
            }

            #[utoipa::path(
                        patch,
                        path = $item_path,
                        tag = $tag,
                        params(("id" = Uuid, Path, description = "Record ID")),
                        request_body = Value,
                        responses(
                            (status = 200, description = "Record updated", body = Value),
                            (status = 404, description = "Not found", body = ErrorResponse)
                        )
                    )]
            pub async fn update(
                State(state): State<AppState>,
                AdminUser(_admin): AdminUser,
                Path(id): Path<Uuid>,
                Json(payload): Json<Value>,
            ) -> Result<Json<Value>, AppError> {
                Ok(Json(
                    AdminRecordService::update(&state.db, MODULE, id, payload).await?,
                ))
            }

            #[utoipa::path(
                        delete,
                        path = $item_path,
                        tag = $tag,
                        params(("id" = Uuid, Path, description = "Record ID")),
                        responses(
                            (status = 204, description = "Record deleted"),
                            (status = 404, description = "Not found", body = ErrorResponse)
                        )
                    )]
            pub async fn delete(
                State(state): State<AppState>,
                AdminUser(_admin): AdminUser,
                Path(id): Path<Uuid>,
            ) -> Result<axum::http::StatusCode, AppError> {
                AdminRecordService::delete(&state.db, MODULE, id).await?;
                Ok(axum::http::StatusCode::NO_CONTENT)
            }

            pub fn router() -> Router<AppState> {
                Router::new()
                    .route("/", get(list).post(create))
                    .route("/{id}/", get(get_one).patch(update).delete(delete))
            }

            pub const ROUTE: &str = $route;
        }
    };
}

pub mod signals {
    use super::*;

    const MODULE: &str = "signals";

    #[utoipa::path(
        get,
        path = "/api/v1/admin/signals/",
        tag = "Admin",
        responses(
            (status = 200, description = "List signals", body = Vec<Value>),
            (status = 401, description = "Unauthorized", body = ErrorResponse),
            (status = 403, description = "Forbidden", body = ErrorResponse)
        )
    )]
    pub async fn list(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
    ) -> Result<Json<Vec<Value>>, AppError> {
        Ok(Json(AdminRecordService::list(&state.db, MODULE).await?))
    }

    #[utoipa::path(
        post,
        path = "/api/v1/admin/signals/",
        tag = "Admin",
        request_body = Value,
        responses(
            (status = 201, description = "Signal created", body = Value),
            (status = 400, description = "Invalid input", body = ErrorResponse),
            (status = 401, description = "Unauthorized", body = ErrorResponse),
            (status = 403, description = "Forbidden", body = ErrorResponse)
        )
    )]
    pub async fn create(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
        Json(payload): Json<Value>,
    ) -> Result<(axum::http::StatusCode, Json<Value>), AppError> {
        let value = AdminRecordService::create(&state.db, MODULE, payload).await?;
        Ok((axum::http::StatusCode::CREATED, Json(value)))
    }

    #[utoipa::path(
        get,
        path = "/api/v1/admin/signals/{id}/",
        tag = "Admin",
        params(("id" = Uuid, Path, description = "Signal ID")),
        responses(
            (status = 200, description = "Signal detail", body = Value),
            (status = 404, description = "Not found", body = ErrorResponse)
        )
    )]
    pub async fn get_one(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
        Path(id): Path<Uuid>,
    ) -> Result<Json<Value>, AppError> {
        Ok(Json(AdminRecordService::get(&state.db, MODULE, id).await?))
    }

    #[utoipa::path(
        patch,
        path = "/api/v1/admin/signals/{id}/",
        tag = "Admin",
        params(("id" = Uuid, Path, description = "Signal ID")),
        request_body = Value,
        responses(
            (status = 200, description = "Signal updated", body = Value),
            (status = 404, description = "Not found", body = ErrorResponse)
        )
    )]
    pub async fn update(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
        Path(id): Path<Uuid>,
        Json(payload): Json<Value>,
    ) -> Result<Json<Value>, AppError> {
        Ok(Json(
            AdminRecordService::update(&state.db, MODULE, id, payload).await?,
        ))
    }

    #[utoipa::path(
        delete,
        path = "/api/v1/admin/signals/{id}/",
        tag = "Admin",
        params(("id" = Uuid, Path, description = "Signal ID")),
        responses(
            (status = 204, description = "Signal deleted"),
            (status = 404, description = "Not found", body = ErrorResponse)
        )
    )]
    pub async fn delete(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
        Path(id): Path<Uuid>,
    ) -> Result<axum::http::StatusCode, AppError> {
        AdminRecordService::delete(&state.db, MODULE, id).await?;
        Ok(axum::http::StatusCode::NO_CONTENT)
    }

    #[utoipa::path(
        post,
        path = "/api/v1/admin/signals/{id}/publish/",
        tag = "Admin",
        params(("id" = Uuid, Path, description = "Signal ID")),
        responses(
            (status = 200, description = "Signal published", body = Value),
            (status = 404, description = "Not found", body = ErrorResponse)
        )
    )]
    pub async fn publish(
        State(state): State<AppState>,
        AdminUser(_admin): AdminUser,
        Path(id): Path<Uuid>,
    ) -> Result<Json<Value>, AppError> {
        let mut patch = Map::new();
        patch.insert("status".to_string(), json!("Published"));
        Ok(Json(
            AdminRecordService::update(&state.db, MODULE, id, Value::Object(patch)).await?,
        ))
    }

    pub fn router() -> Router<AppState> {
        Router::new()
            .route("/", get(list).post(create))
            .route("/{id}/", get(get_one).patch(update).delete(delete))
            .route("/{id}/publish/", post(publish))
    }
}

record_module!(
    strategies,
    "strategies",
    "/strategies/",
    "/api/v1/admin/strategies/",
    "/api/v1/admin/strategies/{id}/",
    "Admin"
);
record_module!(
    markets,
    "markets",
    "/markets/",
    "/api/v1/admin/markets/",
    "/api/v1/admin/markets/{id}/",
    "Admin"
);
record_module!(
    risk_controls,
    "risk-controls",
    "/risk-controls/",
    "/api/v1/admin/risk-controls/",
    "/api/v1/admin/risk-controls/{id}/",
    "Admin"
);
record_module!(
    subscriptions,
    "subscriptions",
    "/subscriptions/",
    "/api/v1/admin/subscriptions/",
    "/api/v1/admin/subscriptions/{id}/",
    "Admin"
);
record_module!(
    payments,
    "payments",
    "/payments/",
    "/api/v1/admin/payments/",
    "/api/v1/admin/payments/{id}/",
    "Admin"
);
record_module!(
    referrals,
    "referrals",
    "/referrals/",
    "/api/v1/admin/referrals/",
    "/api/v1/admin/referrals/{id}/",
    "Admin"
);
record_module!(
    compliance,
    "compliance",
    "/compliance/",
    "/api/v1/admin/compliance/",
    "/api/v1/admin/compliance/{id}/",
    "Admin"
);
record_module!(
    audit,
    "audit",
    "/audit/",
    "/api/v1/admin/audit/",
    "/api/v1/admin/audit/{id}/",
    "Admin"
);
record_module!(
    roles,
    "roles",
    "/roles/",
    "/api/v1/admin/roles/",
    "/api/v1/admin/roles/{id}/",
    "Admin"
);
record_module!(
    permissions,
    "permissions",
    "/permissions/",
    "/api/v1/admin/permissions/",
    "/api/v1/admin/permissions/{id}/",
    "Admin"
);
record_module!(
    admins,
    "admins",
    "/admins/",
    "/api/v1/admin/admins/",
    "/api/v1/admin/admins/{id}/",
    "Admin"
);
record_module!(
    ai_usage,
    "ai-usage",
    "/ai/usage/",
    "/api/v1/admin/ai/usage/",
    "/api/v1/admin/ai/usage/{id}/",
    "Admin"
);
record_module!(
    ai_config,
    "ai-config",
    "/ai/config/",
    "/api/v1/admin/ai/config/",
    "/api/v1/admin/ai/config/{id}/",
    "Admin"
);

async fn admin_record_count(db: &sea_orm::DatabaseConnection) -> Result<u64, AppError> {
    use sea_orm::{ColumnTrait, QueryFilter};
    crate::models::admin_record::Entity::find()
        .filter(crate::models::admin_record::Column::Module.eq("signals"))
        .count(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))
}
