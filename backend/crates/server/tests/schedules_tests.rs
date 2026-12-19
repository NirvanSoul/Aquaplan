//! Pruebas de horarios (S2-05/S2-06): versiones, turnos, bloque, hallazgos, cobertura, CSV.
//! Todo sintético. Requiere `DATABASE_URL` (ver `docs/sprints/SPRINT_01_PLAN.md`).
mod common;
use std::time::Instant;

use aquaplan_server::{
    identity::csrf::require_csrf_header,
    platform::{config::Config, request::request_context, state::AppState},
    scheduling::support::map_db,
};
use axum::{Router, http::Method, middleware};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Aplicación con las rutas de horarios montadas aquí y el resto (`app`) como respaldo, de modo
/// que funciona antes y después de que el integrador cablee `scheduling::router()` en `lib.rs`.
fn test_app(pool: PgPool) -> Router {
    let state = AppState::new(pool, Config::for_tests(true));
    Router::new()
        .nest("/api/v1", aquaplan_server::scheduling::router())
        .with_state(state.clone())
        .layer(middleware::from_fn(require_csrf_header))
        .layer(middleware::from_fn(request_context))
        .fallback_service(aquaplan_server::app(state))
}

async fn call(
    app: &Router,
    cookie: &str,
    m: Method,
    uri: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let r = send(
        app,
        req(m, &format!("/api/v1{uri}"), Some(cookie), true, body),
    )
    .await;
    (r.status().as_u16(), json(r).await)
}

async fn get(app: &Router, cookie: &str, uri: &str) -> (u16, Value) {
    call(app, cookie, Method::GET, uri, None).await
}

fn uid(v: &Value) -> Uuid {
    v.as_str().expect("str").parse().expect("uuid")
}

async fn audit_count(pool: &PgPool, action: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs WHERE action = $1")
        .bind(action)
        .fetch_one(pool)
        .await
        .expect("count")
}

async fn shift_total(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM shift_assignments")
        .fetch_one(pool)
        .await
        .expect("count")
}

struct Fx {
    app: Router,
    pool: PgPool,
    s: Seed,
    pl: String,
    sup: String,
    agent: String,
    /// Dos en el equipo del nieto, uno en el del hijo, uno en `other`.
    e1: Uuid,
    e2: Uuid,
    e3: Uuid,
    out: Uuid,
    team_child: Uuid,
    act_call: Uuid,
    act_meal: Uuid,
    act_off: Uuid,
    tpl8: Uuid,
}

/// Lunes.
const MON: &str = "2027-03-01";

async fn team(pool: &PgPool, unit: Uuid, code: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO teams (unit_id, code, name, valid_during) VALUES ($1,$2,$2,'[2020-01-01,)') RETURNING id",
    )
    .bind(unit)
    .bind(code)
    .fetch_one(pool)
    .await
    .expect("team")
}

async fn emp(pool: &PgPool, name: &str, team: Uuid) -> Uuid {
    let id: Uuid =
        sqlx::query_scalar("INSERT INTO employees (display_name) VALUES ($1) RETURNING id")
            .bind(name)
            .fetch_one(pool)
            .await
            .expect("employee");
    sqlx::query("INSERT INTO team_memberships (employee_id, team_id, valid_during) VALUES ($1,$2,'[2020-01-01,)')")
        .bind(id)
        .bind(team)
        .execute(pool)
        .await
        .expect("membership");
    id
}

async fn activity(
    pool: &PgPool,
    code: &str,
    kind: &str,
    paid: bool,
    cap: bool,
    active: bool,
) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO activities (code, name, kind, is_paid, counts_toward_capacity, color_token, active)
         VALUES ($1,$1,$2,$3,$4,'tok',$5) RETURNING id",
    )
    .bind(code)
    .bind(kind)
    .bind(paid)
    .bind(cap)
    .bind(active)
    .fetch_one(pool)
    .await
    .expect("activity")
}

async fn fixture(pool: PgPool) -> Fx {
    let s = seed(&pool).await;
    let app = test_app(pool.clone());
    let pl = login(&app, s.planning).await;
    let sup = login(&app, s.supervisor).await;
    let agent = login(&app, s.plain).await;
    let t_grand = team(&pool, s.grandchild, "T-GRAND").await;
    let team_child = team(&pool, s.child, "T-CHILD").await;
    let t_other = team(&pool, s.other, "T-OTHER").await;
    let e1 = emp(&pool, "Persona 0001", t_grand).await;
    let e2 = emp(&pool, "Persona 0002", t_grand).await;
    let e3 = emp(&pool, "Persona 0003", team_child).await;
    let out = emp(&pool, "Persona 0004", t_other).await;
    let act_call = activity(&pool, "LLAM", "work", true, true, true).await;
    let act_meal = activity(&pool, "ALM", "meal", false, false, true).await;
    let act_off = activity(&pool, "OFF", "work", true, false, false).await;
    let p8: Uuid = sqlx::query_scalar(
        "INSERT INTO work_profiles (code, name, paid_minutes, meal_minutes, break_minutes) VALUES ('J8','Jornada 8 h (demo)',480,60,0) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("profile");
    // e2 sin perfil a propósito (aviso `no_work_profile`).
    for e in [e1, e3, out] {
        sqlx::query("INSERT INTO employee_work_profiles (employee_id, work_profile_id, valid_during) VALUES ($1,$2,'[2020-01-01,)')")
            .bind(e)
            .bind(p8)
            .execute(&pool)
            .await
            .expect("ewp");
    }
    let cal: Uuid = sqlx::query_scalar(
        "INSERT INTO calendars (code, name, timezone) VALUES ('CAL','Calendario (demo)','Europe/Madrid') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("calendar");
    sqlx::query("INSERT INTO calendar_hours (calendar_id, weekday, opens_at, closes_at, valid_during) SELECT $1, d, '08:30', '18:30', '[2020-01-01,)' FROM generate_series(1,5) d")
        .bind(cal)
        .execute(&pool)
        .await
        .expect("hours");
    sqlx::query("INSERT INTO unit_calendars (unit_id, calendar_id, valid_during) VALUES ($1,$2,'[2020-01-01,)')")
        .bind(s.root)
        .bind(cal)
        .execute(&pool)
        .await
        .expect("unit calendar");
    let tpl8: Uuid = sqlx::query_scalar(
        "INSERT INTO shift_templates (code, name, start_time, end_time, work_profile_id, modality) VALUES ('T8','Turno 8 h (demo)','08:30','17:30',$1,'onsite') RETURNING id",
    )
    .bind(p8)
    .fetch_one(&pool)
    .await
    .expect("template");
    for (a, st, en) in [
        (act_call, "08:30", "12:30"),
        (act_meal, "12:30", "13:30"),
        (act_call, "13:30", "17:30"),
    ] {
        sqlx::query("INSERT INTO shift_template_activities (template_id, activity_id, start_time, end_time) VALUES ($1,$2,$3::time,$4::time)")
            .bind(tpl8)
            .bind(a)
            .bind(st)
            .bind(en)
            .execute(&pool)
            .await
            .expect("tpl act");
    }
    Fx {
        app,
        pool,
        s,
        pl,
        sup,
        agent,
        e1,
        e2,
        e3,
        out,
        team_child,
        act_call,
        act_meal,
        act_off,
        tpl8,
    }
}

impl Fx {
    async fn version(&self, unit: Uuid, start: &str, days: i32) -> Uuid {
        let (st, v) = call(
            &self.app,
            &self.pl,
            Method::POST,
            "/schedules",
            Some(json!({"unit_id": unit, "period_start": start, "days": days, "kind": "plan", "label": "Borrador de prueba"})),
        )
        .await;
        assert_eq!(st, 201, "{v}");
        uid(&v["version"]["id"])
    }

    fn full_day(&self, emp: Uuid, date: &str) -> Value {
        json!({
            "employee_id": emp, "work_date": date, "start_time": "08:30", "end_time": "17:30",
            "modality": "onsite",
            "activities": [
                {"activity_id": self.act_call, "start_time": "08:30", "end_time": "12:30"},
                {"activity_id": self.act_meal, "start_time": "12:30", "end_time": "13:30"},
                {"activity_id": self.act_call, "start_time": "13:30", "end_time": "17:30"}
            ]
        })
    }

    /// Turno 08:30-17:30 con el almuerzo (60 min) en 12:00-13:00 (otra posición válida).
    fn full_day_b(&self, emp: Uuid, date: &str) -> Value {
        let mut b = self.full_day(emp, date);
        b["activities"] = json!([
            {"activity_id": self.act_call, "start_time": "08:30", "end_time": "12:00"},
            {"activity_id": self.act_meal, "start_time": "12:00", "end_time": "13:00"},
            {"activity_id": self.act_call, "start_time": "13:00", "end_time": "17:30"}
        ]);
        b
    }

    async fn add(&self, v: Uuid, body: Value) -> (u16, Value) {
        call(
            &self.app,
            &self.pl,
            Method::POST,
            &format!("/schedules/{v}/shifts"),
            Some(body),
        )
        .await
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn create_copy_reports_skipped(pool: PgPool) {
    let f = fixture(pool).await;
    // Origen en la raíz (incluye a `out`, de la unidad hermana), 7 días desde el lunes.
    let src = f.version(f.s.root, MON, 7).await;
    for (e, d) in [(f.e1, MON), (f.e1, "2027-03-05"), (f.out, MON)] {
        let (st, b) = f.add(src, f.full_day(e, d)).await;
        assert_eq!(st, 201, "{b}");
    }
    let (st, c) = call(
        &f.app,
        &f.pl,
        Method::POST,
        "/schedules",
        Some(json!({"unit_id": f.s.child, "period_start": "2027-03-08", "days": 3, "kind": "scenario",
            "label": "Copia", "copy_from_version_id": src, "reason": "prueba"})),
    )
    .await;
    assert_eq!(st, 201, "{c}");
    let v = &c["version"];
    assert_eq!(v["status"], "draft");
    assert_eq!(v["base_version_id"], src.to_string());
    assert_eq!(v["period_start"], "2027-03-08");
    assert_eq!(v["period_end_exclusive"], "2027-03-11");
    assert_eq!(v["shift_count"], 1);
    assert_eq!(v["unit"]["name"], "U-CHILD");
    let skipped = c["skipped"].as_array().expect("skipped");
    let codes: Vec<&str> = skipped
        .iter()
        .map(|s| s["code"].as_str().expect("code"))
        .collect();
    assert_eq!(skipped.len(), 2, "{c}");
    assert!(codes.contains(&"date_outside_period") && codes.contains(&"employee_not_in_unit"));
    let nin = skipped
        .iter()
        .find(|s| s["code"] == "employee_not_in_unit")
        .expect("nin");
    assert_eq!(nin["employee_name"], "Persona 0004");
    assert_eq!(nin["work_date"], "2027-03-08");
    // El turno copiado conserva sus actividades y se desplazó una semana.
    let (st, d) = get(
        &f.app,
        &f.pl,
        &format!("/schedules/{}", v["id"].as_str().expect("id")),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(d["shifts"][0]["work_date"], "2027-03-08");
    assert_eq!(d["shifts"][0]["activities"].as_array().expect("a").len(), 3);
    assert_eq!(audit_count(&f.pool, "schedule.create").await, 2);
    // Validación de entrada.
    for body in [
        json!({"unit_id": f.s.child, "period_start": MON, "days": 43, "kind": "plan", "label": "x"}),
        json!({"unit_id": f.s.child, "period_start": MON, "days": 0, "kind": "plan", "label": "x"}),
        json!({"unit_id": f.s.child, "period_start": MON, "days": 7, "kind": "otro", "label": "x"}),
        json!({"unit_id": f.s.child, "period_start": MON, "days": 7, "kind": "plan", "label": "  "}),
    ] {
        let (st, _) = call(&f.app, &f.pl, Method::POST, "/schedules", Some(body)).await;
        assert_eq!(st, 400);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn shift_crud_findings_and_revisions(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let (st, d) = get(&f.app, &f.pl, &format!("/schedules/{v}")).await;
    assert_eq!(st, 200);
    // Empleados en el subárbol del hijo (e1, e2, e3), no `out`.
    let names: Vec<&str> = d["employees"]
        .as_array()
        .expect("e")
        .iter()
        .map(|e| e["display_name"].as_str().expect("n"))
        .collect();
    assert_eq!(names, ["Persona 0001", "Persona 0002", "Persona 0003"]);
    assert_eq!(d["employees"][0]["team"]["name"], "T-GRAND");
    assert_eq!(d["employees"][0]["work_profile"]["code"], "J8");
    assert!(d["employees"][1]["work_profile"].is_null());

    // Alta válida: sin avisos.
    let (st, ok) = f.add(v, f.full_day(f.e1, MON)).await;
    assert_eq!(st, 201, "{ok}");
    assert_eq!(ok["findings"], json!([]));
    assert_eq!(ok["shift"]["revision"], 1);
    assert_eq!(ok["shift"]["start_time"], "08:30");
    let sid = uid(&ok["shift"]["id"]);

    // Errores bloqueantes: 400 validation_failed con findings.
    let mut bad = f.full_day(f.e3, MON);
    bad["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "08:00", "end_time": "09:00"}]);
    let (st, e) = f.add(v, bad).await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (400, Some("validation_failed"))
    );
    let fs = e["error"]["findings"].as_array().expect("f");
    assert!(
        fs.iter()
            .any(|x| x["code"] == "activity_outside_shift" && x["severity"] == "error")
    );
    assert!(e["error"]["correlation_id"].as_str().is_some());
    let mut inverted = f.full_day(f.e3, MON);
    inverted["start_time"] = json!("17:00");
    inverted["end_time"] = json!("09:00");
    inverted["activities"] = json!([]);
    let (st, e) = f.add(v, inverted).await;
    assert_eq!(st, 400);
    assert!(
        e["error"]["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|x| x["code"] == "invalid_time_range")
    );
    let mut inactive = f.full_day(f.e3, MON);
    inactive["activities"] =
        json!([{"activity_id": f.act_off, "start_time": "09:00", "end_time": "10:00"}]);
    let (_, e) = f.add(v, inactive).await;
    assert!(
        e["error"]["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|x| x["code"] == "inactive_catalog_item")
    );
    let (st, e) = f.add(v, f.full_day(f.out, MON)).await;
    assert_eq!(st, 400);
    assert!(
        e["error"]["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|x| x["code"] == "employee_not_in_unit")
    );
    let (st, e) = f.add(v, f.full_day(f.e3, "2027-04-01")).await;
    assert_eq!(st, 400);
    assert!(
        e["error"]["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|x| x["code"] == "date_outside_period")
    );
    let mut modal = f.full_day(f.e3, MON);
    modal["modality"] = json!("hibrido");
    let (st, e) = f.add(v, modal).await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (400, Some("validation_error"))
    );
    let mut late = f.full_day(f.e3, MON);
    late["end_time"] = json!("24:00");
    let (st, _) = f.add(v, late).await;
    assert_eq!(st, 400);
    assert_eq!(shift_total(&f.pool).await, 1, "los rechazos no escriben");
    assert_eq!(audit_count(&f.pool, "schedule.shift.create").await, 1);

    // Avisos: pasan (e2 sin perfil -> no_work_profile).
    let mut warn = f.full_day(f.e2, MON);
    warn["end_time"] = json!("14:30");
    warn["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "08:30", "end_time": "14:30"}]);
    let (st, w) = f.add(v, warn).await;
    assert_eq!(st, 201, "{w}");
    assert_eq!(w["findings"][0]["code"], "no_work_profile");
    assert_eq!(w["findings"][0]["severity"], "warning");
    assert!(
        w["findings"]
            .as_array()
            .expect("f")
            .iter()
            .all(|x| x["severity"] == "warning")
    );

    // Solape del mismo empleado: 409 por la BD (e2 sin perfil: el turno es válido salvo el solape).
    let mut overlap = f.full_day(f.e2, MON);
    overlap["start_time"] = json!("14:00");
    overlap["end_time"] = json!("16:00");
    overlap["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "14:00", "end_time": "16:00"}]);
    let (st, e) = f.add(v, overlap).await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("shift_overlap"))
    );

    // PUT con la revisión correcta; luego obsoleta.
    let mut upd = f.full_day_b(f.e1, MON);
    upd["note"] = json!("  nota sintética ");
    upd["revision"] = json!(1);
    upd["reason"] = json!("ajuste");
    let (st, u) = call(
        &f.app,
        &f.pl,
        Method::PUT,
        &format!("/schedules/{v}/shifts/{sid}"),
        Some(upd.clone()),
    )
    .await;
    assert_eq!(st, 200, "{u}");
    assert_eq!(u["shift"]["revision"], 2);
    assert_eq!(u["shift"]["note"], "nota sintética");
    assert_eq!(u["shift"]["activities"][1]["start_time"], "12:00");
    assert_eq!(u["findings"], json!([]));
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::PUT,
        &format!("/schedules/{v}/shifts/{sid}"),
        Some(upd),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("revision_conflict"))
    );
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!("/schedules/{v}/shifts/{sid}?revision=1"),
        None,
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("revision_conflict"))
    );
    // Un turno de otra versión no se resuelve por esta ruta.
    let other_v = f.version(f.s.child, "2027-03-08", 7).await;
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!("/schedules/{other_v}/shifts/{sid}?revision=2"),
        None,
    )
    .await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!("/schedules/{v}/shifts/{sid}?revision=2"),
        None,
    )
    .await;
    assert_eq!(st, 204);
    assert_eq!(shift_total(&f.pool).await, 1);
    assert_eq!(audit_count(&f.pool, "schedule.shift.update").await, 1);
    assert_eq!(audit_count(&f.pool, "schedule.shift.delete").await, 1);
    let acts: i64 = sqlx::query_scalar("SELECT count(*) FROM activity_assignments")
        .fetch_one(&f.pool)
        .await
        .expect("c");
    assert_eq!(acts, 1, "el borrado arrastra las actividades");
}

#[sqlx::test(migrations = "../../migrations")]
async fn concurrent_puts_one_wins(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    for round in 0..5 {
        let date = format!("2027-03-0{}", 1 + round);
        let (st, c) = f.add(v, f.full_day(f.e1, &date)).await;
        assert_eq!(st, 201, "{c}");
        let sid = uid(&c["shift"]["id"]);
        let mk = |b_variant: bool| {
            let mut b = if b_variant {
                f.full_day_b(f.e1, &date)
            } else {
                f.full_day(f.e1, &date)
            };
            b["revision"] = json!(1);
            b
        };
        let uri = format!("/schedules/{v}/shifts/{sid}");
        let (a, b) = tokio::join!(
            call(&f.app, &f.pl, Method::PUT, &uri, Some(mk(true))),
            call(&f.app, &f.pl, Method::PUT, &uri, Some(mk(false))),
        );
        let mut got = [a.0, b.0];
        got.sort_unstable();
        assert_eq!(got, [200, 409], "ronda {round}: {a:?} {b:?}");
        let loser = if a.0 == 409 { &a.1 } else { &b.1 };
        assert_eq!(loser["error"]["code"], "revision_conflict");
        let rev: i32 = sqlx::query_scalar("SELECT revision FROM shift_assignments WHERE id = $1")
            .bind(sid)
            .fetch_one(&f.pool)
            .await
            .expect("rev");
        assert_eq!(rev, 2);
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn published_version_is_immutable(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let (_, c) = f.add(v, f.full_day(f.e1, MON)).await;
    let sid = uid(&c["shift"]["id"]);
    sqlx::query("UPDATE schedule_versions SET status = 'published' WHERE id = $1")
        .bind(v)
        .execute(&f.pool)
        .await
        .expect("publish");
    let code = |e: &Value| e["error"]["code"].as_str().map(str::to_owned);
    let (st, e) = f.add(v, f.full_day(f.e2, MON)).await;
    assert_eq!(
        (st, code(&e).as_deref()),
        (409, Some("version_not_editable"))
    );
    let mut upd = f.full_day(f.e1, MON);
    upd["revision"] = json!(1);
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::PUT,
        &format!("/schedules/{v}/shifts/{sid}"),
        Some(upd),
    )
    .await;
    assert_eq!(
        (st, code(&e).as_deref()),
        (409, Some("version_not_editable"))
    );
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!("/schedules/{v}/shifts/{sid}?revision=1"),
        None,
    )
    .await;
    assert_eq!(
        (st, code(&e).as_deref()),
        (409, Some("version_not_editable"))
    );
    let (st, e) = call(&f.app, &f.pl, Method::POST, &format!("/schedules/{v}/shifts/bulk"),
        Some(json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": [MON], "on_existing": "skip"}))).await;
    assert_eq!(
        (st, code(&e).as_deref()),
        (409, Some("version_not_editable"))
    );
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &format!("/schedules/{v}/discard"),
        Some(json!({"revision": 1})),
    )
    .await;
    assert_eq!(
        (st, code(&e).as_deref()),
        (409, Some("version_not_editable"))
    );
    let (st, _) = get(&f.app, &f.pl, &format!("/schedules/{v}")).await;
    assert_eq!(st, 200, "la lectura sigue disponible");
    assert_eq!(shift_total(&f.pool).await, 1);

    // Respaldo en BD: el SQLSTATE AQ001 del trigger se mapea a 409 aunque la app no lo detecte.
    let err = sqlx::query("DELETE FROM shift_assignments WHERE id = $1")
        .bind(sid)
        .execute(&f.pool)
        .await
        .expect_err("trigger");
    let api = map_db(err);
    assert_eq!(
        (api.status.as_u16(), api.code.as_str()),
        (409, "version_not_editable")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn db_errors_map_to_contract(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let (_, c) = f.add(v, f.full_day(f.e1, MON)).await;
    let sid = uid(&c["shift"]["id"]);
    // 23P01: solape de turnos.
    let err = sqlx::query("INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time, modality) VALUES ($1,$2,$3::date,'10:00','11:00','onsite')")
        .bind(v).bind(f.e1).bind(MON).execute(&f.pool).await.expect_err("excl");
    let api = map_db(err);
    assert_eq!(
        (api.status.as_u16(), api.code.as_str()),
        (409, "shift_overlap")
    );
    // 23P01 en actividades: se informa como 400 activity_overlap.
    let err = sqlx::query("INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time) VALUES ($1,$2,'09:00','10:00')")
        .bind(sid).bind(f.act_call).execute(&f.pool).await.expect_err("excl act");
    assert_eq!(map_db(err).code, "activity_overlap");
    // AQ002: fecha fuera del periodo.
    let err = sqlx::query("INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time, modality) VALUES ($1,$2,'2030-01-01','10:00','11:00','onsite')")
        .bind(v).bind(f.e1).execute(&f.pool).await.expect_err("aq002");
    assert_eq!(map_db(err).code, "date_outside_period");
    // AQ003 aparece en el COMMIT (trigger diferido): acortar el turno dejando actividades fuera.
    let mut tx = f.pool.begin().await.expect("tx");
    sqlx::query("UPDATE shift_assignments SET end_time = '10:00' WHERE id = $1")
        .bind(sid)
        .execute(&mut *tx)
        .await
        .expect("update");
    let err = tx.commit().await.expect_err("aq003 en commit");
    let api = map_db(err);
    assert_eq!(
        (api.status.as_u16(), api.code.as_str()),
        (400, "activity_outside_shift")
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn scope_permissions_and_csrf(pool: PgPool) {
    let f = fixture(pool).await;
    let in_scope = f.version(f.s.child, MON, 7).await;
    let root_v = f.version(f.s.root, MON, 7).await;
    let other_v = f.version(f.s.other, MON, 7).await;
    let (_, c) = f.add(in_scope, f.full_day(f.e1, MON)).await;
    let sid = uid(&c["shift"]["id"]);

    // Supervisor (ámbito: hijo): lee lo suyo, 404 en lo ajeno, 403 al mutar lo visible.
    let (st, d) = get(&f.app, &f.sup, &format!("/schedules/{in_scope}")).await;
    assert_eq!(st, 200, "{d}");
    for uri in [
        format!("/schedules/{root_v}"),
        format!("/schedules/{other_v}"),
        format!("/schedules/{root_v}/findings"),
        format!("/schedules/{other_v}/coverage?date={MON}"),
        format!("/schedules/{root_v}/export.csv"),
    ] {
        assert_eq!(get(&f.app, &f.sup, &uri).await.0, 404, "{uri}");
    }
    let (st, l) = get(&f.app, &f.sup, "/schedules").await;
    assert_eq!(st, 200);
    let ids: Vec<&str> = l
        .as_array()
        .expect("l")
        .iter()
        .map(|v| v["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, [in_scope.to_string()]);
    let (st, _) = get(&f.app, &f.sup, &format!("/schedules?unit_id={}", f.s.other)).await;
    assert_eq!(st, 404);
    let mutations: Vec<(Method, String, Option<Value>)> = vec![
        (
            Method::POST,
            format!("/schedules/{in_scope}/shifts"),
            Some(f.full_day(f.e2, MON)),
        ),
        (
            Method::PUT,
            format!("/schedules/{in_scope}/shifts/{sid}"),
            {
                let mut b = f.full_day(f.e1, MON);
                b["revision"] = json!(1);
                Some(b)
            },
        ),
        (
            Method::DELETE,
            format!("/schedules/{in_scope}/shifts/{sid}?revision=1"),
            None,
        ),
        (
            Method::POST,
            format!("/schedules/{in_scope}/shifts/bulk"),
            Some(
                json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": [MON], "on_existing": "skip"}),
            ),
        ),
        (
            Method::POST,
            format!("/schedules/{in_scope}/discard"),
            Some(json!({"revision": 1})),
        ),
        (
            Method::POST,
            "/schedules".to_owned(),
            Some(
                json!({"unit_id": f.s.child, "period_start": MON, "days": 7, "kind": "plan", "label": "x"}),
            ),
        ),
    ];
    for (m, uri, b) in mutations {
        let (st, e) = call(&f.app, &f.sup, m.clone(), &uri, b.clone()).await;
        assert_eq!(
            (st, e["error"]["code"].as_str()),
            (403, Some("forbidden")),
            "{m} {uri}"
        );
    }
    // Crear en una unidad no visible: 404 (no se divulga).
    let (st, _) = call(&f.app, &f.sup, Method::POST, "/schedules",
        Some(json!({"unit_id": f.s.other, "period_start": MON, "days": 7, "kind": "plan", "label": "x"}))).await;
    assert_eq!(st, 404);
    // Mutaciones ajenas: 404.
    let (st, _) = f_post(
        &f,
        &f.sup,
        &format!("/schedules/{root_v}/shifts"),
        f.full_day(f.e1, MON),
    )
    .await;
    assert_eq!(st, 404);
    // Nada se escribió con las denegaciones.
    assert_eq!(shift_total(&f.pool).await, 1);

    // Agente: sin schedule.read.
    assert_eq!(get(&f.app, &f.agent, "/schedules").await.0, 403);
    assert_eq!(
        get(&f.app, &f.agent, &format!("/schedules/{in_scope}"))
            .await
            .0,
        404
    );
    assert_eq!(
        f_post(
            &f,
            &f.agent,
            &format!("/schedules/{in_scope}/shifts"),
            f.full_day(f.e2, MON)
        )
        .await
        .0,
        404
    );
    // Sin sesión.
    let r = send(
        &f.app,
        req(Method::GET, "/api/v1/schedules", None, false, None),
    )
    .await;
    assert_eq!(r.status(), 401);
    // CSRF: sin la cabecera, 403 csrf_header_missing y sin efectos.
    let r = send(
        &f.app,
        req(
            Method::POST,
            &format!("/api/v1/schedules/{in_scope}/shifts"),
            Some(&f.pl),
            false,
            Some(f.full_day(f.e2, MON)),
        ),
    )
    .await;
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"]["code"], "csrf_header_missing");
    assert_eq!(shift_total(&f.pool).await, 1);
    // ID inexistente.
    assert_eq!(
        get(&f.app, &f.pl, &format!("/schedules/{}", Uuid::new_v4()))
            .await
            .0,
        404
    );
}

async fn f_post(f: &Fx, cookie: &str, uri: &str, body: Value) -> (u16, Value) {
    call(&f.app, cookie, Method::POST, uri, Some(body)).await
}

#[sqlx::test(migrations = "../../migrations")]
async fn list_filters(pool: PgPool) {
    let f = fixture(pool).await;
    let a = f.version(f.s.child, MON, 7).await;
    let b = f.version(f.s.root, "2027-04-05", 7).await;
    let (st, d) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &format!("/schedules/{b}/discard"),
        Some(json!({"revision": 1})),
    )
    .await;
    assert_eq!(st, 200, "{d}");
    assert_eq!(d["status"], "discarded");
    assert_eq!(d["revision"], 2);
    let ids = |v: &Value| -> Vec<String> {
        v.as_array()
            .expect("a")
            .iter()
            .map(|x| x["id"].as_str().expect("i").to_owned())
            .collect()
    };
    let q = |s: String| {
        let (app, pl) = (f.app.clone(), f.pl.clone());
        async move { get(&app, &pl, &s).await.1 }
    };
    assert_eq!(
        ids(&q("/schedules".into()).await),
        [b.to_string(), a.to_string()]
    );
    assert_eq!(
        ids(&q("/schedules?status=draft".into()).await),
        [a.to_string()]
    );
    assert_eq!(
        ids(&q("/schedules?status=discarded&kind=plan".into()).await),
        [b.to_string()]
    );
    assert_eq!(
        ids(&q("/schedules?kind=scenario".into()).await),
        Vec::<String>::new()
    );
    assert_eq!(
        ids(&q(format!("/schedules?unit_id={}", f.s.root)).await),
        [b.to_string()]
    );
    assert_eq!(
        ids(&q("/schedules?from=2027-03-07&to=2027-03-20".into()).await),
        [a.to_string()]
    );
    assert_eq!(
        ids(&q("/schedules?from=2027-04-11&to=2027-04-12".into()).await),
        [b.to_string()]
    );
    assert_eq!(get(&f.app, &f.pl, "/schedules?status=raro").await.0, 400);
    let l = q("/schedules?status=draft".into()).await;
    assert_eq!(l[0]["created_by_name"], "Planificación Demo");
    assert_eq!(l[0]["shift_count"], 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn bulk_skip_replace_limits_and_rollback(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let uri = format!("/schedules/{v}/shifts/bulk");
    let body = |on: &str| {
        json!({"template_id": f.tpl8, "employee_ids": [f.e1, f.e2, f.e3, f.out],
            "dates": [MON, "2027-03-02"], "on_existing": on, "reason": "alta en bloque"})
    };
    // Alta inicial: 3 empleados × 2 días creados; `out` omitido (2).
    let (st, r) = call(&f.app, &f.pl, Method::POST, &uri, Some(body("skip"))).await;
    assert_eq!(st, 200, "{r}");
    assert_eq!(
        (r["created"].as_i64(), r["replaced"].as_i64()),
        (Some(6), Some(0))
    );
    assert_eq!(r["skipped"].as_array().expect("s").len(), 2);
    assert!(
        r["skipped"]
            .as_array()
            .expect("s")
            .iter()
            .all(|s| s["code"] == "employee_not_in_unit" && s["employee_id"] == f.out.to_string())
    );
    assert_eq!(shift_total(&f.pool).await, 6);
    let acts: i64 = sqlx::query_scalar("SELECT count(*) FROM activity_assignments")
        .fetch_one(&f.pool)
        .await
        .expect("c");
    assert_eq!(acts, 18);
    assert_eq!(
        audit_count(&f.pool, "schedule.shift.bulk").await,
        1,
        "una sola entrada"
    );
    let summary: Value =
        sqlx::query_scalar("SELECT after FROM audit_logs WHERE action = 'schedule.shift.bulk'")
            .fetch_one(&f.pool)
            .await
            .expect("audit");
    assert_eq!(
        (summary["created"].as_i64(), summary["skipped"].as_i64()),
        (Some(6), Some(2))
    );
    // Repetir con skip: todo existe.
    let ids_before: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM shift_assignments ORDER BY id")
        .fetch_all(&f.pool)
        .await
        .expect("ids");
    let (_, r) = call(&f.app, &f.pl, Method::POST, &uri, Some(body("skip"))).await;
    assert_eq!(
        (r["created"].as_i64(), r["replaced"].as_i64()),
        (Some(0), Some(0))
    );
    let existing = r["skipped"]
        .as_array()
        .expect("s")
        .iter()
        .filter(|s| s["code"] == "shift_exists")
        .count();
    assert_eq!(existing, 6);
    let ids_same: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM shift_assignments ORDER BY id")
        .fetch_all(&f.pool)
        .await
        .expect("ids");
    assert_eq!(ids_before, ids_same);
    // Con replace: se sustituyen los 6 (ids nuevos).
    let (_, r) = call(&f.app, &f.pl, Method::POST, &uri, Some(body("replace"))).await;
    assert_eq!(
        (r["created"].as_i64(), r["replaced"].as_i64()),
        (Some(0), Some(6))
    );
    let ids_after: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM shift_assignments ORDER BY id")
        .fetch_all(&f.pool)
        .await
        .expect("ids");
    assert_eq!(ids_after.len(), 6);
    assert!(ids_after.iter().all(|i| !ids_before.contains(i)));
    // Sin hallazgos de integridad tras el bloque (e2 sin perfil -> aviso, no error).
    let (_, fnd) = get(&f.app, &f.pl, &format!("/schedules/{v}/findings")).await;
    assert!(
        fnd["findings"]
            .as_array()
            .expect("f")
            .iter()
            .all(|x| x["severity"] == "warning")
    );

    // Límites y entrada inválida: 400 sin efectos.
    let many: Vec<Uuid> = (0..1001).map(|_| Uuid::new_v4()).collect();
    let dates43: Vec<String> = (0..43).map(|_| MON.to_owned()).collect();
    let many_ok: Vec<Uuid> = (0..1000).map(|_| Uuid::new_v4()).collect();
    let dates11: Vec<String> = [
        "01", "02", "03", "04", "05", "06", "07", "08", "09", "10", "11",
    ]
    .iter()
    .map(|d| format!("2027-03-{d}"))
    .collect();
    for b in [
        json!({"template_id": f.tpl8, "employee_ids": many, "dates": [MON], "on_existing": "skip"}),
        json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": dates43, "on_existing": "skip"}),
        json!({"template_id": f.tpl8, "employee_ids": many_ok, "dates": dates11, "on_existing": "skip"}),
        json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": ["2027-04-01"], "on_existing": "skip"}),
        json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": [MON], "on_existing": "otro"}),
        json!({"template_id": f.tpl8, "employee_ids": [], "dates": [MON], "on_existing": "skip"}),
        json!({"template_id": Uuid::new_v4(), "employee_ids": [f.e1], "dates": [MON], "on_existing": "skip"}),
    ] {
        let (st, e) = call(&f.app, &f.pl, Method::POST, &uri, Some(b)).await;
        assert_eq!(st, 400, "{e}");
    }
    // Plantilla desactivada: 400.
    sqlx::query("UPDATE shift_templates SET active = false")
        .execute(&f.pool)
        .await
        .expect("off");
    let (st, _) = call(&f.app, &f.pl, Method::POST, &uri, Some(body("skip"))).await;
    assert_eq!(st, 400);
    sqlx::query("UPDATE shift_templates SET active = true")
        .execute(&f.pool)
        .await
        .expect("on");

    // Rollback total: un trigger de prueba hace fallar la inserción de actividades de un día.
    let v2 = f.version(f.s.child, "2027-03-08", 7).await;
    sqlx::query(
        "CREATE FUNCTION test_boom() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
           IF NEW.start_time = '13:30' THEN RAISE EXCEPTION 'boom'; END IF; RETURN NEW; END $$",
    )
    .execute(&f.pool)
    .await
    .expect("fn");
    sqlx::query("CREATE TRIGGER test_boom BEFORE INSERT ON activity_assignments FOR EACH ROW EXECUTE FUNCTION test_boom()")
        .execute(&f.pool).await.expect("trg");
    let shifts_before = shift_total(&f.pool).await;
    let audits_before = audit_count(&f.pool, "schedule.shift.bulk").await;
    let (st, e) = call(&f.app, &f.pl, Method::POST, &format!("/schedules/{v2}/shifts/bulk"),
        Some(json!({"template_id": f.tpl8, "employee_ids": [f.e1, f.e2], "dates": ["2027-03-08"], "on_existing": "replace"}))).await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (500, Some("internal_error"))
    );
    assert_eq!(
        shift_total(&f.pool).await,
        shifts_before,
        "sin escrituras parciales"
    );
    assert_eq!(
        audit_count(&f.pool, "schedule.shift.bulk").await,
        audits_before,
        "sin auditoría"
    );
    // Y un fallo con `replace` no deja borrados los turnos previos.
    let (st, _) = call(&f.app, &f.pl, Method::POST, &uri, Some(body("replace"))).await;
    assert_eq!(st, 500);
    let ids_now: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM shift_assignments WHERE version_id = $1 ORDER BY id")
            .bind(v)
            .fetch_all(&f.pool)
            .await
            .expect("ids");
    assert_eq!(ids_now, ids_after);
}

#[sqlx::test(migrations = "../../migrations")]
async fn discard_flow(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let uri = format!("/schedules/{v}/discard");
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &uri,
        Some(json!({"revision": 9})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("revision_conflict"))
    );
    assert_eq!(audit_count(&f.pool, "schedule.discard").await, 0);
    let (st, d) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &uri,
        Some(json!({"revision": 1, "reason": "obsoleto"})),
    )
    .await;
    assert_eq!(
        (st, d["status"].as_str(), d["revision"].as_i64()),
        (200, Some("discarded"), Some(2))
    );
    assert_eq!(audit_count(&f.pool, "schedule.discard").await, 1);
    let (st, e) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &uri,
        Some(json!({"revision": 2})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("version_not_editable"))
    );
    let (st, e) = f.add(v, f.full_day(f.e1, MON)).await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("version_not_editable"))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn findings_cover_profile_opening_and_membership(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    // Inserciones directas (como migrador) para fabricar situaciones que la API bloquearía.
    let ins = |emp: Uuid, date: &'static str, st: &'static str, en: &'static str| {
        let pool = f.pool.clone();
        async move {
            sqlx::query_scalar::<_, Uuid>(
                "INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time, modality)
                 VALUES ($1,$2,$3::date,$4::time,$5::time,'onsite') RETURNING id",
            )
            .bind(v).bind(emp).bind(date).bind(st).bind(en)
            .fetch_one(&pool).await.expect("shift")
        }
    };
    let s_out = ins(f.out, MON, "08:30", "09:30").await; // fuera de la unidad
    let s_mis = ins(f.e1, MON, "08:30", "14:30").await; // 6 h con perfil de 8 h
    let s_early = ins(f.e1, "2027-03-02", "07:30", "09:30").await;
    let s_sun = ins(f.e1, "2027-03-07", "09:00", "11:00").await; // domingo cerrado
    for (s, a, st, en) in [
        (s_mis, f.act_call, "08:30", "14:30"),
        (s_early, f.act_call, "07:30", "09:30"),
        (s_sun, f.act_call, "09:00", "11:00"),
    ] {
        sqlx::query("INSERT INTO activity_assignments (shift_id, activity_id, start_time, end_time) VALUES ($1,$2,$3::time,$4::time)")
            .bind(s).bind(a).bind(st).bind(en).execute(&f.pool).await.expect("act");
    }
    let (st, r) = get(&f.app, &f.pl, &format!("/schedules/{v}/findings")).await;
    assert_eq!(st, 200, "{r}");
    let list = r["findings"].as_array().expect("f");
    let has = |code: &str, shift: Uuid| {
        list.iter()
            .any(|x| x["code"] == code && x["shift_id"] == shift.to_string())
    };
    assert!(has("employee_not_in_unit", s_out));
    assert!(has("paid_minutes_mismatch", s_mis));
    assert!(has("meal_minutes_mismatch", s_mis));
    assert!(has("outside_opening_hours", s_early));
    assert!(has("closed_day", s_sun));
    let nin = list
        .iter()
        .find(|x| x["code"] == "employee_not_in_unit")
        .expect("nin");
    assert_eq!(
        (nin["severity"].as_str(), nin["work_date"].as_str()),
        (Some("error"), Some(MON))
    );
    // El detalle marca a quien tiene turnos pero no pertenece a la unidad.
    let (_, d) = get(&f.app, &f.pl, &format!("/schedules/{v}")).await;
    let o = d["employees"]
        .as_array()
        .expect("e")
        .iter()
        .find(|e| e["id"] == f.out.to_string())
        .expect("out");
    assert_eq!(o["in_unit"], false);
    assert!(o["team"].is_null());
}

#[sqlx::test(migrations = "../../migrations")]
async fn coverage_counts(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    // e3 sin perfil: así sus turnos parciales de la prueba no incumplen la jornada.
    sqlx::query("DELETE FROM employee_work_profiles WHERE employee_id = $1")
        .bind(f.e3)
        .execute(&f.pool)
        .await
        .expect("sin perfil");
    let (st, _) = f.add(v, f.full_day(f.e1, MON)).await;
    assert_eq!(st, 201);
    let mut e3 = f.full_day(f.e3, MON);
    e3["start_time"] = json!("09:00");
    e3["end_time"] = json!("12:00");
    e3["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "09:00", "end_time": "12:00"}]);
    assert_eq!(f.add(v, e3).await.0, 201);
    let mut e2 = f.full_day(f.e2, MON);
    e2["start_time"] = json!("10:15");
    e2["end_time"] = json!("10:45");
    e2["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "10:15", "end_time": "10:45"}]);
    assert_eq!(f.add(v, e2).await.0, 201);
    let (st, c) = get(
        &f.app,
        &f.pl,
        &format!("/schedules/{v}/coverage?date={MON}"),
    )
    .await;
    assert_eq!(st, 200, "{c}");
    assert_eq!(c["date"], MON);
    assert_eq!(c["opening"], json!({"start": "08:30", "end": "18:30"}));
    assert_eq!(c["block_minutes"], 30);
    let blocks = c["blocks"].as_array().expect("b");
    assert_eq!(blocks.len(), 20);
    let at = |s: &str| blocks.iter().find(|b| b["start"] == s).expect("block");
    assert_eq!(
        (
            at("08:30")["capacity_count"].as_u64(),
            at("08:30")["end"].as_str()
        ),
        (Some(1), Some("09:00"))
    );
    assert_eq!(at("09:00")["capacity_count"], 2);
    assert_eq!(
        (
            at("10:00")["capacity_count"].as_u64(),
            at("10:00")["partial_count"].as_u64()
        ),
        (Some(2), Some(1))
    );
    assert_eq!(
        (
            at("10:30")["capacity_count"].as_u64(),
            at("10:30")["partial_count"].as_u64()
        ),
        (Some(2), Some(1))
    );
    assert_eq!(at("12:30")["capacity_count"], 0, "almuerzo y fin de turno");
    assert_eq!(at("17:30")["capacity_count"], 0);
    // Bloque de 60 min.
    let (_, c) = get(
        &f.app,
        &f.pl,
        &format!("/schedules/{v}/coverage?date={MON}&block_minutes=60"),
    )
    .await;
    assert_eq!(c["blocks"].as_array().expect("b").len(), 10);
    // Día cerrado (domingo): sin ventana.
    let (st, c) = get(
        &f.app,
        &f.pl,
        &format!("/schedules/{v}/coverage?date=2027-03-07"),
    )
    .await;
    assert_eq!(st, 200);
    assert!(c["opening"].is_null());
    assert_eq!(c["blocks"], json!([]));
    // Errores de parámetros.
    assert_eq!(
        get(
            &f.app,
            &f.pl,
            &format!("/schedules/{v}/coverage?date={MON}&block_minutes=45")
        )
        .await
        .0,
        400
    );
    assert_eq!(
        get(
            &f.app,
            &f.pl,
            &format!("/schedules/{v}/coverage?date=2027-05-01")
        )
        .await
        .0,
        400
    );
    assert_eq!(
        get(&f.app, &f.pl, &format!("/schedules/{v}/coverage"))
            .await
            .0,
        400
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn csv_export_escapes_and_audits(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let evil = emp(&f.pool, "=SUM(1;2)", f.team_child).await;
    let mut b = f.full_day(evil, MON);
    b["note"] = json!("@cmd \"x\"; y");
    assert_eq!(f.add(v, b).await.0, 201);
    assert_eq!(f.add(v, f.full_day(f.e1, MON)).await.0, 201);
    let r = send(
        &f.app,
        req(
            Method::GET,
            &format!("/api/v1/schedules/{v}/export.csv"),
            Some(&f.pl),
            false,
            None,
        ),
    )
    .await;
    assert_eq!(r.status(), 200);
    let h = r.headers().clone();
    assert_eq!(h["content-type"], "text/csv; charset=utf-8");
    let cd = h["content-disposition"].to_str().expect("cd");
    assert_eq!(
        cd,
        "attachment; filename=\"horario_U-CHILD_2027-03-01.csv\""
    );
    let bytes = r.into_body().collect().await.expect("body").to_bytes();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF], "BOM UTF-8");
    let text = String::from_utf8(bytes.to_vec()).expect("utf8");
    assert!(text.contains("Versión;Borrador de prueba\r\n"));
    assert!(text.contains("Estado;borrador\r\n"));
    assert!(text.contains("Unidad;U-CHILD\r\n"));
    assert!(text.contains("Periodo;2027-03-01 a 2027-03-07"));
    assert!(text.contains("DATOS SINTÉTICOS\r\n"));
    assert!(text.contains("Empleado;Equipo;Fecha;Inicio;Fin;Modalidad;Actividades;Nota\r\n"));
    // Inyección de fórmulas: nombre `=SUM(1;2)` -> `'=SUM(1;2)` entrecomillado por el `;`.
    assert!(
        text.contains("\"'=SUM(1;2)\";T-CHILD;2027-03-01;08:30;17:30;presencial;"),
        "{text}"
    );
    assert!(!text.contains("\n=SUM"));
    // Nota con `@`, comillas y `;`.
    assert!(text.contains("\"'@cmd \"\"x\"\"; y\""), "{text}");
    assert!(text.contains("LLAM 08:30-12:30 | ALM 12:30-13:30 | LLAM 13:30-17:30"));
    assert_eq!(audit_count(&f.pool, "schedule.export").await, 1);
    // Un supervisor fuera de ámbito no exporta ni audita.
    let root_v = f.version(f.s.root, MON, 7).await;
    let r = send(
        &f.app,
        req(
            Method::GET,
            &format!("/api/v1/schedules/{root_v}/export.csv"),
            Some(&f.sup),
            false,
            None,
        ),
    )
    .await;
    assert_eq!(r.status(), 404);
    assert_eq!(audit_count(&f.pool, "schedule.export").await, 1);
}

/// Rendimiento con 900 empleados (ver informe). Ejecutar en release:
/// `cargo test -p aquaplan-server --test schedules_tests --release -- --ignored --nocapture`
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "medición de rendimiento; ejecutar con --ignored (preferible --release)"]
async fn perf_900(pool: PgPool) {
    let f = fixture(pool).await;
    // 900 empleados repartidos en 45 equipos del hijo, todos con perfil.
    let mut teams = Vec::new();
    for i in 0..45 {
        teams.push(team(&f.pool, f.s.child, &format!("T-PERF-{i}")).await);
    }
    sqlx::query("INSERT INTO employees (display_name) SELECT 'Persona P' || lpad(i::text, 4, '0') FROM generate_series(1, 900) i")
        .execute(&f.pool).await.expect("emps");
    sqlx::query(
        "INSERT INTO team_memberships (employee_id, team_id, valid_during)
         SELECT e.id, ($1::uuid[])[1 + (row_number() OVER (ORDER BY e.id) % 45)::int], '[2020-01-01,)'
         FROM employees e WHERE e.display_name LIKE 'Persona P%'",
    ).bind(&teams).execute(&f.pool).await.expect("members");
    sqlx::query("INSERT INTO employee_work_profiles (employee_id, work_profile_id, valid_during) SELECT e.id, (SELECT id FROM work_profiles LIMIT 1), '[2020-01-01,)' FROM employees e WHERE e.display_name LIKE 'Persona P%'")
        .execute(&f.pool).await.expect("profiles");
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM employees WHERE display_name LIKE 'Persona P%' ORDER BY id",
    )
    .fetch_all(&f.pool)
    .await
    .expect("ids");
    // 14 días: 10 laborables x 900 = 9 000 turnos (los fines de semana están cerrados y se omiten).
    let v = f.version(f.s.child, MON, 14).await;
    let t = Instant::now();
    let (st, r) = call(&f.app, &f.pl, Method::POST, &format!("/schedules/{v}/shifts/bulk"),
        Some(json!({"template_id": f.tpl8, "employee_ids": ids,
            "dates": ["2027-03-01", "2027-03-02", "2027-03-03", "2027-03-04", "2027-03-05"], "on_existing": "skip"}))).await;
    let bulk_ms = t.elapsed().as_millis();
    assert_eq!(st, 200, "{r}");
    assert_eq!(r["created"], 4500);
    let (st, r) = call(&f.app, &f.pl, Method::POST, &format!("/schedules/{v}/shifts/bulk"),
        Some(json!({"template_id": f.tpl8, "employee_ids": ids, "dates": ["2027-03-08", "2027-03-09", "2027-03-10", "2027-03-11", "2027-03-12"], "on_existing": "skip"}))).await;
    assert_eq!(st, 200, "{r}");
    assert_eq!(r["created"], 4500);
    let measure = |label: &'static str, uri: String| {
        let (app, pl) = (f.app.clone(), f.pl.clone());
        async move {
            let mut ms = Vec::new();
            for _ in 0..20 {
                let t = Instant::now();
                let (st, _) = get(&app, &pl, &uri).await;
                assert_eq!(st, 200);
                ms.push(t.elapsed().as_millis());
            }
            ms.sort_unstable();
            println!(
                "PERF {label}: p50={} ms p95={} ms max={} ms",
                ms[9], ms[18], ms[19]
            );
            ms[18]
        }
    };
    let p_detail = measure(
        "GET /schedules/{id} (900x10 = 9000 turnos)",
        format!("/schedules/{v}"),
    )
    .await;
    let p_find = measure(
        "GET /schedules/{id}/findings (900x10 = 9000 turnos)",
        format!("/schedules/{v}/findings"),
    )
    .await;
    let p_cov = measure(
        "GET /schedules/{id}/coverage",
        format!("/schedules/{v}/coverage?date={MON}"),
    )
    .await;
    let p_csv = measure(
        "GET /schedules/{id}/export.csv",
        format!("/schedules/{v}/export.csv"),
    )
    .await;
    let t = Instant::now();
    let (st, d) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &format!("/schedules/{v}/derive"),
        Some(json!({"label": "Derivado"})),
    )
    .await;
    assert_eq!(st, 201, "{d}");
    println!("PERF derive (9000 turnos): {} ms", t.elapsed().as_millis());
    let v2 = d["version"]["id"].as_str().expect("id").to_owned();
    let p_diff = measure(
        "GET /schedules/{a}/diff/{b} (9000 vs 9000)",
        format!("/schedules/{v}/diff/{v2}"),
    )
    .await;
    assert!(p_diff < 300, "diff p95 {p_diff} ms");
    println!("PERF bulk 900x5 (4500 turnos): {bulk_ms} ms; csv p95={p_csv} ms; cov p95={p_cov} ms");
    assert!(bulk_ms < 3000, "bulk {bulk_ms} ms");
    assert!(p_detail < 300, "detalle p95 {p_detail} ms");
    assert!(p_find < 300, "findings p95 {p_find} ms");
}

/// Flujos principales con el rol de producción `aquaplan_app` (solo DML): ejercita los GRANT
/// de las tablas nuevas (versiones, turnos, actividades, auditoría y catálogo).
#[sqlx::test(migrations = "../../migrations")]
async fn main_flows_as_aquaplan_app_role(pool: PgPool) {
    use sqlx::postgres::PgPoolOptions;
    let mut f = fixture(pool.clone()).await;
    let app_pool = PgPoolOptions::new()
        .max_connections(5)
        .after_connect(|c, _| {
            Box::pin(async move {
                sqlx::query("SET ROLE aquaplan_app").execute(c).await?;
                Ok(())
            })
        })
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("pool como aquaplan_app");
    let who: String = sqlx::query_scalar("SELECT current_user")
        .fetch_one(&app_pool)
        .await
        .expect("role");
    assert_eq!(who, "aquaplan_app");
    f.app = test_app(app_pool);

    let v = f.version(f.s.child, MON, 7).await;
    let (st, c) = f.add(v, f.full_day(f.e1, MON)).await;
    assert_eq!(st, 201, "{c}");
    let sid = uid(&c["shift"]["id"]);
    let mut upd = f.full_day_b(f.e1, MON);
    upd["revision"] = json!(1);
    let (st, u) = call(
        &f.app,
        &f.pl,
        Method::PUT,
        &format!("/schedules/{v}/shifts/{sid}"),
        Some(upd),
    )
    .await;
    assert_eq!(st, 200, "{u}");
    let (st, b) = call(&f.app, &f.pl, Method::POST, &format!("/schedules/{v}/shifts/bulk"),
        Some(json!({"template_id": f.tpl8, "employee_ids": [f.e2, f.e3], "dates": ["2027-03-02", "2027-03-03"], "on_existing": "replace"}))).await;
    assert_eq!(st, 200, "{b}");
    assert_eq!(b["created"], 4);
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!("/schedules/{v}/shifts/{sid}?revision=2"),
        None,
    )
    .await;
    assert_eq!(st, 204);
    assert_eq!(
        get(&f.app, &f.pl, &format!("/schedules/{v}/findings"))
            .await
            .0,
        200
    );
    assert_eq!(
        get(
            &f.app,
            &f.pl,
            &format!("/schedules/{v}/coverage?date=2027-03-02")
        )
        .await
        .0,
        200
    );
    let r = send(
        &f.app,
        req(
            Method::GET,
            &format!("/api/v1/schedules/{v}/export.csv"),
            Some(&f.pl),
            false,
            None,
        ),
    )
    .await;
    assert_eq!(r.status(), 200);
    let copy = f.version(f.s.child, "2027-03-08", 7).await;
    let (st, d) = call(&f.app, &f.pl, Method::POST, "/schedules", Some(json!({"unit_id": f.s.child,
        "period_start": "2027-03-08", "days": 7, "kind": "plan", "label": "Copia", "copy_from_version_id": v}))).await;
    assert_eq!(st, 201, "{d}");
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &format!("/schedules/{copy}/discard"),
        Some(json!({"revision": 1})),
    )
    .await;
    assert_eq!(st, 200);
    // Catálogo: alta y edición de una actividad.
    let (st, a) = call(
        &f.app,
        &f.pl,
        Method::POST,
        "/scheduling/activities",
        Some(
            json!({"code": "FORM", "name": "Formación (demo)", "kind": "training", "is_paid": true,
            "counts_toward_capacity": false, "color_token": "sky"}),
        ),
    )
    .await;
    assert_eq!(st, 201, "{a}");
    let (st, a2) = call(
        &f.app,
        &f.pl,
        Method::PATCH,
        &format!("/scheduling/activities/{}", a["id"].as_str().expect("id")),
        Some(json!({"name": "Formación", "revision": 1})),
    )
    .await;
    assert_eq!(st, 200, "{a2}");
    assert!(audit_count(&f.pool, "schedule.export").await == 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn bulk_and_copy_never_persist_invalid_shifts(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.version(f.s.child, MON, 7).await;
    let uri = format!("/schedules/{v}/shifts/bulk");
    // e3 pasa a un perfil de 6 h: la plantilla de 8 h incumple su jornada (error).
    let p6: Uuid = sqlx::query_scalar(
        "INSERT INTO work_profiles (code, name, paid_minutes, meal_minutes, break_minutes) VALUES ('J6','J6',360,0,15) RETURNING id",
    )
    .fetch_one(&f.pool)
    .await
    .expect("p6");
    sqlx::query("UPDATE employee_work_profiles SET work_profile_id = $2 WHERE employee_id = $1")
        .bind(f.e3)
        .bind(p6)
        .execute(&f.pool)
        .await
        .expect("p6 e3");
    // Lunes (abierto) + sábado (cerrado).
    let (st, r) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &uri,
        Some(
            json!({"template_id": f.tpl8, "employee_ids": [f.e1, f.e2, f.e3],
            "dates": [MON, "2027-03-06"], "on_existing": "skip"}),
        ),
    )
    .await;
    assert_eq!(st, 200, "{r}");
    assert_eq!(
        (r["created"].as_i64(), r["replaced"].as_i64()),
        (Some(2), Some(0))
    );
    let codes = |r: &Value, emp: Uuid, d: &str| -> Option<String> {
        r["skipped"]
            .as_array()
            .expect("s")
            .iter()
            .find(|s| s["employee_id"] == emp.to_string() && s["work_date"] == d)
            .map(|s| s["code"].as_str().expect("c").to_owned())
    };
    assert_eq!(codes(&r, f.e1, "2027-03-06").as_deref(), Some("closed_day"));
    let e3_code = codes(&r, f.e3, MON).expect("e3 omitido");
    assert!(
        e3_code.contains("mismatch") || e3_code == "meal_split",
        "{e3_code}"
    );
    assert_eq!(shift_total(&f.pool).await, 2, "solo e1 y e2 el lunes");
    // Con `replace`, un reemplazo inválido conserva el turno existente.
    let before: Uuid =
        sqlx::query_scalar("SELECT id FROM shift_assignments WHERE employee_id = $1")
            .bind(f.e1)
            .fetch_one(&f.pool)
            .await
            .expect("e1 shift");
    sqlx::query("UPDATE shift_templates SET modality = 'remote'")
        .execute(&f.pool)
        .await
        .expect("m");
    let (_, r) = call(
        &f.app,
        &f.pl,
        Method::POST,
        &uri,
        Some(json!({"template_id": f.tpl8, "employee_ids": [f.e1], "dates": [MON, "2027-03-06"], "on_existing": "replace"})),
    )
    .await;
    assert_eq!(
        (r["created"].as_i64(), r["replaced"].as_i64()),
        (Some(0), Some(1))
    );
    assert_eq!(codes(&r, f.e1, "2027-03-06").as_deref(), Some("closed_day"));
    let after: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM shift_assignments WHERE employee_id = $1")
            .bind(f.e1)
            .fetch_all(&f.pool)
            .await
            .expect("after");
    assert_eq!(after.len(), 1);
    assert_ne!(after[0], before, "el lunes válido se reemplazó");

    // Copia: el lunes desplazado cae en domingo (cerrado) -> omitido con `closed_day`.
    let (st, c) = call(
        &f.app,
        &f.pl,
        Method::POST,
        "/schedules",
        Some(
            json!({"unit_id": f.s.child, "period_start": "2027-03-07", "days": 7, "kind": "plan",
            "label": "Copia", "copy_from_version_id": v}),
        ),
    )
    .await;
    assert_eq!(st, 201, "{c}");
    assert_eq!(c["version"]["shift_count"], 0);
    assert!(
        c["skipped"]
            .as_array()
            .expect("s")
            .iter()
            .all(|s| s["code"] == "closed_day")
    );
    assert_eq!(c["skipped"].as_array().expect("s").len(), 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn malformed_path_params_use_json_envelope(pool: PgPool) {
    let f = fixture(pool).await;
    for (m, uri) in [
        (Method::GET, "/schedules/not-a-uuid"),
        (Method::GET, "/schedules/not-a-uuid/findings"),
        (
            Method::DELETE,
            "/schedules/not-a-uuid/shifts/also-bad?revision=1",
        ),
        (Method::GET, "/org/units/zzz/nothing"),
    ] {
        let r = send(
            &f.app,
            req(m, &format!("/api/v1{uri}"), Some(&f.pl), true, None),
        )
        .await;
        let st = r.status().as_u16();
        let ct = r.headers()["content-type"].to_str().expect("ct").to_owned();
        let body = json(r).await;
        if uri.contains("nothing") {
            assert_eq!(st, 404);
            continue;
        }
        assert_eq!(st, 400, "{uri}");
        assert!(ct.starts_with("application/json"), "{ct}");
        assert_eq!(body["error"]["code"], "invalid_path_parameter");
        assert!(body["error"]["correlation_id"].as_str().is_some());
    }
    let r = send(
        &f.app,
        req(
            Method::PATCH,
            "/api/v1/org/units/bad",
            Some(&f.pl),
            true,
            Some(json!({"name": "x", "revision": 1})),
        ),
    )
    .await;
    assert_eq!(r.status(), 400);
    assert_eq!(json(r).await["error"]["code"], "invalid_path_parameter");
}
