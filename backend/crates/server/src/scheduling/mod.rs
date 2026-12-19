//! Horarios (Sprint 2): catálogos (`catalog`), versiones, turnos, hallazgos, cobertura y CSV.
//!
//! Autorización: `schedule.read`/`schedule.write` sobre la unidad de la versión a fecha de
//! hoy; versión fuera de ámbito = 404, sin escritura = 403. Toda mutación audita en la misma
//! transacción.

pub mod catalog;
pub mod copy;
pub mod diff;
pub mod export;
pub mod findings;
pub mod me;
pub mod publication;
pub mod shifts;
pub mod support;
pub mod versions;

use axum::{
    Router,
    routing::{get, post, put},
};
use utoipa::OpenApi;

use crate::platform::state::AppState;

/// Rutas de horarios y de catálogos (relativas a `/api/v1`).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/schedules", get(versions::list).post(versions::create))
        .route("/schedules/{id}", get(versions::detail))
        .route("/schedules/{id}/findings", get(findings::findings))
        .route("/schedules/{id}/coverage", get(findings::coverage))
        .route("/schedules/{id}/shifts", post(shifts::create))
        .route("/schedules/{id}/shifts/bulk", post(shifts::bulk))
        .route(
            "/schedules/{id}/shifts/{shift_id}",
            put(shifts::replace).delete(shifts::delete),
        )
        .route("/schedules/{id}/discard", post(versions::discard))
        .route("/schedules/{id}/publish", post(publication::publish))
        .route("/schedules/{id}/derive", post(publication::derive))
        .route("/schedules/{a}/diff/{b}", get(diff::diff))
        .route("/me/schedule", get(me::my_schedule))
        .route("/schedules/{id}/export.csv", get(export::export_csv))
        .merge(catalog::router())
}

#[derive(OpenApi)]
#[openapi(
    paths(
        versions::list,
        versions::create,
        versions::detail,
        versions::discard,
        findings::findings,
        findings::coverage,
        shifts::create,
        shifts::replace,
        shifts::delete,
        shifts::bulk,
        export::export_csv,
        publication::publish,
        publication::derive,
        diff::diff,
        me::my_schedule
    ),
    components(schemas(
        support::FindingDto,
        support::ShiftOut,
        support::ActivityOut,
        support::VersionOut,
        support::EmployeeOut,
        support::ProfileRef,
        versions::VersionDetail,
        versions::CreateResult,
        copy::Skipped,
        publication::PublishResult
    ))
)]
pub struct SchedulingApi;
