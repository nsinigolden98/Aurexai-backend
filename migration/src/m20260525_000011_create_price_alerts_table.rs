use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(PriceAlerts::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(PriceAlerts::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(PriceAlerts::UserId).uuid().not_null())
                    .col(ColumnDef::new(PriceAlerts::Instrument).string().not_null())
                    .col(
                        ColumnDef::new(PriceAlerts::TargetPrice)
                            .decimal_len(18, 8)
                            .not_null(),
                    )
                    .col(ColumnDef::new(PriceAlerts::Condition).string().not_null())
                    .col(ColumnDef::new(PriceAlerts::Enable).boolean().not_null())
                    .col(
                        ColumnDef::new(PriceAlerts::TriggeredAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(PriceAlerts::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(PriceAlerts::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_price_alerts_user_id")
                            .from(PriceAlerts::Table, PriceAlerts::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_price_alerts_user_id_created_at")
                    .table(PriceAlerts::Table)
                    .col(PriceAlerts::UserId)
                    .col(PriceAlerts::CreatedAt)
                    .to_owned(),
            )
            .await?;

        // Partial-ish index for active alerts (helps worker scan). SeaORM index builder
        // doesn't support partial indexes portably; use raw SQL.
        manager
            .get_connection()
            .execute_unprepared(
                "CREATE INDEX IF NOT EXISTS idx_price_alerts_active_instrument ON price_alerts (instrument) WHERE enable = true AND triggered_at IS NULL;",
            )
            .await?;

        // Enforce allowed condition values.
        manager
            .get_connection()
            .execute_unprepared(
                "ALTER TABLE price_alerts ADD CONSTRAINT chk_price_alerts_condition CHECK (condition IN ('price-rises-above', 'price-falls-below'));",
            )
            .await?;

        // Enforce positive target price.
        manager
            .get_connection()
            .execute_unprepared(
                "ALTER TABLE price_alerts ADD CONSTRAINT chk_price_alerts_target_price_positive CHECK (target_price > 0);",
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP INDEX IF EXISTS idx_price_alerts_active_instrument;")
            .await?;
        manager
            .drop_table(Table::drop().table(PriceAlerts::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum PriceAlerts {
    Table,
    Id,
    UserId,
    Instrument,
    TargetPrice,
    Condition,
    Enable,
    TriggeredAt,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
