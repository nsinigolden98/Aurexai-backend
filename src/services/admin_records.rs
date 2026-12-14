use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, Set,
};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{error::AppError, models::admin_record};

pub struct AdminRecordService;

impl AdminRecordService {
    pub async fn list(db: &DatabaseConnection, module: &str) -> Result<Vec<Value>, AppError> {
        let rows = admin_record::Entity::find()
            .filter(admin_record::Column::Module.eq(module))
            .order_by_desc(admin_record::Column::CreatedAt)
            .all(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        rows.iter().map(with_id).collect()
    }

    pub async fn get(db: &DatabaseConnection, module: &str, id: Uuid) -> Result<Value, AppError> {
        let row = find_one(db, module, id).await?;
        with_id(&row)
    }

    pub async fn create(
        db: &DatabaseConnection,
        module: &str,
        payload: Value,
    ) -> Result<Value, AppError> {
        let mut data = require_object(payload)?;
        data.remove("id");
        data.remove("created_at");
        data.remove("updated_at");

        let now = Utc::now();
        let model = admin_record::ActiveModel {
            id: Set(Uuid::new_v4()),
            module: Set(module.to_string()),
            data: Set(Value::Object(data)),
            created_at: Set(now),
            updated_at: Set(now),
        }
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("failed to create admin record: {e}")))?;

        with_id(&model)
    }

    pub async fn update(
        db: &DatabaseConnection,
        module: &str,
        id: Uuid,
        payload: Value,
    ) -> Result<Value, AppError> {
        let row = find_one(db, module, id).await?;
        let mut data = row
            .data
            .as_object()
            .cloned()
            .ok_or_else(|| AppError::internal("Stored admin record data is not an object"))?;
        let patch = require_object(payload)?;
        for (key, value) in patch {
            if key != "id" && key != "created_at" && key != "updated_at" {
                data.insert(key, value);
            }
        }

        let mut active: admin_record::ActiveModel = row.into();
        active.data = Set(Value::Object(data));
        active.updated_at = Set(Utc::now());
        let updated = active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("failed to update admin record: {e}")))?;

        with_id(&updated)
    }

    pub async fn delete(db: &DatabaseConnection, module: &str, id: Uuid) -> Result<(), AppError> {
        let result = admin_record::Entity::delete_many()
            .filter(admin_record::Column::Id.eq(id))
            .filter(admin_record::Column::Module.eq(module))
            .exec(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        if result.rows_affected == 0 {
            return Err(AppError::not_found("Record not found"));
        }
        Ok(())
    }

    pub async fn get_singleton(db: &DatabaseConnection, module: &str) -> Result<Value, AppError> {
        let row = admin_record::Entity::find()
            .filter(admin_record::Column::Module.eq(module))
            .order_by_desc(admin_record::Column::CreatedAt)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        match row {
            Some(row) => with_id(&row),
            None => Ok(json!({})),
        }
    }

    pub async fn upsert_singleton(
        db: &DatabaseConnection,
        module: &str,
        payload: Value,
    ) -> Result<Value, AppError> {
        let patch = require_object(payload)?;
        let existing = admin_record::Entity::find()
            .filter(admin_record::Column::Module.eq(module))
            .order_by_desc(admin_record::Column::CreatedAt)
            .one(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;

        match existing {
            Some(row) => {
                let mut data = row.data.as_object().cloned().unwrap_or_default();
                for (key, value) in patch {
                    if key != "id" {
                        data.insert(key, value);
                    }
                }
                let mut active: admin_record::ActiveModel = row.into();
                active.data = Set(Value::Object(data));
                active.updated_at = Set(Utc::now());
                let updated = active.update(db).await.map_err(|e| {
                    AppError::internal(format!("failed to update admin record: {e}"))
                })?;
                with_id(&updated)
            }
            None => Self::create(db, module, Value::Object(patch)).await,
        }
    }

    pub async fn count(db: &DatabaseConnection, module: &str) -> Result<u64, AppError> {
        admin_record::Entity::find()
            .filter(admin_record::Column::Module.eq(module))
            .count(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))
    }
}

async fn find_one(
    db: &DatabaseConnection,
    module: &str,
    id: Uuid,
) -> Result<admin_record::Model, AppError> {
    admin_record::Entity::find()
        .filter(admin_record::Column::Id.eq(id))
        .filter(admin_record::Column::Module.eq(module))
        .one(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?
        .ok_or_else(|| AppError::not_found("Record not found"))
}

fn require_object(payload: Value) -> Result<Map<String, Value>, AppError> {
    payload
        .as_object()
        .cloned()
        .ok_or_else(|| AppError::bad_request("Request body must be a JSON object"))
}

fn with_id(model: &admin_record::Model) -> Result<Value, AppError> {
    let mut data = model
        .data
        .as_object()
        .cloned()
        .ok_or_else(|| AppError::internal("Stored admin record data is not an object"))?;
    data.insert("id".to_string(), json!(model.id.to_string()));
    data.insert(
        "created_at".to_string(),
        json!(model.created_at.to_rfc3339()),
    );
    data.insert(
        "updated_at".to_string(),
        json!(model.updated_at.to_rfc3339()),
    );
    Ok(Value::Object(data))
}
