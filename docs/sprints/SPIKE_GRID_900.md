# S1-13 — Spike de rendimiento de rejilla (900 / 2000 empleados)

Spike **desechable**. No es funcionalidad de horarios ni define reglas de AquaService: los datos son sintéticos arbitrarios (PRNG con semilla; categorías "Actividad A/B/C", "Pausa", "Ausencia"; horas 08:00–19:00). Código en `frontend/src/features/schedule-spike/` (`ScheduleSpikePage` exportado desde `index.ts`; lo monta el integrador).

## Qué se construyó
- Generador determinista (mulberry32) de N empleados × 7 días, 0–1 turno/día, 3–6 segmentos/turno, agrupados en "Unidad sintética" de 25.
- Rejilla `role="grid"` con `@tanstack/react-virtual` (virtualización de filas; en vista día también de columnas, 44 × 15 min), cabecera y columna de nombre fijas (`position: sticky`), scroll propio, grupos plegables, leyenda con patrón + código de letra (A/B/C/P/X) + `aria-label`/`title` textual en cada celda, roving tabindex con flechas/Home/End/PageUp/PageDown/Ctrl+Home/Ctrl+End, `aria-rowcount`/`aria-colcount` reales.
- Panel "Mediciones": generación, primer render pintado (rAF + macrotarea), nodos DOM de la rejilla (actual/máx), `longtask` (nº, máx, total), botón "Scroll automático" (4000 px/s, de arriba abajo; registra duración, frames, frame máximo y frames > 50 ms).

## Método de medición
- Build de producción **aparte** (`vite build` con config y entry temporales en el scratchpad, que importan la página del repo; no se tocó ningún archivo ajeno ni `frontend/dist`) servido con `vite preview` en 127.0.0.1:4179. Medición con `@playwright/test` (ya instalado) controlando el navegador, un solo run por combinación (sin repeticiones ni mediana: **n = 1**).
- Flujo: cargar página (900 por defecto) → seleccionar N y vista → esperar 800 ms → leer generación/primer render/nodos → pulsar "Scroll automático" → leer long tasks y frames al terminar.
- "Primer render" = desde que termina la generación hasta el primer frame pintado tras el commit (en un cambio de N/vista dentro de la página, no carga en frío).

## Entorno
- Hardware: Apple M1 (`machdep.cpu.brand_string`), 8 GiB RAM (`hw.memsize` = 8589934592), macOS 27.0 (Darwin 27.0.0).
- Navegador: **Chromium headless shell 160.0.8195.19** (caché de Playwright ya presente, sin instalar nada). En /Applications **no hay Chrome ni Edge**; solo Brave 159.1.101.63, que no se usó. El headless shell renderiza por software (SwiftShader), sin GPU: no representa un Chrome/Edge de escritorio de un equipo CEX.

## Resultados MEDIDOS (n = 1 por fila)
| Viewport | N | Vista | Gen (ms) | Primer render (ms) | Nodos DOM (tras carga / máx en scroll) | Long tasks (nº / máx ms) | Scroll auto (ms) | Frame máx (ms) | Frames >50 ms | Scroll horizontal de página |
|---|---|---|---|---|---|---|---|---|---|---|
| 1366×768 | 900 | semana | 4.5 | 5.1 | 891 / 1250 | 0 / 0 | 7361 | 16.8 | 0 | 0 |
| 1366×768 | 900 | día | 4.3 | 19.4 | 920 / 1182 | 1 / 56 | 7359 | 16.8 | 0 | 0 |
| 1366×768 | 2000 | semana | 8.0 | 4.1 | 831 / 1250 | 0 / 0 | 16476 | 16.8 | 0 | 0 |
| 1366×768 | 2000 | día | 8.5 | 24.0 | 920 / 1182 | 0 / 0 | 16469 | 166.6 | 1 | 0 |
| 1920×1080 | 900 | semana | 4.5 | 3.7 | 1209 / 1606 | 1 / 55 | 7291 | 16.8 | 0 | 0 |
| 1920×1080 | 900 | día | 4.7 | 26.6 | 1560 / 1928 | 1 / 64 | 7281 | 16.8 | 0 | 0 |
| 1920×1080 | 2000 | semana | 8.5 | 4.9 | 1163 / 1619 | 0 / 0 | 16395 | 50.0 | 0 | 0 |
| 1920×1080 | 2000 | día | 8.3 | 23.8 | 1560 / 1928 | 0 / 0 | 16386 | 116.7 | 1 | 0 |

(Frames totales ≈ 60/s: 435–442 a 900 empleados, 976–988 a 2000.) Los nodos DOM no crecen con N: dependen del viewport, no de la plantilla.

Otras comprobaciones medidas: navegación por teclado en navegador real (60 × ↓ y 9 × → desde la primera fila lleva el foco a la fila 61, columna 7 con su `aria-label` textual; Ctrl+End lleva el foco a la última fila (índice 935 de 936 ítems)). Tests vitest/jsdom (6, verdes): generador determinista y acotado; con 900 empleados `aria-rowcount` = 937 (900 + 36 grupos + cabecera) y `aria-colcount` = 8 con **< 60 filas** en DOM; vista día 45 columnas aria con cabeceras renderizadas < 45; plegar un grupo reduce `aria-rowcount` y el tabindex 0 es único.

## Limitaciones (qué NO está medido)
- **Una sola máquina, un solo navegador (headless, software rendering), n = 1** por combinación; los valores aislados (p. ej. frame máx 166.6 ms, long tasks de 55–64 ms) pueden ser ruido de arranque o de compilación del navegador y no se han repetido. No hay percentiles.
- **No medido**: Chrome/Edge reales con GPU en el hardware CEX; memoria/heap; INP de interacciones; scroll con rueda/trackpad real; lector de pantalla (solo se verificaron roles/atributos ARIA, no la experiencia con NVDA/VoiceOver); zoom 200 %; `prefers-reduced-motion` (el spike no anima).
- La carga de datos real (red, JSON de 900×7 turnos, deserialización) y la edición/arrastre/selección múltiple/panel lateral/conflictos **no** están incluidas; solo se mide render y scroll de una rejilla de solo lectura con celdas simples. El editor real (I03) tendrá celdas más complejas y estado compartido.
- La generación (4–9 ms) es en memoria y no representa el coste de una consulta al backend.
- El "scroll automático" por `scrollTop` no es idéntico al scroll del usuario (no ejerce el compositor igual).

## Recomendación (basada en lo medido + criterio; lo segundo se indica como estimación)
1. **¿Basta TanStack Virtual para la rejilla del editor (I03)?** Para el alcance del spike (render de solo lectura, 900 y 2000 empleados, semana y día), **sí**: el DOM se mantiene en ~1000–1900 nodos independientemente de N, sin long tasks relevantes (≤1 de ~60 ms por run) y sin scroll horizontal de página (medido). Sticky para cabecera/columna de nombre y `scrollMargin`/`rangeExtractor` (mantener la celda activa montada para el roving tabindex) funcionaron sin librería adicional. **Estimación, no medida**: la edición (selección, drag, panel) añadirá coste por celda; conviene repetir este benchmark con el editor real y en Chrome/Edge con GPU antes de congelar I03. Se recomienda mantener la regla de "no más de ~2000 nodos y 0 long tasks > 100 ms" como criterio de regresión (propuesta, no requisito confirmado).
2. **¿TanStack Table aporta algo dentro de la rejilla?** No se usó ni se necesitó: las celdas son posicionadas por geometría (tiempo × empleado), no son una tabla de filas/columnas de datos con ordenación, filtro o paginación. Dentro de la rejilla de horarios añadiría una capa de modelo (column defs, row models) sin beneficio claro; **estimación**, no medida. Sí tiene sentido en tablas de datos (equipos, auditoría, administración) donde ordenar/filtrar/columnas visibles aporta valor; ahí puede combinarse con Virtual si hay cientos de filas.
3. Detalles a vigilar en I03: filas de grupo con `aria-expanded`, `aria-label` largos por celda en vista día (44 × filas; el coste de atributos no se midió por separado), y que `estimateSize` variable por tipo de fila exige `measure()` al plegar (implementado).

## Cómo repetir manualmente
1. El integrador monta `ScheduleSpikePage` en una ruta temporal (p. ej. `/spike`), `npm run build && npm run preview` en `frontend/`.
2. En Chrome/Edge reales (1366×768 y 1920×1080), abrir DevTools > Performance si se desea, elegir N (900/2000) y vista, pulsar "Scroll automático" y copiar el panel "Mediciones" (repetir ≥ 5 veces y usar la mediana).
3. Comandos de hardware: `sysctl -n machdep.cpu.brand_string hw.memsize`.
