mod common;
use aquaplan_server::audit::{self, AuditEntry};
use axum::http::Method;
use common::*;
use serde_json::json;
use sqlx::PgPool;

async fn count(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_logs")
        .fetch_one(pool)
        .await
        .expect("count")
}

#[sqlx::test(migrations = "../../migrations")]
async fn audit_rolls_back_with_transaction_and_commits_with_it(pool: PgPool) {
    let s = seed(&pool).await;
    let mut e = AuditEntry::new(
        Some(s.planning),
        "org.unit.create",
        "org_unit",
        Some(s.child),
    );
    e.scope_unit_id = Some(s.child);
    e.after = Some(json!({"name": "x"}));
    e.reason = Some("prueba".into());

    let mut tx = pool.begin().await.expect("tx");
    audit::record(&mut tx, e.clone()).await.expect("rec");
    tx.rollback().await.expect("rb");
    assert_eq!(count(&pool).await, 0);

    let mut tx = pool.begin().await.expect("tx");
    audit::record(&mut tx, e).await.expect("rec");
    tx.commit().await.expect("commit");
    assert_eq!(count(&pool).await, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn audit_endpoint_filters_by_scope(pool: PgPool) {
    let s = seed(&pool).await;
    for (unit, name) in [(s.child, "a"), (s.grandchild, "b"), (s.other, "c")] {
        let mut tx = pool.begin().await.expect("tx");
        let mut e = AuditEntry::new(Some(s.planning), "org.unit.update", "org_unit", Some(unit));
        e.scope_unit_id = Some(unit);
        e.after = Some(json!({"name": name}));
        audit::record(&mut tx, e).await.expect("rec");
        tx.commit().await.expect("c");
    }
    let app = app(pool.clone(), true);

    // planning (audit.read global): ve las 3, más recientes primero, con paginación
    let pl = login(&app, s.planning).await;
    let r = send(
        &app,
        req(Method::GET, "/api/v1/audit?limit=2", Some(&pl), false, None),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    assert_eq!(v["items"].as_array().expect("a").len(), 2);
    assert_eq!(v["items"][0]["after"]["name"], "c");
    let cur = v["next_cursor"].as_str().expect("cursor").to_owned();
    let r = send(
        &app,
        req(
            Method::GET,
            &format!("/api/v1/audit?limit=2&cursor={cur}"),
            Some(&pl),
            false,
            None,
        ),
    )
    .await;
    let v = json(r).await;
    assert_eq!(v["items"].as_array().expect("a").len(), 1);
    assert!(v["next_cursor"].is_null());

    // supervisor no tiene audit.read -> 403; agente -> 403; anónimo -> 401
    let sup = login(&app, s.supervisor).await;
    let r = send(
        &app,
        req(Method::GET, "/api/v1/audit", Some(&sup), false, None),
    )
    .await;
    assert_eq!(r.status(), 403);
    let r = send(&app, req(Method::GET, "/api/v1/audit", None, false, None)).await;
    assert_eq!(r.status(), 401);
    let r = send(
        &app,
        req(Method::GET, "/api/v1/audit?limit=0", Some(&pl), false, None),
    )
    .await;
    assert_eq!(r.status(), 400);
}

#[sqlx::test(migrations = "../../migrations")]
async fn audit_endpoint_scoped_auditor_sees_only_visible_units(pool: PgPool) {
    let s = seed(&pool).await;
    // auditor con ámbito en `child` (rol admin tiene audit.read)
    let aud: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (display_name, is_demo) VALUES ('Auditor Demo', true) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .expect("u");
    sqlx::query("INSERT INTO user_role_scopes (user_id, role_id, scope_unit_id, valid_during) SELECT $1, id, $2, '[2020-01-01,)' FROM access_roles WHERE code='admin'")
        .bind(aud).bind(s.child).execute(&pool).await.expect("g");
    for unit in [s.grandchild, s.other] {
        let mut tx = pool.begin().await.expect("tx");
        let mut e = AuditEntry::new(None, "org.unit.update", "org_unit", Some(unit));
        e.scope_unit_id = Some(unit);
        audit::record(&mut tx, e).await.expect("rec");
        tx.commit().await.expect("c");
    }
    let app = app(pool, true);
    let c = login(&app, aud).await;
    let v = json(
        send(
            &app,
            req(Method::GET, "/api/v1/audit", Some(&c), false, None),
        )
        .await,
    )
    .await;
    let items = v["items"].as_array().expect("a");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["scope_unit_id"], s.grandchild.to_string());
}
