mod common;
use std::collections::HashSet;

use axum::{Router, http::Method};
use common::*;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

async fn get(app: &Router, cookie: &str, uri: &str) -> (u16, Value) {
    let r = send(
        app,
        req(
            Method::GET,
            &format!("/api/v1{uri}"),
            Some(cookie),
            false,
            None,
        ),
    )
    .await;
    (r.status().as_u16(), json(r).await)
}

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

/// `n` empleados sintéticos con nombres repetidos (desempate por id), repartidos
/// entre dos equipos; los de índice par van al primero.
async fn employees(pool: &PgPool, n: i32, even: Uuid, odd: Uuid) {
    sqlx::query(
        "INSERT INTO employees (display_name)
         SELECT 'Persona ' || lpad((i / 3)::text, 4, '0') FROM generate_series(1, $1) i",
    )
    .bind(n)
    .execute(pool)
    .await
    .expect("employees");
    sqlx::query(
        "INSERT INTO team_memberships (employee_id, team_id, membership_role, valid_during)
         SELECT id, CASE WHEN rn % 2 = 0 THEN $1 ELSE $2 END,
                CASE WHEN rn % 50 = 0 THEN 'supervisor' ELSE 'member' END, '[2020-01-01,)'
         FROM (SELECT id, row_number() OVER (ORDER BY id) rn FROM employees) e",
    )
    .bind(even)
    .bind(odd)
    .execute(pool)
    .await
    .expect("memberships");
}

async fn setup(pool: PgPool, n: i32) -> (Router, common::Seed, Uuid, Uuid) {
    let s = seed(&pool).await;
    let t_child = team(&pool, s.child, "T-CHILD").await;
    let t_other = team(&pool, s.other, "T-OTHER").await;
    employees(&pool, n, t_child, t_other).await;
    (app(pool, true), s, t_child, t_other)
}

#[sqlx::test(migrations = "../../migrations")]
async fn paginates_900_without_gaps_or_duplicates(pool: PgPool) {
    let (app, s, ..) = setup(pool, 900).await;
    let pl = login(&app, s.planning).await;
    let mut seen = HashSet::new();
    let mut names: Vec<String> = Vec::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        let uri = match &cursor {
            Some(c) => format!("/employees?limit=200&cursor={c}"),
            None => "/employees?limit=200".to_owned(),
        };
        let (st, v) = get(&app, &pl, &uri).await;
        assert_eq!(st, 200, "{v}");
        pages += 1;
        for it in v["items"].as_array().expect("items") {
            assert!(
                seen.insert(it["id"].as_str().expect("id").to_owned()),
                "duplicado"
            );
            names.push(it["display_name"].as_str().expect("n").to_owned());
        }
        match v["next_cursor"].as_str() {
            Some(c) => cursor = Some(c.to_owned()),
            None => break,
        }
    }
    assert_eq!((seen.len(), pages), (900, 5));
    assert!(
        names.windows(2).all(|w| w[0] <= w[1]),
        "orden estable por nombre"
    );

    let (_, all) = get(&app, &pl, "/employees?limit=1000").await;
    assert_eq!(all["items"].as_array().expect("items").len(), 900);
    assert!(all["next_cursor"].is_null());
    let (_, dflt) = get(&app, &pl, "/employees").await;
    assert_eq!(dflt["items"].as_array().expect("items").len(), 200);
    let first = &all["items"][0];
    assert!(first["team"]["name"].is_string() && first["unit"]["name"].is_string());
    let sups = all["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|i| i["is_supervisor"] == true)
        .count();
    assert_eq!(sups, 18);
}

#[sqlx::test(migrations = "../../migrations")]
async fn validates_params_and_escapes_search(pool: PgPool) {
    let (app, s, t_child, _) = setup(pool.clone(), 10).await;
    let pl = login(&app, s.planning).await;
    for uri in [
        "/employees?limit=0",
        "/employees?limit=1001",
        "/employees?cursor=zz",
        "/employees?at=ayer",
    ] {
        assert_eq!(get(&app, &pl, uri).await.0, 400, "{uri}");
    }
    let special: Uuid = sqlx::query_scalar(
        "INSERT INTO employees (display_name) VALUES ('Ana 100% real_1') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("e");
    sqlx::query("INSERT INTO team_memberships (employee_id, team_id, valid_during) VALUES ($1,$2,'[2020-01-01,)')")
        .bind(special).bind(t_child).execute(&pool).await.expect("m");
    for (q, expected) in [
        ("%25", 1),
        ("100%25", 1),
        ("_", 1),
        ("l_1", 1),
        ("persona", 10),
        ("%25%25", 0),
        ("%5C", 0),
        ("no%20existe", 0),
    ] {
        let (st, v) = get(&app, &pl, &format!("/employees?q={q}")).await;
        assert_eq!(st, 200, "{q}");
        assert_eq!(
            v["items"].as_array().expect("items").len(),
            expected,
            "q={q}"
        );
    }
    let (_, v) = get(&app, &pl, &format!("/employees?team_id={t_child}")).await;
    assert_eq!(v["items"].as_array().expect("items").len(), 6);
}

#[sqlx::test(migrations = "../../migrations")]
async fn scope_isolation_and_permissions(pool: PgPool) {
    let (app, s, ..) = setup(pool.clone(), 100).await;
    let sup = login(&app, s.supervisor).await; // ámbito: `child`
    let (st, v) = get(&app, &sup, "/employees?limit=1000").await;
    assert_eq!(st, 200);
    let items = v["items"].as_array().expect("items");
    assert_eq!(items.len(), 50);
    assert!(items.iter().all(|i| i["unit"]["id"] == s.child.to_string()));

    let other_emp: Uuid = sqlx::query_scalar(
        "SELECT m.employee_id FROM team_memberships m JOIN teams t ON t.id = m.team_id WHERE t.unit_id = $1 LIMIT 1")
        .bind(s.other).fetch_one(&pool).await.expect("emp");
    let own_emp: Uuid = sqlx::query_scalar(
        "SELECT m.employee_id FROM team_memberships m JOIN teams t ON t.id = m.team_id WHERE t.unit_id = $1 LIMIT 1")
        .bind(s.child).fetch_one(&pool).await.expect("emp");
    assert_eq!(
        get(&app, &sup, &format!("/employees/{other_emp}")).await.0,
        404
    );
    assert_eq!(
        get(&app, &sup, &format!("/employees/{}", Uuid::new_v4()))
            .await
            .0,
        404
    );
    assert_eq!(
        get(&app, &sup, &format!("/employees?unit_id={}", s.other))
            .await
            .0,
        404
    );
    // filtrar por equipo ajeno no filtra nada fuera de ámbito
    let other_team: Uuid = sqlx::query_scalar("SELECT id FROM teams WHERE unit_id = $1")
        .bind(s.other)
        .fetch_one(&pool)
        .await
        .expect("t");
    let (_, v) = get(&app, &sup, &format!("/employees?team_id={other_team}")).await;
    assert!(v["items"].as_array().expect("items").is_empty());
    let (st, d) = get(&app, &sup, &format!("/employees/{own_emp}")).await;
    assert_eq!(st, 200, "{d}");
    assert_eq!(d["memberships"].as_array().expect("m").len(), 1);

    let ag = login(&app, s.plain).await;
    assert_eq!(get(&app, &ag, "/employees").await.0, 403);
    let anon = send(
        &app,
        req(Method::GET, "/api/v1/employees", None, false, None),
    )
    .await;
    assert_eq!(anon.status(), 401);
}

#[sqlx::test(migrations = "../../migrations")]
async fn detail_shows_history_and_point_in_time_unit(pool: PgPool) {
    let (app, s, t_child, t_other) = setup(pool.clone(), 0).await;
    let pl = login(&app, s.planning).await;
    let e: Uuid = sqlx::query_scalar(
        "INSERT INTO employees (display_name) VALUES ('Persona 0001') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("e");
    sqlx::query("INSERT INTO team_memberships (employee_id, team_id, valid_during) VALUES ($1,$2,'[2020-01-01,2026-01-01)'), ($1,$3,'[2026-01-01,)')")
        .bind(e).bind(t_child).bind(t_other).execute(&pool).await.expect("m");
    let jp: Uuid = sqlx::query_scalar(
        "INSERT INTO job_positions (code, name) VALUES ('AG', 'Agente') RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("jp");
    sqlx::query("INSERT INTO employee_positions (employee_id, job_position_id, valid_during) VALUES ($1,$2,'[2020-01-01,)')")
        .bind(e).bind(jp).execute(&pool).await.expect("p");

    let (st, d) = get(&app, &pl, &format!("/employees/{e}?at=2025-06-01")).await;
    assert_eq!(st, 200, "{d}");
    assert_eq!(d["unit"]["id"], s.child.to_string());
    assert_eq!(d["position"], "Agente");
    assert_eq!(d["memberships"].as_array().expect("m").len(), 2);
    assert_eq!(
        d["memberships"][0]["valid_from"], "2026-01-01",
        "más reciente primero"
    );
    assert_eq!(d["positions"][0]["position_code"], "AG");
    let (_, now) = get(&app, &pl, &format!("/employees/{e}?at=2026-06-01")).await;
    assert_eq!(now["unit"]["id"], s.other.to_string());
    assert!(d.get("external_id").is_none());
}
