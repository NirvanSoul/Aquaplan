# Registro de decisiones (ADR ligero)
v0.1 · 2026-12-18
Cada entrada futura debe incluir fecha, ID, estado, decisión, alternativa, evidencia, responsable de aprobación, efectos y documentos afectados. No reescribir decisiones históricas; sustituir mediante nueva entrada.

| ID | Estado | Decisión / razón |
|---|---|---|
| ADR-001 | Decisión de proyecto | PWA, acceso sin instalación; React/TS/Vite propuesto para simplicidad. |
| ADR-002 | Decisión de proyecto | Rust como backend, PostgreSQL local desde inicio; futuro hosting por definir. |
| ADR-003 | Decisión de proyecto | Organigrama jerárquico y políticas configurables; conservar vigencias/histórico. |
| ADR-004 | Decisión de proyecto | Separar contrato, turno, actividad, disponibilidad, demanda y capacidad. |
| ADR-005 | Propuesta | Horarios con precisión de minutos, rejilla de optimización 15 min, métricas 30 min. |
| ADR-006 | Decisión de proyecto | Diseño minimalista, motion sutil, tokens y accesibilidad. |
| ADR-007 | Propuesta | HiGHS/OR-Tools/alternativas: benchmark antes de elegir optimizador. |
| ADR-008 | Decisión de proyecto | Excel staging y exportación; PostgreSQL es fuente de verdad de AquaPlan, no sustituye sistema oficial sin autorización. |
| ADR-009 | Decisión de proyecto | Validación histórica sin fuga temporal y piloto paralelo 2027. |
| ADR-010 | Pendiente | Hosting, autenticación de producción, políticas de autorización y fuentes reales. |
| ADR-011 | Pendiente | Interpretación exacta del descanso de 8 h respecto a la capacidad de llamadas; no fijar hasta confirmación. |
| ADR-012 | Propuesta | Catálogo de dependencias y skills revisadas, no instalación masiva. |

Las preguntas Q01–Q12 de BIBLE.md son el backlog de decisiones; añadir resolución cuando se confirme.

## Entradas 2026-12-18 (cierre Sprint 0, aprobadas por Alan)
Origen: revisión `SPRINT_00_REVIEW.md`. Alan aprobó las propuestas de la revisión ("de lo demás que propones me parece bien") y aclaró la regla del almuerzo. Responsable de aprobación: Alan.

| ID | Estado | Decisión / razón | Sustituye / afecta |
|---|---|---|---|
| ADR-013 | CONFIRMADO (Alan) | El almuerzo de 60 min de las jornadas de 8 h **no es retribuido**: se separa una hora y se continúa con la jornada. Las 8 h son de trabajo efectivo; la presencia total es de 9 h (ej. 08:30–17:30). Derivado de C05 + ADR-013, pendiente de confirmar por Bea: 6 h de trabajo (llamadas) con el almuerzo intercalado según necesidad operativa, y 2 h finales de otros canales → 6 h netas de llamadas, no 5. | Sustituye la lectura "almuerzo dentro de 8 h" de BIBLE C05/§5 y el ejemplo de BR-03; resuelve en parte ADR-011. BIBLE/BUSINESS_RULES pendientes de actualizar por Alan. Ventana exacta del almuerzo sigue PENDIENTE (Q03). |
| ADR-014 | Decisión de proyecto | PostgreSQL nativo en desarrollo (18.x compilado desde fuente oficial en `~/.aquaplan-tools/pg18`, fuera del repo, por no haber gestor de paquetes ni permisos de administrador); contenedores opcionales, nunca obligatorios; tests de BD con `sqlx::test`. | Matiza ARCHITECTURE (Docker Compose) y DEPENDENCIES (Testcontainers). |
| ADR-015 | Decisión de proyecto | Axum sirve el frontend compilado desde el mismo origen; en desarrollo, proxy de Vite. | ARCHITECTURE §PWA |
| ADR-016 | Decisión de proyecto | Sesiones de servidor en PostgreSQL con cookie HttpOnly/SameSite=Strict (Secure fuera de localhost); sin tokens en el navegador. Identidad demo solo con `APP_ENV=development` y `DEMO_AUTH=true`; el servidor no arranca en otro caso. | SECURITY_QA |
| ADR-017 | Decisión de proyecto | Contrato OpenAPI generado desde Rust (utoipa), versionado en `contracts/openapi.json`; tipos TS generados (openapi-typescript), no editados a mano. | ARCHITECTURE §Límites |
| ADR-018 | Decisión de proyecto | Vigencias como rangos semiabiertos `[)` con `EXCLUDE USING gist` (btree_gist). Bitemporalidad completa descartada: tiempo de registro vía auditoría/eventos. | DATA_MODEL |
| ADR-019 | Decisión de proyecto | Jerarquía temporal en `org_unit_links(unit_id, parent_id, valid_during)`; verificación de ciclos por CTE recursivo bajo `pg_advisory_xact_lock`. | DATA_MODEL |
| ADR-020 | Decisión de proyecto | Roles de BD separados (`aquaplan_migrator` DDL, `aquaplan_app` DML); la app no puede hacer UPDATE/DELETE sobre `audit_logs`. | SECURITY_QA |
| ADR-021 | Decisión de proyecto | Workspace Rust de 3 crates (`core` puro, `server`, `tools`); futuros `forecast`/`optimizer` como crates propios. Modelo de plantilla: `team_memberships` con rol (supervisor = rol), `unit_authorizations` para movilidad; `job_positions` (cargo) ≠ `access_roles` (permiso). | ARCHITECTURE, DATA_MODEL |
| ADR-022 | Decisión de proyecto | Service worker/PWA offline diferido (I11 o a petición); el S1 entrega SPA, que ya cumple C10. | UI-01, T16 |
| ADR-023 | Decisión de proyecto | Aplicación de swaps (I07): `pg_advisory_xact_lock` ordenado por (unidad, fecha local) + `FOR UPDATE` ordenado + comprobación de revisión. | BUSINESS_RULES §Intercambio |
| ADR-024 | Propuesta (decidir en S2) | Plan vigente modificado por *change sets* auditados + snapshots inmutables por periodo. | SCH-02, SWAP-01 |
| ADR-025 | Decisión de proyecto | Roadmap: I01 se divide en I01a (entorno/plataforma) e I01b (inventario real, sujeto a Q01). Se adelantan AUTH-01, AUD-01 y el fixture de 900 al Sprint 1. | ROADMAP |
| ADR-026 | Decisión de proyecto | Valores por defecto: npm; fixtures con nombres genéricos; chrono + chrono-tz; React Router; shadcn/ui + Tailwind con tokens CSS; tokens de color con variantes accesibles (contraste verificado). | DEPENDENCIES, DESIGN_SYSTEM |

## Entradas 2026-12-19 (inicio Sprint 2, autorizado por Alan; diseño a validar por Alan)
Origen: `docs/sprints/SPRINT_02_PLAN.md`. Alan autorizó el Sprint 2 sobre la propuesta de `SPRINT_01_REPORT.md` §8.

| ID | Estado | Decisión / razón | Sustituye / afecta |
|---|---|---|---|
| ADR-027 | Decisión de proyecto | `chrono`/`chrono-tz` (sin mantenimiento: RUSTSEC-2026-0543/0555) → `time` 0.3 (MIT/Apache-2.0; soporte nativo en sqlx 0.9 y utoipa 6). `jiff` descartado por ahora: sqlx 0.9.1 no lo soporta y utoipa 6 solo admite jiff 0.2. Las conversiones de zona IANA las hace PostgreSQL; zona de la organización por `APP_TIMEZONE`, sin zona fija en el código. | ADR-026 (chrono + chrono-tz) |
| ADR-028 | Decisión de proyecto (validar Alan) | Resuelve ADR-024 en parte: cada versión de horario es una instantánea completa de unidad + periodo; solo `draft` es editable y la BD impide modificar los demás estados (trigger). Cambiar un plan publicado = borrador derivado por copia (`base_version_id`) y nueva publicación; diferencias calculadas entre versiones. *Change sets* para cambios puntuales sobre el plan vigente (incidencias, swaps) se deciden en I05/I07. | ADR-024 |
| ADR-029 | Decisión de proyecto (validar Alan) | Turnos en hora local de pared (`work_date` + `start_time`/`end_time`) según el calendario de la unidad; sin turnos que crucen medianoche en S2. Las reglas de jornada (minutos retribuidos, almuerzo, descanso) se comparan contra perfiles configurables y generan **avisos**, no bloqueos (BR-07); solo los errores de integridad bloquean. | DATA_MODEL (shift_assignments, work_profiles) |
| ADR-030 | CONFIRMADO (Alan, 2026-12-19) | Un horario publicado **puede editarse**, pero solo por Planificación (Bea). Se asigna como permiso del rol (`schedule.edit_published`), no a una persona por nombre. Cada cambio conserva el historial (quién, cuándo, antes/después, motivo), como exige BUSINESS_RULES §Ciclo. Mecanismo (edición directa con revisión auditada o borrador automático y republicación) PENDIENTE de elegir por Alan; se implementa en S3 con la publicación. | Matiza ADR-028 |
| ADR-031 | CONFIRMADO (Alan, 2026-12-19) | Los turnos se expresan en **hora local de España** (`Europe/Madrid`). Pendiente confirmar si también aplica a ATC Portugal (Portugal va una hora por detrás). | ADR-029 |
| ADR-032 | CONFIRMADO (Alan, 2026-12-19) | Mecanismo de ADR-030: para cambiar un horario publicado, Planificación crea un borrador a partir de él, lo edita y lo publica (opción b; coincide con ADR-028). | ADR-030 |
| ADR-033 | CONFIRMADO (Alan, 2026-12-19) | (1) No hay llamadas fuera de la franja de apertura del calendario: actividad con capacidad fuera de apertura o turno en día cerrado → **error que bloquea**. (2) El almuerzo es siempre un único bloque no retribuido de la duración del perfil (60 min en la jornada de 8 h): falta, duración distinta o partido → **error**; por tanto los minutos retribuidos deben coincidir con el perfil → **error**. (3) El descanso de 15 min es **retribuido** y lo toma cada gestor libremente: **no se planifica** ni se valida en el turno. Los valores siguen en perfiles y calendarios configurables (no constantes). Ausencias parciales (I05) justificarán jornadas reducidas cuando existan. | Sustituye en parte ADR-029 (avisos) y BR-07 para estas reglas; resuelve la duda del descanso de BR-02 |
| ADR-034 | CONFIRMADO (Alan, 2026-12-19) | Alan aporta los Excel reales de 2026 (horarios y reporte diario) en `Excels/` (ignorada por Git; el repositorio es público) e indica usar la plantilla de **diciembre 2026** como fuerza operativa para escenarios realistas en el entorno local. Datos reales solo en la máquina local y en `aquaplan_dev`; nunca en Git, tests, capturas públicas ni agentes de apoyo (que trabajan con estructuras y datos sintéticos). Diccionario de datos en `Excels/_analisis/` (local). Responde en parte Q01. | AGENTS.md (datos reales), Q01 |
