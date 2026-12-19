//! Asignaciones con vigencia: calendario de una unidad y perfil de jornada de un empleado.
//!
//! Semántica (Precisiones §4): `effective_from` cierra la fila vigente en esa fecha y abre la
//! nueva desde ella; una corrección con la misma fecha de inicio reemplaza la fila; si ya hay
//! un cambio programado posterior → 409 `future_change_scheduled`.

use crate::platform::request::ApiPath as Path;
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{Postgres, Transaction};
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::common::*;
use crate::{
    audit::{self, AuditEntry},
    identity::{
        CurrentUser,
        authz::{has_permission, today},
    },
    openapi::ErrorEnvelope,
    platform::{error::ApiError, request::ValidJson, state::AppState},
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetUnitCalendar {
    pub calendar_id: Uuid,
    pub effective_from: Date,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct UnitCalendarOut {
    pub unit_id: Uuid,
    pub calendar_id: Uuid,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetEmployeeWorkProfile {
    pub work_profile_id: Uuid,
    pub effective_from: Date,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeWorkProfileOut {
    pub employee_id: Uuid,
    pub work_profile_id: Uuid,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
}

/// Tablas y columnas fijas (nunca vienen del cliente).
struct Spec {
    table: &'static str,
    key: &'static str,
    val: &'static str,
}

const UNIT_CAL: Spec = Spec {
    table: "unit_calendars",
    key: "unit_id",
    val: "calendar_id",
};
const EMP_PROFILE: Spec = Spec {
    table: "employee_work_profiles",
    key: "employee_id",
    val: "work_profile_id",
};

/// Devuelve (valor anterior en `from`, id de la fila resultante, vigencia final).
async fn set_validity(
    tx: &mut Transaction<'_, Postgres>,
    s: &Spec,
    key: Uuid,
    val: Uuid,
    from: Date,
    upper: Option<Date>,
) -> Result<(Option<Uuid>, Option<Date>), ApiError> {
    let (t, k, v) = (s.table, s.key, s.val);
    let later: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS (SELECT 1 FROM {t} WHERE {k} = $1 AND lower(valid_during) > $2::date)"
    )))
    .bind(key)
    .bind(from)
    .fetch_one(&mut **tx)
    .await
    .db()?;
    if later {
        return Err(ApiError::conflict(
            "future_change_scheduled",
            "Ya hay un cambio programado posterior a esa fecha.",
        ));
    }
    let previous: Option<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT {v} FROM {t} WHERE {k} = $1 AND valid_during @> $2::date"
    )))
    .bind(key)
    .bind(from)
    .fetch_optional(&mut **tx)
    .await
    .db()?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {t} SET valid_during = daterange(lower(valid_during), $2::date)
         WHERE {k} = $1 AND lower(valid_during) < $2::date
           AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date)"
    )))
    .bind(key)
    .bind(from)
    .execute(&mut **tx)
    .await
    .db()?;
    let replaced = sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {t} SET {v} = $3, valid_during = daterange($2::date, $4::date)
         WHERE {k} = $1 AND lower(valid_during) = $2::date"
    )))
    .bind(key)
    .bind(from)
    .bind(val)
    .bind(upper)
    .execute(&mut **tx)
    .await
    .db()?
    .rows_affected();
    if replaced == 0 {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {t} ({k}, {v}, valid_during) VALUES ($1, $2, daterange($3::date, $4::date))"
        )))
        .bind(key)
        .bind(val)
        .bind(from)
        .bind(upper)
        .execute(&mut **tx)
        .await
        .db()?;
    }
    Ok((previous, upper))
}

/// PUT /org/units/{id}/calendar
#[utoipa::path(put, path = "/api/v1/org/units/{id}/calendar", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador de la unidad")),
    request_body = SetUnitCalendar,
    responses((status = 200, body = UnitCalendarOut), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "future_change_scheduled, overlapping_validity", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn put_unit_calendar(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(unit): Path<Uuid>,
    ValidJson(b): ValidJson<SetUnitCalendar>,
) -> Result<Json<UnitCalendarOut>, ApiError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let now = today(&state.pool, &state.config.timezone).await?;
    if !has_permission(&user, "org.read", Some(unit), now, &state.pool).await? {
        return Err(ApiError::not_found());
    }
    if !has_permission(&user, "org.write", Some(unit), now, &state.pool).await?
        || !has_permission(&user, "catalog.write", Some(unit), now, &state.pool).await?
    {
        return Err(ApiError::forbidden());
    }
    let f = b.effective_from;
    let mut tx = state.pool.begin().await.db()?;
    let validity: Option<(Date, Option<Date>)> = sqlx::query_as(
        "SELECT lower(valid_during), upper(valid_during) FROM org_units WHERE id = $1 FOR UPDATE",
    )
    .bind(unit)
    .fetch_optional(&mut *tx)
    .await
    .db()?;
    let (lo, hi) = validity.ok_or_else(ApiError::not_found)?;
    if f < lo || hi.is_some_and(|h| f >= h) {
        return Err(field_error(
            "effective_from",
            "not_active",
            "La unidad no está vigente en esa fecha.",
        ));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM calendars WHERE id = $1)")
        .bind(b.calendar_id)
        .fetch_one(&mut *tx)
        .await
        .db()?;
    if !exists {
        return Err(field_error(
            "calendar_id",
            "not_found",
            "El calendario no existe.",
        ));
    }
    let (prev, to) = set_validity(&mut tx, &UNIT_CAL, unit, b.calendar_id, f, hi).await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.unit_calendar.set",
        "unit_calendar",
        Some(unit),
    );
    e.scope_unit_id = Some(unit);
    e.before = Some(json!({"calendar_id": prev}));
    e.after = Some(json!({"calendar_id": b.calendar_id, "effective_from": f}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(UnitCalendarOut {
        unit_id: unit,
        calendar_id: b.calendar_id,
        valid_from: f,
        valid_to: to,
    }))
}

/// PUT /employees/{id}/work-profile
#[utoipa::path(put, path = "/api/v1/employees/{id}/work-profile", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador del empleado")),
    request_body = SetEmployeeWorkProfile,
    responses((status = 200, body = EmployeeWorkProfileOut), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "future_change_scheduled, overlapping_validity", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn put_employee_work_profile(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(employee): Path<Uuid>,
    ValidJson(b): ValidJson<SetEmployeeWorkProfile>,
) -> Result<Json<EmployeeWorkProfileOut>, ApiError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let now = today(&state.pool, &state.config.timezone).await?;
    let f = b.effective_from;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM employees WHERE id = $1)")
        .bind(employee)
        .fetch_one(&state.pool)
        .await
        .db()?;
    if !exists {
        return Err(ApiError::not_found());
    }
    // Unidad del empleado: pertenencia principal vigente hoy, o en la fecha de efecto.
    let unit: Option<Uuid> = sqlx::query_scalar(
        "SELECT t.unit_id FROM team_memberships tm JOIN teams t ON t.id = tm.team_id
         WHERE tm.employee_id = $1 AND tm.is_primary AND tm.valid_during @> $2::date",
    )
    .bind(employee)
    .bind(now)
    .fetch_optional(&state.pool)
    .await
    .db()?;
    let unit = match unit {
        Some(u) => Some(u),
        None => sqlx::query_scalar(
            "SELECT t.unit_id FROM team_memberships tm JOIN teams t ON t.id = tm.team_id
             WHERE tm.employee_id = $1 AND tm.is_primary AND tm.valid_during @> $2::date",
        )
        .bind(employee)
        .bind(f)
        .fetch_optional(&state.pool)
        .await
        .db()?,
    };
    // Sin pertenencia: solo concesiones globales alcanzan al empleado.
    if !has_permission(&user, "workforce.read", unit, now, &state.pool).await? {
        return Err(ApiError::not_found());
    }
    if !has_permission(&user, "workforce.write", unit, now, &state.pool).await? {
        return Err(ApiError::forbidden());
    }
    let mut tx = state.pool.begin().await.db()?;
    let profile: Option<bool> =
        sqlx::query_scalar("SELECT active FROM work_profiles WHERE id = $1")
            .bind(b.work_profile_id)
            .fetch_optional(&mut *tx)
            .await
            .db()?;
    match profile {
        None => {
            return Err(field_error(
                "work_profile_id",
                "not_found",
                "El perfil no existe.",
            ));
        }
        Some(false) => {
            return Err(field_error(
                "work_profile_id",
                "inactive",
                "El perfil está desactivado.",
            ));
        }
        Some(true) => {}
    }
    // Serializa cambios concurrentes del mismo empleado.
    sqlx::query("SELECT id FROM employees WHERE id = $1 FOR UPDATE")
        .bind(employee)
        .execute(&mut *tx)
        .await
        .db()?;
    let (prev, to) =
        set_validity(&mut tx, &EMP_PROFILE, employee, b.work_profile_id, f, None).await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.employee_work_profile.set",
        "employee_work_profile",
        Some(employee),
    );
    e.scope_unit_id = unit;
    e.before = Some(json!({"work_profile_id": prev}));
    e.after = Some(json!({"work_profile_id": b.work_profile_id, "effective_from": f}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(EmployeeWorkProfileOut {
        employee_id: employee,
        work_profile_id: b.work_profile_id,
        valid_from: f,
        valid_to: to,
    }))
}
