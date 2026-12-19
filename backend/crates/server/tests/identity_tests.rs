mod common;
use aquaplan_server::identity::{CurrentUser, authz};
use axum::http::{Method, header};
use common::*;
use serde_json::json;
use sqlx::PgPool;

fn cu(id: uuid::Uuid) -> CurrentUser {
    CurrentUser {
        id,
        display_name: "x".into(),
        employee_id: None,
        session_id: uuid::Uuid::nil(),
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn me_without_session_is_401(pool: PgPool) {
    let app = app(pool, true);
    let r = send(&app, req(Method::GET, "/api/v1/me", None, false, None)).await;
    assert_eq!(r.status(), 401);
    assert_eq!(json(r).await["error"]["code"], "unauthenticated");
}

#[sqlx::test(migrations = "../../migrations")]
async fn mutation_without_csrf_header_is_403(pool: PgPool) {
    let s = seed(&pool).await;
    let app = app(pool, true);
    let r = send(
        &app,
        req(
            Method::POST,
            "/api/v1/auth/demo-login",
            None,
            false,
            Some(json!({"user_id": s.planning})),
        ),
    )
    .await;
    assert_eq!(r.status(), 403);
    assert_eq!(json(r).await["error"]["code"], "csrf_header_missing");
}

#[sqlx::test(migrations = "../../migrations")]
async fn login_cookie_attributes_me_and_logout_revokes(pool: PgPool) {
    let s = seed(&pool).await;
    let app = app(pool.clone(), true);
    let r = send(
        &app,
        req(
            Method::POST,
            "/api/v1/auth/demo-login",
            None,
            true,
            Some(json!({"user_id": s.supervisor})),
        ),
    )
    .await;
    assert_eq!(r.status(), 204);
    let set = r
        .headers()
        .get(header::SET_COOKIE)
        .expect("cookie")
        .to_str()
        .expect("s")
        .to_owned();
    for a in [
        "aquaplan_session=",
        "HttpOnly",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=43200",
    ] {
        assert!(set.contains(a), "falta {a} en {set}");
    }
    assert!(!set.contains("Secure"), "development no usa Secure");
    let cookie = set.split(';').next().expect("pair").to_owned();

    // el token no se guarda en claro
    let token = cookie.trim_start_matches("aquaplan_session=");
    let hashes: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_all(&pool)
        .await
        .expect("q");
    assert_eq!(hashes.len(), 1);
    assert_ne!(hashes[0], token.as_bytes());
    assert_eq!(hashes[0].len(), 32);

    let me = send(
        &app,
        req(Method::GET, "/api/v1/me", Some(&cookie), false, None),
    )
    .await;
    assert_eq!(me.status(), 200);
    let v = json(me).await;
    assert_eq!(v["user"]["id"], s.supervisor.to_string());
    assert_eq!(v["demo"], true);
    assert_eq!(v["grants"][0]["role"], "supervisor");
    assert_eq!(v["grants"][0]["scope_unit_id"], s.child.to_string());
    assert!(
        v["grants"][0]["permissions"]
            .as_array()
            .expect("arr")
            .iter()
            .any(|p| p == "org.read")
    );

    // logout exige CSRF y revoca
    let r = send(
        &app,
        req(
            Method::POST,
            "/api/v1/auth/logout",
            Some(&cookie),
            false,
            None,
        ),
    )
    .await;
    assert_eq!(r.status(), 403);
    let r = send(
        &app,
        req(
            Method::POST,
            "/api/v1/auth/logout",
            Some(&cookie),
            true,
            None,
        ),
    )
    .await;
    assert_eq!(r.status(), 204);
    assert!(
        r.headers()
            .get(header::SET_COOKIE)
            .expect("c")
            .to_str()
            .expect("s")
            .contains("Max-Age=0")
    );
    let me = send(
        &app,
        req(Method::GET, "/api/v1/me", Some(&cookie), false, None),
    )
    .await;
    assert_eq!(me.status(), 401);
}

#[sqlx::test(migrations = "../../migrations")]
async fn expired_session_is_401(pool: PgPool) {
    let s = seed(&pool).await;
    let app = app(pool.clone(), true);
    let cookie = login(&app, s.planning).await;
    sqlx::query("UPDATE sessions SET created_at = now() - interval '13 hours', expires_at = now() - interval '1 hour'")
        .execute(&pool).await.expect("upd");
    let me = send(
        &app,
        req(Method::GET, "/api/v1/me", Some(&cookie), false, None),
    )
    .await;
    assert_eq!(me.status(), 401);
}

#[sqlx::test(migrations = "../../migrations")]
async fn demo_endpoints_absent_when_demo_disabled(pool: PgPool) {
    let s = seed(&pool).await;
    let app = app(pool, false);
    let r = send(
        &app,
        req(Method::GET, "/api/v1/auth/demo-users", None, false, None),
    )
    .await;
    assert_eq!(r.status(), 404);
    let r = send(
        &app,
        req(
            Method::POST,
            "/api/v1/auth/demo-login",
            None,
            true,
            Some(json!({"user_id": s.planning})),
        ),
    )
    .await;
    assert_eq!(r.status(), 404);
}

#[sqlx::test(migrations = "../../migrations")]
async fn demo_users_lists_roles_with_scope_names(pool: PgPool) {
    seed(&pool).await;
    let app = app(pool, true);
    let r = send(
        &app,
        req(Method::GET, "/api/v1/auth/demo-users", None, false, None),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v = json(r).await;
    let sup = v
        .as_array()
        .expect("arr")
        .iter()
        .find(|u| u["display_name"] == "Supervisión Demo")
        .expect("sup");
    assert_eq!(sup["roles"][0]["code"], "supervisor");
    assert_eq!(sup["roles"][0]["scope_unit_name"], "U-CHILD");
}

#[sqlx::test(migrations = "../../migrations")]
async fn authz_scope_subtree_and_visibility(pool: PgPool) {
    let s = seed(&pool).await;
    let at = authz::today(&pool, "Europe/Madrid").await.expect("today");
    let sup = cu(s.supervisor);
    // ámbito = child: child y grandchild sí; other y global no
    assert!(
        authz::require(&sup, "org.read", Some(s.child), at, &pool)
            .await
            .is_ok()
    );
    assert!(
        authz::require(&sup, "org.read", Some(s.grandchild), at, &pool)
            .await
            .is_ok()
    );
    assert!(
        authz::require(&sup, "org.read", Some(s.other), at, &pool)
            .await
            .is_err()
    );
    assert!(
        authz::require(&sup, "org.read", None, at, &pool)
            .await
            .is_err()
    );
    // permiso que el rol no tiene
    assert!(
        authz::require(&sup, "org.write", Some(s.child), at, &pool)
            .await
            .is_err()
    );
    // fecha anterior a la vigencia de la concesión
    let old = time::Date::from_calendar_date(2019, time::Month::January, 1).expect("date");
    assert!(
        authz::require(&sup, "org.read", Some(s.child), old, &pool)
            .await
            .is_err()
    );

    let vis = authz::visible_unit_ids(&sup, "org.read", at, &pool)
        .await
        .expect("vis");
    assert!(vis.contains(s.child) && vis.contains(s.grandchild));
    assert!(!vis.contains(s.other) && !vis.contains(s.root));

    // global: todo
    let pl = cu(s.planning);
    assert!(
        authz::require(&pl, "org.write", Some(s.other), at, &pool)
            .await
            .is_ok()
    );
    assert!(
        authz::require(&pl, "org.write", None, at, &pool)
            .await
            .is_ok()
    );
    assert!(matches!(
        authz::visible_unit_ids(&pl, "org.read", at, &pool)
            .await
            .expect("v"),
        authz::Visibility::All
    ));

    // sin permisos
    let ag = cu(s.plain);
    assert!(
        authz::visible_unit_ids(&ag, "org.read", at, &pool)
            .await
            .expect("v")
            .is_empty()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn authz_follows_hierarchy_at_date(pool: PgPool) {
    // mover grandchild fuera de child a fecha futura: el ámbito deja de cubrirlo.
    let s = seed(&pool).await;
    sqlx::query(
        "UPDATE org_unit_links SET valid_during = '[2020-01-01,2100-01-01)' WHERE unit_id = $1",
    )
    .bind(s.grandchild)
    .execute(&pool)
    .await
    .expect("close");
    sqlx::query("INSERT INTO org_unit_links (unit_id, parent_id, valid_during) VALUES ($1, $2, '[2100-01-01,)')")
        .bind(s.grandchild).bind(s.other).execute(&pool).await.expect("open");
    let sup = cu(s.supervisor);
    let now = authz::today(&pool, "Europe/Madrid").await.expect("today");
    let future = time::Date::from_calendar_date(2100, time::Month::June, 1).expect("date");
    assert!(
        authz::require(&sup, "org.read", Some(s.grandchild), now, &pool)
            .await
            .is_ok()
    );
    assert!(
        authz::require(&sup, "org.read", Some(s.grandchild), future, &pool)
            .await
            .is_err()
    );
}
