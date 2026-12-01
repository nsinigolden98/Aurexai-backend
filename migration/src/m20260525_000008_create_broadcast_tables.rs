use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Broadcasts::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Broadcasts::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Broadcasts::CreatedBy).uuid().not_null())
                    .col(ColumnDef::new(Broadcasts::Title).string().not_null())
                    .col(ColumnDef::new(Broadcasts::Message).text().not_null())
                    .col(ColumnDef::new(Broadcasts::EmailSubject).string().null())
                    .col(ColumnDef::new(Broadcasts::CtaLink).string().null())
                    .col(
                        ColumnDef::new(Broadcasts::SendEmail)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::SendNotification)
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::Status)
                            .string()
                            .not_null()
                            .default("queued"),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::RecipientCount)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::EmailSentCount)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::NotificationSentCount)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::FailedCount)
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::StartedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Broadcasts::CompletedAt)
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_broadcasts_created_by")
                            .from(Broadcasts::Table, Broadcasts::CreatedBy)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_table(
                Table::create()
                    .table(BroadcastDeliveries::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(BroadcastDeliveries::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(BroadcastDeliveries::BroadcastId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BroadcastDeliveries::UserId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(BroadcastDeliveries::EmailStatus)
                            .string()
                            .not_null()
                            .default("pending"),
                    )
                    .col(
                        ColumnDef::new(BroadcastDeliveries::NotificationStatus)
                            .string()
                            .not_null()
                            .default("pending"),
                    )
                    .col(ColumnDef::new(BroadcastDeliveries::Error).text().null())
                    .col(
                        ColumnDef::new(BroadcastDeliveries::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_broadcast_deliveries_broadcast_id")
                            .from(BroadcastDeliveries::Table, BroadcastDeliveries::BroadcastId)
                            .to(Broadcasts::Table, Broadcasts::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_broadcast_deliveries_user_id")
                            .from(BroadcastDeliveries::Table, BroadcastDeliveries::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_broadcast_deliveries_broadcast_id")
                    .table(BroadcastDeliveries::Table)
                    .col(BroadcastDeliveries::BroadcastId)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_broadcast_deliveries_user_id")
                    .table(BroadcastDeliveries::Table)
                    .col(BroadcastDeliveries::UserId)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(BroadcastDeliveries::Table).to_owned())
            .await?;
        manager
            .drop_table(Table::drop().table(Broadcasts::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum Broadcasts {
    Table,
    Id,
    CreatedBy,
    Title,
    Message,
    EmailSubject,
    CtaLink,
    SendEmail,
    SendNotification,
    Status,
    RecipientCount,
    EmailSentCount,
    NotificationSentCount,
    FailedCount,
    CreatedAt,
    StartedAt,
    CompletedAt,
}

#[derive(DeriveIden)]
enum BroadcastDeliveries {
    Table,
    Id,
    BroadcastId,
    UserId,
    EmailStatus,
    NotificationStatus,
    Error,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
