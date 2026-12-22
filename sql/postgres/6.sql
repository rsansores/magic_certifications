-- magic_certifications, schema version 6: an attempt keeps the version it
-- was started in, so that it asks and is graded by that version's quiz
-- when its enrollment is moved to a newer one; and the lessons a learner
-- has seen.

ALTER TABLE magic_certifications.attempts ADD COLUMN version int;

UPDATE magic_certifications.attempts a
   SET version = e.number
  FROM magic_certifications.enrollments e
 WHERE e.id = a.enrollment_id;

ALTER TABLE magic_certifications.attempts
    ALTER COLUMN version SET NOT NULL,
    ADD CHECK (version > 0);

COMMENT ON COLUMN magic_certifications.attempts.version IS
    'The number of the version of the course it was started in, whose quiz it asks and is graded by: its enrollment''s own, unless the enrollment was moved to a newer one since.';

COMMENT ON COLUMN magic_certifications.versions.content IS
    'What it teaches, as the crate''s Content: its title, summary, settings and syllabus of lessons and quizzes under the headings of its sections. Read and written whole, and checked by the crate before it is written.';

COMMENT ON COLUMN magic_certifications.attempts.quiz IS
    'The key of the quiz, in the version it was started in; it counts for the quiz of the same key in the version its enrollment takes.';

COMMENT ON TABLE magic_certifications.enrollments IS
    'A learner taking a course: enrolled in the version that was its newest published, which they keep until the application moves the course''s enrollments to a newer one. A learner may be enrolled more than once.';
COMMENT ON COLUMN magic_certifications.enrollments.number IS
    'The number of the version it takes: the newest published when it was enrolled, or the one the application moved it to since.';

CREATE TABLE magic_certifications.lessons_seen (
    enrollment_id bigint NOT NULL REFERENCES magic_certifications.enrollments (id),
    lesson        text NOT NULL CHECK (lesson <> ''),
    seen_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (enrollment_id, lesson)
);

COMMENT ON TABLE magic_certifications.lessons_seen IS
    'A lesson a learner has seen, as the application said: what a syllabus ticks. It grades nothing, and is kept by the lesson''s key when the enrollment is moved to a newer version.';
COMMENT ON COLUMN magic_certifications.lessons_seen.enrollment_id IS 'The enrollment whose learner saw it.';
COMMENT ON COLUMN magic_certifications.lessons_seen.lesson IS
    'The key of the lesson, in the version the enrollment took when it was seen.';
COMMENT ON COLUMN magic_certifications.lessons_seen.seen_at IS 'When it was first seen: kept for whoever reads the table, the crate does not answer it.';
