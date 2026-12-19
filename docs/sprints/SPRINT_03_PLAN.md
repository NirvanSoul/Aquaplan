# Sprint 3 — Plan de ejecución y contratos compartidos (borrador)

Autorizado por Alan el 2026-12-19 ("cuando el agente que sigue trabajando termine, procede con los demás sprints"). Contrato entre agentes; sigue vigente lo de `SPRINT_01_PLAN.md` y `SPRINT_02_PLAN.md` salvo lo que aquí se amplía. Si una tarea requiere cambiarlo, el agente se detiene y lo reporta.

## Objetivo
I04 — Versiones y publicación simulada. Planificación (Bea) publica un borrador sin errores; para cambiar un horario publicado crea un borrador a partir de él, lo edita y lo vuelve a publicar (ADR-030/032), y el anterior queda sustituido sin perderse. Se pueden comparar dos versiones y revertir (revertir = nuevo borrador copiado de una versión anterior). Cada gestor ve su propio horario publicado. Sin notificaciones reales ni integración externa: "publicación simulada" dentro de AquaPlan. BIBLE: SCH-02 (completo salvo edición colectiva), AUTH (gestor ve su horario), AUD-01.

Fuera de alcance: notificaciones por correo/Teams, flujo de revisión por un segundo aprobador (no confirmado; el estado `in_review` existe pero su uso queda PENDIENTE), ausencias (I05), exportación .xlsx (bloqueada por Q01/decisión de librería).

## Reglas (confirmadas)
- ADR-030/032: solo quien tenga `schedule.publish` (rol Planificación en la semilla) publica y crea borradores a partir de un publicado.
- ADR-033: no se publica un borrador con **errores**; los avisos se muestran y se exigen reconocer (checkbox + motivo opcional) al publicar.
- BUSINESS_RULES §Ciclo: publicado se cambia con nueva revisión auditada; revertir crea nueva revisión, no borra el pasado; un escenario (`kind='scenario'`) **nunca** se publica.

## Esquema (agente DB, migraciones 0010+)
- Trigger de transiciones en `schedule_versions` (cierra la debilidad detectada en S2: la app no puede devolver un publicado a borrador): permitidas `draft→in_review`, `in_review→draft`, `draft→published`, `in_review→published`, `published→superseded`, `draft→discarded`, `in_review→discarded`. Cualquier otra → SQLSTATE `AQ005` `invalid_status_transition`. `scenario` no puede pasar a `published` (`AQ006`).
- `schedule_versions`: columnas `published_at`, `published_by`, `superseded_by_version_id`, `published_note`.
- Permiso nuevo `schedule.publish` (planning). `schedule.read_own` (agent, supervisor) para ver su propio horario publicado.

## API (agentes backend)
| Método y ruta | Permiso | Descripción |
|---|---|---|
| POST `/schedules/{id}/publish` `{revision, acknowledge_warnings: bool, reason?}` | schedule.publish en la unidad | Bloquea con 409 `has_blocking_findings` si hay errores (devuelve `findings`), 409 `warnings_not_acknowledged` si hay avisos y no se reconocen. En una transacción: marca como `superseded` los publicados de la misma unidad cuyo periodo se solape y que sean base o anteriores, publica éste, auditoría. Bajo `pg_advisory_xact_lock` por unidad. |
| POST `/schedules/{id}/derive` `{label, reason?}` | schedule.publish | Crea borrador copia de un publicado (o de cualquier versión para "revertir"), `base_version_id = id`. |
| GET `/schedules/{a}/diff/{b}` | schedule.read | Diferencias por empleado y día: `added`, `removed`, `changed` (antes/después de horas y actividades). |
| GET `/me/schedule?from=&to=` | schedule.read_own | Turnos publicados del empleado vinculado al usuario; 404 si el usuario no tiene empleado. Solo datos propios. |

## Frontend
- Editor: botón "Publicar" (con `schedule.publish`) → diálogo con resumen de errores/avisos, checkbox de reconocimiento, motivo; "Crear borrador a partir de este" en publicados; banner de "sustituido por…".
- Pantalla de comparación de versiones (dos selectores, tabla por empleado/día con cambios marcados por texto e icono, no solo color).
- "Mi horario": vista semanal propia para gestores (móvil primero, accesible).
- Historial de versiones de una unidad/periodo (cadena `base_version_id`).

## QA
Carrera de publicación concurrente (dos publicaciones del mismo periodo → una gana, la otra 409), transiciones prohibidas en BD, gestor no ve horarios ajenos (404), escenario no publicable, diff correcto con 900 personas, e2e del ciclo completo.
