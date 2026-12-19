//! Identificadores tipados sobre [`Uuid`]; serde transparente (se serializan como UUID).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! typed_id {
    ($(#[$m:meta])* $name:ident) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub Uuid);

        impl $name {
            /// Envuelve un UUID existente.
            pub const fn from_uuid(u: Uuid) -> Self { Self(u) }
            /// UUID subyacente.
            pub const fn as_uuid(&self) -> Uuid { self.0 }
        }

        impl From<Uuid> for $name {
            fn from(u: Uuid) -> Self { Self(u) }
        }
        impl From<$name> for Uuid {
            fn from(i: $name) -> Uuid { i.0 }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

typed_id!(
    /// Unidad organizativa.
    UnitId
);
typed_id!(
    /// Equipo.
    TeamId
);
typed_id!(
    /// Empleado.
    EmployeeId
);
typed_id!(
    /// Usuario de la aplicación.
    UserId
);

impl UnitId {
    /// Nuevo identificador UUID v7 (ordenable por tiempo).
    pub fn new() -> Self {
        Self(Uuid::now_v7())
    }
}
impl Default for UnitId {
    fn default() -> Self {
        Self::new()
    }
}
macro_rules! impl_new {
    ($($n:ident),*) => {$(
        impl $n {
            /// Nuevo identificador UUID v7 (ordenable por tiempo).
            pub fn new() -> Self { Self(Uuid::now_v7()) }
        }
        impl Default for $n { fn default() -> Self { Self::new() } }
    )*};
}
impl_new!(TeamId, EmployeeId, UserId);

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn serde_is_transparent() {
        use serde::de::IntoDeserializer;
        let u = Uuid::from_u128(42);
        let de: serde::de::value::StrDeserializer<'_, serde::de::value::Error> =
            u.to_string().leak().into_deserializer();
        let id = UnitId::deserialize(de).unwrap();
        assert_eq!(id.as_uuid(), u);
        assert_eq!(id.to_string(), u.to_string());
    }

    #[test]
    fn types_are_distinct_and_roundtrip() {
        let u = Uuid::from_u128(7);
        assert_eq!(Uuid::from(EmployeeId::from(u)), u);
        assert_eq!(TeamId::from_uuid(u).as_uuid(), u);
        assert_ne!(UserId::new(), UserId::new());
    }
}
