use sea_orm_migration::{prelude::*, schema::*};

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(WorkspaceSignals::Table)
                    .if_not_exists()
                    .col(pk_uuid(WorkspaceSignals::Id))
                    .col(uuid(WorkspaceSignals::UserId).not_null())
                    .col(string(WorkspaceSignals::Pair).not_null())
                    .col(string(WorkspaceSignals::Direction).not_null())
                    .col(string(WorkspaceSignals::Timeframe).not_null())
                    .col(decimal_len(WorkspaceSignals::Entry, 18, 8).not_null())
                    .col(decimal_len(WorkspaceSignals::StopLoss, 18, 8).not_null())
                    .col(json_binary(WorkspaceSignals::TakeProfits).not_null())
                    .col(integer(WorkspaceSignals::Confidence).not_null())
                    .col(string(WorkspaceSignals::Strategy).not_null())
                    .col(text(WorkspaceSignals::Rationale).not_null())
                    .col(string(WorkspaceSignals::Status).not_null())
                    .col(string(WorkspaceSignals::RiskReward).not_null())
                    .col(timestamp_with_time_zone(WorkspaceSignals::CreatedAt).not_null())
                    .col(timestamp_with_time_zone(WorkspaceSignals::UpdatedAt).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_workspace_signals_user_id")
                            .from(WorkspaceSignals::Table, WorkspaceSignals::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(WorkspaceStrategies::Table)
                    .if_not_exists()
                    .col(pk_uuid(WorkspaceStrategies::Id))
                    .col(uuid(WorkspaceStrategies::UserId).not_null())
                    .col(string(WorkspaceStrategies::Name).not_null())
                    .col(text(WorkspaceStrategies::Description).not_null())
                    .col(string(WorkspaceStrategies::Category).not_null())
                    .col(boolean(WorkspaceStrategies::Enabled).not_null())
                    .col(timestamp_with_time_zone(WorkspaceStrategies::CreatedAt).not_null())
                    .col(timestamp_with_time_zone(WorkspaceStrategies::UpdatedAt).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_workspace_strategies_user_id")
                            .from(WorkspaceStrategies::Table, WorkspaceStrategies::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(WorkspaceAutomation::Table)
                    .if_not_exists()
                    .col(pk_uuid(WorkspaceAutomation::Id))
                    .col(uuid(WorkspaceAutomation::UserId).not_null().unique_key())
                    .col(boolean(WorkspaceAutomation::Enabled).not_null())
                    .col(string(WorkspaceAutomation::RunTime).not_null())
                    .col(string(WorkspaceAutomation::Timezone).not_null())
                    .col(string(WorkspaceAutomation::Frequency).not_null())
                    .col(string(WorkspaceAutomation::Mode).not_null())
                    .col(timestamp_with_time_zone(WorkspaceAutomation::CreatedAt).not_null())
                    .col(timestamp_with_time_zone(WorkspaceAutomation::UpdatedAt).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_workspace_automation_user_id")
                            .from(WorkspaceAutomation::Table, WorkspaceAutomation::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(WorkspaceWatchlist::Table)
                    .if_not_exists()
                    .col(pk_uuid(WorkspaceWatchlist::Id))
                    .col(uuid(WorkspaceWatchlist::UserId).not_null())
                    .col(string(WorkspaceWatchlist::Symbol).not_null())
                    .col(timestamp_with_time_zone(WorkspaceWatchlist::CreatedAt).not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_workspace_watchlist_user_id")
                            .from(WorkspaceWatchlist::Table, WorkspaceWatchlist::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_workspace_watchlist_user_symbol")
                    .table(WorkspaceWatchlist::Table)
                    .col(WorkspaceWatchlist::UserId)
                    .col(WorkspaceWatchlist::Symbol)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(WorkspaceWatchlist::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(WorkspaceAutomation::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(WorkspaceStrategies::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(WorkspaceSignals::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}

#[derive(DeriveIden)]
enum WorkspaceSignals {
    Table,
    Id,
    UserId,
    Pair,
    Direction,
    Timeframe,
    Entry,
    StopLoss,
    TakeProfits,
    Confidence,
    Strategy,
    Rationale,
    Status,
    RiskReward,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum WorkspaceStrategies {
    Table,
    Id,
    UserId,
    Name,
    Description,
    Category,
    Enabled,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum WorkspaceAutomation {
    Table,
    Id,
    UserId,
    Enabled,
    RunTime,
    Timezone,
    Frequency,
    Mode,
    CreatedAt,
    UpdatedAt,
}

#[derive(DeriveIden)]
enum WorkspaceWatchlist {
    Table,
    Id,
    UserId,
    Symbol,
    CreatedAt,
}
