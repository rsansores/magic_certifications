-- magic_certifications, schema version 7: a version counts the times it
-- was written, so that an editor does not write over what another saved;
-- an open attempt keeps the answers saved on it, so that it is continued
-- where it was left; and a link keeps the title of its feature, so that it
-- still has one when the application no longer lists the feature.

-- No row is rewritten nor any trigger fired: each column is added with a
-- constant default, a published version's row included.
ALTER TABLE magic_certifications.versions
    ADD COLUMN revision int NOT NULL DEFAULT 1 CHECK (revision > 0);
COMMENT ON COLUMN magic_certifications.versions.revision IS
    'How many times it was written: 1 when it is opened, one more each time its draft is saved. An editor sends back the one it read, and a draft saved since is not written over.';

ALTER TABLE magic_certifications.attempts
    ADD COLUMN saved jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(saved) = 'array');
COMMENT ON COLUMN magic_certifications.attempts.saved IS
    'The answers saved on it while it is open, as the crate''s answers, for its learner to continue it: they grade nothing until it is submitted, and are emptied then.';

ALTER TABLE magic_certifications.lesson_features
    ADD COLUMN title text NOT NULL DEFAULT '';
COMMENT ON COLUMN magic_certifications.lesson_features.title IS
    'The feature''s title when the lesson was linked to it or its video was last confirmed, for when the application no longer lists the feature; empty for a link older than this column, until then.';

-- Every certificate, as the application's staff search them: by the
-- holder's folded name in its order, whatever its validity.
CREATE INDEX certificates_search ON magic_certifications.certificates (search, number);
