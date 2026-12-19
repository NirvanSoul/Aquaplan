use std::time::Instant;

use axum::{
    extract::{FromRequest, FromRequestParts, Request},
    http::{HeaderName, HeaderValue, request::Parts},
    middleware::Next,
    response::Response,
};
use serde::de::DeserializeOwned;
use tracing::Instrument;
use uuid::Uuid;

use super::error::{ApiError, FieldError};

tokio::task_local! {
    static CORRELATION_ID: String;
}

pub const REQUEST_ID_HEADER: HeaderName = HeaderName::from_static("x-request-id");

/// Identificador de correlación de la petición en curso ("-" fuera de una).
pub fn correlation_id() -> String {
    CORRELATION_ID
        .try_with(Clone::clone)
        .unwrap_or_else(|_| "-".to_owned())
}

/// Genera `x-request-id` (siempre propio), lo expone en la respuesta y en el span de logs.
pub async fn request_context(req: Request, next: Next) -> Response {
    let id = Uuid::new_v4().to_string();
    // Solo método y ruta (sin query ni cuerpo) para evitar PII.
    let span = tracing::info_span!("request", request_id = %id, method = %req.method(), path = %req.uri().path());
    let start = Instant::now();
    let mut resp = CORRELATION_ID
        .scope(id.clone(), next.run(req).instrument(span.clone()))
        .await;
    if let Ok(v) = HeaderValue::from_str(&id) {
        resp.headers_mut().insert(REQUEST_ID_HEADER, v);
    }
    span.in_scope(|| {
        tracing::info!(
            status = resp.status().as_u16(),
            latency_ms = start.elapsed().as_millis() as u64,
            "petición completada"
        );
    });
    resp
}

/// `Json` con rechazo en formato de error del contrato.
pub struct ValidJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ValidJson<T> {
    type Rejection = ApiError;
    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        match axum::Json::<T>::from_request(req, state).await {
            Ok(axum::Json(v)) => Ok(Self(v)),
            Err(_) => Err(ApiError::validation(
                "El cuerpo de la petición no es válido.",
                vec![FieldError {
                    field: "body".into(),
                    code: "invalid".into(),
                    message: "JSON ausente o con formato incorrecto.".into(),
                }],
            )),
        }
    }
}

/// `Query` con rechazo en formato de error del contrato.
pub struct ValidQuery<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for ValidQuery<T> {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(v)) => Ok(Self(v)),
            Err(_) => Err(ApiError::validation(
                "Parámetros de consulta no válidos.",
                vec![FieldError {
                    field: "query".into(),
                    code: "invalid".into(),
                    message: "Parámetro ausente o con formato incorrecto.".into(),
                }],
            )),
        }
    }
}

/// `Path` con rechazo en formato de error del contrato (400 `invalid_path_parameter`).
pub struct ApiPath<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned + Send> FromRequestParts<S> for ApiPath<T> {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Path(v)) => Ok(Self(v)),
            Err(_) => Err(ApiError::new(
                axum::http::StatusCode::BAD_REQUEST,
                "invalid_path_parameter",
                "Un parámetro de la ruta no es válido (se esperaba un identificador).",
            )),
        }
    }
}
