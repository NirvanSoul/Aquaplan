#!/usr/bin/env bash
# E2E real: BD local + seed 900 + build + servidor Axum + Playwright.
# Usa una BD APARTE (por defecto aquaplan_test, que el seed permite resembrar) y NO toca aquaplan_dev:
# no interfiere con un servidor de desarrollo en marcha. Resiembra con --reset AL EMPEZAR (las pruebas mutan datos).
# Variables: AQUAPLAN_E2E_DB (aquaplan_test; solo aquaplan_dev/aquaplan_test/_sqlx_test* aceptan --reset),
#            AQUAPLAN_PORT (8080), AQUAPLAN_PGPORT (5433), AQUAPLAN_CHROMIUM (ver frontend/playwright.config.ts).
# Si hay un servidor en el puerto, aborta (no lo para). Solo se detiene el proceso arrancado aquí, por PID.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
PORT="${AQUAPLAN_PORT:-8080}"
PGPORT="${AQUAPLAN_PGPORT:-5433}"
DB="${AQUAPLAN_E2E_DB:-aquaplan_test}"
MIG="postgres://aquaplan_migrator@127.0.0.1:$PGPORT/$DB"
APP="postgres://aquaplan_app@127.0.0.1:$PGPORT/$DB"
if [ -z "${AQUAPLAN_CHROMIUM:-}" ]; then # reutiliza un headless shell ya descargado (no se descargan navegadores)
  AQUAPLAN_CHROMIUM="$(ls -d "$HOME"/Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-*/chrome-headless-shell 2>/dev/null | tail -1 || true)"
  export AQUAPLAN_CHROMIUM
fi
if [ "$DB" = "aquaplan_dev" ] && [ "${AQUAPLAN_E2E_ALLOW_DEV:-0}" != "1" ]; then
  echo "Rechazado: aquaplan_dev es la base de desarrollo manual. Usa aquaplan_test o AQUAPLAN_E2E_ALLOW_DEV=1." >&2; exit 2
fi
if curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null 2>&1; then
  echo "Ya hay un servidor en 127.0.0.1:$PORT; elige otro AQUAPLAN_PORT (no se para)." >&2; exit 2
fi

scripts/db.sh start
cargo run -q -p aquaplan-tools -- migrate --database-url "$MIG" >/dev/null
cargo run -q -p aquaplan-tools -- seed --database-url "$MIG" --seed 42 --employees 900 --reset >/dev/null
(cd frontend && npm run build >/dev/null)
cargo build -q -p aquaplan-server --bin aquaplan-server
APP_ENV=development DEMO_AUTH=true DATABASE_URL="$APP" STATIC_DIR="$ROOT/frontend/dist" \
  BIND_ADDR="127.0.0.1:$PORT" "$ROOT/target/debug/aquaplan-server" >/dev/null 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null && break; sleep 0.5; done
curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null
cd frontend
AQUAPLAN_BASE_URL="http://127.0.0.1:$PORT" npx playwright test "$@"
