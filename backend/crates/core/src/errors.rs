//! Errores de dominio. El servidor mapea [`DomainError::code`] al JSON de error.

use thiserror::Error;
use time::Date;

use crate::ids::UnitId;

/// Error de reglas de dominio puro.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    /// Rango con `from >= to`.
    #[error("rango inválido: {from} no es anterior a {to}")]
    InvalidRange { from: Date, to: Date },
    /// Fecha de cierre no posterior al inicio de la vigencia.
    #[error("fecha de cierre {close} no posterior al inicio {from}")]
    InvalidCloseDate { from: Date, close: Date },
    /// Dos vigencias de la misma entidad se solapan.
    #[error("vigencias solapadas para la misma entidad")]
    OverlappingValidity,
    /// El movimiento crearía un ciclo en la jerarquía.
    #[error("el movimiento de {unit} bajo {new_parent} crea un ciclo jerárquico")]
    HierarchyCycle { unit: UnitId, new_parent: UnitId },
    /// La unidad ya tiene un cambio de jerarquía programado después de la
    /// fecha efectiva; no se descarta en silencio (trazabilidad).
    #[error(
        "{unit} tiene un cambio programado desde {scheduled_from}, posterior a la fecha efectiva"
    )]
    FutureChangeScheduled { unit: UnitId, scheduled_from: Date },
}

impl DomainError {
    /// Código estable en snake_case para la API.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRange { .. } => "invalid_range",
            Self::InvalidCloseDate { .. } => "invalid_close_date",
            Self::OverlappingValidity => "overlapping_validity",
            Self::HierarchyCycle { .. } => "hierarchy_cycle",
            Self::FutureChangeScheduled { .. } => "future_change_scheduled",
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_stable() {
        let d = Date::from_calendar_date(2026, time::Month::January, 1).unwrap();
        let u = UnitId::new();
        assert_eq!(
            DomainError::InvalidRange { from: d, to: d }.code(),
            "invalid_range"
        );
        assert_eq!(
            DomainError::InvalidCloseDate { from: d, close: d }.code(),
            "invalid_close_date"
        );
        assert_eq!(
            DomainError::OverlappingValidity.code(),
            "overlapping_validity"
        );
        assert_eq!(
            DomainError::HierarchyCycle {
                unit: u,
                new_parent: u
            }
            .code(),
            "hierarchy_cycle"
        );
    }
}
