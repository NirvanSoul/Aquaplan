# Sprint 2 — Plan de ejecución y contratos compartidos

Autorizado por Alan el 2026-12-19 ("continúa con los agentes ayudando en el sprint 2") sobre la propuesta de `SPRINT_01_REPORT.md` §8. **Este documento es el contrato entre agentes.** Si una tarea requiere cambiarlo, el agente se detiene y lo reporta al integrador; no lo edita. Sigue vigente todo lo de `SPRINT_01_PLAN.md` (convenciones, errores, CSRF, auditoría, ámbitos) salvo lo que aquí se amplía.

## Objetivo
Planificación puede crear un **borrador de horario** para una unidad y un periodo, copiarlo de otro, y editar en la rejilla semanal y en la vista de día los turnos de hasta 900 personas: inicio/fin, modalidad, actividades, descanso y almuerzo no retribuido (ADR-013), con plantillas, edición en bloque, validación en el servidor contra reglas **configurables**, concurrencia optimista, auditoría y exportación CSV básica. Catálogos de actividades, perfiles de jornada, calendarios y plantillas editables sin código. BIBLE: SCH-01 (parcial: sin vista mes), SCH-02 (parcial: borrador, copia, descarte; revisión/publicación en S3), SCH-03, IMP-02 (solo exportación). Solo datos sintéticos.

Fuera de alcance S2: publicación y revisión (I04, S3), ausencias (I05), competencias/canales, importación Excel real (bloqueada por Q01), turnos nocturnos que crucen medianoche, vista mes, previsión de necesidades.

## Decisiones de diseño del sprint (registradas en DECISIONS.md como ADR-027…029, a validar por Alan)
- **ADR-027 (S2-00):** `chrono`/`chrono-tz` → `time` 0.3. La zona horaria (IANA) la resuelve PostgreSQL; zona de la organización por `APP_TIMEZONE` (demo `Europe/Madrid`), calendario por unidad en adelante.
- **ADR-028 (resuelve ADR-024 en parte):** cada `schedule_version` es una **instantánea completa** de un periodo para una unidad (y su subárbol). Solo los borradores (`draft`) se editan; cualquier otro estado es inmutable **en la base de datos** (trigger). Cambiar un plan publicado = crear un borrador derivado (`base_version_id`) por copia, editarlo y publicarlo (S3); las diferencias se calculan entre versiones. Los *change sets* para cambios puntuales sobre el plan vigente (incidencias, swaps) se deciden en I05/I07.
- **ADR-029:** los horarios se guardan en **hora local de pared** (`work_date` + `start_time`/`end_time`) del calendario de la unidad; un turno no cruza medianoche. La duración es la de reloj de pared (limitación documentada: un turno que abarque el cambio horario de las 02:00–03:00 se calcula con una hora de error; fuera del horario de servicio confirmado, C04).

## Reglas de negocio aplicables (no inventar otras)
- C04/BR-01 CONF: franja habitual 08:30–18:30, 20 bloques de 30 min → **dato de calendario**, no constante.
- BR-02 CONF: perfil de 6 h con descanso de 15 min flexible → el sistema **no coloca** el descanso automáticamente; lo coloca el planificador o la plantilla.
- ADR-013 CONF: jornada de 8 h de trabajo + 60 min de almuerzo **no retribuido** (presencia 9 h). Ventana del almuerzo PENDIENTE (Q03) → sin validación de ventana.
- Si el descanso de 15 min es retribuido: PENDIENTE → es un atributo (`is_paid`) de la actividad en el catálogo; la semilla lo marca retribuido con la etiqueta "(demo, pendiente de confirmar)".
- BR-07: no codificar límites laborales no ratificados → las comparaciones con el perfil son **avisos**, nunca bloqueos. Los errores bloqueantes son solo de integridad (ver Validación).
- BR-09: códigos semánticos estables (`kind`) separados del color y la etiqueta.

## Esquema (contrato; migraciones del agente DB)
Convenciones de S1. Migraciones nuevas: `0007_scheduling_catalog.sql`, `0008_schedules.sql`, `0009_scheduling_permissions.sql`. Cada una con sus `GRANT` a `aquaplan_app`.

| Tabla | Columnas | Restricciones |
|---|---|---|
| `calendars` | id, code UNIQUE, name, timezone (texto IANA), revision, created_at | timezone validado contra `pg_timezone_names` por **trigger o CHECK vía función** |
| `calendar_hours` | id, calendar_id, weekday smallint (ISO 1=lunes…7), opens_at time, closes_at time, valid_during | `closes_at > opens_at`; EXCLUDE (calendar_id =, weekday =, valid_during &&). Día sin fila = cerrado |
| `calendar_exceptions` | id, calendar_id, on_date date, is_closed bool, opens_at time NULL, closes_at time NULL, note NULL | UNIQUE (calendar_id, on_date); si `is_closed` horas NULL, si no ambas y `closes_at > opens_at` |
| `unit_calendars` | id, unit_id, calendar_id, valid_during | EXCLUDE (unit_id =, valid_during &&). Unidad sin calendario hereda el del ancestro más cercano en esa fecha |
| `activities` | id, code UNIQUE, name, kind (`work`,`break`,`meal`,`training`,`meeting`,`other`), is_paid bool, counts_toward_capacity bool, color_token text (nombre de token del design system, no hex), active bool, revision, created_at | `kind='meal'` ⇒ libre en is_paid (lo fija el catálogo) |
| `work_profiles` | id, code UNIQUE, name, paid_minutes int, meal_minutes int, break_minutes int, active bool, revision, created_at | minutos ≥ 0, paid_minutes > 0 y ≤ 1440 |
| `employee_work_profiles` | id, employee_id, work_profile_id, valid_during, created_at | EXCLUDE (employee_id =, valid_during &&) |
| `shift_templates` | id, code UNIQUE, name, start_time, end_time, work_profile_id NULL, modality NULL, active bool, revision, created_at | end_time > start_time |
| `shift_template_activities` | id, template_id ON DELETE CASCADE, activity_id, start_time, end_time | dentro del rango de la plantilla y sin solape (EXCLUDE con `tsrange(date '2000-01-01' + start_time, date '2000-01-01' + end_time)`) |
| `schedule_versions` | id, unit_id, period daterange, kind (`plan`,`scenario`), status (`draft`,`in_review`,`published`,`superseded`,`discarded`), base_version_id NULL, label, revision, created_by → users, created_at, status_changed_at, status_changed_by NULL | periodo 1–42 días; EXCLUDE (unit_id =, period &&) WHERE (kind='plan' AND status='published') |
| `shift_assignments` | id, version_id, employee_id, work_date, start_time, end_time, modality (`onsite`,`remote`), note NULL (≤ 200, sin datos sensibles), template_id NULL, revision, created_at, updated_at | `end_time > start_time`; `work_date <@ period` de la versión (trigger); EXCLUDE (version_id =, employee_id =, tsrange(work_date + start_time, work_date + end_time) &&) |
| `activity_assignments` | id, shift_id ON DELETE CASCADE, activity_id, start_time, end_time | EXCLUDE (shift_id =, tsrange(date '2000-01-01' + start_time, date '2000-01-01' + end_time) &&); dentro del turno (validado por la app y trigger) |

**Inmutabilidad:** trigger en `shift_assignments` y `activity_assignments` que rechaza INSERT/UPDATE/DELETE si la versión no está en `draft` (SQLSTATE propio, p. ej. `P0001` con mensaje `version_not_editable`). Índices: (version_id, work_date), (version_id, employee_id), (employee_id, work_date).

Permisos nuevos (semilla de demo, migración 0009): `schedule.read` (planning, direction, supervisor), `schedule.write` (planning), `catalog.write` (planning, admin). La lectura de catálogos exige `schedule.read` o `catalog.write`.

## Dominio (`aquaplan-core`, módulo `schedule`, sin E/S)
Tipos de entrada simples (minutos del día `u16` 0..=1440 o `time::Time`), sin dependencias de BD. Funciones:
- `validate_shift(shift, activities_catalog, profile: Option, opening: Option<(Time, Time)>) -> Vec<Finding>`.
- `validate_version(shifts) -> Vec<Finding>` (solapes del mismo empleado; resumen por día).
- `resolve_calendar(unit, date, hierarchy, assignments)` → calendario efectivo con herencia; `opening_for(calendar, date)` con excepciones.
- `coverage_by_block(shifts, block_minutes, from, to)` → número de personas con actividad `counts_toward_capacity` por bloque (bloque cubierto si la actividad ocupa todo el bloque; parcial se informa aparte).
- `Finding { code, severity: Error|Warning, message (español), shift_id?, employee_id?, field? }`.

**Errores (bloquean guardar):** `invalid_time_range`, `activity_outside_shift`, `activity_overlap`, `shift_overlap`, `employee_not_in_unit` (sin pertenencia principal en el subárbol de la unidad de la versión en esa fecha), `date_outside_period`, `inactive_catalog_item`.
**Avisos (no bloquean):** `paid_minutes_mismatch` (minutos retribuidos = duración − actividades `is_paid=false`; distinto de `paid_minutes` del perfil), `meal_minutes_mismatch`, `break_minutes_mismatch`, `no_work_profile`, `outside_opening_hours` (actividad con capacidad fuera del horario del calendario), `closed_day`. El tiempo del turno sin actividad asignada cuenta como trabajo retribuido sin capacidad ("trabajo sin especificar").

## API v1 (contrato; además de S1)
Horas locales `"HH:MM"` (minutos; segundos prohibidos). Toda mutación: CSRF, `reason?`, una entrada de auditoría en la misma transacción (la operación en bloque escribe **una** entrada con el resumen). Códigos 409 nuevos: `version_not_editable`, `shift_overlap`, `revision_conflict`. Código 400 nuevo con `fields`: `validation_failed` (lleva también `findings`).

| Método y ruta | Permiso | Descripción |
|---|---|---|
| GET `/scheduling/activities` · POST · PATCH `/{id}` | lectura / catalog.write | catálogo; PATCH con `revision`; desactivar = `active=false` (nunca borrar) |
| GET `/scheduling/work-profiles` · POST · PATCH `/{id}` | ídem | |
| GET `/scheduling/shift-templates` · POST · PATCH `/{id}` | ídem | con `activities:[{activity_id,start_time,end_time}]` (PATCH reemplaza la lista) |
| GET `/scheduling/calendars` · POST · PATCH `/{id}` | ídem | incluye `hours[]` y `exceptions[]`; PATCH reemplaza horas con nueva vigencia desde `effective_from` |
| PUT `/org/units/{id}/calendar` `{calendar_id, effective_from, reason?}` | catalog.write + org.write en la unidad | |
| PUT `/employees/{id}/work-profile` `{work_profile_id, effective_from, reason?}` | workforce.write en el ámbito | |
| GET `/schedules?unit_id=&from=&to=&status=&kind=` | schedule.read | versiones visibles `[{id, unit:{id,name}, period_start, period_end_exclusive, kind, status, label, base_version_id, revision, shift_count, created_at, created_by_name}]` |
| POST `/schedules` `{unit_id, period_start, days(1–42), kind, label, copy_from_version_id?, reason?}` | schedule.write en la unidad | 201. Con copia: copia turnos y actividades desplazando fechas por la diferencia de inicio; omite (y devuelve en `skipped[]`) empleados fuera de la unidad o fechas fuera del periodo |
| GET `/schedules/{id}` | schedule.read | `{version, employees:[{id, display_name, team:{id,name}, is_supervisor, work_profile:{id,code,name}?}], shifts:[{id, employee_id, work_date, start_time, end_time, modality, note, template_id, revision, activities:[{id, activity_id, start_time, end_time}]}]}` |
| GET `/schedules/{id}/findings` | schedule.read | `{findings:[Finding]}` de toda la versión |
| GET `/schedules/{id}/coverage?date=&block_minutes=30` | schedule.read | bloques del horario de apertura del día: `[{start, end, capacity_count, partial_count}]` |
| POST `/schedules/{id}/shifts` `{employee_id, work_date, start_time, end_time, modality, note?, template_id?, activities[], reason?}` | schedule.write | 201 `{shift, findings}`; errores → 400 `validation_failed` |
| PUT `/schedules/{id}/shifts/{shift_id}` mismo cuerpo + `revision` | schedule.write | reemplaza turno y actividades; 409 `revision_conflict` |
| DELETE `/schedules/{id}/shifts/{shift_id}?revision=` | schedule.write | 204 |
| POST `/schedules/{id}/shifts/bulk` `{template_id, employee_ids[≤1000], dates[≤42], on_existing: "skip"\|"replace", reason?}` | schedule.write | atómica: `{created, replaced, skipped:[{employee_id, work_date, code}]}`; máx. 10 000 turnos |
| POST `/schedules/{id}/discard` `{revision, reason?}` | schedule.write | draft → discarded |
| GET `/schedules/{id}/export.csv` | schedule.read | CSV UTF-8 con BOM, `;` separador; cabecera con versión, estado, unidad, periodo, fecha de generación y "DATOS SINTÉTICOS" si demo; celdas que empiezan por `= + - @` o tab se prefijan con `'` (inyección de fórmulas); auditado (`action=schedule.export`) |

Rendimiento objetivo (fixture 900 × 7 días, ~6 300 turnos): `GET /schedules/{id}` p95 < 300 ms, `findings` p95 < 300 ms, bulk de 900×5 < 3 s en el equipo de desarrollo.

## Fixtures (agente DB)
`seed` añade, con etiquetas "(demo)": catálogo de actividades (Llamadas work/capacidad/retribuida; Otros canales work/sin capacidad telefónica; Descanso break retribuido "pendiente de confirmar"; Almuerzo meal **no retribuido**; Formación; Reunión), perfiles "Jornada 8 h (demo)" 480/60/0 y "Jornada 6 h (demo)" 360/0/15, calendario "Calendario general (demo)" con la zona de `APP_TIMEZONE` y L–V 08:30–18:30 asignado a la raíz, dos plantillas demo (8 h 08:30–17:30 con almuerzo en una hora intermedia; 6 h 08:30–14:30 con descanso de 15 min) marcadas "ventana pendiente de confirmar", perfil asignado a todos los empleados (mezcla determinista), y **un borrador** para la unidad raíz en la semana actual con turnos L–V para todos los empleados activos (incluidos algunos avisos intencionados para la demo).

## Propiedad de archivos
| Área | Propietario |
|---|---|
| Raíz, `scripts/`, `DECISIONS.md`, docs, `server/src/lib.rs` (enrutado), `server/src/openapi.rs` (`merge` de los OpenAPI parciales), `THIRD_PARTY_NOTICES.md` | Integrador |
| `backend/migrations/0007…0009`, `backend/crates/tools/` | Agente DB |
| `backend/crates/core/src/schedule*.rs` (+ una línea `pub mod` en `core/src/lib.rs`) | Agente dominio |
| `backend/crates/server/src/scheduling/catalog.rs` (+ tests `server/tests/scheduling_catalog_tests.rs`) | Agente backend catálogo |
| `backend/crates/server/src/scheduling/{mod.rs,versions.rs,shifts.rs,export.rs,…}` (+ `server/tests/schedules_tests.rs`) | Agente backend horarios. `mod.rs` expone `router()` y `SchedulingApi` (derive OpenApi), e incluye `catalog::router()`/`CatalogApi` del otro agente |
| `frontend/src/features/schedule-editor/**` | Agente frontend editor |
| `frontend/src/features/scheduling-config/**`, `frontend/src/features/schedule-versions/**` | Agente frontend catálogo |
| `frontend/src/app/{routes.tsx,navigation.ts}`, `frontend/src/shared/**` | Integrador (los agentes piden cambios; pueden **añadir** componentes nuevos en `shared/ui/` si lo reportan) |
| `frontend/e2e/**`, `scripts/perf-*` | Agente QA (ola 3) |

Endpoints de S1 que necesiten un cambio: pedirlo al integrador.

## Olas
- **Ola 0:** S2-00 migración `chrono` → `time` (agente de migración, toda la parte Rust).
- **Ola 1 (paralela, tras ola 0):** Agente DB (S2-01 migraciones + S2-02 seed) · Agente dominio (S2-03) · Agente frontend editor (S2-07 con datos simulados que siguen este contrato) · Agente frontend catálogo (S2-08 con datos simulados).
- **Ola 2:** Agente backend catálogo (S2-04) · Agente backend horarios (S2-05, S2-06) · integrador: enrutado, OpenAPI, `gen:api`.
- **Ola 3:** frontends conectan a la API real · Agente QA (S2-09: e2e, axe, carga 900, carrera de edición concurrente) · Cierre integrador (S2-10).

## Definition of Done por agente
Como S1: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, tests de tu crate (o `npm run lint/typecheck/test/build`). Pruebas obligatorias por área: dominio con casos límite y una prueba de propiedad (sin solapes tras validar); backend con permisos por ámbito (404/403), CSRF, conflicto de revisión, trigger de inmutabilidad, auditoría en la misma transacción y rollback de la operación en bloque; frontend accesible por teclado y sin depender solo del color. Reporta: archivos, pruebas ejecutadas con resultados reales, lo no hecho, dudas. No inventes reglas de AquaService; ante la duda, lo más conservador y reportarlo.

## Precisiones del contrato (integrador, tras ola 1)
1. `POST /schedules` → 201 `{version, skipped:[{employee_id, employee_name, work_date?, code}]}`; `code` ∈ `employee_not_in_unit`, `date_outside_period`.
2. Listados de catálogos y `GET /schedules`: **array** sin paginar (volúmenes acotados).
3. Toda mutación acepta `reason?`, incluidos los PATCH de plantillas y calendarios.
4. PATCH `/scheduling/calendars/{id}` `{name?, timezone?, hours?, effective_from? (obligatorio si hay hours), exceptions? (reemplaza la lista completa), revision, reason?}`. PATCH de plantillas: `activities?` reemplaza la lista.
5. Los `code` de catálogos no se editan tras crearse (identidad estable).
6. Errores 400 por fila: `fields[].field` con forma `activities[i].start_time`, `hours[i].opens_at`, `exceptions[i].on_date`. Para `validation_failed` de turnos, `findings[]` usa los `field` del dominio (`range`, `activities[i]`) y `fields[]` puede omitirse.
7. Dominio (`aquaplan_core::schedule`): `employee_not_in_unit` y `date_outside_period` los genera el servidor; la apertura se pasa como `Option<Opening>` (`Closed` distinto de "sin calendario" = `None`); `/coverage` filtra por `work_date` y toma `from/to` de `opening_for` (día cerrado → `blocks: []`). Respuesta `/coverage`: `{date, opening: {start,end}|null, block_minutes, blocks:[…]}`.
8. Errores de BD (agente DB, ver cabecera de `0008_schedules.sql`): SQLSTATE `AQ001` version_not_editable → 409, `AQ002` date_outside_period → 400, `AQ003` actividad fuera del turno/plantilla → 400, `AQ004` zona inválida → 400; violaciones de EXCLUDE (`23P01`) en turnos → 409 `shift_overlap`.
9. **Cambio de reglas (ADR-033, confirmado por Alan):** pasan a **error**: `outside_opening_hours`, `closed_day`, `meal_minutes_mismatch` (incluye almuerzo partido en varios bloques: nuevo código `meal_split`), `paid_minutes_mismatch`. Se **elimina** la validación de descanso (`break_minutes_mismatch`): el descanso de 15 min es retribuido y lo toma el gestor libremente, no se planifica. Siguen como aviso: `no_work_profile`. La semilla no planifica descansos y no genera turnos con errores (los borradores sembrados deben poder guardarse tal cual).
