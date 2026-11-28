use sqlx::SqlitePool;

pub async fn migrar_y_sembrar(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS libros (
            id                     INTEGER PRIMARY KEY,
            titulo                 TEXT NOT NULL,
            autor                  TEXT NOT NULL,
            isbn                   TEXT NOT NULL UNIQUE,
            ejemplares_totales     INTEGER NOT NULL,
            ejemplares_disponibles INTEGER NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await?;

    let semilla = [
        (
            1_i64,
            "El principito",
            "Antoine de Saint-Exupéry",
            "9780156012195",
            3_i64,
            3_i64,
        ),
        (
            2_i64,
            "Cien años de soledad",
            "Gabriel García Márquez",
            "9780307474728",
            2_i64,
            2_i64,
        ),
        (
            3_i64,
            "Rust en acción",
            "Tim McNamara",
            "9781633436243",
            1_i64,
            1_i64,
        ),
    ];

    for (id, titulo, autor, isbn, totales, disponibles) in semilla {
        sqlx::query(
            r#"
            INSERT INTO libros
                (id, titulo, autor, isbn, ejemplares_totales, ejemplares_disponibles)
            VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO NOTHING
            "#,
        )
        .bind(id)
        .bind(titulo)
        .bind(autor)
        .bind(isbn)
        .bind(totales)
        .bind(disponibles)
        .execute(pool)
        .await?;
    }

    tracing::info!("BD B lista (tabla libros y datos semilla)");
    Ok(())
}
