#!/usr/bin/env bash
# Verificación completa de AquaPlan (AC-02). Uso: scripts/check.sh
# Requiere: toolchain Rust, cargo-deny, Node + npm y el PostgreSQL local de scripts/db.sh.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
step() { printf '\n\033[1m== %s ==\033[0m\n' "$*"; }

step "PostgreSQL local"
scripts/db.sh start
export DATABASE_URL="${DATABASE_URL:-postgres://aquaplan_migrator@127.0.0.1:5433/aquaplan_test}"

step "Rust: formato"
cargo fmt --all -- --check
step "Rust: clippy (-D warnings)"
cargo clippy --workspace --all-targets -- -D warnings
step "Rust: tests (incluye contrato OpenAPI al día)"
cargo test --workspace
step "Rust: cargo-deny (licencias, advisories, sources, bans)"
if [ "${SKIP_DENY_ADVISORIES:-0}" = "1" ]; then
  echo "AVISO: SKIP_DENY_ADVISORIES=1 -> se omite 'advisories' (el fallo sigue pendiente de decisión)." >&2
  cargo deny check licenses bans sources
else
  cargo deny check
fi

cd "$ROOT/frontend"
step "Frontend: dependencias"
[ -d node_modules ] || npm ci
step "Frontend: tipos generados al día (schema.d.ts vs contracts/openapi.json)"
tmp="$(mktemp)"; trap 'rm -f "$tmp"' EXIT
npx openapi-typescript ../contracts/openapi.json -o "$tmp" >/dev/null
if ! diff -q "$tmp" src/shared/api/schema.d.ts >/dev/null; then
  echo "src/shared/api/schema.d.ts está desactualizado. Ejecuta: npm run gen:api (en frontend/)" >&2
  exit 1
fi
step "Frontend: typecheck"; npm run typecheck
step "Frontend: lint"; npm run lint
step "Frontend: format:check"; npm run format:check
step "Frontend: tests"; npm test
step "Frontend: build"; npm run build
step "Frontend: licencias de dependencias de producción"
node "$ROOT/scripts/check-licenses.mjs"

cd "$ROOT"
step "Secretos y datos corporativos"
if git rev-parse --git-dir >/dev/null 2>&1; then
  files() { git ls-files --others --cached --exclude-standard; }
else
  files() { find . -type f -not -path '*/node_modules/*' -not -path './target/*' -not -path '*/dist/*' | sed 's#^\./##'; }
fi
fail=0
bad="$(files | grep -Ei '\.(xlsx|xlsm|xls|csv|dump)$|(^|/)\.env(\..*)?$|\.sql\.gz$' \
  | grep -v '\.env\.example$' | grep -v '/fixtures/synthetic/' || true)"
if [ -n "$bad" ]; then echo "Ficheros de datos/entorno versionables:"; echo "$bad"; fail=1; fi
# check.sh y check-licenses.mjs contienen los patrones a propósito.
hits="$(files | grep -v -e '^scripts/check\.sh$' -e '/package-lock\.json$' -e '\.png$' \
  | xargs -I{} grep -InEH -e '-----BEGIN [A-Z ]*PRIVATE KEY-----' \
      -e '[Pp][Aa][Ss][Ss][Ww][Oo][Rr][Dd][[:space:]]*=[[:space:]]*[^[:space:]$<{(]' \
      -e 'AKIA[0-9A-Z]{16}' {} 2>/dev/null || true)"
if [ -n "$hits" ]; then echo "Posibles secretos:"; echo "$hits"; fail=1; fi
[ "$fail" -eq 0 ] || exit 1
echo "OK: sin ficheros de datos ni patrones de secretos."

step "TODO EN VERDE"
