-- magic_certifications, schema version 2: the people enrolled in a version
-- of a course, and their attempts of its quizzes.

CREATE TABLE magic_certifications.enrollments (
    id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    course_id   bigint NOT NULL,
    number      int NOT NULL,
    learner     text NOT NULL CHECK (learner <> ''),
    enrolled_at timestamptz NOT NULL DEFAULT now(),
    claimed_at  timestamptz,
    grade       double precision CHECK (grade BETWEEN 0 AND 100),
    FOREIGN KEY (course_id, number) REFERENCES magic_certifications.versions (course_id, number),
    CHECK ((claimed_at IS NULL) = (grade IS NULL))
);
COMMENT ON TABLE magic_certifications.enrollments IS
    'A learner enrolled in a course, in the version that was its newest published when they were, which they keep.';
COMMENT ON COLUMN magic_certifications.enrollments.id IS 'The enrollment, as the application names it.';
COMMENT ON COLUMN magic_certifications.enrollments.course_id IS 'The course.';
COMMENT ON COLUMN magic_certifications.enrollments.number IS
    'The number of the version it takes, published when the learner was enrolled.';
COMMENT ON COLUMN magic_certifications.enrollments.learner IS
    'Who takes it, as the application names them: an identifier the crate does not read.';
COMMENT ON COLUMN magic_certifications.enrollments.enrolled_at IS 'When the learner was enrolled.';
COMMENT ON COLUMN magic_certifications.enrollments.claimed_at IS
    'When the certificate was claimed; null before. From then on the grade no longer moves.';
COMMENT ON COLUMN magic_certifications.enrollments.grade IS
    'The final grade the certificate was claimed with, from 0 to 100, unrounded; null before it was.';

CREATE INDEX enrollments_learner ON magic_certifications.enrollments (learner);
CREATE INDEX enrollments_version ON magic_certifications.enrollments (course_id, number);

CREATE TABLE magic_certifications.attempts (
    id                     bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    enrollment_id          bigint NOT NULL REFERENCES magic_certifications.enrollments (id),
    quiz                   text NOT NULL,
    number                 smallint NOT NULL CHECK (number > 0),
    questions              jsonb NOT NULL CHECK (jsonb_typeof(questions) = 'array'),
    honor_code_accepted_at timestamptz NOT NULL,
    started_at             timestamptz NOT NULL DEFAULT now(),
    submitted_at           timestamptz,
    answers                jsonb CHECK (jsonb_typeof(answers) = 'array'),
    correct                smallint CHECK (correct >= 0),
    UNIQUE (enrollment_id, quiz, number),
    CHECK ((submitted_at IS NULL) = (answers IS NULL)),
    CHECK ((submitted_at IS NULL) = (correct IS NULL))
);
COMMENT ON TABLE magic_certifications.attempts IS
    'An attempt of a quiz by an enrollment: the questions it drew, and once submitted the answers and how many were right.';
COMMENT ON COLUMN magic_certifications.attempts.id IS 'The attempt, as the application names it.';
COMMENT ON COLUMN magic_certifications.attempts.enrollment_id IS 'The enrollment it is of.';
COMMENT ON COLUMN magic_certifications.attempts.quiz IS 'The key of the quiz, in the version of the enrollment.';
COMMENT ON COLUMN magic_certifications.attempts.number IS 'Which of the quiz''s attempts it is, from 1.';
COMMENT ON COLUMN magic_certifications.attempts.questions IS
    'The keys of the questions it drew from the quiz''s pool, in the order it asks them.';
COMMENT ON COLUMN magic_certifications.attempts.honor_code_accepted_at IS
    'When the learner accepted the honor code, as the attempt was started.';
COMMENT ON COLUMN magic_certifications.attempts.started_at IS 'When it was started.';
COMMENT ON COLUMN magic_certifications.attempts.submitted_at IS 'When it was submitted; null while it is open.';
COMMENT ON COLUMN magic_certifications.attempts.answers IS
    'What was chosen, as the crate''s answers: a question and the keys of its choices each; null while it is open.';
COMMENT ON COLUMN magic_certifications.attempts.correct IS
    'How many of the questions were answered right, written once for the application''s own queries: the crate works the score out from the answers; null while it is open.';

-- One attempt open at a time per quiz: one left half-answered is the one
-- the learner comes back to.
CREATE UNIQUE INDEX attempts_one_open ON magic_certifications.attempts (enrollment_id, quiz)
    WHERE submitted_at IS NULL;
