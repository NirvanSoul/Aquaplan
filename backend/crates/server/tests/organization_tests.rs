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

async fn audit_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs")
        .fetch_one(pool)
        .await
        .expect("count")
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .expect("array")
        .iter()
        .map(|u| u["id"].as_str().expect("id").to_owned())
        .collect()
}

fn parent_of(list: &Value, id: Uuid) -> Value {
    list.as_array()
        .expect("array")
        .iter()
        .find(|u| u["id"] == id.to_string())
        .expect("unit in list")["parent_id"]
        .clone()
}

async fn setup(pool: PgPool) -> (Router, common::Seed, String) {
    let s = seed(&pool).await;
    let app = app(pool, true);
    let pl = login(&app, s.planning).await;
    (app, s, pl)
}

#[sqlx::test(migrations = "../../migrations")]
async fn create_edit_archive_flow(pool: PgPool) {
    let (app, s, pl) = setup(pool.clone()).await;
    let (st, u) = call(
        &app,
        &pl,
        Method::POST,
        "/org/units",
        Some(json!({
        "code": "U-NEW", "name": "Nueva", "kind": "área", "parent_id": s.child,
        "valid_from": "2026-03-01", "reason": "alta"})),
    )
    .await;
    assert_eq!(st, 201, "{u}");
    assert_eq!(u["parent_id"], s.child.to_string());
    assert_eq!(u["revision"], 1);
    assert_eq!(audit_count(&pool).await, 1);
    let id: Uuid = u["id"].as_str().expect("id").parse().expect("uuid");

    // código duplicado
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        "/org/units",
        Some(json!({
        "code": "U-NEW", "name": "Otra", "kind": "área", "valid_from": "2026-03-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("duplicate_code"))
    );
    assert_eq!(audit_count(&pool).await, 1, "un fallo no audita");

    // validación
    let (st, _) = call(
        &app,
        &pl,
        Method::POST,
        "/org/units",
        Some(json!({
        "code": "  ", "name": "x", "kind": "área", "valid_from": "2026-03-01"})),
    )
    .await;
    assert_eq!(st, 400);

    // edición con revisión
    let (st, v) = call(
        &app,
        &pl,
        Method::PATCH,
        &format!("/org/units/{id}"),
        Some(json!({"name": "Renombrada", "revision": 1})),
    )
    .await;
    assert_eq!(st, 200, "{v}");
    assert_eq!(
        (v["name"].as_str(), v["revision"].as_i64()),
        (Some("Renombrada"), Some(2))
    );
    assert_eq!(audit_count(&pool).await, 2);
    let (st, e) = call(
        &app,
        &pl,
        Method::PATCH,
        &format!("/org/units/{id}"),
        Some(json!({"name": "Vieja", "revision": 1})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("revision_conflict"))
    );
    assert_eq!(audit_count(&pool).await, 2);
    let (st, _) = call(
        &app,
        &pl,
        Method::PATCH,
        &format!("/org/units/{}", Uuid::new_v4()),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!(st, 404);

    // archivar desde 2026-06-01
    let (st, a) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/units/{id}/archive"),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 200, "{a}");
    assert_eq!(a["valid_to"], "2026-06-01");
    assert_eq!(audit_count(&pool).await, 3);
    let (_, before) = call(&app, &pl, Method::GET, "/org/units?at=2026-05-31", None).await;
    let (_, after) = call(&app, &pl, Method::GET, "/org/units?at=2026-06-01", None).await;
    let (_, prior) = call(&app, &pl, Method::GET, "/org/units?at=2026-02-28", None).await;
    assert!(ids(&before).contains(&id.to_string()));
    assert!(!ids(&after).contains(&id.to_string()));
    assert!(!ids(&prior).contains(&id.to_string()));
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/units/{id}/archive"),
        Some(json!({"effective_from": "2026-07-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("already_archived"))
    );
    // el enlace quedó cerrado en la misma fecha
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM org_unit_links WHERE unit_id=$1 AND upper(valid_during) IS NULL",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .expect("links");
    assert_eq!(open, 0);
}

#[sqlx::test(migrations = "../../migrations")]
async fn move_history_cycles_and_scheduled(pool: PgPool) {
    let (app, s, pl) = setup(pool.clone()).await;
    let mv = |id: Uuid| format!("/org/units/{id}/move");
    let (st, m) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.grandchild),
        Some(json!({"new_parent_id": s.other, "effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 200, "{m}");
    assert_eq!(m["parent_id"], s.other.to_string());
    assert_eq!(audit_count(&pool).await, 1);
    let (_, old) = call(&app, &pl, Method::GET, "/org/units?at=2026-05-31", None).await;
    let (_, new) = call(&app, &pl, Method::GET, "/org/units?at=2026-06-01", None).await;
    assert_eq!(parent_of(&old, s.grandchild), json!(s.child.to_string()));
    assert_eq!(parent_of(&new, s.grandchild), json!(s.other.to_string()));

    // ciclo: raíz bajo su nieto
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.root),
        Some(json!({"new_parent_id": s.other, "effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("hierarchy_cycle"))
    );
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.child),
        Some(json!({"new_parent_id": s.child, "effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("hierarchy_cycle"))
    );
    assert_eq!(audit_count(&pool).await, 1, "los fallos no auditan");

    // cambio programado posterior
    let (st, _) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.grandchild),
        Some(json!({"new_parent_id": s.root, "effective_from": "2027-01-01"})),
    )
    .await;
    assert_eq!(st, 200);
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.grandchild),
        Some(json!({"new_parent_id": s.child, "effective_from": "2026-09-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("future_change_scheduled"))
    );

    // corrección el mismo día: reemplaza el enlace que empieza ese día
    let (st, _) = call(
        &app,
        &pl,
        Method::POST,
        &mv(s.grandchild),
        Some(json!({"new_parent_id": s.child, "effective_from": "2027-01-01"})),
    )
    .await;
    assert_eq!(st, 200);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM org_unit_links WHERE unit_id=$1")
        .bind(s.grandchild)
        .fetch_one(&pool)
        .await
        .expect("n");
    assert_eq!(n, 3);
    let (_, l) = call(&app, &pl, Method::GET, "/org/units?at=2027-01-01", None).await;
    assert_eq!(parent_of(&l, s.grandchild), json!(s.child.to_string()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn concurrent_moves_cannot_form_a_cycle(pool: PgPool) {
    let (app, s, pl) = setup(pool.clone()).await;
    for i in 0..5 {
        let mut pair = Vec::new();
        for n in ["A", "B"] {
            let (st, u) = call(
                &app,
                &pl,
                Method::POST,
                "/org/units",
                Some(json!({
                "code": format!("C{i}-{n}"), "name": n, "kind": "x", "parent_id": s.root,
                "valid_from": "2026-01-01"})),
            )
            .await;
            assert_eq!(st, 201);
            pair.push(u["id"].as_str().expect("id").to_owned());
        }
        let (a, b) = (&pair[0], &pair[1]);
        let (ua, ub) = (
            format!("/org/units/{a}/move"),
            format!("/org/units/{b}/move"),
        );
        let m1 = call(
            &app,
            &pl,
            Method::POST,
            &ua,
            Some(json!({"new_parent_id": b, "effective_from": "2026-02-01"})),
        );
        let m2 = call(
            &app,
            &pl,
            Method::POST,
            &ub,
            Some(json!({"new_parent_id": a, "effective_from": "2026-02-01"})),
        );
        let ((s1, e1), (s2, e2)) = tokio::join!(m1, m2);
        let mut codes = [s1, s2];
        codes.sort_unstable();
        assert_eq!(codes, [200, 409], "iteración {i}: {e1} {e2}");
        let failed = if s1 == 409 { &e1 } else { &e2 };
        assert_eq!(failed["error"]["code"], "hierarchy_cycle");
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn archive_blocked_by_children_and_teams(pool: PgPool) {
    let (app, s, pl) = setup(pool.clone()).await;
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/units/{}/archive", s.child),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("has_active_children"))
    );

    let (st, t) = call(
        &app,
        &pl,
        Method::POST,
        "/org/teams",
        Some(json!({
        "unit_id": s.grandchild, "code": "T-1", "name": "Equipo 1", "valid_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 201, "{t}");
    assert_eq!(t["member_count"], 0);
    let team: Uuid = t["id"].as_str().expect("id").parse().expect("uuid");
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/units/{}/archive", s.grandchild),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("has_active_children"))
    );
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        "/org/teams",
        Some(json!({
        "unit_id": s.grandchild, "code": "T-1", "name": "Dup", "valid_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("duplicate_code"))
    );

    // equipo con pertenencia vigente: no se archiva
    let emp: Uuid = sqlx::query_scalar(
        "INSERT INTO employees (display_name) VALUES ('Persona 0001') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("emp");
    sqlx::query("INSERT INTO team_memberships (employee_id, team_id, valid_during) VALUES ($1,$2,'[2026-01-01,)')")
        .bind(emp).bind(team).execute(&pool).await.expect("m");
    let (_, l) = call(
        &app,
        &pl,
        Method::GET,
        &format!("/org/teams?unit_id={}&at=2026-02-01", s.grandchild),
        None,
    )
    .await;
    assert_eq!(l[0]["member_count"], 1);
    let before = audit_count(&pool).await;
    let (st, e) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/teams/{team}/archive"),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(
        (st, e["error"]["code"].as_str()),
        (409, Some("has_active_children"))
    );
    assert_eq!(audit_count(&pool).await, before);

    // cerrada la pertenencia en la fecha, ya se puede archivar el equipo y luego la unidad
    sqlx::query("UPDATE team_memberships SET valid_during='[2026-01-01,2026-06-01)'")
        .execute(&pool)
        .await
        .expect("close");
    let (st, a) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/teams/{team}/archive"),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 200, "{a}");
    assert_eq!(a["valid_to"], "2026-06-01");
    let (st, _) = call(
        &app,
        &pl,
        Method::POST,
        &format!("/org/units/{}/archive", s.grandchild),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 200);
    assert_eq!(audit_count(&pool).await, before + 2);
}

#[sqlx::test(migrations = "../../migrations")]
async fn scoped_supervisor_cannot_see_or_modify_other_unit(pool: PgPool) {
    let (app, s, _pl) = setup(pool.clone()).await;
    let sup = login(&app, s.supervisor).await; // supervisor con ámbito en `child`
    let (st, l) = call(&app, &sup, Method::GET, "/org/units", None).await;
    assert_eq!(st, 200);
    let got = ids(&l);
    assert_eq!(got.len(), 2, "solo child y grandchild: {got:?}");
    assert!(!got.contains(&s.other.to_string()) && !got.contains(&s.root.to_string()));
    // el padre de `child` (no visible) se incluye igualmente
    assert_eq!(parent_of(&l, s.child), json!(s.root.to_string()));

    let before = audit_count(&pool).await;
    let (st, _) = call(
        &app,
        &sup,
        Method::PATCH,
        &format!("/org/units/{}", s.other),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &app,
        &sup,
        Method::POST,
        &format!("/org/units/{}/archive", s.other),
        Some(json!({"effective_from": "2026-06-01"})),
    )
    .await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &app,
        &sup,
        Method::POST,
        "/org/teams",
        Some(json!({
        "unit_id": s.other, "code": "X", "name": "x", "valid_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 404);
    let (st, _) = call(
        &app,
        &sup,
        Method::GET,
        &format!("/org/teams?unit_id={}", s.other),
        None,
    )
    .await;
    assert_eq!(st, 404);
    // unidad visible pero sin org.write: 403; mover a destino no visible: 404
    let (st, _) = call(
        &app,
        &sup,
        Method::PATCH,
        &format!("/org/units/{}", s.child),
        Some(json!({"name": "x", "revision": 1})),
    )
    .await;
    assert_eq!(st, 403);
    let (st, _) = call(
        &app,
        &sup,
        Method::POST,
        &format!("/org/units/{}/move", s.grandchild),
        Some(json!({"new_parent_id": s.other, "effective_from": "2026-06-01"})),
    )
    .await;
    assert!(st == 403 || st == 404, "{st}");
    let (st, _) = call(
        &app,
        &sup,
        Method::POST,
        "/org/units",
        Some(json!({
        "code": "R", "name": "raíz", "kind": "x", "valid_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 403);
    assert_eq!(audit_count(&pool).await, before);
}

#[sqlx::test(migrations = "../../migrations")]
async fn user_without_permissions_gets_403_on_lists(pool: PgPool) {
    let (app, s, _pl) = setup(pool).await;
    let ag = login(&app, s.plain).await;
    // `plain` tiene rol agent sin permisos
    for uri in ["/org/units", "/org/teams"] {
        let (st, _) = call(&app, &ag, Method::GET, uri, None).await;
        assert_eq!(st, 403, "{uri}");
    }
    let (st, _) = call(
        &app,
        &ag,
        Method::POST,
        "/org/units",
        Some(json!({
        "code": "R", "name": "x", "kind": "x", "valid_from": "2026-01-01"})),
    )
    .await;
    assert_eq!(st, 403);
}

#[sqlx::test(migrations = "../../migrations")]
async fn wrong_method_returns_contract_json(pool: PgPool) {
    let (app, _s, pl) = setup(pool).await;
    let (st, e) = call(&app, &pl, Method::PUT, "/org/units", Some(json!({}))).await;
    assert_eq!(st, 405);
    assert_eq!(e["error"]["code"], "method_not_allowed");
    assert!(e["error"]["correlation_id"].is_string());
}
