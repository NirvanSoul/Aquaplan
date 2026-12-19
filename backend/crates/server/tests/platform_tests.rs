mod common;
use axum::http::Method;
use common::*;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn health_ok(pool: PgPool) {
    let app = app(pool, true);
    let r = send(&app, req(Method::GET, "/api/v1/health", None, false, None)).await;
    assert_eq!(r.status(), 200);
    assert!(r.headers().contains_key("x-request-id"));
    let v = json(r).await;
    assert_eq!(v["status"], "ok");
    assert_eq!(v["db"], "ok");
}

#[sqlx::test(migrations = "../../migrations")]
async fn unknown_api_route_is_json_404_with_correlation_id(pool: PgPool) {
    let app = app(pool, true);
    let r = send(&app, req(Method::GET, "/api/v1/nope", None, false, None)).await;
    assert_eq!(r.status(), 404);
    let rid = r
        .headers()
        .get("x-request-id")
        .expect("rid")
        .to_str()
        .expect("s")
        .to_owned();
    let v = json(r).await;
    assert_eq!(v["error"]["code"], "not_found");
    assert_eq!(v["error"]["correlation_id"], rid);
    assert!(v["error"]["message"].is_string());
}

#[sqlx::test(migrations = "../../migrations")]
async fn spa_fallback_serves_index_outside_api(pool: PgPool) {
    let dir = std::env::temp_dir().join(format!("aquaplan_spa_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("index.html"), "<html>spa</html>").expect("index");
    let mut cfg = aquaplan_server::platform::config::Config::for_tests(false);
    cfg.static_dir = Some(dir.clone());
    let app = aquaplan_server::app(aquaplan_server::platform::state::AppState::new(pool, cfg));
    let r = send(&app, req(Method::GET, "/schedule/week", None, false, None)).await;
    assert_eq!(r.status(), 200);
    let bytes = axum::body::to_bytes(r.into_body(), 1024)
        .await
        .expect("body");
    assert_eq!(&bytes[..], b"<html>spa</html>");
    let r = send(&app, req(Method::GET, "/api/v1/nope", None, false, None)).await;
    assert_eq!(r.status(), 404);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn demo_outside_development_refuses_to_start() {
    use aquaplan_server::platform::config::{Config, ConfigError};
    let mut c = Config::for_tests(true);
    c.app_env = "production".into();
    assert!(matches!(
        c.validate(),
        Err(ConfigError::DemoOutsideDevelopment(_))
    ));
    assert!(Config::for_tests(true).validate().is_ok());
}

#[sqlx::test(migrations = "../../migrations")]
async fn unknown_timezone_is_refused(pool: PgPool) {
    use aquaplan_server::platform::config::{Config, ConfigError};
    let mut c = Config::for_tests(false);
    assert!(c.verify_timezone(&pool).await.is_ok());
    c.timezone = "Mars/Olympus_Mons".into();
    assert_eq!(
        c.verify_timezone(&pool).await,
        Err(ConfigError::Invalid("APP_TIMEZONE"))
    );
}
