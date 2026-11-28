use biblioteca_proto::biblioteca::{
    AutorizarPrestamoReply, AutorizarPrestamoRequest, GetSocioRequest, OperacionReply,
    RegistrarDevolucionRequest, Socio, SocioReply, socios_service_server::SociosService,
};
use sqlx::SqlitePool;
use tonic::{Request, Response, Status};

#[derive(Clone)]
pub struct SociosGrpc {
    pool: SqlitePool,
}

impl SociosGrpc {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct SocioDb {
    id: i64,
    nombre: String,
    email: String,
    activo: i64,
    prestamos_activos: i64,
    max_prestamos: i64,
}

impl From<SocioDb> for Socio {
    fn from(s: SocioDb) -> Self {
        Self {
            id: s.id,
            nombre: s.nombre,
            email: s.email,
            activo: s.activo != 0,
            prestamos_activos: s.prestamos_activos as i32,
            max_prestamos: s.max_prestamos as i32,
        }
    }
}

fn error_interno(e: sqlx::Error) -> Status {
    tracing::error!("Error de base de datos en Micro C: {e}");
    Status::internal("Error interno en el servicio de socios")
}

#[tonic::async_trait]
impl SociosService for SociosGrpc {
    async fn get_socio(
        &self,
        request: Request<GetSocioRequest>,
    ) -> Result<Response<SocioReply>, Status> {
        let id = request.into_inner().id;
        tracing::info!("gRPC GetSocio id={id}");

        let socio = sqlx::query_as::<_, SocioDb>(
            "SELECT id, nombre, email, activo, prestamos_activos, max_prestamos \
             FROM socios WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(error_interno)?;

        Ok(Response::new(SocioReply {
            encontrado: socio.is_some(),
            socio: socio.map(Into::into),
        }))
    }

    async fn autorizar_prestamo(
        &self,
        request: Request<AutorizarPrestamoRequest>,
    ) -> Result<Response<AutorizarPrestamoReply>, Status> {
        let socio_id = request.into_inner().socio_id;
        tracing::info!("gRPC AutorizarPrestamo socio_id={socio_id}");

        let mut tx = self.pool.begin().await.map_err(error_interno)?;

        let socio = sqlx::query_as::<_, SocioDb>(
            "SELECT id, nombre, email, activo, prestamos_activos, max_prestamos \
             FROM socios WHERE id = ?",
        )
        .bind(socio_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(error_interno)?;

        let Some(mut socio) = socio else {
            return Ok(Response::new(AutorizarPrestamoReply {
                aprobado: false,
                mensaje: format!("El socio {socio_id} no existe"),
                socio: None,
            }));
        };

        if socio.activo == 0 {
            return Ok(Response::new(AutorizarPrestamoReply {
                aprobado: false,
                mensaje: format!("El socio {} está inactivo", socio.nombre),
                socio: Some(socio.into()),
            }));
        }

        if socio.prestamos_activos >= socio.max_prestamos {
            return Ok(Response::new(AutorizarPrestamoReply {
                aprobado: false,
                mensaje: format!(
                    "El socio {} alcanzó su límite de {} préstamo(s) activo(s)",
                    socio.nombre, socio.max_prestamos
                ),
                socio: Some(socio.into()),
            }));
        }

        let update = sqlx::query(
            "UPDATE socios SET prestamos_activos = prestamos_activos + 1 \
             WHERE id = ? AND activo = 1 AND prestamos_activos < max_prestamos",
        )
        .bind(socio_id)
        .execute(&mut *tx)
        .await
        .map_err(error_interno)?;

        if update.rows_affected() != 1 {
            return Ok(Response::new(AutorizarPrestamoReply {
                aprobado: false,
                mensaje: "No fue posible autorizar el préstamo".to_string(),
                socio: None,
            }));
        }

        socio.prestamos_activos += 1;
        let nombre = socio.nombre.clone();
        let activos = socio.prestamos_activos;
        let maximo = socio.max_prestamos;
        tx.commit().await.map_err(error_interno)?;

        tracing::info!(
            "Préstamo autorizado para socio_id={socio_id} ({nombre}): {activos}/{maximo}"
        );

        Ok(Response::new(AutorizarPrestamoReply {
            aprobado: true,
            mensaje: format!("Préstamo autorizado para {nombre} ({activos}/{maximo} activos)"),
            socio: Some(socio.into()),
        }))
    }

    async fn registrar_devolucion(
        &self,
        request: Request<RegistrarDevolucionRequest>,
    ) -> Result<Response<OperacionReply>, Status> {
        let socio_id = request.into_inner().socio_id;
        tracing::info!("gRPC RegistrarDevolucion socio_id={socio_id}");

        let update = sqlx::query(
            "UPDATE socios SET prestamos_activos = \
             CASE WHEN prestamos_activos > 0 THEN prestamos_activos - 1 ELSE 0 END \
             WHERE id = ?",
        )
        .bind(socio_id)
        .execute(&self.pool)
        .await
        .map_err(error_interno)?;

        let (ok, mensaje) = if update.rows_affected() == 1 {
            (
                true,
                format!("Devolución registrada para el socio {socio_id}"),
            )
        } else {
            (false, format!("El socio {socio_id} no existe"))
        };

        Ok(Response::new(OperacionReply { ok, mensaje }))
    }
}
