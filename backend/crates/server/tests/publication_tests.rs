//! Pruebas de publicación (S3): publicar, derivar, comparar y «mi horario». Todo sintético.
#![allow(dead_code, unused_imports)]
mod common;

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

async fn post(f: &Fx, cookie: &str, uri: &str, body: Value) -> (u16, Value) {
    call(&f.app, cookie, Method::POST, uri, Some(body)).await
}

fn code(e: &Value) -> Option<&str> {
    e["error"]["code"].as_str()
}

impl Fx {
    /// Borrador en `child` con un turno válido de e1 el lunes.
    async fn valid_draft(&self, start: &str, days: i32) -> Uuid {
        let v = self.version(self.s.child, start, days).await;
        let (st, b) = self.add(v, self.full_day(self.e1, start)).await;
        assert_eq!(st, 201, "{b}");
        v
    }
    async fn status(&self, v: Uuid) -> String {
        sqlx::query_scalar("SELECT status FROM schedule_versions WHERE id = $1")
            .bind(v)
            .fetch_one(&self.pool)
            .await
            .expect("status")
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn publish_supersedes_and_freezes(pool: PgPool) {
    let f = fixture(pool).await;
    let v1 = f.valid_draft(MON, 7).await;
    let (st, p) = post(&f, &f.pl, &format!("/schedules/{v1}/publish"),
        json!({"revision": 1, "acknowledge_warnings": false, "note": "Primera publicación", "reason": "ok"})).await;
    assert_eq!(st, 200, "{p}");
    assert_eq!(p["version"]["status"], "published");
    assert_eq!(p["version"]["revision"], 2);
    assert_eq!(p["version"]["published_by_name"], "Planificación Demo");
    assert_eq!(p["version"]["published_note"], "Primera publicación");
    assert!(p["version"]["published_at"].as_str().is_some());
    assert_eq!(p["superseded_version_ids"], json!([]));
    // Inmutable tras publicar.
    let (st, e) = f.add(v1, f.full_day(f.e3, MON)).await;
    assert_eq!((st, code(&e)), (409, Some("version_not_editable")));
    let (st, e) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v1}/publish"),
        json!({"revision": 2, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("version_not_editable")));
    // Derivar de un publicado -> borrador editable con base.
    let (st, d) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v1}/derive"),
        json!({"label": "Cambio de semana", "reason": "ajuste"}),
    )
    .await;
    assert_eq!(st, 201, "{d}");
    let v2 = uid(&d["version"]["id"]);
    assert_eq!(d["version"]["status"], "draft");
    assert_eq!(d["version"]["base_version_id"], v1.to_string());
    assert_eq!(d["version"]["shift_count"], 1);
    assert_eq!(d["version"]["period_start"], MON);
    assert_eq!(d["skipped"], json!([]));
    assert_eq!(f.add(v2, f.full_day(f.e3, MON)).await.0, 201);
    let (st, p2) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v2}/publish"),
        json!({"revision": 1, "acknowledge_warnings": false}),
    )
    .await;
    assert_eq!(st, 200, "{p2}");
    assert_eq!(p2["superseded_version_ids"], json!([v1.to_string()]));
    assert_eq!(f.status(v1).await, "superseded");
    let (_, old) = get(&f.app, &f.pl, "/schedules").await;
    let old1 = old
        .as_array()
        .expect("l")
        .iter()
        .find(|v| v["id"] == v1.to_string())
        .expect("v1");
    assert_eq!(old1["status"], "superseded");
    assert_eq!(old1["superseded_by_version_id"], v2.to_string());
    assert_eq!(old1["revision"], 3);
    assert_eq!(audit_count(&f.pool, "schedule.publish").await, 2);
    assert_eq!(audit_count(&f.pool, "schedule.derive").await, 1);
    let sup: Value = sqlx::query_scalar(
        "SELECT after FROM audit_logs WHERE action = 'schedule.publish' ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&f.pool)
    .await
    .expect("audit");
    assert_eq!(sup["superseded_version_ids"], json!([v1.to_string()]));
    // Revertir: derivar del sustituido crea borrador (nueva revisión) sin tocar el pasado.
    let (st, r) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v1}/derive"),
        json!({"label": "Revertir"}),
    )
    .await;
    assert_eq!(st, 201, "{r}");
    let v3 = uid(&r["version"]["id"]);
    let (st, p3) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v3}/publish"),
        json!({"revision": 1, "acknowledge_warnings": false}),
    )
    .await;
    assert_eq!(st, 200, "{p3}");
    assert_eq!(p3["superseded_version_ids"], json!([v2.to_string()]));
    assert_eq!(f.status(v1).await, "superseded");
    // Derivar con otro inicio desplaza fechas.
    let (st, s) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v3}/derive"),
        json!({"label": "Siguiente", "period_start": "2027-03-08"}),
    )
    .await;
    assert_eq!(st, 201, "{s}");
    assert_eq!(s["version"]["period_start"], "2027-03-08");
    assert_eq!(s["version"]["shift_count"], 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn publish_blocks_errors_and_requires_ack_for_warnings(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.valid_draft(MON, 7).await;
    // Turno en domingo (cerrado), insertado directamente: error bloqueante.
    sqlx::query("INSERT INTO shift_assignments (version_id, employee_id, work_date, start_time, end_time, modality) VALUES ($1,$2,'2027-03-07','09:00','11:00','onsite')")
        .bind(v).bind(f.e2).execute(&f.pool).await.expect("bad");
    let uri = format!("/schedules/{v}/publish");
    let (st, e) = post(
        &f,
        &f.pl,
        &uri,
        json!({"revision": 1, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("has_blocking_findings")));
    assert!(
        e["error"]["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|x| x["code"] == "closed_day" && x["severity"] == "error")
    );
    assert_eq!(f.status(v).await, "draft");
    assert_eq!(audit_count(&f.pool, "schedule.publish").await, 0);
    sqlx::query("DELETE FROM shift_assignments WHERE work_date = '2027-03-07'")
        .execute(&f.pool)
        .await
        .expect("fix");
    // Aviso: e2 sin perfil.
    let mut w = f.full_day(f.e2, "2027-03-02");
    w["end_time"] = json!("14:30");
    w["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "08:30", "end_time": "14:30"}]);
    assert_eq!(f.add(v, w).await.0, 201);
    let (st, e) = post(
        &f,
        &f.pl,
        &uri,
        json!({"revision": 1, "acknowledge_warnings": false}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("warnings_not_acknowledged")));
    assert_eq!(e["error"]["findings"][0]["code"], "no_work_profile");
    assert_eq!(f.status(v).await, "draft");
    let (st, p) = post(
        &f,
        &f.pl,
        &uri,
        json!({"revision": 1, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    assert_eq!(p["warnings"].as_array().expect("w").len(), 1);
    let a: Value =
        sqlx::query_scalar("SELECT after FROM audit_logs WHERE action = 'schedule.publish'")
            .fetch_one(&f.pool)
            .await
            .expect("a");
    assert_eq!(
        (a["warnings"].as_i64(), a["warnings_acknowledged"].as_bool()),
        (Some(1), Some(true))
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn revision_scenario_and_validation(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.valid_draft(MON, 7).await;
    let (st, e) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/publish"),
        json!({"revision": 9, "acknowledge_warnings": false}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("revision_conflict")));
    let (st, sc) = post(&f, &f.pl, "/schedules", json!({"unit_id": f.s.child, "period_start": MON, "days": 7, "kind": "scenario", "label": "Escenario"})).await;
    assert_eq!(st, 201);
    let sid = uid(&sc["version"]["id"]);
    let (st, e) = post(
        &f,
        &f.pl,
        &format!("/schedules/{sid}/publish"),
        json!({"revision": 1, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("scenario_not_publishable")));
    assert_eq!(f.status(sid).await, "draft");
    // Un borrador descartado no se publica; cuerpo/ruta inválidos.
    let (_, d) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/discard"),
        json!({"revision": 1}),
    )
    .await;
    assert_eq!(d["status"], "discarded");
    let (st, e) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/publish"),
        json!({"revision": 2, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!((st, code(&e)), (409, Some("version_not_editable")));
    let (st, _) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/publish"),
        json!({"nada": 1}),
    )
    .await;
    assert_eq!(st, 400);
    let (st, e) = post(
        &f,
        &f.pl,
        "/schedules/zzz/publish",
        json!({"revision": 1, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!((st, code(&e)), (400, Some("invalid_path_parameter")));
    // La BD rechaza devolver un publicado a borrador (AQ005), también si la app lo intentara.
    let (_, p) = {
        let v2 = f.valid_draft("2027-03-15", 7).await;
        post(
            &f,
            &f.pl,
            &format!("/schedules/{v2}/publish"),
            json!({"revision": 1, "acknowledge_warnings": false}),
        )
        .await
    };
    let pid = uid(&p["version"]["id"]);
    let err = sqlx::query("UPDATE schedule_versions SET status = 'draft' WHERE id = $1")
        .bind(pid)
        .execute(&f.pool)
        .await
        .expect_err("AQ005");
    assert_eq!(map_db(err).code, "invalid_status_transition");
}

#[sqlx::test(migrations = "../../migrations")]
async fn concurrent_publish_one_wins(pool: PgPool) {
    let f = fixture(pool).await;
    for round in 0..3 {
        let start = format!("2027-0{}-01", 4 + round); // lunes? no importa: solo periodo
        let a = f.valid_draft_any(&start, 7).await;
        let b = f.valid_draft_any(&start, 7).await;
        let (ua, ub) = (
            format!("/schedules/{a}/publish"),
            format!("/schedules/{b}/publish"),
        );
        let body = json!({"revision": 1, "acknowledge_warnings": true});
        let (x, y) = tokio::join!(
            post(&f, &f.pl, &ua, body.clone()),
            post(&f, &f.pl, &ub, body.clone()),
        );
        let mut got = [x.0, y.0];
        got.sort_unstable();
        assert_eq!(got, [200, 409], "ronda {round}: {x:?} {y:?}");
        let loser = if x.0 == 409 { &x.1 } else { &y.1 };
        assert_eq!(code(loser), Some("publication_conflict"));
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM schedule_versions WHERE status = 'published' AND period @> $1::date")
            .bind(start)
            .fetch_one(&f.pool).await.expect("n");
        assert_eq!(n, 1);
    }
}

impl Fx {
    /// Como `valid_draft` pero con un turno de e1 en el primer día aunque no sea laborable
    /// (la prueba solo necesita borradores publicables: elige un día laborable del periodo).
    async fn valid_draft_any(&self, start: &str, days: i32) -> Uuid {
        let v = self.version(self.s.child, start, days).await;
        let day: time::Date = sqlx::query_scalar(
            "SELECT d::date FROM generate_series($1::date, $1::date + 6, '1 day') d WHERE extract(isodow from d) = 2",
        )
        .bind(start)
        .fetch_one(&self.pool)
        .await
        .expect("martes");
        let (st, b) = self.add(v, self.full_day(self.e1, &day.to_string())).await;
        assert_eq!(st, 201, "{b}");
        v
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn permissions_scope_and_csrf(pool: PgPool) {
    let f = fixture(pool).await;
    let v = f.valid_draft(MON, 7).await;
    let root_v = f.version(f.s.root, MON, 7).await;
    let body = json!({"revision": 1, "acknowledge_warnings": true});
    // Supervisor en ámbito: ve, no publica ni deriva (403); fuera de ámbito 404.
    assert_eq!(
        post(&f, &f.sup, &format!("/schedules/{v}/publish"), body.clone())
            .await
            .0,
        403
    );
    assert_eq!(
        post(
            &f,
            &f.sup,
            &format!("/schedules/{v}/derive"),
            json!({"label": "x"})
        )
        .await
        .0,
        403
    );
    assert_eq!(
        post(
            &f,
            &f.sup,
            &format!("/schedules/{root_v}/publish"),
            body.clone()
        )
        .await
        .0,
        404
    );
    assert_eq!(
        post(
            &f,
            &f.sup,
            &format!("/schedules/{root_v}/derive"),
            json!({"label": "x"})
        )
        .await
        .0,
        404
    );
    // Agente: sin schedule.read -> 404.
    assert_eq!(
        post(
            &f,
            &f.agent,
            &format!("/schedules/{v}/publish"),
            body.clone()
        )
        .await
        .0,
        404
    );
    assert_eq!(f.status(v).await, "draft");
    // CSRF.
    for uri in [
        format!("/schedules/{v}/publish"),
        format!("/schedules/{v}/derive"),
    ] {
        let r = send(
            &f.app,
            req(
                Method::POST,
                &format!("/api/v1{uri}"),
                Some(&f.pl),
                false,
                Some(json!({"revision": 1, "acknowledge_warnings": true, "label": "x"})),
            ),
        )
        .await;
        assert_eq!(r.status(), 403);
        assert_eq!(json(r).await["error"]["code"], "csrf_header_missing");
    }
    assert_eq!(f.status(v).await, "draft");
    assert_eq!(audit_count(&f.pool, "schedule.publish").await, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn diff_added_removed_changed(pool: PgPool) {
    let f = fixture(pool).await;
    let a = f.version(f.s.child, MON, 7).await;
    for (e, d) in [(f.e1, MON), (f.e1, "2027-03-02"), (f.e3, MON)] {
        assert_eq!(f.add(a, f.full_day(e, d)).await.0, 201);
    }
    let (st, d) = post(
        &f,
        &f.pl,
        &format!("/schedules/{a}/derive"),
        json!({"label": "B"}),
    )
    .await;
    assert_eq!(st, 201, "{d}");
    let b = uid(&d["version"]["id"]);
    // Cambiar e1 lunes (almuerzo distinto), quitar e1 martes, añadir e2 miércoles.
    let (_, det) = get(&f.app, &f.pl, &format!("/schedules/{b}")).await;
    let shifts = det["shifts"].as_array().expect("s");
    let find = |e: Uuid, d: &str| {
        shifts
            .iter()
            .find(|s| s["employee_id"] == e.to_string() && s["work_date"] == d)
            .expect("shift")
            .clone()
    };
    let mon = find(f.e1, MON);
    let mut upd = f.full_day_b(f.e1, MON);
    upd["revision"] = mon["revision"].clone();
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::PUT,
        &format!("/schedules/{b}/shifts/{}", mon["id"].as_str().expect("id")),
        Some(upd),
    )
    .await;
    assert_eq!(st, 200);
    let tue = find(f.e1, "2027-03-02");
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!(
            "/schedules/{b}/shifts/{}?revision=1",
            tue["id"].as_str().expect("id")
        ),
        None,
    )
    .await;
    assert_eq!(st, 204);
    let mut w = f.full_day(f.e2, "2027-03-03");
    w["end_time"] = json!("14:30");
    w["activities"] =
        json!([{"activity_id": f.act_call, "start_time": "08:30", "end_time": "14:30"}]);
    assert_eq!(f.add(b, w).await.0, 201);
    let (st, df) = get(&f.app, &f.pl, &format!("/schedules/{a}/diff/{b}")).await;
    assert_eq!(st, 200, "{df}");
    assert_eq!(
        df["summary"],
        json!({"added": 1, "removed": 1, "changed": 1, "unchanged": 1})
    );
    let ch = df["changes"].as_array().expect("c");
    assert_eq!(ch.len(), 3);
    let by = |c: &str| ch.iter().find(|x| x["change"] == c).expect("change");
    assert_eq!(by("added")["employee_name"], "Persona 0002");
    assert_eq!(by("added")["before"], json!([]));
    assert_eq!(by("added")["after"][0]["end_time"], "14:30");
    assert_eq!(by("removed")["work_date"], "2027-03-02");
    assert_eq!(by("removed")["after"], json!([]));
    let changed = by("changed");
    assert_eq!(changed["before"][0]["activities"][1]["start_time"], "12:30");
    assert_eq!(changed["after"][0]["activities"][1]["start_time"], "12:00");
    assert_eq!(df["a"]["id"], a.to_string());
    // Misma versión: nada cambia. Ámbito: supervisor lee dos versiones suyas, 404 con una ajena.
    let (_, same) = get(&f.app, &f.pl, &format!("/schedules/{a}/diff/{a}")).await;
    assert_eq!(same["summary"]["unchanged"], 3);
    assert_eq!(
        get(&f.app, &f.sup, &format!("/schedules/{a}/diff/{b}"))
            .await
            .0,
        200
    );
    let root_v = f.version(f.s.root, MON, 7).await;
    assert_eq!(
        get(&f.app, &f.sup, &format!("/schedules/{a}/diff/{root_v}"))
            .await
            .0,
        404
    );
    assert_eq!(
        get(&f.app, &f.sup, &format!("/schedules/{root_v}/diff/{a}"))
            .await
            .0,
        404
    );
    assert_eq!(
        get(&f.app, &f.agent, &format!("/schedules/{a}/diff/{b}"))
            .await
            .0,
        404
    );
    assert_eq!(
        get(&f.app, &f.pl, &format!("/schedules/{a}/diff/not-uuid"))
            .await
            .0,
        400
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn my_schedule_only_own_published(pool: PgPool) {
    let f = fixture(pool).await;
    // Agente vinculado a e1; supervisor vinculado a e3.
    sqlx::query("UPDATE users SET employee_id = $2 WHERE id = $1")
        .bind(f.s.plain)
        .bind(f.e1)
        .execute(&f.pool)
        .await
        .expect("link");
    sqlx::query("UPDATE users SET employee_id = $2 WHERE id = $1")
        .bind(f.s.supervisor)
        .bind(f.e3)
        .execute(&f.pool)
        .await
        .expect("link");
    let v = f.version(f.s.child, MON, 7).await;
    for (e, d) in [(f.e1, MON), (f.e1, "2027-03-02"), (f.e3, MON)] {
        assert_eq!(f.add(v, f.full_day(e, d)).await.0, 201);
    }
    let uri = format!("/me/schedule?from={MON}&to=2027-03-07");
    // Borrador: no se ve.
    let (st, m) = get(&f.app, &f.agent, &uri).await;
    assert_eq!(st, 200, "{m}");
    assert_eq!(m["shifts"], json!([]));
    assert_eq!(m["employee"]["name"], "Persona 0001");
    let (st, p) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/publish"),
        json!({"revision": 1, "acknowledge_warnings": true}),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    let (_, m) = get(&f.app, &f.agent, &uri).await;
    let sh = m["shifts"].as_array().expect("s");
    assert_eq!(sh.len(), 2);
    assert!(
        sh.iter()
            .all(|s| s["version_id"] == v.to_string() && s["unit_name"] == "U-CHILD")
    );
    assert_eq!(sh[0]["work_date"], MON);
    assert_eq!(sh[0]["activities"][0]["name"], "LLAM");
    assert_eq!(sh[0]["activities"][0]["kind"], "work");
    assert_eq!(sh[0]["activities"][0]["color_token"], "tok");
    assert_eq!(m["from"], MON);
    // Supervisor (e3): solo lo suyo, aunque tenga schedule.read sobre toda la unidad.
    let (st, s) = get(&f.app, &f.sup, &uri).await;
    assert_eq!(st, 200);
    assert_eq!(s["shifts"].as_array().expect("s").len(), 1);
    assert_eq!(s["employee"]["name"], "Persona 0003");
    // Sin empleado vinculado -> 404 no_employee_link; rango largo -> 400; sin sesión -> 401.
    let (st, e) = get(&f.app, &f.pl, &uri).await;
    assert_eq!((st, code(&e)), (404, Some("no_employee_link")));
    assert_eq!(
        get(
            &f.app,
            &f.agent,
            &format!("/me/schedule?from={MON}&to=2027-06-01")
        )
        .await
        .0,
        400
    );
    assert_eq!(
        get(
            &f.app,
            &f.agent,
            &format!("/me/schedule?from=2027-03-07&to={MON}")
        )
        .await
        .0,
        400
    );
    assert_eq!(
        get(&f.app, &f.agent, "/me/schedule").await.0,
        200,
        "semana actual por defecto"
    );
    let r = send(
        &f.app,
        req(Method::GET, "/api/v1/me/schedule", None, false, None),
    )
    .await;
    assert_eq!(r.status(), 401);
    // Versión sustituida deja de verse; la nueva publicada manda.
    let (_, d) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/derive"),
        json!({"label": "Nueva"}),
    )
    .await;
    let v2 = uid(&d["version"]["id"]);
    let (_, det) = get(&f.app, &f.pl, &format!("/schedules/{v2}")).await;
    let t = det["shifts"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["employee_id"] == f.e1.to_string() && s["work_date"] == "2027-03-02")
        .expect("t")
        .clone();
    let (st, _) = call(
        &f.app,
        &f.pl,
        Method::DELETE,
        &format!(
            "/schedules/{v2}/shifts/{}?revision=1",
            t["id"].as_str().expect("i")
        ),
        None,
    )
    .await;
    assert_eq!(st, 204);
    assert_eq!(
        post(
            &f,
            &f.pl,
            &format!("/schedules/{v2}/publish"),
            json!({"revision": 1, "acknowledge_warnings": true})
        )
        .await
        .0,
        200
    );
    let (_, m) = get(&f.app, &f.agent, &uri).await;
    assert_eq!(m["shifts"].as_array().expect("s").len(), 1);
    assert_eq!(m["shifts"][0]["version_id"], v2.to_string());
}

#[sqlx::test(migrations = "../../migrations")]
async fn publish_and_derive_as_aquaplan_app_role(pool: PgPool) {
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
        .expect("pool app");
    f.app = test_app(app_pool);
    sqlx::query("UPDATE users SET employee_id = $2 WHERE id = $1")
        .bind(f.s.plain)
        .bind(f.e1)
        .execute(&f.pool)
        .await
        .expect("link");
    let v = f.valid_draft(MON, 7).await;
    let (st, p) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/publish"),
        json!({"revision": 1, "acknowledge_warnings": false}),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    let (st, d) = post(
        &f,
        &f.pl,
        &format!("/schedules/{v}/derive"),
        json!({"label": "Cambio"}),
    )
    .await;
    assert_eq!(st, 201, "{d}");
    let v2 = uid(&d["version"]["id"]);
    assert_eq!(
        post(
            &f,
            &f.pl,
            &format!("/schedules/{v2}/publish"),
            json!({"revision": 1, "acknowledge_warnings": false})
        )
        .await
        .0,
        200
    );
    assert_eq!(
        get(&f.app, &f.pl, &format!("/schedules/{v}/diff/{v2}"))
            .await
            .0,
        200
    );
    let (st, m) = get(
        &f.app,
        &f.agent,
        &format!("/me/schedule?from={MON}&to=2027-03-07"),
    )
    .await;
    assert_eq!(st, 200, "{m}");
    assert_eq!(m["shifts"].as_array().expect("s").len(), 1);
}
