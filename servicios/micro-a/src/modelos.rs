use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Prestamo {
    pub id: String,
    pub libro_id: i64,
    pub socio_id: i64,
    pub libro_titulo: String,
    pub socio_nombre: String,
    pub estado: String,
    pub fecha_prestamo: String,
    pub fecha_vencimiento: String,
    pub fecha_devolucion: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NuevoPrestamo {
    pub libro_id: i64,
    pub socio_id: i64,
}

#[derive(Debug, Serialize)]
pub struct ErrorRespuesta {
    pub mensaje: String,
}
