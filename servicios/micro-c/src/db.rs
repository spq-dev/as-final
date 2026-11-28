use sqlx::SqlitePool;

pub async fn migrar_y_sembrar(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS socios (
            id                INTEGER PRIMARY KEY,
            nombre            TEXT NOT NULL,
            email             TEXT NOT NULL UNIQUE,
            activo            INTEGER NOT NULL DEFAULT 1,
            prestamos_activos INTEGER NOT NULL DEFAULT 0,
            max_prestamos     INTEGER NOT NULL DEFAULT 2
        )
        "#,
    )
    .execute(pool)
    .await?;

    let semilla = [
        (
            1_i64,
            "Ana Torres",
            "ana.torres@biblioteca.test",
            1_i64,
            0_i64,
            2_i64,
        ),
        (
            2_i64,
            "Luis Pérez",
            "luis.perez@biblioteca.test",
            1_i64,
            0_i64,
            1_i64,
        ),
        (
            3_i64,
            "Carla Ruiz",
            "carla.ruiz@biblioteca.test",
            0_i64,
            0_i64,
            2_i64,
        ),
    ];

    for (id, nombre, email, activo, activos, maximo) in semilla {
        sqlx::query(
            r#"
            INSERT INTO socios (id, nombre, email, activo, prestamos_activos, max_prestamos)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(nombre)
        .bind(email)
        .bind(activo)
        .bind(activos)
        .bind(maximo)
        .execute(pool)
        .await?;
    }

    tracing::info!("BD C lista (tabla socios y datos semilla)");
    Ok(())
}
