use anyhow::{anyhow, bail};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;

#[derive(Debug, Deserialize)]
pub struct LibroGql {
    pub id: i64,
    pub titulo: String,
}

#[derive(Debug, Deserialize)]
pub struct SocioGql {
    pub id: i64,
    pub nombre: String,
}

#[derive(Debug, Deserialize)]
pub struct ResultadoPrestamoGql {
    pub ok: bool,
    pub mensaje: String,
    pub libro: Option<LibroGql>,
    pub socio: Option<SocioGql>,
}

#[derive(Debug, Deserialize)]
struct Sobre<T> {
    data: Option<T>,
    errors: Option<Vec<ErrorGql>>,
}

#[derive(Debug, Deserialize)]
struct ErrorGql {
    message: String,
}

#[derive(Debug, Deserialize)]
struct DatosPrestar {
    prestar: ResultadoPrestamoGql,
}

#[derive(Debug, Deserialize)]
struct DatosDevolver {
    devolver: ResultadoPrestamoGql,
}

const MUTACION_PRESTAR: &str = r#"
mutation Prestar($libroId: Int!, $socioId: Int!) {
  prestar(libroId: $libroId, socioId: $socioId) {
    ok
    mensaje
    libro { id titulo }
    socio { id nombre }
  }
}
"#;

const MUTACION_DEVOLVER: &str = r#"
mutation Devolver($libroId: Int!, $socioId: Int!) {
  devolver(libroId: $libroId, socioId: $socioId) {
    ok
    mensaje
    libro { id titulo }
    socio { id nombre }
  }
}
"#;

pub async fn prestar(
    cliente: &reqwest::Client,
    url: &str,
    libro_id: i64,
    socio_id: i64,
) -> anyhow::Result<ResultadoPrestamoGql> {
    let variables = json!({ "libroId": libro_id, "socioId": socio_id });
    let datos: DatosPrestar = ejecutar(cliente, url, MUTACION_PRESTAR, variables).await?;
    Ok(datos.prestar)
}

pub async fn devolver(
    cliente: &reqwest::Client,
    url: &str,
    libro_id: i64,
    socio_id: i64,
) -> anyhow::Result<ResultadoPrestamoGql> {
    let variables = json!({ "libroId": libro_id, "socioId": socio_id });
    let datos: DatosDevolver = ejecutar(cliente, url, MUTACION_DEVOLVER, variables).await?;
    Ok(datos.devolver)
}

async fn ejecutar<T: DeserializeOwned>(
    cliente: &reqwest::Client,
    url: &str,
    query: &str,
    variables: serde_json::Value,
) -> anyhow::Result<T> {
    let respuesta = cliente
        .post(url)
        .json(&json!({ "query": query, "variables": variables }))
        .send()
        .await
        .map_err(|e| anyhow!("No se pudo contactar el GraphQL del catálogo: {e}"))?;

    let status = respuesta.status();
    let texto = respuesta
        .text()
        .await
        .map_err(|e| anyhow!("No se pudo leer la respuesta GraphQL: {e}"))?;

    if !status.is_success() {
        bail!("GraphQL respondió HTTP {status}: {texto}");
    }

    let sobre: Sobre<T> = serde_json::from_str(&texto)
        .map_err(|e| anyhow!("Respuesta GraphQL inválida ({e}): {texto}"))?;

    if let Some(errors) = sobre.errors
        && !errors.is_empty()
    {
        let detalle = errors
            .into_iter()
            .map(|e| e.message)
            .collect::<Vec<_>>()
            .join("; ");
        bail!("GraphQL devolvió errores: {detalle}");
    }

    sobre
        .data
        .ok_or_else(|| anyhow!("La respuesta GraphQL no contiene datos"))
}
