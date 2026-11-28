use crate::modelos::Prestamo;
use sqlx::SqlitePool;

pub async fn migrar(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS prestamos (
            id                TEXT PRIMARY KEY,
            libro_id          INTEGER NOT NULL,
            socio_id          INTEGER NOT NULL,
            libro_titulo      TEXT NOT NULL,
            socio_nombre      TEXT NOT NULL,
            estado            TEXT NOT NULL,
            fecha_prestamo    TEXT NOT NULL,
            fecha_vencimiento TEXT NOT NULL,
            fecha_devolucion  TEXT
        )
        "#,
    )
    .execute(pool)
    .await?;

    tracing::info!("BD A lista (tabla prestamos)");
    Ok(())
}

pub async fn insertar(pool: &SqlitePool, prestamo: &Prestamo) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO prestamos
            (id, libro_id, socio_id, libro_titulo, socio_nombre, estado,
             fecha_prestamo, fecha_vencimiento, fecha_devolucion)
        VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#,
    )
    .bind(&prestamo.id)
    .bind(prestamo.libro_id)
    .bind(prestamo.socio_id)
    .bind(&prestamo.libro_titulo)
    .bind(&prestamo.socio_nombre)
    .bind(&prestamo.estado)
    .bind(&prestamo.fecha_prestamo)
    .bind(&prestamo.fecha_vencimiento)
    .bind(&prestamo.fecha_devolucion)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn listar(pool: &SqlitePool) -> Result<Vec<Prestamo>, sqlx::Error> {
    sqlx::query_as::<_, Prestamo>(
        r#"
        SELECT id, libro_id, socio_id, libro_titulo, socio_nombre, estado,
               fecha_prestamo, fecha_vencimiento, fecha_devolucion
        FROM prestamos
        ORDER BY fecha_prestamo DESC
        "#,
    )
    .fetch_all(pool)
    .await
}

pub async fn obtener(pool: &SqlitePool, id: &str) -> Result<Option<Prestamo>, sqlx::Error> {
    sqlx::query_as::<_, Prestamo>(
        r#"
        SELECT id, libro_id, socio_id, libro_titulo, socio_nombre, estado,
               fecha_prestamo, fecha_vencimiento, fecha_devolucion
        FROM prestamos
        WHERE id = ?
        "#,
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn marcar_devuelto(
    pool: &SqlitePool,
    id: &str,
    fecha_devolucion: &str,
) -> Result<bool, sqlx::Error> {
    let resultado = sqlx::query(
        r#"
        UPDATE prestamos
        SET estado = 'DEVUELTO', fecha_devolucion = ?
        WHERE id = ? AND estado = 'ACTIVO'
        "#,
    )
    .bind(fecha_devolucion)
    .bind(id)
    .execute(pool)
    .await?;

    Ok(resultado.rows_affected() == 1)
}
