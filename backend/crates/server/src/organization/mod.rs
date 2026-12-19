//! Organigrama: unidades con jerarquía temporal y equipos (S1-07).
//!
//! Toda mutación se ejecuta en una transacción, bajo el bloqueo consultivo
//! `org_hierarchy` cuando afecta a la jerarquía, y escribe exactamente una
//! entrada de auditoría en esa misma transacción.

mod common;
pub mod teams;
pub mod units;

use axum::{
    Router,
    routing::{get, post},
};

use crate::platform::state::AppState;

/// Rutas `/org/units*` y `/org/teams*` (relativas a `/api/v1`).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/org/units", get(units::list).post(units::create))
        .route("/org/units/{id}", axum::routing::patch(units::patch))
        .route("/org/units/{id}/move", post(units::move_unit))
        .route("/org/units/{id}/archive", post(units::archive))
        .route("/org/teams", get(teams::list).post(teams::create))
        .route("/org/teams/{id}/archive", post(teams::archive))
}
