use sea_orm_migration::{prelude::*, schema::*};

use crate::entities::{message, user};

#[derive(DeriveMigrationName)]
pub struct Migration;
const FK_MESSAGE_USER: &str = "FK_message_user";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let mut fk = ForeignKey::create()
            .name(FK_MESSAGE_USER)
            .from(message::Entity, message::Column::UserId)
            .to(user::Entity, message::Column::Id)
            .on_delete(ForeignKeyAction::Cascade)
            .on_update(ForeignKeyAction::Cascade)
            .to_owned();

        manager
            .create_table(
                Table::create()
                    .table(message::Entity)
                    .if_not_exists()
                    .col(pk_auto(message::Column::Id))
                    .col(string(message::Column::UserId))
                    .foreign_key(&mut fk)
                    .col(string(message::Column::Message))
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(message::Entity).to_owned())
            .await
    }
}
