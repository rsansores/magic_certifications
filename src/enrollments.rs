//! Learners taking a course, read and written in the application's
//! database, over a connection or its transaction, like [`courses`].
//!
//! A learner is enrolled in the newest version published, and keeps it
//! until the application moves the course's enrollments to a newer one
//! ([`advance`]). An attempt of a quiz is started once the honor code is
//! accepted, draws its questions at random from the quiz's pool, stays open
//! until it is submitted, and is graded then: right is exactly the correct
//! choices. It asks and is graded by the quiz of the version it was started
//! in, wherever its enrollment is moved since. A quiz's grade is the best
//! of its attempts; the final grade, the plain average of the version's
//! quizzes ([`grading`]). At the grade that certifies the certificate is
//! claimed, and the grade is frozen; when that grade is out of reach the
//! enrollment has failed, and takes no more attempts — its lessons stay
//! open ([`version`]), and the application says which its learner has seen
//! ([`see`]).
//!
//! [`courses`]: crate::courses
//! [`grading`]: crate::grading

use crate::check::{text, Invalid, InvalidCode};
use crate::courses;
use crate::grading::{self, Grade, QuizStanding, Score, Status};
use crate::learning::{
    Answer, AskedQuestion, Attempt, AttemptId, ChoiceKey, Coursework, Enrollment, EnrollmentId,
    Marked, Outcome, Progress, QuizProgress, Random,
};
use crate::limits::LONGEST_LEARNER;
use crate::model::{CourseId, Item, Lesson, Question, Quiz, Version};
use crate::Error;
use sqlx::types::Json;
use sqlx::{Connection, PgConnection};
use std::collections::{BTreeSet, HashMap, HashSet};
use time::OffsetDateTime;

type EnrollmentRow = (
    i64,
    i64,
    i32,
    String,
    OffsetDateTime,
    Option<OffsetDateTime>,
    Option<f64>,
);

const ENROLLMENT: &str = "SELECT id, course_id, number, learner, enrolled_at, claimed_at, grade \
                          FROM magic_certifications.enrollments";

fn enrollment_of(
    (id, course, version, learner, enrolled_at, claimed_at, grade): EnrollmentRow,
) -> Enrollment {
    Enrollment {
        id: EnrollmentId(id),
        course: CourseId(course),
        version,
        learner,
        enrolled_at,
        claimed_at,
        grade: grade.map(Grade::new),
    }
}

type AttemptRow = (
    i64,
    i64,
    String,
    i32,
    i16,
    Json<Vec<String>>,
    OffsetDateTime,
    OffsetDateTime,
    Option<OffsetDateTime>,
    Option<Json<Vec<Answer>>>,
    Json<Vec<Answer>>,
);

/// The columns of an [`AttemptRow`], in its order.
macro_rules! attempt_columns {
    () => {
        "id, enrollment_id, quiz, version, number, questions, \
         honor_code_accepted_at, started_at, submitted_at, answers, saved"
    };
}

const ATTEMPT: &str = concat!(
    "SELECT ",
    attempt_columns!(),
    " FROM magic_certifications.attempts"
);

/// Enrolls `learner` in the course `id`, in its newest version published,
/// which they keep until [`advance`] moves them to a newer one. A learner
/// may be enrolled more than once: each enrollment starts the course again.
///
/// The course is held as it is (`FOR SHARE`) until the transaction ends —
/// this call's own, or the caller's when it has one: a publication waits
/// for it, and so does every other write of the course. Keep such a
/// transaction short, and enroll first in it: one that already holds an
/// enrollment or moved the course's (`start`, `submit`, `claim`,
/// [`advance`]) and then enrolls may deadlock with a publication, which
/// the database ends as [`Error::Database`], to be tried again.
///
/// # Errors
///
/// [`Error::Refused`] at `learner` when it is blank, longer than
/// [`LONGEST_LEARNER`] characters or holds U+0000, or with
/// [`InvalidCode::NotPublished`] at `course` when no version is published;
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn enroll(
    conn: &mut PgConnection,
    id: CourseId,
    learner: &str,
) -> Result<Enrollment, Error> {
    text("learner", learner, LONGEST_LEARNER, true)?;
    let mut tx = conn.begin().await?;
    // The course held as it is until the enrollment is written: behind a
    // publication under way, and the move that may follow it in its
    // transaction, and before any that starts meanwhile.
    courses::share(&mut tx, id).await?;
    let Some(version) = courses::newest_published(&mut tx, id).await? else {
        return Err(Invalid::new(
            "course",
            InvalidCode::NotPublished,
            "has no version published, so no one can start it",
        )
        .into());
    };
    let row: EnrollmentRow = sqlx::query_as(
        "INSERT INTO magic_certifications.enrollments (course_id, number, learner) \
         VALUES ($1, $2, $3) \
         RETURNING id, course_id, number, learner, enrolled_at, claimed_at, grade",
    )
    .bind(id.0)
    .bind(version.number)
    .bind(learner)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(enrollment_of(row))
}

/// The enrollment `id`.
///
/// # Errors
///
/// [`Error::NoEnrollment`]; [`Error::Database`].
pub async fn enrollment(conn: &mut PgConnection, id: EnrollmentId) -> Result<Enrollment, Error> {
    let row: Option<EnrollmentRow> = sqlx::query_as(&format!("{ENROLLMENT} WHERE id = $1"))
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?;
    row.map(enrollment_of).ok_or(Error::NoEnrollment(id))
}

/// The enrollments of `learner`, the newest first.
///
/// # Errors
///
/// [`Error::Database`].
pub async fn of_learner(conn: &mut PgConnection, learner: &str) -> Result<Vec<Enrollment>, Error> {
    let rows: Vec<EnrollmentRow> =
        sqlx::query_as(&format!("{ENROLLMENT} WHERE learner = $1 ORDER BY id DESC"))
            .bind(learner)
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows.into_iter().map(enrollment_of).collect())
}

/// The version the enrollment `id` takes, as its learner may read it: its
/// lessons, which stay open whatever its status, and its quizzes without
/// their questions — never which choices are correct. An editor reads the
/// whole version with [`courses::version`].
///
/// # Errors
///
/// [`Error::NoEnrollment`]; [`Error::Database`].
pub async fn version(conn: &mut PgConnection, id: EnrollmentId) -> Result<Coursework, Error> {
    Ok(Coursework::from(&taken(conn, id).await?))
}

/// The whole version the enrollment `id` takes.
async fn taken(conn: &mut PgConnection, id: EnrollmentId) -> Result<Version, Error> {
    let enrollment = enrollment(conn, id).await?;
    courses::version(conn, enrollment.course, enrollment.version).await
}

/// Where the enrollment `id` stands.
///
/// # Errors
///
/// [`Error::NoEnrollment`]; [`Error::Database`].
pub async fn progress(conn: &mut PgConnection, id: EnrollmentId) -> Result<Progress, Error> {
    let state = State::read(conn, id, false).await?;
    Ok(state.progress())
}

/// Every attempt of the enrollment `id`, the oldest first.
///
/// # Errors
///
/// [`Error::NoEnrollment`]; [`Error::Database`].
pub async fn attempts(conn: &mut PgConnection, id: EnrollmentId) -> Result<Vec<Attempt>, Error> {
    let state = State::read(conn, id, false).await?;
    Ok(state
        .attempts
        .iter()
        .map(|row| attempt_of(row, state.started_in(row)))
        .collect())
}

/// The attempt `id`.
///
/// # Errors
///
/// [`Error::NoAttempt`]; [`Error::Database`].
pub async fn attempt(conn: &mut PgConnection, id: AttemptId) -> Result<Attempt, Error> {
    let row = attempt_row(conn, id).await?;
    let course = enrollment(conn, EnrollmentId(row.1)).await?.course;
    let version = courses::version(conn, course, row.3).await?;
    Ok(attempt_of(&row, &version))
}

/// Starts an attempt of the quiz `quiz` for the enrollment `id`, once the
/// learner has accepted the honor code: the quiz's number of questions,
/// drawn at random from its pool by `random`, in random order, kept with
/// the attempt. It stays open, with the same questions, until it is
/// submitted.
///
/// # Errors
///
/// [`Error::Refused`] with [`InvalidCode::Claimed`] or
/// [`InvalidCode::Failed`] at `enrollment`, with [`InvalidCode::HonorCode`]
/// at `honor_code` when `honor_code_accepted` is false, or at `quiz` with
/// [`InvalidCode::AttemptOpen`] when one is open or
/// [`InvalidCode::AttemptsSpent`] when none is left;
/// [`Error::NoEnrollment`]; [`Error::NoQuiz`] when its version has no such
/// quiz; [`Error::Database`].
pub async fn start(
    conn: &mut PgConnection,
    id: EnrollmentId,
    quiz: &str,
    honor_code_accepted: bool,
    random: &mut dyn Random,
) -> Result<Attempt, Error> {
    let mut tx = conn.begin().await?;
    let state = State::read(&mut tx, id, true).await?;
    state.takes_attempts()?;
    let found = state
        .version
        .quiz(quiz)
        .ok_or_else(|| Error::NoQuiz(quiz.to_owned()))?;
    if !honor_code_accepted {
        return Err(Invalid::new(
            "honor_code",
            InvalidCode::HonorCode,
            "was not accepted, and an attempt starts only once it is",
        )
        .into());
    }
    let standing = state.standing(found);
    if standing.open.is_some() {
        return Err(Invalid::new(
            "quiz",
            InvalidCode::AttemptOpen,
            "has an attempt open, which is submitted first",
        )
        .into());
    }
    if standing.attempts_left == 0 {
        return Err(Invalid::new("quiz", InvalidCode::AttemptsSpent, "has no attempt left").into());
    }
    let drawn = draw(found, random);
    let row: AttemptRow = sqlx::query_as(concat!(
        "INSERT INTO magic_certifications.attempts \
                (enrollment_id, quiz, version, number, questions, honor_code_accepted_at) \
         VALUES ($1, $2, $3, $4, $5, now()) RETURNING ",
        attempt_columns!()
    ))
    .bind(id.0)
    .bind(quiz)
    .bind(state.version.number)
    .bind(i16::from(standing.attempts + 1))
    .bind(Json(&drawn))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(attempt_of(&row, &state.version))
}

/// Submits the attempt `id` with `answers`, and grades it: a question is
/// right when exactly its correct choices were chosen, and one left
/// unanswered is wrong. The outcome says which were wrong, never which
/// choices are correct.
///
/// # Errors
///
/// [`Error::Refused`] with [`InvalidCode::Submitted`] at `attempt` when it
/// was submitted already, [`InvalidCode::Claimed`] at `enrollment` when the
/// certificate was claimed, or at an answer: [`InvalidCode::NotAsked`] for
/// a question the attempt did not ask or a second answer to one,
/// [`InvalidCode::NoChoice`] for a choice the question does not offer or
/// one chosen twice, [`InvalidCode::SingleChoice`] for more than one choice
/// of a single-choice question, [`InvalidCode::TooMany`] for more answers
/// than questions; [`Error::NoAttempt`]; [`Error::Database`].
pub async fn submit(
    conn: &mut PgConnection,
    id: AttemptId,
    answers: &[Answer],
) -> Result<Attempt, Error> {
    let mut tx = conn.begin().await?;
    let enrollment = EnrollmentId(attempt_row(&mut tx, id).await?.1);
    let state = State::read(&mut tx, enrollment, true).await?;
    let (started_in, asked) = state.answering(id, answers)?;
    let correct = mark(&asked, answers).iter().filter(|m| m.right).count();
    let row: AttemptRow = sqlx::query_as(concat!(
        "UPDATE magic_certifications.attempts \
            SET submitted_at = now(), answers = $2, correct = $3, saved = '[]' \
          WHERE id = $1 RETURNING ",
        attempt_columns!()
    ))
    .bind(id.0)
    .bind(Json(answers))
    .bind(i16::try_from(correct).unwrap_or(i16::MAX))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(attempt_of(&row, started_in))
}

/// Saves `answers` on the attempt `id`, which stays open: what its learner
/// has chosen so far, kept so that they continue it where they left it, on
/// any device. They replace those saved before, grade nothing, and are
/// read back as [`Attempt::saved`]; the attempt is graded only by what
/// [`submit`] is sent.
///
/// # Errors
///
/// As [`submit`]: [`Error::Refused`] with [`InvalidCode::Submitted`] at
/// `attempt` when it was submitted already, [`InvalidCode::Claimed`] at
/// `enrollment` when the certificate was claimed, or at an answer
/// ([`Attempt::check`]); [`Error::NoAttempt`]; [`Error::Database`].
pub async fn save(
    conn: &mut PgConnection,
    id: AttemptId,
    answers: &[Answer],
) -> Result<Attempt, Error> {
    let mut tx = conn.begin().await?;
    let enrollment = EnrollmentId(attempt_row(&mut tx, id).await?.1);
    let state = State::read(&mut tx, enrollment, true).await?;
    let (started_in, _) = state.answering(id, answers)?;
    let row: AttemptRow = sqlx::query_as(concat!(
        "UPDATE magic_certifications.attempts SET saved = $2 WHERE id = $1 RETURNING ",
        attempt_columns!()
    ))
    .bind(id.0)
    .bind(Json(answers))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(attempt_of(&row, started_in))
}

/// Says the learner of the enrollment `id` has seen the lesson `lesson` of
/// the version it takes: [`progress`] lists it from now on. Said again, it
/// changes nothing; it is said whatever the enrollment's status, since its
/// lessons stay open, and grades nothing. What "seen" means — the video
/// opened, or played to its end — is the application's to say.
///
/// # Errors
///
/// [`Error::NoEnrollment`]; [`Error::NoLesson`] when its version has no
/// such lesson; [`Error::Database`].
pub async fn see(conn: &mut PgConnection, id: EnrollmentId, lesson: &str) -> Result<(), Error> {
    if taken(conn, id).await?.lesson(lesson).is_none() {
        return Err(Error::NoLesson(lesson.to_owned()));
    }
    sqlx::query(
        "INSERT INTO magic_certifications.lessons_seen (enrollment_id, lesson) \
         VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(id.0)
    .bind(lesson)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Moves the enrollments of the course `id` still in progress to its
/// newest version published, and answers them as they are now, the oldest
/// first: what an application calls, in the transaction that publishes a
/// version, when its learners take what was last published rather than
/// what they started. An application that never calls it keeps each learner
/// in the version they started.
///
/// An enrollment that claimed its certificate is not moved, nor one that
/// failed: both are over. One moved keeps its attempts, each graded by the
/// quiz of the version it was started in, and they count for the quiz of
/// the same key in the newer version: its best score and the attempts it
/// has left there, by that version's settings. A key names a quiz for
/// good: a quiz the newer version no longer has stops counting, one under
/// a key never used was never taken, and one under a key an older version
/// used is that quiz again, with the attempts it had — a different quiz
/// takes a key of its own. An attempt left open stays open with the
/// questions it drew, is submitted as it was started, and is a chance
/// still left whatever the newer version allows. The lessons seen stay
/// seen, by their key.
///
/// The final grade is the newer version's — the average of its quizzes, at
/// its passing grade, with its attempts — so an enrollment moved may no
/// longer be claimable, or become so, or have failed.
///
/// The course is locked until the transaction ends, as a publication
/// locks it, and [`enroll`] waits for it: no one is left behind in an
/// older version, at the database's default isolation (read committed). Each enrollment that has attempts is read to tell
/// whether it failed, one at a time: a course with very many learners in
/// progress holds its lock for as long.
///
/// # Errors
///
/// [`Error::NoCourse`]; [`Error::Database`].
pub async fn advance(conn: &mut PgConnection, id: CourseId) -> Result<Vec<Enrollment>, Error> {
    let mut tx = conn.begin().await?;
    // No one is enrolled in an older version meanwhile, nor is another
    // published.
    courses::lock(&mut tx, id).await?;
    let Some(newest) = courses::newest_published(&mut tx, id).await? else {
        return Ok(Vec::new());
    };
    let moving = in_progress_behind(&mut tx, id, newest.number, true).await?;
    let rows: Vec<EnrollmentRow> = sqlx::query_as(
        "UPDATE magic_certifications.enrollments SET number = $2 WHERE id = ANY($1) \
         RETURNING id, course_id, number, learner, enrolled_at, claimed_at, grade",
    )
    .bind(&moving)
    .bind(newest.number)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let mut moved: Vec<Enrollment> = rows.into_iter().map(enrollment_of).collect();
    moved.sort_by_key(|enrollment| enrollment.id.0);
    Ok(moved)
}

/// The enrollments of the course `id` that [`advance`] would move were
/// version `number` its newest published, the oldest first, as they are
/// now: what an editor is shown before publishing a draft — how many
/// learners in progress the publication would reach, and who. They are
/// those taking an older version that have neither claimed their
/// certificate nor failed; the same selection [`advance`] makes, with the
/// number of the draft about to be published, or of the newest published
/// for a move not made yet.
///
/// It only reads, and locks nothing: no learner waits for it, nor a
/// publication. So it answers as of its reads — an enrollment made, or an
/// attempt submitted, between it and the publication may add or take one.
///
/// # Errors
///
/// [`Error::NoVersion`]; [`Error::Database`].
pub async fn would_advance(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
) -> Result<Vec<Enrollment>, Error> {
    courses::version(conn, id, number).await?;
    let moving = in_progress_behind(conn, id, number, false).await?;
    let rows: Vec<EnrollmentRow> =
        sqlx::query_as(&format!("{ENROLLMENT} WHERE id = ANY($1) ORDER BY id"))
            .bind(&moving)
            .fetch_all(&mut *conn)
            .await?;
    Ok(rows.into_iter().map(enrollment_of).collect())
}

/// The enrollments of the course `id` in a version older than `number`
/// that have neither claimed their certificate nor failed, the oldest
/// first: locked until the transaction ends when `lock`.
async fn in_progress_behind(
    conn: &mut PgConnection,
    id: CourseId,
    number: i32,
    lock: bool,
) -> Result<Vec<i64>, Error> {
    let behind: Vec<(i64, bool)> = sqlx::query_as(&format!(
        "SELECT e.id, EXISTS (SELECT FROM magic_certifications.attempts a \
                               WHERE a.enrollment_id = e.id) \
           FROM magic_certifications.enrollments e \
          WHERE e.course_id = $1 AND e.number < $2 AND e.claimed_at IS NULL \
          ORDER BY e.id{}",
        if lock { " FOR UPDATE OF e" } else { "" }
    ))
    .bind(id.0)
    .bind(number)
    .fetch_all(&mut *conn)
    .await?;
    // Only an enrollment with attempts may have failed: the others are
    // in progress unread.
    let mut in_progress = Vec::with_capacity(behind.len());
    for (enrollment, attempted) in behind {
        let failed = attempted
            && State::read(conn, EnrollmentId(enrollment), false)
                .await?
                .progress()
                .status
                == Status::Failed;
        if !failed {
            in_progress.push(enrollment);
        }
    }
    Ok(in_progress)
}

/// Claims the certificate of the enrollment `id`, whose final grade
/// certifies: from now on the grade no longer moves, and no attempt is
/// started nor submitted. It issues no certificate:
/// [`certificates::claim`](crate::certificates::claim) claims and issues it
/// at once, and issues it for an enrollment claimed here.
///
/// # Errors
///
/// [`Error::Refused`] at `enrollment` with [`InvalidCode::Claimed`] when it
/// was claimed already, or [`InvalidCode::BelowPassing`] when its grade does
/// not certify; [`Error::NoEnrollment`]; [`Error::Database`].
pub async fn claim(conn: &mut PgConnection, id: EnrollmentId) -> Result<Progress, Error> {
    let mut tx = conn.begin().await?;
    let mut state = State::read(&mut tx, id, true).await?;
    if state.enrollment.claimed_at.is_some() {
        return Err(claimed().into());
    }
    state.freeze(&mut tx).await?;
    tx.commit().await?;
    Ok(state.progress())
}

/// The enrollment `id`, its certificate claimed now when it was not, and
/// the version it took: in the caller's transaction, the enrollment locked
/// until it ends.
pub(crate) async fn claimed_in(
    conn: &mut PgConnection,
    id: EnrollmentId,
) -> Result<(Enrollment, Version), Error> {
    let mut state = State::read(conn, id, true).await?;
    if state.enrollment.claimed_at.is_none() {
        state.freeze(conn).await?;
    }
    Ok((state.enrollment, state.version))
}

fn claimed() -> Invalid {
    Invalid::new(
        "enrollment",
        InvalidCode::Claimed,
        "claimed its certificate, and its grade no longer moves",
    )
}

/// An enrollment, its version, its attempts, the oldest first, the
/// versions those were started in when it was moved since, and the keys of
/// the lessons seen.
struct State {
    enrollment: Enrollment,
    version: Version,
    attempts: Vec<AttemptRow>,
    earlier: HashMap<i32, Version>,
    seen: HashSet<String>,
}

/// Where an enrollment stands on one quiz.
struct Standing {
    attempts: u8,
    attempts_left: u8,
    best: Option<Score>,
    open: Option<AttemptId>,
}

impl State {
    /// The enrollment `id` as it is, locked until the transaction ends when
    /// `lock`: its writes are one at a time.
    async fn read(conn: &mut PgConnection, id: EnrollmentId, lock: bool) -> Result<Self, Error> {
        let row: Option<EnrollmentRow> = sqlx::query_as(&format!(
            "{ENROLLMENT} WHERE id = $1{}",
            if lock { " FOR UPDATE" } else { "" }
        ))
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?;
        let enrollment = row.map(enrollment_of).ok_or(Error::NoEnrollment(id))?;
        let version = courses::version(conn, enrollment.course, enrollment.version).await?;
        let attempts: Vec<AttemptRow> =
            sqlx::query_as(&format!("{ATTEMPT} WHERE enrollment_id = $1 ORDER BY id"))
                .bind(id.0)
                .fetch_all(&mut *conn)
                .await?;
        let mut earlier = HashMap::new();
        for number in attempts.iter().map(|row| row.3) {
            if number != version.number && !earlier.contains_key(&number) {
                let started_in = courses::version(conn, enrollment.course, number).await?;
                earlier.insert(number, started_in);
            }
        }
        let seen: Vec<String> = sqlx::query_scalar(
            "SELECT lesson FROM magic_certifications.lessons_seen WHERE enrollment_id = $1",
        )
        .bind(id.0)
        .fetch_all(&mut *conn)
        .await?;
        Ok(Self {
            enrollment,
            version,
            attempts,
            earlier,
            seen: seen.into_iter().collect(),
        })
    }

    /// The version the attempt `row` was started in, whose quiz it asks
    /// and is graded by.
    fn started_in(&self, row: &AttemptRow) -> &Version {
        self.earlier.get(&row.3).unwrap_or(&self.version)
    }

    /// The version the attempt `id` was started in and the questions it
    /// asks, for `answers` to be written on it: it is open, its enrollment
    /// has not claimed its certificate, and they are answers to it.
    fn answering(
        &self,
        id: AttemptId,
        answers: &[Answer],
    ) -> Result<(&Version, Vec<&Question>), Error> {
        let row = self
            .attempts
            .iter()
            .find(|row| row.0 == id.0)
            .ok_or(Error::NoAttempt(id))?;
        if row.8.is_some() {
            return Err(Invalid::new(
                "attempt",
                InvalidCode::Submitted,
                "was submitted, and is never answered again",
            )
            .into());
        }
        if self.enrollment.claimed_at.is_some() {
            return Err(claimed().into());
        }
        let started_in = self.started_in(row);
        let quiz = started_in
            .quiz(&row.2)
            .ok_or_else(|| Error::NoQuiz(row.2.clone()))?;
        let asked = asked(quiz, &row.5 .0);
        let asking: Vec<AskedQuestion> = asked.iter().copied().map(AskedQuestion::from).collect();
        check_answers(&asking, answers)?;
        Ok((started_in, asked))
    }

    /// Claims the certificate of an enrollment read locked and not claimed
    /// yet, at its grade, which no longer moves.
    async fn freeze(&mut self, conn: &mut PgConnection) -> Result<(), Error> {
        let progress = self.progress();
        if progress.status != Status::Claimable {
            return Err(Invalid::new(
                "enrollment",
                InvalidCode::BelowPassing,
                format!(
                    "has a grade that does not reach {}, the grade that certifies",
                    self.version.content.settings.passing_grade
                ),
            )
            .into());
        }
        let row: EnrollmentRow = sqlx::query_as(
            "UPDATE magic_certifications.enrollments SET claimed_at = now(), grade = $2 \
              WHERE id = $1 \
             RETURNING id, course_id, number, learner, enrolled_at, claimed_at, grade",
        )
        .bind(self.enrollment.id.0)
        .bind(progress.grade.value())
        .fetch_one(&mut *conn)
        .await?;
        self.enrollment = enrollment_of(row);
        Ok(())
    }

    fn quizzes(&self) -> impl Iterator<Item = &Quiz> {
        self.version
            .content
            .syllabus
            .iter()
            .filter_map(|item| match item {
                Item::Quiz(quiz) => Some(quiz),
                Item::Lesson(_) | Item::Section(_) => None,
            })
    }

    fn lessons(&self) -> impl Iterator<Item = &Lesson> {
        self.version
            .content
            .syllabus
            .iter()
            .filter_map(|item| match item {
                Item::Lesson(lesson) => Some(lesson),
                Item::Quiz(_) | Item::Section(_) => None,
            })
    }

    fn standing(&self, quiz: &Quiz) -> Standing {
        let mut standing = Standing {
            attempts: 0,
            attempts_left: self.version.content.settings.attempts,
            best: None,
            open: None,
        };
        let mut scores = Vec::new();
        for row in self.attempts.iter().filter(|row| row.2 == quiz.key) {
            match &row.9 {
                Some(Json(answers)) => {
                    // Graded by the quiz it asked: the one of the version it
                    // was started in.
                    let asked_by = self.started_in(row).quiz(&quiz.key).unwrap_or(quiz);
                    let asked = asked(asked_by, &row.5 .0);
                    scores.push(score(&mark(&asked, answers)));
                    standing.attempts += 1;
                    standing.attempts_left = standing.attempts_left.saturating_sub(1);
                }
                None => standing.open = Some(AttemptId(row.0)),
            }
        }
        // An attempt left open is one of those left, whatever the version
        // allows: it was started in one that allowed it.
        if standing.open.is_some() {
            standing.attempts_left = standing.attempts_left.max(1);
        }
        standing.best = grading::best(scores);
        standing
    }

    fn progress(&self) -> Progress {
        let quizzes: Vec<(&Quiz, Standing)> =
            self.quizzes().map(|q| (q, self.standing(q))).collect();
        let standings: Vec<QuizStanding> = quizzes
            .iter()
            .map(|(_, s)| QuizStanding::new(s.best, s.attempts_left))
            .collect();
        let claimed = self.enrollment.claimed_at.is_some();
        let status = grading::status(
            &standings,
            self.version.content.settings.passing_grade,
            claimed,
        );
        let grade = match self.enrollment.grade {
            Some(frozen) => frozen,
            None => grading::final_grade(&standings.iter().map(|s| s.best).collect::<Vec<_>>()),
        };
        let seen: Vec<String> = self
            .lessons()
            .filter(|lesson| self.seen.contains(&lesson.key))
            .map(|lesson| lesson.key.clone())
            .collect();
        let count = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let taken = quizzes.iter().filter(|(_, s)| s.attempts > 0).count();
        Progress {
            enrollment: self.enrollment.clone(),
            done: count(seen.len() + taken),
            steps: count(self.lessons().count() + quizzes.len()),
            quizzes: quizzes
                .into_iter()
                .map(|(quiz, s)| QuizProgress {
                    quiz: quiz.key.clone(),
                    title: quiz.title.clone(),
                    attempts: s.attempts,
                    attempts_left: s.attempts_left,
                    best: s.best,
                    open: s.open,
                })
                .collect(),
            seen,
            grade,
            status,
        }
    }

    /// Refuses an attempt of an enrollment that claimed its certificate or
    /// failed.
    fn takes_attempts(&self) -> Result<(), Invalid> {
        match self.progress().status {
            Status::Claimed => Err(claimed()),
            Status::Failed => Err(Invalid::new(
                "enrollment",
                InvalidCode::Failed,
                "can no longer reach the grade that certifies, and takes no more attempts",
            )),
            _ => Ok(()),
        }
    }
}

async fn attempt_row(conn: &mut PgConnection, id: AttemptId) -> Result<AttemptRow, Error> {
    let row: Option<AttemptRow> = sqlx::query_as(&format!("{ATTEMPT} WHERE id = $1"))
        .bind(id.0)
        .fetch_optional(&mut *conn)
        .await?;
    row.ok_or(Error::NoAttempt(id))
}

/// The keys of `quiz.draws` questions of its pool, drawn by `random` in
/// the order they are asked: a partial Fisher–Yates shuffle.
fn draw(quiz: &Quiz, random: &mut dyn Random) -> Vec<String> {
    let mut pool: Vec<&Question> = quiz.questions.iter().collect();
    let draws = usize::from(quiz.draws).min(pool.len());
    for i in 0..draws {
        let j = i + random.below(pool.len() - i) % (pool.len() - i);
        pool.swap(i, j);
    }
    pool[..draws].iter().map(|q| q.key.clone()).collect()
}

impl Quiz {
    /// The questions an attempt of this quiz would ask: its number of
    /// questions, drawn at random from its pool by `random`, in random
    /// order, as [`start`] draws them — and none kept. With
    /// [`Quiz::grade`], a quiz is taken with nothing recorded: what an
    /// editor's preview of a draft does, with no enrollment and no attempt.
    ///
    /// ```
    /// use magic_certifications::{Answer, Choice, Question, Quiz};
    ///
    /// let quiz = Quiz::new("basics", "The basics", 1).question(Question::new(
    ///     "keeps",
    ///     "What does the app keep?",
    ///     [Choice::new("records", "Your records", true), Choice::new("nothing", "Nothing", false)],
    /// ));
    /// let asked = quiz.draw(&mut |_bound: usize| 0);
    /// let drawn: Vec<&str> = asked.iter().map(|q| q.key.as_str()).collect();
    /// let outcome = quiz.grade(&drawn, &[Answer::new("keeps", ["records"])]).unwrap();
    /// assert_eq!((outcome.score.correct, outcome.score.asked), (1, 1));
    /// ```
    #[must_use]
    pub fn draw(&self, random: &mut dyn Random) -> Vec<AskedQuestion> {
        let keys = draw(self, random);
        asked(self, &keys)
            .into_iter()
            .map(AskedQuestion::from)
            .collect()
    }

    /// Grades `answers` to the questions of the keys `drawn`, in their
    /// order, as [`submit`] grades an attempt that drew them: right is
    /// exactly the correct choices, and a question left unanswered is
    /// wrong. A key the pool does not hold asks nothing, as in an attempt,
    /// and neither does a key given again: no attempt asks a question
    /// twice. It records nothing.
    ///
    /// # Errors
    ///
    /// The first answer that is not one to those questions, as
    /// [`Attempt::check`] refuses it.
    pub fn grade<K: AsRef<str>>(
        &self,
        drawn: &[K],
        answers: &[Answer],
    ) -> Result<Outcome, Invalid> {
        let asked = asked(self, drawn);
        let asking: Vec<AskedQuestion> = asked.iter().copied().map(AskedQuestion::from).collect();
        check_answers(&asking, answers)?;
        let answers = mark(&asked, answers);
        Ok(Outcome {
            score: score(&answers),
            answers,
        })
    }
}

/// The questions of `quiz` of the keys `keys`, in their order, each once.
fn asked<'a, K: AsRef<str>>(quiz: &'a Quiz, keys: &[K]) -> Vec<&'a Question> {
    let mut pool: HashMap<&str, &Question> =
        quiz.questions.iter().map(|q| (q.key.as_str(), q)).collect();
    keys.iter()
        .filter_map(|key| pool.remove(key.as_ref()))
        .collect()
}

/// Refuses an answer to what was not asked, or of what is not offered.
pub(crate) fn check_answers(asked: &[AskedQuestion], answers: &[Answer]) -> Result<(), Invalid> {
    if answers.len() > asked.len() {
        return Err(Invalid::new(
            "answers",
            InvalidCode::TooMany,
            format!(
                "holds {}, and the attempt asked {}",
                answers.len(),
                asked.len()
            ),
        ));
    }
    let mut answered = HashSet::new();
    for (i, answer) in answers.iter().enumerate() {
        let at = format!("answers[{i}]");
        let question = asked
            .iter()
            .find(|q| q.key == answer.question)
            .filter(|_| answered.insert(answer.question.as_str()))
            .ok_or_else(|| {
                Invalid::new(
                    format!("{at}.question"),
                    InvalidCode::NotAsked,
                    "was not asked by the attempt, or is answered twice",
                )
            })?;
        let mut chosen = HashSet::new();
        for (k, ChoiceKey(key)) in answer.choices.iter().enumerate() {
            let offered = question.choices.iter().any(|c| &c.key == key);
            if !offered || !chosen.insert(key) {
                return Err(Invalid::new(
                    format!("{at}.choices[{k}]"),
                    InvalidCode::NoChoice,
                    "is not a choice of the question, or is chosen twice",
                ));
            }
        }
        if answer.choices.len() > 1 && !question.multiple {
            return Err(Invalid::new(
                format!("{at}.choices"),
                InvalidCode::SingleChoice,
                "holds more than one choice of a single-choice question",
            ));
        }
    }
    Ok(())
}

/// Each question of `asked`, what `answers` chose of it, and whether that
/// is exactly its correct choices.
fn mark(asked: &[&Question], answers: &[Answer]) -> Vec<Marked> {
    asked
        .iter()
        .map(|question| {
            let choices = answers
                .iter()
                .find(|a| a.question == question.key)
                .map(|a| a.choices.clone())
                .unwrap_or_default();
            let chosen: BTreeSet<&str> = choices.iter().map(|c| c.0.as_str()).collect();
            let correct: BTreeSet<&str> = question
                .choices
                .iter()
                .filter(|c| c.correct)
                .map(|c| c.key.as_str())
                .collect();
            let right = chosen == correct;
            Marked {
                question: question.key.clone(),
                choices,
                right,
            }
        })
        .collect()
}

fn score(marked: &[Marked]) -> Score {
    let n = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    Score::new(
        n(marked.iter().filter(|m| m.right).count()),
        n(marked.len()),
    )
}

fn attempt_of(row: &AttemptRow, version: &Version) -> Attempt {
    let (
        id,
        enrollment,
        quiz,
        started_in,
        number,
        Json(keys),
        honor,
        started,
        submitted,
        answers,
        Json(saved),
    ) = row;
    let asked = version
        .quiz(quiz)
        .map(|q| asked(q, keys))
        .unwrap_or_default();
    let outcome = answers.as_ref().map(|Json(answers)| {
        let answers = mark(&asked, answers);
        Outcome {
            score: score(&answers),
            answers,
        }
    });
    Attempt {
        id: AttemptId(*id),
        enrollment: EnrollmentId(*enrollment),
        quiz: quiz.clone(),
        version: *started_in,
        number: u8::try_from(*number).unwrap_or(u8::MAX),
        honor_code_accepted_at: *honor,
        started_at: *started,
        submitted_at: *submitted,
        questions: asked.into_iter().map(AskedQuestion::from).collect(),
        saved: if submitted.is_some() {
            Vec::new()
        } else {
            saved.clone()
        },
        outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::content;

    fn quiz() -> Quiz {
        match content().syllabus.remove(1) {
            Item::Quiz(quiz) => quiz,
            Item::Lesson(_) | Item::Section(_) => unreachable!(),
        }
    }

    #[test]
    fn a_draw_takes_the_quiz_s_number_of_questions_in_random_order() {
        let mut quiz = quiz();
        quiz.draws = 2;
        let mut first = |_| 0;
        assert_eq!(draw(&quiz, &mut first), ["q1", "q2"]);
        let mut last = |bound: usize| bound - 1;
        assert_eq!(draw(&quiz, &mut last), ["q3", "q1"]);
        // Past the bound is taken modulo it.
        let mut past = |bound: usize| bound + 1;
        assert_eq!(draw(&quiz, &mut past), ["q2", "q3"]);
        // Every question at some place, none twice.
        for seed in 0..9 {
            let mut n = seed;
            let mut random = |bound: usize| {
                n = n * 7 + 3;
                n % bound
            };
            let drawn = draw(&quiz, &mut random);
            assert_eq!(drawn.len(), 2);
            assert_ne!(drawn[0], drawn[1]);
        }
    }

    #[test]
    fn right_is_exactly_the_correct_choices() {
        let mut quiz = quiz();
        quiz.questions[0].multiple = true;
        quiz.questions[0].choices[1].correct = true;
        let asked: Vec<&Question> = quiz.questions.iter().collect();
        let marked = mark(
            &asked,
            &[
                Answer::new("q1", ["yes"]),
                Answer::new("q2", ["yes"]),
                Answer::new("q3", ["no"]),
            ],
        );
        let right: Vec<_> = marked.iter().map(|m| m.right).collect();
        // Only one of two correct choices is wrong; the right one, right; the
        // wrong one, wrong.
        assert_eq!(right, [false, true, false]);
        let marked = mark(&asked, &[Answer::new("q1", ["no", "yes"])]);
        let right: Vec<_> = marked.iter().map(|m| m.right).collect();
        // Unanswered is wrong.
        assert_eq!(right, [true, false, false]);
        assert_eq!(score(&marked), Score::new(1, 3));
    }

    #[test]
    fn an_answer_is_to_what_was_asked_of_what_was_offered() {
        let quiz = quiz();
        let asked: Vec<AskedQuestion> = quiz.questions[..2].iter().map(Into::into).collect();
        let refused = |answers: &[Answer]| {
            let invalid = check_answers(&asked, answers).unwrap_err();
            (invalid.part().to_owned(), invalid.code())
        };
        assert_eq!(check_answers(&asked, &[]), Ok(()));
        assert_eq!(
            check_answers(&asked, &[Answer::new("q2", []), Answer::new("q1", ["no"])]),
            Ok(())
        );
        assert_eq!(
            refused(&[Answer::new("q3", ["yes"])]),
            ("answers[0].question".into(), InvalidCode::NotAsked)
        );
        assert_eq!(
            refused(&[Answer::new("q1", ["yes"]), Answer::new("q1", ["no"])]),
            ("answers[1].question".into(), InvalidCode::NotAsked)
        );
        assert_eq!(
            refused(&[Answer::new("q1", ["maybe"])]),
            ("answers[0].choices[0]".into(), InvalidCode::NoChoice)
        );
        assert_eq!(
            refused(&[Answer::new("q1", ["yes", "yes"])]),
            ("answers[0].choices[1]".into(), InvalidCode::NoChoice)
        );
        assert_eq!(
            refused(&[Answer::new("q1", ["yes", "no"])]),
            ("answers[0].choices".into(), InvalidCode::SingleChoice)
        );
        assert_eq!(
            refused(&[
                Answer::new("q1", []),
                Answer::new("q2", []),
                Answer::new("q3", [])
            ]),
            ("answers".into(), InvalidCode::TooMany)
        );
    }
}
