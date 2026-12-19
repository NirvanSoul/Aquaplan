use std::collections::HashMap;

use crate::platform::request::ApiPath as Path;
use aquaplan_core::schedule::{LocalMinute, TimeRange};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgConnection};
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

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TemplateActivity {
    pub id: Uuid,
    pub activity_id: Uuid,
    /// `HH:MM`.
    pub start_time: String,
    /// `HH:MM`.
    pub end_time: String,
}

/// Plantilla de turno con sus actividades ordenadas por inicio.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ShiftTemplate {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub start_time: String,
    pub end_time: String,
    pub work_profile_id: Option<Uuid>,
    /// `onsite` o `remote`.
    pub modality: Option<String>,
    pub active: bool,
    pub revision: i32,
    pub activities: Vec<TemplateActivity>,
}

#[derive(Debug, FromRow)]
struct TemplateRow {
    id: Uuid,
    code: String,
    name: String,
    start_time: String,
    end_time: String,
    work_profile_id: Option<Uuid>,
    modality: Option<String>,
    active: bool,
    revision: i32,
}

#[derive(Debug, FromRow)]
struct TemplateActRow {
    id: Uuid,
    template_id: Uuid,
    activity_id: Uuid,
    start_time: String,
    end_time: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct TemplateActivityInput {
    pub activity_id: Uuid,
    /// `HH:MM` (sin segundos).
    pub start_time: String,
    pub end_time: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTemplate {
    pub code: String,
    pub name: String,
    pub start_time: String,
    pub end_time: String,
    pub work_profile_id: Option<Uuid>,
    pub modality: Option<String>,
    pub active: Option<bool>,
    #[serde(default)]
    pub activities: Vec<TemplateActivityInput>,
    pub reason: Option<String>,
}

/// El `code` no se puede editar. `activities` reemplaza la lista completa.
/// `work_profile_id` / `modality` aceptan `null` para quitar el valor.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PatchTemplate {
    pub name: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<Uuid>, nullable)]
    pub work_profile_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, nullable)]
    pub modality: Option<Option<String>>,
    pub active: Option<bool>,
    pub activities: Option<Vec<TemplateActivityInput>>,
    pub revision: i32,
    pub reason: Option<String>,
}

const T_COLS: &str = "id, code, name, to_char(start_time, 'HH24:MI') AS start_time,
    to_char(end_time, 'HH24:MI') AS end_time, work_profile_id, modality, active, revision";

async fn fetch(conn: &mut PgConnection, id: Option<Uuid>) -> Result<Vec<ShiftTemplate>, ApiError> {
    let rows = sqlx::query_as::<_, TemplateRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {T_COLS} FROM shift_templates WHERE ($1::uuid IS NULL OR id = $1)
         ORDER BY name, code, id"
    )))
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .db()?;
    let acts = sqlx::query_as::<_, TemplateActRow>(
        "SELECT id, template_id, activity_id, to_char(start_time, 'HH24:MI') AS start_time,
                to_char(end_time, 'HH24:MI') AS end_time
         FROM shift_template_activities WHERE ($1::uuid IS NULL OR template_id = $1)
         ORDER BY template_id, shift_template_activities.start_time, id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await
    .db()?;
    let mut by: HashMap<Uuid, Vec<TemplateActivity>> = HashMap::new();
    for a in acts {
        by.entry(a.template_id).or_default().push(TemplateActivity {
            id: a.id,
            activity_id: a.activity_id,
            start_time: a.start_time,
            end_time: a.end_time,
        });
    }
    Ok(rows
        .into_iter()
        .map(|r| ShiftTemplate {
            activities: by.remove(&r.id).unwrap_or_default(),
            id: r.id,
            code: r.code,
            name: r.name,
            start_time: r.start_time,
            end_time: r.end_time,
            work_profile_id: r.work_profile_id,
            modality: r.modality,
            active: r.active,
            revision: r.revision,
        })
        .collect())
}

fn validate_modality(errs: &mut Vec<FieldError>, m: &str) {
    if m != "onsite" && m != "remote" {
        errs.push(fe("modality", "invalid", "Debe ser onsite o remote."));
    }
}

fn parse_range(errs: &mut Vec<FieldError>, prefix: &str, s: &str, e: &str) -> Option<TimeRange> {
    let a = parse_time(errs, &format!("{prefix}start_time"), s, false);
    let b = parse_time(errs, &format!("{prefix}end_time"), e, true);
    let (a, b) = (a?, b?);
    let r = TimeRange::new(a, b);
    if r.is_none() {
        errs.push(fe(
            format!("{prefix}end_time"),
            "invalid_time_range",
            "El fin debe ser posterior al inicio.",
        ));
    }
    r
}

/// Valida actividades contra el rango de la plantilla: formato, rango, dentro y sin solape.
fn validate_activities(
    errs: &mut Vec<FieldError>,
    range: Option<TimeRange>,
    acts: &[TemplateActivityInput],
) -> Vec<(Uuid, LocalMinute, LocalMinute)> {
    let mut parsed: Vec<(usize, TimeRange)> = Vec::new();
    for (i, a) in acts.iter().enumerate() {
        let prefix = format!("activities[{i}].");
        if let Some(r) = parse_range(errs, &prefix, &a.start_time, &a.end_time) {
            if let Some(outer) = range
                && !outer.contains_range(&r)
            {
                errs.push(fe(
                    format!("{prefix}start_time"),
                    "activity_outside_shift",
                    "La actividad debe estar dentro del rango de la plantilla.",
                ));
            }
            parsed.push((i, r));
        }
    }
    parsed.sort_by_key(|(_, r)| (r.start, r.end));
    for w in parsed.windows(2) {
        if w[0].1.overlaps(&w[1].1) {
            errs.push(fe(
                format!("activities[{}].start_time", w[1].0),
                "activity_overlap",
                "La actividad se solapa con otra de la plantilla.",
            ));
        }
    }
    parsed
        .into_iter()
        .map(|(i, r)| (acts[i].activity_id, r.start, r.end))
        .collect()
}

async fn replace_activities(
    conn: &mut PgConnection,
    template_id: Uuid,
    acts: &[(Uuid, LocalMinute, LocalMinute)],
) -> Result<(), ApiError> {
    sqlx::query("DELETE FROM shift_template_activities WHERE template_id = $1")
        .bind(template_id)
        .execute(&mut *conn)
        .await
        .db()?;
    for (activity_id, s, e) in acts {
        sqlx::query(
            "INSERT INTO shift_template_activities (template_id, activity_id, start_time, end_time)
             VALUES ($1, $2, $3::text::time, $4::text::time)",
        )
        .bind(template_id)
        .bind(activity_id)
        .bind(s.to_string())
        .bind(e.to_string())
        .execute(&mut *conn)
        .await
        .db()?;
    }
    Ok(())
}

/// GET /scheduling/shift-templates
#[utoipa::path(get, path = "/api/v1/scheduling/shift-templates", tag = "scheduling",
    responses((status = 200, body = [ShiftTemplate]), (status = 401, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<ShiftTemplate>>, ApiError> {
    require_read(&state, &user).await?;
    let mut conn = state.pool.acquire().await.db()?;
    Ok(Json(fetch(&mut conn, None).await?))
}

/// POST /scheduling/shift-templates
#[utoipa::path(post, path = "/api/v1/scheduling/shift-templates", tag = "scheduling",
    request_body = CreateTemplate,
    responses((status = 201, body = ShiftTemplate), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 409, description = "duplicate_code", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidJson(b): ValidJson<CreateTemplate>,
) -> Result<(StatusCode, Json<ShiftTemplate>), ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let code = clean_into(&mut errs, "code", &b.code, 64);
    let name = clean_into(&mut errs, "name", &b.name, 200);
    if let Some(m) = &b.modality {
        validate_modality(&mut errs, m);
    }
    let range = parse_range(&mut errs, "", &b.start_time, &b.end_time);
    let acts = validate_activities(&mut errs, range, &b.activities);
    finish(errs)?;
    let range = range.ok_or_else(ApiError::internal)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO shift_templates (code, name, start_time, end_time, work_profile_id, modality, active)
         VALUES ($1, $2, $3::text::time, $4::text::time, $5, $6, $7) RETURNING id",
    )
    .bind(&code)
    .bind(&name)
    .bind(range.start.to_string())
    .bind(range.end.to_string())
    .bind(b.work_profile_id)
    .bind(&b.modality)
    .bind(b.active.unwrap_or(true))
    .fetch_one(&mut *tx)
    .await
    .db()?;
    replace_activities(&mut tx, id, &acts).await?;
    let out = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.shift_template.create",
        "shift_template",
        Some(id),
    );
    e.after = Some(json!(out));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok((StatusCode::CREATED, Json(out)))
}

/// PATCH /scheduling/shift-templates/{id}
#[utoipa::path(patch, path = "/api/v1/scheduling/shift-templates/{id}", tag = "scheduling",
    params(("id" = Uuid, Path, description = "Identificador de la plantilla")),
    request_body = PatchTemplate,
    responses((status = 200, body = ShiftTemplate), (status = 400, body = ErrorEnvelope),
        (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope),
        (status = 409, description = "revision_conflict", body = ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn patch(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PatchTemplate>,
) -> Result<Json<ShiftTemplate>, ApiError> {
    require_catalog_write(&state, &user).await?;
    let mut errs = Vec::new();
    let name = b
        .name
        .as_deref()
        .map(|v| clean_into(&mut errs, "name", v, 200));
    if let Some(Some(m)) = &b.modality {
        validate_modality(&mut errs, m);
    }
    // Formato de los tiempos recibidos (el rango efectivo se valida tras leer la plantilla).
    let new_start = b
        .start_time
        .as_deref()
        .and_then(|s| parse_time(&mut errs, "start_time", s, false));
    let new_end = b
        .end_time
        .as_deref()
        .and_then(|s| parse_time(&mut errs, "end_time", s, true));
    if !errs.is_empty() {
        return Err(invalid(errs));
    }
    let reason = clean_reason(b.reason.as_deref())?;
    let mut tx = state.pool.begin().await.db()?;
    let locked: Option<i32> =
        sqlx::query_scalar("SELECT revision FROM shift_templates WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .db()?;
    let revision = locked.ok_or_else(ApiError::not_found)?;
    if revision != b.revision {
        return Err(revision_conflict("La plantilla"));
    }
    let before = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    // Rango efectivo y actividades efectivas, validados antes de tocar la BD.
    let cur_start = LocalMinute::parse(&before.start_time).ok();
    let cur_end = LocalMinute::parse(&before.end_time).ok();
    let (eff_start, eff_end) = (new_start.or(cur_start), new_end.or(cur_end));
    let range = match (eff_start, eff_end) {
        (Some(s), Some(e)) => {
            let r = TimeRange::new(s, e);
            if r.is_none() {
                errs.push(fe(
                    "end_time",
                    "invalid_time_range",
                    "El fin debe ser posterior al inicio.",
                ));
            }
            r
        }
        _ => None,
    };
    let acts_input: Vec<TemplateActivityInput> = match &b.activities {
        Some(v) => v.clone(),
        None => before
            .activities
            .iter()
            .map(|a| TemplateActivityInput {
                activity_id: a.activity_id,
                start_time: a.start_time.clone(),
                end_time: a.end_time.clone(),
            })
            .collect(),
    };
    let acts = validate_activities(&mut errs, range, &acts_input);
    finish(errs)?;
    let range = range.ok_or_else(ApiError::internal)?;
    // Si el rango cambia y se reemplazan actividades, se vacían antes para que el
    // trigger de rango no vea las antiguas.
    if b.activities.is_some() {
        sqlx::query("DELETE FROM shift_template_activities WHERE template_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .db()?;
    }
    let (set_wp, wp) = match b.work_profile_id {
        Some(v) => (true, v),
        None => (false, None),
    };
    let (set_mod, modality) = match &b.modality {
        Some(v) => (true, v.clone()),
        None => (false, None),
    };
    sqlx::query(
        "UPDATE shift_templates SET name = COALESCE($2, name),
            start_time = $3::text::time, end_time = $4::text::time,
            work_profile_id = CASE WHEN $5 THEN $6 ELSE work_profile_id END,
            modality = CASE WHEN $7 THEN $8 ELSE modality END,
            active = COALESCE($9, active), revision = revision + 1
         WHERE id = $1",
    )
    .bind(id)
    .bind(&name)
    .bind(range.start.to_string())
    .bind(range.end.to_string())
    .bind(set_wp)
    .bind(wp)
    .bind(set_mod)
    .bind(modality)
    .bind(b.active)
    .execute(&mut *tx)
    .await
    .db()?;
    if b.activities.is_some() {
        replace_activities(&mut tx, id, &acts).await?;
    }
    let after = fetch(&mut tx, Some(id))
        .await?
        .pop()
        .ok_or_else(ApiError::internal)?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "scheduling.shift_template.update",
        "shift_template",
        Some(id),
    );
    e.before = Some(json!(before));
    e.after = Some(json!(after));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    tx.commit().await.db()?;
    Ok(Json(after))
}
