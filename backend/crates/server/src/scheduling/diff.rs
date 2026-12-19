//! Comparación de dos versiones por empleado y día (S3).

use std::collections::{BTreeMap, HashMap};

use axum::{Json, extract::State};
use serde::Serialize;
use time::Date;
use utoipa::ToSchema;
use uuid::Uuid;

use super::support::{ActivityOut, ScheduleError, ShiftOut, authorize, load_shifts, map_db};
use crate::{
    identity::CurrentUser,
    platform::{request::ApiPath as Path, state::AppState},
};
use aquaplan_core::schedule::LocalMinute;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DiffActivity {
    pub activity_id: Uuid,
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "12:30")]
    pub end_time: LocalMinute,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
pub struct DiffShift {
    #[schema(value_type = String, example = "08:30")]
    pub start_time: LocalMinute,
    #[schema(value_type = String, example = "17:30")]
    pub end_time: LocalMinute,
    pub modality: String,
    pub activities: Vec<DiffActivity>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiffChange {
    pub employee_id: Uuid,
    pub employee_name: String,
    pub work_date: Date,
    /// `added`, `removed` o `changed`.
    pub change: String,
    /// Turnos del día en la versión `a` (vacío si `added`).
    pub before: Vec<DiffShift>,
    /// Turnos del día en la versión `b` (vacío si `removed`).
    pub after: Vec<DiffShift>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiffSummary {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub unchanged: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiffVersionRef {
    pub id: Uuid,
    pub label: String,
    pub status: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiffOut {
    pub a: DiffVersionRef,
    pub b: DiffVersionRef,
    pub summary: DiffSummary,
    /// Solo lo distinto; orden: nombre de empleado, fecha.
    pub changes: Vec<DiffChange>,
}

fn describe(s: &ShiftOut) -> DiffShift {
    DiffShift {
        start_time: s.start_time,
        end_time: s.end_time,
        modality: s.modality.clone(),
        activities: s
            .activities
            .iter()
            .map(|a: &ActivityOut| DiffActivity {
                activity_id: a.activity_id,
                start_time: a.start_time,
                end_time: a.end_time,
            })
            .collect(),
    }
}

type Day = (Uuid, Date);

fn group(shifts: &[ShiftOut]) -> HashMap<Day, Vec<DiffShift>> {
    let mut m: HashMap<Day, Vec<DiffShift>> = HashMap::new();
    for s in shifts {
        m.entry((s.employee_id, s.work_date))
            .or_default()
            .push(describe(s));
    }
    for v in m.values_mut() {
        v.sort_by_key(|d| (d.start_time, d.end_time));
    }
    m
}

/// GET /schedules/{a}/diff/{b}
#[utoipa::path(get, path = "/api/v1/schedules/{a}/diff/{b}", tag = "schedules",
    params(("a" = Uuid, Path, description = "Versión de referencia («antes»)"),
        ("b" = Uuid, Path, description = "Versión comparada («después»)")),
    responses((status = 200, body = DiffOut), (status = 400, body = crate::openapi::ErrorEnvelope),
        (status = 404, body = crate::openapi::ErrorEnvelope)),
    security(("session_cookie" = [])))]
pub async fn diff(
    State(state): State<AppState>,
    user: CurrentUser,
    Path((a, b)): Path<(Uuid, Uuid)>,
) -> Result<Json<DiffOut>, ScheduleError> {
    let ma = authorize(&state, &user, a, false).await?;
    let mb = authorize(&state, &user, b, false).await?;
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let sa = load_shifts(&mut conn, a, None, None).await?;
    let sb = load_shifts(&mut conn, b, None, None).await?;
    drop(conn);
    let (ga, gb) = (group(&sa), group(&sb));
    let mut keys: Vec<Day> = ga.keys().chain(gb.keys()).copied().collect();
    keys.sort();
    keys.dedup();
    let mut changes = Vec::new();
    let mut summary = DiffSummary {
        added: 0,
        removed: 0,
        changed: 0,
        unchanged: 0,
    };
    for k in keys {
        let (before, after) = (ga.get(&k), gb.get(&k));
        let kind = match (before, after) {
            (None, Some(_)) => "added",
            (Some(_), None) => "removed",
            (Some(x), Some(y)) if x != y => "changed",
            _ => {
                summary.unchanged += 1;
                continue;
            }
        };
        match kind {
            "added" => summary.added += 1,
            "removed" => summary.removed += 1,
            _ => summary.changed += 1,
        }
        changes.push(DiffChange {
            employee_id: k.0,
            employee_name: String::new(),
            work_date: k.1,
            change: kind.to_owned(),
            before: before.cloned().unwrap_or_default(),
            after: after.cloned().unwrap_or_default(),
        });
    }
    let ids: Vec<Uuid> = {
        let mut v: Vec<Uuid> = changes.iter().map(|c| c.employee_id).collect();
        v.sort();
        v.dedup();
        v
    };
    let names: BTreeMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, display_name FROM employees WHERE id = ANY($1)",
    )
    .bind(&ids)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?
    .into_iter()
    .collect();
    for c in &mut changes {
        c.employee_name = names.get(&c.employee_id).cloned().unwrap_or_default();
    }
    changes.sort_by(|x, y| {
        (&x.employee_name, x.employee_id, x.work_date).cmp(&(
            &y.employee_name,
            y.employee_id,
            y.work_date,
        ))
    });
    Ok(Json(DiffOut {
        a: DiffVersionRef {
            id: ma.id,
            label: ma.label,
            status: ma.status,
        },
        b: DiffVersionRef {
            id: mb.id,
            label: mb.label,
            status: mb.status,
        },
        summary,
        changes,
    }))
}
