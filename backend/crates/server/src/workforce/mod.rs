//! Plantilla: listado paginado y ficha de empleados (S1-08). Solo lectura.
//!
//! La unidad de un empleado es la del equipo de su pertenencia principal
//! vigente en `at`. El filtro por ámbito se aplica en SQL (una consulta con
//! joins, sin N+1).

use crate::platform::request::ApiPath as Path;
use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::Date;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    identity::{
        CurrentUser,
        authz::{Visibility, today, visible_unit_ids},
    },
    platform::{
        error::{ApiError, FieldError},
        request::ValidQuery,
        state::AppState,
    },
};

pub const DEFAULT_LIMIT: i64 = 200;
pub const MAX_LIMIT: i64 = 1000;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/employees", get(list))
        .route("/employees/{id}", get(detail))
}

#[derive(Debug, Serialize, ToSchema)]
pub struct NamedRef {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeItem {
    pub id: Uuid,
    pub display_name: String,
    /// `active` o `inactive`.
    pub status: String,
    /// Equipo de la pertenencia principal vigente; `null` si no tiene.
    pub team: Option<NamedRef>,
    pub unit: Option<NamedRef>,
    /// Nombre del cargo laboral vigente.
    pub position: Option<String>,
    pub is_supervisor: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeePage {
    pub items: Vec<EmployeeItem>,
    /// Cursor opaco para la página siguiente; `null` en la última.
    pub next_cursor: Option<String>,
}

#[derive(Debug, FromRow)]
struct Row {
    id: Uuid,
    display_name: String,
    status: String,
    team_id: Option<Uuid>,
    team_name: Option<String>,
    unit_id: Option<Uuid>,
    unit_name: Option<String>,
    position: Option<String>,
    is_supervisor: bool,
}

impl From<Row> for EmployeeItem {
    fn from(r: Row) -> Self {
        let pair = |id: Option<Uuid>, name: Option<String>| match (id, name) {
            (Some(id), Some(name)) => Some(NamedRef { id, name }),
            _ => None,
        };
        Self {
            id: r.id,
            display_name: r.display_name,
            status: r.status,
            team: pair(r.team_id, r.team_name),
            unit: pair(r.unit_id, r.unit_name),
            position: r.position,
            is_supervisor: r.is_supervisor,
        }
    }
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct EmployeesQuery {
    /// Fecha de consulta (por defecto hoy en Europe/Madrid).
    pub at: Option<Date>,
    /// Solo empleados cuya unidad es esa (coincidencia directa, no subárbol).
    pub unit_id: Option<Uuid>,
    pub team_id: Option<Uuid>,
    /// Búsqueda por nombre (subcadena, sin distinguir mayúsculas).
    pub q: Option<String>,
    /// 1..=1000, por defecto 200.
    pub limit: Option<i64>,
    /// Cursor opaco devuelto por la página anterior.
    pub cursor: Option<String>,
}

fn bad(field: &str, message: &str) -> ApiError {
    ApiError::validation(
        "Parámetros de consulta no válidos.",
        vec![FieldError {
            field: field.into(),
            code: "invalid".into(),
            message: message.into(),
        }],
    )
}

fn encode_cursor(name: &str, id: Uuid) -> String {
    use std::fmt::Write;
    format!("{id}|{name}")
        .bytes()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

fn decode_cursor(c: &str) -> Option<(String, Uuid)> {
    if !c.len().is_multiple_of(2) || !c.is_ascii() {
        return None;
    }
    let bytes: Vec<u8> = (0..c.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&c[i..i + 2], 16).ok())
        .collect::<Option<_>>()?;
    let text = String::from_utf8(bytes).ok()?;
    let (id, name) = text.split_once('|')?;
    Some((name.to_owned(), id.parse().ok()?))
}

/// Escapa `\`, `%` y `_` para usar la entrada como subcadena literal en ILIKE.
fn like_pattern(q: &str) -> String {
    let mut out = String::with_capacity(q.len() + 2);
    out.push('%');
    for ch in q.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

fn split_visibility(v: Visibility) -> (bool, Vec<Uuid>) {
    match v {
        Visibility::All => (true, Vec::new()),
        Visibility::Units(s) => (false, s.into_iter().collect()),
    }
}

/// Unión de empleado + pertenencia principal + equipo + unidad + cargo en `$1`.
const EMPLOYEE_FROM: &str = "FROM employees e
     LEFT JOIN team_memberships tm ON tm.employee_id = e.id AND tm.is_primary AND tm.valid_during @> $1::date
     LEFT JOIN teams t ON t.id = tm.team_id
     LEFT JOIN org_units ou ON ou.id = t.unit_id
     LEFT JOIN employee_positions ep ON ep.employee_id = e.id AND ep.valid_during @> $1::date
     LEFT JOIN job_positions jp ON jp.id = ep.job_position_id";

const EMPLOYEE_COLS: &str =
    "SELECT e.id, e.display_name, e.status, t.id AS team_id, t.name AS team_name,
        ou.id AS unit_id, ou.name AS unit_name, jp.name AS position,
        COALESCE(tm.membership_role = 'supervisor', false) AS is_supervisor";

/// GET /employees
#[utoipa::path(get, path = "/api/v1/employees", tag = "workforce",
    params(EmployeesQuery),
    responses((status = 200, body = EmployeePage), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 401, body = crate::openapi::ErrorEnvelope), (status = 403, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<EmployeesQuery>,
) -> Result<Json<EmployeePage>, ApiError> {
    let at = match q.at {
        Some(d) => d,
        None => today(&state.pool, &state.config.timezone).await?,
    };
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(bad("limit", "Debe estar entre 1 y 1000."));
    }
    let cursor = match q.cursor.as_deref() {
        None => None,
        Some(c) => Some(decode_cursor(c).ok_or_else(|| bad("cursor", "Cursor no válido."))?),
    };
    let vis = visible_unit_ids(&user, "workforce.read", at, &state.pool).await?;
    if vis.is_empty() {
        return Err(ApiError::forbidden());
    }
    if q.unit_id.is_some_and(|u| !vis.contains(u)) {
        return Err(ApiError::not_found());
    }
    let (all, ids) = split_visibility(vis);
    let pattern =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(like_pattern);
    let (cur_name, cur_id) = match cursor {
        Some((n, i)) => (Some(n), Some(i)),
        None => (None, None),
    };
    let sql = format!(
        "{EMPLOYEE_COLS} {EMPLOYEE_FROM}
         WHERE ($2::bool OR ou.id = ANY($3::uuid[]))
           AND ($4::uuid IS NULL OR ou.id = $4)
           AND ($5::uuid IS NULL OR t.id = $5)
           AND ($6::text IS NULL OR e.display_name ILIKE $6 ESCAPE '\\')
           AND ($7::text IS NULL OR (e.display_name, e.id) > ($7, $8::uuid))
         ORDER BY e.display_name, e.id
         LIMIT $9"
    );
    let mut rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(at)
        .bind(all)
        .bind(ids)
        .bind(q.unit_id)
        .bind(q.team_id)
        .bind(pattern)
        .bind(cur_name)
        .bind(cur_id)
        .bind(limit + 1)
        .fetch_all(&state.pool)
        .await?;
    let next_cursor = if rows.len() as i64 > limit {
        rows.truncate(limit as usize);
        rows.last().map(|r| encode_cursor(&r.display_name, r.id))
    } else {
        None
    };
    Ok(Json(EmployeePage {
        items: rows.into_iter().map(Into::into).collect(),
        next_cursor,
    }))
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AtQuery {
    pub at: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct MembershipHistory {
    pub id: Uuid,
    pub team_id: Uuid,
    pub team_name: String,
    pub unit_id: Uuid,
    pub unit_name: String,
    /// `member` o `supervisor`.
    pub membership_role: String,
    pub is_primary: bool,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema, FromRow)]
pub struct PositionHistory {
    pub id: Uuid,
    pub position_code: String,
    pub position_name: String,
    pub valid_from: Date,
    pub valid_to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeDetail {
    #[serde(flatten)]
    pub employee: EmployeeItem,
    pub revision: i32,
    /// Historial de pertenencias, más reciente primero.
    pub memberships: Vec<MembershipHistory>,
    /// Historial de cargos laborales, más reciente primero.
    pub positions: Vec<PositionHistory>,
}

/// GET /employees/{id}
#[utoipa::path(get, path = "/api/v1/employees/{id}", tag = "workforce",
    params(("id" = Uuid, Path, description = "Identificador del empleado"), AtQuery),
    responses((status = 200, body = EmployeeDetail), (status = 401, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn detail(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidQuery(q): ValidQuery<AtQuery>,
) -> Result<Json<EmployeeDetail>, ApiError> {
    let at = match q.at {
        Some(d) => d,
        None => today(&state.pool, &state.config.timezone).await?,
    };
    let vis = visible_unit_ids(&user, "workforce.read", at, &state.pool).await?;
    if vis.is_empty() {
        return Err(ApiError::forbidden());
    }
    let sql = format!("{EMPLOYEE_COLS}, e.revision {EMPLOYEE_FROM} WHERE e.id = $2");
    let row: Option<(Row, i32)> = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(at)
        .bind(id)
        .try_map(|r: sqlx::postgres::PgRow| {
            Ok((
                <Row as FromRow<_>>::from_row(&r)?,
                sqlx::Row::try_get(&r, "revision")?,
            ))
        })
        .fetch_optional(&state.pool)
        .await?;
    // Fuera de ámbito se responde igual que si no existiera.
    let (row, revision) = row
        .filter(|(r, _)| match &vis {
            Visibility::All => true,
            Visibility::Units(_) => r.unit_id.is_some_and(|u| vis.contains(u)),
        })
        .ok_or_else(ApiError::not_found)?;
    let memberships = sqlx::query_as::<_, MembershipHistory>(
        "SELECT m.id, t.id AS team_id, t.name AS team_name, ou.id AS unit_id, ou.name AS unit_name,
                m.membership_role, m.is_primary,
                lower(m.valid_during) AS valid_from, upper(m.valid_during) AS valid_to
         FROM team_memberships m
         JOIN teams t ON t.id = m.team_id
         JOIN org_units ou ON ou.id = t.unit_id
         WHERE m.employee_id = $1
         ORDER BY lower(m.valid_during) DESC, m.id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    let positions = sqlx::query_as::<_, PositionHistory>(
        "SELECT ep.id, jp.code AS position_code, jp.name AS position_name,
                lower(ep.valid_during) AS valid_from, upper(ep.valid_during) AS valid_to
         FROM employee_positions ep JOIN job_positions jp ON jp.id = ep.job_position_id
         WHERE ep.employee_id = $1
         ORDER BY lower(ep.valid_during) DESC, ep.id",
    )
    .bind(id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(EmployeeDetail {
        employee: row.into(),
        revision,
        memberships,
        positions,
    }))
}
