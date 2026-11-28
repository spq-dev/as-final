use axum::{
    Router,
    routing::{get, post},
};
use rutas::AppState;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use std::time::Duration;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

mod db;
mod errores;
mod graphql;
mod middleware;
mod modelos;
mod rutas;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info,sqlx=warn".into()),
        )
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://data/micro-a.db".to_string());
    let pool = conectar(&database_url).await?;
    db::migrar(&pool).await?;

    let catalogo_url = std::env::var("CATALOGO_GRAPHQL_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:8082/graphql".to_string());
    let cliente = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;

    let estado = AppState {
        pool,
        catalogo_url: catalogo_url.clone(),
        cliente,
    };

    let app = Router::new()
        .route("/salud", get(rutas::salud))
        .route("/api/prestamos", get(rutas::listar).post(rutas::crear))
        .route("/api/prestamos/{id}", get(rutas::obtener))
        .route("/api/prestamos/{id}/devolucion", post(rutas::devolver))
        .layer(axum::middleware::from_fn(middleware::json_utf8))
        .with_state(estado)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let puerto = std::env::var("PORT").unwrap_or_else(|_| "8081".to_string());
    let addr = format!("0.0.0.0:{puerto}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    tracing::info!("Micro A (Préstamos) REST en http://127.0.0.1:{puerto}/api/prestamos");
    tracing::info!("GraphQL del catálogo: {catalogo_url}");
    tracing::info!("Base de datos: {database_url}");

    axum::serve(listener, app).await?;
    Ok(())
}

async fn conectar(url: &str) -> anyhow::Result<SqlitePool> {
    crear_directorio(url)?;
    let options = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    Ok(pool)
}

fn crear_directorio(url: &str) -> anyhow::Result<()> {
    if let Some(path) = url.strip_prefix("sqlite://") {
        let path = path.split('?').next().unwrap_or(path);
        if let Some(parent) = std::path::Path::new(path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}
