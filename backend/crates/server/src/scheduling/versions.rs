//! Versiones de horario: listado, creación (con copia), detalle y descarte (S2-05).

use crate::platform::request::ApiPath as Path;
use std::collections::{HashMap, HashSet};

use aquaplan_core::schedule::validate_shift;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::{Date, Duration};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::findings::{first_error_code, shift_input};
use super::support::{
    EmployeeOut, ScheduleError, ShiftOut, VERSION_SELECT, VersionOut, authorize, clean_reason,
    clean_text, fetch_version, field_error, load_catalog, load_employees, load_hierarchy,
    load_profiles, load_shifts, map_db, memberships, not_editable, openings, profile_at,
    revision_conflict,
};
use crate::{
    audit::{self, AuditEntry},
    identity::{
        CurrentUser,
        authz::{Visibility, has_permission, today, visible_unit_ids},
    },
    platform::{
        error::ApiError,
        request::{ValidJson, ValidQuery},
        state::AppState,
    },
};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    /// Solo versiones de esa unidad (coincidencia directa).
    pub unit_id: Option<Uuid>,
    /// Versiones cuyo periodo incluye algún día en `[from, to]` (ambos inclusivos).
    pub from: Option<Date>,
    pub to: Option<Date>,
    /// `draft`, `in_review`, `published`, `superseded`, `discarded`.
    pub status: Option<String>,
    /// `plan` o `scenario`.
    pub kind: Option<String>,
}

const STATUSES: [&str; 5] = ["draft", "in_review", "published", "superseded", "discarded"];

/// GET /schedules
#[utoipa::path(get, path = "/api/v1/schedules", tag = "schedules", params(ListQuery),
    responses((status = 200, body = [VersionOut]), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<ListQuery>,
) -> Result<Json<Vec<VersionOut>>, ScheduleError> {
    if q.status.as_deref().is_some_and(|s| !STATUSES.contains(&s)) {
        return Err(field_error("status", "invalid", "Estado desconocido.").into());
    }
    if q.kind
        .as_deref()
        .is_some_and(|k| !["plan", "scenario"].contains(&k))
    {
        return Err(field_error("kind", "invalid", "Tipo desconocido.").into());
    }
    let at = today(&state.pool, &state.config.timezone).await?;
    let vis = visible_unit_ids(&user, "schedule.read", at, &state.pool).await?;
    if vis.is_empty() {
        return Err(ApiError::forbidden().into());
    }
    if q.unit_id.is_some_and(|u| !vis.contains(u)) {
        return Err(ApiError::not_found().into());
    }
    let (all, ids): (bool, Vec<Uuid>) = match vis {
        Visibility::All => (true, Vec::new()),
        Visibility::Units(s) => (false, s.into_iter().collect()),
    };
    let rows = sqlx::query_as::<_, super::support::VersionRow>(sqlx::AssertSqlSafe(format!(
        "{VERSION_SELECT}
         WHERE ($1::bool OR v.unit_id = ANY($2::uuid[]))
           AND ($3::uuid IS NULL OR v.unit_id = $3)
           AND ($4::date IS NULL OR upper(v.period) > $4)
           AND ($5::date IS NULL OR lower(v.period) <= $5)
           AND ($6::text IS NULL OR v.status = $6)
           AND ($7::text IS NULL OR v.kind = $7)
         ORDER BY lower(v.period) DESC, v.created_at DESC, v.id"
    )))
    .bind(all)
    .bind(ids)
    .bind(q.unit_id)
    .bind(q.from)
    .bind(q.to)
    .bind(q.status)
    .bind(q.kind)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateVersion {
    pub unit_id: Uuid,
    pub period_start: Date,
    /// 1..=42.
    pub days: i32,
    /// `plan` o `scenario`.
    pub kind: String,
    pub label: String,
    /// Copia turnos y actividades de otra versión visible, desplazando las fechas.
    pub copy_from_version_id: Option<Uuid>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Skipped {
    pub employee_id: Uuid,
    pub employee_name: String,
    /// Fecha del turno ya desplazada al nuevo periodo.
    pub work_date: Option<Date>,
    /// `employee_not_in_unit`, `date_outside_period` o el primer código de error de validación
    /// que haría rechazar el turno copiado (p. ej. `closed_day`, `meal_minutes_mismatch`).
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CreateResult {
    pub version: VersionOut,
    pub skipped: Vec<Skipped>,
}

/// POST /schedules
#[utoipa::path(post, path = "/api/v1/schedules", tag = "schedules", request_body = CreateVersion,
    responses((status = 201, body = CreateResult), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateVersion>,
) -> Result<(StatusCode, Json<CreateResult>), ScheduleError> {
    if !(1..=42).contains(&b.days) {
        return Err(field_error("days", "out_of_range", "Debe estar entre 1 y 42.").into());
    }
    if !["plan", "scenario"].contains(&b.kind.as_str()) {
        return Err(field_error("kind", "invalid", "Debe ser plan o scenario.").into());
    }
    let label = clean_text("label", &b.label, 200)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let at = today(&state.pool, &state.config.timezone).await?;
    if !has_permission(&user, "schedule.read", Some(b.unit_id), at, &state.pool).await? {
        return Err(ApiError::not_found().into());
    }
    if !has_permission(&user, "schedule.write", Some(b.unit_id), at, &state.pool).await? {
        return Err(ApiError::forbidden().into());
    }
    let active: Option<bool> =
        sqlx::query_scalar("SELECT valid_during @> $2::date FROM org_units WHERE id = $1")
            .bind(b.unit_id)
            .bind(b.period_start)
            .fetch_optional(&state.pool)
            .await
            .map_err(map_db)?;
    match active {
        None => return Err(ApiError::not_found().into()),
        Some(false) => {
            return Err(field_error(
                "unit_id",
                "not_active",
                "La unidad no está vigente al inicio del periodo.",
            )
            .into());
        }
        Some(true) => {}
    }
    let period_end = b
        .period_start
        .checked_add(Duration::days(i64::from(b.days)))
        .ok_or_else(|| field_error("period_start", "invalid", "Fecha fuera de rango."))?;
    let source = match b.copy_from_version_id {
        Some(src) => Some(authorize(&state, &user, src, false).await?),
        None => None,
    };

    // Plan de copia (lectura previa; la inserción es un solo bloque transaccional).
    struct CopyPlan {
        src_ids: Vec<Uuid>,
        new_ids: Vec<Uuid>,
        new_dates: Vec<Date>,
        skipped: Vec<Skipped>,
    }
    let plan = match &source {
        None => None,
        Some(src) => {
            let offset = (b.period_start - src.period_start).whole_days();
            let mut conn = state.pool.acquire().await.map_err(map_db)?;
            let rows = load_shifts(&mut conn, src.id, None, None).await?;
            drop(conn);
            let shifted: Vec<Option<Date>> = rows
                .iter()
                .map(|r| {
                    r.work_date
                        .checked_add(Duration::days(offset))
                        .filter(|d| *d >= b.period_start && *d < period_end)
                })
                .collect();
            let mut dates: Vec<Date> = shifted.iter().flatten().copied().collect();
            dates.sort();
            dates.dedup();
            let mut emps: Vec<Uuid> = rows.iter().map(|r| r.employee_id).collect();
            emps.sort();
            emps.dedup();
            let names: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
                "SELECT id, display_name FROM employees WHERE id = ANY($1)",
            )
            .bind(&emps)
            .fetch_all(&state.pool)
            .await
            .map_err(map_db)?
            .into_iter()
            .collect();
            let h = load_hierarchy(&state.pool).await?;
            let (members, catalog, open) = tokio::try_join!(
                memberships(&state.pool, &h, b.unit_id, &dates, Some(&emps)),
                load_catalog(&state.pool),
                openings(&state.pool, &h, b.unit_id, &dates),
            )?;
            let profiles = match (dates.first(), dates.last()) {
                (Some(&f), Some(&l)) => load_profiles(&state.pool, &emps, f, l).await?,
                _ => HashMap::new(),
            };
            let ok: HashSet<(Uuid, Date)> = members
                .iter()
                .map(|m| (m.employee_id, m.work_date))
                .collect();
            let mut p = CopyPlan {
                src_ids: Vec::new(),
                new_ids: Vec::new(),
                new_dates: Vec::new(),
                skipped: Vec::new(),
            };
            let mut rows_sorted: Vec<_> = rows.iter().zip(shifted).collect();
            rows_sorted.sort_by_key(|(r, nd)| (*nd, names.get(&r.employee_id), r.id));
            for (r, nd) in rows_sorted {
                let name = names.get(&r.employee_id).cloned().unwrap_or_default();
                let skip = |code: String, date: Option<Date>| Skipped {
                    employee_id: r.employee_id,
                    employee_name: name.clone(),
                    work_date: date,
                    code,
                };
                let Some(d) = nd else {
                    p.skipped.push(skip("date_outside_period".into(), None));
                    continue;
                };
                if !ok.contains(&(r.employee_id, d)) {
                    p.skipped.push(skip("employee_not_in_unit".into(), Some(d)));
                    continue;
                }
                // Misma regla que el guardado individual (ADR-033): sin errores.
                let mut input = shift_input(r);
                input.work_date = d;
                input.id = None;
                let profile = profile_at(&profiles, r.employee_id, d).map(|x| x.to_core());
                let opening = open.get(&d).copied().flatten();
                if let Some(code) =
                    first_error_code(&validate_shift(&input, &catalog, profile.as_ref(), opening))
                {
                    p.skipped.push(skip(code.to_owned(), Some(d)));
                    continue;
                }
                p.src_ids.push(r.id);
                p.new_ids.push(Uuid::now_v7());
                p.new_dates.push(d);
            }
            Some(p)
        }
    };

    let mut tx = state.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO schedule_versions (unit_id, period, kind, status, base_version_id, label,
                                        created_by, status_changed_by)
         VALUES ($1, daterange($2::date, $3::date), $4, 'draft', $5, $6, $7, $7) RETURNING id",
    )
    .bind(b.unit_id)
    .bind(b.period_start)
    .bind(period_end)
    .bind(&b.kind)
    .bind(b.copy_from_version_id)
    .bind(&label)
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    let mut skipped = Vec::new();
    let mut copied = 0usize;
    if let Some(p) = plan {
        if !p.src_ids.is_empty() {
            sqlx::query(
                "INSERT INTO shift_assignments (id, version_id, employee_id, work_date, start_time,
                        end_time, modality, note, template_id)
                 SELECT m.new_id, $1, s.employee_id, m.new_date, s.start_time, s.end_time,
                        s.modality, s.note, s.template_id
                 FROM unnest($2::uuid[], $3::uuid[], $4::date[]) AS m(src_id, new_id, new_date)
                 JOIN shift_assignments s ON s.id = m.src_id",
            )
            .bind(id)
            .bind(&p.src_ids)
            .bind(&p.new_ids)
            .bind(&p.new_dates)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time)
                 SELECT m.new_id, a.activity_id, a.start_time, a.end_time
                 FROM unnest($1::uuid[], $2::uuid[]) AS m(src_id, new_id)
                 JOIN activity_assignments a ON a.shift_id = m.src_id",
            )
            .bind(&p.src_ids)
            .bind(&p.new_ids)
            .execute(&mut *tx)
            .await?;
        }
        copied = p.src_ids.len();
        skipped = p.skipped;
    }
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.create",
        "schedule_version",
        Some(id),
    );
    e.scope_unit_id = Some(b.unit_id);
    e.after = Some(json!({
        "unit_id": b.unit_id, "period_start": b.period_start, "days": b.days, "kind": b.kind,
        "label": label, "copy_from_version_id": b.copy_from_version_id,
        "shifts_copied": copied, "skipped": skipped.len(),
    }));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let version = fetch_version(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(CreateResult { version, skipped })))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VersionDetail {
    pub version: VersionOut,
    pub employees: Vec<EmployeeOut>,
    pub shifts: Vec<ShiftOut>,
}

/// GET /schedules/{id}
#[utoipa::path(get, path = "/api/v1/schedules/{id}", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    responses((status = 200, body = VersionDetail), (status = 401, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Json<VersionDetail>, ScheduleError> {
    let meta = authorize(&state, &user, id, false).await?;
    let at = today(&state.pool, &state.config.timezone).await?;
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let version = fetch_version(&mut conn, id).await?;
    let shifts = load_shifts(&mut conn, id, None, None).await?;
    drop(conn);
    let h = load_hierarchy(&state.pool).await?;
    let employees = load_employees(&state.pool, &h, &meta, &shifts, at).await?;
    Ok(Json(VersionDetail {
        version,
        employees,
        shifts,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DiscardBody {
    pub revision: i32,
    pub reason: Option<String>,
}

/// POST /schedules/{id}/discard
#[utoipa::path(post, path = "/api/v1/schedules/{id}/discard", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    request_body = DiscardBody,
    responses((status = 200, body = VersionOut), (status = 403, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "version_not_editable, revision_conflict", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn discard(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<DiscardBody>,
) -> Result<Json<VersionOut>, ScheduleError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let meta = authorize(&state, &user, id, true).await?;
    let mut tx = state.pool.begin().await?;
    let cur: Option<(String, i32)> =
        sqlx::query_as("SELECT status, revision FROM schedule_versions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let (status, revision) = cur.ok_or_else(ApiError::not_found)?;
    if status != "draft" {
        return Err(not_editable().into());
    }
    if revision != b.revision {
        return Err(revision_conflict().into());
    }
    sqlx::query(
        "UPDATE schedule_versions SET status = 'discarded', revision = revision + 1,
                status_changed_at = now(), status_changed_by = $2 WHERE id = $1",
    )
    .bind(id)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.discard",
        "schedule_version",
        Some(id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.before = Some(json!({"status": "draft", "revision": revision}));
    e.after = Some(json!({"status": "discarded", "revision": revision + 1}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let version = fetch_version(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(version))
}
