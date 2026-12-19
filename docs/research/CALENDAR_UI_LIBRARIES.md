# Investigación: librerías para calendario/timeline de recursos, UI y gráficos
Fecha de consulta: 2026-12-19. Solo lectura de información pública (registro npm, API pública de GitHub, archivos LICENSE). No se instaló nada ni se envió información del proyecto. Estado: PROPUESTA; no sustituye el "Procedimiento de adopción" de docs/DEPENDENCIES.md (falta spike con 900 filas sintéticas y aprobación de Alan).

## 1. Resumen ejecutivo
- **Timeline de recursos (1ª opción): `@event-calendar/react` (vkurko/calendar), MIT.** Es la única opción mantenida, MIT y con vistas `resourceTimeline*` incluidas en el paquete libre, con wrapper React oficial (v5.22.0, nov-2026; peer `react>=18`).
- **Riesgo principal: no hay virtualización de filas.** El autor lo confirmó en el issue #691 (cerrado 2026-11-19): "Please hold off on a row virtualization PR. Row heights depend on event layout". La v5.21.0 eliminó un elemento por celda recurso-día (ahora 1 columna por día y 1 fila por recurso), pero **no hay evidencia publicada con 900 filas → NO VERIFICADO**. Hay que hacer un spike (ver §6) antes de comprometerse.
- **Fallback:** timeline propio (filas virtualizadas con TanStack Virtual, ya en uso; barras posicionadas por CSS/canvas) + `@dnd-kit/react` o `@dnd-kit/core` para arrastrar/redimensionar. Más trabajo, control total del rendimiento y la accesibilidad. react-calendar-timeline queda como 2º fallback (ver tabla).
- **Componentes:** shadcn/ui + `radix-ui` (MIT, activos, compatibles con Tailwind v4/React 19).
- **Gráficos necesidad vs planificado:** Apache ECharts 6.x (Apache-2.0), importando módulos sueltos (tree-shaking); fallback Recharts (MIT).
- **Skills:** no instalar ninguna automáticamente; ver §5 (sí a Supabase Postgres como copia revisada; Vercel React con reservas; no a OpenAI Playwright).

## 2. Comparativa de calendarios / timelines

| Candidata | Licencia (archivo verificado) | Última versión / fecha npm | Actividad GitHub (push) | React 19 | Timeline de recursos en versión libre | Virtualización 900 filas | Teclado/a11y | Veredicto |
|---|---|---|---|---|---|---|---|---|
| **@event-calendar/core + /react** | MIT, https://raw.githubusercontent.com/vkurko/calendar/master/LICENSE (2026-12-19) | 5.24.2 / 2026-12-18 (react 5.24.2) | 2026-12-18, releases casi semanales, 2.3k estrellas | Peer `react>=18` (no declara explícito 19; NO VERIFICADO en runtime) | **Sí**: `resourceTimelineDay/Week/Month/Year` y `resourceTimeGrid*` (plugin ResourceTimeline); drag/resize/selección táctil; sin capa de pago visible | **No** (sin virtualización de filas, issue #691); NO VERIFICADO con 900 | Eventos con `eventClick` son botones focusables (Enter/Space), `aria-label` en cabeceras; navegación completa por teclado de la rejilla: NO VERIFICADO | **1ª opción, condicionada a spike** |
| FullCalendar | Estándar MIT (https://raw.githubusercontent.com/fullcalendar/fullcalendar/main/LICENSE.md, 2026-12-19). `@fullcalendar/resource-timeline` 6.1.22: "SEE LICENSE IN LICENSE.md" = **Premium tri-licenciado** (comercial de pago / CC BY-NC-ND / AGPLv3) https://fullcalendar.io/license | react 7.2.0 / 2026-12-17; resource-timeline 6.1.22 / 2026-10-16 | Muy activo, 20.8k estrellas | Peer `^17 \|\| ^18 \|\| ^19` | **No**: resource-timeline es Premium (confirmado en npm + licencia + plugin index). En v7 no se encontró versión libre: NO VERIFICADO | Premium | Bueno | **Excluida** (comercial/AGPL) |
| Schedule-X | MIT (https://raw.githubusercontent.com/schedule-x/schedule-x/main/LICENSE) | calendar 4.9.2 / 2026-11-25; react 4.1.0 / 2026-01-21 | Muy activo | Peer React ^19 OK | **No**: "Resource scheduler" aparece marcado con estrella (premium) en la documentación de vistas; versión libre solo da vistas día/semana/mes | n/a | n/a | **Excluida** para timeline de recursos (útil solo como calendario personal) |
| react-calendar-timeline | MIT (https://raw.githubusercontent.com/namespace-ee/react-calendar-timeline/master/LICENSE.md) | `latest`=0.30.0-beta.4 / 2025-10-29; `beta`=0.30.0-beta.19 / 2026-07-24 | push 2026-11-18, 2.2k estrellas, beta prolongada | Peer `^18 \|\| ^19.0.0-rc` | Sí (grupos = recursos, items arrastrables/redimensionables con interactjs) | No documentado; DOM por grupo; NO VERIFICADO | Sin teclado documentado | **2º fallback** (beta, interactjs fijo en 1.10.27, issues abiertos de empaquetado CSS/interactjs) |
| vis-timeline | Apache-2.0 OR MIT (https://github.com/visjs/vis-timeline/blob/master/LICENSE.md, SPDX confirmado) | 8.6.1 / 2026-12-18 | Muy activo | Sin wrapper React oficial; issues abiertos de React 18 y build Vite | Sí (groups) | Issues abiertos de rendimiento con muchos datos (#379) | Limitada | No recomendada (imperativa, peers múltiples incl. moment/hammerjs, tamaño sin comprimir 78 MB en paquete) |
| planby | **Licencia propia "Custom License - All Rights Reserved"** (https://raw.githubusercontent.com/karolkozer/planby/master/LICENSE): sin derecho de sublicencia/redistribución; npm = "Custom License" aunque versiones antiguas decían MIT | 2.1.0 / 2026-08-23 | Activo | peer React >=19 | Es un EPG/TV guide, no scheduler laboral | Virtualiza | n/a | **Excluida** (no OSS permisiva) |
| Toast UI Calendar | MIT (https://raw.githubusercontent.com/nhn/tui.calendar/main/LICENSE) | 2.1.3 / 2022-08-16 | **Repositorio archivado**, push 2024-06-24 | wrapper peer react>=16.8 | Sin vista de recursos | n/a | n/a | **Excluida** (abandonada) |
| react-big-calendar | MIT (https://raw.githubusercontent.com/jquense/react-big-calendar/master/LICENSE; repo ahora bigcalendar/react-big-calendar) | 1.20.0 / 2026-06-01 | push 2026-06-01, 8.7k estrellas | Peer incluye 19 | Soporta `resources` solo en vistas día/semana (columnas); **sin timeline horizontal por recurso** | DOM completo | Teclado parcial | Solo calendario personal de 1 usuario; no para 900 filas |
| react-timeline-scheduler | MIT (npm) | 1.2.1 / 2026-11-11 | NO VERIFICADO | Peer React 19, tailwind ^4 | Scheduler timeline | NO VERIFICADO | NO VERIFICADO | Proyecto pequeño/desconocido; deps framer-motion, zustand, react-icons. Descartada salvo revisión |
| Bryntum Scheduler(Pro) | Comercial (el paquete npm `@bryntum/schedulerpro` es un stub, 2 KB) | 8.0.1 | - | - | Pago | - | - | **Excluida** (comercial) |
| DHTMLX Scheduler/Gantt | GPL o comercial (según su documentación; NO VERIFICADO en esta sesión) | - | - | - | - | - | - | **Excluida** (GPL/comercial) |

Notas de bundle: `@event-calendar/core` desempaquetado ~644 KB (incluye runtime Svelte 5 compilado; dep `svelte ^5.61.1`) y el wrapper React ~14 KB; tamaño minificado/gzip: NO VERIFICADO (medir en el spike). Licencias de dependencias transitivas de Event Calendar: solo `svelte` (MIT, a verificar en el spike con `license-checker`).

## 3. Sistema de componentes, gráficos y drag and drop

| Pieza | Licencia | Versión / fecha | Estado | Recomendación |
|---|---|---|---|---|
| shadcn/ui (CLI `shadcn`) | MIT https://raw.githubusercontent.com/shadcn-ui/ui/main/LICENSE.md | CLI 4.24.1 / 2026-12-04; repo push 2026-12-19, 131k estrellas | Docs oficiales de Tailwind v4 + React 19 | **Adoptar** como copia de código fuente en repo (componentes propios, sin dependencia runtime salvo Radix, `class-variance-authority`, `clsx`, `tailwind-merge`: verificar). No ejecutar el CLI sin revisar lo que escribe |
| radix-ui / @radix-ui/* | MIT (npm) | radix-ui 1.9.1 / 2026-12-17 | Activo, peer React 19 | Base accesible (diálogos, popovers, tabs, menús, combobox con cmdk/Popover). Importar paquetes individuales |
| Apache ECharts | Apache-2.0 https://raw.githubusercontent.com/apache/echarts/master/LICENSE | 6.1.0 / 2026-05-19; push 2026-12-15 | Activo, 68k estrellas | **1ª opción** gráficos (barras/líneas necesidad vs planificado, heatmap por intervalo de 30 min). Importar solo módulos usados (`echarts/core`); tamaño paquete 60 MB desempaquetado, bundle real depende del tree-shaking |
| echarts-for-react | MIT https://raw.githubusercontent.com/hustcc/echarts-for-react/master/LICENSE | 3.1.0 / 2026-11-17 | Peer echarts hasta ^6, React >=16 | Opcional; un hook propio de ~30 líneas evita la dependencia |
| Recharts | MIT (npm) | 3.11.3 / 2026-11-29 | Activo | **Fallback** (más simple, deps: redux-toolkit, immer, react-redux; 9 MB desempaquetado) |
| visx | MIT | 4.0.0 / 2026-06-11; push 2026-06-22 | Mantenimiento menor | Solo si se quiere un gráfico a medida (p. ej. la fila "necesidad vs planificado" alineada pixel a pixel con el timeline) |
| @dnd-kit/react | MIT https://raw.githubusercontent.com/clauderic/dnd-kit/master/LICENSE | **0.5.4 / 2026-12-12** (pre-1.0), repo push 2026-12-18 | Reescrita activa; sensores puntero/ratón/táctil/teclado, ARIA y live regions | Para el fallback propio. `@dnd-kit/core` 6.3.1 (2024-12-05) es estable pero sin releases desde entonces; elegir por spike. Lo ya anotado en DEPENDENCIES (dnd-kit) sigue válido |

## 4. Recomendación

1. **Timeline de recursos:** `@event-calendar/react` + plugin ResourceTimeline, tras un spike aprobado (criterio de rechazo sugerido: >100 ms por interacción de scroll/clic o >1,5 s de render inicial con 900 filas x 1 día x ~4 eventos/fila en Chrome de un equipo CEX típico; sin pérdida de teclado). Mitigaciones si falla: agrupar por equipo con filas colapsadas (`resourceExpand`), paginar/filtrar por grupo, reducir `duration`, o pasar al fallback.
2. **Fallback:** timeline propio con TanStack Virtual (filas, y columnas si se necesita semana) + dnd-kit. Ya alineado con DEPENDENCIES.md ("Virtualización horizontal/vertical; test 900"). Es lo que garantiza 900 filas y teclado completo (modelo ARIA grid), a costa de implementar arrastre/redimensión/solapes. 2º fallback: react-calendar-timeline (beta).
3. **Componentes:** shadcn/ui sobre Radix.
4. **Gráficos:** ECharts (+ hook propio); fallback Recharts.
5. **Calendario personal de 1 persona (opcional, vista "mi día"):** el mismo Event Calendar (`timeGridDay`/`listWeek`), sin añadir react-big-calendar.

## 5. Skills de agente (no instalar; revisión sobre archivos públicos, 2026-12-19)

| Skill | Licencia verificada | Contenido / scripts / red | Útil | Instalar |
|---|---|---|---|---|
| Vercel React Best Practices (`vercel-labs/agent-skills/skills/react-best-practices`) | Frontmatter `license: MIT` y el README del repo; **el directorio y la raíz no tienen archivo LICENSE** (raíz 404; incidencia abierta #334 https://github.com/vercel-labs/agent-skills/issues/334). Repo sin licencia detectada por GitHub (`null`) | Solo Markdown: SKILL.md (7 KB), REFERENCE.md (108 KB), 70 reglas en `rules/`, `metadata.json`. Sin scripts. Revisé SKILL.md y busqué curl/wget/.env/settings/chmod/sudo/eval en las reglas: sin coincidencias salvo código de ejemplo. Reglas `server-*`, `async-api-routes`, `bundle-dynamic-imports (next/dynamic)` son Next.js/RSC → no aplican | Parcial (rerender-*, js-*, rendering-*, bundle-barrel-imports, client-*) | **No por ahora**: licencia no demostrable por archivo. Alternativa: usar solo como lectura puntual, o esperar a que añadan LICENSE y vendorizar un subconjunto (rerender/js/rendering) con commit fijado |
| Supabase Postgres Best Practices (`supabase/agent-skills/skills/supabase-postgres-best-practices`) | MIT en frontmatter y repo con LICENSE en la raíz (HTTP 200; GitHub detecta MIT). El directorio del skill no contiene su propio LICENSE | SKILL.md (3 KB) + CHANGELOG + `references/` (33 reglas .md: índices, RLS, bloqueos, particionado, pooling...). Sin scripts ni red. Solo enlaces de documentación | **Sí** para migraciones/índices/RLS/bloqueos; ignorar lo específico de Supabase | **Sí**, como copia revisada y fijada por commit en el repo (no auto-instalar). Registrar versión 1.1.1, commit y MIT con la LICENSE raíz |
| OpenAI Playwright (`openai/skills/skills/.curated/playwright`) | Apache-2.0: LICENSE.txt + NOTICE.txt en el directorio (derivado de microsoft/playwright-cli, Apache-2.0). El repo raíz figura sin licencia detectada | SKILL.md, `scripts/playwright_cli.sh` (wrapper: `exec npx --yes --package @playwright/cli playwright-cli "$@"` → **descarga y ejecuta un paquete npm sin versión fijada en cada uso**), referencias cli.md/workflows.md (incluye `eval`/`run-code`), rutas específicas de Codex (`$CODEX_HOME`). Sin exfiltración explícita, pero el comando `open <url>` y `eval` pueden mandar datos o navegar a sitios arbitrarios y el skill ordena preferir CLI sobre `@playwright/test` | Poco: el proyecto ya usa Playwright (@playwright/test, Apache-2.0) y el skill desaconseja archivos de test persistentes | **No** (riesgo de cadena de suministro por `npx --yes` sin pin; redundante). Usar `@playwright/test` con versión fijada |
| Anthropic `frontend-design` (`anthropics/skills/skills/frontend-design`) | LICENSE.txt Apache-2.0 en el directorio (repo sin licencia detectada a nivel raíz) | Solo SKILL.md. Orientado a diseño "distintivo/arriesgado" tipo marketing; contradice AGENTS.md ("Diseño sobrio, denso, sin adornos de marketing") | Bajo | **No** (o solo extractos sobre calidad base: foco visible, reduced motion) |
| Vercel `web-design-guidelines` (`vercel-labs/agent-skills/skills/web-design-guidelines`) | Mismo problema de licencia que react-best-practices (repo sin LICENSE) | SKILL.md + `references/command.md` fijado por commit y SHA-256, instruye "no obtener reglas de la red". Es auditoría de UI/a11y | Sí (revisión a11y de UI) | **Pendiente**: misma condición de licencia. Revisar `references/command.md` completo antes de adoptar (NO REVISADO en esta sesión) |
| shadcn skills | `shadcn-ui/ui/skills/` existe (p. ej. `migrate-radix-to-base`) | NO REVISADO | Sin evidencia de necesidad | No |

Regla general (AGENTS.md): las skills son guías de procedimiento, no fuentes de hechos ni permisos.

## 6. Spike propuesto (antes de adoptar; datos 100% sintéticos)
1. 900 personas sintéticas (nombre, color), vista día (06:00–22:00), 3–6 bloques/persona (turno, descanso, formación), selector semanal.
2. Medir en Chrome/Edge: tiempo de render inicial, scroll vertical (fps), long tasks, memoria, nº de nodos DOM; tamaño de bundle gzip.
3. Probar: búsqueda y salto a persona (foco), clic para abrir panel del día, arrastre/redimensión con ratón y teclado, lectura con lector de pantalla, `prefers-reduced-motion`.
4. Fila "necesidad vs planificado" cada 30 min alineada a la columna de tiempo (ECharts o fila propia).
5. Registrar en DEPENDENCIES.md versión/hash, licencias transitivas (`license-checker` o equivalente) y resultado; aprobar con Alan.

## 7. Riesgos
- Event Calendar es mantenido principalmente por una persona (vkurko); el riesgo de dependencia única se mitiga fijando versión y manteniendo el fallback documentado.
- Sin virtualización de filas: 900 filas pueden degradar el DOM; las alturas de fila dependen de la disposición de eventos (motivo del autor para no virtualizar).
- API/versionado: salto reciente (5.21 cambió `dayCellContent` en resourceTimeline; 5.22 añadió wrapper React hace menos de un mes) → fijar versión exacta y revisar CHANGELOG en cada actualización.
- Tailwind v4 + CSS del calendario: posibles conflictos de estilos; encapsular con variables CSS.
- Accesibilidad de rejilla de timeline completa por teclado: no demostrada en ninguna librería; probable trabajo propio (roving tabindex, aria-grid).
- dnd-kit/react es 0.x: API puede cambiar.
- FullCalendar Premium y planby: no usar por licencia; no copiar código de ellos.
- Páginas npm/GitHub consultadas sin autenticación; datos de popularidad y fechas pueden cambiar. Varias afirmaciones de a11y se basan en el README, no en pruebas.

## 8. Fuentes consultadas (2026-12-19)
- npm registry: `registry.npmjs.org/<paquete>` (versiones, fechas, licencias, peers).
- GitHub API pública: metadatos de repos, releases, issues #691 (vkurko/calendar), #334 (vercel-labs/agent-skills).
- https://github.com/vkurko/calendar (README, CHANGELOG), https://fullcalendar.io/license, https://schedule-x.dev/docs/calendar/views, raw LICENSE de cada repo (URLs en tablas).
