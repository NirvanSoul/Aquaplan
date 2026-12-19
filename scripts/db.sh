#!/usr/bin/env bash
# Gestión del PostgreSQL local de desarrollo (ADR-014). Solo loopback, solo datos sintéticos.
# Uso: scripts/db.sh setup|start|stop|status|psql
set -euo pipefail
PG_BIN="${AQUAPLAN_PG_BIN:-$HOME/.aquaplan-tools/pg18/bin}"
PGDATA="${AQUAPLAN_PGDATA:-$HOME/.aquaplan-tools/pgdata}"
PGPORT="${AQUAPLAN_PGPORT:-5433}"
export PGHOST=127.0.0.1 PGPORT
LOG="$PGDATA/../postgres.log"

start() {
  if "$PG_BIN/pg_ctl" -D "$PGDATA" status >/dev/null 2>&1; then echo "PostgreSQL ya en marcha"; return; fi
  "$PG_BIN/pg_ctl" -D "$PGDATA" -l "$LOG" -o "-p $PGPORT -c listen_addresses=127.0.0.1" -w start
}

setup() {
  if [ ! -f "$PGDATA/PG_VERSION" ]; then
    # trust SOLO en loopback de desarrollo; nunca en otro entorno.
    "$PG_BIN/initdb" -D "$PGDATA" -U postgres --auth-local=trust --auth-host=trust -E UTF8 --locale=C >/dev/null
    echo "Clúster creado en $PGDATA"
  fi
  start
  "$PG_BIN/psql" -U postgres -d postgres -v ON_ERROR_STOP=1 -q <<'SQL'
DO $$ BEGIN
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='aquaplan_migrator') THEN
    CREATE ROLE aquaplan_migrator LOGIN CREATEDB; END IF;
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='aquaplan_app') THEN
    CREATE ROLE aquaplan_app LOGIN; END IF;
END $$;
-- sqlx::test crea bases efímeras como migrator; la app debe poder conectarse a ellas.
GRANT aquaplan_app TO aquaplan_migrator;
SQL
  for db in aquaplan_dev aquaplan_test; do
    if ! "$PG_BIN/psql" -U postgres -tAc "SELECT 1 FROM pg_database WHERE datname='$db'" | grep -q 1; then
      "$PG_BIN/createdb" -U postgres -O aquaplan_migrator "$db"; echo "Base $db creada"
    fi
    "$PG_BIN/psql" -U postgres -d "$db" -v ON_ERROR_STOP=1 -q <<'SQL'
CREATE EXTENSION IF NOT EXISTS btree_gist;
ALTER SCHEMA public OWNER TO aquaplan_migrator;
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE ON SCHEMA public TO aquaplan_app;
ALTER DEFAULT PRIVILEGES FOR ROLE aquaplan_migrator IN SCHEMA public
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO aquaplan_app;
ALTER DEFAULT PRIVILEGES FOR ROLE aquaplan_migrator IN SCHEMA public
  GRANT USAGE, SELECT ON SEQUENCES TO aquaplan_app;
SQL
  done
  echo "OK: roles aquaplan_migrator/aquaplan_app; bases aquaplan_dev/aquaplan_test en 127.0.0.1:$PGPORT"
}

case "${1:-}" in
  setup) setup ;;
  start) start ;;
  stop) "$PG_BIN/pg_ctl" -D "$PGDATA" -m fast stop ;;
  status) "$PG_BIN/pg_ctl" -D "$PGDATA" status ;;
  psql) shift; exec "$PG_BIN/psql" -U aquaplan_migrator -d aquaplan_dev "$@" ;;
  *) echo "Uso: $0 setup|start|stop|status|psql"; exit 2 ;;
esac
