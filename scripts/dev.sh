#!/usr/bin/env bash
# Arranque local completo: BD → migraciones → seed (si vacía) → build frontend → servidor.
# Variables: AQUAPLAN_DB (aquaplan_dev), AQUAPLAN_PORT (8080), AQUAPLAN_PGPORT (5433), AQUAPLAN_EMPLOYEES (900).
# Solo datos sintéticos y solo en loopback.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
DB="${AQUAPLAN_DB:-aquaplan_dev}"
PORT="${AQUAPLAN_PORT:-8080}"
PGPORT="${AQUAPLAN_PGPORT:-5433}"
PG_BIN="${AQUAPLAN_PG_BIN:-$HOME/.aquaplan-tools/pg18/bin}"
MIGRATOR_URL="postgres://aquaplan_migrator@127.0.0.1:$PGPORT/$DB"
APP_URL="postgres://aquaplan_app@127.0.0.1:$PGPORT/$DB"

scripts/db.sh start
cargo run -q -p aquaplan-tools -- migrate --database-url "$MIGRATOR_URL"
n="$("$PG_BIN/psql" -h 127.0.0.1 -p "$PGPORT" -U aquaplan_migrator -d "$DB" -tAc 'SELECT count(*) FROM employees')"
if [ "$n" = "0" ]; then
  cargo run -q -p aquaplan-tools -- seed --database-url "$MIGRATOR_URL" --seed 42 --employees "${AQUAPLAN_EMPLOYEES:-900}"
else
  echo "La base $DB ya tiene $n empleados; no se siembra."
fi
(cd frontend && { [ -d node_modules ] || npm ci; } && npm run build)
echo "AquaPlan (datos sintéticos) en http://127.0.0.1:$PORT"
exec env APP_ENV=development DEMO_AUTH=true DATABASE_URL="$APP_URL" \
  STATIC_DIR="$ROOT/frontend/dist" BIND_ADDR="127.0.0.1:$PORT" \
  cargo run -q -p aquaplan-server --bin aquaplan-server
