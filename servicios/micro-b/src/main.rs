use async_graphql::{EmptySubscription, Schema};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::{
    Router,
    extract::Extension,
    response::{Html, IntoResponse},
    routing::{get, post},
};
use esquema::{AppCtx, Esquema, MutationRoot, QueryRoot};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

mod db;
mod esquema;
mod middleware;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info,sqlx=warn".into()),
        )
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://data/micro-b.db".to_string());
    let pool = conectar(&database_url).await?;
    db::migrar_y_sembrar(&pool).await?;

    let socios_url =
        std::env::var("SOCIOS_GRPC_URL").unwrap_or_else(|_| "http://127.0.0.1:50051".to_string());
    let channel = tonic::transport::Endpoint::from_shared(socios_url.clone())?.connect_lazy();

    let schema = Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .data(AppCtx {
            pool,
            socios: channel,
        })
        .finish();

    let app = Router::new()
        .route("/graphql", post(graphql_handler))
        .route("/graphiql", get(graphiql))
        .route("/salud", get(salud))
        .layer(axum::middleware::from_fn(middleware::json_utf8))
        .layer(Extension(schema))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());

    let puerto = std::env::var("PORT").unwrap_or_else(|_| "8082".to_string());
    let addr = format!("0.0.0.0:{puerto}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    tracing::info!("Micro B (Catálogo) GraphQL en http://127.0.0.1:{puerto}/graphql");
    tracing::info!("GraphiQL en http://127.0.0.1:{puerto}/graphiql");
    tracing::info!("Cliente gRPC de socios apuntando a {socios_url}");
    tracing::info!("Base de datos: {database_url}");

    axum::serve(listener, app).await?;
    Ok(())
}

async fn graphql_handler(schema: Extension<Esquema>, req: GraphQLRequest) -> GraphQLResponse {
    schema.execute(req.into_inner()).await.into()
}

async fn graphiql() -> impl IntoResponse {
    Html(
        async_graphql::http::GraphiQLSource::build()
            .endpoint("/graphql")
            .title("Micro B - Catálogo de la biblioteca")
            .finish(),
    )
}

async fn salud() -> impl IntoResponse {
    Html("Micro B (Catálogo) OK")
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
