-- Sprint 2 (S2-01): catálogos de planificación configurables (calendarios, actividades,
-- perfiles de jornada, plantillas de turno). Sin valores universales codificados (BR-07/BR-09).
-- Códigos SQLSTATE propios de esta familia de migraciones (ver cabecera de 0008):
--   AQ003 actividad fuera del rango de la plantilla/turno · AQ004 zona horaria inválida.

-- Zona horaria IANA validada contra pg_timezone_names (un CHECK no admite subconsultas).
CREATE FUNCTION aq_check_timezone() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_timezone_names WHERE name = NEW.timezone) THEN
        RAISE EXCEPTION 'invalid_timezone' USING ERRCODE = 'AQ004';
    END IF;
    RETURN NEW;
END $$;

CREATE TABLE calendars (
    id         uuid PRIMARY KEY DEFAULT uuidv7(),
    code       text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name       text NOT NULL CHECK (btrim(name) <> ''),
    timezone   text NOT NULL CHECK (btrim(timezone) <> ''),
    revision   integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TRIGGER calendars_timezone BEFORE INSERT OR UPDATE OF timezone ON calendars
    FOR EACH ROW EXECUTE FUNCTION aq_check_timezone();

-- Horario de apertura por día ISO de la semana (1 = lunes ... 7 = domingo); sin fila = cerrado.
CREATE TABLE calendar_hours (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    calendar_id  uuid NOT NULL REFERENCES calendars (id),
    weekday      smallint NOT NULL CHECK (weekday BETWEEN 1 AND 7),
    opens_at     time NOT NULL,
    closes_at    time NOT NULL,
    valid_during daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at   timestamptz NOT NULL DEFAULT now(),
    CHECK (closes_at > opens_at),
    EXCLUDE USING gist (calendar_id WITH =, weekday WITH =, valid_during WITH &&)
);
CREATE INDEX calendar_hours_calendar_idx ON calendar_hours (calendar_id);

CREATE TABLE calendar_exceptions (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    calendar_id uuid NOT NULL REFERENCES calendars (id),
    on_date     date NOT NULL,
    is_closed   boolean NOT NULL,
    opens_at    time,
    closes_at   time,
    note        text CHECK (note IS NULL OR length(note) <= 200),
    created_at  timestamptz NOT NULL DEFAULT now(),
    UNIQUE (calendar_id, on_date),
    CHECK ((is_closed AND opens_at IS NULL AND closes_at IS NULL)
        OR (NOT is_closed AND opens_at IS NOT NULL AND closes_at IS NOT NULL AND closes_at > opens_at))
);

-- Calendario por unidad con vigencia; sin fila la unidad hereda el del ancestro más cercano.
CREATE TABLE unit_calendars (
    id           uuid PRIMARY KEY DEFAULT uuidv7(),
    unit_id      uuid NOT NULL REFERENCES org_units (id),
    calendar_id  uuid NOT NULL REFERENCES calendars (id),
    valid_during daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at   timestamptz NOT NULL DEFAULT now(),
    EXCLUDE USING gist (unit_id WITH =, valid_during WITH &&)
);
CREATE INDEX unit_calendars_calendar_idx ON unit_calendars (calendar_id);

CREATE TABLE activities (
    id                    uuid PRIMARY KEY DEFAULT uuidv7(),
    code                  text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name                  text NOT NULL CHECK (btrim(name) <> ''),
    kind                  text NOT NULL CHECK (kind IN ('work', 'break', 'meal', 'training', 'meeting', 'other')),
    is_paid               boolean NOT NULL,
    counts_toward_capacity boolean NOT NULL,
    color_token           text NOT NULL CHECK (btrim(color_token) <> ''),
    active                boolean NOT NULL DEFAULT true,
    revision              integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at            timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE work_profiles (
    id            uuid PRIMARY KEY DEFAULT uuidv7(),
    code          text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name          text NOT NULL CHECK (btrim(name) <> ''),
    paid_minutes  integer NOT NULL CHECK (paid_minutes > 0 AND paid_minutes <= 1440),
    meal_minutes  integer NOT NULL CHECK (meal_minutes >= 0),
    break_minutes integer NOT NULL CHECK (break_minutes >= 0),
    active        boolean NOT NULL DEFAULT true,
    revision      integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE employee_work_profiles (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    employee_id     uuid NOT NULL REFERENCES employees (id),
    work_profile_id uuid NOT NULL REFERENCES work_profiles (id),
    valid_during    daterange NOT NULL CHECK (NOT isempty(valid_during) AND lower(valid_during) IS NOT NULL AND lower_inc(valid_during)),
    created_at      timestamptz NOT NULL DEFAULT now(),
    EXCLUDE USING gist (employee_id WITH =, valid_during WITH &&)
);
CREATE INDEX employee_work_profiles_profile_idx ON employee_work_profiles (work_profile_id);

CREATE TABLE shift_templates (
    id              uuid PRIMARY KEY DEFAULT uuidv7(),
    code            text NOT NULL UNIQUE CHECK (btrim(code) <> ''),
    name            text NOT NULL CHECK (btrim(name) <> ''),
    start_time      time NOT NULL,
    end_time        time NOT NULL,
    work_profile_id uuid REFERENCES work_profiles (id),
    modality        text CHECK (modality IN ('onsite', 'remote')),
    active          boolean NOT NULL DEFAULT true,
    revision        integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at      timestamptz NOT NULL DEFAULT now(),
    CHECK (end_time > start_time)
);

-- Actividades de una plantilla: sin solape y dentro del rango de la plantilla (trigger).
CREATE TABLE shift_template_activities (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    template_id uuid NOT NULL REFERENCES shift_templates (id) ON DELETE CASCADE,
    activity_id uuid NOT NULL REFERENCES activities (id),
    start_time  time NOT NULL,
    end_time    time NOT NULL,
    CHECK (end_time > start_time),
    EXCLUDE USING gist (template_id WITH =,
        tsrange(date '2000-01-01' + start_time, date '2000-01-01' + end_time) WITH &&)
);
CREATE INDEX shift_template_activities_activity_idx ON shift_template_activities (activity_id);

CREATE FUNCTION aq_check_template_activity() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE t shift_templates%ROWTYPE;
BEGIN
    SELECT * INTO t FROM shift_templates WHERE id = NEW.template_id;
    IF NEW.start_time < t.start_time OR NEW.end_time > t.end_time THEN
        RAISE EXCEPTION 'activity_outside_shift' USING ERRCODE = 'AQ003';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER shift_template_activities_inside BEFORE INSERT OR UPDATE ON shift_template_activities
    FOR EACH ROW EXECUTE FUNCTION aq_check_template_activity();

-- Cambiar el rango de una plantilla no puede dejar actividades fuera de ella.
CREATE FUNCTION aq_check_template_range() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM shift_template_activities a WHERE a.template_id = NEW.id
               AND (a.start_time < NEW.start_time OR a.end_time > NEW.end_time)) THEN
        RAISE EXCEPTION 'activity_outside_shift' USING ERRCODE = 'AQ003';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER shift_templates_range BEFORE UPDATE OF start_time, end_time ON shift_templates
    FOR EACH ROW EXECUTE FUNCTION aq_check_template_range();

-- Los catálogos no se borran desde la API (se desactivan): sin DELETE. DELETE solo donde la
-- API "reemplaza" listas dependientes: horas y excepciones de calendario, actividades de plantilla.
GRANT SELECT, INSERT, UPDATE ON calendars, unit_calendars, activities, work_profiles,
    employee_work_profiles, shift_templates TO aquaplan_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON calendar_hours, calendar_exceptions,
    shift_template_activities TO aquaplan_app;
