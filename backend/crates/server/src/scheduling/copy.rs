//! Copia de versiones (POST /schedules con `copy_from_version_id` y POST /schedules/{id}/derive):
//! mismo criterio que el guardado individual (ADR-033); lo inválido se omite con su código.

use std::collections::{HashMap, HashSet};

use aquaplan_core::schedule::validate_shift;
use serde::Serialize;
use sqlx::{Postgres, Transaction};
use time::{Date, Duration};
use utoipa::ToSchema;
use uuid::Uuid;

use super::{
    findings::{first_error_code, shift_input},
    support::{
        ScheduleError, VersionMeta, load_catalog, load_hierarchy, load_profiles, load_shifts,
        map_db, memberships, openings, profile_at,
    },
};
use crate::platform::{error::ApiError, state::AppState};

#[derive(Debug, Serialize, ToSchema)]
pub struct Skipped {
    pub employee_id: Uuid,
    pub employee_name: String,
    /// Fecha del turno ya desplazada al nuevo periodo.
    pub work_date: Option<Date>,
    /// `employee_not_in_unit`, `date_outside_period` o el primer código de error de validación
    /// que haría rechazar el turno copiado (p. ej. `closed_day`, `meal_minutes_mismatch`).
    pub code: String,
}

pub struct CopyPlan {
    pub src_ids: Vec<Uuid>,
    pub new_ids: Vec<Uuid>,
    pub new_dates: Vec<Date>,
    pub skipped: Vec<Skipped>,
}

/// Calcula qué turnos de `src` se copian a (`unit_id`, `period_start..period_end`).
pub async fn plan_copy(
    state: &AppState,
    src: &VersionMeta,
    unit_id: Uuid,
    period_start: Date,
    period_end: Date,
) -> Result<CopyPlan, ApiError> {
    let offset = (period_start - src.period_start).whole_days();
    let mut conn = state.pool.acquire().await.map_err(map_db)?;
    let rows = load_shifts(&mut conn, src.id, None, None).await?;
    drop(conn);
    let shifted: Vec<Option<Date>> = rows
        .iter()
        .map(|r| {
            r.work_date
                .checked_add(Duration::days(offset))
                .filter(|d| *d >= period_start && *d < period_end)
        })
        .collect();
    let mut dates: Vec<Date> = shifted.iter().flatten().copied().collect();
    dates.sort();
    dates.dedup();
    let mut emps: Vec<Uuid> = rows.iter().map(|r| r.employee_id).collect();
    emps.sort();
    emps.dedup();
    let names: HashMap<Uuid, String> = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, display_name FROM employees WHERE id = ANY($1)",
    )
    .bind(&emps)
    .fetch_all(&state.pool)
    .await
    .map_err(map_db)?
    .into_iter()
    .collect();
    let h = load_hierarchy(&state.pool).await?;
    let (members, catalog, open) = tokio::try_join!(
        memberships(&state.pool, &h, unit_id, &dates, Some(&emps)),
        load_catalog(&state.pool),
        openings(&state.pool, &h, unit_id, &dates),
    )?;
    let profiles = match (dates.first(), dates.last()) {
        (Some(&f), Some(&l)) => load_profiles(&state.pool, &emps, f, l).await?,
        _ => HashMap::new(),
    };
    let ok: HashSet<(Uuid, Date)> = members
        .iter()
        .map(|m| (m.employee_id, m.work_date))
        .collect();
    let mut p = CopyPlan {
        src_ids: Vec::new(),
        new_ids: Vec::new(),
        new_dates: Vec::new(),
        skipped: Vec::new(),
    };
    let mut rows_sorted: Vec<_> = rows.iter().zip(shifted).collect();
    rows_sorted.sort_by_key(|(r, nd)| (*nd, names.get(&r.employee_id), r.id));
    for (r, nd) in rows_sorted {
        let name = names.get(&r.employee_id).cloned().unwrap_or_default();
        let skip = |code: String, date: Option<Date>| Skipped {
            employee_id: r.employee_id,
            employee_name: name.clone(),
            work_date: date,
            code,
        };
        let Some(d) = nd else {
            p.skipped.push(skip("date_outside_period".into(), None));
            continue;
        };
        if !ok.contains(&(r.employee_id, d)) {
            p.skipped.push(skip("employee_not_in_unit".into(), Some(d)));
            continue;
        }
        // Misma regla que el guardado individual (ADR-033): sin errores.
        let mut input = shift_input(r);
        input.work_date = d;
        input.id = None;
        let profile = profile_at(&profiles, r.employee_id, d).map(|x| x.to_core());
        let opening = open.get(&d).copied().flatten();
        if let Some(code) =
            first_error_code(&validate_shift(&input, &catalog, profile.as_ref(), opening))
        {
            p.skipped.push(skip(code.to_owned(), Some(d)));
            continue;
        }
        p.src_ids.push(r.id);
        p.new_ids.push(Uuid::now_v7());
        p.new_dates.push(d);
    }
    Ok(p)
}

/// Inserta la versión (borrador) y, si hay plan, copia turnos y actividades. Devuelve el id.
#[allow(clippy::too_many_arguments)]
pub async fn insert_version(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    unit_id: Uuid,
    period_start: Date,
    period_end: Date,
    kind: &str,
    base: Option<Uuid>,
    label: &str,
    plan: Option<&CopyPlan>,
) -> Result<Uuid, ScheduleError> {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO schedule_versions (unit_id, period, kind, status, base_version_id, label,
                                        created_by, status_changed_by)
         VALUES ($1, daterange($2::date, $3::date), $4, 'draft', $5, $6, $7, $7) RETURNING id",
    )
    .bind(unit_id)
    .bind(period_start)
    .bind(period_end)
    .bind(kind)
    .bind(base)
    .bind(label)
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await?;
    if let Some(p) = plan.filter(|p| !p.src_ids.is_empty()) {
        sqlx::query(
            "INSERT INTO shift_assignments (id, version_id, employee_id, work_date, start_time,
                    end_time, modality, note, template_id)
             SELECT m.new_id, $1, s.employee_id, m.new_date, s.start_time, s.end_time,
                    s.modality, s.note, s.template_id
             FROM unnest($2::uuid[], $3::uuid[], $4::date[]) AS m(src_id, new_id, new_date)
             JOIN shift_assignments s ON s.id = m.src_id",
        )
        .bind(id)
        .bind(&p.src_ids)
        .bind(&p.new_ids)
        .bind(&p.new_dates)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time)
             SELECT m.new_id, a.activity_id, a.start_time, a.end_time
             FROM unnest($1::uuid[], $2::uuid[]) AS m(src_id, new_id)
             JOIN activity_assignments a ON a.shift_id = m.src_id",
        )
        .bind(&p.src_ids)
        .bind(&p.new_ids)
        .execute(&mut **tx)
        .await?;
    }
    Ok(id)
}
