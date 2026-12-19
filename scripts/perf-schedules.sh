#!/usr/bin/env bash
# Rendimiento de horarios (S2-09): BD de pruebas con 900 personas + servidor RELEASE + perf-api.mjs + perf-frontend.mjs.
# No toca aquaplan_dev ni ningún servidor ya en marcha (aborta si el puerto está ocupado). Para solo su propio proceso, por PID.
# Variables: AQUAPLAN_E2E_DB (aquaplan_test), AQUAPLAN_PORT (8080), AQUAPLAN_PGPORT (5433), AQUAPLAN_CHROMIUM.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
PORT="${AQUAPLAN_PORT:-8080}"; PGPORT="${AQUAPLAN_PGPORT:-5433}"; DB="${AQUAPLAN_E2E_DB:-aquaplan_test}"
MIG="postgres://aquaplan_migrator@127.0.0.1:$PGPORT/$DB"; APP="postgres://aquaplan_app@127.0.0.1:$PGPORT/$DB"
[ "$DB" != "aquaplan_dev" ] || { echo "Rechazado: usa una base de pruebas, no aquaplan_dev." >&2; exit 2; }
if curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null 2>&1; then echo "Puerto $PORT ocupado; elige otro AQUAPLAN_PORT." >&2; exit 2; fi
if [ -z "${AQUAPLAN_CHROMIUM:-}" ]; then
  AQUAPLAN_CHROMIUM="$(ls -d "$HOME"/Library/Caches/ms-playwright/chromium_headless_shell-*/chrome-headless-shell-*/chrome-headless-shell 2>/dev/null | tail -1 || true)"; export AQUAPLAN_CHROMIUM
fi
scripts/db.sh start
cargo build -q --release -p aquaplan-server --bin aquaplan-server -p aquaplan-tools
cargo run -q --release -p aquaplan-tools -- migrate --database-url "$MIG" >/dev/null
cargo run -q --release -p aquaplan-tools -- seed --database-url "$MIG" --seed 42 --employees 900 --reset >/dev/null
(cd frontend && npm run build >/dev/null)
APP_ENV=development DEMO_AUTH=true DATABASE_URL="$APP" STATIC_DIR="$ROOT/frontend/dist" BIND_ADDR="127.0.0.1:$PORT" \
  "$ROOT/target/release/aquaplan-server" >/dev/null 2>&1 &
PID=$!
trap 'kill "$PID" 2>/dev/null || true' EXIT
for _ in $(seq 1 60); do curl -fs "http://127.0.0.1:$PORT/api/v1/health" >/dev/null && break; sleep 0.5; done
OUT="$(mktemp)"; trap 'kill "$PID" 2>/dev/null || true; rm -f "$OUT"' EXIT
for FX in clean stress; do
  echo "== API, fixture $FX (servidor release, ${AQUAPLAN_PERF_REQUESTS:-40} peticiones por endpoint, calentado) =="
  node scripts/perf-api.mjs "http://127.0.0.1:$PORT" --requests "${AQUAPLAN_PERF_REQUESTS:-40}" --fixture "$FX" --keep >"$OUT"
  cat "$OUT"
  VID="$(node -e 'console.log(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).version_id)' "$OUT")"
  echo "== Frontend, fixture $FX (Chromium headless, borrador $VID) =="
  node scripts/perf-frontend.mjs "http://127.0.0.1:$PORT" "$VID"
done
echo "Contrato S2: p95 < 300 ms en GET /schedules/{id} y /findings; bulk 900x5 < 3 s."
