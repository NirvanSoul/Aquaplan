use std::collections::{HashMap, HashSet};

use crate::platform::request::ApiPath as Path;
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
use time::Date;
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

/// Horario de apertura de un día ISO de la semana con su vigencia.
#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct CalendarHoursOut {
    /// 1 = lunes … 7 = domingo.
    pub weekday: i16,
    pub opens_at: String,
    pub closes_at: String,
    pub valid_from: Date,
    /// Fin exclusivo; `null` = vigente sin fecha de fin.
    pub valid_to: Option<Date>,
}

#[derive(Debug, Clone, Serialize, ToSchema, FromRow)]
pub struct CalendarExceptionOut {
    pub on_date: Date,
    pub is_closed: bool,
    pub opens_at: Option<String>,
    pub closes_at: Option<String>,
    pub note: Option<String>,
}

/// Calendario con todo su historial de horas (filtrar por `valid_from`/`valid_to`) y excepciones.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct Calendar {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub timezone: String,
    pub revision: i32,
    pub hours: Vec<CalendarHoursOut>,
    pub exceptions: Vec<CalendarExceptionOut>,
}

#[derive(Debug, FromRow)]
struct CalendarRow {
    id: Uuid,
    code: String,
    name: String,
    timezone: String,
    revision: i32,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct HoursInput {
    /// 1 = lunes … 7 = domingo. Día sin fila = cerrado.
    pub weekday: i16,
    pub opens_at: String,
    pub closes_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct ExceptionInput {
    pub on_date: Date,
    pub is_closed: bool,
    /// Obligatorio si `is_closed = false`; prohibido si es `true`.
    pub opens_at: Option<String>,
    pub closes_at: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateCalendar {
    pub code: String,
    pub name: String,
    /// Zona IANA (validada por PostgreSQL).
    pub timezone: String,
    #[serde(default)]
    pub hours: Vec<HoursInput>,
    /// Vigencia de `hours`; obligatoria si `hours` no está vacío.
    pub effective_from: Option<Date>,
    #[serde(default)]
    pub exceptions: Vec<ExceptionInput>,
    pub reason: Option<String>,
}

/// El `code` no se puede editar. `hours` cierra la vigencia de las horas actuales en
/// `effective_from` y abre las nuevas desde esa fecha (no borra el pasado);
/// `exceptions` reemplaza la lista completa.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchCalendar {
    pub name: Option<String>,
    pub timezone: Option<String>,
    pub hours: Option<Vec<HoursInput>>,
    /// Obligatorio si hay `hours`.
    pub effective_from: Option<Date>,
    pub exceptions: Option<Vec<ExceptionInput>>,
    pub revision: i32,
    pub reason: Option<String>,
}

async fn fetch(conn: &mut PgConnection, id: Option<Uuid>) -> Result<Vec<Calendar>, ApiError> {
    let rows = sqlx::query_as::<_, CalendarRow>(
        "SELECT id, code, name, timezone, revision FROM calendars
         WHERE ($1::uuid IS NULL OR id = $1) ORDER BY name, code, id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .db()?;
    let hours: Vec<(Uuid, i16, String, String, Date, Option<Date>)> = sqlx::query_as(
        "SELECT calendar_id, weekday, to_char(opens_at, 'HH24:MI'), to_char(closes_at, 'HH24:MI'),
                lower(valid_during), upper(valid_during)
         FROM calendar_hours WHERE ($1::uuid IS NULL OR calendar_id = $1)
         ORDER BY calendar_id, weekday, lower(valid_during)",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .db()?;
    let excs: Vec<ExcDbRow> = sqlx::query_as(
        "SELECT calendar_id, on_date, is_closed, to_char(opens_at, 'HH24:MI'),
                    to_char(closes_at, 'HH24:MI'), note
             FROM calendar_exceptions WHERE ($1::uuid IS NULL OR calendar_id = $1)
             ORDER BY calendar_id, on_date",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .db()?;
    let mut h: HashMap<Uuid, Vec<CalendarHoursOut>> = HashMap::new();
    for (cid, weekday, opens_at, closes_at, valid_from, valid_to) in hours {
        h.entry(cid).or_default().push(CalendarHoursOut {
            weekday,
            opens_at,
            closes_at,
            valid_from,
            valid_to,
        });
    }
    let mut x: HashMap<Uuid, Vec<CalendarExceptionOut>> = HashMap::new();
    for (cid, on_date, is_closed, opens_at, closes_at, note) in excs {
        x.entry(cid).or_default().push(CalendarExceptionOut {
            on_date,
            is_closed,
            opens_at,
            closes_at,
            note,
        });
    }
    Ok(rows
        .into_iter()
        .map(|r| Calendar {
            hours: h.remove(&r.id).unwrap_or_default(),
            exceptions: x.remove(&r.id).unwrap_or_default(),
            id: r.id,
            code: r.code,
            name: r.name,
            timezone: r.timezone,
            revision: r.revision,
        })
        .collect())
}

type ExcDbRow = (
    Uuid,
    Date,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
);
type HoursRow = (i16, String, String);
type ExcRow = (Date, bool, Option<String>, Option<String>, Option<String>);

fn validate_hours(errs: &mut Vec<FieldError>, hours: &[HoursInput]) -> Vec<HoursRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, h) in hours.iter().enumerate() {
        let p = format!("hours[{i}].");
        if !(1..=7).contains(&h.weekday) {
            errs.push(fe(format!("{p}weekday"), "invalid", "Día ISO entre 1 y 7."));
        } else if !seen.insert(h.weekday) {
            errs.push(fe(
                format!("{p}weekday"),
                "duplicate",
                "Día repetido en la misma lista.",
            ));
        }
        let o = parse_time(errs, &format!("{p}opens_at"), &h.opens_at, false);
        let c = parse_time(errs, &format!("{p}closes_at"), &h.closes_at, true);
        if let (Some(o), Some(c)) = (o, c) {
            if c <= o {
                errs.push(fe(
                    format!("{p}closes_at"),
                    "invalid_time_range",
                    "El cierre debe ser posterior a la apertura.",
                ));
            } else {
                out.push((h.weekday, o.to_string(), c.to_string()));
            }
        }
    }
    out
}

fn validate_exceptions(errs: &mut Vec<FieldError>, excs: &[ExceptionInput]) -> Vec<ExcRow> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (i, x) in excs.iter().enumerate() {
        let p = format!("exceptions[{i}].");
        if !seen.insert(x.on_date) {
            errs.push(fe(
                format!("{p}on_date"),
                "duplicate",
                "Fecha repetida en la lista de excepciones.",
            ));
        }
        let note = match x.note.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(n) if n.chars().count() > 200 => {
                errs.push(fe(format!("{p}note"), "too_long", "Máximo 200 caracteres."));
                None
            }
            Some(n) => Some(n.to_owned()),
        };
        if x.is_closed {
            if x.opens_at.is_some() || x.closes_at.is_some() {
                errs.push(fe(
                    format!("{p}opens_at"),
                    "not_allowed",
                    "Un día cerrado no lleva horas.",
                ));
            } else {
                out.push((x.on_date, true, None, None, note));
            }
            continue;
        }
        let (Some(os), Some(cs)) = (x.opens_at.as_deref(), x.closes_at.as_deref()) else {
            errs.push(fe(
                format!("{p}opens_at"),
                "required",
                "Indica apertura y cierre o marca el día como cerrado.",
            ));
            continue;
        };
        let o = parse_time(errs, &format!("{p}opens_at"), os, false);
        let c = parse_time(errs, &format!("{p}closes_at"), cs, true);
        if let (Some(o), Some(c)) = (o, c) {
            if c <= o {
                errs.push(fe(
                    format!("{p}closes_at"),
                    "invalid_time_range",
                    "El cierre debe ser posterior a la apertura.",
                ));
            } else {
                out.push((
                    x.on_date,
                    false,
                    Some(o.to_string()),
                    Some(c.to_string()),
                    note,
                ));
            }
        }
    }
    out
}

async fn insert_hours(
    conn: &mut PgConnection,
    calendar_id: Uuid,
    from: Date,
    hours: &[HoursRow],
) -> Result<(), ApiError> {
    for (weekday, o, c) in hours {
        sqlx::query(
            "INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during)
             VALUES ($1, $2, $3::text::time, $4::text::time, daterange($5::date, NULL))",
        )
        .bind(calendar_id)
        .bind(weekday)
        .bind(o)
        .bind(c)
        .bind(from)
        .execute(&mut *conn)
        .await
        .db()?;
    }
    Ok(())
}

async fn replace_exceptions(
    conn: &mut PgConnection,
    calendar_id: Uuid,
    excs: &[ExcRow],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM calendar_exceptions WHERE calendar_id = $1")
        .bind(calendar_id)
        .execute(&mut *conn)
        .await
        .db()?;
    for (d, closed, o, c, note) in excs {
        sqlx::query(
            "INSERT INTO calendar_exceptions (calendar_id, on_date, is_closed, opens_at, closes_at, note)
             VALUES ($1, $2, $3, $4::text::time, $5::text::time, $6)",
        )
        .bind(calendar_id)
        .bind(d)
        .bind(closed)
        .bind(o)
        .bind(c)
        .bind(note)
        .execute(&mut *conn)
        .await
        .db()?;
    }
    Ok(())
}

/// GET /scheduling/calendars
#[utoipa::path(get, path = "/api/v1/scheduling/calendars", tag = "scheduling",
    responses((status = 200, body = [Calendar]), (status = 401, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<Calendar>>, ApiError> {
    require_read(&state, &user).await?;
    let mut conn = state.pool.acquire().await.db()?;
    Ok(Json(fetch(&mut conn, None).await?))
}

/// POST /scheduling/calendars
#[utoipa::path(post, path = "/api/v1/scheduling/calendars", tag = "scheduling",
    request_body = CreateCalendar,
    responses((status = 201, body = Calendar), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 409, description = "duplicate_code", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateCalendar>,
) -> Result<(StatusCode, Json<Calendar>), ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let code = clean_into(&mut errs, "code", &b.code, 64);
    let name = clean_into(&mut errs, "name", &b.name, 200);
    let tz = clean_into(&mut errs, "timezone", &b.timezone, 64);
    let hours = validate_hours(&mut errs, &b.hours);
    let excs = validate_exceptions(&mut errs, &b.exceptions);
    if !b.hours.is_empty() && b.effective_from.is_none() {
        errs.push(fe(
            "effective_from",
            "required",
            "Obligatorio al indicar horas.",
        ));
    }
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO calendars (code, name, timezone) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(&tz)
    .fetch_one(&mut *tx)
    .await
    .db()?;
    if let Some(from) = b.effective_from {
        insert_hours(&mut tx, id, from, &hours).await?;
    }
    replace_exceptions(&mut tx, id, &excs).await?;
    let out = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.calendar.create",
        "calendar",
        Some(id),
    );
    e.after = Some(json!(out));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(out)))
}

/// PATCH /scheduling/calendars/{id}
#[utoipa::path(patch, path = "/api/v1/scheduling/calendars/{id}", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador del calendario")),
    request_body = PatchCalendar,
    responses((status = 200, body = Calendar), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "revision_conflict", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn patch(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PatchCalendar>,
) -> Result<Json<Calendar>, ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let name = b
        .name
        .as_deref()
        .map(|v| clean_into(&mut errs, "name", v, 200));
    let tz = b
        .timezone
        .as_deref()
        .map(|v| clean_into(&mut errs, "timezone", v, 64));
    let hours = b.hours.as_deref().map(|h| validate_hours(&mut errs, h));
    let excs = b
        .exceptions
        .as_deref()
        .map(|x| validate_exceptions(&mut errs, x));
    if b.hours.is_some() && b.effective_from.is_none() {
        errs.push(fe(
            "effective_from",
            "required",
            "Obligatorio al reemplazar las horas.",
        ));
    }
    finish(errs)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let locked: Option<i32> =
        sqlx::query_scalar("SELECT revision FROM calendars WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .db()?;
    if locked.ok_or_else(ApiError::not_found)? != b.revision {
        return Err(revision_conflict("El calendario"));
    }
    let before = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    sqlx::query(
        "UPDATE calendars SET name = COALESCE($2, name), timezone = COALESCE($3, timezone),
            revision = revision + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(&name)
    .bind(&tz)
    .execute(&mut *tx)
    .await
    .db()?;
    if let (Some(hours), Some(from)) = (&hours, b.effective_from) {
        // Corrección del mismo día o futuras: se sustituyen; el pasado se conserva cerrando su vigencia.
        sqlx::query(
            "DELETE FROM calendar_hours WHERE calendar_id = $1 AND lower(valid_during) >= $2::date",
        )
        .bind(id)
        .bind(from)
        .execute(&mut *tx)
        .await
        .db()?;
        sqlx::query(
            "UPDATE calendar_hours SET valid_during = daterange(lower(valid_during), $2::date)
             WHERE calendar_id = $1 AND (upper(valid_during) IS NULL OR upper(valid_during) > $2::date)",
        )
        .bind(id)
        .bind(from)
        .execute(&mut *tx)
        .await
        .db()?;
        insert_hours(&mut tx, id, from, hours).await?;
    }
    if let Some(excs) = &excs {
        replace_exceptions(&mut tx, id, excs).await?;
    }
    let after = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.calendar.update",
        "calendar",
        Some(id),
    );
    e.before = Some(json!(before));
    e.after = Some(json!(after));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(after))
}
