use std::collections::HashMap;

use chrono::Utc;
use futures::stream::{self, StreamExt};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use uuid::Uuid;

use crate::{
    app::AppState,
    error::AppError,
    models::{broadcast, broadcast_delivery, user},
    serializer::broadcast::{
        BroadcastAcceptedResponse, BroadcastDeliveryListResponse, BroadcastDeliveryResponse,
        BroadcastListResponse, BroadcastQuery, BroadcastResponse, CreateBroadcastRequest,
    },
    services::notification::NotificationService,
};

const BATCH_CONCURRENCY: usize = 10;

pub struct BroadcastService;

impl BroadcastService {
    pub async fn queue(
        state: AppState,
        admin: &user::Model,
        payload: CreateBroadcastRequest,
    ) -> Result<BroadcastAcceptedResponse, AppError> {
        let title = payload.title.trim();
        let message = payload.message.trim();
        if title.is_empty() || message.is_empty() {
            return Err(AppError::bad_request("Title and message are required"));
        }
        if !payload.channels.email && !payload.channels.notification {
            return Err(AppError::bad_request(
                "At least one channel (email or notification) is required",
            ));
        }

        let now = Utc::now();
        let email_subject = payload
            .email_subject
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let cta_link = payload
            .cta_link
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let model = broadcast::ActiveModel {
            id: Set(Uuid::new_v4()),
            created_by: Set(admin.id),
            title: Set(title.to_string()),
            message: Set(message.to_string()),
            email_subject: Set(email_subject),
            cta_link: Set(cta_link),
            send_email: Set(payload.channels.email),
            send_notification: Set(payload.channels.notification),
            status: Set("queued".to_string()),
            recipient_count: Set(0),
            email_sent_count: Set(0),
            notification_sent_count: Set(0),
            failed_count: Set(0),
            created_at: Set(now),
            started_at: Set(None),
            completed_at: Set(None),
        }
        .insert(&state.db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let users = user::Entity::find()
            .all(&state.db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        if !users.is_empty() {
            let deliveries: Vec<broadcast_delivery::ActiveModel> = users
                .iter()
                .map(|user| broadcast_delivery::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    broadcast_id: Set(model.id),
                    user_id: Set(user.id),
                    email_status: Set("pending".to_string()),
                    notification_status: Set("pending".to_string()),
                    error: Set(None),
                    created_at: Set(Utc::now()),
                })
                .collect();

            broadcast_delivery::Entity::insert_many(deliveries)
                .exec(&state.db)
                .await
                .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        }

        let mut active: broadcast::ActiveModel = model.clone().into();
        active.recipient_count = Set(users.len() as i32);
        let model = active
            .update(&state.db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        tokio::spawn(process_broadcast(state, model.id));

        Ok(BroadcastAcceptedResponse {
            id: model.id,
            status: model.status.clone(),
            message: "Broadcast queued for delivery".to_string(),
        })
    }

    pub async fn list(
        db: &DatabaseConnection,
        query: BroadcastQuery,
    ) -> Result<BroadcastListResponse, AppError> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).clamp(1, 100);

        let paginator = broadcast::Entity::find()
            .order_by_desc(broadcast::Column::CreatedAt)
            .paginate(db, per_page);

        let total = paginator
            .num_items()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let total_pages = paginator
            .num_pages()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let models = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        Ok(BroadcastListResponse {
            broadcasts: models.iter().map(to_response).collect(),
            page,
            per_page,
            total,
            total_pages,
        })
    }

    pub async fn get(
        db: &DatabaseConnection,
        broadcast_id: Uuid,
    ) -> Result<BroadcastResponse, AppError> {
        let model = broadcast::Entity::find_by_id(broadcast_id)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Broadcast not found"))?;
        Ok(to_response(&model))
    }

    pub async fn list_deliveries(
        db: &DatabaseConnection,
        broadcast_id: Uuid,
        page: u64,
        per_page: u64,
    ) -> Result<BroadcastDeliveryListResponse, AppError> {
        broadcast::Entity::find_by_id(broadcast_id)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Broadcast not found"))?;

        let page = page.max(1);
        let per_page = per_page.clamp(1, 100);
        let paginator = broadcast_delivery::Entity::find()
            .filter(broadcast_delivery::Column::BroadcastId.eq(broadcast_id))
            .order_by_asc(broadcast_delivery::Column::CreatedAt)
            .paginate(db, per_page);

        let total = paginator
            .num_items()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let total_pages = paginator
            .num_pages()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let models = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        Ok(BroadcastDeliveryListResponse {
            deliveries: models.iter().map(to_delivery_response).collect(),
            page,
            per_page,
            total,
            total_pages,
        })
    }
}

async fn process_broadcast(state: AppState, broadcast_id: Uuid) {
    let Some(model) = broadcast::Entity::find_by_id(broadcast_id)
        .one(&state.db)
        .await
        .ok()
        .flatten()
    else {
        return;
    };

    let now = Utc::now();
    let mut active: broadcast::ActiveModel = model.clone().into();
    active.status = Set("processing".to_string());
    active.started_at = Set(Some(now));
    let _ = active.update(&state.db).await;

    let users: HashMap<Uuid, user::Model> = match user::Entity::find().all(&state.db).await {
        Ok(rows) => rows.into_iter().map(|u| (u.id, u)).collect(),
        Err(e) => {
            tracing::error!(error = %e, "failed to load broadcast recipients");
            let _ = mark_failed(&state.db, broadcast_id).await;
            return;
        }
    };

    let deliveries = match broadcast_delivery::Entity::find()
        .filter(broadcast_delivery::Column::BroadcastId.eq(broadcast_id))
        .all(&state.db)
        .await
    {
        Ok(rows) => rows,
        Err(e) => {
            tracing::error!(error = %e, "failed to load broadcast deliveries");
            let _ = mark_failed(&state.db, broadcast_id).await;
            return;
        }
    };

    let subject = model
        .email_subject
        .clone()
        .unwrap_or_else(|| model.title.clone());

    let results: Vec<(bool, bool, bool)> = stream::iter(deliveries)
        .map(|delivery| {
            let state = state.clone();
            let users = users.clone();
            let model = model.clone();
            let subject = subject.clone();
            async move { deliver_one(&state, &users, &model, &delivery, &subject).await }
        })
        .buffer_unordered(BATCH_CONCURRENCY)
        .collect()
        .await;

    let email_sent = results.iter().filter(|(email, _, _)| *email).count() as i32;
    let notification_sent = results
        .iter()
        .filter(|(_, notification, _)| *notification)
        .count() as i32;
    let failed = results.iter().filter(|(_, _, failed)| *failed).count() as i32;

    let mut active: broadcast::ActiveModel = model.into();
    active.status = Set("completed".to_string());
    active.email_sent_count = Set(email_sent);
    active.notification_sent_count = Set(notification_sent);
    active.failed_count = Set(failed);
    active.completed_at = Set(Some(Utc::now()));
    if let Err(e) = active.update(&state.db).await {
        tracing::error!(error = %e, "failed to finalize broadcast");
    }
}

async fn deliver_one(
    state: &AppState,
    users: &HashMap<Uuid, user::Model>,
    model: &broadcast::Model,
    delivery: &broadcast_delivery::Model,
    subject: &str,
) -> (bool, bool, bool) {
    let Some(user) = users.get(&delivery.user_id) else {
        let _ = update_delivery(
            &state.db,
            delivery,
            "failed",
            "failed",
            Some("Recipient user not found"),
        )
        .await;
        return (false, false, true);
    };

    let mut email_status = "skipped".to_string();
    let mut notification_status = "skipped".to_string();
    let mut error: Option<String> = None;

    if model.send_email {
        match state
            .email_service
            .send_announcement_email(
                &user.email,
                &format!("{} {}", user.name, user.surname),
                subject,
                &model.title,
                &model.message,
                model.cta_link.as_deref(),
            )
            .await
        {
            Ok(_) => email_status = "sent".to_string(),
            Err(e) => {
                email_status = "failed".to_string();
                error = Some(format!("email: {}", e.message));
            }
        }
    }

    if model.send_notification {
        match NotificationService::create_and_publish(
            &state.db,
            &state.notification_manager,
            user.id,
            &model.title,
            &model.message,
            "broadcast.announcement",
        )
        .await
        {
            Ok(_) => notification_status = "sent".to_string(),
            Err(e) => {
                notification_status = "failed".to_string();
                let detail = format!("notification: {}", e.message);
                error = Some(match error {
                    Some(previous) => format!("{previous}; {detail}"),
                    None => detail,
                });
            }
        }
    }

    let failed = email_status == "failed" || notification_status == "failed";
    let _ = update_delivery(
        &state.db,
        delivery,
        &email_status,
        &notification_status,
        error.as_deref(),
    )
    .await;

    (
        email_status == "sent",
        notification_status == "sent",
        failed,
    )
}

async fn update_delivery(
    db: &DatabaseConnection,
    delivery: &broadcast_delivery::Model,
    email_status: &str,
    notification_status: &str,
    error: Option<&str>,
) -> Result<(), sea_orm::DbErr> {
    let mut active: broadcast_delivery::ActiveModel = delivery.clone().into();
    active.email_status = Set(email_status.to_string());
    active.notification_status = Set(notification_status.to_string());
    active.error = Set(error.map(|s| s.to_string()));
    active.update(db).await.map(|_| ())
}

async fn mark_failed(db: &DatabaseConnection, broadcast_id: Uuid) -> Result<(), sea_orm::DbErr> {
    if let Some(model) = broadcast::Entity::find_by_id(broadcast_id).one(db).await? {
        let mut active: broadcast::ActiveModel = model.into();
        active.status = Set("failed".to_string());
        active.completed_at = Set(Some(Utc::now()));
        active.update(db).await.map(|_| ())?;
    }
    Ok(())
}

fn to_response(model: &broadcast::Model) -> BroadcastResponse {
    BroadcastResponse {
        id: model.id,
        created_by: model.created_by,
        title: model.title.clone(),
        message: model.message.clone(),
        email_subject: model.email_subject.clone(),
        cta_link: model.cta_link.clone(),
        send_email: model.send_email,
        send_notification: model.send_notification,
        status: model.status.clone(),
        recipient_count: model.recipient_count,
        email_sent_count: model.email_sent_count,
        notification_sent_count: model.notification_sent_count,
        failed_count: model.failed_count,
        created_at: model.created_at,
        started_at: model.started_at,
        completed_at: model.completed_at,
    }
}

fn to_delivery_response(model: &broadcast_delivery::Model) -> BroadcastDeliveryResponse {
    BroadcastDeliveryResponse {
        id: model.id,
        user_id: model.user_id,
        email_status: model.email_status.clone(),
        notification_status: model.notification_status.clone(),
        error: model.error.clone(),
        created_at: model.created_at,
    }
}
