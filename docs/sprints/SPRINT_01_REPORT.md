# Sprint 1 — Informe de cierre

**Fecha:** 2026-12-18 · **Estado:** listo para validación por Alan; demo pendiente · **Datos:** exclusivamente sintéticos.
Plan y contratos: [SPRINT_01_PLAN.md](SPRINT_01_PLAN.md). Revisión previa: [SPRINT_00_REVIEW.md](../../SPRINT_00_REVIEW.md). Decisiones: DECISIONS ADR-013…026.

## 1. Objetivo y resultado
**Objetivo:** esqueleto vertical local: organización jerárquica configurable con historial, plantilla sintética de 900, identidades demo con autorización por ámbito en servidor, auditoría de cada mutación y spike de rejilla 900 × 7.

**Resultado:** objetivo cumplido con una condición abierta (advisories de `chrono`, §5). Requisitos BIBLE cubiertos: ORG-01, ORG-02 (parcial: equipos y supervisores con vigencia; competencias fuera), WF-01 (parcial: sin contratos ni actividades autorizadas), AUTH-01, AUD-01, UI-01 (parcial: SPA sin service worker, ADR-022), QA-01.

## 2. Qué se entregó
| Área | Entregable |
|---|---|
| Entorno | PostgreSQL 18.7 nativo (loopback :5433), roles `aquaplan_migrator`/`aquaplan_app`, `scripts/db.sh`, `scripts/dev.sh`, `scripts/e2e.sh`, `scripts/check.sh`, `README_DEV.md` (arranque en 4 pasos) |
| Esquema | 6 migraciones: organización temporal (`org_unit_links` con EXCLUDE), plantilla, identidad/sesiones, auditoría append-only garantizada por permisos de BD, roles/permisos demo |
| Dominio (`aquaplan-core`) | Vigencias `[)`, jerarquía temporal, detección de ciclos en cualquier fecha futura, rechazo de movimientos que pisarían cambios programados |
| API (`aquaplan-server`) | 14 rutas: salud, login demo, `/me`, unidades (crear/editar/mover/archivar/consultar a fecha), equipos, empleados paginados con búsqueda, auditoría. Sesión por cookie HttpOnly/SameSite=Strict, CSRF por cabecera, errores estructurados con `correlation_id`, contrato OpenAPI generado (`contracts/openapi.json`) |
| Fixtures (`aquaplan-tools`) | Seed determinista 50/200/900 con histórico (unidad archivada, movimiento, pertenencias cerradas, inactivos) y 7 usuarios demo |
| Frontend | SPA React/TS: login demo, banner permanente "datos sintéticos", árbol organizativo con fecha y acciones, tabla virtualizada de 900 empleados con ficha, auditoría, navegación por permisos, tipos generados del contrato, paleta corregida para WCAG |
| Spike | Rejilla 900/2000 × 7 (semana y día de 15 min), informe [SPIKE_GRID_900.md](SPIKE_GRID_900.md) |

## 3. Pruebas ejecutadas (resultados reales, 2026-12-18)
| Suite | Resultado |
|---|---|
| Rust `cargo test --workspace` | **66/66** (core 29, server unit 4, audit 3, contract 2, identity 8, organization 7, workforce 4, tools/db 5) |
| `cargo fmt --check`, `clippy -D warnings` | 0 avisos |
| Frontend vitest | **31/31** (10 ficheros); typecheck, lint, format, build OK (bundle inicial 425 kB / 134 kB gzip) |
| E2E Playwright contra servidor real + seed 900 | **11/11** (Chromium headless shell de caché; no Chrome/Edge instalados) |
| Accesibilidad axe | 0 violaciones serious/critical en login, organización, plantilla, auditoría (se corrigió el contraste del token `success`) |
| Licencias | cargo-deny licenses/bans/sources OK; npm producción 84 paquetes en lista permitida |
| Advisories | **FALLA**: RUSTSEC-2026-0543 (`chrono` sin mantenimiento), RUSTSEC-2026-0555 (`chrono-tz` sin mantenimiento). No son vulnerabilidades explotables conocidas; ver §5 |
| Secretos/datos | OK (detector probado con caso positivo) |
| AC-01 arranque limpio | OK en 46 s (copia limpia, base nueva) |

**Mediciones** (Apple M1, 8 GiB; no son SLA): `GET /employees?limit=1000` con 900 → p50 ≈ 11,6 ms, p95 ≈ 12,9 ms (20 peticiones, release). Spike: DOM 830–1.930 nodos independiente de N, primer render 4–27 ms, como máximo una long task de 55–64 ms durante scroll automático; n = 1 por combinación, sin GPU.

**No ejecutado:** Chrome/Edge reales con GPU; carga concurrente 10/30/50 usuarios (I11); backup/restauración (T18, parcial: migraciones desde cero sí); lector de pantalla y zoom manuales; e2e de "mover a raíz".

## 4. Criterios de aceptación (SPRINT_00_REVIEW §9)
| AC | Estado | Evidencia |
|---|---|---|
| AC-01 arranque ≤ 5 comandos | ✅ | README_DEV.md, prueba en copia limpia |
| AC-02 check.sh verde | ⚠️ | Verde salvo advisories de chrono (`SKIP_DENY_ADVISORIES=1`) |
| AC-03 loopback y bloqueo demo | ✅ | Tests de config + prueba manual (`APP_ENV=production DEMO_AUTH=true` no arranca); `APP_ENV` ahora obligatoria |
| AC-04 ámbito por API directa | ✅ | organization/workforce/identity tests (T11) |
| AC-05 sin ciclos, también concurrentes | ✅ | Test con `tokio::join!` (verificado que falla sin el lock) + propiedad en core |
| AC-06 consulta a fecha | ✅ | Tests y e2e |
| AC-07 auditoría transaccional | ✅ | Conteo 1/0 por mutación; app sin UPDATE/DELETE en `audit_logs` |
| AC-08 errores sin trazas/PII | ✅ | Tests de error + revisión de SQL dinámico (solo constantes interpoladas) |
| AC-09 mediciones 900 | ✅ (parcial) | p95 API 12,9 ms; spike medido solo en Chromium headless |
| AC-10 accesibilidad | ✅ (automática) | axe 0 serious/critical; teclado en treeview, tabla y rejilla; revisión manual pendiente |
| AC-11 contrato al día | ✅ | Test `contract_up_to_date` + diff de `schema.d.ts` |
| AC-12 sin datos/secretos | ✅ | `.gitignore` + detector en check.sh |
| AC-13 notices | ✅ | THIRD_PARTY_NOTICES.md |
| AC-14 informe | ✅ | Este documento |

## 5. Riesgos, decisiones pendientes y deuda
1. **`chrono`/`chrono-tz` marcados sin mantenimiento (RUSTSEC 2026).** Están en el dominio, el servidor y sqlx. Opciones: (a) migrar a `time` (soporte nativo en sqlx) o `jiff` antes de que el modelo de horarios multiplique su uso — estimación 3–5 h; (b) aceptar temporalmente con excepción documentada en `deny.toml` y fecha de revisión. **Recomendación: (a) al inicio del Sprint 2.**
2. **Regla del almuerzo (ADR-013):** confirmada como no retribuida; BIBLE C05/§5 y BR-03 aún dicen lo contrario. Pendiente actualizar documentos normativos (Alan) y que Bea confirme "6 h netas de llamadas" y la ventana del almuerzo.
3. Decisiones de implementación a validar: filtro `unit_id` = unidad exacta (no subárbol); permisos de mutaciones programadas evaluados a fecha de hoy; mover a raíz requiere `org.write` global; unidades archivadas siguen contando para ciclos.
4. Repositorio sin commits: todo el trabajo está en el árbol de trabajo; recomendable un commit inicial antes del Sprint 2.
5. TypeScript fijado en 6.0 hasta que typescript-eslint soporte 7; `openapi-typescript` con override de peer.
6. Spike a repetir en Chrome/Edge con GPU y con el editor real antes de cerrar I03.
7. K-02 (alojamiento/SSO) sigue siendo el camino crítico para usuarios reales.

## 6. Horas
Trabajo realizado por un integrador (Claude Opus) y 8 subagentes (Sonnet) en paralelo; las horas-persona equivalentes no se pueden medir con fiabilidad y no se inventan. Duración de agentes (reloj): 2,5–11 min cada uno. **Pendiente:** registrar el tiempo de revisión humana de Alan y la demo para calibrar ROADMAP (I01a + organización de I02 + permisos de I04).

## 7. Guion de demo para Operaciones (10–15 min)
`scripts/dev.sh` y abrir http://127.0.0.1:8080. 1) Entrar como Planificación, Supervisión 1 y Gestor: ámbitos distintos. 2) Crear unidad y equipo sin código. 3) Mover; intentar un ciclo → mensaje claro. 4) Archivar; consultar organización a fecha anterior. 5) Plantilla: 900 personas, búsqueda, ficha con historial. 6) Auditoría: quién cambió qué y por qué. 7) Prototipo de rejilla (sintético, solo rendimiento).

## 8. Siguiente sprint (propuesta, requiere autorización)
Migración chrono → time/jiff; ADR-024 (modelo de plan vigente y versiones); I02 importación Excel **si Q01 autorizado** (si no, pipeline de staging con fixtures que imiten la estructura); inicio de I03 (modelo de turnos y actividades con ADR-013).
