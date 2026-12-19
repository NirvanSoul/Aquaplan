use crate::platform::request::ApiPath as Path;
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, Postgres, Transaction};
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::common::{
    DbResult, already_archived, authorize_unit_write, clean, clean_reason, ensure_unit_active,
    field_error, lock_hierarchy,
};
use crate::{
    audit::{self, AuditEntry},
    identity::{
        CurrentUser,
        authz::{Visibility, require, today, visible_unit_ids},
    },
    platform::{
        error::ApiError,
        request::{ValidJson, ValidQuery},
        state::AppState,
    },
};
use aquaplan_core::{DateRange, DomainError, Hierarchy, Link, UnitId};

/// Unidad organizativa con su padre en la fecha consultada.
#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct OrgUnit {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub kind: String,
    /// Padre vigente en la fecha consultada; `null` si es raíz. Puede apuntar a una unidad no visible.
    pub parent_id: Option<Uuid>,
    pub valid_from: Date,
    /// Fin exclusivo de la vigencia; `null` si está abierta.
    pub valid_to: Option<Date>,
    pub revision: i32,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AtQuery {
    /// Fecha de consulta (por defecto hoy en Europe/Madrid).
    pub at: Option<Date>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateUnit {
    pub code: String,
    pub name: String,
    pub kind: String,
    /// Sin padre = unidad raíz (exige permiso global).
    pub parent_id: Option<Uuid>,
    pub valid_from: Date,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PatchUnit {
    pub name: Option<String>,
    pub kind: Option<String>,
    /// Revisión leída por el cliente (concurrencia optimista).
    pub revision: i32,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveUnit {
    /// Nuevo padre; `null` convierte la unidad en raíz (exige permiso global).
    pub new_parent_id: Option<Uuid>,
    pub effective_from: Date,
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ArchiveRequest {
    /// Primer día en que el recurso deja de estar vigente.
    pub effective_from: Date,
    pub reason: Option<String>,
}

/// SELECT de unidades con el padre vigente en la fecha del parámetro `$1`.
const UNIT_SELECT: &str = "SELECT u.id, u.code, u.name, u.kind, l.parent_id,
        lower(u.valid_during) AS valid_from, upper(u.valid_during) AS valid_to, u.revision
     FROM org_units u
     LEFT JOIN org_unit_links l ON l.unit_id = u.id AND l.valid_during @> $1::date";

async fn fetch_unit(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    at: Date,
) -> Result<OrgUnit, ApiError> {
    sqlx::query_as::<_, OrgUnit>(sqlx::AssertSqlSafe(format!(
        "{UNIT_SELECT} WHERE u.id = $2"
    )))
    .bind(at)
    .bind(id)
    .fetch_one(&mut **tx)
    .await
    .db()
}

/// Carga todos los enlaces para validar con el dominio probado.
async fn load_hierarchy(tx: &mut Transaction<'_, Postgres>) -> Result<Hierarchy, ApiError> {
    let rows: Vec<(Uuid, Option<Uuid>, Date, Option<Date>)> = sqlx::query_as(
        "SELECT unit_id, parent_id, lower(valid_during), upper(valid_during) FROM org_unit_links",
    )
    .fetch_all(&mut **tx)
    .await
    .db()?;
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

/// GET /org/units?at=
#[utoipa::path(get, path = "/api/v1/org/units", tag = "organization",
    params(AtQuery),
    responses((status = 200, body = [OrgUnit]), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 401, body = crate::openapi::ErrorEnvelope), (status = 403, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<AtQuery>,
) -> Result<Json<Vec<OrgUnit>>, ApiError> {
    let at = match q.at {
        Some(d) => d,
        None => today(&state.pool, &state.config.timezone).await?,
    };
    let vis = visible_unit_ids(&user, "org.read", at, &state.pool).await?;
    if vis.is_empty() {
        return Err(ApiError::forbidden());
    }
    let (all, ids): (bool, Vec<Uuid>) = match vis {
        Visibility::All => (true, Vec::new()),
        Visibility::Units(s) => (false, s.into_iter().collect()),
    };
    let rows = sqlx::query_as::<_, OrgUnit>(sqlx::AssertSqlSafe(format!(
        "{UNIT_SELECT} WHERE u.valid_during @> $1::date AND ($2::bool OR u.id = ANY($3::uuid[]))
         ORDER BY u.name, u.code, u.id"
    )))
    .bind(at)
    .bind(all)
    .bind(ids)
    .fetch_all(&state.pool)
    .await
    .db()?;
    Ok(Json(rows))
}

/// POST /org/units
#[utoipa::path(post, path = "/api/v1/org/units", tag = "organization",
    request_body = CreateUnit,
    responses((status = 201, body = OrgUnit), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateUnit>,
) -> Result<(StatusCode, Json<OrgUnit>), ApiError> {
    let code = clean("code", &b.code, 64)?;
    let name = clean("name", &b.name, 200)?;
    let kind = clean("kind", &b.kind, 64)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let now = today(&state.pool, &state.config.timezone).await?;
    match b.parent_id {
        Some(p) => authorize_unit_write(&user, p, now, &state.pool).await?,
        None => require(&user, "org.write", None, now, &state.pool).await?,
    }
    let mut tx = state.pool.begin().await.db()?;
    lock_hierarchy(&mut tx).await?;
    if let Some(p) = b.parent_id {
        ensure_unit_active(&mut tx, p, b.valid_from, "parent_id").await?;
    }
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO org_units (code, name, kind, valid_during)
         VALUES ($1, $2, $3, daterange($4::date, NULL)) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(&kind)
    .bind(b.valid_from)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    sqlx::query(
        "INSERT INTO org_unit_links (unit_id, parent_id, valid_during)
         VALUES ($1, $2, daterange($3::date, NULL))",
    )
    .bind(id)
    .bind(b.parent_id)
    .bind(b.valid_from)
    .execute(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(Some(user.id), "org.unit.create", "org_unit", Some(id));
    e.scope_unit_id = Some(id);
    e.after = Some(json!({"code": code, "name": name, "kind": kind,
        "parent_id": b.parent_id, "valid_from": b.valid_from}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let out = fetch_unit(&mut tx, id, b.valid_from).await?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(out)))
}

/// PATCH /org/units/{id}
#[utoipa::path(patch, path = "/api/v1/org/units/{id}", tag = "organization",
    params(("id" = Uuid, Path, description = "Identificador de la unidad")),
    request_body = PatchUnit,
    responses((status = 200, body = OrgUnit), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "revision_conflict", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn patch(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PatchUnit>,
) -> Result<Json<OrgUnit>, ApiError> {
    let name = b
        .name
        .as_deref()
        .map(|v| clean("name", v, 200))
        .transpose()?;
    let kind = b
        .kind
        .as_deref()
        .map(|v| clean("kind", v, 64))
        .transpose()?;
    if name.is_none() && kind.is_none() {
        return Err(field_error("body", "empty", "Indica al menos name o kind."));
    }
    let reason = clean_reason(b.reason.as_deref())?;
    let now = today(&state.pool, &state.config.timezone).await?;
    authorize_unit_write(&user, id, now, &state.pool).await?;
    let mut tx = state.pool.begin().await.db()?;
    let before: Option<(String, String)> =
        sqlx::query_as("SELECT name, kind FROM org_units WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .db()?;
    let (b_name, b_kind) = before.ok_or_else(ApiError::not_found)?;
    let updated = sqlx::query(
        "UPDATE org_units SET name = COALESCE($3, name), kind = COALESCE($4, kind),
                revision = revision + 1
         WHERE id = $1 AND revision = $2",
    )
    .bind(id)
    .bind(b.revision)
    .bind(&name)
    .bind(&kind)
    .execute(&mut *tx)
    .await
    .db()?
    .rows_affected();
    if updated == 0 {
        return Err(ApiError::conflict(
            "revision_conflict",
            "La unidad fue modificada por otra persona. Recarga y reintenta.",
        ));
    }
    let out = fetch_unit(&mut tx, id, now).await?;
    let mut e = AuditEntry::new(Some(user.id), "org.unit.update", "org_unit", Some(id));
    e.scope_unit_id = Some(id);
    e.before = Some(json!({"name": b_name, "kind": b_kind, "revision": b.revision}));
    e.after = Some(json!({"name": out.name, "kind": out.kind, "revision": out.revision}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(out))
}

/// POST /org/units/{id}/move
#[utoipa::path(post, path = "/api/v1/org/units/{id}/move", tag = "organization",
    params(("id" = Uuid, Path, description = "Identificador de la unidad")),
    request_body = MoveUnit,
    responses((status = 200, body = OrgUnit), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "hierarchy_cycle, future_change_scheduled, overlapping_validity",
            body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn move_unit(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<MoveUnit>,
) -> Result<Json<OrgUnit>, ApiError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let now = today(&state.pool, &state.config.timezone).await?;
    authorize_unit_write(&user, id, now, &state.pool).await?;
    match b.new_parent_id {
        Some(p) => authorize_unit_write(&user, p, now, &state.pool).await?,
        None => require(&user, "org.write", None, now, &state.pool).await?,
    }
    let f = b.effective_from;
    let mut tx = state.pool.begin().await.db()?;
    lock_hierarchy(&mut tx).await?;
    ensure_unit_active(&mut tx, id, f, "effective_from").await?;
    if let Some(p) = b.new_parent_id {
        ensure_unit_active(&mut tx, p, f, "new_parent_id").await?;
    }
    // La validación (ciclos, cambios programados) es del dominio; el bloqueo
    // garantiza que ningún otro movimiento cambie la jerarquía entre la carga y el commit.
    let hierarchy = load_hierarchy(&mut tx).await?;
    let old_parent = hierarchy.parent_at(UnitId(id), f).map(Uuid::from);
    hierarchy.check_move(UnitId(id), b.new_parent_id.map(UnitId), f)?;

    sqlx::query(
        "UPDATE org_unit_links SET valid_during = daterange(lower(valid_during), $2::date)
         WHERE unit_id = $1 AND lower(valid_during) < $2::date
           AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date)",
    )
    .bind(id)
    .bind(f)
    .execute(&mut *tx)
    .await
    .db()?;
    // El nuevo enlace respeta el fin de vigencia de la unidad (archivo programado).
    let replaced = sqlx::query(
        "UPDATE org_unit_links SET parent_id = $2,
                valid_during = daterange($3::date, (SELECT upper(valid_during) FROM org_units WHERE id = $1))
         WHERE unit_id = $1 AND lower(valid_during) = $3::date",
    )
    .bind(id)
    .bind(b.new_parent_id)
    .bind(f)
    .execute(&mut *tx)
    .await
    .db()?
    .rows_affected();
    if replaced == 0 {
        sqlx::query(
            "INSERT INTO org_unit_links (unit_id, parent_id, valid_during)
             SELECT $1, $2, daterange($3::date, upper(valid_during)) FROM org_units WHERE id = $1",
        )
        .bind(id)
        .bind(b.new_parent_id)
        .bind(f)
        .execute(&mut *tx)
        .await
        .db()?;
    }
    let mut e = AuditEntry::new(Some(user.id), "org.unit.move", "org_unit", Some(id));
    e.scope_unit_id = Some(id);
    e.before = Some(json!({"parent_id": old_parent}));
    e.after = Some(json!({"parent_id": b.new_parent_id, "effective_from": f}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let out = fetch_unit(&mut tx, id, f).await?;
    tx.commit().await.db()?;
    Ok(Json(out))
}

/// POST /org/units/{id}/archive
#[utoipa::path(post, path = "/api/v1/org/units/{id}/archive", tag = "organization",
    params(("id" = Uuid, Path, description = "Identificador de la unidad")),
    request_body = ArchiveRequest,
    responses((status = 200, body = OrgUnit), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "has_active_children, already_archived, future_change_scheduled",
            body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn archive(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<ArchiveRequest>,
) -> Result<Json<OrgUnit>, ApiError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let f = b.effective_from;
    authorize_unit_write(
        &user,
        id,
        today(&state.pool, &state.config.timezone).await?,
        &state.pool,
    )
    .await?;
    let mut tx = state.pool.begin().await.db()?;
    lock_hierarchy(&mut tx).await?;
    let row: Option<(Date, Option<Date>)> = sqlx::query_as(
        "SELECT lower(valid_during), upper(valid_during) FROM org_units WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .db()?;
    let (lower, upper) = row.ok_or_else(ApiError::not_found)?;
    if upper.is_some() {
        return Err(already_archived());
    }
    DateRange::open_from(lower).close_at(f)?;
    let scheduled: Option<Date> = sqlx::query_scalar(
        "SELECT min(lower(valid_during)) FROM org_unit_links
         WHERE unit_id = $1 AND lower(valid_during) >= $2::date",
    )
    .bind(id)
    .bind(f)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    if let Some(scheduled_from) = scheduled {
        return Err(DomainError::FutureChangeScheduled {
            unit: UnitId(id),
            scheduled_from,
        }
        .into());
    }
    let has_children: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM org_unit_links WHERE parent_id = $1
                          AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date))
             OR EXISTS (SELECT 1 FROM teams WHERE unit_id = $1
                          AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date))",
    )
    .bind(id)
    .bind(f)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    if has_children {
        return Err(ApiError::conflict(
            "has_active_children",
            "La unidad tiene subunidades o equipos vigentes en esa fecha o después.",
        ));
    }
    sqlx::query(
        "UPDATE org_unit_links SET valid_during = daterange(lower(valid_during), $2::date)
         WHERE unit_id = $1 AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date)",
    )
    .bind(id)
    .bind(f)
    .execute(&mut *tx)
    .await
    .db()?;
    sqlx::query(
        "UPDATE org_units SET valid_during = daterange(lower(valid_during), $2::date),
                revision = revision + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(f)
    .execute(&mut *tx)
    .await
    .db()?;
    let mut e = AuditEntry::new(Some(user.id), "org.unit.archive", "org_unit", Some(id));
    e.scope_unit_id = Some(id);
    e.before = Some(json!({"valid_to": null}));
    e.after = Some(json!({"valid_to": f}));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let at = f.previous_day().unwrap_or(f);
    let out = fetch_unit(&mut tx, id, at).await?;
    tx.commit().await.db()?;
    Ok(Json(out))
}
