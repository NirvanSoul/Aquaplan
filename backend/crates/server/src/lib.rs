//! Biblioteca del servidor AquaPlan.
//!
//! Composición: `platform` (config, errores, request-id, SPA), `identity`
//! (sesiones demo, CSRF, autorización por ámbito) y `audit` (auditoría).

pub mod audit;
pub mod identity;
pub mod openapi;
pub mod organization;
pub mod platform;
pub mod scheduling;
pub mod workforce;

use axum::{Router, middleware};
use platform::error::ApiError;
use platform::state::AppState;

/// Rutas de `/api/v1`. PUNTO DE MONTAJE: los módulos de dominio de la ola 2
/// añaden aquí su router, p. ej. `.merge(organization::router())` y
/// `.merge(workforce::router())` (cada uno devuelve `Router<AppState>`).
pub fn api_router(state: &AppState) -> Router<AppState> {
    Router::new()
        .merge(platform::health::router())
        .merge(identity::router(state.config.demo_auth))
        .merge(audit::router())
        .merge(organization::router())
        .merge(workforce::router())
        .merge(scheduling::router())
}

/// Aplicación completa: API bajo `/api/v1`, 404 JSON en `/api/*`, SPA fuera de `/api`.
pub fn app(state: AppState) -> Router {
    let api = Router::new()
        .nest("/v1", api_router(&state))
        .method_not_allowed_fallback(method_not_allowed)
        .fallback(platform::error::api_not_found)
        .layer(middleware::from_fn(identity::csrf::require_csrf_header));

    Router::new()
        .nest("/api", api)
        .fallback_service(platform::spa::service(state.config.static_dir.as_deref()))
        .layer(middleware::from_fn(platform::request::request_context))
        .with_state(state)
}

/// 405 con el error JSON del contrato.
async fn method_not_allowed() -> ApiError {
    ApiError::new(
        axum::http::StatusCode::METHOD_NOT_ALLOWED,
        "method_not_allowed",
        "Método no permitido para este recurso.",
    )
}
