use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

use super::request::correlation_id;

#[derive(Debug, Clone, Serialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}

/// Error de API con el formato del contrato (Sprint 1 plan, "Error").
#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: String,
    pub message: String,
    pub fields: Vec<FieldError>,
}

#[derive(Serialize)]
struct Envelope<'a> {
    error: Body<'a>,
}

#[derive(Serialize)]
struct Body<'a> {
    code: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "<[FieldError]>::is_empty")]
    fields: &'a [FieldError],
    correlation_id: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &str, message: &str) -> Self {
        Self {
            status,
            code: code.to_owned(),
            message: message.to_owned(),
            fields: Vec::new(),
        }
    }
    pub fn validation(message: &str, fields: Vec<FieldError>) -> Self {
        Self {
            fields,
            ..Self::new(StatusCode::BAD_REQUEST, "validation_error", message)
        }
    }
    pub fn unauthenticated() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            "Debes iniciar sesión.",
        )
    }
    pub fn forbidden() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "No tienes permiso para realizar esta acción.",
        )
    }
    pub fn not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "not_found",
            "El recurso solicitado no existe.",
        )
    }
    pub fn conflict(code: &str, message: &str) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }
    pub fn internal() -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "Error interno. Indica el identificador de correlación a soporte.",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Envelope {
            error: Body {
                code: &self.code,
                message: &self.message,
                fields: &self.fields,
                correlation_id: correlation_id(),
            },
        };
        (self.status, Json(body)).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        // Los detalles solo van al log; nunca al cliente (pueden contener datos).
        tracing::error!(error = %e, "error de base de datos");
        Self::internal()
    }
}

/// Errores de dominio: código estable del dominio. Las violaciones de reglas
/// de estado (ciclos, cambios programados, solapes) son 409; los datos de
/// entrada inválidos (rangos), 400.
impl From<aquaplan_core::DomainError> for ApiError {
    fn from(e: aquaplan_core::DomainError) -> Self {
        use aquaplan_core::DomainError as D;
        let status = match e {
            D::InvalidRange { .. } | D::InvalidCloseDate { .. } => StatusCode::BAD_REQUEST,
            D::OverlappingValidity | D::HierarchyCycle { .. } | D::FutureChangeScheduled { .. } => {
                StatusCode::CONFLICT
            }
        };
        Self::new(status, e.code(), &e.to_string())
    }
}

/// Fallback 404 JSON para `/api/*` (y para no-API sin STATIC_DIR).
pub async fn api_not_found() -> ApiError {
    ApiError::not_found()
}
