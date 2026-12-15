-- magic_certifications, schema version 1: courses and their versions, each
-- a draft until it is published, and never changed once it is.

CREATE SCHEMA magic_certifications;
COMMENT ON SCHEMA magic_certifications IS
    'The tables of magic_certifications: courses, their versions and what the people who take them do.';

CREATE TABLE magic_certifications.version (
    id      int PRIMARY KEY CHECK (id = 1),
    version int NOT NULL
);
COMMENT ON TABLE magic_certifications.version IS
    'The version of these tables, one row: the crate refuses a database at another.';
COMMENT ON COLUMN magic_certifications.version.id IS 'Always 1: the table has one row.';
COMMENT ON COLUMN magic_certifications.version.version IS
    'The last step of sql/postgres/ the database has run.';

CREATE TABLE magic_certifications.courses (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    created_at timestamptz NOT NULL DEFAULT now()
);
COMMENT ON TABLE magic_certifications.courses IS
    'A course: what stays the same across its versions, which hold everything it teaches.';
COMMENT ON COLUMN magic_certifications.courses.id IS 'The course, as the application names it.';
COMMENT ON COLUMN magic_certifications.courses.created_at IS 'When the course was created.';

CREATE TABLE magic_certifications.versions (
    course_id    bigint NOT NULL REFERENCES magic_certifications.courses (id),
    number       int NOT NULL CHECK (number > 0),
    content      jsonb NOT NULL CHECK (jsonb_typeof(content) = 'object'),
    created_at   timestamptz NOT NULL DEFAULT now(),
    published_at timestamptz,
    PRIMARY KEY (course_id, number)
);
COMMENT ON TABLE magic_certifications.versions IS
    'A version of a course: a draft until it is published, then never changed, so that whoever started it keeps exactly what they started.';
COMMENT ON COLUMN magic_certifications.versions.course_id IS 'The course it is a version of.';
COMMENT ON COLUMN magic_certifications.versions.number IS
    'Its number, from 1, in the order the versions were opened.';
COMMENT ON COLUMN magic_certifications.versions.content IS
    'What it teaches, as the crate''s Content: its title, summary, settings and syllabus of lessons and quizzes. Read and written whole, and checked by the crate before it is written.';
COMMENT ON COLUMN magic_certifications.versions.created_at IS 'When the version was opened.';
COMMENT ON COLUMN magic_certifications.versions.published_at IS
    'When it was published; null while it is a draft.';

-- One draft at a time: a course has at most one version not published.
CREATE UNIQUE INDEX versions_one_draft ON magic_certifications.versions (course_id)
    WHERE published_at IS NULL;

-- A published version is never changed nor deleted, whatever writes to it:
-- the crate refuses it first, and these refuse it for anything else, a
-- TRUNCATE included.
CREATE FUNCTION magic_certifications.refuse_published_change() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.published_at IS NOT NULL THEN
        RAISE EXCEPTION 'version % of course % is published, and a published version never changes',
            OLD.number, OLD.course_id
            USING ERRCODE = 'MCP01';
    END IF;
    RETURN CASE TG_OP WHEN 'DELETE' THEN OLD ELSE NEW END;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_published_change() IS
    'Refuses, with SQLSTATE MCP01, an update or a delete of a published version.';

CREATE TRIGGER versions_published_never_change
    BEFORE UPDATE OR DELETE ON magic_certifications.versions
    FOR EACH ROW EXECUTE FUNCTION magic_certifications.refuse_published_change();

CREATE FUNCTION magic_certifications.refuse_published_truncate() RETURNS trigger
    LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT FROM magic_certifications.versions WHERE published_at IS NOT NULL) THEN
        RAISE EXCEPTION 'a version is published, and a published version never changes'
            USING ERRCODE = 'MCP01';
    END IF;
    RETURN NULL;
END
$$;
COMMENT ON FUNCTION magic_certifications.refuse_published_truncate() IS
    'Refuses, with SQLSTATE MCP01, a truncate of the versions while one of them is published.';

CREATE TRIGGER versions_published_never_truncated
    BEFORE TRUNCATE ON magic_certifications.versions
    FOR EACH STATEMENT EXECUTE FUNCTION magic_certifications.refuse_published_truncate();
