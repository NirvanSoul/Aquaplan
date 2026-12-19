use crate::platform::request::ApiPath as Path;
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use utoipa::ToSchema;
use uuid::Uuid;

use super::common::*;
use crate::{
    audit::{self, AuditEntry},
    identity::CurrentUser,
    openapi::ErrorEnvelope,
    platform::{
        error::{ApiError, FieldError},
        request::ValidJson,
        state::AppState,
    },
};

/// Perfil de jornada: minutos de referencia configurables (las discrepancias son avisos, BR-07).
#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct WorkProfile {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub paid_minutes: i32,
    pub meal_minutes: i32,
    pub break_minutes: i32,
    pub active: bool,
    pub revision: i32,
}

const COLS: &str = "id, code, name, paid_minutes, meal_minutes, break_minutes, active, revision";

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateWorkProfile {
    pub code: String,
    pub name: String,
    /// 1..=1440.
    pub paid_minutes: i32,
    /// 0..=1440.
    pub meal_minutes: i32,
    /// 0..=1440.
    pub break_minutes: i32,
    pub active: Option<bool>,
    pub reason: Option<String>,
}

/// El `code` no se puede editar.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchWorkProfile {
    pub name: Option<String>,
    pub paid_minutes: Option<i32>,
    pub meal_minutes: Option<i32>,
    pub break_minutes: Option<i32>,
    pub active: Option<bool>,
    pub revision: i32,
    pub reason: Option<String>,
}

fn check_minutes(errs: &mut Vec<FieldError>, field: &str, v: i32, min: i32) {
    if !(min..=1440).contains(&v) {
        errs.push(fe(
            field,
            "out_of_range",
            "Fuera de rango (minutos por día).",
        ));
    }
}

/// GET /scheduling/work-profiles
#[utoipa::path(get, path = "/api/v1/scheduling/work-profiles", tag = "scheduling",
    responses((status = 200, body = [WorkProfile]), (status = 401, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<WorkProfile>>, ApiError> {
    require_read(&state, &user).await?;
    let rows = sqlx::query_as::<_, WorkProfile>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM work_profiles ORDER BY name, code, id"
    )))
    .fetch_all(&state.pool)
    .await
    .db()?;
    Ok(Json(rows))
}

/// POST /scheduling/work-profiles
#[utoipa::path(post, path = "/api/v1/scheduling/work-profiles", tag = "scheduling",
    request_body = CreateWorkProfile,
    responses((status = 201, body = WorkProfile), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 409, description = "duplicate_code", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateWorkProfile>,
) -> Result<(StatusCode, Json<WorkProfile>), ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let code = clean_into(&mut errs, "code", &b.code, 64);
    let name = clean_into(&mut errs, "name", &b.name, 200);
    check_minutes(&mut errs, "paid_minutes", b.paid_minutes, 1);
    check_minutes(&mut errs, "meal_minutes", b.meal_minutes, 0);
    check_minutes(&mut errs, "break_minutes", b.break_minutes, 0);
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let row = sqlx::query_as::<_, WorkProfile>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO work_profiles (code, name, paid_minutes, meal_minutes, break_minutes, active)
         VALUES ($1,$2,$3,$4,$5,$6) RETURNING {COLS}"
    )))
    .bind(&code)
    .bind(&name)
    .bind(b.paid_minutes)
    .bind(b.meal_minutes)
    .bind(b.break_minutes)
    .bind(b.active.unwrap_or(true))
    .fetch_one(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.work_profile.create",
        "work_profile",
        Some(row.id),
    );
    e.after = Some(json!(row));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// PATCH /scheduling/work-profiles/{id}
#[utoipa::path(patch, path = "/api/v1/scheduling/work-profiles/{id}", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador del perfil")),
    request_body = PatchWorkProfile,
    responses((status = 200, body = WorkProfile), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "revision_conflict", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn patch(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PatchWorkProfile>,
) -> Result<Json<WorkProfile>, ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let name = b
        .name
        .as_deref()
        .map(|v| clean_into(&mut errs, "name", v, 200));
    if let Some(v) = b.paid_minutes {
        check_minutes(&mut errs, "paid_minutes", v, 1);
    }
    if let Some(v) = b.meal_minutes {
        check_minutes(&mut errs, "meal_minutes", v, 0);
    }
    if let Some(v) = b.break_minutes {
        check_minutes(&mut errs, "break_minutes", v, 0);
    }
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let before = sqlx::query_as::<_, WorkProfile>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM work_profiles WHERE id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .db()?
    .ok_or_else(ApiError::not_found)?;
    if before.revision != b.revision {
        return Err(revision_conflict("El perfil"));
    }
    let after = sqlx::query_as::<_, WorkProfile>(sqlx::AssertSqlSafe(format!(
        "UPDATE work_profiles SET name = COALESCE($2, name), paid_minutes = COALESCE($3, paid_minutes),
            meal_minutes = COALESCE($4, meal_minutes), break_minutes = COALESCE($5, break_minutes),
            active = COALESCE($6, active), revision = revision + 1
         WHERE id = $1 RETURNING {COLS}"
    )))
    .bind(id)
    .bind(&name)
    .bind(b.paid_minutes)
    .bind(b.meal_minutes)
    .bind(b.break_minutes)
    .bind(b.active)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.work_profile.update",
        "work_profile",
        Some(id),
    );
    e.before = Some(json!(before));
    e.after = Some(json!(after));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(after))
}
