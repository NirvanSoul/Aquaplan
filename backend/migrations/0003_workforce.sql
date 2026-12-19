-- Plantilla: empleados, cargos y pertenencias a equipos (sin datos sensibles).
CREATE TABLE job_positions (
    id   uuid PRIMARY KEY DEFAULT uuidv7(),
    code text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name text NOT NULL CHECK (btrim(name) <> '')
);

CREATE TABLE employees (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    external_source text,
    external_id     text,
    display_name    text NOT NULL CHECK (btrim(display_name) <> ''),
    status          text NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'inactive')),
    revision        integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at      timestamptz NOT NULL DEFAULT now(),
    UNIQUE (external_source, external_id),
    CHECK (external_source IS NULL OR btrim(external_source) <> ''),
    CHECK (external_id IS NULL OR btrim(external_id) <> '')
);
CREATE INDEX employees_display_name_idx ON employees (display_name, id);

CREATE TABLE employee_positions (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    employee_id     uuid NOT NULL REFERENCES employees (id),
    job_position_id uuid NOT NULL REFERENCES job_positions (id),
    valid_during    daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at      timestamptz NOT NULL DEFAULT now(),
    EXCLUDE USING gist (employee_id WITH =, valid_during WITH &&)
);
CREATE INDEX employee_positions_position_idx ON employee_positions (job_position_id);
CREATE INDEX employee_positions_valid_during_idx ON employee_positions USING gist (valid_during);

CREATE TABLE team_memberships (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    employee_id     uuid NOT NULL REFERENCES employees (id),
    team_id         uuid NOT NULL REFERENCES teams (id),
    membership_role text NOT NULL DEFAULT 'member' CHECK (membership_role IN ('member', 'supervisor')),
    is_primary      boolean NOT NULL DEFAULT true,
    valid_during    daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at      timestamptz NOT NULL DEFAULT now(),
    EXCLUDE USING gist (employee_id WITH =, valid_during WITH &&) WHERE (is_primary)
);
CREATE INDEX team_memberships_employee_idx ON team_memberships (employee_id);
CREATE INDEX team_memberships_team_idx ON team_memberships (team_id);
CREATE INDEX team_memberships_valid_during_idx ON team_memberships USING gist (valid_during);

GRANT SELECT, INSERT, UPDATE, DELETE ON job_positions, employees, employee_positions, team_memberships TO aquaplan_app;
