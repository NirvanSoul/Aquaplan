//! Publicación simulada (S3): publicar un borrador, derivar un borrador de cualquier versión.
//!
//! Publicar se serializa por unidad (`pg_advisory_xact_lock`) y recalcula los hallazgos
//! exactamente como `GET /schedules/{id}/findings` bajo el bloqueo de la fila de la versión
//! (que además frena las ediciones de turnos: el trigger de inmutabilidad toma `FOR SHARE`).

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::{Date, Duration, OffsetDateTime};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    copy::{CopyPlan, insert_version, plan_copy},
    findings::compute_findings,
    support::{
        FindingDto, ScheduleError, VersionOut, authorize_with, clean_reason, clean_text,
        fetch_version, field_error, load_shifts, map_db, not_editable, revision_conflict,
    },
    versions::CreateResult,
};
use crate::{
    audit::{self, AuditEntry},
    identity::CurrentUser,
    platform::{
        error::ApiError,
        request::{ApiPath as Path, ValidJson},
        state::AppState,
    },
};

#[derive(Debug, Deserialize, ToSchema)]
pub struct PublishBody {
    /// Revisión de la versión que se está viendo (concurrencia optimista).
    pub revision: i32,
    /// Obligatorio `true` si hay avisos (no errores).
    #[serde(default)]
    pub acknowledge_warnings: bool,
    /// Nota visible de la publicación (hasta 500 caracteres).
    pub note: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublishResult {
    pub version: VersionOut,
    /// Versiones publicadas que quedan `superseded` por esta.
    pub superseded_version_ids: Vec<Uuid>,
    /// Avisos reconocidos al publicar.
    pub warnings: Vec<FindingDto>,
}

/// POST /schedules/{id}/publish
#[utoipa::path(post, path = "/api/v1/schedules/{id}/publish", tag = "schedules",
    params(("id" = Uuid, Path, description = "Identificador del borrador")),
    request_body = PublishBody,
    responses((status = 200, body = PublishResult), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope), (status = 404, body = crate::openapi::ErrorEnvelope),
        (status = 409, description = "revision_conflict, version_not_editable, scenario_not_publishable, \
            has_blocking_findings y warnings_not_acknowledged (ambos con `findings`), publication_conflict",
            body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn publish(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<PublishBody>,
) -> Result<Json<PublishResult>, ScheduleError> {
    let reason = clean_reason(b.reason.as_deref())?;
    let note = match b.note.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(_) => Some(clean_text("note", b.note.as_deref().unwrap_or(""), 500)?),
    };
    let meta = authorize_with(&state, &user, id, "schedule.publish").await?;
    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('schedule_publish:' || $1::text, 0))",
    )
    .bind(meta.unit_id)
    .execute(&mut *tx)
    .await?;
    let (status, revision, kind, created_at): (String, i32, String, OffsetDateTime) =
        sqlx::query_as(
            "SELECT status, revision, kind, created_at FROM schedule_versions WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if kind != "plan" {
        return Err(ApiError::conflict(
            "scenario_not_publishable",
            "Un escenario no se puede publicar.",
        )
        .into());
    }
    if !["draft", "in_review"].contains(&status.as_str()) {
        return Err(not_editable().into());
    }
    if revision != b.revision {
        return Err(revision_conflict().into());
    }
    let shifts = load_shifts(&mut tx, id, None, None).await?;
    let findings = compute_findings(&state, &meta, &shifts).await?;
    let (errors, warnings): (Vec<_>, Vec<_>) = findings.into_iter().partition(|f| f.is_error());
    if !errors.is_empty() {
        return Err(ScheduleError::Blocked {
            code: "has_blocking_findings",
            message: "El horario tiene errores que impiden publicarlo.",
            findings: errors.into_iter().chain(warnings).map(Into::into).collect(),
        });
    }
    if !warnings.is_empty() && !b.acknowledge_warnings {
        return Err(ScheduleError::Blocked {
            code: "warnings_not_acknowledged",
            message: "El horario tiene avisos; debes reconocerlos para publicar.",
            findings: warnings.into_iter().map(Into::into).collect(),
        });
    }
    // Publicados solapados: se sustituyen solo si este borrador desciende de ellos o se creó
    // después de publicarse; si no (otro borrador se publicó mientras tanto), conflicto.
    let overlapping: Vec<(Uuid, bool, bool)> = sqlx::query_as(
        "WITH RECURSIVE anc(id) AS (
             SELECT base_version_id FROM schedule_versions WHERE id = $1 AND base_version_id IS NOT NULL
             UNION
             SELECT v.base_version_id FROM schedule_versions v JOIN anc ON v.id = anc.id
              WHERE v.base_version_id IS NOT NULL)
         SELECT p.id, p.id IN (SELECT id FROM anc),
                coalesce(p.published_at, p.status_changed_at) > $3
         FROM schedule_versions p
         WHERE p.unit_id = $2 AND p.kind = 'plan' AND p.status = 'published' AND p.id <> $1
           AND p.period && (SELECT period FROM schedule_versions WHERE id = $1)",
    )
    .bind(id)
    .bind(meta.unit_id)
    .bind(created_at)
    .fetch_all(&mut *tx)
    .await?;
    if overlapping
        .iter()
        .any(|(_, ancestor, newer)| !ancestor && *newer)
    {
        return Err(ApiError::conflict(
            "publication_conflict",
            "Otro horario se publicó para este periodo después de crear este borrador; \
             crea un borrador nuevo a partir del publicado.",
        )
        .into());
    }
    let superseded: Vec<Uuid> = overlapping.iter().map(|o| o.0).collect();
    if !superseded.is_empty() {
        sqlx::query(
            "UPDATE schedule_versions SET status = 'superseded', superseded_by_version_id = $2,
                    revision = revision + 1, status_changed_at = now(), status_changed_by = $3
             WHERE id = ANY($1)",
        )
        .bind(&superseded)
        .bind(id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "UPDATE schedule_versions SET status = 'published', published_by = $2, published_note = $3,
                revision = revision + 1, status_changed_at = now(), status_changed_by = $2
         WHERE id = $1",
    )
    .bind(id)
    .bind(user.id)
    .bind(&note)
    .execute(&mut *tx)
    .await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.publish",
        "schedule_version",
        Some(id),
    );
    e.scope_unit_id = Some(meta.unit_id);
    e.before = Some(json!({"status": status, "revision": revision}));
    e.after = Some(json!({
        "status": "published", "revision": revision + 1, "superseded_version_ids": superseded,
        "warnings": warnings.len(), "warnings_acknowledged": b.acknowledge_warnings,
        "has_note": note.is_some(), "shifts": shifts.len(),
    }));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let version = fetch_version(&mut tx, id).await?;
    tx.commit().await?;
    Ok(Json(PublishResult {
        version,
        superseded_version_ids: superseded,
        warnings: warnings.into_iter().map(Into::into).collect(),
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct DeriveBody {
    pub label: String,
    /// Nuevo inicio del periodo (las fechas se desplazan como en la copia); por defecto el mismo.
    pub period_start: Option<Date>,
    pub reason: Option<String>,
}

/// POST /schedules/{id}/derive
#[utoipa::path(post, path = "/api/v1/schedules/{id}/derive", tag = "schedules",
    params(("id" = Uuid, Path, description = "Versión de origen (cualquier estado)")),
    request_body = DeriveBody,
    responses((status = 201, body = crate::scheduling::versions::CreateResult),
        (status = 400, body = crate::openapi::ErrorEnvelope), (status = 403, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn derive(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    ValidJson(b): ValidJson<DeriveBody>,
) -> Result<(StatusCode, Json<CreateResult>), ScheduleError> {
    let label = clean_text("label", &b.label, 200)?;
    let reason = clean_reason(b.reason.as_deref())?;
    let src = authorize_with(&state, &user, id, "schedule.publish").await?;
    let start = b.period_start.unwrap_or(src.period_start);
    let days = (src.period_end - src.period_start).whole_days();
    let end = start
        .checked_add(Duration::days(days))
        .ok_or_else(|| field_error("period_start", "invalid", "Fecha fuera de rango."))?;
    let active: bool =
        sqlx::query_scalar("SELECT valid_during @> $2::date FROM org_units WHERE id = $1")
            .bind(src.unit_id)
            .bind(start)
            .fetch_one(&state.pool)
            .await
            .map_err(map_db)?;
    if !active {
        return Err(field_error(
            "period_start",
            "not_active",
            "La unidad no está vigente al inicio del periodo.",
        )
        .into());
    }
    let plan: CopyPlan = plan_copy(&state, &src, src.unit_id, start, end).await?;
    let mut tx = state.pool.begin().await?;
    let new_id = insert_version(
        &mut tx,
        user.id,
        src.unit_id,
        start,
        end,
        &src.kind,
        Some(id),
        &label,
        Some(&plan),
    )
    .await?;
    let mut e = AuditEntry::new(
        Some(user.id),
        "schedule.derive",
        "schedule_version",
        Some(new_id),
    );
    e.scope_unit_id = Some(src.unit_id);
    e.after = Some(json!({
        "base_version_id": id, "base_status": src.status, "period_start": start, "days": days,
        "label": label, "shifts_copied": plan.src_ids.len(), "skipped": plan.skipped.len(),
    }));
    e.reason = reason;
    audit::record(&mut tx, e).await?;
    let version = fetch_version(&mut tx, new_id).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(CreateResult {
            version,
            skipped: plan.skipped,
        }),
    ))
}
