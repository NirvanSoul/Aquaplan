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
    platform::{error::ApiError, request::ValidJson, state::AppState},
};

/// Actividad del catálogo (BR-09: `kind` estable separado de color y etiqueta).
#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct Activity {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    /// `work`, `break`, `meal`, `training`, `meeting` u `other`.
    pub kind: String,
    pub is_paid: bool,
    pub counts_toward_capacity: bool,
    /// Nombre de token del sistema de diseño (no un color hexadecimal).
    pub color_token: String,
    pub active: bool,
    pub revision: i32,
}

const COLS: &str =
    "id, code, name, kind, is_paid, counts_toward_capacity, color_token, active, revision";

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateActivity {
    pub code: String,
    pub name: String,
    pub kind: String,
    pub is_paid: bool,
    pub counts_toward_capacity: bool,
    pub color_token: String,
    /// Por defecto `true`.
    pub active: Option<bool>,
    pub reason: Option<String>,
}

/// El `code` no se puede editar (identidad estable).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchActivity {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub is_paid: Option<bool>,
    pub counts_toward_capacity: Option<bool>,
    pub color_token: Option<String>,
    pub active: Option<bool>,
    pub revision: i32,
    pub reason: Option<String>,
}

/// GET /scheduling/activities
#[utoipa::path(get, path = "/api/v1/scheduling/activities", tag = "scheduling",
    responses((status = 200, body = [Activity]), (status = 401, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<Activity>>, ApiError> {
    require_read(&state, &user).await?;
    let rows = sqlx::query_as::<_, Activity>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM activities ORDER BY name, code, id"
    )))
    .fetch_all(&state.pool)
    .await
    .db()?;
    Ok(Json(rows))
}

/// POST /scheduling/activities
#[utoipa::path(post, path = "/api/v1/scheduling/activities", tag = "scheduling",
    request_body = CreateActivity,
    responses((status = 201, body = Activity), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 409, description = "duplicate_code", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateActivity>,
) -> Result<(StatusCode, Json<Activity>), ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let code = clean_into(&mut errs, "code", &b.code, 64);
    let name = clean_into(&mut errs, "name", &b.name, 200);
    validate_kind(&mut errs, &b.kind);
    validate_color(&mut errs, &b.color_token);
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let row = sqlx::query_as::<_, Activity>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO activities (code, name, kind, is_paid, counts_toward_capacity, color_token, active)
         VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING {COLS}"
    )))
    .bind(&code)
    .bind(&name)
    .bind(&b.kind)
    .bind(b.is_paid)
    .bind(b.counts_toward_capacity)
    .bind(&b.color_token)
    .bind(b.active.unwrap_or(true))
    .fetch_one(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.activity.create",
        "activity",
        Some(row.id),
    );
    e.after = Some(json!(row));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// PATCH /scheduling/activities/{id}
#[utoipa::path(patch, path = "/api/v1/scheduling/activities/{id}", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador de la actividad")),
    request_body = PatchActivity,
    responses((status = 200, body = Activity), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "revision_conflict", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn patch(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PatchActivity>,
) -> Result<Json<Activity>, ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let name = b
        .name
        .as_deref()
        .map(|v| clean_into(&mut errs, "name", v, 200));
    if let Some(k) = &b.kind {
        validate_kind(&mut errs, k);
    }
    if let Some(c) = &b.color_token {
        validate_color(&mut errs, c);
    }
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let before = sqlx::query_as::<_, Activity>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLS} FROM activities WHERE id = $1 FOR UPDATE"
    )))
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .db()?
    .ok_or_else(ApiError::not_found)?;
    if before.revision != b.revision {
        return Err(revision_conflict("La actividad"));
    }
    let after = sqlx::query_as::<_, Activity>(sqlx::AssertSqlSafe(format!(
        "UPDATE activities SET name = COALESCE($2, name), kind = COALESCE($3, kind),
            is_paid = COALESCE($4, is_paid), counts_toward_capacity = COALESCE($5, counts_toward_capacity),
            color_token = COALESCE($6, color_token), active = COALESCE($7, active),
            revision = revision + 1
         WHERE id = $1 RETURNING {COLS}"
    )))
    .bind(id)
    .bind(&name)
    .bind(&b.kind)
    .bind(b.is_paid)
    .bind(b.counts_toward_capacity)
    .bind(&b.color_token)
    .bind(b.active)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.activity.update",
        "activity",
        Some(id),
    );
    e.before = Some(json!(before));
    e.after = Some(json!(after));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(after))
}
