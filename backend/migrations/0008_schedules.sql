-- Sprint 2 (S2-01): versiones de horario, turnos y actividades (ADR-028/029).
-- Horas en hora local de pared (work_date + start_time/end_time); un turno no cruza medianoche.
--
-- SQLSTATE propios (clase AQ), mapeables de forma fiable por el servidor:
--   AQ001  version_not_editable   INSERT/UPDATE/DELETE sobre turnos/actividades de una versión no 'draft'
--   AQ002  date_outside_period    work_date fuera del periodo de la versión
--   AQ003  activity_outside_shift actividad fuera del turno (o de la plantilla, ver 0007)
--   AQ004  invalid_timezone       zona IANA inexistente (ver 0007)
-- Los solapes (EXCLUDE) y demás CHECK usan los SQLSTATE estándar 23P01 / 23514.

CREATE TABLE schedule_versions (
    id                uuid PRIMARY KEY DEFAULT uuidv7(),
    unit_id           uuid NOT NULL REFERENCES org_units (id),
    period            daterange NOT NULL CHECK (
        NOT isempty(period) AND lower(period) IS NOT NULL AND upper(period) IS NOT NULL
        AND lower_inc(period) AND NOT upper_inc(period)
        AND upper(period) - lower(period) BETWEEN 1 AND 42),
    kind              text NOT NULL CHECK (kind IN ('plan', 'scenario')),
    status            text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'in_review', 'published', 'superseded', 'discarded')),
    base_version_id   uuid REFERENCES schedule_versions (id),
    label             text NOT NULL CHECK (btrim(label) <> '' AND length(label) <= 200),
    revision          integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_by        uuid NOT NULL REFERENCES users (id),
    created_at        timestamptz NOT NULL DEFAULT now(),
    status_changed_at timestamptz NOT NULL DEFAULT now(),
    status_changed_by uuid REFERENCES users (id),
    EXCLUDE USING gist (unit_id WITH =, period WITH &&) WHERE (kind = 'plan' AND status = 'published')
);
CREATE INDEX schedule_versions_unit_idx ON schedule_versions (unit_id, status);
CREATE INDEX schedule_versions_period_idx ON schedule_versions USING gist (period);
CREATE INDEX schedule_versions_base_idx ON schedule_versions (base_version_id);

CREATE TABLE shift_assignments (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    version_id  uuid NOT NULL REFERENCES schedule_versions (id),
    employee_id uuid NOT NULL REFERENCES employees (id),
    work_date   date NOT NULL,
    start_time  time NOT NULL,
    end_time    time NOT NULL,
    modality    text NOT NULL CHECK (modality IN ('onsite', 'remote')),
    note        text CHECK (note IS NULL OR length(note) <= 200),
    template_id uuid REFERENCES shift_templates (id),
    revision    integer NOT NULL DEFAULT 1 CHECK (revision >= 1),
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now(),
    CHECK (end_time > start_time),
    EXCLUDE USING gist (version_id WITH =, employee_id WITH =,
        tsrange(work_date + start_time, work_date + end_time) WITH &&)
);
CREATE INDEX shift_assignments_version_date_idx ON shift_assignments (version_id, work_date);
CREATE INDEX shift_assignments_version_employee_idx ON shift_assignments (version_id, employee_id);
CREATE INDEX shift_assignments_employee_date_idx ON shift_assignments (employee_id, work_date);
CREATE INDEX shift_assignments_template_idx ON shift_assignments (template_id) WHERE template_id IS NOT NULL;

CREATE TABLE activity_assignments (
    id          uuid PRIMARY KEY DEFAULT uuidv7(),
    shift_id    uuid NOT NULL REFERENCES shift_assignments (id) ON DELETE CASCADE,
    activity_id uuid NOT NULL REFERENCES activities (id),
    start_time  time NOT NULL,
    end_time    time NOT NULL,
    CHECK (end_time > start_time),
    EXCLUDE USING gist (shift_id WITH =,
        tsrange(date '2000-01-01' + start_time, date '2000-01-01' + end_time) WITH &&)
);
CREATE INDEX activity_assignments_activity_idx ON activity_assignments (activity_id);

-- AQ002: el día del turno debe pertenecer al periodo de su versión (y la versión no puede
-- recortar su periodo dejando turnos fuera).
CREATE FUNCTION aq_check_shift_date() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE p daterange;
BEGIN
    SELECT period INTO p FROM schedule_versions WHERE id = NEW.version_id;
    IF NOT (p @> NEW.work_date) THEN
        RAISE EXCEPTION 'date_outside_period' USING ERRCODE = 'AQ002';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER shift_assignments_period BEFORE INSERT OR UPDATE OF version_id, work_date ON shift_assignments
    FOR EACH ROW EXECUTE FUNCTION aq_check_shift_date();

CREATE FUNCTION aq_check_version_period() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM shift_assignments s WHERE s.version_id = NEW.id
               AND NOT (NEW.period @> s.work_date)) THEN
        RAISE EXCEPTION 'date_outside_period' USING ERRCODE = 'AQ002';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER schedule_versions_period BEFORE UPDATE OF period ON schedule_versions
    FOR EACH ROW EXECUTE FUNCTION aq_check_version_period();

-- AQ003: la actividad debe quedar dentro de su turno.
CREATE FUNCTION aq_check_activity_inside() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE s shift_assignments%ROWTYPE;
BEGIN
    SELECT * INTO s FROM shift_assignments WHERE id = NEW.shift_id;
    IF NEW.start_time < s.start_time OR NEW.end_time > s.end_time THEN
        RAISE EXCEPTION 'activity_outside_shift' USING ERRCODE = 'AQ003';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER activity_assignments_inside BEFORE INSERT OR UPDATE ON activity_assignments
    FOR EACH ROW EXECUTE FUNCTION aq_check_activity_inside();

-- Cambiar el rango de un turno no puede dejar actividades fuera. DEFERRABLE INITIALLY DEFERRED:
-- el servidor puede actualizar el turno y reemplazar sus actividades en cualquier orden dentro
-- de la transacción; se comprueba al confirmar (el error AQ003 aparece entonces en el COMMIT).
CREATE FUNCTION aq_check_shift_range() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM activity_assignments a WHERE a.shift_id = NEW.id
               AND (a.start_time < NEW.start_time OR a.end_time > NEW.end_time)) THEN
        RAISE EXCEPTION 'activity_outside_shift' USING ERRCODE = 'AQ003';
    END IF;
    RETURN NULL;
END $$;
CREATE CONSTRAINT TRIGGER shift_assignments_range AFTER UPDATE OF start_time, end_time ON shift_assignments
    DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION aq_check_shift_range();

-- AQ001: inmutabilidad (ADR-028). Solo se editan versiones 'draft'. FOR SHARE bloquea un
-- cambio de estado concurrente hasta que termine la edición (sin carreras publicar/editar).
CREATE FUNCTION aq_status_of_version(v uuid) RETURNS text LANGUAGE sql AS $$
    SELECT status FROM schedule_versions WHERE id = v FOR SHARE $$;

CREATE FUNCTION aq_shift_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP <> 'INSERT' AND aq_status_of_version(OLD.version_id) IS DISTINCT FROM 'draft' THEN
        RAISE EXCEPTION 'version_not_editable' USING ERRCODE = 'AQ001';
    END IF;
    IF TG_OP <> 'DELETE' AND aq_status_of_version(NEW.version_id) IS DISTINCT FROM 'draft' THEN
        RAISE EXCEPTION 'version_not_editable' USING ERRCODE = 'AQ001';
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END $$;
CREATE TRIGGER shift_assignments_immutable BEFORE INSERT OR UPDATE OR DELETE ON shift_assignments
    FOR EACH ROW EXECUTE FUNCTION aq_shift_immutable();

-- En el borrado en cascada desde un turno, este ya no es visible (su propio borrado ya pasó
-- por aq_shift_immutable): si el turno no existe se permite; si existe, se exige 'draft'.
CREATE FUNCTION aq_activity_immutable() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE st text; sid uuid;
BEGIN
    sid := CASE WHEN TG_OP = 'INSERT' THEN NEW.shift_id ELSE OLD.shift_id END;
    SELECT aq_status_of_version(s.version_id) INTO st FROM shift_assignments s WHERE s.id = sid;
    IF NOT FOUND THEN
        IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
        RAISE EXCEPTION 'version_not_editable' USING ERRCODE = 'AQ001';
    END IF;
    IF st IS DISTINCT FROM 'draft' THEN
        RAISE EXCEPTION 'version_not_editable' USING ERRCODE = 'AQ001';
    END IF;
    IF TG_OP = 'UPDATE' AND NEW.shift_id <> OLD.shift_id THEN
        SELECT aq_status_of_version(s.version_id) INTO st FROM shift_assignments s WHERE s.id = NEW.shift_id;
        IF st IS DISTINCT FROM 'draft' THEN
            RAISE EXCEPTION 'version_not_editable' USING ERRCODE = 'AQ001';
        END IF;
    END IF;
    RETURN CASE WHEN TG_OP = 'DELETE' THEN OLD ELSE NEW END;
END $$;
CREATE TRIGGER activity_assignments_immutable BEFORE INSERT OR UPDATE OR DELETE ON activity_assignments
    FOR EACH ROW EXECUTE FUNCTION aq_activity_immutable();

-- Versiones: nunca se borran (sin DELETE). Turnos/actividades: DELETE permitido (el trigger AQ001
-- lo limita a borradores; descartar un borrador solo cambia su estado).
GRANT SELECT, INSERT, UPDATE ON schedule_versions TO aquaplan_app;
GRANT SELECT, INSERT, UPDATE, DELETE ON shift_assignments, activity_assignments TO aquaplan_app;
