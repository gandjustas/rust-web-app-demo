use sea_orm_migration::{prelude::*, schema::*};

use crate::entities::user;

#[derive(DeriveMigrationName)]
pub struct Migration;

const IDX_USER_EMAIL: &str = "idx-user-email";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(user::Entity)
                    .if_not_exists()
                    .col(pk_auto(user::Column::Id))
                    .col(string(user::Column::Name).char_len(64).not_null())
                    .col(string(user::Column::Email).char_len(64).not_null())
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name(IDX_USER_EMAIL)
                    .table(user::Entity)
                    .col(user::Column::Email)
                    .unique()
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // Replace the sample below with your own migration scripts
        manager
            .drop_index(
                Index::drop()
                    .name(IDX_USER_EMAIL)
                    .table(user::Entity)
                    .to_owned(),
            )
            .await?;
        manager
            .drop_table(Table::drop().table(user::Entity).to_owned())
            .await
    }
}
