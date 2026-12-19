-- Auditoría append-only: la aplicación solo puede leer e insertar.
CREATE TABLE audit_logs (
    id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at    timestamptz NOT NULL DEFAULT now(),
    actor_user_id  uuid REFERENCES users (id),
    action         text NOT NULL CHECK (btrim(action) <> ''),
    entity_type    text NOT NULL CHECK (btrim(entity_type) <> ''),
    entity_id      uuid,
    scope_unit_id  uuid REFERENCES org_units (id),
    before         jsonb,
    after          jsonb,
    reason         text CHECK (reason IS NULL OR btrim(reason) <> ''),
    correlation_id text NOT NULL CHECK (btrim(correlation_id) <> '')
);
CREATE INDEX audit_logs_entity_idx ON audit_logs (entity_type, entity_id, id DESC);
CREATE INDEX audit_logs_scope_idx ON audit_logs (scope_unit_id, id DESC);
CREATE INDEX audit_logs_actor_idx ON audit_logs (actor_user_id);
CREATE INDEX audit_logs_occurred_idx ON audit_logs (occurred_at);

-- Sin privilegios por defecto heredados: se revocan explícitamente y se concede solo lo necesario.
REVOKE ALL ON audit_logs FROM aquaplan_app;
GRANT SELECT, INSERT ON audit_logs TO aquaplan_app;
REVOKE UPDATE, DELETE, TRUNCATE ON audit_logs FROM aquaplan_app;
GRANT USAGE ON SEQUENCE audit_logs_id_seq TO aquaplan_app;
