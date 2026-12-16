//! Learners taking a course, read and written in the application's
//! database, over a connection or its transaction, like [`courses`].
//!
//! A learner is enrolled in the newest version published, and keeps it. An
//! attempt of a quiz is started once the honor code is accepted, draws its
//! questions at random from the quiz's pool, stays open until it is
//! submitted, and is graded then: right is exactly the correct choices. A
//! quiz's grade is the best of its attempts; the final grade, the plain
//! average of the version's quizzes ([`grading`]). At the grade that
//! certifies the certificate is claimed, and the grade is frozen; when that
//! grade is out of reach the enrollment has failed, and takes no more
//! attempts — its lessons stay open ([`version`]).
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
use crate::model::{CourseId, Item, Question, Quiz, Version};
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
    i16,
    Json<Vec<String>>,
    OffsetDateTime,
    OffsetDateTime,
    Option<OffsetDateTime>,
    Option<Json<Vec<Answer>>>,
);

const ATTEMPT: &str = "SELECT id, enrollment_id, quiz, number, questions, \
                       honor_code_accepted_at, started_at, submitted_at, answers \
                       FROM magic_certifications.attempts";

/// Enrolls `learner` in the course `id`, in its newest version published,
/// which they keep whatever is published later. A learner may be enrolled
/// more than once: each enrollment starts the course again.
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
    let Some(version) = courses::newest_published(conn, id).await? else {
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
    .fetch_one(&mut *conn)
    .await?;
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
        .map(|row| attempt_of(row, &state.version))
        .collect())
}

/// The attempt `id`.
///
/// # Errors
///
/// [`Error::NoAttempt`]; [`Error::Database`].
pub async fn attempt(conn: &mut PgConnection, id: AttemptId) -> Result<Attempt, Error> {
    let row = attempt_row(conn, id).await?;
    let version = taken(conn, EnrollmentId(row.1)).await?;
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
    let row: AttemptRow = sqlx::query_as(
        "INSERT INTO magic_certifications.attempts \
                (enrollment_id, quiz, number, questions, honor_code_accepted_at) \
         VALUES ($1, $2, $3, $4, now()) \
         RETURNING id, enrollment_id, quiz, number, questions, \
                   honor_code_accepted_at, started_at, submitted_at, answers",
    )
    .bind(id.0)
    .bind(quiz)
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
    let row = state
        .attempts
        .iter()
        .find(|row| row.0 == id.0)
        .ok_or(Error::NoAttempt(id))?;
    if row.7.is_some() {
        return Err(Invalid::new(
            "attempt",
            InvalidCode::Submitted,
            "was submitted, and is never answered again",
        )
        .into());
    }
    if state.enrollment.claimed_at.is_some() {
        return Err(claimed().into());
    }
    let quiz = state
        .version
        .quiz(&row.2)
        .ok_or_else(|| Error::NoQuiz(row.2.clone()))?;
    let asked = asked(quiz, &row.4 .0);
    check_answers(&asked, answers)?;
    let correct = mark(&asked, answers).iter().filter(|m| m.right).count();
    let row: AttemptRow = sqlx::query_as(
        "UPDATE magic_certifications.attempts \
            SET submitted_at = now(), answers = $2, correct = $3 \
          WHERE id = $1 \
         RETURNING id, enrollment_id, quiz, number, questions, \
                   honor_code_accepted_at, started_at, submitted_at, answers",
    )
    .bind(id.0)
    .bind(Json(answers))
    .bind(i16::try_from(correct).unwrap_or(i16::MAX))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(attempt_of(&row, &state.version))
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

/// An enrollment, its version and its attempts, the oldest first.
struct State {
    enrollment: Enrollment,
    version: Version,
    attempts: Vec<AttemptRow>,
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
        Ok(Self {
            enrollment,
            version,
            attempts,
        })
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
                Item::Lesson(_) => None,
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
            match &row.8 {
                Some(Json(answers)) => {
                    let asked = asked(quiz, &row.4 .0);
                    scores.push(score(&mark(&asked, answers)));
                    standing.attempts += 1;
                    standing.attempts_left = standing.attempts_left.saturating_sub(1);
                }
                None => standing.open = Some(AttemptId(row.0)),
            }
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
        Progress {
            enrollment: self.enrollment.clone(),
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

/// The questions of `quiz` of the keys `keys`, in their order.
fn asked<'a>(quiz: &'a Quiz, keys: &[String]) -> Vec<&'a Question> {
    let pool: HashMap<&str, &Question> =
        quiz.questions.iter().map(|q| (q.key.as_str(), q)).collect();
    keys.iter()
        .filter_map(|key| pool.get(key.as_str()).copied())
        .collect()
}

/// Refuses an answer to what was not asked, or of what is not offered.
fn check_answers(asked: &[&Question], answers: &[Answer]) -> Result<(), Invalid> {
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
    let (id, enrollment, quiz, number, Json(keys), honor, started, submitted, answers) = row;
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
        number: u8::try_from(*number).unwrap_or(u8::MAX),
        honor_code_accepted_at: *honor,
        started_at: *started,
        submitted_at: *submitted,
        questions: asked.into_iter().map(AskedQuestion::from).collect(),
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
            Item::Lesson(_) => unreachable!(),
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
        let asked: Vec<&Question> = quiz.questions[..2].iter().collect();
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
