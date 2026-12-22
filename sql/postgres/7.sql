-- magic_certifications, schema version 7: a course counts the writes of
-- its drafts, and a version keeps the count of the write that left it as it
-- is, so that an editor does not write over, nor publish, what another saved;
-- an open attempt keeps the answers saved on it, so that it is continued
-- where it was left; and a link keeps the title of its feature, so that it
-- still has one when the application no longer lists the feature.

-- No row is rewritten nor any trigger fired: each column is added with a
-- constant default, a published version's row included.
ALTER TABLE magic_certifications.versions
    ADD COLUMN revision int NOT NULL DEFAULT 1 CHECK (revision > 0);
COMMENT ON COLUMN magic_certifications.versions.revision IS
    'The write of its course''s drafts that left it as it is (courses.revision then): one more each time its draft is saved. An editor sends back the one it read, and a draft saved since is not written over, nor published.';

-- The count is the course's, not the draft's: a draft discarded and
-- opened again under the same number never takes a revision it had.
ALTER TABLE magic_certifications.courses
    ADD COLUMN revision int NOT NULL DEFAULT 1 CHECK (revision > 0);
COMMENT ON COLUMN magic_certifications.courses.revision IS
    'How many times a draft of it was written, the opening of each counted: the revision of the last one written. It only grows, so that no two states of a version number''s drafts share a revision.';

ALTER TABLE magic_certifications.attempts
    ADD COLUMN saved jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(saved) = 'array');
COMMENT ON COLUMN magic_certifications.attempts.saved IS
    'The answers saved on it while it is open, as the crate''s answers, for its learner to continue it: they grade nothing until it is submitted, and are emptied then.';

ALTER TABLE magic_certifications.lesson_features
    ADD COLUMN title text NOT NULL DEFAULT '';
COMMENT ON COLUMN magic_certifications.lesson_features.title IS
    'The feature''s title when the lesson was linked to it or its video was last confirmed, for when the application no longer lists the feature; empty for a link older than this column, until then.';

-- Every certificate, as the application's staff page through them: in
-- the order of the holder's folded name, whatever its validity, a page
-- read off the index without sorting them all.
CREATE INDEX certificates_search ON magic_certifications.certificates (search, number);
