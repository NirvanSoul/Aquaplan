mod common;
use axum::{Router, http::Method};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const V1: &str = "/api/v1";

async fn call(
    app: &Router,
    cookie: &str,
    m: Method,
    uri: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let csrf = m != Method::GET;
    let r = send(app, req(m, &format!("{V1}{uri}"), Some(cookie), csrf, body)).await;
    (r.status().as_u16(), json(r).await)
}

fn code(v: &Value) -> Option<&str> {
    v["error"]["code"].as_str()
}

fn has_field(v: &Value, field: &str) -> bool {
    v["error"]["fields"]
        .as_array()
        .is_some_and(|a| a.iter().any(|f| f["field"] == field))
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql)
        .fetch_one(pool)
        .await
        .expect("count")
}

async fn audit_count(pool: &PgPool) -> i64 {
    count(pool, "SELECT count(*) FROM audit_logs").await
}

struct Env {
    app: Router,
    s: common::Seed,
    planning: String,
    supervisor: String,
    agent: String,
    admin: String,
}

async fn setup(pool: PgPool) -> Env {
    let s = seed(&pool).await;
    let admin_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (display_name, is_demo) VALUES ('Admin Demo', true) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("admin");
    sqlx::query(
        "INSERT INTO user_role_scopes (user_id, role_id, scope_unit_id, valid_during)
         SELECT $1, id, NULL, '[2020-01-01,)' FROM access_roles WHERE code = 'admin'",
    )
    .bind(admin_id)
    .execute(&pool)
    .await
    .expect("grant");
    let app = app(pool, true);
    Env {
        planning: login(&app, s.planning).await,
        supervisor: login(&app, s.supervisor).await,
        agent: login(&app, s.plain).await,
        admin: login(&app, admin_id).await,
        app,
        s,
    }
}

fn act_body(code: &str) -> Value {
    json!({"code": code, "name": "Llamadas (demo)", "kind": "work", "is_paid": true,
        "counts_toward_capacity": true, "color_token": "sky"})
}

#[sqlx::test(migrations = "../../migrations")]
async fn activities_crud(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let (st, a) = call(
        &e.app,
        &e.planning,
        Method::POST,
        "/scheduling/activities",
        Some(
            json!({"code": "CALLS", "name": "Llamadas (demo)", "kind": "work", "is_paid": true,
            "counts_toward_capacity": true, "color_token": "sky", "reason": "alta"}),
        ),
    )
    .await;
    assert_eq!(st, 201, "{a}");
    assert_eq!(
        (a["revision"].as_i64(), a["active"].as_bool()),
        (Some(1), Some(true))
    );
    assert_eq!(audit_count(&pool).await, 1);
    let id = a["id"].as_str().expect("id").to_owned();

    // duplicado
    let (st, d) = call(
        &e.app,
        &e.planning,
        Method::POST,
        "/scheduling/activities",
        Some(act_body("CALLS")),
    )
    .await;
    assert_eq!((st, code(&d)), (409, Some("duplicate_code")));
    // validaciones
    let mut bad = act_body("X1");
    bad["kind"] = json!("nope");
    bad["color_token"] = json!("#ff0000");
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        "/scheduling/activities",
        Some(bad),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert!(has_field(&v, "kind") && has_field(&v, "color_token"));
    assert_eq!(audit_count(&pool).await, 1, "los fallos no auditan");

    // PATCH
    let (st, p) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("/scheduling/activities/{id}"),
        Some(json!({"name": "Renombrada", "active": false, "revision": 1})),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    assert_eq!(
        (
            p["name"].as_str(),
            p["active"].as_bool(),
            p["revision"].as_i64()
        ),
        (Some("Renombrada"), Some(false), Some(2))
    );
    assert_eq!(audit_count(&pool).await, 2);
    // revisión obsoleta
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("/scheduling/activities/{id}"),
        Some(json!({"name": "Vieja", "revision": 1})),
    )
    .await;
    assert_eq!((st, code(&c)), (409, Some("revision_conflict")));
    // el código es inmutable
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("/scheduling/activities/{id}"),
        Some(json!({"code": "OTRO", "revision": 2})),
    )
    .await;
    assert_eq!(st, 400);
    // inexistente
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("/scheduling/activities/{}", Uuid::new_v4()),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!(st, 404);
    assert_eq!(audit_count(&pool).await, 2);
    // listado: array, incluye inactivas
    let (st, l) = call(
        &e.app,
        &e.planning,
        Method::GET,
        "/scheduling/activities",
        None,
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(l.as_array().expect("array").len(), 1);
    let entry: Value = sqlx::query_scalar(
        "SELECT before FROM audit_logs WHERE action = 'scheduling.activity.update'",
    )
    .fetch_one(&pool)
    .await
    .expect("audit");
    assert_eq!(entry["name"], "Llamadas (demo)");
}

#[sqlx::test(migrations = "../../migrations")]
async fn permission_matrix_and_csrf(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let list = "/scheduling/work-profiles";
    // lectura: planning, supervisor y admin; agente 403
    for (who, cookie) in [
        ("planning", &e.planning),
        ("supervisor", &e.supervisor),
        ("admin", &e.admin),
    ] {
        let (st, _) = call(&e.app, cookie, Method::GET, list, None).await;
        assert_eq!(st, 200, "{who} lee");
    }
    let (st, _) = call(&e.app, &e.agent, Method::GET, list, None).await;
    assert_eq!(st, 403);
    // sin sesión
    let r = send(
        &e.app,
        req(Method::GET, &format!("{V1}{list}"), None, false, None),
    )
    .await;
    assert_eq!(r.status(), 401);
    // escritura
    let body = json!({"code": "P1", "name": "Jornada (demo)", "paid_minutes": 480, "meal_minutes": 60, "break_minutes": 0});
    for cookie in [&e.supervisor, &e.agent] {
        let (st, _) = call(&e.app, cookie, Method::POST, list, Some(body.clone())).await;
        assert_eq!(st, 403);
    }
    let (st, v) = call(&e.app, &e.admin, Method::POST, list, Some(body.clone())).await;
    assert_eq!(st, 201, "{v}");
    let id = v["id"].as_str().expect("id");
    let (st, _) = call(
        &e.app,
        &e.supervisor,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!(st, 403);
    // CSRF
    let mut b2 = body.clone();
    b2["code"] = json!("P2");
    let r = send(
        &e.app,
        req(
            Method::POST,
            &format!("{V1}{list}"),
            Some(&e.planning),
            false,
            Some(b2),
        ),
    )
    .await;
    assert_eq!(r.status(), 403);
    assert_eq!(code(&json(r).await), Some("csrf_header_missing"));
    assert_eq!(count(&pool, "SELECT count(*) FROM work_profiles").await, 1);
    assert_eq!(audit_count(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn work_profiles_validation_and_patch(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let list = "/scheduling/work-profiles";
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "Z", "name": "Cero", "paid_minutes": 0, "meal_minutes": -1, "break_minutes": 2000})),
    )
    .await;
    assert_eq!(st, 400);
    assert!(
        has_field(&v, "paid_minutes")
            && has_field(&v, "meal_minutes")
            && has_field(&v, "break_minutes")
    );
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "J6", "name": "Jornada 6 h (demo)", "paid_minutes": 360, "meal_minutes": 0, "break_minutes": 15})),
    )
    .await;
    assert_eq!(st, 201, "{v}");
    let id = v["id"].as_str().expect("id");
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"break_minutes": 20, "revision": 1})),
    )
    .await;
    assert_eq!(
        (st, v["break_minutes"].as_i64(), v["revision"].as_i64()),
        (200, Some(20), Some(2))
    );
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"break_minutes": 5, "revision": 1})),
    )
    .await;
    assert_eq!((st, code(&c)), (409, Some("revision_conflict")));
}

async fn make_activity(e: &Env, c: &str) -> String {
    let (st, a) = call(
        &e.app,
        &e.planning,
        Method::POST,
        "/scheduling/activities",
        Some(act_body(c)),
    )
    .await;
    assert_eq!(st, 201, "{a}");
    a["id"].as_str().expect("id").to_owned()
}

#[sqlx::test(migrations = "../../migrations")]
async fn shift_templates_validation_and_replace(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let calls = make_activity(&e, "CALLS").await;
    let meal = make_activity(&e, "MEAL").await;
    let list = "/scheduling/shift-templates";
    let audits = audit_count(&pool).await;

    // solape → 400 con fields
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(
            json!({"code": "T8", "name": "8 h (demo)", "start_time": "08:30", "end_time": "17:30",
            "activities": [
                {"activity_id": calls, "start_time": "08:30", "end_time": "12:00"},
                {"activity_id": meal, "start_time": "11:30", "end_time": "12:30"}]}),
        ),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert!(has_field(&v, "activities[1].start_time"), "{v}");
    // fuera de rango
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(
            json!({"code": "T8", "name": "8 h", "start_time": "08:30", "end_time": "17:30",
            "activities": [{"activity_id": calls, "start_time": "08:00", "end_time": "09:00"}]}),
        ),
    )
    .await;
    assert_eq!(st, 400);
    assert!(has_field(&v, "activities[0].start_time"));
    // segundos y rango invertido
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "T8", "name": "8 h", "start_time": "08:30:00", "end_time": "07:00"})),
    )
    .await;
    assert_eq!(st, 400);
    assert!(has_field(&v, "start_time"));
    // referencia inexistente: falla dentro de la transacción y no deja nada
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "T8", "name": "8 h", "start_time": "08:30", "end_time": "17:30",
            "activities": [{"activity_id": Uuid::new_v4(), "start_time": "09:00", "end_time": "10:00"}]})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert_eq!(
        count(&pool, "SELECT count(*) FROM shift_templates").await,
        0,
        "rollback"
    );
    assert_eq!(audit_count(&pool).await, audits, "sin auditoría tras fallo");

    // alta válida
    let (st, t) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(
            json!({"code": "T8", "name": "8 h (demo)", "start_time": "08:30", "end_time": "17:30",
            "modality": "onsite",
            "activities": [
                {"activity_id": meal, "start_time": "12:00", "end_time": "13:00"},
                {"activity_id": calls, "start_time": "08:30", "end_time": "12:00"}]}),
        ),
    )
    .await;
    assert_eq!(st, 201, "{t}");
    let acts = t["activities"].as_array().expect("acts");
    assert_eq!(acts.len(), 2);
    assert_eq!(acts[0]["start_time"], "08:30");
    assert_eq!(acts[1]["end_time"], "13:00");
    assert_eq!(audit_count(&pool).await, audits + 1);
    let id = t["id"].as_str().expect("id").to_owned();

    // PATCH reemplaza actividades y borra modalidad con null
    let (st, p) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"modality": null, "revision": 1,
            "activities": [{"activity_id": calls, "start_time": "09:00", "end_time": "10:00"}]})),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    assert_eq!(p["activities"].as_array().expect("a").len(), 1);
    assert!(p["modality"].is_null());
    // reducir el rango dejando actividades fuera → 400 (validado antes de la BD)
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"start_time": "10:00", "revision": 2})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert!(has_field(&v, "activities[0].start_time"));
    // revisión obsoleta
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!((st, code(&c)), (409, Some("revision_conflict")));
    // duplicado
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "T8", "name": "otra", "start_time": "08:30", "end_time": "17:30"})),
    )
    .await;
    assert_eq!((st, code(&c)), (409, Some("duplicate_code")));
    // supervisor lee, no escribe
    let (st, l) = call(&e.app, &e.supervisor, Method::GET, list, None).await;
    assert_eq!((st, l.as_array().map(Vec::len)), (200, Some(1)));
    let (st, _) = call(&e.app, &e.supervisor, Method::POST, list, Some(json!({}))).await;
    assert!(st == 403 || st == 400);
}

fn hours_all(open: &str, close: &str) -> Value {
    Value::Array(
        (1..=5)
            .map(|d| json!({"weekday": d, "opens_at": open, "closes_at": close}))
            .collect(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn calendars_hours_history_and_exceptions(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let list = "/scheduling/calendars";
    // zona inválida
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "C1", "name": "General (demo)", "timezone": "Mars/Olympus"})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    assert!(has_field(&v, "timezone"));
    assert_eq!(audit_count(&pool).await, 0);
    // validaciones por fila
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(json!({"code": "C1", "name": "x", "timezone": "Europe/Madrid", "effective_from": "2026-01-01",
            "hours": [{"weekday": 1, "opens_at": "09:00", "closes_at": "08:00"},
                      {"weekday": 9, "opens_at": "08:30:15", "closes_at": "10:00"}],
            "exceptions": [{"on_date": "2026-12-25", "is_closed": false}]})),
    )
    .await;
    assert_eq!(st, 400);
    for f in [
        "hours[0].closes_at",
        "hours[1].weekday",
        "hours[1].opens_at",
        "exceptions[0].opens_at",
    ] {
        assert!(has_field(&v, f), "falta {f}: {v}");
    }
    // alta
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::POST,
        list,
        Some(
            json!({"code": "C1", "name": "General (demo)", "timezone": "Europe/Madrid",
            "effective_from": "2026-01-01", "hours": hours_all("08:30", "18:30"),
            "exceptions": [{"on_date": "2026-12-25", "is_closed": true, "note": "Festivo"}]}),
        ),
    )
    .await;
    assert_eq!(st, 201, "{c}");
    assert_eq!(c["hours"].as_array().expect("h").len(), 5);
    assert_eq!(c["exceptions"][0]["is_closed"], true);
    let id = c["id"].as_str().expect("id").to_owned();
    // hours sin effective_from
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"hours": hours_all("09:00", "17:00"), "revision": 1})),
    )
    .await;
    assert_eq!(st, 400);
    assert!(has_field(&v, "effective_from"));
    // reemplazo de horas desde 2026-06-01, y excepciones reemplazadas
    let (st, p) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"hours": hours_all("09:00", "17:00"), "effective_from": "2026-06-01",
            "exceptions": [{"on_date": "2026-12-24", "is_closed": false, "opens_at": "09:00", "closes_at": "13:00"}],
            "revision": 1, "reason": "cambio de horario"})),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    let hours = p["hours"].as_array().expect("h");
    assert_eq!(hours.len(), 10, "el histórico se conserva");
    let old: Vec<_> = hours.iter().filter(|h| h["opens_at"] == "08:30").collect();
    assert_eq!(old.len(), 5);
    assert!(
        old.iter()
            .all(|h| h["valid_from"] == "2026-01-01" && h["valid_to"] == "2026-06-01")
    );
    let new: Vec<_> = hours.iter().filter(|h| h["opens_at"] == "09:00").collect();
    assert!(
        new.iter()
            .all(|h| h["valid_from"] == "2026-06-01" && h["valid_to"].is_null())
    );
    assert_eq!(p["exceptions"].as_array().expect("x").len(), 1);
    assert_eq!(p["exceptions"][0]["on_date"], "2026-12-24");
    assert_eq!(p["revision"], 2);
    // corrección del mismo día: sustituye sin duplicar
    let (st, p) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"hours": hours_all("09:30", "17:30"), "effective_from": "2026-06-01", "revision": 2})),
    )
    .await;
    assert_eq!(st, 200, "{p}");
    assert_eq!(p["hours"].as_array().expect("h").len(), 10);
    assert_eq!(
        p["exceptions"].as_array().expect("x").len(),
        1,
        "sin exceptions no se tocan"
    );
    // zona inválida en PATCH: nada cambia
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"timezone": "No/Existe", "revision": 3})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    let rev: i32 = sqlx::query_scalar("SELECT revision FROM calendars")
        .fetch_one(&pool)
        .await
        .expect("rev");
    assert_eq!(rev, 3);
    let (st, c) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("{list}/{id}"),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!((st, code(&c)), (409, Some("revision_conflict")));
    assert_eq!(audit_count(&pool).await, 3, "alta + 2 parches");
    // supervisor: lectura
    let (st, l) = call(&e.app, &e.supervisor, Method::GET, list, None).await;
    assert_eq!((st, l.as_array().map(Vec::len)), (200, Some(1)));
}

async fn calendar(e: &Env, c: &str) -> String {
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::POST,
        "/scheduling/calendars",
        Some(json!({"code": c, "name": c, "timezone": "Europe/Madrid"})),
    )
    .await;
    assert_eq!(st, 201, "{v}");
    v["id"].as_str().expect("id").to_owned()
}

#[sqlx::test(migrations = "../../migrations")]
async fn unit_calendar_validity(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let c1 = calendar(&e, "C1").await;
    let c2 = calendar(&e, "C2").await;
    let uri = format!("/org/units/{}/calendar", e.s.child);
    let audits = audit_count(&pool).await;
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": c1, "effective_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    assert!(v["valid_to"].is_null());
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": c2, "effective_from": "2026-06-01", "reason": "cambio"})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT lower(valid_during)::text, upper(valid_during)::text FROM unit_calendars ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .expect("rows");
    assert_eq!(
        rows,
        vec![
            ("2026-01-01".into(), Some("2026-06-01".into())),
            ("2026-06-01".into(), None)
        ]
    );
    // corrección con la misma fecha: reemplaza
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": c1, "effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(count(&pool, "SELECT count(*) FROM unit_calendars").await, 2);
    let cur: Uuid =
        sqlx::query_scalar("SELECT calendar_id FROM unit_calendars WHERE upper_inf(valid_during)")
            .fetch_one(&pool)
            .await
            .expect("cur");
    assert_eq!(cur.to_string(), c1);
    // cambio programado posterior → 409
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": c2, "effective_from": "2026-03-01"})),
    )
    .await;
    assert_eq!((st, code(&v)), (409, Some("future_change_scheduled")));
    // calendario inexistente / unidad inexistente / fecha fuera de vigencia
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": Uuid::new_v4(), "effective_from": "2026-07-01"})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &format!("/org/units/{}/calendar", Uuid::new_v4()),
        Some(json!({"calendar_id": c1, "effective_from": "2026-07-01"})),
    )
    .await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"calendar_id": c1, "effective_from": "2019-01-01"})),
    )
    .await;
    assert_eq!(st, 400);
    // supervisor (sin org.write ni catalog.write): 403; agente sin org.read: 404
    let body = json!({"calendar_id": c1, "effective_from": "2026-07-01"});
    let (st, _) = call(&e.app, &e.supervisor, Method::PUT, &uri, Some(body.clone())).await;
    assert_eq!(st, 403);
    let (st, _) = call(&e.app, &e.agent, Method::PUT, &uri, Some(body.clone())).await;
    assert_eq!(st, 404);
    // admin: catalog.write global + org.write global → permitido
    let (st, v) = call(&e.app, &e.admin, Method::PUT, &uri, Some(body)).await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(audit_count(&pool).await, audits + 4);
}

#[sqlx::test(migrations = "../../migrations")]
async fn employee_work_profile_validity(pool: PgPool) {
    let e = setup(pool.clone()).await;
    let mk = |c: &'static str, paid: i32| {
        let app = e.app.clone();
        let cookie = e.planning.clone();
        async move {
            let (st, v) = call(
                &app,
                &cookie,
                Method::POST,
                "/scheduling/work-profiles",
                Some(json!({"code": c, "name": c, "paid_minutes": paid, "meal_minutes": 0, "break_minutes": 0})),
            )
            .await;
            assert_eq!(st, 201, "{v}");
            v["id"].as_str().expect("id").to_owned()
        }
    };
    let p8 = mk("P8", 480).await;
    let p6 = mk("P6", 360).await;
    let emp: Uuid = sqlx::query_scalar(
        "INSERT INTO employees (display_name) VALUES ('Persona 0001') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("emp");
    let team: Uuid = sqlx::query_scalar(
        "INSERT INTO teams (unit_id, code, name, valid_during) VALUES ($1, 'T-1', 'Equipo 1', '[2020-01-01,)') RETURNING id",
    )
    .bind(e.s.grandchild)
    .fetch_one(&pool)
    .await
    .expect("team");
    sqlx::query(
        "INSERT INTO team_memberships (employee_id, team_id, membership_role, is_primary, valid_during)
         VALUES ($1, $2, 'member', true, '[2020-01-01,)')",
    )
    .bind(emp)
    .bind(team)
    .execute(&pool)
    .await
    .expect("membership");
    let uri = format!("/employees/{emp}/work-profile");
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"work_profile_id": p8, "effective_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"work_profile_id": p6, "effective_from": "2026-09-01"})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT lower(valid_during)::text, upper(valid_during)::text FROM employee_work_profiles ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .expect("rows");
    assert_eq!(
        rows,
        vec![
            ("2026-01-01".into(), Some("2026-09-01".into())),
            ("2026-09-01".into(), None)
        ]
    );
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"work_profile_id": p8, "effective_from": "2026-02-01"})),
    )
    .await;
    assert_eq!((st, code(&v)), (409, Some("future_change_scheduled")));
    // perfil inactivo / inexistente
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PATCH,
        &format!("/scheduling/work-profiles/{p6}"),
        Some(json!({"active": false, "revision": 1})),
    )
    .await;
    assert_eq!(st, 200);
    let (st, v) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"work_profile_id": p6, "effective_from": "2026-10-01"})),
    )
    .await;
    assert_eq!(st, 400, "{v}");
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &uri,
        Some(json!({"work_profile_id": Uuid::new_v4(), "effective_from": "2026-10-01"})),
    )
    .await;
    assert_eq!(st, 400);
    // permisos: supervisor (workforce.read en su ámbito, sin write) → 403; agente → 404; empleado inexistente → 404
    let body = json!({"work_profile_id": p8, "effective_from": "2026-10-01"});
    let (st, _) = call(&e.app, &e.supervisor, Method::PUT, &uri, Some(body.clone())).await;
    assert_eq!(st, 403);
    let (st, _) = call(&e.app, &e.agent, Method::PUT, &uri, Some(body.clone())).await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &e.app,
        &e.planning,
        Method::PUT,
        &format!("/employees/{}/work-profile", Uuid::new_v4()),
        Some(body),
    )
    .await;
    assert_eq!(st, 404);
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_logs WHERE action = 'scheduling.employee_work_profile.set'",
    )
    .fetch_one(&pool)
    .await
    .expect("n");
    assert_eq!(n, 2);
}

#[test]
fn catalog_openapi_is_complete() {
    use utoipa::OpenApi;
    let doc = aquaplan_server::scheduling::catalog::CatalogApi::openapi();
    let paths: Vec<&String> = doc.paths.paths.keys().collect();
    for p in [
        "/api/v1/scheduling/activities",
        "/api/v1/scheduling/activities/{id}",
        "/api/v1/scheduling/work-profiles",
        "/api/v1/scheduling/work-profiles/{id}",
        "/api/v1/scheduling/shift-templates",
        "/api/v1/scheduling/shift-templates/{id}",
        "/api/v1/scheduling/calendars",
        "/api/v1/scheduling/calendars/{id}",
        "/api/v1/org/units/{id}/calendar",
        "/api/v1/employees/{id}/work-profile",
    ] {
        assert!(paths.iter().any(|x| x.as_str() == p), "falta {p}");
    }
}
