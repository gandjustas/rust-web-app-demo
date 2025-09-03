use std::net::SocketAddr;

use axum::{
    Json, Router,
    extract::{
        ConnectInfo, FromRef, State,
        ws::{self, WebSocket, WebSocketUpgrade},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{any, get, post},
};
use axum_extra::extract::{
    PrivateCookieJar,
    cookie::{Cookie, Key, SameSite},
};
use sea_orm::{
    ActiveValue, DatabaseConnection, EntityTrait, FromQueryResult, JoinType, QuerySelect,
    prelude::*, sea_query,
};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast::Sender;

use crate::entities::*;

#[derive(Clone, Deserialize)]
pub struct LoginData {
    name: String,
    email: String,
}

#[derive(Clone, Serialize, Deserialize, FromQueryResult)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    user: u32,
    name: String,
    message: String,
    is_sender: bool,
}

#[derive(Clone, FromRef)]
pub struct AppState {
    tx: Sender<Message>,
    key: Key,
    db: DatabaseConnection,
}

pub fn app(signing_key: Option<String>, db: DatabaseConnection) -> Router {
    let (tx, _) = tokio::sync::broadcast::channel(16);
    let state = AppState {
        tx: tx,
        db: db,
        key: if let Some(key) = signing_key {
            Key::from(key.as_bytes())
        } else {
            Key::generate()
        },
    };

    Router::new()
        .route("/chat", any(handler))
        .route("/history", get(history_handler))
        .route("/login", post(auth_handler))
        .with_state(state)
}

pub const COOKIE_NAME: &str = "AUTH";
pub async fn history_handler(
    State(db): State<DatabaseConnection>,
    cookies: PrivateCookieJar,
) -> Response {
    if let Some(auth) = cookies.get(COOKIE_NAME)
        && let Some((id_str, _)) = auth.value().split_once(".")
        && let Ok(id) = u32::from_str_radix(id_str, 16)
    {
        let res = message::Entity::find()
            .select_only()
            .column_as(message::Column::Message, "message")
            .column_as(user::Column::Name, "name")
            .column_as(user::Column::Id, "user")
            .column_as(
                Expr::col((user::Entity, user::Column::Id)).eq(id),
                "is_sender",
            )
            .join(
                JoinType::InnerJoin,
                message::Entity::belongs_to(user::Entity)
                    .from(message::Column::UserId)
                    .to(user::Column::Id)
                    .into(),
            )
            // reuse a `Relation` from existing Entity
            .into_model::<Message>()
            .all(&db)
            .await
            .expect("Error in database query");

        Json(res).into_response()
    } else {
        (
            StatusCode::UNAUTHORIZED,
            "Please login using /login endpoint",
        )
            .into_response()
    }
}

pub async fn auth_handler(
    State(db): State<DatabaseConnection>,
    cookies: PrivateCookieJar,
    Json(login): Json<LoginData>,
) -> PrivateCookieJar {
    let user = user::ActiveModel {
        name: ActiveValue::set(login.name),
        email: ActiveValue::set(login.email),
        ..Default::default()
    };

    let inserted = user::Entity::insert(user.clone())
        .on_conflict(
            sea_query::OnConflict::column(user::Column::Email)
                .update_column(user::Column::Name)
                .to_owned(),
        )
        .exec_with_returning(&db)
        .await
        .expect("Error in database query");

    cookies.add(
        Cookie::build((COOKIE_NAME, format!("{}.{}", inserted.id, inserted.name)))
            .secure(true)
            .http_only(true)
            .same_site(SameSite::Strict)
            .expires(None)
            .build(),
    )
}

async fn handler(
    ws: WebSocketUpgrade,
    State(tx): State<Sender<Message>>,
    State(db): State<DatabaseConnection>,
    cookies: PrivateCookieJar,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
) -> Response {
    if let Some(auth) = cookies.get(COOKIE_NAME)
        && let Some((id_str, name)) = auth.value().split_once(".")
        && let Ok(id) = u32::from_str_radix(id_str, 16)
    {
        tracing::debug!("connected from {}", addr);
        let name_cloned = name.to_string();
        ws.on_upgrade(move |socket| handle_socket(socket, tx, db, id, name_cloned))
    } else {
        // Close websocket after initiating
        ws.on_upgrade(async |_socket| {})
    }
}

async fn handle_socket(
    mut ws: WebSocket,
    tx: Sender<Message>,
    db: DatabaseConnection,
    user_id: u32,
    name: String,
) {
    let mut rx = tx.subscribe();
    loop {
        tokio::select! {
            msg = ws.recv() => {
                if let Some(Ok(ws::Message::Text(msg))) = msg {
                    let text = msg.as_str().to_string();
                    let msg = Message{
                        user:user_id,
                        name:name.clone(),
                        message: text.clone(),
                        is_sender:false
                    };

                    if tx.send(msg).is_err() {
                        return; // broadcast error
                    };

                    let message = message::ActiveModel {
                        user_id: ActiveValue::set(user_id),
                        message: ActiveValue::set(text),
                        ..Default::default()
                    };

                    let _inserted = message::Entity::insert(message.clone())
                        .exec(&db)
                        .await
                        .expect("Error in database query");

                } else {
                    return; // client disconnected
                };
            },
            msg = rx.recv() => {
               if let Ok(msg) = msg {
                    let msg = Message { is_sender: user_id == msg.user, ..msg};
                    if ws.send(ws::Message::text(serde_json::to_string(&msg).unwrap())).await.is_err() {
                        return; // client disconnected
                    }
                } else {
                    return; // broadcast error
                };
            }
        }
    }
}
