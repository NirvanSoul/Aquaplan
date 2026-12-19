#![allow(dead_code)]
use aquaplan_server::platform::{config::Config, state::AppState};
use axum::{
    Router,
    body::Body,
    http::{Method, Request, Response, header},
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

pub fn app(pool: PgPool, demo: bool) -> Router {
    aquaplan_server::app(AppState::new(pool, Config::for_tests(demo)))
}

pub fn req(
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    csrf: bool,
    body: Option<Value>,
) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    if csrf {
        b = b.header("x-aquaplan-request", "1");
    }
    match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string())),
        None => b.body(Body::empty()),
    }
    .expect("request")
}

pub async fn send(app: &Router, r: Request<Body>) -> Response<Body> {
    app.clone().oneshot(r).await.expect("response")
}

pub async fn json(resp: Response<Body>) -> Value {
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

pub struct Seed {
    pub root: Uuid,
    pub child: Uuid,
    pub grandchild: Uuid,
    pub other: Uuid,
    pub planning: Uuid,
    pub supervisor: Uuid,
    pub plain: Uuid,
}

async fn unit(pool: &PgPool, code: &str, parent: Option<Uuid>) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO org_units (code, name, kind, valid_during) VALUES ($1, $1, 'unidad', '[2020-01-01,)') RETURNING id",
    )
    .bind(code)
    .fetch_one(pool)
    .await
    .expect("unit");
    sqlx::query("INSERT INTO org_unit_links (unit_id, parent_id, valid_during) VALUES ($1, $2, '[2020-01-01,)')")
        .bind(id)
        .bind(parent)
        .execute(pool)
        .await
        .expect("link");
    id
}

async fn user(pool: &PgPool, name: &str, role: Option<(&str, Option<Uuid>)>) -> Uuid {
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (display_name, is_demo) VALUES ($1, true) RETURNING id",
    )
    .bind(name)
    .fetch_one(pool)
    .await
    .expect("user");
    if let Some((code, scope)) = role {
        sqlx::query(
            "INSERT INTO user_role_scopes (user_id, role_id, scope_unit_id, valid_during)
             SELECT $1, id, $3, '[2020-01-01,)' FROM access_roles WHERE code = $2",
        )
        .bind(id)
        .bind(code)
        .bind(scope)
        .execute(pool)
        .await
        .expect("grant");
    }
    id
}

/// root -> child -> grandchild ; root -> other. Todo sintético.
pub async fn seed(pool: &PgPool) -> Seed {
    let root = unit(pool, "U-ROOT", None).await;
    let child = unit(pool, "U-CHILD", Some(root)).await;
    let grandchild = unit(pool, "U-GRAND", Some(child)).await;
    let other = unit(pool, "U-OTHER", Some(root)).await;
    Seed {
        root,
        child,
        grandchild,
        other,
        planning: user(pool, "Planificación Demo", Some(("planning", None))).await,
        supervisor: user(pool, "Supervisión Demo", Some(("supervisor", Some(child)))).await,
        plain: user(pool, "Agente Demo", Some(("agent", None))).await,
    }
}

/// Inicia sesión demo y devuelve el valor `aquaplan_session=...` para la cabecera Cookie.
pub async fn login(app: &Router, user_id: Uuid) -> String {
    let resp = send(
        app,
        req(
            Method::POST,
            "/api/v1/auth/demo-login",
            None,
            true,
            Some(serde_json::json!({"user_id": user_id})),
        ),
    )
    .await;
    assert_eq!(resp.status(), 204);
    let set = resp
        .headers()
        .get(header::SET_COOKIE)
        .expect("cookie")
        .to_str()
        .expect("str");
    set.split(';').next().expect("pair").to_owned()
}
