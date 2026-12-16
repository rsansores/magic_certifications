-- magic_certifications, schema version 4: the features of the application
-- each lesson of a version covers.

CREATE TABLE magic_certifications.lesson_features (
    course_id   bigint NOT NULL,
    number      int NOT NULL,
    lesson      text NOT NULL CHECK (lesson <> ''),
    feature     text NOT NULL CHECK (feature <> ''),
    fingerprint text NOT NULL CHECK (fingerprint <> ''),
    PRIMARY KEY (course_id, number, lesson, feature),
    FOREIGN KEY (course_id, number) REFERENCES magic_certifications.versions (course_id, number)
);
COMMENT ON TABLE magic_certifications.lesson_features IS
    'A feature of the application a lesson of a version covers. Linked while the version is a draft and copied to the next draft opened; on a published version only the fingerprint moves, when the lesson''s video is confirmed, and a feature the application no longer lists is let go (refuse_published_link).';
COMMENT ON COLUMN magic_certifications.lesson_features.course_id IS 'The course of the version.';
COMMENT ON COLUMN magic_certifications.lesson_features.number IS 'The version''s number.';
COMMENT ON COLUMN magic_certifications.lesson_features.lesson IS
    'The key of the lesson, in the version''s syllabus.';
COMMENT ON COLUMN magic_certifications.lesson_features.feature IS
    'The key of the feature, as the application lists it.';
COMMENT ON COLUMN magic_certifications.lesson_features.fingerprint IS
    'The feature''s fingerprint when the lesson was linked to it or its video was last confirmed: another in the application''s list means the video may no longer show what the feature does.';

-- A published version's links are never added to nor moved, whatever
-- writes to them: only a fingerprint changes, as a video is confirmed, and
-- a link the application no longer lists is let go then. Nor is the table
-- truncated while it holds a published version's links.
CREATE FUNCTION magic_certifications.refuse_published_link() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'UPDATE' AND (OLD.course_id, OLD.number, OLD.lesson, OLD.feature)
                         IS NOT DISTINCT FROM (NEW.course_id, NEW.number, NEW.lesson, NEW.feature) THEN
        RETURN NEW;
    END IF;
    IF EXISTS (SELECT FROM magic_certifications.versions v
                WHERE v.published_at IS NOT NULL
                  AND ((v.course_id, v.number) = (NEW.course_id, NEW.number)
                       OR (TG_OP = 'UPDATE' AND (v.course_id, v.number) = (OLD.course_id, OLD.number)))) THEN
        RAISE EXCEPTION 'version % of course % is published, and a published version is linked to no other feature',
            NEW.number, NEW.course_id
            USING ERRCODE = 'MCP01';
    END IF;
    RETURN NEW;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_published_link() IS
    'Refuses, with SQLSTATE MCP01, a link added to a published version, or one moved to another lesson, feature or version.';

CREATE TRIGGER lesson_features_published_only_confirmed
    BEFORE INSERT OR UPDATE ON magic_certifications.lesson_features
    FOR EACH ROW EXECUTE FUNCTION magic_certifications.refuse_published_link();

CREATE FUNCTION magic_certifications.refuse_published_links_truncate() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT FROM magic_certifications.lesson_features l
                 JOIN magic_certifications.versions v USING (course_id, number)
                WHERE v.published_at IS NOT NULL) THEN
        RAISE EXCEPTION 'a published version is linked to features, and its links are never truncated'
            USING ERRCODE = 'MCP01';
    END IF;
    RETURN NULL;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_published_links_truncate() IS
    'Refuses, with SQLSTATE MCP01, a truncate of the links while one of them is a published version''s.';

CREATE TRIGGER lesson_features_published_never_truncated
    BEFORE TRUNCATE ON magic_certifications.lesson_features
    FOR EACH STATEMENT EXECUTE FUNCTION magic_certifications.refuse_published_links_truncate();
