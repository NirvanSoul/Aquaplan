//! «Mi horario»: turnos publicados del empleado vinculado a la sesión (solo datos propios).

use std::collections::HashMap;

use aquaplan_core::schedule::LocalMinute;
use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::{Date, Duration, OffsetDateTime};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::support::{ScheduleError, field_error, lm, map_db};
use crate::{
    identity::{
        CurrentUser,
        authz::{today, visible_unit_ids},
    },
    platform::{error::ApiError, request::ValidQuery, state::AppState},
    workforce::NamedRef,
};

const MAX_DAYS: i64 = 62;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MyScheduleQuery {
    /// Por defecto, el lunes de la semana ISO actual.
    pub from: Option<Date>,
    /// Inclusive; por defecto, el domingo de esa semana. Máximo 62 días en total.
    pub to: Option<Date>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyActivity {
    pub activity_id: Uuid,
    pub name: String,
    /// `work`, `break`, `meal`, …
    pub kind: String,
    pub color_token: String,
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "12:30")]
    pub end_time: LocalMinute,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MyShift {
    pub id: Uuid,
    pub work_date: Date,
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "17:30")]
    pub end_time: LocalMinute,
    pub modality: String,
    pub version_id: Uuid,
    pub version_label: String,
    pub unit_name: String,
    pub activities: Vec<MyActivity>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MySchedule {
    pub employee: NamedRef,
    pub from: Date,
    pub to: Date,
    pub shifts: Vec<MyShift>,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    work_date: Date,
    start_min: i32,
    end_min: i32,
    modality: String,
    version_id: Uuid,
    version_label: String,
    unit_name: String,
    published_at: Option<OffsetDateTime>,
}

#[derive(FromRow)]
struct ActRow {
    shift_id: Uuid,
    activity_id: Uuid,
    name: String,
    kind: String,
    color_token: String,
    start_min: i32,
    end_min: i32,
}

/// GET /me/schedule?from=&to=
#[utoipa::path(get, path = "/api/v1/me/schedule", tag = "schedules", params(MyScheduleQuery),
    responses((status = 200, body = MySchedule), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 403, body = crate::openapi::ErrorEnvelope),
        (status = 404, description = "no_employee_link", body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn my_schedule(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<MyScheduleQuery>,
) -> Result<Json<MySchedule>, ScheduleError> {
    let at = today(&state.pool, &state.config.timezone).await?;
    if visible_unit_ids(&user, "schedule.read_own", at, &state.pool)
        .await?
        .is_empty()
    {
        return Err(ApiError::forbidden().into());
    }
    let Some(employee_id) = user.employee_id else {
        return Err(ApiError::new(
            axum::http::StatusCode::NOT_FOUND,
            "no_employee_link",
            "Tu usuario no está vinculado a ningún empleado.",
        )
        .into());
    };
    let monday = at - Duration::days(i64::from(at.weekday().number_days_from_monday()));
    let from = q.from.unwrap_or(monday);
    let to = q.to.unwrap_or(from + Duration::days(6));
    if to < from {
        return Err(
            field_error("to", "before_from", "`to` no puede ser anterior a `from`.").into(),
        );
    }
    if (to - from).whole_days() + 1 > MAX_DAYS {
        return Err(field_error("to", "range_too_long", "Máximo 62 días.").into());
    }
    let name: String = sqlx::query_scalar("SELECT display_name FROM employees WHERE id = $1")
        .bind(employee_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(map_db)?
        .ok_or_else(ApiError::not_found)?;
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT s.id, s.work_date, (extract(epoch from s.start_time) / 60)::int AS start_min,
                (extract(epoch from s.end_time) / 60)::int AS end_min, s.modality,
                v.id AS version_id, v.label AS version_label, u.name AS unit_name, v.published_at
         FROM shift_assignments s
         JOIN schedule_versions v ON v.id = s.version_id AND v.status = 'published' AND v.kind = 'plan'
         JOIN org_units u ON u.id = v.unit_id
         WHERE s.employee_id = $1 AND s.work_date BETWEEN $2 AND $3
         ORDER BY s.work_date, s.start_time, s.id",
    )
    .bind(employee_id)
    .bind(from)
    .bind(to)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    // Si varias versiones publicadas cubren el mismo día, vale la publicada más recientemente.
    let mut latest: HashMap<Date, (Option<OffsetDateTime>, Uuid)> = HashMap::new();
    for r in &rows {
        let e = latest
            .entry(r.work_date)
            .or_insert((r.published_at, r.version_id));
        if (r.published_at, r.version_id) > *e {
            *e = (r.published_at, r.version_id);
        }
    }
    let rows: Vec<Row> = rows
        .into_iter()
        .filter(|r| {
            latest
                .get(&r.work_date)
                .is_some_and(|l| l.1 == r.version_id)
        })
        .collect();
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let acts: Vec<ActRow> = sqlx::query_as(
        "SELECT a.shift_id, a.activity_id, c.name, c.kind, c.color_token,
                (extract(epoch from a.start_time) / 60)::int AS start_min,
                (extract(epoch from a.end_time) / 60)::int AS end_min
         FROM activity_assignments a JOIN activities c ON c.id = a.activity_id
         WHERE a.shift_id = ANY($1) ORDER BY a.shift_id, a.start_time",
    )
    .bind(&ids)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?;
    let mut by_shift: HashMap<Uuid, Vec<MyActivity>> = HashMap::new();
    for a in acts {
        by_shift.entry(a.shift_id).or_default().push(MyActivity {
            activity_id: a.activity_id,
            name: a.name,
            kind: a.kind,
            color_token: a.color_token,
            start_time: lm(a.start_min)?,
            end_time: lm(a.end_min)?,
        });
    }
    let shifts = rows
        .into_iter()
        .map(|r| {
            Ok(MyShift {
                id: r.id,
                work_date: r.work_date,
                start_time: lm(r.start_min)?,
                end_time: lm(r.end_min)?,
                modality: r.modality,
                version_id: r.version_id,
                version_label: r.version_label,
                unit_name: r.unit_name,
                activities: by_shift.remove(&r.id).unwrap_or_default(),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Json(MySchedule {
        employee: NamedRef {
            id: employee_id,
            name,
        },
        from,
        to,
        shifts,
    }))
}
