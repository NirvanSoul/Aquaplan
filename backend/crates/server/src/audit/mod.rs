//! Auditoría append-only: se escribe en la MISMA transacción que la mutación.

use axum::{Json, Router, extract::State, routing::get};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    identity::{
        CurrentUser,
        authz::{Visibility, today, visible_unit_ids},
    },
    platform::{
        error::{ApiError, FieldError},
        request::{ValidQuery, correlation_id},
        state::AppState,
    },
};

pub fn router() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

#[derive(Debug, Clone)]
pub struct AuditEntry {
    pub actor: Option<Uuid>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<Uuid>,
    pub scope_unit_id: Option<Uuid>,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub reason: Option<String>,
    pub correlation_id: String,
}

impl AuditEntry {
    /// Entrada con `correlation_id` de la petición en curso y sin before/after/reason.
    pub fn new(
        actor: Option<Uuid>,
        action: &str,
        entity_type: &str,
        entity_id: Option<Uuid>,
    ) -> Self {
        Self {
            actor,
            action: action.to_owned(),
            entity_type: entity_type.to_owned(),
            entity_id,
            scope_unit_id: None,
            before: None,
            after: None,
            reason: None,
            correlation_id: correlation_id(),
        }
    }
}

/// Inserta la entrada en la transacción dada; un rollback la descarta con la mutación.
/// Devuelve el id de la entrada.
pub async fn record(tx: &mut Transaction<'_, Postgres>, e: AuditEntry) -> Result<i64, ApiError> {
    let id = sqlx::query_scalar(
        "INSERT INTO audit_logs (actor_user_id, action, entity_type, entity_id, scope_unit_id,
                                 before, after, reason, correlation_id)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id",
    )
    .bind(e.actor)
    .bind(e.action)
    .bind(e.entity_type)
    .bind(e.entity_id)
    .bind(e.scope_unit_id)
    .bind(e.before)
    .bind(e.after)
    .bind(e.reason)
    .bind(e.correlation_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

#[derive(Deserialize)]
struct AuditQuery {
    entity_type: Option<String>,
    entity_id: Option<Uuid>,
    limit: Option<i64>,
    cursor: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct AuditItem {
    id: i64,
    #[serde(with = "time::serde::rfc3339")]
    occurred_at: OffsetDateTime,
    actor_user_id: Option<Uuid>,
    action: String,
    entity_type: String,
    entity_id: Option<Uuid>,
    scope_unit_id: Option<Uuid>,
    before: Option<Value>,
    after: Option<Value>,
    reason: Option<String>,
    correlation_id: String,
}

#[derive(Serialize)]
struct AuditPage {
    items: Vec<AuditItem>,
    next_cursor: Option<String>,
}

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;

/// GET /audit: entradas globales solo con `audit.read` global; con ámbito, las de
/// sus unidades visibles. Más recientes primero; cursor = id de la última entrada.
async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ValidQuery(q): ValidQuery<AuditQuery>,
) -> Result<Json<AuditPage>, ApiError> {
    let visibility = visible_unit_ids(
        &user,
        "audit.read",
        today(&state.pool, &state.config.timezone).await?,
        &state.pool,
    )
    .await?;
    if visibility.is_empty() {
        return Err(ApiError::forbidden());
    }
    let limit = q.limit.unwrap_or(DEFAULT_LIMIT);
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(bad_param("limit", "Debe estar entre 1 y 200."));
    }
    let cursor = match q.cursor.as_deref() {
        None => None,
        Some(c) => Some(
            c.parse::<i64>()
                .map_err(|_| bad_param("cursor", "Cursor no válido."))?,
        ),
    };
    let (all, units): (bool, Vec<Uuid>) = match visibility {
        Visibility::All => (true, Vec::new()),
        Visibility::Units(s) => (false, s.into_iter().collect()),
    };
    let mut items: Vec<AuditItem> = sqlx::query_as(
        "SELECT id, occurred_at, actor_user_id, action, entity_type, entity_id, scope_unit_id,
                before, after, reason, correlation_id
         FROM audit_logs
         WHERE ($1::text IS NULL OR entity_type = $1)
           AND ($2::uuid IS NULL OR entity_id = $2)
           AND ($3::bigint IS NULL OR id < $3)
           AND ($4::bool OR scope_unit_id = ANY($5::uuid[]))
         ORDER BY id DESC LIMIT $6",
    )
    .bind(q.entity_type)
    .bind(q.entity_id)
    .bind(cursor)
    .bind(all)
    .bind(units)
    .bind(limit + 1)
    .fetch_all(&state.pool)
    .await?;
    let next_cursor = if items.len() as i64 > limit {
        items.truncate(limit as usize);
        items.last().map(|i| i.id.to_string())
    } else {
        None
    };
    Ok(Json(AuditPage { items, next_cursor }))
}

fn bad_param(field: &str, message: &str) -> ApiError {
    ApiError::validation(
        "Parámetros de consulta no válidos.",
        vec![FieldError {
            field: field.into(),
            code: "invalid".into(),
            message: message.into(),
        }],
    )
}
