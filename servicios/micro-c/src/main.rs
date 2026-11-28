use biblioteca_proto::biblioteca::socios_service_server::SociosServiceServer;
use servicio::SociosGrpc;
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::net::SocketAddr;
use std::str::FromStr;
use tonic::transport::Server;

mod db;
mod servicio;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,sqlx=warn".into()),
        )
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://data/micro-c.db".to_string());
    let pool = conectar(&database_url).await?;
    db::migrar_y_sembrar(&pool).await?;

    let addr: SocketAddr = std::env::var("GRPC_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:50051".to_string())
        .parse()?;

    tracing::info!("Micro C (Socios) escuchando gRPC en http://{addr}");
    tracing::info!("Base de datos: {database_url}");

    Server::builder()
        .add_service(SociosServiceServer::new(SociosGrpc::new(pool)))
        .serve(addr)
        .await?;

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
