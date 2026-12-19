use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::platform::{config::Config, error::ApiError, state::AppState};

pub const COOKIE_NAME: &str = "aquaplan_session";
pub const SESSION_HOURS: i32 = 12;

/// Usuario autenticado por una sesión vigente.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub id: Uuid,
    pub display_name: String,
    pub employee_id: Option<Uuid>,
    pub session_id: Uuid,
}

pub fn new_token() -> String {
    hex(&rand::random::<[u8; 32]>())
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub fn session_cookie(config: &Config, token: &str) -> String {
    format!(
        "{COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}{}",
        SESSION_HOURS * 3600,
        if config.secure_cookies() {
            "; Secure"
        } else {
            ""
        }
    )
}

pub fn clear_cookie(config: &Config) -> String {
    format!(
        "{COOKIE_NAME}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0{}",
        if config.secure_cookies() {
            "; Secure"
        } else {
            ""
        }
    )
}

fn token_from_headers(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE_NAME)
        .map(|(_, v)| v)
        .filter(|v| !v.is_empty())
}

pub async fn user_for_token(pool: &PgPool, token: &str) -> Result<Option<CurrentUser>, ApiError> {
    let row = sqlx::query_as::<_, (Uuid, Uuid, String, Option<Uuid>)>(
        "SELECT s.id, u.id, u.display_name, u.employee_id
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now()
           AND u.disabled_at IS NULL",
    )
    .bind(hash_token(token))
    .fetch_optional(pool)
    .await?;
    Ok(
        row.map(|(session_id, id, display_name, employee_id)| CurrentUser {
            id,
            display_name,
            employee_id,
            session_id,
        }),
    )
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = token_from_headers(&parts.headers).ok_or_else(ApiError::unauthenticated)?;
        user_for_token(&state.pool, token)
            .await?
            .ok_or_else(ApiError::unauthenticated)
    }
}
