//! With the `testkit` feature: fixtures for an application's own tests — a
//! course published, a learner enrolled, a quiz taken, a certificate
//! claimed — made through the crate's own functions, so that a test never
//! writes to the crate's tables, and still passes when a release changes
//! them.
//!
//! It is for tests: turn the feature on among an application's
//! dev-dependencies only. Each function takes a connection, or the
//! transaction of the test, like the rest of the crate, in a database that
//! has the schema ([`schema::install`](crate::schema::install)).
//!
//! ```no_run
//! use magic_certifications::{testkit, Status};
//! use time::macros::date;
//!
//! # async fn run(pool: sqlx::PgPool) -> Result<(), magic_certifications::Error> {
//! let mut conn = pool.acquire().await?;
//! let version = testkit::published(&mut conn, &testkit::content("Using the app")).await?;
//! let certificate =
//!     testkit::certified(&mut conn, version.course, "ana", "Ana Pérez", date!(2026 - 12 - 15)).await?;
//! assert_eq!(certificate.holder, "Ana Pérez");
//!
//! let bea = testkit::enrolled(&mut conn, version.course, "bea").await?;
//! testkit::attempted(&mut conn, bea.id, "basics", 0).await?;
//! assert_eq!(testkit::passed(&mut conn, bea.id).await?.status, Status::Claimable);
//! # Ok(())
//! # }
//! ```

use crate::{
    certificates, courses, enrollments, Answer, Attempt, Certificate, Choice, Content, CourseId,
    Enrollment, EnrollmentId, Error, Item, Lesson, Progress, Question, Quiz, Version,
};
use sqlx::PgConnection;
use time::Date;

/// A [`Random`](crate::Random) that is not: the first of what is left,
/// every time, so that an attempt draws its quiz's questions in the order
/// of the pool and a test knows what it asked. A certificate's number
/// drawn from it is always the same one, so [`certified`] draws its own.
#[must_use]
pub fn first(_bound: usize) -> usize {
    0
}

/// A version that can be published, titled `title`: the lesson `welcome`,
/// with a video, and the quiz `basics`, which draws both of its two
/// questions, `q1` and `q2` — each answered right by the choice `yes`, and
/// wrong by `no` — under the default settings (80 to certify, 3 attempts).
/// A test that needs another shape builds on it, or builds its own.
#[must_use]
pub fn content(title: &str) -> Content {
    let question = |key: &str| {
        Question::new(
            key,
            format!("{key}?"),
            [
                Choice::new("yes", "Yes", true),
                Choice::new("no", "No", false),
            ],
        )
    };
    Content::new(title)
        .item(Item::Lesson(Lesson::new(
            "welcome",
            "Welcome",
            "videos/welcome.mp4",
        )))
        .item(Item::Quiz(
            Quiz::new("basics", "The basics", 2)
                .question(question("q1"))
                .question(question("q2")),
        ))
}

/// A new course whose version 1 is `content`, published.
///
/// # Errors
///
/// As [`courses::create`] and [`courses::publish`].
pub async fn published(conn: &mut PgConnection, content: &Content) -> Result<Version, Error> {
    let draft = courses::create(conn, content).await?;
    courses::publish(conn, draft.course, draft.number, None).await
}

/// `learner` enrolled in the course `course`, in its newest version
/// published.
///
/// # Errors
///
/// As [`enrollments::enroll`].
pub async fn enrolled(
    conn: &mut PgConnection,
    course: CourseId,
    learner: &str,
) -> Result<Enrollment, Error> {
    enrollments::enroll(conn, course, learner).await
}

/// An attempt of the quiz `quiz` by the enrollment `id`, started with the
/// honor code accepted and submitted with the first `right` of the
/// questions it drew answered right — exactly their correct choices — and
/// the others left unanswered, which is wrong. The questions are drawn by
/// [`first`]: the quiz's first, in the order of its pool.
///
/// # Errors
///
/// As [`enrollments::start`] and [`enrollments::submit`].
pub async fn attempted(
    conn: &mut PgConnection,
    id: EnrollmentId,
    quiz: &str,
    right: usize,
) -> Result<Attempt, Error> {
    let attempt = enrollments::start(conn, id, quiz, true, &mut first).await?;
    let course = enrollments::enrollment(conn, id).await?.course;
    let version = courses::version(conn, course, attempt.version).await?;
    let pool = version
        .quiz(quiz)
        .ok_or_else(|| Error::NoQuiz(quiz.to_owned()))?;
    let answers: Vec<Answer> = attempt
        .questions
        .iter()
        .take(right)
        .filter_map(|asked| pool.questions.iter().find(|q| q.key == asked.key))
        .map(|question| {
            Answer::new(
                question.key.clone(),
                question
                    .choices
                    .iter()
                    .filter(|c| c.correct)
                    .map(|c| c.key.as_str()),
            )
        })
        .collect();
    enrollments::submit(conn, attempt.id, &answers).await
}

/// The enrollment `id` with every quiz of its version taken once more,
/// every question right: where it stands after. An attempt left open is
/// submitted first, unanswered.
///
/// # Errors
///
/// As [`attempted`], for a quiz with no attempt left for one.
pub async fn passed(conn: &mut PgConnection, id: EnrollmentId) -> Result<Progress, Error> {
    let progress = enrollments::progress(conn, id).await?;
    for quiz in &progress.quizzes {
        if let Some(open) = quiz.open {
            enrollments::submit(conn, open, &[]).await?;
        }
        attempted(conn, id, &quiz.quiz, usize::MAX).await?;
    }
    enrollments::progress(conn, id).await
}

/// `learner` enrolled in the course `course`, every quiz [passed], and the
/// certificate claimed on `today` for `holder`. Its number is drawn from
/// the enrollment's id, so that each certificate of a test has its own.
///
/// # Errors
///
/// As [`enrolled`], [`passed`] and [`certificates::claim`].
pub async fn certified(
    conn: &mut PgConnection,
    course: CourseId,
    learner: &str,
    holder: &str,
    today: Date,
) -> Result<Certificate, Error> {
    let enrollment = enrolled(conn, course, learner).await?;
    passed(conn, enrollment.id).await?;
    // A different number for each enrollment, and the same for one.
    let mut state = u64::try_from(enrollment.id.0).unwrap_or_default();
    let mut numbers = |bound: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap_or_default() % bound.max(1)
    };
    certificates::claim(conn, enrollment.id, holder, today, &mut numbers).await
}
