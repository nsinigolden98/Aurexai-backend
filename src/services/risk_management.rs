use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, Set};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::risk_management,
    serializer::risk_management::{
        CreateRiskManagementRequest, RiskManagementResponse, UpdateRiskManagementRequest,
    },
};

const MAX_PERCENT: i32 = 100;
const MAX_SCALE: u32 = 4;

pub struct RiskManagementService;

impl RiskManagementService {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: CreateRiskManagementRequest,
    ) -> Result<RiskManagementResponse, AppError> {
        validate_percentage("risk_per_trade", payload.risk_per_trade)?;
        validate_percentage("daily_loss_limit", payload.daily_loss_limit)?;
        validate_percentage("max_drawdown", payload.max_drawdown)?;
        let max_open_trade = to_i64("max_open_trade", payload.max_open_trade)?;

        let existing = risk_management::Entity::find()
            .filter(risk_management::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        if existing.is_some() {
            return Err(AppError::conflict(
                "Risk management settings already exist for this user",
            ));
        }

        let now = Utc::now();
        let model = risk_management::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_id),
            risk_per_trade: Set(payload.risk_per_trade),
            daily_loss_limit: Set(payload.daily_loss_limit),
            max_drawdown: Set(payload.max_drawdown),
            max_open_trade: Set(max_open_trade),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| map_db_error(e, "failed to create risk management settings"))?;

        to_response(&model)
    }

    pub async fn get(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<RiskManagementResponse, AppError> {
        let model = find_by_user(db, user_id).await?;
        to_response(&model)
    }

    pub async fn update(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: UpdateRiskManagementRequest,
    ) -> Result<RiskManagementResponse, AppError> {
        if payload.risk_per_trade.is_none()
            && payload.daily_loss_limit.is_none()
            && payload.max_drawdown.is_none()
            && payload.max_open_trade.is_none()
        {
            return Err(AppError::bad_request("At least one field must be provided"));
        }

        let model = find_by_user(db, user_id).await?;
        let mut active: risk_management::ActiveModel = model.into();

        if let Some(value) = payload.risk_per_trade {
            validate_percentage("risk_per_trade", value)?;
            active.risk_per_trade = Set(value);
        }
        if let Some(value) = payload.daily_loss_limit {
            validate_percentage("daily_loss_limit", value)?;
            active.daily_loss_limit = Set(value);
        }
        if let Some(value) = payload.max_drawdown {
            validate_percentage("max_drawdown", value)?;
            active.max_drawdown = Set(value);
        }
        if let Some(value) = payload.max_open_trade {
            active.max_open_trade = Set(to_i64("max_open_trade", value)?);
        }

        active.updated_at = Set(Utc::now());

        let updated = active
            .update(db)
            .await
            .map_err(|e| map_db_error(e, "failed to update risk management settings"))?;

        to_response(&updated)
    }

    pub async fn delete(db: &DatabaseConnection, user_id: Uuid) -> Result<(), AppError> {
        let result = risk_management::Entity::delete_many()
            .filter(risk_management::Column::UserId.eq(user_id))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        if result.rows_affected == 0 {
            return Err(AppError::not_found("Risk management settings not found"));
        }
        Ok(())
    }
}

async fn find_by_user(
    db: &DatabaseConnection,
    user_id: Uuid,
) -> Result<risk_management::Model, AppError> {
    risk_management::Entity::find()
        .filter(risk_management::Column::UserId.eq(user_id))
        .one(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?
        .ok_or_else(|| AppError::not_found("Risk management settings not found"))
}

fn validate_percentage(field: &str, value: Decimal) -> Result<(), AppError> {
    if value.scale() > MAX_SCALE {
        return Err(AppError::bad_request(format!(
            "`{field}` cannot have more than {MAX_SCALE} decimal places"
        )));
    }
    if value <= Decimal::ZERO {
        return Err(AppError::bad_request(format!(
            "`{field}` must be greater than 0"
        )));
    }
    if value > Decimal::from(MAX_PERCENT) {
        return Err(AppError::bad_request(format!(
            "`{field}` must be less than or equal to {MAX_PERCENT}"
        )));
    }
    Ok(())
}

fn to_i64(field: &str, value: u64) -> Result<i64, AppError> {
    i64::try_from(value).map_err(|_| AppError::bad_request(format!("`{field}` is too large")))
}

fn to_response(model: &risk_management::Model) -> Result<RiskManagementResponse, AppError> {
    let max_open_trade = u64::try_from(model.max_open_trade)
        .map_err(|_| AppError::internal("Stored max_open_trade is invalid"))?;

    Ok(RiskManagementResponse {
        risk_per_trade: model.risk_per_trade,
        daily_loss_limit: model.daily_loss_limit,
        max_drawdown: model.max_drawdown,
        max_open_trade,
    })
}

fn map_db_error(err: sea_orm::DbErr, fallback: &str) -> AppError {
    let msg = err.to_string();
    if msg.contains("duplicate key") || msg.contains("UNIQUE constraint") {
        return AppError::conflict("Risk management settings already exist for this user");
    }
    AppError::internal(format!("{fallback}: {msg}"))
}
