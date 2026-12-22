//! What a learner does in a course: an enrollment in a version, the
//! attempts of its quizzes, and where it stands.

use crate::check::Invalid;
use crate::grading::{Grade, Score, Status};
use crate::model::{CourseId, Item, Lesson, Question, Section, Settings, Version};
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
/// published when they were: they keep it until the application moves the
/// course's enrollments to a newer one
/// ([`enrollments::advance`](crate::enrollments::advance)).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationEnrollment,
        description = "A learner enrolled in a course, in the version that was its newest published when they were, which they keep until the application moves the course's enrollments to a newer one."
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
        description = "Where an enrollment stands: on each quiz of its version, the lessons it has seen, its final grade and its status."
    )
)]
#[non_exhaustive]
pub struct Progress {
    /// The enrollment.
    pub enrollment: Enrollment,
    /// Each quiz of its version, in the order of the syllabus.
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub quizzes: Vec<QuizProgress>,
    /// The keys of the lessons of its version its learner has seen, as the
    /// application said, in the order of the syllabus. It grades nothing: a
    /// quiz is taken whatever was seen.
    #[cfg_attr(
        feature = "utoipa",
        schema(value_type = Vec<crate::feature::keys::LessonKey>, max_items = 200)
    )]
    pub seen: Vec<String>,
    /// How many of its steps are done: the lessons seen and the quizzes
    /// with an attempt submitted. It says how far along the course is, and
    /// grades nothing.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 200))]
    pub done: u16,
    /// How many steps its version has: its lessons and its quizzes. A
    /// section is no step.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 200))]
    pub steps: u16,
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

impl Progress {
    /// How much of the course is done, from 0 to 100: the steps done over
    /// the steps there are, rounded down, so that it reads 100 only once
    /// every lesson was seen and every quiz taken; 0 for a version with no
    /// step.
    #[must_use]
    pub fn percent(&self) -> u8 {
        if self.steps == 0 {
            return 0;
        }
        let percent = u32::from(self.done.min(self.steps)) * 100 / u32::from(self.steps);
        u8::try_from(percent).unwrap_or(100)
    }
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
    /// The number of the version it was started in, whose quiz it asks and
    /// is graded by: the enrollment's own, unless it was moved to a newer
    /// one since.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub version: i32,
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
    /// The answers saved on it while it is open, for its learner to
    /// continue it where it was left; none once it is submitted, when the
    /// outcome says what was chosen.
    #[cfg_attr(feature = "utoipa", schema(max_items = 500))]
    pub saved: Vec<Answer>,
    /// How it went; none while it is open.
    pub outcome: Option<Outcome>,
}

impl Attempt {
    /// Whether it was submitted.
    #[must_use]
    pub fn is_submitted(&self) -> bool {
        self.submitted_at.is_some()
    }

    /// Whether `answers` are answers to this attempt, as
    /// [`enrollments::save`](crate::enrollments::save) and
    /// [`enrollments::submit`](crate::enrollments::submit) check them: each
    /// to a question it asked, once, choosing choices the question offers,
    /// one at most of a single-choice question. A question left out is
    /// unanswered, and refused by neither.
    ///
    /// # Errors
    ///
    /// The first answer that is not, at `answers[i].question`,
    /// `answers[i].choices` or `answers[i].choices[k]` — or `answers` when
    /// there are more than questions — and why.
    pub fn check(&self, answers: &[Answer]) -> Result<(), Invalid> {
        crate::enrollments::check_answers(&self.questions, answers)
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

/// Where an attempt's draw and a certificate's number come from: the
/// application's source of random numbers, so that a test fixes it. A
/// closure is one. A certificate's number is all [`registry::verify`] asks,
/// so outside tests draw it from a cryptographically secure source, one
/// nobody can predict.
///
/// [`registry::verify`]: crate::registry::verify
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

/// A version as its learner takes it: what it teaches, its lessons, and
/// its quizzes without their questions, which only an attempt asks — and
/// never with which choices are correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCoursework,
        description = "A version of a course as its learner takes it: its title, summary and settings, and its syllabus of lessons and of quizzes without their questions, which only an attempt asks."
    )
)]
#[non_exhaustive]
pub struct Coursework {
    /// The course.
    pub course: CourseId,
    /// The number of the version.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub version: i32,
    /// The title of the course, as this version gives it.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What the course is about; may be empty.
    #[cfg_attr(feature = "utoipa", schema(max_length = 10_000))]
    pub summary: String,
    /// The settings it is graded by.
    pub settings: Settings,
    /// Its lessons and quizzes, in the order they are taken, and the
    /// sections that head them.
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub syllabus: Vec<Step>,
}

impl Coursework {
    /// The lesson of its syllabus with the key `key`.
    #[must_use]
    pub fn lesson(&self, key: &str) -> Option<&Lesson> {
        self.syllabus.iter().find_map(|step| match step {
            Step::Lesson(lesson) if lesson.key == key => Some(lesson),
            _ => None,
        })
    }
}

impl From<&Version> for Coursework {
    fn from(version: &Version) -> Self {
        let content = &version.content;
        Self {
            course: version.course,
            version: version.number,
            title: content.title.clone(),
            summary: content.summary.clone(),
            settings: content.settings,
            syllabus: content
                .syllabus
                .iter()
                .map(|item| match item {
                    Item::Lesson(lesson) => Step::Lesson(lesson.clone()),
                    Item::Quiz(quiz) => Step::Quiz(QuizOutline {
                        key: quiz.key.clone(),
                        title: quiz.title.clone(),
                        description: quiz.description.clone(),
                        draws: quiz.draws,
                    }),
                    Item::Section(section) => Step::Section(section.clone()),
                })
                .collect(),
        }
    }
}

/// A step of a syllabus as its learner takes it: a lesson to watch, a quiz
/// to take, whose questions only an attempt asks, or a section, the heading
/// of the steps after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Step {
    /// A video to watch.
    Lesson(Lesson),
    /// Questions to answer, graded.
    Quiz(QuizOutline),
    /// A heading: the steps after it, up to the next one, are its part of
    /// the course.
    Section(Section),
}

/// The schema of a learner's step: each alternative a closed object of its
/// own that says its `kind`, as a syllabus' step does.
#[cfg(feature = "utoipa")]
mod step_schema {
    use super::{QuizOutline, Step};
    use crate::model::item_schema::tagged;
    use crate::model::{Lesson, Section};
    use std::borrow::Cow;
    use utoipa::openapi::schema::{Discriminator, OneOfBuilder, Schema};
    use utoipa::openapi::{Ref, RefOr};
    use utoipa::{PartialSchema, ToSchema};

    /// Each alternative: its tag, its schema's name, and what it is.
    const ALTERNATIVES: [(&str, &str, &str); 3] = [
        (
            "lesson",
            "CertificationLessonStep",
            "A lesson of a syllabus, as its learner takes it.",
        ),
        (
            "quiz",
            "CertificationQuizStep",
            "A quiz of a syllabus, as its learner takes it: without its questions.",
        ),
        (
            "section",
            "CertificationSectionStep",
            "A section of a syllabus, as its learner reads it: the heading of the steps after it.",
        ),
    ];

    impl PartialSchema for Step {
        fn schema() -> RefOr<Schema> {
            let reference = |name: &str| format!("#/components/schemas/{name}");
            ALTERNATIVES
                .iter()
                .fold(OneOfBuilder::new(), |one_of, (_, name, _)| {
                    one_of.item(Ref::new(reference(name)))
                })
                .description(Some(
                    "A step of a syllabus as its learner takes it, told apart by its kind: a lesson to watch, a quiz to take, or a section, the heading of the steps after it.",
                ))
                .discriminator(Some(Discriminator::with_mapping(
                    "kind",
                    ALTERNATIVES.map(|(tag, name, _)| (tag, reference(name))),
                )))
                .into()
        }
    }

    impl ToSchema for Step {
        fn name() -> Cow<'static, str> {
            "CertificationStep".into()
        }

        fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
            let [(lesson, lesson_name, lesson_is), (quiz, quiz_name, quiz_is), (section, section_name, section_is)] =
                ALTERNATIVES;
            schemas.push((lesson_name.to_owned(), tagged::<Lesson>(lesson, lesson_is)));
            schemas.push((quiz_name.to_owned(), tagged::<QuizOutline>(quiz, quiz_is)));
            schemas.push((
                section_name.to_owned(),
                tagged::<Section>(section, section_is),
            ));
        }
    }
}

/// A quiz as its learner sees it before an attempt: what it is about and
/// how many questions an attempt asks, and none of its questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationQuizOutline,
        description = "A quiz as its learner sees it before an attempt: what it is about and how many questions an attempt asks, and none of its questions."
    )
)]
#[non_exhaustive]
pub struct QuizOutline {
    /// Its key, unique in its syllabus.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 64))]
    pub key: String,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What it asks about; may be empty.
    #[cfg_attr(feature = "utoipa", schema(max_length = 10_000))]
    pub description: String,
    /// How many questions an attempt asks.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 500))]
    pub draws: u16,
}
