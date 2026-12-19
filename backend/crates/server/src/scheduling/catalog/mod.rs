//! Catálogos de planificación (S2-04): actividades, perfiles de jornada, plantillas de turno,
//! calendarios y sus asignaciones con vigencia.
//!
//! Lectura: `schedule.read` o `catalog.write` (cualquier ámbito). Escritura de catálogos
//! (objetos globales): `catalog.write` con concesión **global**. Cada mutación escribe una
//! entrada de auditoría en la misma transacción.

mod activities;
mod assignments;
mod calendars;
mod common;
mod profiles;
mod templates;

use axum::{
    Router,
    routing::{get, patch, put},
};
use utoipa::OpenApi;

use crate::platform::state::AppState;

/// Rutas relativas a `/api/v1`.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/scheduling/activities",
            get(activities::list).post(activities::create),
        )
        .route("/scheduling/activities/{id}", patch(activities::patch))
        .route(
            "/scheduling/work-profiles",
            get(profiles::list).post(profiles::create),
        )
        .route("/scheduling/work-profiles/{id}", patch(profiles::patch))
        .route(
            "/scheduling/shift-templates",
            get(templates::list).post(templates::create),
        )
        .route("/scheduling/shift-templates/{id}", patch(templates::patch))
        .route(
            "/scheduling/calendars",
            get(calendars::list).post(calendars::create),
        )
        .route("/scheduling/calendars/{id}", patch(calendars::patch))
        .route(
            "/org/units/{id}/calendar",
            put(assignments::put_unit_calendar),
        )
        .route(
            "/employees/{id}/work-profile",
            put(assignments::put_employee_work_profile),
        )
}

#[derive(OpenApi)]
#[openapi(
    paths(
        activities::list,
        activities::create,
        activities::patch,
        profiles::list,
        profiles::create,
        profiles::patch,
        templates::list,
        templates::create,
        templates::patch,
        calendars::list,
        calendars::create,
        calendars::patch,
        assignments::put_unit_calendar,
        assignments::put_employee_work_profile,
    ),
    components(schemas(
        activities::Activity,
        activities::CreateActivity,
        activities::PatchActivity,
        profiles::WorkProfile,
        profiles::CreateWorkProfile,
        profiles::PatchWorkProfile,
        templates::ShiftTemplate,
        templates::TemplateActivity,
        templates::TemplateActivityInput,
        templates::CreateTemplate,
        templates::PatchTemplate,
        calendars::Calendar,
        calendars::CalendarHoursOut,
        calendars::CalendarExceptionOut,
        calendars::HoursInput,
        calendars::ExceptionInput,
        calendars::CreateCalendar,
        calendars::PatchCalendar,
        assignments::SetUnitCalendar,
        assignments::UnitCalendarOut,
        assignments::SetEmployeeWorkProfile,
        assignments::EmployeeWorkProfileOut,
    ))
)]
pub struct CatalogApi;
