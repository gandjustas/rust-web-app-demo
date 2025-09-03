mod app;
mod entities;
mod migrations;

use std::net::{Ipv4Addr, SocketAddr};

use axum::{Router, routing::get};
use clap::{Parser, arg, command};
use sea_orm::Database;
use tower_http::services::ServeDir;

use migrations::{Migrator, MigratorTrait};

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Config {
    #[arg(short, long, env("APP_IPADDR"), default_value = "0.0.0.0")]
    pub ipaddr: Ipv4Addr,

    #[arg(short, long, env("APP_PORT"), default_value_t = 80)]
    pub port: u16,

    #[arg(short, long, env("APP_WWWROOT"), default_value = "public")]
    pub wwwroot: String,

    #[arg(short, long, env("SIGNING_KEY"))]
    pub signing_key: Option<String>,

    #[arg(short, long, env("DATABASE"), default_value = "sqlite::memory:")]
    pub database_url: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();

    let config = Config::parse();
    tracing::debug!("{:?}", config);

    let db = Database::connect(config.database_url).await?;
    Migrator::up(&db, None).await?;

    // build our application with a single route
    let app = Router::new()
        .fallback_service(ServeDir::new(config.wwwroot))
        .route("/health", get(async || "Healthy"))
        .merge(app::app(config.signing_key, db))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .layer(tower_http::catch_panic::CatchPanicLayer::new());

    // run our app with hyper, listening globally on port 3000
    let addr = SocketAddr::from((config.ipaddr, config.port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::debug!("Listening on http://{}", listener.local_addr()?);
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}
