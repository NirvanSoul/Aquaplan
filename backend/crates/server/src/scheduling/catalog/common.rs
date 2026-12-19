//! Utilidades compartidas de los catálogos de planificación.

use aquaplan_core::schedule::LocalMinute;
use axum::http::StatusCode;
use serde::{Deserialize, Deserializer};
use time::Date;

use crate::{
    identity::{
        CurrentUser,
        authz::{require, today, visible_unit_ids},
    },
    platform::{
        error::{ApiError, FieldError},
        state::AppState,
    },
};

/// Nombres de token del design system (lista UI, no regla de negocio).
pub const COLOR_TOKENS: &[&str] = &[
    "primary",
    "sky",
    "sky-strong",
    "sky-text",
    "aqua",
    "aqua-strong",
    "aqua-text",
    "success",
    "warning",
    "warning-text",
    "danger-text",
    "muted",
];

pub const ACTIVITY_KINDS: &[&str] = &["work", "break", "meal", "training", "meeting", "other"];

/// Convierte errores de SQLx al contrato sin filtrar detalles SQL.
///
/// - `23505` → 409 `duplicate_code`
/// - `23P01` → 409 `overlapping_validity`
/// - `23503` → 400 (referencia inexistente)
/// - `23514` → 400 (restricción CHECK)
/// - `AQ003` → 400 (actividad fuera del rango)
/// - `AQ004` → 400 (zona horaria inválida)
pub(crate) fn map_db(e: sqlx::Error) -> ApiError {
    if let Some(db) = e.as_database_error() {
        let constraint = db.constraint().unwrap_or_default();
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
                    "La vigencia o el rango se solapa con otro existente.",
                );
            }
            Some("23503") => {
                let field = ["work_profile_id", "activity_id", "calendar_id"]
                    .into_iter()
                    .find(|f| constraint.contains(f))
                    .unwrap_or("reference");
                return field_error(field, "not_found", "La referencia indicada no existe.");
            }
            Some("23514") => {
                return field_error("body", "invalid", "Algún valor incumple una restricción.");
            }
            Some("AQ003") => {
                return field_error(
                    "activities",
                    "activity_outside_shift",
                    "Las actividades deben estar dentro del rango de la plantilla.",
                );
            }
            Some("AQ004") => {
                return field_error(
                    "timezone",
                    "invalid_timezone",
                    "Zona horaria IANA desconocida.",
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

pub(crate) fn fe(field: impl Into<String>, code: &str, message: &str) -> FieldError {
    FieldError {
        field: field.into(),
        code: code.into(),
        message: message.into(),
    }
}

pub(crate) fn invalid(fields: Vec<FieldError>) -> ApiError {
    ApiError::validation("Los datos enviados no son válidos.", fields)
}

pub(crate) fn field_error(field: &str, code: &str, message: &str) -> ApiError {
    invalid(vec![fe(field, code, message)])
}

/// `Ok` si no hay errores acumulados; si los hay, 400 con `fields`.
pub(crate) fn finish(errs: Vec<FieldError>) -> Result<(), ApiError> {
    if errs.is_empty() {
        Ok(())
    } else {
        Err(invalid(errs))
    }
}

/// Texto obligatorio: recortado, no vacío y con longitud máxima (en caracteres).
pub(crate) fn clean_into(
    errs: &mut Vec<FieldError>,
    field: &str,
    value: &str,
    max: usize,
) -> String {
    let v = value.trim();
    if v.is_empty() {
        errs.push(fe(field, "required", "No puede estar vacío."));
    } else if v.chars().count() > max {
        errs.push(fe(field, "too_long", "Supera la longitud máxima."));
    }
    v.to_owned()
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

/// `HH:MM` estricto (sin segundos); acepta `24:00` solo como fin de rango.
pub(crate) fn parse_time(
    errs: &mut Vec<FieldError>,
    field: &str,
    s: &str,
    allow_24: bool,
) -> Option<LocalMinute> {
    match LocalMinute::parse(s) {
        Ok(m) if m.minutes() < 1440 || allow_24 => Some(m),
        _ => {
            errs.push(fe(
                field,
                "invalid_time",
                "Formato HH:MM (sin segundos) entre 00:00 y 23:59.",
            ));
            None
        }
    }
}

pub(crate) fn validate_color(errs: &mut Vec<FieldError>, token: &str) {
    if !COLOR_TOKENS.contains(&token) {
        errs.push(fe(
            "color_token",
            "invalid_token",
            "Token de color no reconocido del sistema de diseño.",
        ));
    }
}

pub(crate) fn validate_kind(errs: &mut Vec<FieldError>, kind: &str) {
    if !ACTIVITY_KINDS.contains(&kind) {
        errs.push(fe("kind", "invalid_kind", "Tipo de actividad no válido."));
    }
}

/// Lectura de catálogos: `schedule.read` o `catalog.write` con cualquier ámbito.
pub(crate) async fn require_read(state: &AppState, user: &CurrentUser) -> Result<(), ApiError> {
    let at = today(&state.pool, &state.config.timezone).await?;
    for perm in ["schedule.read", "catalog.write"] {
        if !visible_unit_ids(user, perm, at, &state.pool)
            .await?
            .is_empty()
        {
            return Ok(());
        }
    }
    Err(ApiError::forbidden())
}

/// Escritura de catálogos globales: concesión **global** de `catalog.write`.
pub(crate) async fn require_catalog_write(
    state: &AppState,
    user: &CurrentUser,
) -> Result<Date, ApiError> {
    let at = today(&state.pool, &state.config.timezone).await?;
    require(user, "catalog.write", None, at, &state.pool).await?;
    Ok(at)
}

/// Distingue 404 de 409 tras una actualización condicionada por revisión.
pub(crate) fn revision_conflict(what: &str) -> ApiError {
    ApiError::new(
        StatusCode::CONFLICT,
        "revision_conflict",
        &format!("{what} fue modificado por otra persona. Recarga y reintenta."),
    )
}

/// Deserializa `null` como `Some(None)` y ausencia como `None` (PATCH de campos anulables).
pub(crate) fn double_option<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
