//! Dominio de horarios (Sprint 2, ADR-028/029). Puro: sin E/S ni BD.
//!
//! Todas las horas son **hora local de pared** en minutos desde 00:00
//! ([`LocalMinute`]); un turno no cruza medianoche. Ninguna regla numérica de
//! AquaService vive aquí: perfiles, catálogo y horarios de apertura llegan
//! como datos de entrada. Según ADR-033, además de la integridad son errores
//! bloqueantes la comparación de minutos retribuidos y de almuerzo con el
//! perfil, el almuerzo partido, y la actividad con capacidad fuera de apertura
//! o en día cerrado. Solo `no_work_profile` es aviso. El descanso no se valida:
//! cuenta según el `is_paid` de su actividad.

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use time::{Date, Time};
use uuid::Uuid;

use crate::hierarchy::Hierarchy;
use crate::ids::UnitId;
use crate::validity::DateRange;

/// Minutos en un día; `24:00` solo es válido como fin de rango.
pub const MINUTES_PER_DAY: u16 = 1440;

/// Catálogo de actividades indexado por id.
pub type Catalog = HashMap<Uuid, ActivityInfo>;

/// Error de entrada del módulo (conversión de horas, parámetros de cobertura).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScheduleError {
    /// Texto que no es `HH:MM` estricto (sin segundos), o hora fuera de rango.
    #[error("hora local inválida: {0:?} (formato HH:MM, sin segundos)")]
    InvalidLocalTime(String),
    /// `block_minutes` es 0 o no divide la ventana `to - from`.
    #[error("el tamaño de bloque {block} no divide la ventana de {window} minutos")]
    InvalidBlock { block: u16, window: u16 },
    /// Ventana `from..to` vacía o invertida.
    #[error("ventana de cobertura inválida")]
    InvalidWindow,
}

impl ScheduleError {
    /// Código estable en snake_case.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidLocalTime(_) => "invalid_local_time",
            Self::InvalidBlock { .. } => "invalid_block",
            Self::InvalidWindow => "invalid_window",
        }
    }
}

/// Minutos desde las 00:00 locales, `0..=1440`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalMinute(u16);

impl LocalMinute {
    /// `None` si `m > 1440`.
    pub const fn new(m: u16) -> Option<Self> {
        if m <= MINUTES_PER_DAY {
            Some(Self(m))
        } else {
            None
        }
    }

    /// Minutos desde medianoche.
    pub const fn minutes(self) -> u16 {
        self.0
    }

    /// Desde [`Time`]; `None` si tiene segundos o fracciones (prohibidos).
    pub fn from_time(t: Time) -> Option<Self> {
        if t.second() != 0 || t.nanosecond() != 0 {
            return None;
        }
        Some(Self(u16::from(t.hour()) * 60 + u16::from(t.minute())))
    }

    /// A [`Time`]; `None` para `24:00` (no representable).
    pub fn to_time(self) -> Option<Time> {
        if self.0 >= MINUTES_PER_DAY {
            return None;
        }
        Time::from_hms((self.0 / 60) as u8, (self.0 % 60) as u8, 0).ok()
    }

    /// Parsea `HH:MM` estricto (2+2 dígitos); acepta `24:00`; rechaza segundos.
    pub fn parse(s: &str) -> Result<Self, ScheduleError> {
        let err = || ScheduleError::InvalidLocalTime(s.to_owned());
        let b = s.as_bytes();
        if b.len() != 5 || b[2] != b':' {
            return Err(err());
        }
        let digit = |c: u8| c.is_ascii_digit().then(|| u16::from(c - b'0'));
        let (Some(h1), Some(h2), Some(m1), Some(m2)) =
            (digit(b[0]), digit(b[1]), digit(b[3]), digit(b[4]))
        else {
            return Err(err());
        };
        let (h, m) = (h1 * 10 + h2, m1 * 10 + m2);
        if m > 59 || h > 24 {
            return Err(err());
        }
        Self::new(h * 60 + m).ok_or_else(err)
    }
}

impl fmt::Display for LocalMinute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl Serialize for LocalMinute {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for LocalMinute {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        LocalMinute::parse(&s).map_err(serde::de::Error::custom)
    }
}

/// Rango horario semiabierto `[start, end)`. Los campos son públicos para
/// poder **reportar** `invalid_time_range` con la entrada tal cual llegó;
/// usa [`TimeRange::new`] cuando se exija validez.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TimeRange {
    pub start: LocalMinute,
    pub end: LocalMinute,
}

impl TimeRange {
    /// `None` si `end <= start`.
    pub fn new(start: LocalMinute, end: LocalMinute) -> Option<Self> {
        (end > start).then_some(Self { start, end })
    }

    /// `end > start`.
    pub fn is_valid(&self) -> bool {
        self.end > self.start
    }

    /// Duración en minutos (0 si es inválido).
    pub fn minutes(&self) -> u16 {
        self.end.0.saturating_sub(self.start.0)
    }

    /// Comparten al menos un minuto (adyacentes no solapan).
    pub fn overlaps(&self, other: &TimeRange) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// `other` está contenido en `self`.
    pub fn contains_range(&self, other: &TimeRange) -> bool {
        other.start >= self.start && other.end <= self.end
    }
}

/// Tipo semántico de actividad (BR-09); códigos iguales a la columna `kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    Work,
    Break,
    Meal,
    Training,
    Meeting,
    Other,
}

/// Entrada de catálogo relevante para validar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityInfo {
    pub id: Uuid,
    pub kind: ActivityKind,
    pub is_paid: bool,
    pub counts_toward_capacity: bool,
    pub active: bool,
}

/// Perfil de jornada (datos de entrada; nunca constantes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkProfile {
    pub paid_minutes: u32,
    pub meal_minutes: u32,
    pub break_minutes: u32,
}

/// Actividad colocada dentro de un turno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityInput {
    pub activity_id: Uuid,
    pub range: TimeRange,
}

/// Turno a validar. `id = None` para turnos aún no guardados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShiftInput {
    pub id: Option<Uuid>,
    pub employee_id: Uuid,
    pub work_date: Date,
    pub range: TimeRange,
    pub activities: Vec<ActivityInput>,
}

/// Horario de apertura de un día.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Opening {
    Closed,
    Open {
        start: LocalMinute,
        end: LocalMinute,
    },
}

impl Opening {
    /// Apertura válida; `Closed` si el rango no es válido.
    pub fn open(range: TimeRange) -> Self {
        if range.is_valid() {
            Self::Open {
                start: range.start,
                end: range.end,
            }
        } else {
            Self::Closed
        }
    }

    /// Rango abierto, si lo hay.
    pub fn range(&self) -> Option<TimeRange> {
        match *self {
            Self::Closed => None,
            Self::Open { start, end } => Some(TimeRange { start, end }),
        }
    }
}

/// Horario semanal con vigencia `[valid_from, valid_to)` (ambos opcionales).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarHours {
    /// ISO: 1 = lunes … 7 = domingo.
    pub weekday: u8,
    pub opens: LocalMinute,
    pub closes: LocalMinute,
    pub valid_from: Option<Date>,
    pub valid_to: Option<Date>,
}

impl CalendarHours {
    fn valid_on(&self, date: Date) -> bool {
        self.valid_from.is_none_or(|f| date >= f) && self.valid_to.is_none_or(|t| date < t)
    }
}

/// Excepción de un día concreto: sustituye al horario semanal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarException {
    pub on_date: Date,
    pub opening: Opening,
}

/// Calendario con su zona IANA (resuelta por la BD, ADR-027).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Calendar {
    pub id: Uuid,
    pub timezone: String,
    pub hours: Vec<CalendarHours>,
    pub exceptions: Vec<CalendarException>,
}

/// Asignación de calendario a una unidad con vigencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitCalendar {
    pub unit: UnitId,
    pub calendar_id: Uuid,
    pub validity: DateRange,
}

/// Severidad de un hallazgo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

/// Códigos estables de hallazgo (snake_case en la API).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingCode {
    // Errores (bloquean guardar).
    InvalidTimeRange,
    ActivityOutsideShift,
    ActivityOverlap,
    ShiftOverlap,
    InactiveCatalogItem,
    UnknownActivity,
    /// Lo emite la capa de aplicación (necesita jerarquía/pertenencias).
    EmployeeNotInUnit,
    /// Lo emite la capa de aplicación (necesita el periodo de la versión).
    DateOutsidePeriod,
    /// Almuerzo en más de un bloque no contiguo (ADR-033).
    MealSplit,
    /// Minutos retribuidos distintos del perfil (ADR-033).
    PaidMinutesMismatch,
    /// Minutos totales de almuerzo distintos del perfil (ADR-033).
    MealMinutesMismatch,
    /// Actividad con capacidad fuera del horario de apertura (ADR-033).
    OutsideOpeningHours,
    /// Turno en día cerrado (ADR-033).
    ClosedDay,
    // Aviso.
    NoWorkProfile,
}

impl FindingCode {
    /// Código snake_case idéntico al de serde.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidTimeRange => "invalid_time_range",
            Self::ActivityOutsideShift => "activity_outside_shift",
            Self::ActivityOverlap => "activity_overlap",
            Self::ShiftOverlap => "shift_overlap",
            Self::InactiveCatalogItem => "inactive_catalog_item",
            Self::UnknownActivity => "unknown_activity",
            Self::EmployeeNotInUnit => "employee_not_in_unit",
            Self::DateOutsidePeriod => "date_outside_period",
            Self::PaidMinutesMismatch => "paid_minutes_mismatch",
            Self::MealMinutesMismatch => "meal_minutes_mismatch",
            Self::MealSplit => "meal_split",
            Self::NoWorkProfile => "no_work_profile",
            Self::OutsideOpeningHours => "outside_opening_hours",
            Self::ClosedDay => "closed_day",
        }
    }

    /// Severidad fija del código.
    pub fn severity(&self) -> Severity {
        match self {
            Self::NoWorkProfile => Severity::Warning,
            _ => Severity::Error,
        }
    }
}

/// Hallazgo de validación.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub code: FindingCode,
    pub severity: Severity,
    /// Mensaje en español, apto para mostrar.
    pub message: String,
    pub shift_id: Option<Uuid>,
    pub employee_id: Option<Uuid>,
    pub work_date: Option<Date>,
    /// Campo afectado, p. ej. `range` o `activities[2]`.
    pub field: Option<String>,
}

impl Finding {
    fn new(code: FindingCode, shift: &ShiftInput, field: Option<String>, message: String) -> Self {
        Self {
            code,
            severity: code.severity(),
            message,
            shift_id: shift.id,
            employee_id: Some(shift.employee_id),
            work_date: Some(shift.work_date),
            field,
        }
    }

    /// `true` si bloquea guardar.
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

// ---------------------------------------------------------------- resúmenes

fn clipped_minutes(a: &ActivityInput, shift: &TimeRange) -> u32 {
    if !a.range.is_valid() || !shift.is_valid() {
        return 0;
    }
    let s = a.range.start.max(shift.start);
    let e = a.range.end.min(shift.end);
    u32::from(e.0.saturating_sub(s.0))
}

/// Minutos de reloj del turno (0 si el rango es inválido).
pub fn shift_minutes(shift: &ShiftInput) -> u32 {
    u32::from(shift.range.minutes())
}

/// Minutos de actividades **conocidas** de un `kind`, recortadas al turno.
pub fn minutes_of_kind(shift: &ShiftInput, catalog: &Catalog, kind: ActivityKind) -> u32 {
    shift
        .activities
        .iter()
        .filter(|a| catalog.get(&a.activity_id).is_some_and(|i| i.kind == kind))
        .map(|a| clipped_minutes(a, &shift.range))
        .sum()
}

/// Minutos de actividades conocidas con `is_paid = false`, recortadas al turno.
pub fn unpaid_minutes(shift: &ShiftInput, catalog: &Catalog) -> u32 {
    shift
        .activities
        .iter()
        .filter(|a| catalog.get(&a.activity_id).is_some_and(|i| !i.is_paid))
        .map(|a| clipped_minutes(a, &shift.range))
        .sum()
}

/// Minutos retribuidos = duración − actividades no retribuidas. El tiempo sin
/// actividad cuenta como retribuido (trabajo sin especificar).
pub fn paid_minutes(shift: &ShiftInput, catalog: &Catalog) -> u32 {
    shift_minutes(shift).saturating_sub(unpaid_minutes(shift, catalog))
}

/// Minutos de actividades que cuentan para capacidad.
pub fn capacity_minutes(shift: &ShiftInput, catalog: &Catalog) -> u32 {
    shift
        .activities
        .iter()
        .filter(|a| {
            catalog
                .get(&a.activity_id)
                .is_some_and(|i| i.counts_toward_capacity)
        })
        .map(|a| clipped_minutes(a, &shift.range))
        .sum()
}

/// Trabajo retribuido sin capacidad: retribuido − minutos con capacidad
/// retribuida (el tiempo sin actividad es "trabajo sin especificar").
pub fn uncovered_paid_minutes(shift: &ShiftInput, catalog: &Catalog) -> u32 {
    let paid_capacity: u32 = shift
        .activities
        .iter()
        .filter(|a| {
            catalog
                .get(&a.activity_id)
                .is_some_and(|i| i.counts_toward_capacity && i.is_paid)
        })
        .map(|a| clipped_minutes(a, &shift.range))
        .sum();
    paid_minutes(shift, catalog).saturating_sub(paid_capacity)
}

// --------------------------------------------------------------- validación

/// Valida un turno (ADR-033: perfil, almuerzo y apertura son errores).
/// `profile = None` produce `no_work_profile`; `opening = None` omite los
/// avisos de horario. Un turno con rango inválido solo reporta ese error.
pub fn validate_shift(
    shift: &ShiftInput,
    catalog: &Catalog,
    profile: Option<&WorkProfile>,
    opening: Option<Opening>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    if !shift.range.is_valid() {
        out.push(Finding::new(
            FindingCode::InvalidTimeRange,
            shift,
            Some("range".into()),
            format!(
                "El turno debe terminar después de empezar ({}–{}).",
                shift.range.start, shift.range.end
            ),
        ));
        return out;
    }

    // Integridad de actividades.
    let mut valid: Vec<(usize, &ActivityInput)> = Vec::with_capacity(shift.activities.len());
    for (i, a) in shift.activities.iter().enumerate() {
        let field = Some(format!("activities[{i}]"));
        if !a.range.is_valid() {
            out.push(Finding::new(
                FindingCode::InvalidTimeRange,
                shift,
                field,
                format!(
                    "La actividad {} debe terminar después de empezar ({}–{}).",
                    i + 1,
                    a.range.start,
                    a.range.end
                ),
            ));
            continue;
        }
        valid.push((i, a));
        match catalog.get(&a.activity_id) {
            None => out.push(Finding::new(
                FindingCode::UnknownActivity,
                shift,
                field.clone(),
                format!("La actividad {} no existe en el catálogo.", i + 1),
            )),
            Some(info) if !info.active => out.push(Finding::new(
                FindingCode::InactiveCatalogItem,
                shift,
                field.clone(),
                format!(
                    "La actividad {} está desactivada en el catálogo y no puede asignarse.",
                    i + 1
                ),
            )),
            Some(_) => {}
        }
        if !shift.range.contains_range(&a.range) {
            out.push(Finding::new(
                FindingCode::ActivityOutsideShift,
                shift,
                field,
                format!(
                    "La actividad {} ({}–{}) queda fuera del turno ({}–{}).",
                    i + 1,
                    a.range.start,
                    a.range.end,
                    shift.range.start,
                    shift.range.end
                ),
            ));
        }
    }
    valid.sort_by_key(|(i, a)| (a.range.start, a.range.end, *i));
    let mut prev: Option<(usize, LocalMinute)> = None; // (índice del que alcanza el máximo fin, fin)
    for (i, a) in &valid {
        if let Some((pi, pend)) = prev
            && a.range.start < pend
        {
            out.push(Finding::new(
                FindingCode::ActivityOverlap,
                shift,
                Some(format!("activities[{i}]")),
                format!(
                    "La actividad {} se solapa con la actividad {}.",
                    i + 1,
                    pi + 1
                ),
            ));
        }
        if prev.is_none_or(|(_, pend)| a.range.end > pend) {
            prev = Some((*i, a.range.end));
        }
    }

    // Almuerzo en un único bloque (bloques contiguos cuentan como uno).
    let mut meals: Vec<TimeRange> = valid
        .iter()
        .filter(|(_, a)| {
            catalog
                .get(&a.activity_id)
                .is_some_and(|i| i.kind == ActivityKind::Meal)
        })
        .map(|(_, a)| a.range)
        .collect();
    meals.sort_by_key(|m| (m.start, m.end));
    let mut blocks = 0usize;
    let mut meal_end: Option<LocalMinute> = None;
    for mr in &meals {
        if meal_end.is_none_or(|e| mr.start > e) {
            blocks += 1;
        }
        if meal_end.is_none_or(|e| mr.end > e) {
            meal_end = Some(mr.end);
        }
    }
    if blocks > 1 {
        out.push(Finding::new(
            FindingCode::MealSplit,
            shift,
            None,
            format!(
                "El almuerzo debe ser un único bloque; el turno tiene {blocks} bloques separados."
            ),
        ));
    }

    // Comparación con el perfil (los importes salen del perfil, nunca de constantes).
    match profile {
        None => out.push(Finding::new(
            FindingCode::NoWorkProfile,
            shift,
            None,
            "El empleado no tiene perfil de jornada vigente; no se puede comparar la jornada."
                .into(),
        )),
        Some(p) => {
            let checks = [
                (
                    FindingCode::PaidMinutesMismatch,
                    "minutos retribuidos",
                    paid_minutes(shift, catalog),
                    p.paid_minutes,
                ),
                (
                    FindingCode::MealMinutesMismatch,
                    "minutos de almuerzo",
                    minutes_of_kind(shift, catalog, ActivityKind::Meal),
                    p.meal_minutes,
                ),
            ];
            for (code, label, actual, expected) in checks {
                if actual != expected {
                    out.push(Finding::new(
                        code,
                        shift,
                        None,
                        format!("El turno tiene {actual} {label}; el perfil indica {expected}."),
                    ));
                }
            }
        }
    }

    // Errores frente al horario de apertura.
    match opening {
        Some(Opening::Closed) => out.push(Finding::new(
            FindingCode::ClosedDay,
            shift,
            None,
            "El calendario marca este día como cerrado.".into(),
        )),
        Some(Opening::Open { start, end }) => {
            for (i, a) in &valid {
                let capacity = catalog
                    .get(&a.activity_id)
                    .is_some_and(|x| x.counts_toward_capacity);
                if capacity && (a.range.start < start || a.range.end > end) {
                    out.push(Finding::new(
                        FindingCode::OutsideOpeningHours,
                        shift,
                        Some(format!("activities[{i}]")),
                        format!(
                            "La actividad {} con capacidad ({}–{}) queda fuera del horario de apertura ({}–{}).",
                            i + 1, a.range.start, a.range.end, start, end
                        ),
                    ));
                }
            }
        }
        None => {}
    }
    out
}

/// Valida solapes entre turnos del mismo empleado y fecha (semiabierto: los
/// adyacentes no solapan). Se informa en el turno posterior (por inicio) con
/// código `shift_overlap`. Orden estable: empleado, fecha, inicio, código.
/// Los turnos de rango inválido se ignoran (los reporta `validate_shift`).
pub fn validate_version(shifts: &[ShiftInput]) -> Vec<Finding> {
    let mut idx: Vec<usize> = (0..shifts.len())
        .filter(|&i| shifts[i].range.is_valid())
        .collect();
    idx.sort_by_key(|&i| {
        let s = &shifts[i];
        (s.employee_id, s.work_date, s.range.start, s.range.end, s.id)
    });
    let mut out = Vec::new();
    let mut group: Option<(Uuid, Date)> = None;
    let mut max_end = LocalMinute(0);
    let mut max_idx = 0usize;
    for &i in &idx {
        let s = &shifts[i];
        let key = (s.employee_id, s.work_date);
        if group != Some(key) {
            group = Some(key);
            max_end = s.range.end;
            max_idx = i;
            continue;
        }
        if s.range.start < max_end {
            let other = &shifts[max_idx];
            out.push(Finding::new(
                FindingCode::ShiftOverlap,
                s,
                Some("range".into()),
                format!(
                    "El turno {}–{} se solapa con otro turno del mismo empleado ({}–{}) ese día.",
                    s.range.start, s.range.end, other.range.start, other.range.end
                ),
            ));
        }
        if s.range.end > max_end {
            max_end = s.range.end;
            max_idx = i;
        }
    }
    out
}

// ---------------------------------------------------------------- calendario

/// Apertura efectiva de `date`: excepción > horario semanal vigente > cerrado.
/// Si varias filas semanales vigentes coinciden (la BD lo impide), gana la de
/// `valid_from` más reciente.
pub fn opening_for(calendar: &Calendar, date: Date) -> Opening {
    if let Some(e) = calendar.exceptions.iter().find(|e| e.on_date == date) {
        return e.opening;
    }
    let wd = date.weekday().number_from_monday();
    calendar
        .hours
        .iter()
        .filter(|h| h.weekday == wd && h.valid_on(date))
        .max_by_key(|h| h.valid_from)
        .map_or(Opening::Closed, |h| {
            TimeRange::new(h.opens, h.closes).map_or(Opening::Closed, Opening::open)
        })
}

/// Calendario efectivo de `unit` en `date`: la propia unidad o el ancestro
/// más cercano (según la jerarquía vigente en esa fecha) con asignación vigente.
pub fn resolve_calendar(
    unit: UnitId,
    date: Date,
    hierarchy: &Hierarchy,
    assignments: &[UnitCalendar],
) -> Option<Uuid> {
    let lookup = |u: UnitId| {
        assignments
            .iter()
            .find(|a| a.unit == u && a.validity.contains(date))
            .map(|a| a.calendar_id)
    };
    lookup(unit).or_else(|| {
        hierarchy
            .ancestors_at(unit, date)
            .into_iter()
            .find_map(lookup)
    })
}

// ----------------------------------------------------------------- cobertura

/// Cobertura de un bloque `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub start: LocalMinute,
    pub end: LocalMinute,
    /// Personas con actividad de capacidad que ocupa todo el bloque.
    pub capacity_count: u32,
    /// Personas con capacidad solo en parte del bloque.
    pub partial_count: u32,
}

/// Cobertura por bloques de `[from, to)`. `shifts` debe contener los turnos
/// de **un solo día** (el llamador filtra). Cada empleado cuenta como mucho
/// una vez por bloque; las actividades de capacidad contiguas de un empleado
/// se unen. Se ignoran actividades desconocidas o de rango inválido y se
/// recorta al turno; las inactivas siguen contando (el dato existe).
pub fn coverage_by_block(
    shifts: &[ShiftInput],
    catalog: &Catalog,
    from: LocalMinute,
    to: LocalMinute,
    block_minutes: u16,
) -> Result<Vec<Block>, ScheduleError> {
    if to <= from {
        return Err(ScheduleError::InvalidWindow);
    }
    let window = to.0 - from.0;
    if block_minutes == 0 || !window.is_multiple_of(block_minutes) {
        return Err(ScheduleError::InvalidBlock {
            block: block_minutes,
            window,
        });
    }
    let n = usize::from(window / block_minutes);
    let bm = u32::from(block_minutes);

    let mut per_emp: HashMap<Uuid, Vec<(u16, u16)>> = HashMap::new();
    for s in shifts.iter().filter(|s| s.range.is_valid()) {
        for a in &s.activities {
            let cap = catalog
                .get(&a.activity_id)
                .is_some_and(|i| i.counts_toward_capacity);
            if !cap || !a.range.is_valid() {
                continue;
            }
            let st = a.range.start.max(s.range.start).max(from).0;
            let en = a.range.end.min(s.range.end).min(to).0;
            if st < en {
                per_emp.entry(s.employee_id).or_default().push((st, en));
            }
        }
    }

    let mut cap = vec![0u32; n];
    let mut part = vec![0u32; n];
    let mut covered = vec![0u32; n];
    for ivs in per_emp.values_mut() {
        ivs.sort_unstable();
        // Unir solapados/contiguos.
        let mut merged: Vec<(u16, u16)> = Vec::with_capacity(ivs.len());
        for &(s, e) in ivs.iter() {
            match merged.last_mut() {
                Some(l) if s <= l.1 => l.1 = l.1.max(e),
                _ => merged.push((s, e)),
            }
        }
        covered.iter_mut().for_each(|c| *c = 0);
        for (s, e) in merged {
            let (s, e) = (u32::from(s - from.0), u32::from(e - from.0));
            let first = (s / bm) as usize;
            let last = ((e - 1) / bm) as usize;
            for (b, c) in covered.iter_mut().enumerate().take(last + 1).skip(first) {
                let bs = b as u32 * bm;
                *c += e.min(bs + bm) - s.max(bs);
            }
        }
        for b in 0..n {
            if covered[b] >= bm {
                cap[b] += 1;
            } else if covered[b] > 0 {
                part[b] += 1;
            }
        }
    }

    Ok((0..n)
        .map(|b| {
            let start = from.0 + b as u16 * block_minutes;
            Block {
                start: LocalMinute(start),
                end: LocalMinute(start + block_minutes),
                capacity_count: cap[b],
                partial_count: part[b],
            }
        })
        .collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use crate::hierarchy::Link;
    use time::Month;

    fn m(h: u16, mi: u16) -> LocalMinute {
        LocalMinute::new(h * 60 + mi).unwrap()
    }
    fn r(a: (u16, u16), b: (u16, u16)) -> TimeRange {
        TimeRange {
            start: m(a.0, a.1),
            end: m(b.0, b.1),
        }
    }
    fn d(y: i32, mo: u8, day: u8) -> Date {
        Date::from_calendar_date(y, Month::try_from(mo).unwrap(), day).unwrap()
    }
    fn act(kind: ActivityKind, paid: bool, cap: bool, active: bool) -> ActivityInfo {
        ActivityInfo {
            id: Uuid::now_v7(),
            kind,
            is_paid: paid,
            counts_toward_capacity: cap,
            active,
        }
    }
    struct Fx {
        cat: Catalog,
        calls: ActivityInfo,
        brk: ActivityInfo,
        meal: ActivityInfo,
        off: ActivityInfo,
    }
    fn fx() -> Fx {
        let calls = act(ActivityKind::Work, true, true, true);
        let brk = act(ActivityKind::Break, true, false, true);
        let meal = act(ActivityKind::Meal, false, false, true);
        let off = act(ActivityKind::Other, true, false, false);
        let cat = [calls, brk, meal, off].iter().map(|a| (a.id, *a)).collect();
        Fx {
            cat,
            calls,
            brk,
            meal,
            off,
        }
    }
    fn ai(a: &ActivityInfo, rg: TimeRange) -> ActivityInput {
        ActivityInput {
            activity_id: a.id,
            range: rg,
        }
    }
    fn shift(emp: Uuid, rg: TimeRange, acts: Vec<ActivityInput>) -> ShiftInput {
        ShiftInput {
            id: Some(Uuid::now_v7()),
            employee_id: emp,
            work_date: d(2026, 12, 21),
            range: rg,
            activities: acts,
        }
    }
    fn codes(f: &[Finding]) -> Vec<&'static str> {
        f.iter().map(|x| x.code.as_str()).collect()
    }
    const P8: WorkProfile = WorkProfile {
        paid_minutes: 480,
        meal_minutes: 60,
        break_minutes: 0,
    };
    const P6: WorkProfile = WorkProfile {
        paid_minutes: 360,
        meal_minutes: 0,
        break_minutes: 15,
    };

    #[test]
    fn local_minute_parse_format() {
        assert_eq!(LocalMinute::parse("08:30").unwrap().minutes(), 510);
        assert_eq!(LocalMinute::parse("24:00").unwrap().minutes(), 1440);
        assert_eq!(m(8, 5).to_string(), "08:05");
        for bad in [
            "8:30", "08:30:00", "24:01", "25:00", "08:60", "ab:cd", "", "0830", "-1:30",
        ] {
            assert!(LocalMinute::parse(bad).is_err(), "{bad}");
        }
        assert!(LocalMinute::new(1441).is_none());
    }

    #[test]
    fn local_minute_time_conversion() {
        let t = Time::from_hms(9, 15, 0).unwrap();
        assert_eq!(LocalMinute::from_time(t), Some(m(9, 15)));
        assert_eq!(m(9, 15).to_time(), Some(t));
        assert!(LocalMinute::from_time(Time::from_hms(9, 15, 1).unwrap()).is_none());
        assert!(m(24, 0).to_time().is_none());
    }

    #[test]
    fn serde_deserialize_is_strict() {
        use serde::de::IntoDeserializer;
        use serde::de::value::{Error as E, StrDeserializer};
        let ok: Result<LocalMinute, E> =
            Deserialize::deserialize(StrDeserializer::<E>::new("08:30").into_deserializer());
        assert_eq!(ok.unwrap(), m(8, 30));
        let bad: Result<LocalMinute, E> =
            Deserialize::deserialize(StrDeserializer::<E>::new("08:30:15").into_deserializer());
        assert!(bad.is_err());
        let kind: Result<ActivityKind, E> =
            Deserialize::deserialize(StrDeserializer::<E>::new("meal").into_deserializer());
        assert_eq!(kind.unwrap(), ActivityKind::Meal);
        let code: Result<FindingCode, E> = Deserialize::deserialize(
            StrDeserializer::<E>::new("outside_opening_hours").into_deserializer(),
        );
        assert_eq!(code.unwrap(), FindingCode::OutsideOpeningHours);
    }

    #[test]
    fn finding_code_strings_and_severity() {
        assert_eq!(FindingCode::ShiftOverlap.as_str(), "shift_overlap");
        assert_eq!(FindingCode::ShiftOverlap.severity(), Severity::Error);
        assert_eq!(FindingCode::ClosedDay.severity(), Severity::Error);
        assert_eq!(FindingCode::MealSplit.severity(), Severity::Error);
        assert_eq!(FindingCode::MealSplit.as_str(), "meal_split");
        assert_eq!(FindingCode::NoWorkProfile.severity(), Severity::Warning);
        assert_eq!(FindingCode::EmployeeNotInUnit.severity(), Severity::Error);
    }

    #[test]
    fn ranges_half_open() {
        let a = r((8, 0), (9, 0));
        let b = r((9, 0), (10, 0));
        assert!(!a.overlaps(&b));
        assert!(a.overlaps(&r((8, 59), (9, 1))));
        assert!(TimeRange::new(m(9, 0), m(9, 0)).is_none());
        assert!(a.contains_range(&a));
    }

    #[test]
    fn profile_480_60_0_exact_has_no_findings() {
        let f = fx();
        let e = Uuid::now_v7();
        // 08:30-17:30 = 540, almuerzo 60 no retribuido => 480 retribuidos.
        let s = shift(
            e,
            r((8, 30), (17, 30)),
            vec![
                ai(&f.calls, r((8, 30), (12, 0))),
                ai(&f.meal, r((12, 0), (13, 0))),
                ai(&f.calls, r((13, 0), (17, 30))),
            ],
        );
        assert_eq!(paid_minutes(&s, &f.cat), 480);
        let out = validate_shift(
            &s,
            &f.cat,
            Some(&P8),
            Some(Opening::open(r((8, 30), (18, 30)))),
        );
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn profile_360_0_15_exact_and_mismatches() {
        let f = fx();
        let e = Uuid::now_v7();
        let ok = shift(
            e,
            r((8, 30), (14, 30)),
            vec![
                ai(&f.calls, r((8, 30), (11, 0))),
                ai(&f.brk, r((11, 0), (11, 15))),
                ai(&f.calls, r((11, 15), (14, 30))),
            ],
        );
        assert!(validate_shift(&ok, &f.cat, Some(&P6), None).is_empty());
        // 7 h sin descanso: el descanso no se valida; solo discrepa lo retribuido.
        let bad = shift(e, r((8, 30), (15, 30)), vec![]);
        let out = validate_shift(&bad, &f.cat, Some(&P6), None);
        assert_eq!(codes(&out), ["paid_minutes_mismatch"]);
        assert!(
            out.iter()
                .all(|x| x.severity == Severity::Error && x.is_error())
        );
        // El mismo turno con perfil 8 h: almuerzo también discrepa.
        let out = validate_shift(&bad, &f.cat, Some(&P8), None);
        assert_eq!(
            codes(&out),
            ["paid_minutes_mismatch", "meal_minutes_mismatch"]
        );
    }

    #[test]
    fn meal_split_and_contiguous() {
        let f = fx();
        let e = Uuid::now_v7();
        let p = WorkProfile {
            paid_minutes: 480,
            meal_minutes: 60,
            break_minutes: 0,
        };
        type Hm = (u16, u16);
        let mk = |meals: &[(Hm, Hm)]| {
            shift(
                e,
                r((8, 30), (17, 30)),
                meals.iter().map(|m| ai(&f.meal, r(m.0, m.1))).collect(),
            )
        };
        // Dos bloques separados de 30: meal_split una sola vez; total = perfil.
        let out = validate_shift(
            &mk(&[((11, 0), (11, 30)), ((13, 0), (13, 30))]),
            &f.cat,
            Some(&p),
            None,
        );
        assert_eq!(codes(&out), ["meal_split"]);
        // Contiguos = un bloque.
        let out = validate_shift(
            &mk(&[((12, 0), (12, 30)), ((12, 30), (13, 0))]),
            &f.cat,
            Some(&p),
            None,
        );
        assert!(out.is_empty(), "{out:?}");
        // Sin almuerzo con perfil que lo exige.
        let out = validate_shift(&mk(&[]), &f.cat, Some(&p), None);
        assert_eq!(
            codes(&out),
            ["paid_minutes_mismatch", "meal_minutes_mismatch"]
        );
    }

    #[test]
    fn no_profile_warns() {
        let f = fx();
        let s = shift(Uuid::now_v7(), r((8, 0), (9, 0)), vec![]);
        assert_eq!(
            codes(&validate_shift(&s, &f.cat, None, None)),
            ["no_work_profile"]
        );
    }

    #[test]
    fn invalid_ranges() {
        let f = fx();
        let e = Uuid::now_v7();
        let zero = shift(e, r((9, 0), (9, 0)), vec![ai(&f.calls, r((9, 0), (10, 0)))]);
        let out = validate_shift(&zero, &f.cat, Some(&P8), None);
        assert_eq!(codes(&out), ["invalid_time_range"]);
        assert_eq!(out[0].field.as_deref(), Some("range"));
        assert!(out[0].is_error());
        let inv_act = shift(
            e,
            r((8, 0), (17, 0)),
            vec![ai(&f.calls, r((10, 0), (9, 0)))],
        );
        let out = validate_shift(&inv_act, &f.cat, None, None);
        assert_eq!(out[0].code, FindingCode::InvalidTimeRange);
        assert_eq!(out[0].field.as_deref(), Some("activities[0]"));
    }

    #[test]
    fn activity_boundaries() {
        let f = fx();
        let e = Uuid::now_v7();
        // Ajuste exacto y contigua: sin errores.
        let s = shift(
            e,
            r((8, 0), (24, 0)),
            vec![
                ai(&f.calls, r((8, 0), (12, 0))),
                ai(&f.calls, r((12, 0), (24, 0))),
            ],
        );
        assert!(
            validate_shift(&s, &f.cat, None, None)
                .iter()
                .all(|x| !x.is_error())
        );
        // Un minuto fuera por cada lado.
        let s = shift(
            e,
            r((8, 0), (12, 0)),
            vec![
                ai(&f.calls, r((7, 59), (10, 0))),
                ai(&f.calls, r((10, 0), (12, 1))),
            ],
        );
        let out = validate_shift(&s, &f.cat, None, None);
        assert_eq!(
            codes(&out)
                .iter()
                .filter(|c| **c == "activity_outside_shift")
                .count(),
            2
        );
    }

    #[test]
    fn activity_overlap_detected_including_contained() {
        let f = fx();
        let e = Uuid::now_v7();
        let s = shift(
            e,
            r((8, 0), (17, 0)),
            vec![
                ai(&f.calls, r((8, 0), (12, 0))),
                ai(&f.brk, r((9, 0), (9, 15))), // contenida
                ai(&f.calls, r((11, 59), (13, 0))),
            ],
        );
        let out = validate_shift(&s, &f.cat, None, None);
        let ov: Vec<_> = out
            .iter()
            .filter(|x| x.code == FindingCode::ActivityOverlap)
            .collect();
        assert_eq!(ov.len(), 2);
        assert_eq!(ov[0].field.as_deref(), Some("activities[1]"));
        assert_eq!(ov[1].field.as_deref(), Some("activities[2]"));
    }

    #[test]
    fn catalog_errors() {
        let f = fx();
        let e = Uuid::now_v7();
        let ghost = ActivityInput {
            activity_id: Uuid::now_v7(),
            range: r((8, 0), (9, 0)),
        };
        let s = shift(
            e,
            r((8, 0), (12, 0)),
            vec![ghost, ai(&f.off, r((9, 0), (10, 0)))],
        );
        let out = validate_shift(&s, &f.cat, None, None);
        assert!(codes(&out).contains(&"unknown_activity"));
        assert!(codes(&out).contains(&"inactive_catalog_item"));
        assert!(out.iter().filter(|x| x.is_error()).count() >= 2);
    }

    #[test]
    fn opening_errors() {
        let f = fx();
        let e = Uuid::now_v7();
        let open = Some(Opening::open(r((8, 30), (18, 30))));
        // Capacidad exacta en el límite: ok. Descanso (sin capacidad) fuera: ok.
        let s = shift(
            e,
            r((8, 0), (19, 0)),
            vec![
                ai(&f.brk, r((8, 0), (8, 30))),
                ai(&f.calls, r((8, 30), (18, 30))),
            ],
        );
        assert!(
            validate_shift(&s, &f.cat, None, open)
                .iter()
                .all(|x| x.code == FindingCode::NoWorkProfile)
        );
        // Capacidad que empieza un minuto antes.
        let s = shift(
            e,
            r((8, 0), (12, 0)),
            vec![ai(&f.calls, r((8, 29), (12, 0)))],
        );
        let out = validate_shift(
            &s,
            &f.cat,
            Some(&WorkProfile {
                paid_minutes: 240,
                meal_minutes: 0,
                break_minutes: 0,
            }),
            open,
        );
        assert_eq!(codes(&out), ["outside_opening_hours"]);
        // Día cerrado.
        let out = validate_shift(&s, &f.cat, None, Some(Opening::Closed));
        assert_eq!(codes(&out), ["no_work_profile", "closed_day"]);
    }

    #[test]
    fn uncovered_and_helpers() {
        let f = fx();
        let s = shift(
            Uuid::now_v7(),
            r((8, 0), (12, 0)),
            vec![
                ai(&f.calls, r((8, 0), (10, 0))),
                ai(&f.meal, r((10, 0), (10, 30))),
            ],
        );
        assert_eq!(shift_minutes(&s), 240);
        assert_eq!(paid_minutes(&s, &f.cat), 210);
        assert_eq!(capacity_minutes(&s, &f.cat), 120);
        assert_eq!(uncovered_paid_minutes(&s, &f.cat), 90);
        assert_eq!(minutes_of_kind(&s, &f.cat, ActivityKind::Meal), 30);
        assert_eq!(unpaid_minutes(&s, &f.cat), 30);
    }

    #[test]
    fn version_overlap_rules() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let s1 = shift(a, r((8, 0), (12, 0)), vec![]);
        let adjacent = shift(a, r((12, 0), (16, 0)), vec![]);
        let overlap = shift(a, r((11, 59), (13, 0)), vec![]);
        let mut other_day = shift(a, r((8, 0), (12, 0)), vec![]);
        other_day.work_date = d(2026, 12, 22);
        let other_emp = shift(b, r((8, 0), (12, 0)), vec![]);
        assert!(validate_version(&[s1.clone(), adjacent.clone(), other_day, other_emp]).is_empty());
        let out = validate_version(&[overlap.clone(), s1.clone(), adjacent.clone()]);
        // overlap empieza 11:59 > 8:00 => se reporta en overlap; adjacent (12:00) < fin 13:00 => también.
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].shift_id, overlap.id);
        assert_eq!(out[1].shift_id, adjacent.id);
        assert!(
            out.iter()
                .all(|x| x.code == FindingCode::ShiftOverlap && x.is_error())
        );
        // Rangos inválidos se ignoran aquí.
        let bad = shift(a, r((9, 0), (9, 0)), vec![]);
        assert!(validate_version(&[s1, bad]).is_empty());
    }

    #[test]
    fn version_output_is_ordered() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mk = |e, st: (u16, u16), en: (u16, u16)| shift(e, r(st, en), vec![]);
        let shifts = vec![
            mk(b, (8, 0), (10, 0)),
            mk(b, (9, 0), (10, 0)),
            mk(a, (9, 0), (10, 0)),
            mk(a, (8, 0), (10, 0)),
        ];
        let out = validate_version(&shifts);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].employee_id, Some(a));
        assert_eq!(out[1].employee_id, Some(b));
        let mut rev = shifts.clone();
        rev.reverse();
        let strip = |v: Vec<Finding>| {
            v.into_iter()
                .map(|f| (f.employee_id, f.work_date, f.message))
                .collect::<Vec<_>>()
        };
        assert_eq!(strip(out), strip(validate_version(&rev)));
    }

    fn cal() -> Calendar {
        let wk = |wd| CalendarHours {
            weekday: wd,
            opens: m(8, 30),
            closes: m(18, 30),
            valid_from: None,
            valid_to: None,
        };
        Calendar {
            id: Uuid::now_v7(),
            timezone: "Europe/Madrid".into(),
            hours: (1..=5).map(wk).collect(),
            exceptions: vec![
                CalendarException {
                    on_date: d(2026, 12, 25),
                    opening: Opening::Closed,
                },
                CalendarException {
                    on_date: d(2026, 12, 26),
                    opening: Opening::open(r((10, 0), (14, 0))),
                },
            ],
        }
    }

    #[test]
    fn opening_for_weekly_and_exceptions() {
        let c = cal();
        let wed = Opening::open(r((8, 30), (18, 30)));
        assert_eq!(opening_for(&c, d(2026, 12, 23)), wed); // miércoles
        assert_eq!(opening_for(&c, d(2026, 12, 20)), Opening::Closed); // domingo
        assert_eq!(opening_for(&c, d(2026, 12, 25)), Opening::Closed); // viernes, excepción cerrado
        assert_eq!(
            opening_for(&c, d(2026, 12, 26)),
            Opening::open(r((10, 0), (14, 0)))
        ); // sábado abierto por excepción
    }

    #[test]
    fn opening_for_validity_windows() {
        let mut c = cal();
        c.hours = vec![
            CalendarHours {
                weekday: 1,
                opens: m(9, 0),
                closes: m(17, 0),
                valid_from: None,
                valid_to: Some(d(2026, 12, 21)),
            },
            CalendarHours {
                weekday: 1,
                opens: m(8, 0),
                closes: m(20, 0),
                valid_from: Some(d(2026, 12, 21)),
                valid_to: None,
            },
        ];
        assert_eq!(
            opening_for(&c, d(2026, 12, 14)),
            Opening::open(r((9, 0), (17, 0)))
        );
        assert_eq!(
            opening_for(&c, d(2026, 12, 21)),
            Opening::open(r((8, 0), (20, 0)))
        );
        // Fila inválida (cierra antes de abrir) => cerrado.
        c.hours = vec![CalendarHours {
            weekday: 1,
            opens: m(9, 0),
            closes: m(9, 0),
            valid_from: None,
            valid_to: None,
        }];
        assert_eq!(opening_for(&c, d(2026, 12, 21)), Opening::Closed);
    }

    #[test]
    fn resolve_calendar_inherits_and_follows_moves() {
        let (root, a, b, leaf) = (UnitId::new(), UnitId::new(), UnitId::new(), UnitId::new());
        let t0 = d(2026, 1, 1);
        let move_day = d(2026, 12, 1);
        let all = |u, p| Link {
            unit: u,
            parent: p,
            validity: DateRange::open_from(t0),
        };
        let h = Hierarchy::new([
            all(root, None),
            all(a, Some(root)),
            Link {
                unit: b,
                parent: Some(root),
                validity: DateRange::new(t0, Some(move_day)).unwrap(),
            },
            Link {
                unit: b,
                parent: Some(a),
                validity: DateRange::open_from(move_day),
            },
            Link {
                unit: leaf,
                parent: Some(b),
                validity: DateRange::open_from(t0),
            },
        ])
        .unwrap();
        let (c_root, c_a, c_leaf_old) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let asg = [
            UnitCalendar {
                unit: root,
                calendar_id: c_root,
                validity: DateRange::open_from(t0),
            },
            UnitCalendar {
                unit: a,
                calendar_id: c_a,
                validity: DateRange::open_from(t0),
            },
            UnitCalendar {
                unit: leaf,
                calendar_id: c_leaf_old,
                validity: DateRange::new(t0, Some(d(2026, 6, 1))).unwrap(),
            },
        ];
        // Antes del movimiento: leaf -> b -> root.
        assert_eq!(resolve_calendar(b, d(2026, 11, 30), &h, &asg), Some(c_root));
        // Tras el movimiento: b -> a.
        assert_eq!(resolve_calendar(b, move_day, &h, &asg), Some(c_a));
        // Propia asignación vigente gana; caducada hereda.
        assert_eq!(
            resolve_calendar(leaf, d(2026, 5, 31), &h, &asg),
            Some(c_leaf_old)
        );
        assert_eq!(
            resolve_calendar(leaf, d(2026, 6, 1), &h, &asg),
            Some(c_root)
        );
        assert_eq!(resolve_calendar(leaf, d(2026, 12, 2), &h, &asg), Some(c_a));
        // Sin asignación en toda la cadena / antes de vigencia.
        assert_eq!(resolve_calendar(root, d(2025, 12, 31), &h, &asg), None);
        assert_eq!(
            resolve_calendar(UnitId::new(), d(2026, 5, 1), &h, &asg),
            None
        );
    }

    #[test]
    fn coverage_basic_partial_and_dedup() {
        let f = fx();
        let (e1, e2) = (Uuid::now_v7(), Uuid::now_v7());
        let s1 = shift(
            e1,
            r((8, 30), (12, 0)),
            vec![
                ai(&f.calls, r((8, 30), (9, 0))),
                ai(&f.calls, r((9, 0), (9, 45))),
            ], // contiguas
        );
        // Otro turno del mismo empleado no duplica.
        let s1b = shift(
            e1,
            r((9, 0), (10, 0)),
            vec![ai(&f.calls, r((9, 0), (10, 0)))],
        );
        let s2 = shift(
            e2,
            r((9, 15), (12, 0)),
            vec![
                ai(&f.calls, r((9, 15), (10, 0))),
                ai(&f.brk, r((10, 0), (10, 30))),
            ],
        );
        let out = coverage_by_block(&[s1, s1b, s2], &f.cat, m(8, 30), m(10, 30), 30).unwrap();
        let counts: Vec<_> = out
            .iter()
            .map(|b| (b.capacity_count, b.partial_count))
            .collect();
        // 8:30 -> e1; 9:00 -> e1 completo, e2 parcial; 9:30 -> e1 completo, e2 parcial (9:30-10:00 completo!)
        assert_eq!(counts, vec![(1, 0), (1, 1), (2, 0), (0, 0)]);
        assert_eq!(out[0].start, m(8, 30));
        assert_eq!(out[3].end, m(10, 30));
    }

    #[test]
    fn coverage_errors_and_24h() {
        let f = fx();
        assert_eq!(
            coverage_by_block(&[], &f.cat, m(8, 0), m(8, 0), 30),
            Err(ScheduleError::InvalidWindow)
        );
        assert!(matches!(
            coverage_by_block(&[], &f.cat, m(8, 0), m(9, 0), 25),
            Err(ScheduleError::InvalidBlock { .. })
        ));
        assert!(coverage_by_block(&[], &f.cat, m(8, 0), m(9, 0), 0).is_err());
        let s = shift(
            Uuid::now_v7(),
            r((23, 0), (24, 0)),
            vec![ai(&f.calls, r((23, 0), (24, 0)))],
        );
        let out = coverage_by_block(&[s], &f.cat, m(22, 0), m(24, 0), 60).unwrap();
        assert_eq!(
            out.iter().map(|b| b.capacity_count).collect::<Vec<_>>(),
            [0, 1]
        );
        assert_eq!(out[1].end.minutes(), 1440);
    }

    // PRNG determinista (xorshift64*); sin dependencias de dev.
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
    fn randomized_overlap_and_coverage_properties() {
        let f = fx();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        let emps: Vec<Uuid> = (1..=4).map(Uuid::from_u128).collect();
        for _ in 0..500 {
            let n = rng.below(12) as usize;
            let mut shifts = Vec::new();
            for _ in 0..n {
                let st = (rng.below(24) * 30) as u16;
                let len = (30 + rng.below(8) * 30) as u16;
                let en = (st + len).min(1440);
                let rg = TimeRange {
                    start: LocalMinute(st),
                    end: LocalMinute(en),
                };
                let mut acts = Vec::new();
                if rng.below(2) == 0 {
                    acts.push(ai(&f.calls, rg));
                }
                let mut s = shift(emps[rng.below(4) as usize], rg, acts);
                s.work_date = d(2026, 12, 21 + rng.below(2) as u8);
                shifts.push(s);
            }
            let found = validate_version(&shifts);
            let mut brute = false;
            let mut brute_flagged = 0usize;
            for (i, a) in shifts.iter().enumerate() {
                let mut flagged = false;
                for (j, b) in shifts.iter().enumerate() {
                    if i != j
                        && a.employee_id == b.employee_id
                        && a.work_date == b.work_date
                        && a.range.overlaps(&b.range)
                    {
                        brute = true;
                        // flagged si existe un solapado que va antes en el orden (inicio, fin).
                        if (b.range.start, b.range.end, j) < (a.range.start, a.range.end, i) {
                            flagged = true;
                        }
                    }
                }
                brute_flagged += usize::from(flagged);
            }
            assert_eq!(!found.is_empty(), brute);
            // Cada hallazgo es un turno con un solapado anterior en el orden (inicio, fin).
            assert!(found.len() <= brute_flagged);
            // Eliminar los turnos señalados deja una versión sin solapes.
            let flagged_ids: std::collections::HashSet<_> =
                found.iter().filter_map(|x| x.shift_id).collect();
            let kept: Vec<_> = shifts
                .iter()
                .filter(|s| !s.id.is_some_and(|i| flagged_ids.contains(&i)))
                .cloned()
                .collect();
            assert!(validate_version(&kept).is_empty());

            // Cobertura: nunca más que empleados distintos; capacidad+parcial también.
            let day = d(2026, 12, 21);
            let day_shifts: Vec<_> = shifts
                .iter()
                .filter(|s| s.work_date == day)
                .cloned()
                .collect();
            let distinct: std::collections::HashSet<_> =
                day_shifts.iter().map(|s| s.employee_id).collect();
            let blocks = coverage_by_block(&day_shifts, &f.cat, m(0, 0), m(24, 0), 30).unwrap();
            assert_eq!(blocks.len(), 48);
            for b in blocks {
                assert!(b.capacity_count + b.partial_count <= distinct.len() as u32);
            }
        }
    }

    #[test]
    fn performance_6300_shifts() {
        let f = fx();
        let shifts: Vec<ShiftInput> = (0..6300u128)
            .map(|i| {
                let mut s = shift(
                    Uuid::from_u128(i % 900),
                    r((8, 30), (17, 30)),
                    vec![
                        ai(&f.calls, r((8, 30), (11, 0))),
                        ai(&f.brk, r((11, 0), (11, 15))),
                        ai(&f.calls, r((11, 15), (12, 0))),
                        ai(&f.meal, r((12, 0), (13, 0))),
                        ai(&f.calls, r((13, 0), (17, 30))),
                    ],
                );
                s.work_date = d(2026, 12, 21 + (i / 900) as u8);
                s
            })
            .collect();
        let t = std::time::Instant::now();
        let mut n = validate_version(&shifts).len();
        for s in &shifts {
            n += validate_shift(
                s,
                &f.cat,
                Some(&P8),
                Some(Opening::open(r((8, 30), (18, 30)))),
            )
            .len();
        }
        let el = t.elapsed();
        // Medido: ~69 ms en perfil test SIN optimizar (validate_version + 6300 validate_shift); cota generosa anti-flaky.
        eprintln!("validate 6300 shifts: {el:?} ({n} findings)");
        assert!(el.as_millis() < 2000, "{el:?}");
    }
}
