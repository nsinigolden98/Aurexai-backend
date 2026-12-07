use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(TradingJournalEntries::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(TradingJournalEntries::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(TradingJournalEntries::UserId)
                            .uuid()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(TradingJournalEntries::Instrument)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(TradingJournalEntries::Outcome)
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(TradingJournalEntries::Amount)
                            .decimal_len(18, 4)
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(TradingJournalEntries::Currency)
                            .string_len(3)
                            .not_null()
                            .default("USD"),
                    )
                    .col(ColumnDef::new(TradingJournalEntries::Note).text().null())
                    .col(
                        ColumnDef::new(TradingJournalEntries::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("fk_trading_journal_entries_user_id")
                            .from(TradingJournalEntries::Table, TradingJournalEntries::UserId)
                            .to(Users::Table, Users::Id)
                            .on_delete(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_trading_journal_entries_user_id_created_at")
                    .table(TradingJournalEntries::Table)
                    .col(TradingJournalEntries::UserId)
                    .col(TradingJournalEntries::CreatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(TradingJournalEntries::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum TradingJournalEntries {
    Table,
    Id,
    UserId,
    Instrument,
    Outcome,
    Amount,
    Currency,
    Note,
    CreatedAt,
}

#[derive(DeriveIden)]
enum Users {
    Table,
    Id,
}
