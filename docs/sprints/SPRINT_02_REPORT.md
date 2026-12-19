# Sprint 2 — Informe de cierre

Fecha: 2026-12-19 · Estado: **entregado (demo local con datos sintéticos)** · Plan: `SPRINT_02_PLAN.md` · QA: `SPRINT_02_QA.md`

## Objetivo y resultado
Planificación crea, copia y edita borradores de horario de hasta 900 personas (rejilla semanal y vista de día), con actividades, almuerzo no retribuido, plantillas, edición en bloque, validación en servidor de reglas **confirmadas** por Alan, concurrencia optimista, auditoría y exportación CSV. Catálogos (actividades, perfiles de jornada, plantillas, calendarios) editables sin código. BIBLE: SCH-01 (sin vista mes), SCH-02 (parcial: borrador/copia/descarte), SCH-03, IMP-02 (solo exportación CSV).

## Decisiones (DECISIONS.md)
- ADR-027: `chrono`/`chrono-tz` → `time`; zona por `APP_TIMEZONE` resuelta en PostgreSQL.
- ADR-028/032: versiones como instantáneas; solo `draft` editable (trigger de BD); cambiar un publicado = borrador derivado + publicación (S3).
- ADR-029/031: hora local de pared, **hora de España** (pendiente: ATC Portugal).
- ADR-030: solo Planificación edita/publica publicados (permiso de rol).
- ADR-033 (confirmado por Alan): llamadas fuera de franja, día cerrado, almuerzo (falta/duración/partido) y minutos retribuidos ≠ perfil → **error que bloquea**; el descanso de 15 min es retribuido y **no se planifica**. Aviso solo: persona sin perfil de jornada.

## Entregables
- Backend: migraciones 0007–0009 (catálogos, horarios, permisos; SQLSTATE `AQ001`–`AQ004`), dominio `aquaplan_core::schedule`, API `/scheduling/*` y `/schedules/*` (33 rutas en el contrato), extractor `ApiPath` con errores JSON.
- Seed: catálogo demo, 2 plantillas, perfiles, calendario L–V 08:30–18:30, borrador de la semana con 4 380 turnos sin errores y 5 personas sin perfil (aviso).
- Frontend: `/horarios` (versiones), `/horarios/:id` (editor virtualizado, teclado, edición en bloque, vista de día con cobertura por bloques, panel de hallazgos), `/configuracion/planificacion`.
- QA: 14 + 5 + 4 especificaciones e2e nuevas, scripts de rendimiento, `e2e.sh` aislado en `aquaplan_test`.

## Pruebas ejecutadas por el integrador (resultados reales)
- `scripts/check.sh` completo, sin omisiones: **TODO EN VERDE** (fmt, clippy, cargo-deny incl. advisories, tipos generados al día, lint, typecheck, build, licencias, secretos).
- Rust: 125 tests (core 53, tools 13, server 59) + 1 de rendimiento ignorado por defecto.
- Frontend: 75 tests vitest.
- E2E (Chromium headless en caché): **34/34**, incl. axe sin violaciones serias/críticas.
- Humo manual contra el servidor con el rol real `aquaplan_app`: borrador sembrado sin errores (25 avisos esperados), PUT + conflicto de revisión 409, cobertura, CSV.

## Rendimiento (release, equipo de desarrollo)
| Medida | Resultado | Objetivo |
|---|---|---|
| GET versión (900 personas, 9 000 turnos) | p95 86 ms | < 300 ms |
| GET hallazgos | p95 55 ms | < 300 ms |
| Bulk 900 × 5 | 0,63 s | < 3 s |
| Editor: primera celda / cambio a vista día / filtro (≈5 500 hallazgos) | 0,6–0,7 s / 135 ms / 223 ms | — |

## Defectos encontrados por QA y corregidos
BULK-1 (bulk y copia guardaban turnos que la regla prohíbe), PERF-1 (consulta con plan genérico lento), PERF-2 (panel de hallazgos sin virtualizar: 57 000 nodos → 1 961), A11Y-1 (nombre accesible ≠ texto visible), ERR-1 (errores de ruta sin formato JSON), QA-S2-01 (fallo de la rejilla tras filtrar).

## Limitaciones y riesgos
- **Interfaz:** Alan la encuentra saturada y poco amigable → propuesta de sprint de diseño con librerías con licencia antes de más pantallas.
- Sin navegador real con GPU, lector de pantalla ni carga concurrente; e2e en build debug.
- Turnos que cruzan medianoche no soportados; zona de ATC Portugal pendiente.
- La app aún podría cambiar el estado de una versión publicada → trigger de transiciones planificado en S3.
- AUTHZ-1 (menor): cuerpo JSON inválido devuelve 400 antes de comprobar permisos.
- Ausencias parciales (I05) necesarias para jornadas reducidas puntuales.
- Repositorio GitHub público con documentación interna (decisión de Alan).

## Dependencias añadidas
`time` 0.3.55 (MIT OR Apache-2.0); eliminadas `chrono`, `chrono-tz`. Ninguna npm nueva.

## Horas
No medibles con fiabilidad; trabajo de 1 integrador + 7 agentes. Pendiente registrar el tiempo de revisión de Alan.

## Siguiente sprint
Sprint 3 (I04): publicación, borrador desde publicado, comparación de versiones, "Mi horario" y trigger de transiciones (`SPRINT_03_PLAN.md`, borrador). En paralelo, propuesta de sprint de diseño. Entradas necesarias de Alan: referencias visuales; si hay paso de revisión antes de publicar; si se avisa a los gestores al publicar.
