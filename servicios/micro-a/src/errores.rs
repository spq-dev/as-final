use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use std::fmt::Display;

use crate::modelos::ErrorRespuesta;

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    mensaje: String,
}

impl ApiError {
    pub fn new(status: StatusCode, mensaje: impl Into<String>) -> Self {
        Self {
            status,
            mensaje: mensaje.into(),
        }
    }

    pub fn bad_request(mensaje: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, mensaje)
    }

    pub fn not_found(mensaje: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, mensaje)
    }

    pub fn conflict(mensaje: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, mensaje)
    }

    pub fn upstream(mensaje: impl Into<String>) -> Self {
        Self::new(
            StatusCode::BAD_GATEWAY,
            format!("Error comunicándose con el catálogo: {}", mensaje.into()),
        )
    }

    pub fn interno(error: impl Display) -> Self {
        tracing::error!("Error interno en Micro A: {error}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Error interno en el servicio de préstamos",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(ErrorRespuesta {
                mensaje: self.mensaje,
            }),
        )
            .into_response()
    }
}
