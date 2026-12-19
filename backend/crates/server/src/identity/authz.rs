//! Autorización por permiso y ámbito, resuelta en el servidor y a una fecha.
//!
//! Un permiso concedido con `scope_unit_id = U` vale para U y su subárbol en la
//! fecha `at` (vínculos `org_unit_links` vigentes). `scope_unit_id NULL` es global.

use std::collections::HashSet;

use sqlx::PgExecutor;
use time::Date;
use uuid::Uuid;

use super::session::CurrentUser;
use crate::platform::error::ApiError;

/// Hoy en la zona horaria configurada (`APP_TIMEZONE`, nombre IANA), calculado
/// por PostgreSQL para no depender de una base de zonas en la aplicación.
pub async fn today<'e>(db: impl PgExecutor<'e>, timezone: &str) -> Result<Date, ApiError> {
    let d: Date = sqlx::query_scalar("SELECT (now() AT TIME ZONE $1)::date")
        .bind(timezone)
        .fetch_one(db)
        .await?;
    Ok(d)
}

/// Unidades sobre las que el usuario tiene un permiso.
#[derive(Debug, Clone)]
pub enum Visibility {
    /// Concesión global.
    All,
    /// Unidades del subárbol de sus ámbitos (puede estar vacío).
    Units(HashSet<Uuid>),
}

impl Visibility {
    pub fn contains(&self, unit: Uuid) -> bool {
        match self {
            Self::All => true,
            Self::Units(s) => s.contains(&unit),
        }
    }
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Units(s) if s.is_empty())
    }
}

/// ¿Tiene el usuario `permission` sobre `scope_unit` (o global si `None`) a fecha `at`?
pub async fn has_permission<'e>(
    user: &CurrentUser,
    permission: &str,
    scope_unit: Option<Uuid>,
    at: Date,
    db: impl PgExecutor<'e>,
) -> Result<bool, ApiError> {
    // Se sube desde la unidad por los vínculos vigentes y se comprueba si algún
    // ancestro (o ella misma) es ámbito de una concesión. UNION evita bucles.
    let ok: bool = sqlx::query_scalar(
        "WITH RECURSIVE anc(id) AS (
             SELECT $3::uuid WHERE $3::uuid IS NOT NULL
             UNION
             SELECT l.parent_id FROM org_unit_links l JOIN anc ON l.unit_id = anc.id
              WHERE l.valid_during @> $4::date AND l.parent_id IS NOT NULL
         )
         SELECT EXISTS (
             SELECT 1 FROM user_role_scopes urs
             JOIN role_permissions rp ON rp.role_id = urs.role_id
             WHERE urs.user_id = $1 AND rp.permission = $2
               AND urs.valid_during @> $4::date
               AND (urs.scope_unit_id IS NULL
                    OR urs.scope_unit_id IN (SELECT id FROM anc)))
         AND ($3::uuid IS NOT NULL OR EXISTS (
             SELECT 1 FROM user_role_scopes urs
             JOIN role_permissions rp ON rp.role_id = urs.role_id
             WHERE urs.user_id = $1 AND rp.permission = $2
               AND urs.valid_during @> $4::date AND urs.scope_unit_id IS NULL))",
    )
    .bind(user.id)
    .bind(permission)
    .bind(scope_unit)
    .bind(at)
    .fetch_one(db)
    .await?;
    Ok(ok)
}

/// Exige el permiso o devuelve 403. Para lecturas de un recurso concreto, el
/// llamante puede convertir el 403 en 404 (no divulgar existencia).
/// `scope_unit = None` exige concesión global.
pub async fn require<'e>(
    user: &CurrentUser,
    permission: &str,
    scope_unit: Option<Uuid>,
    at: Date,
    db: impl PgExecutor<'e>,
) -> Result<(), ApiError> {
    if has_permission(user, permission, scope_unit, at, db).await? {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Unidades visibles con `permission` a fecha `at` (para filtrar listados).
pub async fn visible_unit_ids<'e>(
    user: &CurrentUser,
    permission: &str,
    at: Date,
    db: impl PgExecutor<'e>,
) -> Result<Visibility, ApiError> {
    let rows: Vec<(Option<Uuid>, bool)> = sqlx::query_as(
        "WITH RECURSIVE grants AS (
             SELECT urs.scope_unit_id FROM user_role_scopes urs
             JOIN role_permissions rp ON rp.role_id = urs.role_id
             WHERE urs.user_id = $1 AND rp.permission = $2 AND urs.valid_during @> $3::date
         ), sub(id) AS (
             SELECT scope_unit_id FROM grants WHERE scope_unit_id IS NOT NULL
             UNION
             SELECT l.unit_id FROM org_unit_links l JOIN sub ON l.parent_id = sub.id
              WHERE l.valid_during @> $3::date
         )
         SELECT NULL::uuid, true WHERE EXISTS (SELECT 1 FROM grants WHERE scope_unit_id IS NULL)
         UNION ALL
         SELECT id, false FROM sub",
    )
    .bind(user.id)
    .bind(permission)
    .bind(at)
    .fetch_all(db)
    .await?;
    if rows.iter().any(|(_, global)| *global) {
        return Ok(Visibility::All);
    }
    Ok(Visibility::Units(
        rows.into_iter().filter_map(|(id, _)| id).collect(),
    ))
}
