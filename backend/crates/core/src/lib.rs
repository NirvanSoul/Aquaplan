//! Dominio puro de AquaPlan (ADR-021). Sin E/S ni dependencias de BD/HTTP.
//!
//! Módulos: [`ids`] (identificadores tipados), [`validity`] (vigencias
//! semiabiertas), [`hierarchy`] (jerarquía temporal sin ciclos) y
//! [`errors`] (errores de dominio con código estable).

pub mod errors;
pub mod hierarchy;
pub mod ids;
pub mod schedule;
pub mod validity;

pub use errors::DomainError;
pub use hierarchy::{Hierarchy, Link};
pub use ids::{EmployeeId, TeamId, UnitId, UserId};
pub use validity::DateRange;
