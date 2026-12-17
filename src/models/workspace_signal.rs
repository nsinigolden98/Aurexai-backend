use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sea_orm::entity::prelude::*;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "workspace_signals")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub user_id: Uuid,
    pub pair: String,
    pub direction: String,
    pub timeframe: String,
    #[sea_orm(column_type = "Decimal(Some((18, 8)))")]
    pub entry: Decimal,
    #[sea_orm(column_type = "Decimal(Some((18, 8)))")]
    pub stop_loss: Decimal,
    #[sea_orm(column_type = "JsonBinary")]
    pub take_profits: Value,
    pub confidence: i32,
    pub strategy: String,
    #[sea_orm(column_type = "Text")]
    pub rationale: String,
    pub status: String,
    pub risk_reward: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
