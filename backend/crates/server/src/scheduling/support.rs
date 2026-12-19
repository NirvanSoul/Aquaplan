//! Soporte común de horarios: errores, DTOs compartidos, autorización por versión
//! y carga por conjuntos (sin N+1) de jerarquía, catálogo, perfiles, calendarios y
//! pertenencias.

use std::collections::HashMap;

use aquaplan_core::{
    DateRange, DomainError, Hierarchy, Link, UnitId,
    schedule::{
        ActivityInfo, ActivityKind, Calendar, CalendarException, CalendarHours, Catalog, Finding,
        FindingCode, LocalMinute, Opening, Severity, TimeRange, UnitCalendar, WorkProfile,
        opening_for, resolve_calendar,
    },
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::json;
use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    identity::{
        CurrentUser,
        authz::{has_permission, today},
    },
    platform::{
        error::{ApiError, FieldError},
        request::correlation_id,
        state::AppState,
    },
    workforce::NamedRef,
};

// ------------------------------------------------------------------ errores

/// Error de los endpoints de horarios: un `ApiError` estándar o un
/// `validation_failed` que lleva los hallazgos (el `ApiError` común no los admite).
#[derive(Debug)]
pub enum ScheduleError {
    Api(ApiError),
    Validation(Vec<FindingDto>),
    /// 409 con hallazgos (`has_blocking_findings`, `warnings_not_acknowledged`).
    Blocked {
        code: &'static str,
        message: &'static str,
        findings: Vec<FindingDto>,
    },
}

impl From<ApiError> for ScheduleError {
    fn from(e: ApiError) -> Self {
        Self::Api(e)
    }
}

impl From<sqlx::Error> for ScheduleError {
    fn from(e: sqlx::Error) -> Self {
        Self::Api(map_db(e))
    }
}

impl From<DomainError> for ScheduleError {
    fn from(e: DomainError) -> Self {
        Self::Api(e.into())
    }
}

impl IntoResponse for ScheduleError {
    fn into_response(self) -> Response {
        match self {
            Self::Api(e) => e.into_response(),
            Self::Blocked {
                code,
                message,
                findings,
            } => (
                StatusCode::CONFLICT,
                Json(json!({"error": {
                    "code": code,
                    "message": message,
                    "findings": findings,
                    "correlation_id": correlation_id(),
                }})),
            )
                .into_response(),
            Self::Validation(findings) => (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": {
                    "code": "validation_failed",
                    "message": "El turno no es válido; corrige los errores indicados.",
                    "findings": findings,
                    "correlation_id": correlation_id(),
                }})),
            )
                .into_response(),
        }
    }
}

/// Convierte errores de SQLx al contrato (SQLSTATE `AQ001`–`AQ003`, `23P01`, …).
/// Sirve también para errores del `COMMIT` (los triggers diferidos fallan ahí).
pub fn map_db(e: sqlx::Error) -> ApiError {
    if let Some(db) = e.as_database_error() {
        match db.code().as_deref() {
            Some("AQ001") => {
                return ApiError::conflict(
                    "version_not_editable",
                    "La versión ya no es un borrador y no se puede modificar.",
                );
            }
            Some("AQ002") => {
                return ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "date_outside_period",
                    "La fecha queda fuera del periodo de la versión.",
                );
            }
            Some("AQ003") => {
                return ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "activity_outside_shift",
                    "Una actividad queda fuera del turno.",
                );
            }
            Some("AQ005") => {
                return ApiError::conflict(
                    "invalid_status_transition",
                    "Cambio de estado no permitido para esta versión.",
                );
            }
            Some("AQ006") => {
                return ApiError::conflict(
                    "scenario_not_publishable",
                    "Un escenario no se puede publicar.",
                );
            }
            Some("23P01") => {
                if db
                    .constraint()
                    .is_some_and(|c| c.starts_with("schedule_versions"))
                {
                    return ApiError::conflict(
                        "publication_conflict",
                        "Ya hay un horario publicado que se solapa con este periodo.",
                    );
                }
                if db.constraint().is_some_and(|c| c.contains("activity")) {
                    return ApiError::new(
                        StatusCode::BAD_REQUEST,
                        "activity_overlap",
                        "Dos actividades del turno se solapan.",
                    );
                }
                return ApiError::conflict(
                    "shift_overlap",
                    "El turno se solapa con otro turno del mismo empleado.",
                );
            }
            Some("23503") => {
                return field_error("body", "unknown_reference", "Referencia inexistente.");
            }
            Some("23514") => {
                return field_error(
                    "body",
                    "invalid",
                    "Algún valor no cumple las restricciones.",
                );
            }
            _ => {}
        }
    }
    ApiError::from(e)
}

pub fn field_error(field: &str, code: &str, message: &str) -> ApiError {
    ApiError::validation(
        "Los datos enviados no son válidos.",
        vec![FieldError {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }],
    )
}

pub fn clean_text(field: &str, value: &str, max: usize) -> Result<String, ApiError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(field_error(field, "required", "No puede estar vacío."));
    }
    if v.chars().count() > max {
        return Err(field_error(field, "too_long", "Supera la longitud máxima."));
    }
    Ok(v.to_owned())
}

pub fn clean_reason(reason: Option<&str>) -> Result<Option<String>, ApiError> {
    match reason.map(str::trim) {
        None | Some("") => Ok(None),
        Some(r) if r.chars().count() > 500 => {
            Err(field_error("reason", "too_long", "Supera 500 caracteres."))
        }
        Some(r) => Ok(Some(r.to_owned())),
    }
}

pub fn revision_conflict() -> ApiError {
    ApiError::conflict(
        "revision_conflict",
        "El recurso fue modificado por otra persona; recarga y reintenta.",
    )
}

pub fn not_editable() -> ApiError {
    ApiError::conflict(
        "version_not_editable",
        "La versión ya no es un borrador y no se puede modificar.",
    )
}

// --------------------------------------------------------------------- DTOs

/// Hallazgo de validación (copia serializable del dominio).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FindingDto {
    /// Código estable: `invalid_time_range`, `shift_overlap`, `paid_minutes_mismatch`, …
    pub code: String,
    /// `error` (bloquea guardar) o `warning`.
    pub severity: String,
    pub message: String,
    pub shift_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub work_date: Option<Date>,
    /// Campo afectado: `range`, `activities[2]`, …
    pub field: Option<String>,
}

impl From<Finding> for FindingDto {
    fn from(f: Finding) -> Self {
        Self {
            code: f.code.as_str().to_owned(),
            severity: match f.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
            }
            .to_owned(),
            message: f.message,
            shift_id: f.shift_id,
            employee_id: f.employee_id,
            work_date: f.work_date,
            field: f.field,
        }
    }
}

/// Hallazgo generado por la capa de aplicación.
pub fn app_finding(
    code: FindingCode,
    message: &str,
    shift_id: Option<Uuid>,
    employee_id: Uuid,
    work_date: Date,
    field: Option<&str>,
) -> Finding {
    Finding {
        code,
        severity: code.severity(),
        message: message.to_owned(),
        shift_id,
        employee_id: Some(employee_id),
        work_date: Some(work_date),
        field: field.map(str::to_owned),
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ActivityOut {
    pub id: Uuid,
    pub activity_id: Uuid,
    /// `HH:MM`.
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "12:30")]
    pub end_time: LocalMinute,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ShiftOut {
    pub id: Uuid,
    pub employee_id: Uuid,
    pub work_date: Date,
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "17:30")]
    pub end_time: LocalMinute,
    /// `onsite` o `remote`.
    pub modality: String,
    pub note: Option<String>,
    pub template_id: Option<Uuid>,
    pub revision: i32,
    pub activities: Vec<ActivityOut>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionOut {
    pub id: Uuid,
    pub unit: NamedRef,
    pub period_start: Date,
    pub period_end_exclusive: Date,
    /// `plan` o `scenario`.
    pub kind: String,
    /// `draft`, `in_review`, `published`, `superseded` o `discarded`.
    pub status: String,
    pub label: String,
    pub base_version_id: Option<Uuid>,
    pub revision: i32,
    pub shift_count: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub created_by_name: String,
    /// Momento de publicación (solo versiones que fueron publicadas).
    #[serde(with = "time::serde::rfc3339::option")]
    pub published_at: Option<OffsetDateTime>,
    pub published_by_name: Option<String>,
    /// Versión que sustituyó a ésta (estado `superseded`).
    pub superseded_by_version_id: Option<Uuid>,
    pub published_note: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct VersionRow {
    id: Uuid,
    unit_id: Uuid,
    unit_name: String,
    period_start: Date,
    period_end_exclusive: Date,
    kind: String,
    status: String,
    label: String,
    base_version_id: Option<Uuid>,
    revision: i32,
    shift_count: i64,
    created_at: OffsetDateTime,
    created_by_name: String,
    published_at: Option<OffsetDateTime>,
    published_by_name: Option<String>,
    superseded_by_version_id: Option<Uuid>,
    published_note: Option<String>,
}

impl From<VersionRow> for VersionOut {
    fn from(r: VersionRow) -> Self {
        Self {
            id: r.id,
            unit: NamedRef {
                id: r.unit_id,
                name: r.unit_name,
            },
            period_start: r.period_start,
            period_end_exclusive: r.period_end_exclusive,
            kind: r.kind,
            status: r.status,
            label: r.label,
            base_version_id: r.base_version_id,
            revision: r.revision,
            shift_count: r.shift_count,
            created_at: r.created_at,
            created_by_name: r.created_by_name,
            published_at: r.published_at,
            published_by_name: r.published_by_name,
            superseded_by_version_id: r.superseded_by_version_id,
            published_note: r.published_note,
        }
    }
}

pub const VERSION_SELECT: &str = "SELECT v.id, v.unit_id, u.name AS unit_name,
        lower(v.period) AS period_start, upper(v.period) AS period_end_exclusive,
        v.kind, v.status, v.label, v.base_version_id, v.revision,
        (SELECT count(*) FROM shift_assignments s WHERE s.version_id = v.id) AS shift_count,
        v.created_at, cu.display_name AS created_by_name,
        v.published_at, pu.display_name AS published_by_name,
        v.superseded_by_version_id, v.published_note
     FROM schedule_versions v
     JOIN org_units u ON u.id = v.unit_id
     JOIN users cu ON cu.id = v.created_by
     LEFT JOIN users pu ON pu.id = v.published_by";

pub async fn fetch_version(conn: &mut PgConnection, id: Uuid) -> Result<VersionOut, ApiError> {
    let row = sqlx::query_as::<_, VersionRow>(sqlx::AssertSqlSafe(format!(
        "{VERSION_SELECT} WHERE v.id = $1"
    )))
    .bind(id)
    .fetch_optional(conn)
    .await
    .map_err(map_db)?
    .ok_or_else(ApiError::not_found)?;
    Ok(row.into())
}

// ------------------------------------------------------- versión y permisos

/// Datos mínimos de una versión para autorizar y validar.
#[derive(Debug, Clone, FromRow)]
pub struct VersionMeta {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub period_start: Date,
    pub period_end: Date,
    pub kind: String,
    pub status: String,
    pub label: String,
    pub revision: i32,
}

impl VersionMeta {
    pub fn in_period(&self, d: Date) -> bool {
        d >= self.period_start && d < self.period_end
    }
    /// Fechas del periodo.
    pub fn dates(&self) -> Vec<Date> {
        let mut out = Vec::new();
        let mut d = self.period_start;
        while d < self.period_end {
            out.push(d);
            let Some(n) = d.next_day() else { break };
            d = n;
        }
        out
    }
    pub fn ensure_draft(&self) -> Result<(), ApiError> {
        if self.status == "draft" {
            Ok(())
        } else {
            Err(not_editable())
        }
    }
}

pub async fn fetch_meta(pool: &PgPool, id: Uuid) -> Result<Option<VersionMeta>, ApiError> {
    sqlx::query_as::<_, VersionMeta>(
        "SELECT id, unit_id, lower(period) AS period_start, upper(period) AS period_end,
                kind, status, label, revision
         FROM schedule_versions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(map_db)
}

/// `schedule.read` (o además `schedule.write`) evaluado sobre la unidad de la versión a
/// fecha de hoy. Versión inexistente o fuera de ámbito: 404; sin escritura: 403.
pub async fn authorize(
    state: &AppState,
    user: &CurrentUser,
    id: Uuid,
    write: bool,
) -> Result<VersionMeta, ApiError> {
    let meta = fetch_meta(&state.pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let at = today(&state.pool, &state.config.timezone).await?;
    if !has_permission(user, "schedule.read", Some(meta.unit_id), at, &state.pool).await? {
        return Err(ApiError::not_found());
    }
    if write && !has_permission(user, "schedule.write", Some(meta.unit_id), at, &state.pool).await?
    {
        return Err(ApiError::forbidden());
    }
    Ok(meta)
}

/// Como [`authorize`] pero exigiendo un permiso arbitrario de escritura (p. ej. `schedule.publish`).
pub async fn authorize_with(
    state: &AppState,
    user: &CurrentUser,
    id: Uuid,
    permission: &str,
) -> Result<VersionMeta, ApiError> {
    let meta = fetch_meta(&state.pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let at = today(&state.pool, &state.config.timezone).await?;
    if !has_permission(user, "schedule.read", Some(meta.unit_id), at, &state.pool).await? {
        return Err(ApiError::not_found());
    }
    if !has_permission(user, permission, Some(meta.unit_id), at, &state.pool).await? {
        return Err(ApiError::forbidden());
    }
    Ok(meta)
}

// ------------------------------------------------------------ carga de datos

pub fn lm(m: i32) -> Result<LocalMinute, ApiError> {
    u16::try_from(m)
        .ok()
        .and_then(LocalMinute::new)
        .ok_or_else(ApiError::internal)
}

/// Jerarquía completa (todos los enlaces vigentes y pasados).
pub async fn load_hierarchy(pool: &PgPool) -> Result<Hierarchy, ApiError> {
    let rows: Vec<(Uuid, Option<Uuid>, Date, Option<Date>)> = sqlx::query_as(
        "SELECT unit_id, parent_id, lower(valid_during), upper(valid_during) FROM org_unit_links",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    let links = rows
        .into_iter()
        .map(|(u, p, from, to)| {
            Ok(Link {
                unit: UnitId(u),
                parent: p.map(UnitId),
                validity: DateRange::new(from, to)?,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;
    Ok(Hierarchy::new(links)?)
}

pub async fn load_catalog(pool: &PgPool) -> Result<Catalog, ApiError> {
    let rows: Vec<(Uuid, String, bool, bool, bool)> =
        sqlx::query_as("SELECT id, kind, is_paid, counts_toward_capacity, active FROM activities")
            .fetch_all(pool)
            .await
            .map_err(map_db)?;
    rows.into_iter()
        .map(|(id, kind, is_paid, cap, active)| {
            let kind = match kind.as_str() {
                "work" => ActivityKind::Work,
                "break" => ActivityKind::Break,
                "meal" => ActivityKind::Meal,
                "training" => ActivityKind::Training,
                "meeting" => ActivityKind::Meeting,
                "other" => ActivityKind::Other,
                _ => return Err(ApiError::internal()),
            };
            Ok((
                id,
                ActivityInfo {
                    id,
                    kind,
                    is_paid,
                    counts_toward_capacity: cap,
                    active,
                },
            ))
        })
        .collect()
}

#[derive(Debug, FromRow)]
pub struct MemberRow {
    pub employee_id: Uuid,
    pub work_date: Date,
    pub team_id: Uuid,
    pub is_supervisor: bool,
}

/// Pertenencias principales (empleado, fecha) en equipos cuya unidad está en el
/// subárbol de `unit` **en esa fecha**. Una sola consulta por conjuntos.
pub async fn memberships(
    pool: &PgPool,
    h: &Hierarchy,
    unit: Uuid,
    dates: &[Date],
    employees: Option<&[Uuid]>,
) -> Result<Vec<MemberRow>, ApiError> {
    let mut pd = Vec::new();
    let mut pu = Vec::new();
    for &d in dates {
        for u in h.subtree_at(UnitId(unit), d) {
            pd.push(d);
            pu.push(u.as_uuid());
        }
    }
    sqlx::query_as::<_, MemberRow>(
        "SELECT m.employee_id, p.d AS work_date, m.team_id,
                (m.membership_role = 'supervisor') AS is_supervisor
         FROM unnest($1::date[], $2::uuid[]) AS p(d, unit_id)
         JOIN teams t ON t.unit_id = p.unit_id AND t.valid_during @> p.d
         JOIN team_memberships m ON m.team_id = t.id AND m.is_primary AND m.valid_during @> p.d
         WHERE $3::uuid[] IS NULL OR m.employee_id = ANY($3)",
    )
    .bind(pd)
    .bind(pu)
    .bind(employees)
    .fetch_all(pool)
    .await
    .map_err(map_db)
}

/// Perfil de jornada vigente de un empleado en un tramo de fechas.
#[derive(Debug, Clone, FromRow)]
pub struct ProfileSpan {
    pub employee_id: Uuid,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
    pub profile_id: Uuid,
    pub code: String,
    pub name: String,
    pub paid_minutes: i32,
    pub meal_minutes: i32,
    pub break_minutes: i32,
}

impl ProfileSpan {
    pub fn covers(&self, d: Date) -> bool {
        d >= self.valid_from && self.valid_to.is_none_or(|t| d < t)
    }
    pub fn to_core(&self) -> WorkProfile {
        WorkProfile {
            paid_minutes: self.paid_minutes.max(0) as u32,
            meal_minutes: self.meal_minutes.max(0) as u32,
            break_minutes: self.break_minutes.max(0) as u32,
        }
    }
}

pub async fn load_profiles(
    pool: &PgPool,
    employees: &[Uuid],
    from: Date,
    to_inclusive: Date,
) -> Result<HashMap<Uuid, Vec<ProfileSpan>>, ApiError> {
    let rows: Vec<ProfileSpan> = sqlx::query_as(
        "SELECT ewp.employee_id, lower(ewp.valid_during) AS valid_from,
                upper(ewp.valid_during) AS valid_to, wp.id AS profile_id, wp.code, wp.name,
                wp.paid_minutes, wp.meal_minutes, wp.break_minutes
         FROM employee_work_profiles ewp
         JOIN work_profiles wp ON wp.id = ewp.work_profile_id
         WHERE ewp.employee_id = ANY($1) AND ewp.valid_during && daterange($2, $3, '[]')",
    )
    .bind(employees)
    .bind(from)
    .bind(to_inclusive)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    let mut out: HashMap<Uuid, Vec<ProfileSpan>> = HashMap::new();
    for r in rows {
        out.entry(r.employee_id).or_default().push(r);
    }
    Ok(out)
}

pub fn profile_at(
    map: &HashMap<Uuid, Vec<ProfileSpan>>,
    employee: Uuid,
    d: Date,
) -> Option<&ProfileSpan> {
    map.get(&employee)?.iter().find(|p| p.covers(d))
}

/// Apertura efectiva por fecha para `unit` (calendario propio o heredado).
/// `None` = la unidad no tiene calendario ese día (distinto de `Closed`).
pub async fn openings(
    pool: &PgPool,
    h: &Hierarchy,
    unit: Uuid,
    dates: &[Date],
) -> Result<HashMap<Date, Option<Opening>>, ApiError> {
    let mut out: HashMap<Date, Option<Opening>> = dates.iter().map(|d| (*d, None)).collect();
    let (Some(&first), Some(&last)) = (dates.iter().min(), dates.iter().max()) else {
        return Ok(out);
    };
    let ua: Vec<(Uuid, Uuid, Date, Option<Date>)> = sqlx::query_as(
        "SELECT unit_id, calendar_id, lower(valid_during), upper(valid_during) FROM unit_calendars",
    )
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    let assignments = ua
        .into_iter()
        .map(|(u, c, from, to)| {
            Ok(UnitCalendar {
                unit: UnitId(u),
                calendar_id: c,
                validity: DateRange::new(from, to)?,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;
    let per_date: Vec<(Date, Option<Uuid>)> = dates
        .iter()
        .map(|&d| (d, resolve_calendar(UnitId(unit), d, h, &assignments)))
        .collect();
    let mut ids: Vec<Uuid> = per_date.iter().filter_map(|(_, c)| *c).collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Ok(out);
    }
    let tz: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, timezone FROM calendars WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_all(pool)
            .await
            .map_err(map_db)?;
    let hours: Vec<(Uuid, i16, i32, i32, Date, Option<Date>)> = sqlx::query_as(
        "SELECT calendar_id, weekday, (extract(epoch from opens_at) / 60)::int,
                (extract(epoch from closes_at) / 60)::int,
                lower(valid_during), upper(valid_during)
         FROM calendar_hours
         WHERE calendar_id = ANY($1) AND valid_during && daterange($2, $3, '[]')",
    )
    .bind(&ids)
    .bind(first)
    .bind(last)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    type ExceptionRow = (Uuid, Date, bool, Option<i32>, Option<i32>);
    let exceptions: Vec<ExceptionRow> = sqlx::query_as(
        "SELECT calendar_id, on_date, is_closed, (extract(epoch from opens_at) / 60)::int,
                (extract(epoch from closes_at) / 60)::int
         FROM calendar_exceptions
         WHERE calendar_id = ANY($1) AND on_date BETWEEN $2 AND $3",
    )
    .bind(&ids)
    .bind(first)
    .bind(last)
    .fetch_all(pool)
    .await
    .map_err(map_db)?;
    let mut calendars: HashMap<Uuid, Calendar> = tz
        .into_iter()
        .map(|(id, timezone)| {
            (
                id,
                Calendar {
                    id,
                    timezone,
                    hours: Vec::new(),
                    exceptions: Vec::new(),
                },
            )
        })
        .collect();
    for (cid, wd, o, c, from, to) in hours {
        if let Some(cal) = calendars.get_mut(&cid) {
            cal.hours.push(CalendarHours {
                weekday: u8::try_from(wd).map_err(|_| ApiError::internal())?,
                opens: lm(o)?,
                closes: lm(c)?,
                valid_from: Some(from),
                valid_to: to,
            });
        }
    }
    for (cid, on_date, closed, o, c) in exceptions {
        if let Some(cal) = calendars.get_mut(&cid) {
            let opening = match (closed, o, c) {
                (false, Some(o), Some(c)) => {
                    TimeRange::new(lm(o)?, lm(c)?).map_or(Opening::Closed, Opening::open)
                }
                _ => Opening::Closed,
            };
            cal.exceptions.push(CalendarException { on_date, opening });
        }
    }
    for (d, cid) in per_date {
        if let Some(cal) = cid.and_then(|c| calendars.get(&c)) {
            out.insert(d, Some(opening_for(cal, d)));
        }
    }
    Ok(out)
}

#[derive(FromRow)]
struct ShiftRow {
    id: Uuid,
    employee_id: Uuid,
    work_date: Date,
    start_min: i32,
    end_min: i32,
    modality: String,
    note: Option<String>,
    template_id: Option<Uuid>,
    revision: i32,
}

#[derive(FromRow)]
struct ActRow {
    id: Uuid,
    shift_id: Uuid,
    activity_id: Uuid,
    start_min: i32,
    end_min: i32,
}

/// Turnos con sus actividades en dos consultas (sin N+1). Filtros opcionales.
pub async fn load_shifts(
    conn: &mut PgConnection,
    version_id: Uuid,
    only_date: Option<Date>,
    only_shift: Option<Uuid>,
) -> Result<Vec<ShiftOut>, ApiError> {
    // Filtros opcionales como fragmentos de SQL (sin `$n IS NULL OR ...`): así el plan de la
    // consulta sin filtros es el mismo que mide QA (hash join por versión).
    let mut filter = String::new();
    let mut n = 1;
    if only_date.is_some() {
        n += 1;
        filter.push_str(&format!(" AND s.work_date = ${n}"));
    }
    if only_shift.is_some() {
        n += 1;
        filter.push_str(&format!(" AND s.id = ${n}"));
    }
    let shifts_sql = format!(
        "SELECT s.id, s.employee_id, s.work_date,
                (extract(epoch from s.start_time) / 60)::int AS start_min,
                (extract(epoch from s.end_time) / 60)::int AS end_min,
                s.modality, s.note, s.template_id, s.revision
         FROM shift_assignments s
         WHERE s.version_id = $1{filter}
         ORDER BY s.work_date, s.employee_id, s.start_time, s.id"
    );
    // Actividades unidas con sus turnos por versión: con ~6 000 turnos el hash join es mucho
    // más rápido que sondear el índice GiST con `shift_id = ANY(...)` (QA PERF-1).
    let acts_sql = format!(
        "SELECT a.id, a.shift_id, a.activity_id,
                (extract(epoch from a.start_time) / 60)::int AS start_min,
                (extract(epoch from a.end_time) / 60)::int AS end_min
         FROM activity_assignments a JOIN shift_assignments s ON s.id = a.shift_id
         WHERE s.version_id = $1{filter}
         ORDER BY a.shift_id, a.start_time, a.id"
    );
    let mut q1 = sqlx::query_as::<_, ShiftRow>(sqlx::AssertSqlSafe(shifts_sql)).bind(version_id);
    let mut q2 = sqlx::query_as::<_, ActRow>(sqlx::AssertSqlSafe(acts_sql)).bind(version_id);
    if let Some(d) = only_date {
        q1 = q1.bind(d);
        q2 = q2.bind(d);
    }
    if let Some(sid) = only_shift {
        q1 = q1.bind(sid);
        q2 = q2.bind(sid);
    }
    let shifts: Vec<ShiftRow> = q1.fetch_all(&mut *conn).await.map_err(map_db)?;
    let acts: Vec<ActRow> = q2.fetch_all(&mut *conn).await.map_err(map_db)?;
    let mut by_shift: HashMap<Uuid, Vec<ActivityOut>> = HashMap::new();
    for a in acts {
        by_shift.entry(a.shift_id).or_default().push(ActivityOut {
            id: a.id,
            activity_id: a.activity_id,
            start_time: lm(a.start_min)?,
            end_time: lm(a.end_min)?,
        });
    }
    shifts
        .into_iter()
        .map(|s| {
            Ok(ShiftOut {
                id: s.id,
                employee_id: s.employee_id,
                work_date: s.work_date,
                start_time: lm(s.start_min)?,
                end_time: lm(s.end_min)?,
                modality: s.modality,
                note: s.note,
                template_id: s.template_id,
                revision: s.revision,
                activities: by_shift.remove(&s.id).unwrap_or_default(),
            })
        })
        .collect()
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ProfileRef {
    pub id: Uuid,
    pub code: String,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeOut {
    pub id: Uuid,
    pub display_name: String,
    /// Equipo de la pertenencia principal en la unidad de la versión (última fecha del periodo
    /// en que pertenece); `null` si ya no pertenece a la unidad.
    pub team: Option<NamedRef>,
    pub is_supervisor: bool,
    /// `false` para quien tiene turnos en la versión pero ningún día del periodo pertenece
    /// a la unidad (ver hallazgo `employee_not_in_unit`).
    pub in_unit: bool,
    /// Perfil de jornada vigente hoy (acotado al periodo); `null` si no tiene.
    pub work_profile: Option<ProfileRef>,
}

/// Empleados de la versión: los que pertenecen a la unidad (subárbol) algún día del
/// periodo, más los que tienen turnos aunque ya no pertenezcan. Orden: nombre, id.
pub async fn load_employees(
    pool: &PgPool,
    h: &Hierarchy,
    meta: &VersionMeta,
    shifts: &[ShiftOut],
    today: Date,
) -> Result<Vec<EmployeeOut>, ApiError> {
    let dates = meta.dates();
    let members = memberships(pool, h, meta.unit_id, &dates, None).await?;
    // Última fecha del periodo en la que pertenece: determina equipo y rol mostrados.
    let mut latest: HashMap<Uuid, &MemberRow> = HashMap::new();
    for m in &members {
        match latest.get(&m.employee_id) {
            Some(cur) if cur.work_date >= m.work_date => {}
            _ => {
                latest.insert(m.employee_id, m);
            }
        }
    }
    let mut ids: Vec<Uuid> = latest.keys().copied().collect();
    for s in shifts {
        if !latest.contains_key(&s.employee_id) {
            ids.push(s.employee_id);
        }
    }
    ids.sort();
    ids.dedup();
    let team_ids: Vec<Uuid> = {
        let mut t: Vec<Uuid> = latest.values().map(|m| m.team_id).collect();
        t.sort();
        t.dedup();
        t
    };
    let names: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT id, display_name FROM employees WHERE id = ANY($1)")
            .bind(&ids)
            .fetch_all(pool)
            .await
            .map_err(map_db)?;
    let teams: HashMap<Uuid, String> =
        sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM teams WHERE id = ANY($1)")
            .bind(&team_ids)
            .fetch_all(pool)
            .await
            .map_err(map_db)?
            .into_iter()
            .collect();
    let last = meta.period_end.previous_day().unwrap_or(meta.period_start);
    let profiles = load_profiles(pool, &ids, meta.period_start, last).await?;
    let ref_date = today.clamp(meta.period_start, last);
    let mut out: Vec<EmployeeOut> = names
        .into_iter()
        .map(|(id, display_name)| {
            let m = latest.get(&id);
            EmployeeOut {
                id,
                display_name,
                team: m.and_then(|m| {
                    teams.get(&m.team_id).map(|n| NamedRef {
                        id: m.team_id,
                        name: n.clone(),
                    })
                }),
                is_supervisor: m.is_some_and(|m| m.is_supervisor),
                in_unit: m.is_some(),
                work_profile: profile_at(&profiles, id, ref_date).map(|p| ProfileRef {
                    id: p.profile_id,
                    code: p.code.clone(),
                    name: p.name.clone(),
                }),
            }
        })
        .collect();
    out.sort_by(|a, b| (&a.display_name, a.id).cmp(&(&b.display_name, b.id)));
    Ok(out)
}
