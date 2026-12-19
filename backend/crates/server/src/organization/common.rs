use axum::http::StatusCode;
use sqlx::{Postgres, Transaction};
use time::Date;
use uuid::Uuid;

use crate::{
    identity::{CurrentUser, authz::has_permission},
    platform::error::{ApiError, FieldError},
};

/// Convierte errores de SQLx al contrato sin filtrar detalles SQL.
pub(crate) fn map_db(e: sqlx::Error) -> ApiError {
    if let Some(db) = e.as_database_error() {
        match db.code().as_deref() {
            Some("23505") => {
                return ApiError::conflict(
                    "duplicate_code",
                    "Ya existe un registro con ese código.",
                );
            }
            Some("23P01") => {
                return ApiError::conflict(
                    "overlapping_validity",
                    "La vigencia se solapa con otra existente.",
                );
            }
            _ => {}
        }
    }
    ApiError::from(e)
}

pub(crate) trait DbResult<T> {
    fn db(self) -> Result<T, ApiError>;
}

impl<T> DbResult<T> for Result<T, sqlx::Error> {
    fn db(self) -> Result<T, ApiError> {
        self.map_err(map_db)
    }
}

pub(crate) fn field_error(field: &str, code: &str, message: &str) -> ApiError {
    ApiError::validation(
        "Los datos enviados no son válidos.",
        vec![FieldError {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }],
    )
}

/// Texto obligatorio: recortado, no vacío y con longitud máxima (en caracteres).
pub(crate) fn clean(field: &str, value: &str, max: usize) -> Result<String, ApiError> {
    let v = value.trim();
    if v.is_empty() {
        return Err(field_error(field, "required", "No puede estar vacío."));
    }
    if v.chars().count() > max {
        return Err(field_error(field, "too_long", "Supera la longitud máxima."));
    }
    Ok(v.to_owned())
}

pub(crate) fn clean_reason(reason: Option<&str>) -> Result<Option<String>, ApiError> {
    match reason.map(str::trim) {
        None | Some("") => Ok(None),
        Some(r) if r.chars().count() > 500 => {
            Err(field_error("reason", "too_long", "Supera 500 caracteres."))
        }
        Some(r) => Ok(Some(r.to_owned())),
    }
}

/// Serializa las mutaciones de jerarquía (ciclos, archivos, equipos).
pub(crate) async fn lock_hierarchy(tx: &mut Transaction<'_, Postgres>) -> Result<(), ApiError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('org_hierarchy'))")
        .execute(&mut **tx)
        .await
        .db()?;
    Ok(())
}

/// Mutación sobre una unidad: 404 si no es visible (`org.read`), 403 si es
/// visible pero sin `org.write`.
pub(crate) async fn authorize_unit_write(
    user: &CurrentUser,
    unit: Uuid,
    at: Date,
    pool: &sqlx::PgPool,
) -> Result<(), ApiError> {
    if !has_permission(user, "org.read", Some(unit), at, pool).await? {
        return Err(ApiError::not_found());
    }
    if !has_permission(user, "org.write", Some(unit), at, pool).await? {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

/// La unidad debe existir y estar vigente en `date` (404 / 400).
pub(crate) async fn ensure_unit_active(
    tx: &mut Transaction<'_, Postgres>,
    unit: Uuid,
    date: Date,
    field: &str,
) -> Result<(), ApiError> {
    let active: Option<bool> =
        sqlx::query_scalar("SELECT valid_during @> $2::date FROM org_units WHERE id = $1")
            .bind(unit)
            .bind(date)
            .fetch_optional(&mut **tx)
            .await
            .db()?;
    match active {
        None => Err(ApiError::not_found()),
        Some(true) => Ok(()),
        Some(false) => Err(field_error(
            field,
            "not_active",
            "La unidad no está vigente en esa fecha.",
        )),
    }
}

pub(crate) fn already_archived() -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "already_archived",
        "El recurso ya está archivado.",
    )
}
