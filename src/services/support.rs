use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use uuid::Uuid;

use crate::{
    config::Config,
    error::AppError,
    models::{support_message, support_ticket, user},
    serializer::support::{
        CreateSupportTicketRequest, SupportMessageResponse, SupportReplyRequest,
        SupportTicketListResponse, SupportTicketQuery, SupportTicketResponse,
        UpdateTicketStatusRequest,
    },
    services::{
        email::EmailService,
        notification::{NotificationManager, NotificationService},
    },
};

pub const STATUS_OPEN: &str = "open";
pub const STATUS_IN_PROGRESS: &str = "in_progress";
pub const STATUS_CLOSED: &str = "closed";

pub struct SupportService;

impl SupportService {
    pub async fn create_ticket(
        db: &DatabaseConnection,
        config: &Config,
        email_service: &EmailService,
        notification_manager: &NotificationManager,
        user_model: &user::Model,
        payload: CreateSupportTicketRequest,
    ) -> Result<SupportTicketResponse, AppError> {
        let subject = payload.subject.trim();
        let body = payload.message.trim();
        if subject.is_empty() || body.is_empty() {
            return Err(AppError::bad_request("Subject and message are required"));
        }

        let now = Utc::now();
        let ticket = support_ticket::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_model.id),
            subject: Set(subject.to_string()),
            status: Set(STATUS_OPEN.to_string()),
            created_at: Set(now),
            updated_at: Set(now),
            closed_at: Set(None),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        support_message::ActiveModel {
            id: Set(Uuid::new_v4()),
            ticket_id: Set(ticket.id),
            sender_id: Set(user_model.id),
            body: Set(body.to_string()),
            is_admin_reply: Set(false),
            created_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let requester_name = format!("{} {}", user_model.name, user_model.surname);
        Self::notify_admins(
            db,
            notification_manager,
            &format!("New support ticket from {requester_name}: {subject}"),
        )
        .await;

        if let Some(to_email) = &config.support_email {
            let _ = email_service
                .send_support_ticket_admin_email(
                    to_email,
                    "Support Team",
                    subject,
                    &requester_name,
                    &user_model.email,
                    body,
                )
                .await;
        }

        to_response(db, &ticket, user_model).await
    }

    pub async fn list_for_user(
        db: &DatabaseConnection,
        user_id: Uuid,
        page: u64,
        per_page: u64,
    ) -> Result<SupportTicketListResponse, AppError> {
        let page = page.max(1);
        let per_page = per_page.clamp(1, 100);

        let paginator = support_ticket::Entity::find()
            .filter(support_ticket::Column::UserId.eq(user_id))
            .order_by_desc(support_ticket::Column::CreatedAt)
            .paginate(db, per_page);

        let total = paginator
            .num_items()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let total_pages = paginator
            .num_pages()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let tickets = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let user_model = find_user(db, user_id).await?;
        let mut responses = Vec::with_capacity(tickets.len());
        for ticket in &tickets {
            responses.push(to_response(db, ticket, &user_model).await?);
        }

        Ok(SupportTicketListResponse {
            tickets: responses,
            page,
            per_page,
            total,
            total_pages,
        })
    }

    pub async fn list_all(
        db: &DatabaseConnection,
        query: SupportTicketQuery,
    ) -> Result<SupportTicketListResponse, AppError> {
        let page = query.page.unwrap_or(1).max(1);
        let per_page = query.per_page.unwrap_or(20).clamp(1, 100);

        let mut filter = support_ticket::Entity::find();
        if let Some(status) = query.status.filter(|s| !s.is_empty()) {
            filter = filter.filter(support_ticket::Column::Status.eq(status));
        }

        let paginator = filter
            .order_by_desc(support_ticket::Column::CreatedAt)
            .paginate(db, per_page);

        let total = paginator
            .num_items()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let total_pages = paginator
            .num_pages()
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        let tickets = paginator
            .fetch_page(page - 1)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let mut responses = Vec::with_capacity(tickets.len());
        for ticket in &tickets {
            let requester = find_user(db, ticket.user_id).await?;
            responses.push(to_response(db, ticket, &requester).await?);
        }

        Ok(SupportTicketListResponse {
            tickets: responses,
            page,
            per_page,
            total,
            total_pages,
        })
    }

    pub async fn get_for_user(
        db: &DatabaseConnection,
        ticket_id: Uuid,
        user_id: Uuid,
    ) -> Result<SupportTicketResponse, AppError> {
        let ticket = support_ticket::Entity::find_by_id(ticket_id)
            .filter(support_ticket::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Support ticket not found"))?;
        let requester = find_user(db, user_id).await?;
        to_response(db, &ticket, &requester).await
    }

    pub async fn get_any(
        db: &DatabaseConnection,
        ticket_id: Uuid,
    ) -> Result<SupportTicketResponse, AppError> {
        let ticket = support_ticket::Entity::find_by_id(ticket_id)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Support ticket not found"))?;
        let requester = find_user(db, ticket.user_id).await?;
        to_response(db, &ticket, &requester).await
    }

    pub async fn user_reply(
        db: &DatabaseConnection,
        notification_manager: &NotificationManager,
        user_model: &user::Model,
        ticket_id: Uuid,
        payload: SupportReplyRequest,
    ) -> Result<SupportTicketResponse, AppError> {
        let body = payload.message.trim();
        if body.is_empty() {
            return Err(AppError::bad_request("Message is required"));
        }

        let ticket = support_ticket::Entity::find_by_id(ticket_id)
            .filter(support_ticket::Column::UserId.eq(user_model.id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Support ticket not found"))?;

        if ticket.status == STATUS_CLOSED {
            return Err(AppError::bad_request("This ticket is closed"));
        }

        let now = Utc::now();
        support_message::ActiveModel {
            id: Set(Uuid::new_v4()),
            ticket_id: Set(ticket.id),
            sender_id: Set(user_model.id),
            body: Set(body.to_string()),
            is_admin_reply: Set(false),
            created_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let mut ticket_active: support_ticket::ActiveModel = ticket.clone().into();
        ticket_active.updated_at = Set(now);
        let ticket = ticket_active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let requester_name = format!("{} {}", user_model.name, user_model.surname);
        Self::notify_admins(
            db,
            notification_manager,
            &format!(
                "New reply from {requester_name} on ticket: {}",
                ticket.subject
            ),
        )
        .await;

        to_response(db, &ticket, user_model).await
    }

    pub async fn admin_reply(
        db: &DatabaseConnection,
        email_service: &EmailService,
        notification_manager: &NotificationManager,
        admin_id: Uuid,
        ticket_id: Uuid,
        payload: SupportReplyRequest,
    ) -> Result<SupportTicketResponse, AppError> {
        let body = payload.message.trim();
        if body.is_empty() {
            return Err(AppError::bad_request("Message is required"));
        }

        let ticket = support_ticket::Entity::find_by_id(ticket_id)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Support ticket not found"))?;
        let requester = find_user(db, ticket.user_id).await?;

        let now = Utc::now();
        support_message::ActiveModel {
            id: Set(Uuid::new_v4()),
            ticket_id: Set(ticket.id),
            sender_id: Set(admin_id),
            body: Set(body.to_string()),
            is_admin_reply: Set(true),
            created_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let mut ticket_active: support_ticket::ActiveModel = ticket.clone().into();
        ticket_active.updated_at = Set(now);
        if ticket.status == STATUS_OPEN {
            ticket_active.status = Set(STATUS_IN_PROGRESS.to_string());
        }
        let ticket = ticket_active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let _ = email_service
            .send_support_reply_email(
                &requester.email,
                &format!("{} {}", requester.name, requester.surname),
                &ticket.subject,
                body,
            )
            .await;
        let _ = NotificationService::create_and_publish(
            db,
            notification_manager,
            requester.id,
            "Support ticket update",
            &format!("Support replied to your ticket: {}", ticket.subject),
            "support.admin_reply",
        )
        .await;

        to_response(db, &ticket, &requester).await
    }

    pub async fn update_status(
        db: &DatabaseConnection,
        notification_manager: &NotificationManager,
        ticket_id: Uuid,
        payload: UpdateTicketStatusRequest,
    ) -> Result<SupportTicketResponse, AppError> {
        let status = payload.status.trim().to_lowercase();
        if !matches!(
            status.as_str(),
            STATUS_OPEN | STATUS_IN_PROGRESS | STATUS_CLOSED
        ) {
            return Err(AppError::bad_request(
                "Status must be open, in_progress, or closed",
            ));
        }

        let ticket = support_ticket::Entity::find_by_id(ticket_id)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Support ticket not found"))?;
        let requester = find_user(db, ticket.user_id).await?;

        let now = Utc::now();
        let mut active: support_ticket::ActiveModel = ticket.into();
        active.status = Set(status.clone());
        active.updated_at = Set(now);
        active.closed_at = Set(if status == STATUS_CLOSED {
            Some(now)
        } else {
            None
        });
        let updated = active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let _ = NotificationService::create_and_publish(
            db,
            notification_manager,
            requester.id,
            "Support ticket status changed",
            &format!("Your support ticket status is now: {status}"),
            "support.status_changed",
        )
        .await;

        to_response(db, &updated, &requester).await
    }

    async fn notify_admins(
        db: &DatabaseConnection,
        notification_manager: &NotificationManager,
        message: &str,
    ) {
        let admins = user::Entity::find()
            .filter(user::Column::IsAdmin.eq(true))
            .all(db)
            .await
            .unwrap_or_default();
        for admin in admins {
            let _ = NotificationService::create_and_publish(
                db,
                notification_manager,
                admin.id,
                "New support activity",
                message,
                "support.admin_notice",
            )
            .await;
        }
    }
}

async fn find_user(db: &DatabaseConnection, user_id: Uuid) -> Result<user::Model, AppError> {
    user::Entity::find_by_id(user_id)
        .one(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?
        .ok_or_else(|| AppError::not_found("User not found"))
}

async fn to_response(
    db: &DatabaseConnection,
    ticket: &support_ticket::Model,
    requester: &user::Model,
) -> Result<SupportTicketResponse, AppError> {
    let messages = support_message::Entity::find()
        .filter(support_message::Column::TicketId.eq(ticket.id))
        .order_by_asc(support_message::Column::CreatedAt)
        .all(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

    Ok(SupportTicketResponse {
        id: ticket.id,
        user_id: ticket.user_id,
        requester_name: format!("{} {}", requester.name, requester.surname),
        requester_email: requester.email.clone(),
        subject: ticket.subject.clone(),
        status: ticket.status.clone(),
        created_at: ticket.created_at,
        updated_at: ticket.updated_at,
        closed_at: ticket.closed_at,
        messages: messages
            .iter()
            .map(|m| SupportMessageResponse {
                id: m.id,
                sender_id: m.sender_id,
                body: m.body.clone(),
                is_admin_reply: m.is_admin_reply,
                created_at: m.created_at,
            })
            .collect(),
    })
}
