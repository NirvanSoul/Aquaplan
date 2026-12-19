use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("DEMO_AUTH=true solo se permite con APP_ENV=development (APP_ENV actual: {0})")]
    DemoOutsideDevelopment(String),
    #[error("variable obligatoria sin definir: {0}")]
    Missing(&'static str),
    #[error("valor no válido en {0}")]
    Invalid(&'static str),
}

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: String,
    pub demo_auth: bool,
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub static_dir: Option<PathBuf>,
    /// Zona horaria IANA para calcular "hoy" (`APP_TIMEZONE`). Se valida contra
    /// PostgreSQL al arrancar (`verify_timezone`).
    pub timezone: String,
}

/// Valor por defecto de demostración; no es una regla de negocio.
pub const DEFAULT_TIMEZONE: &str = "Europe/Madrid";

impl Config {
    /// Lee y valida la configuración desde variables de entorno.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Igual que `from_env` con una fuente inyectable (tests).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        // Sin valor por defecto: fallar cerrado. Un APP_ENV olvidado no debe
        // activar cookies sin `Secure` ni el modo demo.
        let app_env = get("APP_ENV")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::Missing("APP_ENV"))?;
        let demo_auth = match get("DEMO_AUTH").as_deref().map(str::trim) {
            None | Some("") | Some("false") | Some("0") => false,
            Some("true") | Some("1") => true,
            Some(_) => return Err(ConfigError::Invalid("DEMO_AUTH")),
        };
        let bind_addr = get("BIND_ADDR")
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "127.0.0.1:8080".to_owned())
            .parse()
            .map_err(|_| ConfigError::Invalid("BIND_ADDR"))?;
        let database_url = get("DATABASE_URL")
            .filter(|v| !v.trim().is_empty())
            .ok_or(ConfigError::Missing("DATABASE_URL"))?;
        let static_dir = get("STATIC_DIR")
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from);
        let timezone = get("APP_TIMEZONE")
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| DEFAULT_TIMEZONE.to_owned());
        let cfg = Self {
            app_env,
            demo_auth,
            bind_addr,
            database_url,
            static_dir,
            timezone,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// Negativa a arrancar con modo demo fuera de desarrollo.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.demo_auth && !self.is_development() {
            return Err(ConfigError::DemoOutsideDevelopment(self.app_env.clone()));
        }
        Ok(())
    }

    pub fn is_development(&self) -> bool {
        self.app_env == "development"
    }

    /// Cookie `Secure` salvo en desarrollo.
    pub fn secure_cookies(&self) -> bool {
        !self.is_development()
    }

    /// Configuración para tests de integración.
    pub fn for_tests(demo_auth: bool) -> Self {
        Self {
            app_env: "development".to_owned(),
            demo_auth,
            bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
            database_url: String::new(),
            static_dir: None,
            timezone: DEFAULT_TIMEZONE.to_owned(),
        }
    }

    /// Comprueba que PostgreSQL conoce la zona horaria configurada.
    pub async fn verify_timezone(&self, pool: &sqlx::PgPool) -> Result<(), ConfigError> {
        let known: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_timezone_names WHERE name = $1)")
                .bind(&self.timezone)
                .fetch_one(pool)
                .await
                .map_err(|_| ConfigError::Invalid("APP_TIMEZONE"))?;
        if known {
            Ok(())
        } else {
            Err(ConfigError::Invalid("APP_TIMEZONE"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(env: &[(&str, &str)]) -> Result<Config, ConfigError> {
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        Config::from_lookup(|k| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()))
    }

    #[test]
    fn defaults() {
        let c =
            cfg(&[("DATABASE_URL", "postgres://x"), ("APP_ENV", "development")]).expect("config");
        assert_eq!(c.bind_addr.to_string(), "127.0.0.1:8080");
        assert!(!c.demo_auth && c.is_development());
    }

    #[test]
    fn timezone_defaults_and_overrides() {
        let base = [("DATABASE_URL", "postgres://x"), ("APP_ENV", "development")];
        assert_eq!(cfg(&base).expect("config").timezone, "Europe/Madrid");
        let c = cfg(&[base[0], base[1], ("APP_TIMEZONE", "UTC")]).expect("config");
        assert_eq!(c.timezone, "UTC");
    }

    #[test]
    fn missing_app_env_is_refused() {
        let e = cfg(&[("DATABASE_URL", "postgres://x")]);
        assert!(matches!(e, Err(ConfigError::Missing("APP_ENV"))));
    }

    #[test]
    fn demo_outside_development_is_refused() {
        let e = cfg(&[
            ("DATABASE_URL", "postgres://x"),
            ("DEMO_AUTH", "true"),
            ("APP_ENV", "production"),
        ]);
        assert!(matches!(e, Err(ConfigError::DemoOutsideDevelopment(_))));
        assert!(
            cfg(&[
                ("DATABASE_URL", "postgres://x"),
                ("DEMO_AUTH", "true"),
                ("APP_ENV", "development")
            ])
            .is_ok()
        );
    }

    #[test]
    fn missing_database_url() {
        assert_eq!(
            cfg(&[("APP_ENV", "development")]).expect_err("falta"),
            ConfigError::Missing("DATABASE_URL")
        );
    }
}
