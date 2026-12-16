//! What a learner does in a course: an enrollment in a version, the
//! attempts of its quizzes, and where it stands.

use crate::grading::{Grade, Score, Status};
use crate::model::{CourseId, Question};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// An enrollment, as the application names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(as = CertificationEnrollmentId, description = "The id of an enrollment.")
)]
#[serde(transparent)]
pub struct EnrollmentId(pub i64);

impl std::fmt::Display for EnrollmentId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// An attempt of a quiz, as the application names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(as = CertificationAttemptId, description = "The id of an attempt of a quiz.")
)]
#[serde(transparent)]
pub struct AttemptId(pub i64);

impl std::fmt::Display for AttemptId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// The key of a choice, in a list of them.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(transparent)]
pub struct ChoiceKey(pub String);

/// The schema of a choice's key: a text bounded and of the form of a key,
/// which a derived schema of a newtype cannot say.
#[cfg(feature = "utoipa")]
mod choice_key_schema {
    use super::ChoiceKey;
    use crate::limits::LONGEST_KEY;
    use std::borrow::Cow;
    use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
    use utoipa::openapi::RefOr;
    use utoipa::{PartialSchema, ToSchema};

    impl PartialSchema for ChoiceKey {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(Type::String)
                .description(Some("The key of a choice of a question."))
                .min_length(Some(1))
                .max_length(Some(LONGEST_KEY))
                .pattern(Some("^[a-z0-9][a-z0-9_-]*$"))
                .into()
        }
    }

    impl ToSchema for ChoiceKey {
        fn name() -> Cow<'static, str> {
            "CertificationChoiceKey".into()
        }
    }
}

impl From<&str> for ChoiceKey {
    fn from(key: &str) -> Self {
        Self(key.to_owned())
    }
}

/// A learner enrolled in a course, in the version that was its newest
/// published when they were: they keep it whatever is published later.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationEnrollment,
        description = "A learner enrolled in a course, in the version that was its newest published when they were, which they keep whatever is published later."
    )
)]
#[non_exhaustive]
pub struct Enrollment {
    /// The enrollment.
    pub id: EnrollmentId,
    /// The course.
    pub course: CourseId,
    /// The number of the version it takes.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub version: i32,
    /// Who takes it, as the application names them.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub learner: String,
    /// When they were enrolled.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub enrolled_at: OffsetDateTime,
    /// When the certificate was claimed; none before.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub claimed_at: Option<OffsetDateTime>,
    /// The final grade the certificate was claimed with, which no longer
    /// moves, with one decimal; none before.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[cfg_attr(
        feature = "utoipa",
        schema(value_type = Option<f64>, minimum = 0, maximum = 100)
    )]
    pub grade: Option<Grade>,
}

/// Where an enrollment stands: on each quiz of its version, and as a whole.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationProgress,
        description = "Where an enrollment stands: on each quiz of its version, its final grade and its status."
    )
)]
#[non_exhaustive]
pub struct Progress {
    /// The enrollment.
    pub enrollment: Enrollment,
    /// Each quiz of its version, in the order of the syllabus.
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub quizzes: Vec<QuizProgress>,
    /// The final grade, with one decimal: the plain average of the quizzes'
    /// grades, a quiz never taken counting as 0; once claimed, the grade it
    /// was claimed with. The status says whether it certifies, compared
    /// unrounded: 79.96 is shown as 80.0 and does not certify at 80.
    #[cfg_attr(test, ts(type = "number"))]
    #[cfg_attr(feature = "utoipa", schema(value_type = f64, minimum = 0, maximum = 100))]
    pub grade: Grade,
    /// Where it stands.
    pub status: Status,
}

/// Where an enrollment stands on one quiz.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationQuizProgress,
        description = "Where an enrollment stands on one quiz: its attempts, the best of them, and the one open."
    )
)]
#[non_exhaustive]
pub struct QuizProgress {
    /// The quiz's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub quiz: String,
    /// The quiz's title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The attempts submitted.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 10))]
    pub attempts: u8,
    /// The attempts that may still be submitted, the one open among them.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 10))]
    pub attempts_left: u8,
    /// The best of the attempts submitted, the quiz's grade; none before
    /// the first.
    pub best: Option<Score>,
    /// The attempt started and not submitted, if one is.
    pub open: Option<AttemptId>,
}

/// An attempt of a quiz: the questions it drew, in the order it asks them,
/// and, once submitted, how it went.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationAttempt,
        description = "An attempt of a quiz: the questions it drew, in the order it asks them, and once submitted how it went. It never says which choices are correct."
    )
)]
#[non_exhaustive]
pub struct Attempt {
    /// The attempt.
    pub id: AttemptId,
    /// The enrollment it is of.
    pub enrollment: EnrollmentId,
    /// The quiz's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub quiz: String,
    /// Which of the quiz's attempts it is, from 1.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 10))]
    pub number: u8,
    /// When the learner accepted the honor code, as it was started.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub honor_code_accepted_at: OffsetDateTime,
    /// When it was started.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub started_at: OffsetDateTime,
    /// When it was submitted; none while it is open.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub submitted_at: Option<OffsetDateTime>,
    /// The questions it drew, in the order it asks them.
    #[cfg_attr(feature = "utoipa", schema(min_items = 1, max_items = 500))]
    pub questions: Vec<AskedQuestion>,
    /// How it went; none while it is open.
    pub outcome: Option<Outcome>,
}

impl Attempt {
    /// Whether it was submitted.
    #[must_use]
    pub fn is_submitted(&self) -> bool {
        self.submitted_at.is_some()
    }
}

/// A question as an attempt asks it: its choices, and not which are
/// correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationAskedQuestion,
        description = "A question as an attempt asks it: what it asks and its choices, and not which are correct."
    )
)]
#[non_exhaustive]
pub struct AskedQuestion {
    /// Its key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub key: String,
    /// What it asks.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 10_000))]
    pub text: String,
    /// Whether it takes any number of choices, not only one.
    pub multiple: bool,
    /// Its choices, in the order they are shown.
    #[cfg_attr(feature = "utoipa", schema(min_items = 2, max_items = 10))]
    pub choices: Vec<AskedChoice>,
}

impl From<&Question> for AskedQuestion {
    fn from(question: &Question) -> Self {
        Self {
            key: question.key.clone(),
            text: question.text.clone(),
            multiple: question.multiple,
            choices: question
                .choices
                .iter()
                .map(|c| AskedChoice {
                    key: c.key.clone(),
                    text: c.text.clone(),
                })
                .collect(),
        }
    }
}

/// A choice as an attempt shows it: what it says, and not whether it is
/// correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationAskedChoice,
        description = "A choice as an attempt shows it: what it says, and not whether it is correct."
    )
)]
#[non_exhaustive]
pub struct AskedChoice {
    /// Its key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub key: String,
    /// What it says.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub text: String,
}

/// A learner's answer to a question of an attempt: the choices they chose.
/// A question left unanswered is answered wrong.
///
/// ```
/// use magic_certifications::Answer;
///
/// let answer: Answer =
///     serde_json::from_value(serde_json::json!({"question": "q1", "choices": ["yes"]})).unwrap();
/// assert_eq!(answer, Answer::new("q1", ["yes"]));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationAnswer,
        description = "A learner's answer to a question of an attempt: the choices they chose. A question left unanswered is answered wrong."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Answer {
    /// The question's key.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub question: String,
    /// The keys of the choices chosen: one at most for a single-choice
    /// question.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10))]
    pub choices: Vec<ChoiceKey>,
}

impl Answer {
    /// The answer to `question` choosing `choices`.
    pub fn new<'a>(
        question: impl Into<String>,
        choices: impl IntoIterator<Item = &'a str>,
    ) -> Self {
        Self {
            question: question.into(),
            choices: choices.into_iter().map(ChoiceKey::from).collect(),
        }
    }
}

/// How a submitted attempt went: its score, and each question it asked,
/// what was chosen and whether that was right — never which choices are
/// correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationOutcome,
        description = "How a submitted attempt went: its score, and for each question it asked what was chosen and whether that was right. It never says which choices are correct."
    )
)]
#[non_exhaustive]
pub struct Outcome {
    /// The questions answered right, of those asked.
    pub score: Score,
    /// Each question asked, in the order it was.
    #[cfg_attr(feature = "utoipa", schema(min_items = 1, max_items = 500))]
    pub answers: Vec<Marked>,
}

/// A question of a submitted attempt: what was chosen, and whether it was
/// right.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationMarked,
        description = "A question of a submitted attempt: what was chosen, and whether it was right."
    )
)]
#[non_exhaustive]
pub struct Marked {
    /// The question's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub question: String,
    /// The keys of the choices chosen; none when it was left unanswered.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10))]
    pub choices: Vec<ChoiceKey>,
    /// Whether exactly the correct choices were chosen.
    pub right: bool,
}

/// Where an attempt's draw comes from: the application's source of random
/// numbers, so that a test fixes it. A closure is one.
///
/// ```
/// use magic_certifications::Random;
///
/// let mut first = |_bound: usize| 0;
/// assert_eq!(Random::below(&mut first, 5), 0);
/// ```
pub trait Random {
    /// A number from 0 to `bound`, not included, each as likely as any
    /// other; `bound` is at least 1. A number past it is taken modulo it.
    fn below(&mut self, bound: usize) -> usize;
}

impl<F: FnMut(usize) -> usize> Random for F {
    fn below(&mut self, bound: usize) -> usize {
        self(bound)
    }
}
