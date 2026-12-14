use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(AdminRecords::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(AdminRecords::Id)
                            .uuid()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(AdminRecords::Module).string().not_null())
                    .col(ColumnDef::new(AdminRecords::Data).json_binary().not_null())
                    .col(
                        ColumnDef::new(AdminRecords::CreatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(AdminRecords::UpdatedAt)
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_admin_records_module_created_at")
                    .table(AdminRecords::Table)
                    .col(AdminRecords::Module)
                    .col(AdminRecords::CreatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(AdminRecords::Table).to_owned())
            .await
    }
}

#[derive(DeriveIden)]
enum AdminRecords {
    Table,
    Id,
    Module,
    Data,
    CreatedAt,
    UpdatedAt,
}
