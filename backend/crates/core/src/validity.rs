//! Vigencias temporales como rangos de fechas semiabiertos `[from, to)`.
//!
//! Mapean al tipo `daterange` de PostgreSQL (límite inferior inclusivo,
//! superior exclusivo; `to = None` equivale a límite superior infinito),
//! que permite `EXCLUDE USING gist` para impedir solapes en BD.

use serde::{Deserialize, Serialize};
use time::Date;

use crate::errors::DomainError;

/// Rango semiabierto `[from, to)`; `to = None` significa abierto (sin fin).
/// Invariante: si `to` existe, `from < to` (nunca vacío).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct DateRange {
    from: Date,
    to: Option<Date>,
}

#[derive(Deserialize)]
struct RawRange {
    from: Date,
    to: Option<Date>,
}

impl<'de> Deserialize<'de> for DateRange {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = RawRange::deserialize(d)?;
        DateRange::new(r.from, r.to).map_err(serde::de::Error::custom)
    }
}

impl DateRange {
    /// Crea un rango validado: `from < to` si `to` existe.
    pub fn new(from: Date, to: Option<Date>) -> Result<Self, DomainError> {
        match to {
            Some(t) if from >= t => Err(DomainError::InvalidRange { from, to: t }),
            _ => Ok(Self { from, to }),
        }
    }

    /// Rango abierto `[from, ∞)`.
    pub fn open_from(from: Date) -> Self {
        Self { from, to: None }
    }

    /// Inicio inclusivo.
    pub fn from(&self) -> Date {
        self.from
    }

    /// Fin exclusivo (`None` = abierto).
    pub fn to(&self) -> Option<Date> {
        self.to
    }

    /// `true` si el rango no tiene fin.
    pub fn is_open(&self) -> bool {
        self.to.is_none()
    }

    /// `true` si `date` está en `[from, to)`.
    pub fn contains(&self, date: Date) -> bool {
        date >= self.from && self.to.is_none_or(|t| date < t)
    }

    /// `true` si comparten al menos un día. Rangos adyacentes no solapan.
    pub fn overlaps(&self, other: &DateRange) -> bool {
        self.intersection(other).is_some()
    }

    /// Intersección, o `None` si es vacía.
    pub fn intersection(&self, other: &DateRange) -> Option<DateRange> {
        let from = self.from.max(other.from);
        let to = match (self.to, other.to) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        DateRange::new(from, to).ok()
    }

    /// Cierra el rango en `date` (fin exclusivo). Error si `date <= from`.
    /// Si ya tenía fin, solo se permite acortarlo: `date` debe ser `<= to`
    /// actual; en otro caso `InvalidCloseDate`.
    pub fn close_at(&self, date: Date) -> Result<DateRange, DomainError> {
        let beyond_end = self.to.is_some_and(|t| date > t);
        if date <= self.from || beyond_end {
            return Err(DomainError::InvalidCloseDate {
                from: self.from,
                close: date,
            });
        }
        Ok(Self {
            from: self.from,
            to: Some(date),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn d(day: u32) -> Date {
        Date::from_calendar_date(2026, time::Month::January, u8::try_from(day).unwrap()).unwrap()
    }
    fn r(a: u32, b: u32) -> DateRange {
        DateRange::new(d(a), Some(d(b))).unwrap()
    }
    fn open(a: u32) -> DateRange {
        DateRange::open_from(d(a))
    }

    #[test]
    fn new_rejects_empty_and_inverted() {
        assert!(matches!(
            DateRange::new(d(5), Some(d(5))),
            Err(DomainError::InvalidRange { .. })
        ));
        assert!(DateRange::new(d(6), Some(d(5))).is_err());
        assert!(DateRange::new(d(5), Some(d(6))).is_ok());
        assert!(DateRange::new(d(5), None).is_ok());
    }

    #[test]
    fn contains_is_half_open() {
        let x = r(5, 10);
        assert!(!x.contains(d(4)));
        assert!(x.contains(d(5)));
        assert!(x.contains(d(9)));
        assert!(!x.contains(d(10)));
    }

    #[test]
    fn contains_open_range() {
        let x = open(5);
        assert!(!x.contains(d(4)));
        assert!(x.contains(d(5)));
        assert!(x.contains(Date::from_calendar_date(9999, time::Month::January, 1).unwrap()));
        assert!(x.is_open());
    }

    #[test]
    fn adjacent_ranges_do_not_overlap() {
        assert!(!r(1, 5).overlaps(&r(5, 9)));
        assert!(!r(5, 9).overlaps(&r(1, 5)));
        assert!(!r(1, 5).overlaps(&open(5)));
        assert!(!open(5).overlaps(&r(1, 5)));
    }

    #[test]
    fn overlapping_cases() {
        assert!(r(1, 6).overlaps(&r(5, 9)));
        assert!(r(1, 10).overlaps(&r(3, 4)));
        assert!(r(3, 4).overlaps(&r(1, 10)));
        assert!(r(1, 6).overlaps(&r(1, 6)));
        assert!(open(1).overlaps(&open(28)));
        assert!(open(1).overlaps(&r(20, 21)));
        assert!(r(20, 21).overlaps(&open(1)));
        assert!(!r(1, 3).overlaps(&open(7)));
    }

    #[test]
    fn intersection_values() {
        assert_eq!(r(1, 6).intersection(&r(4, 9)), Some(r(4, 6)));
        assert_eq!(open(3).intersection(&r(1, 9)), Some(r(3, 9)));
        assert_eq!(open(3).intersection(&open(5)), Some(open(5)));
        assert_eq!(r(1, 5).intersection(&r(5, 9)), None);
        assert_eq!(r(1, 3).intersection(&open(7)), None);
    }

    #[test]
    fn close_at_rules() {
        assert_eq!(open(5).close_at(d(8)).unwrap(), r(5, 8));
        assert!(matches!(
            open(5).close_at(d(5)),
            Err(DomainError::InvalidCloseDate { .. })
        ));
        assert!(open(5).close_at(d(4)).is_err());
        assert_eq!(r(5, 10).close_at(d(7)).unwrap(), r(5, 7));
        assert_eq!(r(5, 10).close_at(d(10)).unwrap(), r(5, 10));
        assert!(r(5, 10).close_at(d(11)).is_err());
    }
}
