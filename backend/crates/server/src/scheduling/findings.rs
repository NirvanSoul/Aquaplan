//! Hallazgos de validación de una versión y cobertura por bloques (S2-05).

use crate::platform::request::ApiPath as Path;
use std::collections::HashSet;

use aquaplan_core::schedule::{
    ActivityInput, Catalog, Finding, FindingCode, LocalMinute, ShiftInput, TimeRange, WorkProfile,
    coverage_by_block, validate_shift, validate_version,
};
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::support::{
    FindingDto, ScheduleError, ShiftOut, VersionMeta, app_finding, authorize, field_error,
    load_catalog, load_hierarchy, load_profiles, load_shifts, map_db, memberships, openings,
    profile_at,
};
use crate::{
    identity::CurrentUser,
    platform::{error::ApiError, request::ValidQuery, state::AppState},
};

pub fn shift_input(s: &ShiftOut) -> ShiftInput {
    ShiftInput {
        id: Some(s.id),
        employee_id: s.employee_id,
        work_date: s.work_date,
        range: TimeRange {
            start: s.start_time,
            end: s.end_time,
        },
        activities: s
            .activities
            .iter()
            .map(|a| ActivityInput {
                activity_id: a.activity_id,
                range: TimeRange {
                    start: a.start_time,
                    end: a.end_time,
                },
            })
            .collect(),
    }
}

/// Código del primer error (bloqueante) de una lista de hallazgos.
pub fn first_error_code(findings: &[Finding]) -> Option<&'static str> {
    findings
        .iter()
        .find(|f| f.is_error())
        .map(|f| f.code.as_str())
}

pub fn not_in_unit_finding(shift_id: Option<Uuid>, employee: Uuid, date: Date) -> Finding {
    app_finding(
        FindingCode::EmployeeNotInUnit,
        "El empleado no pertenece a la unidad de esta versión en esa fecha.",
        shift_id,
        employee,
        date,
        Some("employee_id"),
    )
}

/// Todos los hallazgos de la versión: `validate_shift` por turno (con el perfil vigente en
/// su fecha y la apertura del calendario de la unidad), `validate_version` y
/// `employee_not_in_unit` (pertenencia principal en el subárbol en esa fecha).
pub async fn compute_findings(
    state: &AppState,
    meta: &VersionMeta,
    shifts: &[ShiftOut],
) -> Result<Vec<Finding>, ApiError> {
    let pool = &state.pool;
    let mut dates: Vec<Date> = shifts.iter().map(|s| s.work_date).collect();
    dates.sort();
    dates.dedup();
    let mut employees: Vec<Uuid> = shifts.iter().map(|s| s.employee_id).collect();
    employees.sort();
    employees.dedup();
    let (Some(&first), Some(&last)) = (dates.first(), dates.last()) else {
        return Ok(Vec::new());
    };
    let hierarchy = load_hierarchy(pool).await?;
    let (catalog, profiles, members, open) = tokio::try_join!(
        load_catalog(pool),
        load_profiles(pool, &employees, first, last),
        memberships(pool, &hierarchy, meta.unit_id, &dates, Some(&employees)),
        openings(pool, &hierarchy, meta.unit_id, &dates),
    )?;
    let in_unit: HashSet<(Uuid, Date)> = members
        .iter()
        .map(|m| (m.employee_id, m.work_date))
        .collect();
    let inputs: Vec<ShiftInput> = shifts.iter().map(shift_input).collect();
    let mut out = Vec::new();
    for input in &inputs {
        let profile: Option<WorkProfile> =
            profile_at(&profiles, input.employee_id, input.work_date).map(|p| p.to_core());
        let opening = open.get(&input.work_date).copied().flatten();
        out.extend(validate_shift(input, &catalog, profile.as_ref(), opening));
        if !in_unit.contains(&(input.employee_id, input.work_date)) {
            out.push(not_in_unit_finding(
                input.id,
                input.employee_id,
                input.work_date,
            ));
        }
    }
    out.extend(validate_version(&inputs));
    Ok(out)
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FindingsOut {
    pub findings: Vec<FindingDto>,
}

/// GET /schedules/{id}/findings
#[utoipa::path(get, path = "/api/v1/schedules/{id}/findings", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    responses((status = 200, body = FindingsOut), (status = 401, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn findings(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<FindingsOut>, ScheduleError> {
    let meta = authorize(&state, &user, id, false).await?;
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let shifts = load_shifts(&mut conn, id, None, None).await?;
    drop(conn);
    let f = compute_findings(&state, &meta, &shifts).await?;
    Ok(Json(FindingsOut {
        findings: f.into_iter().map(Into::into).collect(),
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CoverageQuery {
    /// Día dentro del periodo.
    pub date: Date,
    /// Tamaño del bloque en minutos (por defecto 30); debe dividir la ventana de apertura.
    pub block_minutes: Option<u16>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OpeningOut {
    #[schema(value_type = String, example = "08:30")]
    pub start: LocalMinute,
    #[schema(value_type = String, example = "18:30")]
    pub end: LocalMinute,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BlockOut {
    #[schema(value_type = String, example = "08:30")]
    pub start: LocalMinute,
    #[schema(value_type = String, example = "09:00")]
    pub end: LocalMinute,
    /// Personas con actividad de capacidad que ocupa todo el bloque.
    pub capacity_count: u32,
    /// Personas con capacidad solo en parte del bloque.
    pub partial_count: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CoverageOut {
    pub date: Date,
    /// `null` si el día está cerrado o la unidad no tiene calendario (entonces `blocks` = []).
    pub opening: Option<OpeningOut>,
    pub block_minutes: u16,
    pub blocks: Vec<BlockOut>,
}

/// GET /schedules/{id}/coverage?date=&block_minutes=30
#[utoipa::path(get, path = "/api/v1/schedules/{id}/coverage", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión"), CoverageQuery),
    responses((status = 200, body = CoverageOut), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn coverage(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidQuery(q): ValidQuery<CoverageQuery>,
) -> Result<Json<CoverageOut>, ScheduleError> {
    let meta = authorize(&state, &user, id, false).await?;
    let block = q.block_minutes.unwrap_or(30);
    if !meta.in_period(q.date) {
        return Err(field_error(
            "date",
            "outside_period",
            "La fecha queda fuera del periodo.",
        )
        .into());
    }
    let hierarchy = load_hierarchy(&state.pool).await?;
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let shifts = load_shifts(&mut conn, id, Some(q.date), None).await?;
    drop(conn);
    let catalog: Catalog = load_catalog(&state.pool).await?;
    let open = openings(&state.pool, &hierarchy, meta.unit_id, &[q.date])
        .await?
        .get(&q.date)
        .copied()
        .flatten();
    let window = open.and_then(|o| o.range());
    let Some(w) = window else {
        return Ok(Json(CoverageOut {
            date: q.date,
            opening: None,
            block_minutes: block,
            blocks: Vec::new(),
        }));
    };
    let inputs: Vec<ShiftInput> = shifts.iter().map(shift_input).collect();
    let blocks = coverage_by_block(&inputs, &catalog, w.start, w.end, block)
        .map_err(|e| field_error("block_minutes", e.code(), &e.to_string()))?;
    Ok(Json(CoverageOut {
        date: q.date,
        opening: Some(OpeningOut {
            start: w.start,
            end: w.end,
        }),
        block_minutes: block,
        blocks: blocks
            .into_iter()
            .map(|b| BlockOut {
                start: b.start,
                end: b.end,
                capacity_count: b.capacity_count,
                partial_count: b.partial_count,
            })
            .collect(),
    }))
}
