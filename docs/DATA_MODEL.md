# Modelo relacional propuesto
v0.1 · No DDL definitivo hasta inspeccionar Excel y acordar reglas. PostgreSQL. Entidades en snake_case, IDs internos estables (UUID propuesto), FKs y vigencias. IDs corporativos externos únicos por origen cuando existan; no usar nombre como identidad. Timestamps UTC, calendarios con zona IANA y fecha local. Versionar datos de planificación y catálogos con cambios efectivos. No almacenar contraseñas corporativas ni datos médicos.

## Diagrama conceptual
```mermaid
erDiagram
  ORGANIZATIONAL_UNITS ||--o{ ORGANIZATIONAL_UNITS : parent
  ORGANIZATIONAL_UNITS ||--o{ TEAMS : contains
  EMPLOYEES ||--o{ TEAM_MEMBERSHIPS : joins
  TEAMS ||--o{ TEAM_MEMBERSHIPS : includes
  EMPLOYEES ||--o{ CONTRACTS : has
  EMPLOYEES ||--o{ EMPLOYEE_SKILLS : holds
  SKILLS ||--o{ EMPLOYEE_SKILLS : defines
  SCHEDULE_VERSIONS ||--o{ SHIFT_ASSIGNMENTS : contains
  EMPLOYEES ||--o{ SHIFT_ASSIGNMENTS : works
  SHIFT_ASSIGNMENTS ||--o{ ACTIVITY_ASSIGNMENTS : divides
  ACTIVITIES ||--o{ ACTIVITY_ASSIGNMENTS : defines
  EMPLOYEES ||--o{ ABSENCES : has
  SHIFT_ASSIGNMENTS ||--o{ SWAP_REQUEST_ITEMS : refers
  SWAP_REQUESTS ||--o{ SWAP_REQUEST_ITEMS : contains
  FORECAST_RUNS ||--o{ CALL_FORECASTS : produces
  FORECAST_RUNS ||--o{ STAFFING_REQUIREMENTS : informs
```

## Tabla de entidades y claves funcionales
| Entidad | Campos conceptuales (además de ID, auditoría cuando proceda) | Invariantes |
|---|---|---|
| organizational_units | parent_id, code, name, kind, active/effective_from/to | Jerarquía sin ciclos, archivar, código estable, niveles arbitrarios |
| teams | unit_id, name, valid_from/to | Unit vigente |
| employees | external_id/source, display_name, status | Separar identidad de login; mínimo dato |
| team_memberships | employee_id, team_id, validity, primary | Relación histórica; una principal si política |
| unit_memberships | employee_id, unit_id, role_id, validity | Asignación primaria y otras autorizadas |
| team_supervisors | team_id, employee_id, validity | Supervisores también empleados; horario propio |
| employment_roles | code, name | Cargo no equivale a permiso |
| contracts | employee_id, weekly_minutes, profile_id, effective range | No vigencias incompatibles; cambios no reescriben pasado |
| skills / employee_skills | code, employee_id, validity, autorizaciones | Competencias por unidad/canal |
| channels / activities | code, name, channel_id nullable, counts_as_capacity, category | Separar descanso de trabajo y llamadas |
| unit_channels | unit_id, channel_id, skill_id, validity | Canal habilitado |
| calendars / operating_hours | zone_id, weekday, opening/closing, exceptions, effective range | Horario configurable, festivos |
| work_profiles / break_policies | jornada_min, break_min, paid/included si confirmado, placement, window, scope, validity | No asumir 8h netas; duración y ventana validada |
| planning_rules / rule_versions | rule_type, typed_params, scope, priority, effective range, author | Reglas tipadas, no código arbitrario editable |
| schedule_versions | unit/period, scenario_id, status, base_version, published_at/by, revision | Publicación explícita, snapshots o revisiones reproducibles |
| shift_templates | code, start/end local, profile_id, break policy | Diferenciar patrón de asignación real |
| shift_assignments | version_id, employee_id, start/end, modality, row_revision | Sin solape incompatible en una versión |
| activity_assignments | shift_assignment_id, activity_id, unit/channel, start/end | Dentro del turno, no doble capacidad, actividad de descanso identificada |
| absences | employee_id, category, start/end, status | Motivo operativo mínimo; acceso restringido |
| operational_events | target, type, effective_at, recorded_at, actor, payload mínimo | Append-only lógico; corrections explícitas |
| users / roles / permissions / user_scopes | employee_id, issuer/sub, role, permission, scope, validity | Identidad única, autorización servidor |
| swap_requests / swap_request_items | initiator, counterpart, status, due, assignment IDs/revisions, policy version | Consentimiento y cambios vinculados a versiones |
| request_approvals | request_id, user_id, decision, timestamp, request_revision | Idempotencia y evidencia |
| notifications / outbox | entity_id, recipient, type, status, dedupe_key, attempts | Entrega reintentable independiente |
| import_batches / import_rows | checksum, source_name, schema_version, row, status, errors, provenance | Staging, dedupe, retención mínima de datos |
| call_history | source, unit/queue/channel, interval_start/end, inbound, answered, abandoned, AHT_seconds, observed_at, quality | Distinguir 0 de null; preservar definición y revisión |
| customer_portfolio | date, geography, unit, customers, observed_at, source | Agregado; compatible con corte temporal |
| weather_observations / weather_forecasts | provider, location/grid, valid_at, issued_at/available_at, variables, units, source | Separar real/reanálisis de forecast |
| forecast_runs / call_forecasts | model_version, as_of, dataset_version, horizon, unit, interval, expected, lower/upper opcional | Versionado e inmutabilidad lógica |
| staffing_requirements | forecast_run_id, unit/channel, interval, method, parameters, required, uncertainty | Unidades y entradas trazables |
| simulation_runs / optimization_runs | baseline version, constraints, input hash, solver version, seed, status, objective, output | No altera publicado; reproducible |
| audit_logs | actor, action, scope, entity, before/after minimizado, correlation_id, reason, timestamp | Protección contra modificación no autorizada |

Los nombres son candidatos. Simplificar tras inspección: no crear tablas redundantes para una misma relación. Descansos pueden ser una actividad (preferido) en vez de tabla adicional. Usar estados enumerados para invariantes técnicos; catálogos configurables para etiquetas operativas.

## Importación y calidad
1. Analizar localmente hojas, encabezados, celdas fusionadas, fechas Excel, fórmulas/cache, colores directos/condicionales, leyenda, formatos, filas ocultas, turnos y metadatos. No ejecutar macros. Archivo descartado se etiqueta escenario.
2. Perfilado: número filas, columnas, claves, nulos, duplicados, rangos, categorías no mapeadas, unidades, total llamadas/horas, cobertura fechas. Distinguir 2026 incompleto y no inventar días.
3. Guardar checksum y versión del parser; staging con errores por fila y mapa configurado. No almacenar copia completa sensible en logs.
4. Vista previa y reconciliación; importación validada transaccional, idempotente por fuente/clave/versión. Ningún dato inválido se convierte en cero automáticamente.
5. Exportación .xlsx nueva con revisión, fecha, unidad, leyenda y totales; conservar Excel original fuera del repo.
6. Misma tubería para histórico y fixtures, pero listas/datasets/entornos diferenciados.

## Integridad y concurrencia
Índices iniciales en FKs, (employee, period), (unit, interval), (request,status), vigencia y claves de importación; confirmar con EXPLAIN. Restricciones únicas y exclusión/rangos donde corresponda (considerar extensiones autorizadas). No depender de checks cliente. Lock de filas y ámbito de cobertura o aislamiento serializable para swaps; reintentos limitados, idempotency key. Migraciones SQLx versionadas; rollback/backup probado antes de cambio destructivo. Mantener fixture de 900 empleados y datos sintéticos reproducibles.
