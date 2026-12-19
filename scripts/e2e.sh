#!/usr/bin/env bash
# E2E real: BD local + seed 900 + build + servidor Axum + Playwright. Muta aquaplan_dev: resiembra al terminar.
# Requiere AQUAPLAN_CHROMIUM si no hay navegadores de Playwright instalados (ver frontend/playwright.config.ts).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
PORT="${AQUAPLAN_PORT:-8080}"
MIG="postgres://aquaplan_migrator@127.0.0.1:5433/aquaplan_dev"
reseed() { cargo run -q -p aquaplan-tools -- seed --database-url "$MIG" --seed 42 --employees 900 --reset >/dev/null; }

scripts/db.sh start
cargo run -q -p aquaplan-tools -- migrate --database-url "$MIG" >/dev/null
reseed
(cd frontend && npm run build >/dev/null)
cargo build -q -p aquaplan-server --bin aquaplan-server
APP_ENV=development DEMO_AUTH=true DATABASE_URL="postgres://aquaplan_app@127.0.0.1:5433/aquaplan_dev" \
  STATIC_DIR="$ROOT/frontend/dist" BIND_ADDR="127.0.0.1:$PORT" \
  cargo run -q -p aquaplan-server --bin aquaplan-server >/dev/null 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true; pkill -P "$SERVER_PID" 2>/dev/null || true; reseed' EXIT
for _ in $(seq 1 60); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null && break; sleep 0.5; done
curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null
cd frontend
AQUAPLAN_BASE_URL="http://127.0.0.1:$PORT" npx playwright test "$@"
