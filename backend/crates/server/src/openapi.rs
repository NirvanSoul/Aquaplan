//! Contrato OpenAPI de la API v1 (S1-10). El JSON versionado en
//! `contracts/openapi.json` se genera con `export-openapi`; nunca se edita a mano.
//!
//! Las rutas de `identity`, `audit` y `health` se documentan aquí con funciones
//! de documentación (no se ejecutan) para no acoplar esos módulos a utoipa.

use serde::Serialize;
use time::OffsetDateTime;
use utoipa::{
    Modify, OpenApi, ToSchema,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};
use uuid::Uuid;

use crate::{organization, workforce};

/// Cuerpo de error del contrato.
#[derive(Serialize, ToSchema)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    /// Código estable en snake_case (p. ej. `revision_conflict`, `hierarchy_cycle`).
    pub code: String,
    pub message: String,
    pub fields: Option<Vec<FieldErrorDoc>>,
    /// Igual a la cabecera `x-request-id`.
    pub correlation_id: String,
}

#[derive(Serialize, ToSchema)]
pub struct FieldErrorDoc {
    pub field: String,
    pub code: String,
    pub message: String,
}

#[derive(Serialize, ToSchema)]
pub struct Health {
    pub status: String,
    pub db: String,
}

#[derive(Serialize, ToSchema)]
pub struct DemoRole {
    pub code: String,
    pub scope_unit_name: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct DemoUser {
    pub id: Uuid,
    pub display_name: String,
    pub roles: Vec<DemoRole>,
}

#[derive(serde::Deserialize, ToSchema)]
pub struct DemoLogin {
    pub user_id: Uuid,
}

#[derive(Serialize, ToSchema)]
pub struct MeUser {
    pub id: Uuid,
    pub display_name: String,
    pub employee_id: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub struct Grant {
    pub role: String,
    /// `null` = ámbito global.
    pub scope_unit_id: Option<Uuid>,
    pub permissions: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Me {
    pub user: MeUser,
    pub grants: Vec<Grant>,
    pub demo: bool,
}

#[derive(Serialize, ToSchema)]
pub struct AuditItem {
    pub id: i64,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    pub actor_user_id: Option<Uuid>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub scope_unit_id: Option<Uuid>,
    #[schema(value_type = Option<Object>)]
    pub before: Option<serde_json::Value>,
    #[schema(value_type = Option<Object>)]
    pub after: Option<serde_json::Value>,
    pub reason: Option<String>,
    pub correlation_id: String,
}

#[derive(Serialize, ToSchema)]
pub struct AuditPage {
    pub items: Vec<AuditItem>,
    pub next_cursor: Option<String>,
}

#[derive(utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[allow(dead_code)]
pub struct AuditParams {
    entity_type: Option<String>,
    entity_id: Option<Uuid>,
    /// 1..=200, por defecto 50.
    limit: Option<i64>,
    cursor: Option<String>,
}

#[allow(dead_code)]
mod docs {
    use super::*;

    /// Estado del servicio y de la base de datos.
    #[utoipa::path(get, path = "/api/v1/health", tag = "platform",
        responses((status = 200, body = Health), (status = 503, body = Health)))]
    pub fn health() {}

    /// Usuarios de demostración (solo con DEMO_AUTH=true).
    #[utoipa::path(get, path = "/api/v1/auth/demo-users", tag = "identity",
        responses((status = 200, body = [DemoUser]), (status = 404, body = ErrorEnvelope)))]
    pub fn demo_users() {}

    /// Inicia sesión demo y fija la cookie `aquaplan_session`.
    #[utoipa::path(post, path = "/api/v1/auth/demo-login", tag = "identity",
        request_body = DemoLogin,
        responses((status = 204, description = "Sesión creada; cookie HttpOnly"),
            (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope)))]
    pub fn demo_login() {}

    /// Revoca la sesión actual.
    #[utoipa::path(post, path = "/api/v1/auth/logout", tag = "identity",
        responses((status = 204, description = "Sesión revocada"), (status = 401, body = ErrorEnvelope)),
        security(("session_cookie" = [])))]
    pub fn logout() {}

    /// Usuario actual y sus concesiones vigentes.
    #[utoipa::path(get, path = "/api/v1/me", tag = "identity",
        responses((status = 200, body = Me), (status = 401, body = ErrorEnvelope)),
        security(("session_cookie" = [])))]
    pub fn me() {}

    /// Auditoría en ámbito, más recientes primero.
    #[utoipa::path(get, path = "/api/v1/audit", tag = "audit", params(AuditParams),
        responses((status = 200, body = AuditPage), (status = 400, body = ErrorEnvelope),
            (status = 401, body = ErrorEnvelope), (status = 403, body = ErrorEnvelope)),
        security(("session_cookie" = [])))]
    pub fn audit() {}
}

struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "session_cookie",
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                "aquaplan_session",
                "Sesión HttpOnly. Las mutaciones exigen además la cabecera `X-AquaPlan-Request: 1` (CSRF).",
            ))),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "AquaPlan API",
        version = "1.0.0",
        description = "API v1 de AquaPlan (Sprints 1-2). Datos sintéticos. Todas las rutas cuelgan de /api/v1; las mutaciones exigen la cabecera X-AquaPlan-Request: 1."
    ),
    paths(
        docs::health, docs::demo_users, docs::demo_login, docs::logout, docs::me, docs::audit,
        organization::units::list, organization::units::create, organization::units::patch,
        organization::units::move_unit, organization::units::archive,
        organization::teams::list, organization::teams::create, organization::teams::archive,
        workforce::list, workforce::detail
    ),
    components(schemas(ErrorEnvelope)),
    modifiers(&SessionCookie)
)]
pub struct ApiDoc;

/// Documento completo: S1 + horarios (S2) + catálogos de planificación (S2).
pub fn full_openapi() -> utoipa::openapi::OpenApi {
    let mut doc = ApiDoc::openapi();
    doc.merge(crate::scheduling::SchedulingApi::openapi());
    doc.merge(crate::scheduling::catalog::CatalogApi::openapi());
    doc
}

/// JSON del contrato (determinista) con salto de línea final.
pub fn contract_json() -> String {
    let mut s = full_openapi()
        .to_pretty_json()
        .unwrap_or_else(|e| panic!("no se pudo serializar OpenAPI: {e}"));
    s.push('\n');
    s
}
