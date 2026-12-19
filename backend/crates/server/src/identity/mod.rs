//! Identidad: sesiones demo, CSRF y autorización por ámbito.
pub mod authz;
pub mod csrf;
pub mod handlers;
pub mod session;

pub use session::CurrentUser;

use axum::{
    Router,
    routing::{get, post},
};

use crate::platform::state::AppState;

/// `/auth/*` y `/me`. Las rutas demo solo existen con `demo = true`.
pub fn router(demo: bool) -> Router<AppState> {
    let mut r = Router::new()
        .route("/auth/logout", post(handlers::logout))
        .route("/me", get(handlers::me));
    if demo {
        r = r
            .route("/auth/demo-users", get(handlers::demo_users))
            .route("/auth/demo-login", post(handlers::demo_login));
    }
    r
}
