use async_graphql::{Context, Error, Object, Result, SimpleObject};
use biblioteca_proto::biblioteca::{
    AutorizarPrestamoRequest, GetSocioRequest, RegistrarDevolucionRequest, Socio,
    socios_service_client::SociosServiceClient,
};
use sqlx::SqlitePool;
use tonic::transport::Channel;

#[derive(Clone)]
pub struct AppCtx {
    pub pool: SqlitePool,
    pub socios: Channel,
}

pub type Esquema = async_graphql::Schema<QueryRoot, MutationRoot, async_graphql::EmptySubscription>;

#[derive(Clone, Debug, SimpleObject, sqlx::FromRow)]
pub struct Libro {
    pub id: i64,
    pub titulo: String,
    pub autor: String,
    pub isbn: String,
    pub ejemplares_totales: i32,
    pub ejemplares_disponibles: i32,
}

#[derive(Clone, Debug, SimpleObject)]
pub struct SocioInfo {
    pub id: i64,
    pub nombre: String,
    pub email: String,
    pub activo: bool,
    pub prestamos_activos: i32,
    pub max_prestamos: i32,
}

impl From<Socio> for SocioInfo {
    fn from(s: Socio) -> Self {
        Self {
            id: s.id,
            nombre: s.nombre,
            email: s.email,
            activo: s.activo,
            prestamos_activos: s.prestamos_activos,
            max_prestamos: s.max_prestamos,
        }
    }
}

#[derive(Clone, Debug, SimpleObject)]
pub struct ResultadoPrestamo {
    pub ok: bool,
    pub mensaje: String,
    pub libro: Option<Libro>,
    pub socio: Option<SocioInfo>,
}

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn libros(&self, ctx: &Context<'_>) -> Result<Vec<Libro>> {
        let pool = &ctx.data_unchecked::<AppCtx>().pool;
        let libros = sqlx::query_as::<_, Libro>(
            "SELECT id, titulo, autor, isbn, ejemplares_totales, ejemplares_disponibles \
             FROM libros ORDER BY id",
        )
        .fetch_all(pool)
        .await
        .map_err(|e| Error::new(format!("Error consultando BD B: {e}")))?;
        Ok(libros)
    }

    async fn libro(&self, ctx: &Context<'_>, id: i64) -> Result<Option<Libro>> {
        let pool = &ctx.data_unchecked::<AppCtx>().pool;
        sqlx::query_as::<_, Libro>(
            "SELECT id, titulo, autor, isbn, ejemplares_totales, ejemplares_disponibles \
             FROM libros WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|e| Error::new(format!("Error consultando BD B: {e}")))
    }

    /// Consulta un socio a través de gRPC (Micro C).
    async fn socio(&self, ctx: &Context<'_>, id: i64) -> Result<Option<SocioInfo>> {
        let mut cliente = cliente_socios(ctx)?;
        let respuesta = cliente
            .get_socio(GetSocioRequest { id })
            .await
            .map_err(|s| Error::new(format!("Error gRPC GetSocio: {}", s.message())))?
            .into_inner();

        Ok(respuesta.socio.map(SocioInfo::from))
    }
}

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    /// Autoriza un préstamo: valida stock en BD B y al socio por gRPC en Micro C.
    async fn prestar(
        &self,
        ctx: &Context<'_>,
        #[graphql(name = "libroId")] libro_id: i64,
        #[graphql(name = "socioId")] socio_id: i64,
    ) -> Result<ResultadoPrestamo> {
        let app = ctx.data_unchecked::<AppCtx>();
        let libro = buscar_libro(&app.pool, libro_id).await?;

        let Some(libro) = libro else {
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: format!("El libro {libro_id} no existe"),
                libro: None,
                socio: None,
            });
        };

        if libro.ejemplares_disponibles <= 0 {
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: format!("No hay ejemplares disponibles de «{}»", libro.titulo),
                libro: Some(libro),
                socio: None,
            });
        }

        let mut cliente = cliente_socios(ctx)?;
        let autorizacion = cliente
            .autorizar_prestamo(AutorizarPrestamoRequest { socio_id })
            .await
            .map_err(|s| {
                Error::new(format!(
                    "No se pudo validar el socio por gRPC: {}",
                    s.message()
                ))
            })?
            .into_inner();

        let socio = autorizacion.socio.map(SocioInfo::from);

        if !autorizacion.aprobado {
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: autorizacion.mensaje,
                libro: Some(libro),
                socio,
            });
        }

        let actualizacion = sqlx::query(
            "UPDATE libros SET ejemplares_disponibles = ejemplares_disponibles - 1 \
             WHERE id = ? AND ejemplares_disponibles > 0",
        )
        .bind(libro_id)
        .execute(&app.pool)
        .await
        .map_err(|e| Error::new(format!("Error actualizando BD B: {e}")))?;

        if actualizacion.rows_affected() != 1 {
            // El socio ya fue autorizado en C: se compensa el contador.
            if let Err(e) = cliente
                .registrar_devolucion(RegistrarDevolucionRequest { socio_id })
                .await
            {
                tracing::error!("No se pudo compensar el contador del socio: {e}");
            }
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: "El stock cambió mientras se procesaba el préstamo".to_string(),
                libro: buscar_libro(&app.pool, libro_id).await?,
                socio,
            });
        }

        let actualizado = buscar_libro(&app.pool, libro_id).await?;
        let nombre_socio = socio
            .as_ref()
            .map(|s| s.nombre.clone())
            .unwrap_or_else(|| format!("socio {socio_id}"));

        tracing::info!("Préstamo autorizado: libro={libro_id}, socio={socio_id} ({nombre_socio})");

        Ok(ResultadoPrestamo {
            ok: true,
            mensaje: format!("Préstamo registrado a nombre de {nombre_socio}"),
            libro: actualizado,
            socio,
        })
    }

    /// Devuelve un ejemplar: repone stock en BD B y actualiza el contador en C por gRPC.
    async fn devolver(
        &self,
        ctx: &Context<'_>,
        #[graphql(name = "libroId")] libro_id: i64,
        #[graphql(name = "socioId")] socio_id: i64,
    ) -> Result<ResultadoPrestamo> {
        let app = ctx.data_unchecked::<AppCtx>();
        let Some(libro) = buscar_libro(&app.pool, libro_id).await? else {
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: format!("El libro {libro_id} no existe"),
                libro: None,
                socio: None,
            });
        };

        let actualizacion = sqlx::query(
            "UPDATE libros SET ejemplares_disponibles = ejemplares_disponibles + 1 \
             WHERE id = ? AND ejemplares_disponibles < ejemplares_totales",
        )
        .bind(libro_id)
        .execute(&app.pool)
        .await
        .map_err(|e| Error::new(format!("Error actualizando BD B: {e}")))?;

        if actualizacion.rows_affected() != 1 {
            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: "El inventario ya tiene todos los ejemplares disponibles".to_string(),
                libro: Some(libro),
                socio: None,
            });
        }

        let mut cliente = cliente_socios(ctx)?;
        let devolucion = cliente
            .registrar_devolucion(RegistrarDevolucionRequest { socio_id })
            .await
            .map_err(|s| Error::new(format!("Error gRPC RegistrarDevolucion: {}", s.message())))?
            .into_inner();

        if !devolucion.ok {
            // Se revierte el stock para no dejar el inventario inconsistente.
            let _ = sqlx::query(
                "UPDATE libros SET ejemplares_disponibles = ejemplares_disponibles - 1 \
                 WHERE id = ? AND ejemplares_disponibles > 0",
            )
            .bind(libro_id)
            .execute(&app.pool)
            .await;

            return Ok(ResultadoPrestamo {
                ok: false,
                mensaje: devolucion.mensaje,
                libro: buscar_libro(&app.pool, libro_id).await?,
                socio: None,
            });
        }

        tracing::info!("Devolución registrada: libro={libro_id}, socio={socio_id}");

        Ok(ResultadoPrestamo {
            ok: true,
            mensaje: devolucion.mensaje,
            libro: buscar_libro(&app.pool, libro_id).await?,
            socio: None,
        })
    }
}

fn cliente_socios(ctx: &Context<'_>) -> Result<SociosServiceClient<Channel>> {
    let app = ctx.data::<AppCtx>()?;
    Ok(SociosServiceClient::new(app.socios.clone()))
}

async fn buscar_libro(pool: &SqlitePool, id: i64) -> Result<Option<Libro>> {
    sqlx::query_as::<_, Libro>(
        "SELECT id, titulo, autor, isbn, ejemplares_totales, ejemplares_disponibles \
         FROM libros WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| Error::new(format!("Error consultando BD B: {e}")))
}
