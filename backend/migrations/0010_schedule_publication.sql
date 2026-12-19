-- Sprint 3 (S3-01): publicación simulada. Transiciones de estado y metadatos de publicación.
-- SQLSTATE propios (continúan AQ001-AQ004 de 0007/0008):
--   AQ005  invalid_status_transition  transición no permitida, o cambio de campos inmutables fuera de borrador
--   AQ006  scenario_not_publishable   un escenario (kind='scenario') nunca puede estar 'published'
ALTER TABLE schedule_versions
    ADD COLUMN published_at timestamptz,
    ADD COLUMN published_by uuid REFERENCES users (id),
    ADD COLUMN superseded_by_version_id uuid REFERENCES schedule_versions (id),
    ADD COLUMN published_note text CHECK (published_note IS NULL OR length(published_note) <= 500);
CREATE INDEX schedule_versions_superseded_by_idx ON schedule_versions (superseded_by_version_id)
    WHERE superseded_by_version_id IS NOT NULL;

CREATE FUNCTION aq_version_guard() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.kind = 'scenario' AND NEW.status = 'published' THEN
        RAISE EXCEPTION 'scenario_not_publishable' USING ERRCODE = 'AQ006';
    END IF;
    IF TG_OP = 'UPDATE' THEN
        IF NEW.status <> OLD.status AND NOT (
               (OLD.status = 'draft'     AND NEW.status IN ('in_review', 'published', 'discarded'))
            OR (OLD.status = 'in_review' AND NEW.status IN ('draft', 'published', 'discarded'))
            OR (OLD.status = 'published' AND NEW.status = 'superseded')) THEN
            RAISE EXCEPTION 'invalid_status_transition' USING ERRCODE = 'AQ005';
        END IF;
        -- Identidad de la versión congelada al salir de borrador.
        IF OLD.status <> 'draft' AND (NEW.unit_id <> OLD.unit_id OR NEW.period <> OLD.period
               OR NEW.kind <> OLD.kind OR NEW.base_version_id IS DISTINCT FROM OLD.base_version_id) THEN
            RAISE EXCEPTION 'invalid_status_transition' USING ERRCODE = 'AQ005';
        END IF;
        -- Una vez publicada, quién y cuándo no cambian.
        IF OLD.published_at IS NOT NULL AND (NEW.published_at IS DISTINCT FROM OLD.published_at
               OR NEW.published_by IS DISTINCT FROM OLD.published_by) THEN
            RAISE EXCEPTION 'invalid_status_transition' USING ERRCODE = 'AQ005';
        END IF;
        IF NEW.status = 'published' AND OLD.status <> 'published' THEN
            NEW.published_at := coalesce(NEW.published_at, now());
        END IF;
    ELSIF NEW.status = 'published' THEN
        NEW.published_at := coalesce(NEW.published_at, now());
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER schedule_versions_guard BEFORE INSERT OR UPDATE ON schedule_versions
    FOR EACH ROW EXECUTE FUNCTION aq_version_guard();
