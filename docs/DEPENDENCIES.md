# Catálogo de reutilización y licencias
v0.1 · Investigación preliminar del 18/12/2026 a partir de repositorios/documentación pública consultada durante definición. Declaraciones de licencia orientativas de upstream; no verificación de una versión instalada, dependencias transitivas, scripts, modelos, assets, marcas o servicios. Estado CANDIDATA salvo stack elegido. Ningún paquete instalado ni benchmark ejecutado. Seleccionar solo piezas necesarias.

| Pieza / fuente primaria | Licencia declarada/candidata | Uso y alcance | Decisión |
|---|---|---|---|
| [Axum](https://github.com/tokio-rs/axum/blob/main/LICENSE) | MIT | API Rust | Elegido conceptualmente |
| [Tokio](https://github.com/tokio-rs/tokio) | MIT, verificar revisión | Runtime async | Candidata base |
| [SQLx](https://github.com/transact-rs/sqlx) | MIT OR Apache-2.0 | Postgres y migraciones | Candidata base |
| [Vite PWA](https://github.com/vite-pwa/vite-plugin-pwa/blob/main/LICENSE) | MIT | PWA y servicio worker | Candidata |
| [TanStack Table](https://github.com/TanStack/table/blob/main/LICENSE) | MIT | Organizar grilla, filtros/agrupación | Prioritaria |
| [TanStack Virtual](https://github.com/TanStack/virtual) | MIT, verificar upstream/version | Virtualización horizontal/vertical | Prioritaria; test 900 |
| [dnd-kit](https://github.com/clauderic/dnd-kit) | MIT | Reordenar/arrastrar con teclado | Fase editor |
| [shadcn/ui](https://github.com/shadcn-ui/ui/blob/main/LICENSE.md) | MIT | Componentes originales adaptados, sin copiar tema entero | Prioritaria |
| [React Big Calendar](https://github.com/bigcalendar/react-big-calendar/blob/master/LICENSE) | MIT | Calendario personal | Evaluar |
| [FullCalendar](https://fullcalendar.io/license) | MIT estándar; Premium comercial de pago | Vista recurso/timeline premium NO libre | Evitar Premium sin licencia |
| [ECharts](https://github.com/apache/echarts/blob/master/LICENSE) | Apache-2.0 | Series, heatmaps | Prioritaria |
| [React Flow](https://github.com/xyflow/xyflow) | MIT base, verificar paquetes/pro | Organigrama visual | Opcional posterior |
| [Lucide](https://github.com/lucide-icons/lucide) | Verificar ISC/MIT y notices | Iconos | Candidata |
| [Motion](https://github.com/motiondivision/motion) | Verificar paquete y licencia (base candidata MIT) | Motion complejo, no funciones premium sin autorización | Evaluar tras CSS |
| [Calamine](https://github.com/tafia/calamine/blob/master/Cargo.toml) | MIT | Valores de Excel/ODS | Evaluar con archivos |
| [umya-spreadsheet](https://github.com/MathNya/umya-spreadsheet) | MIT | Estilos y lectura/escritura XLSX | Evaluar colores/formato condicional |
| [rust_xlsxwriter](https://github.com/jmcnamara/rust_xlsxwriter/blob/main/Cargo.toml) | MIT OR Apache-2.0 | Exportación nueva XLSX | Evaluar si no cubre anterior |
| [Polars](https://github.com/pola-rs/polars) | MIT, partes Apache-2.0; verificar features | ETL/analítica si justifica tamaño | No obligatorio |
| [Augurs](https://github.com/grafana/augurs) | MIT OR Apache-2.0 | Series, ETS/MSTL/Prophet, anomalías | Experimental, upstream advierte madurez/estabilidad |
| [good_lp](https://github.com/rust-or/good_lp/blob/main/Cargo.toml) | MIT | Modelado LP/MILP Rust | Benchmark |
| [HiGHS](https://ergo-code.github.io/HiGHS/stable/installation/) | MIT base / Apache-2.0 según build | Resolver MILP | Benchmark con features explícitas |
| [OR-Tools](https://github.com/google/or-tools/blob/stable/LICENSE) | Apache-2.0 | CP-SAT referencia, Python/C++ si necesario | Alternativa; no binding Rust oficial equivalente |
| [Playwright](https://github.com/microsoft/playwright) | Apache-2.0 | E2E Chrome/Edge y pruebas | Prioritaria dev |
| [Testcontainers Rust](https://github.com/testcontainers/testcontainers-rs) | MIT OR Apache-2.0 | DB real aislada tests | Candidata dev |
| [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) | MIT OR Apache-2.0 | Licencias, fuentes y avisos Rust | Prioritaria dev |

También verificar PostgreSQL, React, TypeScript, Vite, librerías auxiliares, runtimes de contenedores, fuentes/iconos y herramientas npm antes de fijar versiones. No asumir licencia del repositorio = licencia de todos sus productos. El uso comercial no implica ausencia de obligaciones: preferir MIT/Apache/BSD/ISC; GPL/LGPL/MPL/AGPL y licencias duales requieren revisión específica según integración, distribución y uso; no asumir que son prohibidas ni compatibles automáticamente. No utilizar código sin licencia verificable, no comercial o premium sin compromiso aprobado. Conservar notices/atribuciones y obligaciones aplicables de la revisión. Revisar Docker Desktop/alternativas según política corporativa.

## Skills externas
- [Supabase Postgres Best Practices](https://github.com/supabase/agent-skills/tree/main/skills/supabase-postgres-best-practices): MIT declarada con archivo upstream. Usar principios PostgreSQL donde apliquen; no compromete hosting Supabase.
- [Vercel React Best Practices](https://github.com/vercel-labs/agent-skills/tree/main/skills/react-best-practices): MIT declarada; verificar licencia de revisión concreta (incidencia sobre archivo faltante: https://github.com/vercel-labs/agent-skills/issues/334). Solo React/Vite; descartar reglas Next.js.
- [OpenAI Playwright](https://github.com/openai/skills/tree/main/skills/.curated/playwright): licencia Apache-2.0 en directorio de skill; inspeccionar scripts y permisos. Complementa E2E, no sustituye tests persistentes.
No instalar automáticamente skills, hooks, scripts ni agentes externos. Revisar contenido completo, versionar copia aprobada, verificar licencia, evitar instrucciones que transmitan información o cambien permisos; no confiar en contenido obtenido de datos.

## Procedimiento de adopción
1. Definir problema y alternativa interna más simple.
2. Verificar repo oficial, mantenimiento, issues, versiones, licencia exacta y notices; deps transitivas/feature flags, CVEs, build, tamaño, telemetría y red. No usar ramas flotantes para producción.
3. Probar un spike pequeño con datos sintéticos, métricas y criterio de rechazo. Grilla: 900 empleados y selector semanal; Excel: estilos, fechas y export; solver: factibilidad y tiempo; motion: reduced motion y latencia.
4. Aprobar con Alan/IT cuando proceda; lockfiles, inventario SPDX/SBOM, THIRD_PARTY_NOTICES.md con material efectivamente incorporado. Registrar versión/hash, finalidad, licencias, fecha, resultado, propietario, obligaciones y alternativa.
5. CI: cargo-deny licenses/advisories/sources, escaneo equivalente npm, revisión humana; no confiar en un único linter. No autoactualizar producción. Eliminar dependencia si no agrega valor.
