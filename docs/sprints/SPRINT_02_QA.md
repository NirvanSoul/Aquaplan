# Sprint 2 — QA (S2-09)

Agente QA, 2026-12-19. Solo datos sintéticos. Todo se ejecutó contra una base **aparte** (`aquaplan_test`, resembrada con `--reset`, 900 personas) y puertos 8081/8082; no se tocó `aquaplan_dev` ni el servidor de desarrollo del puerto 8090. Los procesos arrancados se pararon por PID.

## Qué se añadió
- `frontend/e2e/schedules.spec.ts` (14 pruebas): lista y apertura del borrador, rejilla con filas, editar por teclado (Enter) y persistir tras recargar, dos ediciones inválidas bloqueadas (quitar almuerzo en 8 h; actividad fuera de 08:30–18:30), edición en bloque (3 celdas, reemplazo), vista de día con cobertura, panel de hallazgos `no_work_profile`, exportación CSV (descarga con «DATOS SINTÉTICOS»), crear borrador por copia y descartarlo, catálogo (crear, editar con revisión, conflicto de revisión, desactivar), supervisor solo lectura, agente sin acceso, y concurrencia con dos contextos (conflicto de revisión).
- `frontend/e2e/schedules-security.spec.ts` (5): CSRF (11 mutaciones sin cabecera -> 403 `csrf_header_missing`), ámbito del supervisor (404/403), agente 403, inyección de fórmulas CSV (`= + - @` -> prefijo `'`), errores sin trazas internas.
- `frontend/e2e/schedules-a11y.spec.ts` (4): axe WCAG 2.0/2.1 A+AA en /horarios (+ diálogo), editor semana / panel de edición abierto / vista de día, barra de bloque, /configuracion/planificacion (4 pestañas + formulario).
- `frontend/e2e/helpers.ts`: helpers añadidos (`seededDraftId`, `openEditor`, `personCell`, `API`, `CSRF`).
- `scripts/e2e.sh` reescrito: usa `aquaplan_test` (variable `AQUAPLAN_E2E_DB`), resiembra **al empezar**, rechaza `aquaplan_dev` salvo `AQUAPLAN_E2E_ALLOW_DEV=1`, aborta si el puerto está ocupado (no para servidores ajenos), para solo su PID y detecta el Chromium headless en caché. (`README_DEV.md` aún dice que muta `aquaplan_dev`: lo debe actualizar el integrador.)
- `scripts/perf-schedules.sh` (driver), `scripts/perf-api.mjs`, `scripts/perf-frontend.mjs`.

## Resultados reales
- `scripts/e2e.sh` completo (servidor de desarrollo `target/debug`): **34 pruebas, 32 pasan, 2 fallan** (las 2 de axe, hallazgo A11Y-1). Las 20 de S1 + 12 de S2 (funcional/seguridad) pasan.
- `scripts/check.sh` (completo, sin omitir nada): **EXIT 0, «TODO EN VERDE»** (fmt, clippy, cargo test —todos ok—, cargo-deny con advisories, tipos generados, typecheck, lint, format, 72 tests vitest, build, licencias, secretos).

## Accesibilidad (axe, serious/critical)
- **A11Y-1 (serious, `label-content-name-mismatch`, WCAG 2.5.3):** las celdas `role=gridcell` de la rejilla semanal (`ScheduleGrid.tsx`) tienen `aria-label` («Persona 0001, lunes …: turno 08:30-17:30, presencial…») que no contiene el texto visible (`08:30–17:30` con raya, `P`/`R`). 95 nodos en la vista inicial. Sin violaciones en: /horarios y su diálogo, panel de edición abierto, vista de día, /configuracion/planificacion (4 pestañas y formulario). La barra de bloque solo falla por A11Y-1.

## Rendimiento (servidor release, `scripts/perf-schedules.sh`, 40 peticiones por endpoint tras 5 de calentamiento, secuencial, loopback)
Personal visible en la raíz: **876** (no 900: 24 de los 900 sembrados no están en el subárbol/fecha). El fixture «contrato» de 7 días × 876 con T8 son 6 132 turnos (6 132 × 3 = 18 396 actividades).

| Endpoint | clean (4 380 turnos) p50 / p95 | stress 876×7 (6 132 turnos) p50 / p95 | Objetivo p95 |
|---|---|---|---|
| GET /schedules/{id} | 151 / 154 ms (2,9 MB) | 417 / 456 ms (4,5 MB) | < 300 ms |
| GET /findings | 149 / 150 ms | 419 / 425 ms | < 300 ms |
| GET /coverage | 32 / 32 ms | 62 / 62 ms | — |
| GET /export.csv | 154 / 155 ms | 420 / 424 ms | — |
| Bulk 876×5 replace (5 repeticiones) | 762–884 ms | 1 458–1 504 ms | < 3 s |

Las cifras varían con la carga de la máquina (otras tareas en paralelo): una ejecución anterior dio 307/311 ms (stress). **El objetivo p95 < 300 ms NO se cumple de forma fiable con el fixture de 6 132 turnos; el bulk sí (≤ 1,5 s).**
- **PERF-1 (causa localizada):** casi todo el tiempo es la consulta de actividades de `load_shifts` (`scheduling/support.rs`, `WHERE a.shift_id = ANY($1::uuid[])`): `EXPLAIN ANALYZE` 347 ms (bitmap sobre el índice GiST `activity_assignments_shift_id_tsrange_excl`, 6 132 sondeos) frente a **7,9 ms** con `JOIN shift_assignments s ON s.id = a.shift_id WHERE s.version_id = $1` (hash join) en la misma base. El borrador sembrado (datos contiguos) tarda 39 ms; los creados por bulk/por copia, 150–420 ms. Findings, export y detalle comparten `load_shifts`. Comentario del código («evita un plan inestable») apunta al JOIN equivocado; no se probó a cambiar el código (no es mío).
- Frontend (Chromium headless shell, 1366×768), fixture clean: primera celda de la rejilla a 445–748 ms desde el inicio de navegación (≈ 0,8 s en reloj), 0 tareas largas, **1 787 nodos DOM** (1 322 en la rejilla; 20–25 filas y 133 celdas virtualizadas de 876 filas), heap 13 MB; desplazamiento vertical de 34 614 px en 3 s: fotogramas p50 16,7 / p95 16,7 ms, máx 16,8, **0 > 50 ms**; 60 flechas abajo: ≤ 2 fotogramas (32 ms); vista de día 124 ms; filtro de texto 230 ms.
- **PERF-2 (frontend, caso extremo):** con el fixture stress (5 525 hallazgos) el DOM sube a **57 322 nodos** (1 854 en la rejilla; el resto es `FindingsPanel`, que pinta todos los hallazgos sin virtualizar), primera celda a 0,87–1,27 s, tarea larga de 230–330 ms, cambio a vista de día **3,1–3,3 s** y filtro de texto **2,8–2,9 s** (el panel se re-renderiza entero en cada cambio de estado del editor). El desplazamiento sigue fluido (0 fotogramas > 50 ms). Con ≤ 50 hallazgos no se manifiesta.

## Seguridad (todas pasan)
CSRF ausente -> 403 `csrf_header_missing` en 11 rutas de mutación; supervisor de otra unidad: lista vacía, GET/findings/coverage/export.csv -> 404, mutaciones 403/404, crear y escribir catálogo 403; agente: `GET /schedules` 403 (`GET /schedules/{id}` da 404, no 403), catálogo 403; CSV: notas `=1+1`, `+SUM(A1)`, `-2+3`, `@cmd` salen como `'=1+1`… y la cabecera lleva BOM y «DATOS SINTÉTICOS»; sondeos con UUID mal formado, fechas basura, cuerpos inválidos y SQL en parámetros: ningún 5xx ni traza/SQL/ruta de fichero en las respuestas.

## Errores y observaciones (no corregidos)
1. **A11Y-1** (arriba): `ScheduleGrid.tsx`, `aria-label` de `gridcell` no contiene el texto visible. Esperado: el nombre accesible incluye «08:30–17:30» (o quitar `aria-label` y usar `aria-describedby`).
2. **PERF-1** (arriba): `GET /schedules/{id}`, `/findings`, `/export.csv` p95 ≈ 310–455 ms con 6 132 turnos creados por bulk; objetivo < 300 ms. Reproducir: `scripts/perf-schedules.sh` (con `AQUAPLAN_PORT` libre).
3. **PERF-2** (arriba): `FindingsPanel` sin virtualizar; conviene limitar/virtualizar y `memo`.
4. **BULK-1 (decisión de producto):** `POST /schedules/{id}/shifts/bulk` persiste turnos que el guardado individual rechazaría (ADR-033: errores `closed_day`, `paid_minutes_mismatch`, `meal_minutes_mismatch`): aplicar T8 a 876 personas × 7 días creó 6 132 turnos con 5 490 errores (fin de semana cerrado, perfil de 6 h con plantilla de 8 h) sin `skipped`. Esperado según ADR-033: no poder guardar errores, o que el bulk los omita/informe. A confirmar si es intencional (la UI los muestra después como hallazgos).
5. **ERR-1 (bajo):** UUID mal formado en la ruta (`/schedules/not-a-uuid`, `/findings`) devuelve `400 text/plain` con el mensaje del extractor («Invalid URL: Cannot parse `id` with value `not-a-uuid`: UUID parsing failed…»), sin la envoltura JSON `{error:{code,message,correlation_id}}`. No hay traza ni dato interno, pero no sigue el contrato de errores.
6. **AUTHZ-1 (informativo):** con cuerpo vacío/ inválido (`{}`), los POST de `shifts` y de catálogo responden 400 antes de comprobar permiso (el extractor JSON va antes que la autorización). Con cuerpo válido responden 403/404 correctamente. Puede confirmar la forma del cuerpo a un usuario sin permiso; riesgo bajo.
7. **QA-S2-01 (no reproducible ya):** en una compilación anterior del frontend, buscar «Persona 0002»…«0010» (filas 2–10) y hacer clic en una celda provocaba la pantalla «Unexpected Application Error! Cannot read properties of undefined (reading 'index')» en `ScheduleGrid` (`rowV.getVirtualItems()` devolvía un elemento `undefined`; sospecha: `rowExtractor` añade `active.row` sin acotarlo a `employees.length`). Tras una recompilación posterior (el fichero se modificó durante la sesión) ya no se reproduce; queda la prueba de regresión en `schedules.spec.ts`. Conviene que el equipo frontend lo confirme revisando `rangeExtractor`.

## Qué no se ejecutó
- Navegadores distintos de Chromium headless shell (no hay Chrome/Edge instalado); sin pruebas visuales ni de impresión; sin lector de pantalla real (solo axe).
- Perfil de rendimiento sobre un servidor `debug` (el e2e usa debug; las cifras de rendimiento son release).
- Pruebas de carga concurrente (las mediciones son secuenciales); no se probó PostgreSQL con el volumen de ≥ 10 000 turnos por bulk (límite del contrato) ni cambio de hora (ADR-029).
- `GET /schedules` con muchas versiones; PATCH de calendarios/perfiles/plantillas por la UI (solo actividades).
- Los fixtures usan 876 personas visibles, no 900 exactos.
