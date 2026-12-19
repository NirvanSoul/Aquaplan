use axum::{
    Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{authz::today, session};
use crate::platform::{error::ApiError, request::ValidJson, state::AppState};

#[derive(Serialize)]
pub struct DemoRole {
    code: String,
    scope_unit_name: Option<String>,
}

#[derive(Serialize)]
pub struct DemoUser {
    id: Uuid,
    display_name: String,
    roles: Vec<DemoRole>,
}

pub async fn demo_users(State(state): State<AppState>) -> Result<Json<Vec<DemoUser>>, ApiError> {
    let rows = sqlx::query_as::<_, (Uuid, String, Option<String>, Option<String>)>(
        "SELECT u.id, u.display_name, r.code, ou.name
         FROM users u
         LEFT JOIN user_role_scopes urs ON urs.user_id = u.id AND urs.valid_during @> $1::date
         LEFT JOIN access_roles r ON r.id = urs.role_id
         LEFT JOIN org_units ou ON ou.id = urs.scope_unit_id
         WHERE u.is_demo AND u.disabled_at IS NULL
         ORDER BY u.display_name, u.id, r.code",
    )
    .bind(today(&state.pool, &state.config.timezone).await?)
    .fetch_all(&state.pool)
    .await?;
    let mut out: Vec<DemoUser> = Vec::new();
    for (id, display_name, role, unit) in rows {
        if out.last().is_none_or(|u| u.id != id) {
            out.push(DemoUser {
                id,
                display_name,
                roles: Vec::new(),
            });
        }
        if let (Some(code), Some(last)) = (role, out.last_mut()) {
            last.roles.push(DemoRole {
                code,
                scope_unit_name: unit,
            });
        }
    }
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct DemoLogin {
    user_id: Uuid,
}

pub async fn demo_login(
    State(state): State<AppState>,
    ValidJson(body): ValidJson<DemoLogin>,
) -> Result<Response, ApiError> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM users WHERE id = $1 AND is_demo AND disabled_at IS NULL",
    )
    .bind(body.user_id)
    .fetch_optional(&state.pool)
    .await?;
    let user_id = found.ok_or_else(ApiError::not_found)?;
    let token = session::new_token();
    sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(user_id)
    .bind(session::hash_token(&token))
    .bind(session::SESSION_HOURS)
    .execute(&state.pool)
    .await?;
    tracing::info!(user_id = %user_id, "sesión demo creada");
    Ok(with_cookie(&session::session_cookie(&state.config, &token)))
}

pub async fn logout(
    State(state): State<AppState>,
    user: session::CurrentUser,
) -> Result<Response, ApiError> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(user.session_id)
        .execute(&state.pool)
        .await?;
    Ok(with_cookie(&session::clear_cookie(&state.config)))
}

fn with_cookie(cookie: &str) -> Response {
    let mut resp = StatusCode::NO_CONTENT.into_response();
    if let Ok(v) = HeaderValue::from_str(cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, v);
    }
    resp
}

#[derive(Serialize)]
pub struct MeUser {
    id: Uuid,
    display_name: String,
    employee_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct Grant {
    role: String,
    scope_unit_id: Option<Uuid>,
    permissions: Vec<String>,
}

#[derive(Serialize)]
pub struct Me {
    user: MeUser,
    grants: Vec<Grant>,
    demo: bool,
}

pub async fn me(
    State(state): State<AppState>,
    user: session::CurrentUser,
) -> Result<Json<Me>, ApiError> {
    let rows = sqlx::query_as::<_, (String, Option<Uuid>, Vec<String>)>(
        "SELECT r.code, urs.scope_unit_id,
                COALESCE(array_agg(rp.permission ORDER BY rp.permission)
                         FILTER (WHERE rp.permission IS NOT NULL), '{}')
         FROM user_role_scopes urs
         JOIN access_roles r ON r.id = urs.role_id
         LEFT JOIN role_permissions rp ON rp.role_id = r.id
         WHERE urs.user_id = $1 AND urs.valid_during @> $2::date
         GROUP BY urs.id, r.code, urs.scope_unit_id
         ORDER BY r.code, urs.scope_unit_id",
    )
    .bind(user.id)
    .bind(today(&state.pool, &state.config.timezone).await?)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(Me {
        user: MeUser {
            id: user.id,
            display_name: user.display_name,
            employee_id: user.employee_id,
        },
        grants: rows
            .into_iter()
            .map(|(role, scope_unit_id, permissions)| Grant {
                role,
                scope_unit_id,
                permissions,
            })
            .collect(),
        demo: state.config.demo_auth,
    }))
}
