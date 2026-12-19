# AquaPlan — arranque en desarrollo

Solo datos sintéticos, solo en loopback (`127.0.0.1`). Requisitos: Rust (ver `rust-toolchain.toml`), Node 24 + npm y PostgreSQL 18 en `~/.aquaplan-tools/pg18` (ver `docs/sprints/SPRINT_01_PLAN.md`).

## Arranque (4 pasos)

```bash
scripts/db.sh setup     # 1. clúster local, roles y bases aquaplan_dev / aquaplan_test (idempotente)
(cd frontend && npm ci) # 2. dependencias del frontend
scripts/dev.sh          # 3. migraciones + seed de 900 personas (si la BD está vacía) + build + servidor
# 4. abrir http://127.0.0.1:8080 y elegir una identidad de demostración
```

`scripts/dev.sh` acepta `AQUAPLAN_DB`, `AQUAPLAN_PORT`, `AQUAPLAN_EMPLOYEES`. Parar la BD: `scripts/db.sh stop`.

## Verificación

- `scripts/check.sh`: fmt, clippy, tests Rust, cargo-deny, tipos generados al día, typecheck, lint, formato, tests y build del frontend, licencias de producción y búsqueda de secretos. Requiere `cargo-deny` (`cargo install cargo-deny --locked`).
- `scripts/e2e.sh`: pruebas Playwright contra el servidor real con el seed de 900 personas. Usa la base `aquaplan_test` (la resiembra al empezar) y no toca `aquaplan_dev`; se niega a usar `aquaplan_dev` salvo `AQUAPLAN_E2E_ALLOW_DEV=1`, y aborta si el puerto está ocupado. Rendimiento de horarios: `scripts/perf-schedules.sh` (con `AQUAPLAN_PORT` libre). No descarga navegadores: indica un Chromium existente con
  `AQUAPLAN_CHROMIUM=~/Library/Caches/ms-playwright/chromium_headless_shell-1259/chrome-headless-shell-mac-arm64/chrome-headless-shell scripts/e2e.sh`.
- Tipos de la API: tras cambiar el contrato, `cargo run -q -p aquaplan-server --bin export-openapi > contracts/openapi.json` y `(cd frontend && npm run gen:api)`.
