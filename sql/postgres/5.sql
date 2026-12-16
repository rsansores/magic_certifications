-- magic_certifications, schema version 5: the features a lesson covers are
-- a fact about its video, not a part of its version, so a published
-- version's lessons are linked, unlinked and confirmed like a draft's.

DROP TRIGGER lesson_features_published_only_confirmed ON magic_certifications.lesson_features;
DROP FUNCTION magic_certifications.refuse_published_link();
DROP TRIGGER lesson_features_published_never_truncated ON magic_certifications.lesson_features;
DROP FUNCTION magic_certifications.refuse_published_links_truncate();

COMMENT ON TABLE magic_certifications.lesson_features IS
    'A feature of the application a lesson of a version covers, a draft or a published one: a fact about the lesson''s video, not a part of the version, which never changes once published. Copied to the next draft opened; a feature the application no longer lists is let go when the lesson''s video is confirmed.';
