-- Identidad de acceso (distinta del empleado), roles, permisos, ámbitos y sesiones.
CREATE TABLE access_roles (
    id   uuid PRIMARY KEY DEFAULT uuidv7(),
    code text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name text NOT NULL CHECK (btrim(name) <> '')
);

CREATE TABLE role_permissions (
    role_id    uuid NOT NULL REFERENCES access_roles (id),
    permission text NOT NULL CHECK (btrim(permission) <> ''),
    PRIMARY KEY (role_id, permission)
);

CREATE TABLE users (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    employee_id uuid REFERENCES employees (id),
    display_name text NOT NULL CHECK (btrim(display_name) <> ''),
    is_demo     boolean NOT NULL DEFAULT false,
    disabled_at timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX users_employee_idx ON users (employee_id);

CREATE TABLE user_role_scopes (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id       uuid NOT NULL REFERENCES users (id),
    role_id       uuid NOT NULL REFERENCES access_roles (id),
    scope_unit_id uuid REFERENCES org_units (id),
    valid_during  daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX user_role_scopes_user_idx ON user_role_scopes (user_id);
CREATE INDEX user_role_scopes_role_idx ON user_role_scopes (role_id);
CREATE INDEX user_role_scopes_scope_idx ON user_role_scopes (scope_unit_id);
CREATE INDEX user_role_scopes_valid_during_idx ON user_role_scopes USING gist (valid_during);

CREATE TABLE sessions (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    user_id    uuid NOT NULL REFERENCES users (id),
    token_hash bytea NOT NULL UNIQUE CHECK (length(token_hash) = 32),
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL,
    revoked_at timestamptz,
    CHECK (expires_at > created_at)
);
CREATE INDEX sessions_user_idx ON sessions (user_id);
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

GRANT SELECT, INSERT, UPDATE, DELETE ON access_roles, role_permissions, users, user_role_scopes, sessions TO aquaplan_app;
