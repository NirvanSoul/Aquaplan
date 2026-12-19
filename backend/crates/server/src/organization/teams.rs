use crate::platform::request::ApiPath as Path;
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::{
    common::{
        DbResult, already_archived, authorize_unit_write, clean, clean_reason, ensure_unit_active,
        lock_hierarchy,
    },
    units::ArchiveRequest,
};
use crate::{
    audit::{self, AuditEntry},
    identity::{
        CurrentUser,
        authz::{Visibility, today, visible_unit_ids},
    },
    platform::{
        error::ApiError,
        request::{ValidJson, ValidQuery},
        state::AppState,
    },
};
use aquaplan_core::DateRange;

/// Equipo de una unidad.
#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct OrgTeam {
    pub id: Uuid,
    pub unit_id: Uuid,
    pub code: String,
    pub name: String,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
    pub revision: i32,
    /// Pertenencias vigentes en la fecha consultada.
    pub member_count: i64,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TeamsQuery {
    /// Solo equipos de esa unidad (coincidencia directa, no subárbol).
    pub unit_id: Option<Uuid>,
    pub at: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTeam {
    pub unit_id: Uuid,
    pub code: String,
    pub name: String,
    pub valid_from: Date,
    pub reason: Option<String>,
}

/// Columnas de equipo; `$1` = fecha de consulta.
const TEAM_SELECT: &str = "SELECT t.id, t.unit_id, t.code, t.name,
        lower(t.valid_during) AS valid_from, upper(t.valid_during) AS valid_to, t.revision,
        (SELECT count(*) FROM team_memberships m
          WHERE m.team_id = t.id AND m.valid_during @> $1::date) AS member_count
     FROM teams t";

/// GET /org/teams?unit_id=&at=
#[utoipa::path(get, path = "/api/v1/org/teams", tag = "organization",
    params(TeamsQuery),
    responses((status = 200, body = [OrgTeam]), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<TeamsQuery>,
) -> Result<Json<Vec<OrgTeam>>, ApiError> {
    let at = match q.at {
        Some(d) => d,
        None => today(&state.pool, &state.config.timezone).await?,
    };
    let vis = visible_unit_ids(&user, "org.read", at, &state.pool).await?;
    if vis.is_empty() {
        return Err(ApiError::forbidden());
    }
    if q.unit_id.is_some_and(|u| !vis.contains(u)) {
        return Err(ApiError::not_found());
    }
    let (all, ids): (bool, Vec<Uuid>) = match vis {
        Visibility::All => (true, Vec::new()),
        Visibility::Units(s) => (false, s.into_iter().collect()),
    };
    let rows = sqlx::query_as::<_, OrgTeam>(sqlx::AssertSqlSafe(format!(
        "{TEAM_SELECT} WHERE t.valid_during @> $1::date AND ($2::bool OR t.unit_id = ANY($3::uuid[]))
           AND ($4::uuid IS NULL OR t.unit_id = $4)
         ORDER BY t.name, t.code, t.id"
    )))
    .bind(at)
    .bind(all)
    .bind(ids)
    .bind(q.unit_id)
    .fetch_all(&state.pool)
    .await
    .db()?;
    Ok(Json(rows))
}

/// POST /org/teams
#[utoipa::path(post, path = "/api/v1/org/teams", tag = "organization",
    request_body = CreateTeam,
    responses((status = 201, body = OrgTeam), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "duplicate_code", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateTeam>,
) -> Result<(StatusCode, Json<OrgTeam>), ApiError> {
    let code = clean("code", &b.code, 64)?;
    let name = clean("name", &b.name, 200)?;
    let reason = clean_reason(b.reason.as_deref())?;
    authorize_unit_write(
        &user,
        b.unit_id,
        today(&state.pool, &state.config.timezone).await?,
        &state.pool,
    )
    .await?;
    let mut tx = state.pool.begin().await.db()?;
    lock_hierarchy(&mut tx).await?;
    ensure_unit_active(&mut tx, b.unit_id, b.valid_from, "unit_id").await?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO teams (unit_id, code, name, valid_during)
         VALUES ($1, $2, $3, daterange($4::date, NULL)) RETURNING id",
    )
    .bind(b.unit_id)
    .bind(&code)
    .bind(&name)
    .bind(b.valid_from)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(Some(user.id), "org.team.create", "team", Some(id));
    e.scope_unit_id = Some(b.unit_id);
    e.after =
        Some(json!({"unit_id": b.unit_id, "code": code, "name": name, "valid_from": b.valid_from}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let out = sqlx::query_as::<_, OrgTeam>(sqlx::AssertSqlSafe(format!(
        "{TEAM_SELECT} WHERE t.id = $2"
    )))
    .bind(b.valid_from)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(out)))
}

/// POST /org/teams/{id}/archive
#[utoipa::path(post, path = "/api/v1/org/teams/{id}/archive", tag = "organization",
    params(("id" = Uuid, Path, description = "Identificador del equipo")),
    request_body = ArchiveRequest,
    responses((status = 200, body = OrgTeam), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "has_active_children (pertenencias vigentes), already_archived",
            body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn archive(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<ArchiveRequest>,
) -> Result<Json<OrgTeam>, ApiError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let f = b.effective_from;
    let unit: Uuid = sqlx::query_scalar("SELECT unit_id FROM teams WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.pool)
        .await
        .db()?
        .ok_or_else(ApiError::not_found)?;
    authorize_unit_write(
        &user,
        unit,
        today(&state.pool, &state.config.timezone).await?,
        &state.pool,
    )
    .await?;
    let mut tx = state.pool.begin().await.db()?;
    lock_hierarchy(&mut tx).await?;
    let (lower, upper): (Date, Option<Date>) = sqlx::query_as(
        "SELECT lower(valid_during), upper(valid_during) FROM teams WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .db()?
    .ok_or_else(ApiError::not_found)?;
    if upper.is_some() {
        return Err(already_archived());
    }
    DateRange::open_from(lower).close_at(f)?;
    let has_members: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM team_memberships WHERE team_id = $1
                          AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date))",
    )
    .bind(id)
    .bind(f)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    if has_members {
        return Err(ApiError::conflict(
            "has_active_children",
            "El equipo tiene pertenencias vigentes en esa fecha o después.",
        ));
    }
    sqlx::query(
        "UPDATE teams SET valid_during = daterange(lower(valid_during), $2::date),
                revision = revision + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(f)
    .execute(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(Some(user.id), "org.team.archive", "team", Some(id));
    e.scope_unit_id = Some(unit);
    e.before = Some(json!({"valid_to": null}));
    e.after = Some(json!({"valid_to": f}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let out = sqlx::query_as::<_, OrgTeam>(sqlx::AssertSqlSafe(format!(
        "{TEAM_SELECT} WHERE t.id = $2"
    )))
    .bind(lower)
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    tx.commit().await.db()?;
    Ok(Json(out))
}
