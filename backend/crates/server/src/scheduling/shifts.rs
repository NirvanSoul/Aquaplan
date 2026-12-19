//! Turnos: alta, reemplazo, baja y operación en bloque (S2-06).
//!
//! Los errores de integridad (`validate_shift` + pertenencia + periodo) bloquean con
//! 400 `validation_failed`; los avisos se devuelven con el turno guardado. Los solapes y
//! la inmutabilidad los garantiza además la BD (23P01 → 409 `shift_overlap`, AQ001 →
//! 409 `version_not_editable`).

use crate::platform::request::ApiPath as Path;
use std::collections::{HashMap, HashSet};

use aquaplan_core::schedule::{
    ActivityInput, Finding, FindingCode, LocalMinute, ShiftInput, TimeRange, validate_shift,
};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{
    findings::{first_error_code, not_in_unit_finding},
    support::{
        FindingDto, ScheduleError, ShiftOut, VersionMeta, app_finding, authorize, clean_reason,
        field_error, lm, load_catalog, load_hierarchy, load_profiles, load_shifts, map_db,
        memberships, openings, profile_at, revision_conflict,
    },
};
use crate::{
    audit::{self, AuditEntry},
    identity::CurrentUser,
    platform::{
        error::{ApiError, FieldError},
        request::{ValidJson, ValidQuery},
        state::AppState,
    },
};

const MAX_ACTIVITIES: usize = 100;
const MAX_BULK_EMPLOYEES: usize = 1000;
const MAX_BULK_DATES: usize = 42;
const MAX_BULK_SHIFTS: usize = 10_000;

#[derive(Debug, Deserialize, ToSchema)]
pub struct ActivityBody {
    pub activity_id: Uuid,
    /// `HH:MM` (sin segundos).
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "12:30")]
    pub end_time: LocalMinute,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ShiftBody {
    pub employee_id: Uuid,
    pub work_date: Date,
    /// `HH:MM`; el turno no cruza medianoche (`24:00` no se admite).
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "17:30")]
    pub end_time: LocalMinute,
    /// `onsite` o `remote`.
    pub modality: String,
    /// Hasta 200 caracteres; sin datos sensibles.
    pub note: Option<String>,
    pub template_id: Option<Uuid>,
    #[serde(default)]
    pub activities: Vec<ActivityBody>,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateShiftBody {
    #[serde(flatten)]
    pub shift: ShiftBody,
    /// Revisión del turno que se editó (concurrencia optimista).
    pub revision: i32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ShiftResult {
    pub shift: ShiftOut,
    /// Avisos (no bloqueantes) del turno guardado.
    pub findings: Vec<FindingDto>,
}

/// Valida forma y reglas; devuelve los avisos o `validation_failed` con todos los hallazgos.
async fn check_shift(
    state: &AppState,
    meta: &VersionMeta,
    b: &ShiftBody,
    shift_id: Option<Uuid>,
) -> Result<(Vec<Finding>, Option<String>), ScheduleError> {
    if !["onsite", "remote"].contains(&b.modality.as_str()) {
        return Err(field_error("modality", "invalid", "Debe ser onsite o remote.").into());
    }
    if b.activities.len() > MAX_ACTIVITIES {
        return Err(field_error("activities", "too_many", "Máximo 100 actividades.").into());
    }
    if b.end_time.minutes() >= 1440 {
        return Err(field_error(
            "end_time",
            "out_of_range",
            "El turno no puede terminar a las 24:00 (no cruza medianoche).",
        )
        .into());
    }
    if b.activities.iter().any(|a| a.end_time.minutes() >= 1440) {
        return Err(field_error(
            "activities",
            "out_of_range",
            "Una actividad no puede terminar a las 24:00.",
        )
        .into());
    }
    let note = match b.note.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(n) if n.chars().count() > 200 => {
            return Err(field_error("note", "too_long", "Máximo 200 caracteres.").into());
        }
        Some(n) => Some(n.to_owned()),
    };
    if let Some(t) = b.template_id {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM shift_templates WHERE id = $1)")
                .bind(t)
                .fetch_one(&state.pool)
                .await
                .map_err(map_db)?;
        if !exists {
            return Err(field_error("template_id", "not_found", "La plantilla no existe.").into());
        }
    }
    let input = ShiftInput {
        id: shift_id,
        employee_id: b.employee_id,
        work_date: b.work_date,
        range: TimeRange {
            start: b.start_time,
            end: b.end_time,
        },
        activities: b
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
    };
    let mut findings = Vec::new();
    if !meta.in_period(b.work_date) {
        findings.push(app_finding(
            FindingCode::DateOutsidePeriod,
            "La fecha queda fuera del periodo de la versión.",
            shift_id,
            b.employee_id,
            b.work_date,
            Some("work_date"),
        ));
    }
    let hierarchy = load_hierarchy(&state.pool).await?;
    let dates = [b.work_date];
    let emp = [b.employee_id];
    let (catalog, profiles, members, open) = tokio::try_join!(
        load_catalog(&state.pool),
        load_profiles(&state.pool, &emp, b.work_date, b.work_date),
        memberships(&state.pool, &hierarchy, meta.unit_id, &dates, Some(&emp)),
        openings(&state.pool, &hierarchy, meta.unit_id, &dates),
    )?;
    let profile = profile_at(&profiles, b.employee_id, b.work_date).map(|p| p.to_core());
    let opening = open.get(&b.work_date).copied().flatten();
    findings.extend(validate_shift(&input, &catalog, profile.as_ref(), opening));
    if members.is_empty() {
        findings.push(not_in_unit_finding(shift_id, b.employee_id, b.work_date));
    }
    if findings.iter().any(Finding::is_error) {
        return Err(ScheduleError::Validation(
            findings.into_iter().map(Into::into).collect(),
        ));
    }
    Ok((findings, note))
}

async fn insert_activities(
    conn: &mut PgConnection,
    shift_id: Uuid,
    acts: &[ActivityBody],
) -> Result<(), sqlx::Error> {
    if acts.is_empty() {
        return Ok(());
    }
    let ids: Vec<Uuid> = acts.iter().map(|a| a.activity_id).collect();
    let st: Vec<i32> = acts
        .iter()
        .map(|a| i32::from(a.start_time.minutes()))
        .collect();
    let en: Vec<i32> = acts
        .iter()
        .map(|a| i32::from(a.end_time.minutes()))
        .collect();
    sqlx::query(
        "INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time)
         SELECT $1, t.a, TIME '00:00' + make_interval(mins => t.s),
                TIME '00:00' + make_interval(mins => t.e)
         FROM unnest($2::uuid[], $3::int[], $4::int[]) AS t(a, s, e)",
    )
    .bind(shift_id)
    .bind(ids)
    .bind(st)
    .bind(en)
    .execute(conn)
    .await?;
    Ok(())
}

fn summary(b: &ShiftBody, note: &Option<String>) -> serde_json::Value {
    json!({
        "employee_id": b.employee_id, "work_date": b.work_date,
        "start_time": b.start_time.to_string(), "end_time": b.end_time.to_string(),
        "modality": b.modality, "has_note": note.is_some(), "template_id": b.template_id,
        "activities": b.activities.len(),
    })
}

/// POST /schedules/{id}/shifts
#[utoipa::path(post, path = "/api/v1/schedules/{id}/shifts", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    request_body = ShiftBody,
    responses((status = 201, body = ShiftResult),
        (status = 400, description = "validation_failed (con `findings`), validation_error", body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "version_not_editable, shift_overlap", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<ShiftBody>,
) -> Result<(StatusCode, Json<ShiftResult>), ScheduleError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let meta = authorize(&state, &user, id, true).await?;
    meta.ensure_draft()?;
    let (findings, note) = check_shift(&state, &meta, &b, None).await?;
    let mut tx = state.pool.begin().await?;
    let shift_id: Uuid = sqlx::query_scalar(
        "INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time,
                modality, note, template_id)
         VALUES ($1, $2, $3, TIME '00:00' + make_interval(mins => $4::int),
                 TIME '00:00' + make_interval(mins => $5::int), $6, $7, $8) RETURNING id",
    )
    .bind(id)
    .bind(b.employee_id)
    .bind(b.work_date)
    .bind(i32::from(b.start_time.minutes()))
    .bind(i32::from(b.end_time.minutes()))
    .bind(&b.modality)
    .bind(&note)
    .bind(b.template_id)
    .fetch_one(&mut *tx)
    .await?;
    insert_activities(&mut tx, shift_id, &b.activities).await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.shift.create",
        "shift_assignment",
        Some(shift_id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.after = Some(json!({"version_id": id, "shift": summary(&b, &note)}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let shift = load_shifts(&mut tx, id, None, Some(shift_id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(ShiftResult {
            shift,
            findings: findings.into_iter().map(Into::into).collect(),
        }),
    ))
}

/// Bloquea la fila del turno y devuelve (revisión, resumen previo); 404 si no existe en la versión.
async fn lock_shift(
    conn: &mut PgConnection,
    version: Uuid,
    shift: Uuid,
    revision: i32,
) -> Result<serde_json::Value, ScheduleError> {
    let row: Option<(i32, Uuid, Date, i32, i32, String)> = sqlx::query_as(
        "SELECT revision, employee_id, work_date,
                (extract(epoch from start_time) / 60)::int, (extract(epoch from end_time) / 60)::int,
                modality
         FROM shift_assignments WHERE id = $1 AND version_id = $2 FOR UPDATE",
    )
    .bind(shift)
    .bind(version)
    .fetch_optional(conn)
    .await?;
    let (rev, emp, date, st, en, modality) = row.ok_or_else(ApiError::not_found)?;
    if rev != revision {
        return Err(revision_conflict().into());
    }
    Ok(json!({
        "revision": rev, "employee_id": emp, "work_date": date,
        "start_time": lm(st)?.to_string(), "end_time": lm(en)?.to_string(), "modality": modality,
    }))
}

/// PUT /schedules/{id}/shifts/{shift_id}
#[utoipa::path(put, path = "/api/v1/schedules/{id}/shifts/{shift_id}", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión"),
        ("shift_id" = Uuid, Path, description = "Identificador del turno")),
    request_body = UpdateShiftBody,
    responses((status = 200, body = ShiftResult),
        (status = 400, description = "validation_failed (con `findings`), validation_error", body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "revision_conflict, version_not_editable, shift_overlap", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn replace(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, shift_id)): Path<(Uuid, Uuid)>,
    ValidJson(u): ValidJson<UpdateShiftBody>,
) -> Result<Json<ShiftResult>, ScheduleError> {
    let b = &u.shift;
    let reason = clean_reason(b.reason.as_deref())?;
    let meta = authorize(&state, &user, id, true).await?;
    meta.ensure_draft()?;
    let (findings, note) = check_shift(&state, &meta, b, Some(shift_id)).await?;
    let mut tx = state.pool.begin().await?;
    let before = lock_shift(&mut tx, id, shift_id, u.revision).await?;
    let updated = sqlx::query(
        "UPDATE shift_assignments SET employee_id = $3, work_date = $4,
                start_time = TIME '00:00' + make_interval(mins => $5::int),
                end_time = TIME '00:00' + make_interval(mins => $6::int),
                modality = $7, note = $8, template_id = $9,
                revision = revision + 1, updated_at = now()
         WHERE id = $1 AND version_id = $2 AND revision = $10",
    )
    .bind(shift_id)
    .bind(id)
    .bind(b.employee_id)
    .bind(b.work_date)
    .bind(i32::from(b.start_time.minutes()))
    .bind(i32::from(b.end_time.minutes()))
    .bind(&b.modality)
    .bind(&note)
    .bind(b.template_id)
    .bind(u.revision)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if updated == 0 {
        return Err(revision_conflict().into());
    }
    sqlx::query("DELETE FROM activity_assignments WHERE shift_id = $1")
        .bind(shift_id)
        .execute(&mut *tx)
        .await?;
    insert_activities(&mut tx, shift_id, &b.activities).await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.shift.update",
        "shift_assignment",
        Some(shift_id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.before = Some(json!({"version_id": id, "shift": before}));
    e.after = Some(json!({"version_id": id, "shift": summary(b, &note)}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let shift = load_shifts(&mut tx, id, None, Some(shift_id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    // Los triggers diferidos (AQ003) fallan aquí; `?` los convierte con `map_db`.
    tx.commit().await?;
    Ok(Json(ShiftResult {
        shift,
        findings: findings.into_iter().map(Into::into).collect(),
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DeleteQuery {
    /// Revisión del turno que se va a borrar.
    pub revision: i32,
    pub reason: Option<String>,
}

/// DELETE /schedules/{id}/shifts/{shift_id}?revision=
#[utoipa::path(delete, path = "/api/v1/schedules/{id}/shifts/{shift_id}", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión"),
        ("shift_id" = Uuid, Path, description = "Identificador del turno"), DeleteQuery),
    responses((status = 204, description = "Turno borrado"), (status = 403, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "revision_conflict, version_not_editable", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((id, shift_id)): Path<(Uuid, Uuid)>,
    ValidQuery(q): ValidQuery<DeleteQuery>,
) -> Result<StatusCode, ScheduleError> {
    let reason = clean_reason(q.reason.as_deref())?;
    let meta = authorize(&state, &user, id, true).await?;
    meta.ensure_draft()?;
    let mut tx = state.pool.begin().await?;
    let before = lock_shift(&mut tx, id, shift_id, q.revision).await?;
    sqlx::query("DELETE FROM shift_assignments WHERE id = $1 AND version_id = $2")
        .bind(shift_id)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.shift.delete",
        "shift_assignment",
        Some(shift_id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.before = Some(json!({"version_id": id, "shift": before}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// -------------------------------------------------------------------- bloque

#[derive(Debug, Deserialize, ToSchema)]
pub struct BulkBody {
    pub template_id: Uuid,
    /// ≤ 1000.
    pub employee_ids: Vec<Uuid>,
    /// ≤ 42 fechas dentro del periodo; empleados × fechas ≤ 10 000.
    pub dates: Vec<Date>,
    /// `skip`: omite a quien ya tiene turnos ese día; `replace`: sustituye todos sus turnos del día.
    pub on_existing: String,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BulkSkipped {
    pub employee_id: Uuid,
    pub work_date: Date,
    /// `employee_not_in_unit`, `shift_exists` o el primer código de error de validación del
    /// turno que se habría creado (`closed_day`, `meal_minutes_mismatch`, …).
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BulkResult {
    pub created: usize,
    pub replaced: usize,
    pub skipped: Vec<BulkSkipped>,
}

fn bulk_limit(field: &str, message: &str) -> ScheduleError {
    ScheduleError::Api(ApiError::validation(
        "La operación en bloque supera los límites.",
        vec![FieldError {
            field: field.into(),
            code: "limit_exceeded".into(),
            message: message.into(),
        }],
    ))
}

/// POST /schedules/{id}/shifts/bulk
#[utoipa::path(post, path = "/api/v1/schedules/{id}/shifts/bulk", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    request_body = BulkBody,
    responses((status = 200, body = BulkResult),
        (status = 400, description = "validation_error (límites, fechas), validation_failed (plantilla)", body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "version_not_editable, shift_overlap", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn bulk(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<BulkBody>,
) -> Result<Json<BulkResult>, ScheduleError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let replace = match b.on_existing.as_str() {
        "skip" => false,
        "replace" => true,
        _ => {
            return Err(field_error("on_existing", "invalid", "Debe ser skip o replace.").into());
        }
    };
    if b.employee_ids.is_empty() || b.dates.is_empty() {
        return Err(field_error("employee_ids", "required", "Indica empleados y fechas.").into());
    }
    if b.employee_ids.len() > MAX_BULK_EMPLOYEES {
        return Err(bulk_limit("employee_ids", "Máximo 1000 empleados."));
    }
    if b.dates.len() > MAX_BULK_DATES {
        return Err(bulk_limit("dates", "Máximo 42 fechas."));
    }
    let mut employees = b.employee_ids.clone();
    employees.sort();
    employees.dedup();
    let mut dates = b.dates.clone();
    dates.sort();
    dates.dedup();
    if employees.len() * dates.len() > MAX_BULK_SHIFTS {
        return Err(bulk_limit(
            "employee_ids",
            "Máximo 10 000 turnos por operación.",
        ));
    }
    let meta = authorize(&state, &user, id, true).await?;
    meta.ensure_draft()?;
    if let Some(i) = dates.iter().position(|d| !meta.in_period(*d)) {
        return Err(field_error(
            &format!("dates[{i}]"),
            "outside_period",
            "La fecha queda fuera del periodo de la versión.",
        )
        .into());
    }

    // Plantilla: activa y válida como turno.
    let tpl: Option<(bool, Option<String>, i32, i32)> = sqlx::query_as(
        "SELECT active, modality, (extract(epoch from start_time) / 60)::int,
                (extract(epoch from end_time) / 60)::int
         FROM shift_templates WHERE id = $1",
    )
    .bind(b.template_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(map_db)?;
    let (active, modality, t_start, t_end) = tpl.ok_or_else(|| {
        ScheduleError::Api(field_error(
            "template_id",
            "not_found",
            "La plantilla no existe.",
        ))
    })?;
    if !active {
        return Err(
            field_error("template_id", "inactive", "La plantilla está desactivada.").into(),
        );
    }
    let modality = modality.unwrap_or_else(|| "onsite".to_owned());
    let t_acts: Vec<(Uuid, i32, i32)> = sqlx::query_as(
        "SELECT activity_id, (extract(epoch from start_time) / 60)::int,
                (extract(epoch from end_time) / 60)::int
         FROM shift_template_activities WHERE template_id = $1 ORDER BY start_time",
    )
    .bind(b.template_id)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    let catalog = load_catalog(&state.pool).await?;
    let probe = ShiftInput {
        id: None,
        employee_id: Uuid::nil(),
        work_date: dates[0],
        range: TimeRange {
            start: lm(t_start)?,
            end: lm(t_end)?,
        },
        activities: t_acts
            .iter()
            .map(|(a, s, e)| {
                Ok(ActivityInput {
                    activity_id: *a,
                    range: TimeRange {
                        start: lm(*s)?,
                        end: lm(*e)?,
                    },
                })
            })
            .collect::<Result<_, ApiError>>()?,
    };
    let errors: Vec<Finding> = validate_shift(&probe, &catalog, None, None)
        .into_iter()
        .filter(Finding::is_error)
        .collect();
    if !errors.is_empty() {
        return Err(ScheduleError::Validation(
            errors.into_iter().map(Into::into).collect(),
        ));
    }

    // Clasificación por conjuntos: pertenencia y turnos existentes.
    let hierarchy = load_hierarchy(&state.pool).await?;
    let members = memberships(
        &state.pool,
        &hierarchy,
        meta.unit_id,
        &dates,
        Some(&employees),
    )
    .await?;
    let in_unit: HashSet<(Uuid, Date)> = members
        .iter()
        .map(|m| (m.employee_id, m.work_date))
        .collect();
    let existing_rows: Vec<(Uuid, Uuid, Date)> = sqlx::query_as(
        "SELECT id, employee_id, work_date FROM shift_assignments
         WHERE version_id = $1 AND employee_id = ANY($2) AND work_date = ANY($3)",
    )
    .bind(id)
    .bind(&employees)
    .bind(&dates)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    let mut existing: HashMap<(Uuid, Date), Vec<Uuid>> = HashMap::new();
    for (sid, e, d) in existing_rows {
        existing.entry((e, d)).or_default().push(sid);
    }
    let first = dates[0];
    let last = dates[dates.len() - 1];
    let (profiles, open) = tokio::try_join!(
        load_profiles(&state.pool, &employees, first, last),
        openings(&state.pool, &hierarchy, meta.unit_id, &dates),
    )?;
    let mut skipped = Vec::new();
    let mut to_delete: Vec<Uuid> = Vec::new();
    let (mut new_ids, mut new_emps, mut new_dates) = (Vec::new(), Vec::new(), Vec::new());
    let mut replaced = 0usize;
    for &e in &employees {
        for &d in &dates {
            let mut skip = |code: &str| {
                skipped.push(BulkSkipped {
                    employee_id: e,
                    work_date: d,
                    code: code.to_owned(),
                });
            };
            if !in_unit.contains(&(e, d)) {
                skip("employee_not_in_unit");
                continue;
            }
            let old = existing.get(&(e, d));
            if old.is_some() && !replace {
                skip("shift_exists");
                continue;
            }
            // Misma regla que el guardado individual (ADR-033): un turno con errores no se
            // crea; con `replace` se conserva el existente.
            let mut cand = probe.clone();
            cand.employee_id = e;
            cand.work_date = d;
            let profile = profile_at(&profiles, e, d).map(|p| p.to_core());
            let opening = open.get(&d).copied().flatten();
            if let Some(code) =
                first_error_code(&validate_shift(&cand, &catalog, profile.as_ref(), opening))
            {
                skip(code);
                continue;
            }
            if let Some(old) = old {
                to_delete.extend(old);
                replaced += 1;
            }
            new_ids.push(Uuid::now_v7());
            new_emps.push(e);
            new_dates.push(d);
        }
    }
    let created = new_ids.len() - replaced;

    let mut tx = state.pool.begin().await?;
    if !to_delete.is_empty() {
        sqlx::query("DELETE FROM shift_assignments WHERE id = ANY($1) AND version_id = $2")
            .bind(&to_delete)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    if !new_ids.is_empty() {
        sqlx::query(
            "INSERT INTO shift_assignments (id, version_id, employee_id, work_date, start_time,
                    end_time, modality, template_id)
             SELECT t.id, $1, t.emp, t.d, TIME '00:00' + make_interval(mins => $5::int),
                    TIME '00:00' + make_interval(mins => $6::int), $7, $8
             FROM unnest($2::uuid[], $3::uuid[], $4::date[]) AS t(id, emp, d)",
        )
        .bind(id)
        .bind(&new_ids)
        .bind(&new_emps)
        .bind(&new_dates)
        .bind(t_start)
        .bind(t_end)
        .bind(&modality)
        .bind(b.template_id)
        .execute(&mut *tx)
        .await?;
        if !t_acts.is_empty() {
            let a_ids: Vec<Uuid> = t_acts.iter().map(|a| a.0).collect();
            let a_st: Vec<i32> = t_acts.iter().map(|a| a.1).collect();
            let a_en: Vec<i32> = t_acts.iter().map(|a| a.2).collect();
            sqlx::query(
                "INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time)
                 SELECT s.id, a.act, TIME '00:00' + make_interval(mins => a.st),
                        TIME '00:00' + make_interval(mins => a.en)
                 FROM unnest($1::uuid[]) AS s(id)
                 CROSS JOIN unnest($2::uuid[], $3::int[], $4::int[]) AS a(act, st, en)",
            )
            .bind(&new_ids)
            .bind(&a_ids)
            .bind(&a_st)
            .bind(&a_en)
            .execute(&mut *tx)
            .await?;
        }
    }
    let not_in_unit = skipped
        .iter()
        .filter(|s| s.code == "employee_not_in_unit")
        .count();
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.shift.bulk",
        "schedule_version",
        Some(id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.after = Some(json!({
        "template_id": b.template_id, "on_existing": b.on_existing,
        "employees": employees.len(), "dates": dates.len(),
        "created": created, "replaced": replaced, "skipped": skipped.len(),
        "skipped_employee_not_in_unit": not_in_unit,
        "skipped_shift_exists": skipped.len() - not_in_unit,
    }));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await?;
    Ok(Json(BulkResult {
        created,
        replaced,
        skipped,
    }))
}
