use std::path::Path;

use axum::{Router, routing::any};
use tower_http::services::{ServeDir, ServeFile};

use super::error::api_not_found;

/// Servicio de ficheros estáticos con fallback a `index.html` (SPA).
/// Sin `STATIC_DIR`, todo lo que no es API responde 404 JSON.
pub fn service(dir: Option<&Path>) -> Router {
    match dir {
        Some(dir) => {
            let index = ServeFile::new(dir.join("index.html"));
            Router::new().fallback_service(ServeDir::new(dir).fallback(index))
        }
        None => Router::new().fallback(any(api_not_found)),
    }
}
