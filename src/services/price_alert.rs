use chrono::Utc;
use rust_decimal::Decimal;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
    TransactionTrait,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::price_alert,
    serializer::price_alert::{
        CreatePriceAlertRequest, PriceAlertCondition, PriceAlertListResponse, PriceAlertResponse,
        UpdatePriceAlertRequest,
    },
};

const MAX_SCALE: u32 = 8;

pub struct PriceAlertService;

impl PriceAlertService {
    pub async fn create(
        db: &DatabaseConnection,
        user_id: Uuid,
        payload: CreatePriceAlertRequest,
    ) -> Result<PriceAlertResponse, AppError> {
        let instrument = normalize_instrument(&payload.instrument)?;
        validate_target_price(payload.target_price)?;

        let now = Utc::now();
        let model = price_alert::ActiveModel {
            id: Set(Uuid::new_v4()),
            user_id: Set(user_id),
            instrument: Set(instrument),
            target_price: Set(payload.target_price),
            condition: Set(payload.condition.as_str().to_string()),
            enable: Set(payload.enable),
            triggered_at: Set(None),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("failed to create price alert: {e}")))?;

        to_response(&model)
    }

    pub async fn list(
        db: &DatabaseConnection,
        user_id: Uuid,
    ) -> Result<PriceAlertListResponse, AppError> {
        let items = price_alert::Entity::find()
            .filter(price_alert::Column::UserId.eq(user_id))
            .order_by_desc(price_alert::Column::CreatedAt)
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let total = items.len() as u64;
        let items = items
            .iter()
            .map(to_response)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(PriceAlertListResponse { items, total })
    }

    pub async fn update_enable(
        db: &DatabaseConnection,
        user_id: Uuid,
        id: Uuid,
        payload: UpdatePriceAlertRequest,
    ) -> Result<PriceAlertResponse, AppError> {
        let model = price_alert::Entity::find_by_id(id)
            .filter(price_alert::Column::UserId.eq(user_id))
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?
            .ok_or_else(|| AppError::not_found("Price alert not found"))?;

        let mut active: price_alert::ActiveModel = model.into();
        active.enable = Set(payload.enable);
        if payload.enable {
            // Re-arm: clear triggered_at so it can trigger again.
            active.triggered_at = Set(None);
        }
        active.updated_at = Set(Utc::now());

        let updated = active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to update price alert: {e}")))?;

        to_response(&updated)
    }

    pub async fn delete(db: &DatabaseConnection, user_id: Uuid, id: Uuid) -> Result<(), AppError> {
        let result = price_alert::Entity::delete_many()
            .filter(price_alert::Column::Id.eq(id))
            .filter(price_alert::Column::UserId.eq(user_id))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        if result.rows_affected == 0 {
            return Err(AppError::not_found("Price alert not found"));
        }
        Ok(())
    }

    /// Returns distinct instruments that have at least one enabled, untriggered alert.
    pub async fn active_instruments(db: &DatabaseConnection) -> Result<Vec<String>, AppError> {
        let rows = price_alert::Entity::find()
            .filter(price_alert::Column::Enable.eq(true))
            .filter(price_alert::Column::TriggeredAt.is_null())
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let mut out: Vec<String> = rows.into_iter().map(|r| r.instrument).collect();
        out.sort();
        out.dedup();
        Ok(out)
    }

    /// Atomically claim matching enabled+untriggered alerts for an instrument at the given price.
    /// Returns claimed alerts (each claimed only once).
    pub async fn claim_triggered_for_price(
        db: &DatabaseConnection,
        instrument: &str,
        current_price: Decimal,
    ) -> Result<Vec<price_alert::Model>, AppError> {
        if current_price <= Decimal::ZERO {
            return Ok(vec![]);
        }

        // Find candidates (enabled, untriggered, same instrument). Then claim atomically per-row.
        let candidates = price_alert::Entity::find()
            .filter(price_alert::Column::Instrument.eq(instrument))
            .filter(price_alert::Column::Enable.eq(true))
            .filter(price_alert::Column::TriggeredAt.is_null())
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        let mut claimed = Vec::new();
        let now = Utc::now();

        for candidate in candidates {
            let condition = match PriceAlertCondition::parse(&candidate.condition) {
                Some(c) => c,
                None => continue,
            };
            let matched = match condition {
                PriceAlertCondition::PriceRisesAbove => current_price >= candidate.target_price,
                PriceAlertCondition::PriceFallsBelow => current_price <= candidate.target_price,
            };
            if !matched {
                continue;
            }

            // Atomic claim: only update if still enabled and untriggered.
            let txn = db
                .begin()
                .await
                .map_err(|e| AppError::internal(format!("db error: {e}")))?;

            let res = price_alert::Entity::update_many()
                .col_expr(
                    price_alert::Column::Enable,
                    sea_orm::sea_query::Expr::value(false),
                )
                .col_expr(
                    price_alert::Column::TriggeredAt,
                    sea_orm::sea_query::Expr::value(now),
                )
                .col_expr(
                    price_alert::Column::UpdatedAt,
                    sea_orm::sea_query::Expr::value(now),
                )
                .filter(price_alert::Column::Id.eq(candidate.id))
                .filter(price_alert::Column::Enable.eq(true))
                .filter(price_alert::Column::TriggeredAt.is_null())
                .exec(&txn)
                .await
                .map_err(|e| AppError::internal(format!("db error: {e}")))?;

            if res.rows_affected == 1 {
                txn.commit()
                    .await
                    .map_err(|e| AppError::internal(format!("db error: {e}")))?;
                // Return a model reflecting the triggered state.
                let mut model = candidate;
                model.enable = false;
                model.triggered_at = Some(now);
                model.updated_at = now;
                claimed.push(model);
            } else {
                // Someone else claimed/changed it; rollback no-op tx.
                let _ = txn.rollback().await;
            }
        }

        Ok(claimed)
    }
}

pub fn normalize_instrument(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request("`instrument` is required"));
    }
    if trimmed.len() > 64 {
        return Err(AppError::bad_request("`instrument` is too long"));
    }
    Ok(trimmed.to_uppercase())
}

fn validate_target_price(value: Decimal) -> Result<(), AppError> {
    if value.scale() > MAX_SCALE {
        return Err(AppError::bad_request(format!(
            "`target_price` cannot have more than {MAX_SCALE} decimal places"
        )));
    }
    if value <= Decimal::ZERO {
        return Err(AppError::bad_request(
            "`target_price` must be greater than 0",
        ));
    }
    Ok(())
}

fn to_response(model: &price_alert::Model) -> Result<PriceAlertResponse, AppError> {
    let condition = PriceAlertCondition::parse(&model.condition)
        .ok_or_else(|| AppError::internal("Stored price alert condition is invalid"))?;

    Ok(PriceAlertResponse {
        id: model.id,
        instrument: model.instrument.clone(),
        target_price: model.target_price,
        condition,
        enable: model.enable,
        triggered_at: model.triggered_at,
        created_at: model.created_at,
        updated_at: model.updated_at,
    })
}
