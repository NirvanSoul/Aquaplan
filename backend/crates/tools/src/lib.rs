//! Utilidades de desarrollo de AquaPlan: migraciones y fixtures sintéticos.

pub mod seed;

use sqlx::PgPool;
use sqlx::migrate::Migrator;

/// Migraciones embebidas en el binario.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// Aplica las migraciones pendientes.
pub async fn migrate(pool: &PgPool) -> anyhow::Result<()> {
    MIGRATOR.run(pool).await?;
    Ok(())
}
