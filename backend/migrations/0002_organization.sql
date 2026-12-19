-- Organigrama configurable con vigencias (daterange semiabierto [), lower obligatorio).
CREATE TABLE org_units (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    code         text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name         text NOT NULL CHECK (btrim(name) <> ''),
    kind         text NOT NULL CHECK (btrim(kind) <> ''),
    valid_during daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    revision     integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX org_units_valid_during_idx ON org_units USING gist (valid_during);

CREATE TABLE org_unit_links (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    unit_id      uuid NOT NULL REFERENCES org_units (id),
    parent_id    uuid REFERENCES org_units (id),
    valid_during daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at   timestamptz NOT NULL DEFAULT now(),
    CHECK (unit_id <> parent_id),
    EXCLUDE USING gist (unit_id WITH =, valid_during WITH &&)
);
CREATE INDEX org_unit_links_parent_idx ON org_unit_links (parent_id, unit_id);
CREATE INDEX org_unit_links_valid_during_idx ON org_unit_links USING gist (valid_during);

CREATE TABLE teams (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    unit_id      uuid NOT NULL REFERENCES org_units (id),
    code         text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name         text NOT NULL CHECK (btrim(name) <> ''),
    valid_during daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    revision     integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX teams_unit_idx ON teams (unit_id);
CREATE INDEX teams_valid_during_idx ON teams USING gist (valid_during);

GRANT SELECT, INSERT, UPDATE, DELETE ON org_units, org_unit_links, teams TO aquaplan_app;
