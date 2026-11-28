use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::{Duration, Utc};
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::{db, errores::ApiError, graphql, modelos::NuevoPrestamo, modelos::Prestamo};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub catalogo_url: String,
    pub cliente: reqwest::Client,
}

pub async fn salud() -> &'static str {
    "Micro A (Préstamos) OK"
}

pub async fn crear(
    State(estado): State<AppState>,
    Json(cuerpo): Json<NuevoPrestamo>,
) -> Result<(StatusCode, Json<Prestamo>), ApiError> {
    if cuerpo.libro_id <= 0 || cuerpo.socio_id <= 0 {
        return Err(ApiError::bad_request(
            "libro_id y socio_id deben ser enteros positivos",
        ));
    }

    tracing::info!(
        "POST /api/prestamos libro_id={} socio_id={} → GraphQL Micro B",
        cuerpo.libro_id,
        cuerpo.socio_id
    );

    let resultado = graphql::prestar(
        &estado.cliente,
        &estado.catalogo_url,
        cuerpo.libro_id,
        cuerpo.socio_id,
    )
    .await
    .map_err(|e| ApiError::upstream(e.to_string()))?;

    if !resultado.ok {
        return Err(ApiError::conflict(resultado.mensaje));
    }

    let libro = resultado
        .libro
        .ok_or_else(|| ApiError::upstream("El catálogo no devolvió el libro"))?;
    let socio = resultado
        .socio
        .ok_or_else(|| ApiError::upstream("El catálogo no devolvió el socio"))?;

    if libro.id != cuerpo.libro_id || socio.id != cuerpo.socio_id {
        return Err(ApiError::upstream(
            "El catálogo devolvió un libro o socio distinto al solicitado",
        ));
    }

    let ahora = Utc::now();
    let prestamo = Prestamo {
        id: Uuid::new_v4().to_string(),
        libro_id: cuerpo.libro_id,
        socio_id: cuerpo.socio_id,
        libro_titulo: libro.titulo,
        socio_nombre: socio.nombre,
        estado: "ACTIVO".to_string(),
        fecha_prestamo: ahora.to_rfc3339(),
        fecha_vencimiento: (ahora + Duration::days(14)).to_rfc3339(),
        fecha_devolucion: None,
    };

    if let Err(error) = db::insertar(&estado.pool, &prestamo).await {
        tracing::error!("No se pudo guardar el préstamo en BD A: {error}");
        // Saga: si falla la persistencia local, se libera stock y contador.
        if let Err(compensacion) = graphql::devolver(
            &estado.cliente,
            &estado.catalogo_url,
            cuerpo.libro_id,
            cuerpo.socio_id,
        )
        .await
        {
            tracing::error!("Falló la compensación del préstamo: {compensacion}");
        }
        return Err(ApiError::interno(error));
    }

    tracing::info!(
        "Préstamo {} guardado en BD A (libro '{}', socio '{}')",
        prestamo.id,
        prestamo.libro_titulo,
        prestamo.socio_nombre
    );

    Ok((StatusCode::CREATED, Json(prestamo)))
}

pub async fn listar(State(estado): State<AppState>) -> Result<Json<Vec<Prestamo>>, ApiError> {
    let prestamos = db::listar(&estado.pool).await.map_err(ApiError::interno)?;
    Ok(Json(prestamos))
}

pub async fn obtener(
    State(estado): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Prestamo>, ApiError> {
    let prestamo = db::obtener(&estado.pool, &id)
        .await
        .map_err(ApiError::interno)?
        .ok_or_else(|| ApiError::not_found(format!("No existe el préstamo {id}")))?;
    Ok(Json(prestamo))
}

pub async fn devolver(
    State(estado): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Prestamo>, ApiError> {
    let mut prestamo = db::obtener(&estado.pool, &id)
        .await
        .map_err(ApiError::interno)?
        .ok_or_else(|| ApiError::not_found(format!("No existe el préstamo {id}")))?;

    if prestamo.estado == "DEVUELTO" {
        return Err(ApiError::conflict("El préstamo ya fue devuelto"));
    }

    tracing::info!(
        "POST /api/prestamos/{id}/devolucion → GraphQL Micro B (libro={}, socio={})",
        prestamo.libro_id,
        prestamo.socio_id
    );

    let resultado = graphql::devolver(
        &estado.cliente,
        &estado.catalogo_url,
        prestamo.libro_id,
        prestamo.socio_id,
    )
    .await
    .map_err(|e| ApiError::upstream(e.to_string()))?;

    if !resultado.ok {
        return Err(ApiError::conflict(resultado.mensaje));
    }

    let fecha = Utc::now().to_rfc3339();
    let actualizado = db::marcar_devuelto(&estado.pool, &id, &fecha)
        .await
        .map_err(ApiError::interno)?;

    if !actualizado {
        return Err(ApiError::conflict(
            "El préstamo cambió de estado mientras se procesaba la devolución",
        ));
    }

    prestamo.estado = "DEVUELTO".to_string();
    prestamo.fecha_devolucion = Some(fecha);

    tracing::info!("Devolución del préstamo {id} guardada en BD A");
    Ok(Json(prestamo))
}
