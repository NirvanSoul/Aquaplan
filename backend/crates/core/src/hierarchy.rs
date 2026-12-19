//! Jerarquía organizativa **temporal**: cada unidad tiene, a lo largo del
//! tiempo, enlaces `unidad -> padre` con una vigencia `[from, to)`.
//!
//! Garantiza (BR-10) que ningún movimiento crea un ciclo en **ninguna** fecha
//! posterior a su entrada en vigor. La estructura solo cambia en las fechas
//! frontera (`from`/`to` de algún enlace), por lo que basta evaluar esas fechas.
//! Coste: O(B · profundidad · log k) con B fronteras; adecuado para ~1.000 unidades.

use std::collections::{BTreeSet, HashMap, HashSet};

use time::Date;

use crate::errors::DomainError;
use crate::ids::UnitId;
use crate::validity::DateRange;

/// Enlace temporal: durante `validity`, `unit` cuelga de `parent`
/// (`None` = unidad raíz).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub unit: UnitId,
    pub parent: Option<UnitId>,
    pub validity: DateRange,
}

/// Conjunto de enlaces temporales indexados por unidad (ordenados por inicio,
/// sin solapes por unidad).
#[derive(Debug, Clone, Default)]
pub struct Hierarchy {
    by_unit: HashMap<UnitId, Vec<Link>>,
}

impl Hierarchy {
    /// Construye la jerarquía. Error `OverlappingValidity` si una unidad tiene
    /// dos enlaces solapados. No comprueba ciclos preexistentes (ver
    /// [`Hierarchy::has_cycle_at`]).
    pub fn new(links: impl IntoIterator<Item = Link>) -> Result<Self, DomainError> {
        let mut by_unit: HashMap<UnitId, Vec<Link>> = HashMap::new();
        for l in links {
            by_unit.entry(l.unit).or_default().push(l);
        }
        for v in by_unit.values_mut() {
            v.sort_by_key(|l| l.validity.from());
            if v.windows(2).any(|w| w[0].validity.overlaps(&w[1].validity)) {
                return Err(DomainError::OverlappingValidity);
            }
        }
        Ok(Self { by_unit })
    }

    /// Todos los enlaces (orden no especificado entre unidades).
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.by_unit.values().flatten()
    }

    /// Padre de `unit` en `date`; `None` si es raíz o no tiene enlace vigente.
    pub fn parent_at(&self, unit: UnitId, date: Date) -> Option<UnitId> {
        let v = self.by_unit.get(&unit)?;
        let i = v.partition_point(|l| l.validity.from() <= date);
        let l = v.get(i.checked_sub(1)?)?;
        if l.validity.contains(date) {
            l.parent
        } else {
            None
        }
    }

    /// Ancestros de `unit` en `date`, del más cercano a la raíz. Se detiene si
    /// detecta un ciclo preexistente (no itera indefinidamente).
    pub fn ancestors_at(&self, unit: UnitId, date: Date) -> Vec<UnitId> {
        let mut out = Vec::new();
        let mut seen = HashSet::from([unit]);
        let mut cur = unit;
        while let Some(p) = self.parent_at(cur, date) {
            if !seen.insert(p) {
                break;
            }
            out.push(p);
            cur = p;
        }
        out
    }

    /// Subárbol de `root` en `date`, incluida la propia `root`.
    pub fn subtree_at(&self, root: UnitId, date: Date) -> HashSet<UnitId> {
        let mut children: HashMap<UnitId, Vec<UnitId>> = HashMap::new();
        for l in self.links() {
            if let (Some(p), true) = (l.parent, l.validity.contains(date)) {
                children.entry(p).or_default().push(l.unit);
            }
        }
        let mut out = HashSet::from([root]);
        let mut stack = vec![root];
        while let Some(u) = stack.pop() {
            for &c in children.get(&u).into_iter().flatten() {
                if out.insert(c) {
                    stack.push(c);
                }
            }
        }
        out
    }

    /// `true` si `unit` es `root` o descendiente de `root` en `date`.
    pub fn is_in_subtree_at(&self, root: UnitId, unit: UnitId, date: Date) -> bool {
        unit == root || self.ancestors_at(unit, date).contains(&root)
    }

    /// Fechas en que la estructura puede cambiar (inicios y fines de enlaces).
    pub fn boundary_dates(&self) -> BTreeSet<Date> {
        self.links()
            .flat_map(|l| [Some(l.validity.from()), l.validity.to()])
            .flatten()
            .collect()
    }

    /// `true` si existe algún ciclo en `date`.
    pub fn has_cycle_at(&self, date: Date) -> bool {
        self.by_unit.keys().any(|&u| {
            let mut seen = HashSet::from([u]);
            let mut cur = u;
            while let Some(p) = self.parent_at(cur, date) {
                if !seen.insert(p) {
                    return true;
                }
                cur = p;
            }
            false
        })
    }

    /// Comprueba que mover `unit` bajo `new_parent` (`None` = raíz) desde
    /// `effective_from` (abierto) no crea ciclos en ninguna fecha
    /// `>= effective_from`. Ver [`Hierarchy::with_move`] para la semántica.
    pub fn check_move(
        &self,
        unit: UnitId,
        new_parent: Option<UnitId>,
        effective_from: Date,
    ) -> Result<(), DomainError> {
        self.with_move(unit, new_parent, effective_from).map(|_| ())
    }

    /// Devuelve la jerarquía resultante de mover `unit` bajo `new_parent`
    /// desde `effective_from`. El nuevo enlace es `[effective_from, ∞)` y
    /// **sustituye** el enlace vigente en esa fecha: el que la cruza se cierra en
    /// ella y uno que empiece exactamente en ella se reemplaza (corrección del
    /// mismo día, auditada por la capa de servicio). Si la unidad tiene un enlace
    /// que empieza **después** de `effective_from` (movimiento programado), error
    /// `FutureChangeScheduled`: nunca se descarta en silencio. Error `HierarchyCycle` si
    /// en alguna fecha frontera `>= effective_from` el nuevo padre es la propia
    /// unidad o descendiente suya.
    pub fn with_move(
        &self,
        unit: UnitId,
        new_parent: Option<UnitId>,
        effective_from: Date,
    ) -> Result<Hierarchy, DomainError> {
        let next = self.apply_move(unit, new_parent, effective_from)?;
        if let Some(np) = new_parent {
            let err = DomainError::HierarchyCycle {
                unit,
                new_parent: np,
            };
            if np == unit {
                return Err(err);
            }
            let dates = next
                .boundary_dates()
                .into_iter()
                .filter(|&d| d > effective_from)
                .chain([effective_from]);
            for d in dates {
                if next.ancestors_at(np, d).contains(&unit) {
                    return Err(err);
                }
            }
        }
        Ok(next)
    }

    /// Aplica el movimiento sin comprobar ciclos.
    fn apply_move(
        &self,
        unit: UnitId,
        new_parent: Option<UnitId>,
        effective_from: Date,
    ) -> Result<Hierarchy, DomainError> {
        let mut next = self.clone();
        let v = next.by_unit.entry(unit).or_default();
        if let Some(future) = v.iter().find(|l| l.validity.from() > effective_from) {
            return Err(DomainError::FutureChangeScheduled {
                unit,
                scheduled_from: future.validity.from(),
            });
        }
        let mut kept = Vec::with_capacity(v.len() + 1);
        for l in v.iter() {
            if l.validity.from() >= effective_from {
                continue;
            }
            let mut l = *l;
            if l.validity.to().is_none_or(|t| t > effective_from) {
                l.validity = l.validity.close_at(effective_from)?;
            }
            kept.push(l);
        }
        kept.push(Link {
            unit,
            parent: new_parent,
            validity: DateRange::open_from(effective_from),
        });
        *v = kept;
        Ok(next)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn d(day: u32) -> Date {
        Date::from_calendar_date(2026, time::Month::January, 1).unwrap()
            + time::Duration::days(i64::from(day))
    }
    fn u(n: u128) -> UnitId {
        UnitId::from_uuid(uuid::Uuid::from_u128(n))
    }
    fn open(unit: u128, parent: Option<u128>, from: u32) -> Link {
        Link {
            unit: u(unit),
            parent: parent.map(u),
            validity: DateRange::open_from(d(from)),
        }
    }
    fn span(unit: u128, parent: Option<u128>, from: u32, to: u32) -> Link {
        Link {
            unit: u(unit),
            parent: parent.map(u),
            validity: DateRange::new(d(from), Some(d(to))).unwrap(),
        }
    }
    fn h(links: Vec<Link>) -> Hierarchy {
        Hierarchy::new(links).unwrap()
    }
    fn is_cycle(r: Result<(), DomainError>) -> bool {
        matches!(r, Err(DomainError::HierarchyCycle { .. }))
    }

    /// 1 raíz; 2 y 3 hijos de 1; 4 hijo de 2.
    fn base() -> Hierarchy {
        h(vec![
            open(1, None, 0),
            open(2, Some(1), 0),
            open(3, Some(1), 0),
            open(4, Some(2), 0),
        ])
    }

    #[test]
    fn new_rejects_overlap_for_same_unit() {
        let r = Hierarchy::new(vec![span(2, Some(1), 0, 10), open(2, Some(3), 5)]);
        assert_eq!(r.unwrap_err(), DomainError::OverlappingValidity);
    }

    #[test]
    fn new_accepts_adjacent_links() {
        assert!(Hierarchy::new(vec![span(2, Some(1), 0, 10), open(2, Some(3), 10)]).is_ok());
    }

    #[test]
    fn parent_at_respects_half_open_bounds() {
        let x = h(vec![span(2, Some(1), 5, 10), open(2, Some(3), 10)]);
        assert_eq!(x.parent_at(u(2), d(4)), None);
        assert_eq!(x.parent_at(u(2), d(5)), Some(u(1)));
        assert_eq!(x.parent_at(u(2), d(9)), Some(u(1)));
        assert_eq!(x.parent_at(u(2), d(10)), Some(u(3)));
        assert_eq!(x.parent_at(u(99), d(10)), None);
        assert_eq!(base().parent_at(u(1), d(3)), None);
    }

    #[test]
    fn ancestors_and_subtree() {
        let x = base();
        assert_eq!(x.ancestors_at(u(4), d(1)), vec![u(2), u(1)]);
        assert!(x.ancestors_at(u(1), d(1)).is_empty());
        let s = x.subtree_at(u(2), d(1));
        assert_eq!(s, HashSet::from([u(2), u(4)]));
        assert_eq!(x.subtree_at(u(1), d(1)).len(), 4);
        assert_eq!(x.subtree_at(u(4), d(1)), HashSet::from([u(4)]));
        assert!(x.is_in_subtree_at(u(1), u(4), d(1)));
        assert!(x.is_in_subtree_at(u(2), u(2), d(1)));
        assert!(!x.is_in_subtree_at(u(3), u(4), d(1)));
        // Antes de existir los enlaces, nadie cuelga de nadie.
        let y = h(vec![open(2, Some(1), 5)]);
        assert!(!y.is_in_subtree_at(u(1), u(2), d(4)));
        assert!(y.is_in_subtree_at(u(1), u(2), d(5)));
    }

    #[test]
    fn subtree_changes_over_time() {
        let x = h(vec![
            open(1, None, 0),
            span(2, Some(1), 0, 10),
            open(2, Some(3), 10),
            open(3, Some(1), 0),
        ]);
        assert!(x.subtree_at(u(1), d(9)).contains(&u(2)));
        assert!(x.is_in_subtree_at(u(3), u(2), d(10)));
        assert!(!x.is_in_subtree_at(u(3), u(2), d(9)));
    }

    #[test]
    fn self_parent_is_cycle() {
        assert!(is_cycle(base().check_move(u(2), Some(u(2)), d(0))));
    }

    #[test]
    fn direct_cycle() {
        // 1 -> bajo 2 (hijo suyo).
        assert!(is_cycle(base().check_move(u(1), Some(u(2)), d(1))));
    }

    #[test]
    fn indirect_cycle() {
        // 1 -> bajo 4 (nieto suyo).
        assert!(is_cycle(base().check_move(u(1), Some(u(4)), d(1))));
        assert!(is_cycle(base().check_move(u(2), Some(u(4)), d(1))));
    }

    #[test]
    fn valid_moves_accepted() {
        let x = base();
        assert!(x.check_move(u(4), Some(u(3)), d(1)).is_ok());
        assert!(x.check_move(u(2), Some(u(3)), d(1)).is_ok());
        assert!(x.check_move(u(2), None, d(1)).is_ok());
        // Unidad nueva sin enlaces previos.
        assert!(x.check_move(u(9), Some(u(4)), d(1)).is_ok());
    }

    #[test]
    fn cycle_only_in_the_future() {
        // 4 pasará bajo 1 -> 2... en el día 10, 1 se mueve (programado) bajo 3 y 3 bajo 4.
        // Hoy (día 0): 3 cuelga de 1. Programado: 4 se mueve bajo 3 desde día 20 (válido hoy).
        // Mover 3 bajo 4 desde día 0 no es cíclico hoy pero lo será el día 20.
        let x = h(vec![
            open(1, None, 0),
            open(3, Some(1), 0),
            span(4, Some(1), 0, 20),
            open(4, Some(3), 20),
        ]);
        // Hoy 3 y 4 son hermanos: mover 3 bajo 4 desde día 0 parece válido el día 0,
        // pero el día 20 4 cuelga de 3 -> ciclo.
        assert!(is_cycle(x.check_move(u(3), Some(u(4)), d(0))));
        // Si el movimiento entra en vigor tras la fecha, el nuevo enlace de 3
        // (día 25) también choca con 4 -> 3.
        assert!(is_cycle(x.check_move(u(3), Some(u(4)), d(25))));
    }

    #[test]
    fn scheduled_move_blocks_earlier_move_and_still_counts_for_cycles() {
        // 4 tiene un movimiento programado bajo 3 (día 20): un movimiento de 4
        // anterior se rechaza en vez de descartarlo, y mover 3 bajo 4 sigue
        // siendo cíclico a partir del día 20.
        let x = h(vec![
            open(1, None, 0),
            open(3, Some(1), 0),
            span(4, Some(1), 0, 20),
            open(4, Some(3), 20),
        ]);
        let err = x.with_move(u(4), Some(u(1)), d(5)).unwrap_err();
        assert_eq!(err.code(), "future_change_scheduled");
        assert_eq!(x.parent_at(u(4), d(30)), Some(u(3)));
        assert_eq!(
            x.check_move(u(3), Some(u(4)), d(6)).unwrap_err().code(),
            "hierarchy_cycle"
        );
    }

    #[test]
    fn move_under_former_descendant_is_allowed() {
        // 2 fue padre de 4 hasta el día 10; luego 4 pasó a 3. Mover 2 bajo 4 desde día 12 es válido.
        let x = h(vec![
            open(1, None, 0),
            open(2, Some(1), 0),
            open(3, Some(1), 0),
            span(4, Some(2), 0, 10),
            open(4, Some(3), 10),
        ]);
        assert!(x.check_move(u(2), Some(u(4)), d(12)).is_ok());
        // Pero en el día 5 4 aún cuelga de 2: ciclo si el movimiento rige desde antes.
        assert!(is_cycle(x.check_move(u(2), Some(u(4)), d(5))));
    }

    #[test]
    fn move_checks_dates_on_each_boundary_not_only_effective_from() {
        // El descendiente solo aparece tras una frontera intermedia (día 8 a 12).
        let x = h(vec![
            open(1, None, 0),
            open(2, Some(1), 0),
            open(5, Some(1), 0),
            span(6, Some(1), 0, 8),
            span(6, Some(2), 8, 12),
            open(6, Some(1), 12),
            open(7, Some(6), 0),
        ]);
        // Mover 2 bajo 7 desde día 0: el día 8..12 7 -> 6 -> 2 => ciclo.
        assert!(is_cycle(x.check_move(u(2), Some(u(7)), d(0))));
        // Desde día 12 ya no hay relación: permitido.
        assert!(x.check_move(u(2), Some(u(7)), d(12)).is_ok());
    }

    #[test]
    fn with_move_truncates_current_link() {
        let y = base().with_move(u(4), Some(u(3)), d(7)).unwrap();
        assert_eq!(y.parent_at(u(4), d(6)), Some(u(2)));
        assert_eq!(y.parent_at(u(4), d(7)), Some(u(3)));
        assert!(!y.has_cycle_at(d(7)));
    }

    #[test]
    fn with_move_rejects_when_future_change_is_scheduled() {
        let y = base().with_move(u(4), Some(u(3)), d(10)).unwrap();
        let err = y.with_move(u(4), Some(u(1)), d(5)).unwrap_err();
        assert_eq!(err.code(), "future_change_scheduled");
        // El movimiento programado sigue intacto.
        assert_eq!(y.parent_at(u(4), d(10)), Some(u(3)));
    }

    #[test]
    fn with_move_at_link_start_replaces_it() {
        let y = base().with_move(u(4), Some(u(3)), d(0)).unwrap();
        assert_eq!(y.parent_at(u(4), d(0)), Some(u(3)));
        assert_eq!(y.links().filter(|l| l.unit == u(4)).count(), 1);
    }

    #[test]
    fn has_cycle_detects_preexisting_and_ancestors_terminate() {
        let x = h(vec![open(1, Some(2), 0), open(2, Some(1), 0)]);
        assert!(x.has_cycle_at(d(0)));
        assert!(!x.has_cycle_at(d(0) - time::Duration::days(1)));
        assert_eq!(x.ancestors_at(u(1), d(0)), vec![u(2)]);
        let _ = x.subtree_at(u(1), d(0));
    }

    /// PRNG xorshift64* determinista (sin dependencias).
    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    #[test]
    fn property_accepted_moves_never_create_cycles() {
        const UNITS: u128 = 12;
        for seed in 1..=60u64 {
            let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let mut x = h((1..=UNITS).map(|n| open(n, None, 0)).collect());
            let (mut accepted, mut rejected) = (0, 0);
            for _ in 0..80 {
                let unit = u(1 + u128::from(rng.below(UNITS as u64)));
                let parent = if rng.below(8) == 0 {
                    None
                } else {
                    Some(u(1 + u128::from(rng.below(UNITS as u64))))
                };
                let from = d(rng.below(25) as u32);
                // Oráculo: aplicar sin comprobar y mirar ciclos en todas las fronteras.
                let naive = match x.apply_move(unit, parent, from) {
                    Ok(n) => n,
                    Err(e) => {
                        assert_eq!(e.code(), "future_change_scheduled");
                        let got = x.with_move(unit, parent, from).unwrap_err();
                        assert_eq!(got.code(), "future_change_scheduled");
                        continue;
                    }
                };
                let naive_cyclic = naive
                    .boundary_dates()
                    .iter()
                    .any(|&b| b >= from && naive.has_cycle_at(b));
                match x.with_move(unit, parent, from) {
                    Ok(next) => {
                        assert!(
                            !naive_cyclic,
                            "aceptado un movimiento cíclico (seed {seed})"
                        );
                        for b in next.boundary_dates() {
                            assert!(!next.has_cycle_at(b), "ciclo en {b} (seed {seed})");
                        }
                        x = next;
                        accepted += 1;
                    }
                    Err(e) => {
                        assert_eq!(e.code(), "hierarchy_cycle");
                        assert!(naive_cyclic, "rechazo sin ciclo real (seed {seed})");
                        rejected += 1;
                    }
                }
            }
            assert!(
                accepted > 0 && rejected > 0,
                "seed {seed}: {accepted}/{rejected}"
            );
        }
    }

    #[test]
    fn scales_to_a_thousand_units() {
        // Cadena ancha: unidad n cuelga de (n-1)/3 (árbol ternario).
        let links: Vec<Link> = (1..=1000u128)
            .map(|n| open(n, if n == 1 { None } else { Some((n - 2) / 3 + 1) }, 0))
            .collect();
        let x = h(links);
        assert_eq!(x.subtree_at(u(1), d(0)).len(), 1000);
        assert!(is_cycle(x.check_move(u(1), Some(u(1000)), d(0))));
        assert!(x.check_move(u(1000), Some(u(2)), d(0)).is_ok());
    }
}
