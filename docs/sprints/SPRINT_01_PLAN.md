# Sprint 1 — Plan de ejecución y contratos compartidos

Aprobado por Alan el 2026-12-18 (ver `SPRINT_00_REVIEW.md` §8 y DECISIONS ADR-013…026). **Este documento es el contrato entre agentes.** Si una tarea requiere cambiarlo, el agente se detiene y lo reporta al integrador; no lo edita.

## Objetivo
Esqueleto vertical local: organización jerárquica configurable con historial, plantilla sintética de hasta 900 personas, identidades de demostración con autorización por ámbito en el servidor y auditoría de cada mutación, más el spike de la rejilla semanal 900 × 7. BIBLE: ORG-01, ORG-02 (parcial), WF-01 (parcial), AUTH-01, AUD-01, UI-01 (parcial), QA-01. Solo datos sintéticos.

## Entorno
- PostgreSQL 18.7 en `~/.aquaplan-tools/pg18`, clúster en `~/.aquaplan-tools/pgdata`, `127.0.0.1:5433`. Gestión con `scripts/db.sh setup|start|stop|status|psql`.
- Roles: `aquaplan_migrator` (dueño del esquema y de las migraciones, CREATEDB), `aquaplan_app` (solo DML; es el rol con el que corre el servidor).
- Bases de datos: `aquaplan_dev` y `aquaplan_test`. Los tests de BD usan `#[sqlx::test]` con `DATABASE_URL=postgres://aquaplan_migrator@127.0.0.1:5433/aquaplan_test` (crea una base efímera por test).
- **No usar macros `query!` con comprobación en compilación**: usar `sqlx::query`/`query_as` + `FromRow`. Evita acoplar la compilación a una BD viva.
- Rust 1.97 (edición 2024). Node 24 + npm (no pnpm).

## Propiedad de archivos (no tocar lo que no es tuyo)
| Área | Propietario | Notas |
|---|---|---|
| Raíz (`Cargo.toml`, `.gitignore`, `scripts/`, `DECISIONS.md`, docs normativos) | Integrador | Si necesitas una dependencia nueva, pídela; no edites `Cargo.toml` raíz |
| `backend/migrations/` | Agente DB | Único propietario. Migraciones numeradas `NNNN_descripcion.sql`; nunca modificar una ya fusionada |
| `backend/crates/tools/` | Agente DB | `seed` sintético; `export-openapi` lo añade el agente backend en la ola 2 |
| `backend/crates/core/` | Agente dominio | Sin E/S |
| `backend/crates/server/src/{main.rs,lib.rs,platform/,identity/,audit/}` | Agente plataforma | |
| `backend/crates/server/src/{organization/,workforce/}` | Agente backend (ola 2) | |
| `frontend/` | Agente frontend | `frontend/src/features/schedule-spike/` es del agente spike (ola 2) |
| `contracts/openapi.json` | Generado | Nunca a mano |

Cada `Cargo.toml` de crate puede usar solo dependencias declaradas en `[workspace.dependencies]`.

## Esquema (contrato; migraciones del agente DB)
Convenciones: IDs `uuid` con `DEFAULT uuidv7()` (PG18); vigencias `daterange` semiabiertas `[)`, `lower` obligatorio, `upper` NULL = abierta; `created_at timestamptz NOT NULL DEFAULT now()`; columna `revision int NOT NULL DEFAULT 1` en entidades editables (concurrencia optimista); `CHECK` de texto no vacío en códigos y nombres. Cada migración termina con los `GRANT` necesarios para `aquaplan_app` (no depender de privilegios por defecto: las bases efímeras de `sqlx::test` no los tienen). La primera migración ejecuta `CREATE EXTENSION IF NOT EXISTS btree_gist`.

| Tabla | Columnas | Restricciones |
|---|---|---|
| `org_units` | id, code UNIQUE, name, kind (texto de catálogo, p. ej. "departamento", "área"), valid_during, revision, created_at | Archivar = cerrar `upper(valid_during)`; nunca DELETE si está referenciada |
| `org_unit_links` | id, unit_id → org_units, parent_id → org_units NULL (raíz), valid_during, created_at | `EXCLUDE USING gist (unit_id WITH =, valid_during WITH &&)`; `CHECK (unit_id <> parent_id)`. Ciclos: los impide la aplicación (CTE recursivo bajo `pg_advisory_xact_lock(hashtext('org_hierarchy'))`) |
| `teams` | id, unit_id → org_units, code UNIQUE, name, valid_during, revision, created_at | |
| `job_positions` | id, code UNIQUE, name | Cargo laboral ≠ permiso |
| `employees` | id, external_source NULL, external_id NULL, display_name, status (`active`/`inactive`), revision, created_at | `UNIQUE (external_source, external_id)`; sin datos sensibles |
| `employee_positions` | id, employee_id, job_position_id, valid_during | EXCLUDE por employee_id + solape |
| `team_memberships` | id, employee_id, team_id, membership_role (`member`/`supervisor`), is_primary bool, valid_during, created_at | EXCLUDE (employee_id =, valid_during &&) WHERE (is_primary) — una pertenencia principal a la vez |
| `access_roles` | id, code UNIQUE (`planning`, `direction`, `supervisor`, `agent`, `admin`), name | Semilla en migración |
| `role_permissions` | role_id, permission (texto) | PK compuesta. Permisos S1: `org.read`, `org.write`, `workforce.read`, `workforce.write`, `audit.read` |
| `users` | id, employee_id NULL → employees, display_name, is_demo bool, disabled_at NULL, created_at | Identidad de login ≠ empleado |
| `user_role_scopes` | id, user_id, role_id, scope_unit_id NULL (NULL = global), valid_during | |
| `sessions` | id, user_id, token_hash bytea UNIQUE (SHA-256), created_at, expires_at, revoked_at NULL | Nunca guardar el token en claro |
| `audit_logs` | id bigint identity, occurred_at, actor_user_id NULL, action, entity_type, entity_id uuid NULL, scope_unit_id NULL, before jsonb NULL, after jsonb NULL, reason NULL, correlation_id | `GRANT SELECT, INSERT` a la app; **REVOKE UPDATE, DELETE, TRUNCATE** |

Matriz de permisos semilla (demo, configurable, NO política real; Q06 pendiente):
- planning: todos (ámbito global habitual). admin: `org.*`, `audit.read`. direction: `org.read`, `workforce.read`. supervisor: `org.read`, `workforce.read` en su ámbito. agent: ninguno de los anteriores (solo `/me`).

**Ámbito:** un permiso con `scope_unit_id = U` vale para U y todo su subárbol **en la fecha consultada** (`at`, por defecto hoy en `Europe/Madrid`; la zona por unidad llega más adelante). La unidad de un empleado es la del equipo de su pertenencia principal vigente. Fuera de ámbito: **404** en lecturas de un recurso concreto (no divulgar existencia) y **403** en mutaciones sobre recursos visibles sin el permiso.

## API v1 (contrato)
Todo bajo `/api/v1`, JSON, fechas `YYYY-MM-DD`, instantes RFC 3339 UTC. Sesión por cookie `aquaplan_session` (HttpOnly, SameSite=Strict, Path=/, `Secure` si APP_ENV≠development). **Mutaciones exigen la cabecera `X-AquaPlan-Request: 1`** (CSRF); sin ella → 403 `csrf_header_missing`. Toda mutación de dominio acepta `reason` opcional y escribe exactamente una entrada de auditoría en la misma transacción.

Error: `{"error": {"code": "snake_case", "message": "texto en español útil", "fields": [{"field","code","message"}]?, "correlation_id": "..."}}`. 400 validación, 401 sin sesión, 403, 404, 409 conflicto (`revision_conflict`, `hierarchy_cycle`, `future_change_scheduled`, `has_active_children`, `overlapping_validity`, `duplicate_code`), 500 sin detalles internos. Cabecera `x-request-id` en todas las respuestas (= correlation_id).

| Método y ruta | Permiso | Descripción |
|---|---|---|
| GET `/health` | público | `{status, db}` |
| GET `/auth/demo-users` | público solo en modo demo | `[{id, display_name, roles:[{code, scope_unit_name}]}]` |
| POST `/auth/demo-login` `{user_id}` | modo demo | crea sesión, 204 + cookie |
| POST `/auth/logout` | sesión | revoca, 204 |
| GET `/me` | sesión | `{user:{id,display_name,employee_id}, grants:[{role, scope_unit_id, permissions[]}], demo:true}` |
| GET `/org/units?at=` | org.read | lista plana visible: `[{id, code, name, kind, parent_id, valid_from, valid_to, revision}]` (el cliente arma el árbol) |
| POST `/org/units` `{code, name, kind, parent_id?, valid_from, reason?}` | org.write sobre el padre (o global si raíz) | 201 unidad |
| PATCH `/org/units/{id}` `{name?, kind?, revision, reason?}` | org.write | 409 si `revision` obsoleta |
| POST `/org/units/{id}/move` `{new_parent_id, effective_from, reason?}` | org.write en origen y destino | cierra el link vigente en `effective_from` y abre uno nuevo; 409 `hierarchy_cycle` |
| POST `/org/units/{id}/archive` `{effective_from, reason?}` | org.write | 409 `has_active_children` si tiene subunidades o equipos vigentes en esa fecha |
| GET `/org/teams?unit_id=&at=` | org.read | `[{id, unit_id, code, name, valid_from, valid_to, revision, member_count}]` |
| POST `/org/teams` `{unit_id, code, name, valid_from, reason?}` | org.write | |
| POST `/org/teams/{id}/archive` `{effective_from, reason?}` | org.write | 409 si tiene pertenencias vigentes |
| GET `/employees?at=&unit_id=&team_id=&q=&limit=&cursor=` | workforce.read | `{items:[{id, display_name, status, team:{id,name}, unit:{id,name}, position, is_supervisor}], next_cursor}`; `limit` ≤ 1000, por defecto 200; orden estable por display_name, id |
| GET `/employees/{id}?at=` | workforce.read | ficha + historial de pertenencias y cargos |
| GET `/audit?entity_type=&entity_id=&limit=&cursor=` | audit.read | entradas en ámbito, más recientes primero |

`DEMO_AUTH=true` con `APP_ENV` distinto de `development` → el servidor **no arranca**. Escucha por defecto en `127.0.0.1:8080`; sirve `STATIC_DIR` como SPA (fallback a `index.html` fuera de `/api`).

## Fixtures (agente DB, `aquaplan-tools seed`)
Deterministas por semilla (`--seed 42 --employees 50|200|900`), nombres **genéricos** (p. ej. "Unidad Sintética 3", "Equipo 3-B", "Persona 0412"), jerarquía de 3–4 niveles (raíz → 4–5 unidades → equipos de 10–20), supervisores como `membership_role='supervisor'`, algún histórico (pertenencias cerradas, una unidad archivada, un movimiento). Usuarios demo: 1 planning global, 1 direction global, 2 supervisores con ámbito en unidades distintas, 2 agentes, 1 admin. Idempotente: `--reset` vacía y recarga **solo** en bases con nombre `aquaplan_dev`/`aquaplan_test` o efímeras; nunca en otra. Banner y etiquetas indican "datos sintéticos".

## Tareas y olas
- **Ola 1 (paralela):** Agente DB (S1-02 migraciones, S1-09 seed) · Agente dominio (S1-03) · Agente plataforma (S1-04, S1-05, S1-06) · Agente frontend (S1-11 base con mocks del contrato).
- **Ola 2:** Agente backend (S1-07 organización, S1-08 plantilla, S1-10 contrato OpenAPI) · Agente frontend (S1-12 pantallas) · Agente spike (S1-13) · Agente QA (S1-14).
- **Cierre:** integrador (S1-15).

## Definition of Done por agente
`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test` en tu crate pasan (o `npm run lint/typecheck/test/build` en frontend). Reporta al terminar: archivos cambiados, pruebas ejecutadas y su resultado real, lo que no se hizo, decisiones o dudas. No inventes reglas de AquaService; si algo no está aquí ni en los docs, elige lo más conservador y repórtalo.
