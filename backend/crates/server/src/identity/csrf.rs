use axum::{
    extract::Request,
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};

use crate::platform::error::ApiError;

pub const CSRF_HEADER: &str = "x-aquaplan-request";

/// Las mutaciones exigen `X-AquaPlan-Request: 1` (un formulario cross-site no puede enviarla).
pub async fn require_csrf_header(req: Request, next: Next) -> Response {
    let mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    if mutating && req.headers().get(CSRF_HEADER).map(|v| v.as_bytes()) != Some(b"1") {
        return ApiError::new(
            axum::http::StatusCode::FORBIDDEN,
            "csrf_header_missing",
            "Falta la cabecera X-AquaPlan-Request.",
        )
        .into_response();
    }
    next.run(req).await
}
