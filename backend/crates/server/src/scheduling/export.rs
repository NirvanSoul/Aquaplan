//! Exportación CSV básica de una versión (IMP-02, solo exportación).
//!
//! UTF-8 con BOM, separador `;`, CRLF. Cualquier celda que empiece por `= + - @`, tabulador
//! o retorno de carro se prefija con `'` (inyección de fórmulas) y se entrecomilla si
//! contiene `;`, comillas o saltos de línea.

use crate::platform::request::ApiPath as Path;
use std::collections::HashMap;

use axum::{
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
};
use serde_json::json;
use uuid::Uuid;

use super::support::{
    ScheduleError, authorize, load_employees, load_hierarchy, load_shifts, map_db,
};
use crate::{
    audit::{self, AuditEntry},
    identity::{CurrentUser, authz::today},
    platform::state::AppState,
};

/// Escapa una celda para CSV con `;` y protege frente a fórmulas.
pub fn csv_cell(raw: &str) -> String {
    let mut s = raw.to_owned();
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        s.insert(0, '\'');
    }
    if s.contains([';', '"', '\n', '\r']) {
        s = format!("\"{}\"", s.replace('"', "\"\""));
    }
    s
}

fn line(cells: &[&str]) -> String {
    let mut l = cells
        .iter()
        .map(|c| csv_cell(c))
        .collect::<Vec<_>>()
        .join(";");
    l.push_str("\r\n");
    l
}

/// Etiqueta en español del estado (los códigos JSON no cambian).
pub fn status_label(status: &str) -> &str {
    match status {
        "draft" => "borrador",
        "in_review" => "en revisión",
        "published" => "publicado",
        "superseded" => "sustituido",
        "discarded" => "descartado",
        other => other,
    }
}

pub fn modality_label(modality: &str) -> &str {
    match modality {
        "onsite" => "presencial",
        "remote" => "remoto",
        other => other,
    }
}

/// Nombre de fichero seguro (solo ASCII alfanumérico, `-` y `_`).
pub fn safe_filename(unit_code: &str, period_start: &str) -> String {
    let clean: String = unit_code
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    format!("horario_{clean}_{period_start}.csv")
}

/// GET /schedules/{id}/export.csv
#[utoipa::path(get, path = "/api/v1/schedules/{id}/export.csv", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador de la versión")),
    responses((status = 200, description = "CSV UTF-8 con BOM, separador `;`", content_type = "text/csv", body = String),
        (status = 401, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn export_csv(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, ScheduleError> {
    let meta = authorize(&state, &user, id, false).await?;
    let at = today(&state.pool, &state.config.timezone).await?;
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let shifts = load_shifts(&mut conn, id, None, None).await?;
    let (unit_name, unit_code, generated): (String, String, String) = sqlx::query_as(
        "SELECT u.name, u.code, to_char(now() AT TIME ZONE $2, 'YYYY-MM-DD HH24:MI')
         FROM org_units u WHERE u.id = $1",
    )
    .bind(meta.unit_id)
    .bind(&state.config.timezone)
    .fetch_one(&mut *conn)
    .await
    .map_err(map_db)?;
    drop(conn);
    let hierarchy = load_hierarchy(&state.pool).await?;
    let employees = load_employees(&state.pool, &hierarchy, &meta, &shifts, at).await?;
    let emp_by_id: HashMap<Uuid, &super::support::EmployeeOut> =
        employees.iter().map(|e| (e.id, e)).collect();
    let act_names: HashMap<Uuid, String> =
        sqlx::query_as::<_, (Uuid, String)>("SELECT id, name FROM activities")
            .fetch_all(&state.pool)
            .await
            .map_err(map_db)?
            .into_iter()
            .collect();

    let last = meta.period_end.previous_day().unwrap_or(meta.period_start);
    let mut out = String::from('\u{feff}');
    out.push_str(&line(&["Versión", &meta.label]));
    out.push_str(&line(&["Estado", status_label(&meta.status)]));
    out.push_str(&line(&["Unidad", &unit_name]));
    out.push_str(&line(&[
        "Periodo",
        &format!("{} a {} (ambos incluidos)", meta.period_start, last),
    ]));
    out.push_str(&line(&["Generado", &generated]));
    if state.config.demo_auth {
        out.push_str(&line(&["DATOS SINTÉTICOS"]));
    }
    out.push_str("\r\n");
    out.push_str(&line(&[
        "Empleado",
        "Equipo",
        "Fecha",
        "Inicio",
        "Fin",
        "Modalidad",
        "Actividades",
        "Nota",
    ]));
    let mut ordered: Vec<_> = shifts.iter().collect();
    ordered.sort_by(|a, b| {
        let na = emp_by_id
            .get(&a.employee_id)
            .map(|e| e.display_name.as_str());
        let nb = emp_by_id
            .get(&b.employee_id)
            .map(|e| e.display_name.as_str());
        (na, a.employee_id, a.work_date, a.start_time).cmp(&(
            nb,
            b.employee_id,
            b.work_date,
            b.start_time,
        ))
    });
    for s in &ordered {
        let emp = emp_by_id.get(&s.employee_id);
        let name = emp.map_or("", |e| e.display_name.as_str());
        let team = emp
            .and_then(|e| e.team.as_ref())
            .map_or("", |t| t.name.as_str());
        let acts = s
            .activities
            .iter()
            .map(|a| {
                format!(
                    "{} {}-{}",
                    act_names.get(&a.activity_id).map_or("?", String::as_str),
                    a.start_time,
                    a.end_time
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        out.push_str(&line(&[
            name,
            team,
            &s.work_date.to_string(),
            &s.start_time.to_string(),
            &s.end_time.to_string(),
            modality_label(&s.modality),
            &acts,
            s.note.as_deref().unwrap_or(""),
        ]));
    }

    let mut tx = state.pool.begin().await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.export",
        "schedule_version",
        Some(id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.after = Some(json!({"format": "csv", "rows": shifts.len(), "status": meta.status}));
    audit::record(&mut tx, e).await?;
    tx.commit().await?;

    let filename = safe_filename(&unit_code, &meta.period_start.to_string());
    let mut resp = out.into_response();
    let h = resp.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(v) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        h.insert(header::CONTENT_DISPOSITION, v);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_escaping() {
        assert_eq!(csv_cell("=1+1"), "'=1+1");
        assert_eq!(csv_cell("+34"), "'+34");
        assert_eq!(csv_cell("-x"), "'-x");
        assert_eq!(csv_cell("@a"), "'@a");
        assert_eq!(csv_cell("\tx"), "'\tx");
        assert_eq!(csv_cell("a;b"), "\"a;b\"");
        assert_eq!(csv_cell("di \"x\""), "\"di \"\"x\"\"\"");
        assert_eq!(csv_cell("=a;b"), "\"'=a;b\"");
        assert_eq!(csv_cell("08:30"), "08:30");
    }

    #[test]
    fn filename_is_safe() {
        assert_eq!(
            safe_filename("U/../x\"y", "2027-03-01"),
            "horario_U____x_y_2027-03-01.csv"
        );
    }
}
