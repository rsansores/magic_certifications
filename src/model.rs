//! A course, its versions, and what a version teaches: a syllabus of
//! lessons and quizzes, and the settings it is graded by.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// A course, as the application names it.
///
/// ```
/// use magic_certifications::CourseId;
///
/// assert_eq!(serde_json::to_string(&CourseId(7)).unwrap(), "7");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCourseId,
        description = "The id of a course."
    )
)]
#[serde(transparent)]
pub struct CourseId(pub i64);

impl std::fmt::Display for CourseId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// A course as a list shows it: its title, the newest of its versions
/// published, and its draft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCourse,
        description = "A course: its title, the newest of its versions published, and the version being drafted."
    )
)]
#[non_exhaustive]
pub struct Course {
    /// The course.
    pub id: CourseId,
    /// The title of its newest version, published or not; empty when its
    /// only draft was discarded and it has none.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    pub title: String,
    /// The number of its newest version published, which a person who
    /// starts the course now starts; none before the first is.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub published: Option<i32>,
    /// The number of the version being drafted, if one is.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub draft: Option<i32>,
    /// When the course was created.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub created_at: OffsetDateTime,
}

/// A version of a course: a draft until it is published, and never changed
/// once it is, so that a person who started it keeps what they started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationVersion,
        description = "A version of a course: a draft until it is published, never changed once it is."
    )
)]
#[non_exhaustive]
pub struct Version {
    /// The course it is a version of.
    pub course: CourseId,
    /// Its number, from 1, in the order the versions were opened.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub number: i32,
    /// When it was opened.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub created_at: OffsetDateTime,
    /// When it was published; none while it is a draft.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub published_at: Option<OffsetDateTime>,
    /// Which write of its course's drafts left it as it is: one more each
    /// time it is saved, and never one a draft of its course had before,
    /// a discarded one included. An editor sends back the revision it
    /// read, and a draft saved since is neither written over nor
    /// published. A published version keeps the revision it was published
    /// at.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub revision: i32,
    /// What it teaches.
    pub content: Content,
}

impl Version {
    /// Whether it is published, and so never changes.
    #[must_use]
    pub fn is_published(&self) -> bool {
        self.published_at.is_some()
    }

    /// The lesson of its syllabus with the key `key`.
    #[must_use]
    pub fn lesson(&self, key: &str) -> Option<&Lesson> {
        self.content.syllabus.iter().find_map(|item| match item {
            Item::Lesson(lesson) if lesson.key == key => Some(lesson),
            _ => None,
        })
    }

    /// The quiz of its syllabus with the key `key`.
    #[must_use]
    pub fn quiz(&self, key: &str) -> Option<&Quiz> {
        self.content.syllabus.iter().find_map(|item| match item {
            Item::Quiz(quiz) if quiz.key == key => Some(quiz),
            _ => None,
        })
    }
}

/// A version as a list of a course's versions shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationVersionSummary,
        description = "A version of a course as a list shows it: its number, title, and when it was opened and published."
    )
)]
#[non_exhaustive]
pub struct VersionSummary {
    /// Its number.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub number: i32,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    pub title: String,
    /// When it was opened.
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(test, ts(type = "string"))]
    pub created_at: OffsetDateTime,
    /// When it was published; none while it is a draft.
    #[serde(with = "time::serde::rfc3339::option")]
    #[cfg_attr(test, ts(type = "string | null"))]
    pub published_at: Option<OffsetDateTime>,
}

/// What a version teaches, as an editor saves it: its title and summary,
/// the settings it is graded by, and its syllabus.
///
/// ```
/// use magic_certifications::{Choice, Content, Item, Lesson, Question, Quiz};
///
/// let content = Content::new("Using the app")
///     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")))
///     .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(Question::new(
///         "first",
///         "What does the app keep?",
///         [Choice::new("a", "Your records", true), Choice::new("b", "Nothing", false)],
///     ))));
/// assert_eq!(content.check(), Ok(()));
/// assert_eq!(content.settings.passing_grade, 80);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationContent,
        description = "What a version of a course teaches: its title and summary, the settings it is graded by, and its syllabus of lessons and quizzes in order, under the headings of its sections."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Content {
    /// The title of the course, as this version gives it.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What the course is about, for whoever is about to take it; may be
    /// empty.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(max_length = 10_000))]
    pub summary: String,
    /// The settings it is graded by.
    #[serde(default)]
    pub settings: Settings,
    /// Its lessons and quizzes, in the order they are taken, and the
    /// sections that head them.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub syllabus: Vec<Item>,
}

impl Content {
    /// A version titled `title`, with the default settings and nothing in
    /// its syllabus yet.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            summary: String::new(),
            settings: Settings::default(),
            syllabus: Vec::new(),
        }
    }

    /// With `summary` as its summary.
    #[must_use]
    pub fn summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }

    /// With `settings` as its settings.
    #[must_use]
    pub fn settings(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }

    /// With `item` at the end of its syllabus.
    #[must_use]
    pub fn item(mut self, item: Item) -> Self {
        self.syllabus.push(item);
        self
    }
}

/// What a version is graded by.
///
/// ```
/// use magic_certifications::Settings;
///
/// let settings = Settings::default();
/// assert_eq!((settings.passing_grade, settings.attempts, settings.valid_for_months), (80, 3, 36));
///
/// let settings = Settings::default().passing_grade(90).attempts(1);
/// assert_eq!((settings.passing_grade, settings.attempts, settings.valid_for_months), (90, 1, 36));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationSettings,
        description = "What a version of a course is graded by: the grade that certifies, how many attempts a quiz allows, and how long a certificate is valid."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Settings {
    /// The final grade, from 1 to 100, at or above which a person is
    /// certified. 80 by default.
    #[serde(default = "Settings::default_passing_grade")]
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 100))]
    pub passing_grade: u8,
    /// How many attempts a quiz allows, from 1 to 10; the best counts. 3 by
    /// default.
    #[serde(default = "Settings::default_attempts")]
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 10))]
    pub attempts: u8,
    /// How many months a certificate is valid, from 1 to 120. 36 by
    /// default: three years.
    #[serde(default = "Settings::default_valid_for_months")]
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 120))]
    pub valid_for_months: u16,
}

impl Settings {
    /// With `passing_grade` as the grade that certifies.
    #[must_use]
    pub fn passing_grade(mut self, passing_grade: u8) -> Self {
        self.passing_grade = passing_grade;
        self
    }

    /// With `attempts` as how many attempts a quiz allows.
    #[must_use]
    pub fn attempts(mut self, attempts: u8) -> Self {
        self.attempts = attempts;
        self
    }

    /// With `valid_for_months` as how many months a certificate is valid.
    #[must_use]
    pub fn valid_for_months(mut self, valid_for_months: u16) -> Self {
        self.valid_for_months = valid_for_months;
        self
    }

    fn default_passing_grade() -> u8 {
        80
    }
    fn default_attempts() -> u8 {
        3
    }
    fn default_valid_for_months() -> u16 {
        36
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            passing_grade: Self::default_passing_grade(),
            attempts: Self::default_attempts(),
            valid_for_months: Self::default_valid_for_months(),
        }
    }
}

/// A step of a syllabus: a lesson to watch, or a quiz to take. JSON tells
/// them apart by `kind`.
///
/// ```
/// use magic_certifications::{Item, Lesson};
///
/// let item = Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4"));
/// assert_eq!(
///     serde_json::to_value(&item).unwrap(),
///     serde_json::json!({
///         "kind": "lesson",
///         "key": "welcome",
///         "title": "Welcome",
///         "description": "",
///         "video": "videos/welcome.mp4",
///         "duration": 0,
///     }),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "kind", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Item {
    /// A video to watch.
    Lesson(Lesson),
    /// Questions to answer, graded.
    Quiz(Quiz),
    /// A heading: the lessons and quizzes after it, up to the next one,
    /// are its part of the course.
    Section(Section),
}

impl Item {
    /// Its key, unique in its syllabus.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Item::Lesson(lesson) => &lesson.key,
            Item::Quiz(quiz) => &quiz.key,
            Item::Section(section) => &section.key,
        }
    }

    /// Its title.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Item::Lesson(lesson) => &lesson.title,
            Item::Quiz(quiz) => &quiz.title,
            Item::Section(section) => &section.title,
        }
    }
}

/// The schema of a step: each alternative a closed object of its own that
/// says its `kind`, which an `allOf` of a closed lesson and its tag could
/// not be.
#[cfg(feature = "utoipa")]
pub(crate) mod item_schema {
    use super::{Item, Lesson, Quiz, Section};
    use std::borrow::Cow;
    use utoipa::openapi::schema::{Discriminator, ObjectBuilder, OneOfBuilder, Schema, Type};
    use utoipa::openapi::{Ref, RefOr};
    use utoipa::{PartialSchema, ToSchema};

    /// Each alternative: its tag, its schema's name, and what it is.
    const ALTERNATIVES: [(&str, &str, &str); 3] = [
        (
            "lesson",
            "CertificationLessonItem",
            "A lesson of a syllabus, as a step of it.",
        ),
        (
            "quiz",
            "CertificationQuizItem",
            "A quiz of a syllabus, as a step of it.",
        ),
        (
            "section",
            "CertificationSectionItem",
            "A section of a syllabus, as a step of it: the heading of the lessons and quizzes after it.",
        ),
    ];

    /// The schema of `T`, with `kind` said as `tag`.
    pub(crate) fn tagged<T: PartialSchema>(tag: &str, description: &str) -> RefOr<Schema> {
        let mut schema = T::schema();
        if let RefOr::T(Schema::Object(object)) = &mut schema {
            object.description = Some(description.to_owned());
            object.required.insert(0, "kind".to_owned());
            object.properties.insert(
                "kind".to_owned(),
                ObjectBuilder::new()
                    .schema_type(Type::String)
                    .enum_values(Some([tag]))
                    .description(Some("The kind of step it is."))
                    .into(),
            );
        }
        schema
    }

    impl PartialSchema for Item {
        fn schema() -> RefOr<Schema> {
            let reference = |name: &str| format!("#/components/schemas/{name}");
            ALTERNATIVES
                .iter()
                .fold(OneOfBuilder::new(), |one_of, (_, name, _)| {
                    one_of.item(Ref::new(reference(name)))
                })
                .description(Some(
                    "A step of a syllabus, told apart by its kind: a lesson to watch, a quiz to take, or a section, the heading of the steps after it.",
                ))
                .discriminator(Some(Discriminator::with_mapping(
                    "kind",
                    ALTERNATIVES.map(|(tag, name, _)| (tag, reference(name))),
                )))
                .into()
        }
    }

    impl ToSchema for Item {
        fn name() -> Cow<'static, str> {
            "CertificationItem".into()
        }

        fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
            let [(lesson, lesson_name, lesson_is), (quiz, quiz_name, quiz_is), (section, section_name, section_is)] =
                ALTERNATIVES;
            schemas.push((lesson_name.to_owned(), tagged::<Lesson>(lesson, lesson_is)));
            schemas.push((quiz_name.to_owned(), tagged::<Quiz>(quiz, quiz_is)));
            schemas.push((
                section_name.to_owned(),
                tagged::<Section>(section, section_is),
            ));
            <Quiz as ToSchema>::schemas(schemas);
        }
    }
}

/// A lesson: a video, and what it is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationLesson,
        description = "A lesson of a syllabus: a video, and what it is about."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Lesson {
    /// Its key, unique in its syllabus: lowercase letters, digits, `-` and
    /// `_`, starting with a letter or a digit.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub key: String,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What it teaches; may be empty.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(max_length = 10_000))]
    pub description: String,
    /// Its video, as the application's storage names it: what the
    /// application's storage reads to give a player an address. Empty
    /// while a draft's lesson has none yet: a version is published only
    /// once every lesson has one.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(max_length = 1_024))]
    pub video: String,
    /// How many seconds its video lasts, as its editor says: what a
    /// syllabus shows beside it. 0 when it is not said.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 86_400))]
    pub duration: u32,
}

impl Lesson {
    /// The lesson `key`, titled `title`, of the video `video`.
    pub fn new(key: impl Into<String>, title: impl Into<String>, video: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: String::new(),
            video: video.into(),
            duration: 0,
        }
    }

    /// With `description` as its description.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// With a video that lasts `seconds`.
    #[must_use]
    pub fn duration(mut self, seconds: u32) -> Self {
        self.duration = seconds;
        self
    }
}

/// A section: the heading of the lessons and quizzes after it in the
/// syllabus, up to the next section. It teaches and grades nothing; a
/// syllabus with none is one list.
///
/// ```
/// use magic_certifications::{Content, Item, Lesson, Section};
///
/// let content = Content::new("Using the app")
///     .item(Item::Section(Section::new("basics", "The basics")))
///     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")));
/// assert_eq!(content.check(), Ok(()));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationSection,
        description = "A section of a syllabus: the heading of the lessons and quizzes after it, up to the next section."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Section {
    /// Its key, unique in its syllabus: lowercase letters, digits, `-` and
    /// `_`, starting with a letter or a digit.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub key: String,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
}

impl Section {
    /// The section `key`, titled `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
        }
    }
}

/// A quiz: a pool of questions, of which each attempt draws some at random.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationQuiz,
        description = "A quiz of a syllabus: a pool of questions, of which each attempt draws some at random."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Quiz {
    /// Its key, unique in its syllabus: lowercase letters, digits, `-` and
    /// `_`, starting with a letter or a digit.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub key: String,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What it asks about; may be empty.
    #[serde(default)]
    #[cfg_attr(feature = "utoipa", schema(max_length = 10_000))]
    pub description: String,
    /// How many questions of its pool an attempt draws: at least 1, and,
    /// once its version is published, no more than the pool holds.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1, maximum = 500))]
    pub draws: u16,
    /// Its pool of questions; a draft's may hold fewer than it draws, or
    /// none yet.
    #[cfg_attr(feature = "utoipa", schema(max_items = 500))]
    pub questions: Vec<Question>,
}

impl Quiz {
    /// The quiz `key`, titled `title`, that draws `draws` questions, with
    /// none in its pool yet.
    pub fn new(key: impl Into<String>, title: impl Into<String>, draws: u16) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            description: String::new(),
            draws,
            questions: Vec::new(),
        }
    }

    /// With `description` as its description.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// With `question` added to its pool.
    #[must_use]
    pub fn question(mut self, question: Question) -> Self {
        self.questions.push(question);
        self
    }
}

/// A question of a quiz's pool, and its choices: answered right by choosing
/// exactly those that are correct. A single-choice question has one correct
/// choice and takes one; a multiple-choice one has one or more and takes
/// any number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationQuestion,
        description = "A question of a quiz, and its choices: answered right by choosing exactly those that are correct. A single-choice question has one correct choice; a multiple-choice one has one or more."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Question {
    /// Its key, unique in its quiz: lowercase letters, digits, `-` and
    /// `_`, starting with a letter or a digit.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub key: String,
    /// What it asks.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 10_000))]
    pub text: String,
    /// Whether it takes any number of choices (multiple choice), not only
    /// one (single choice). Single choice when left out.
    #[serde(default)]
    pub multiple: bool,
    /// Its choices, in the order they are shown: one correct, or, for a
    /// multiple-choice question, at least one.
    #[cfg_attr(feature = "utoipa", schema(min_items = 2, max_items = 10))]
    pub choices: Vec<Choice>,
}

impl Question {
    /// The single-choice question `key`, asking `text`, with `choices`.
    pub fn new(
        key: impl Into<String>,
        text: impl Into<String>,
        choices: impl IntoIterator<Item = Choice>,
    ) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            multiple: false,
            choices: choices.into_iter().collect(),
        }
    }

    /// Multiple choice: it takes any number of choices.
    #[must_use]
    pub fn multiple(mut self) -> Self {
        self.multiple = true;
        self
    }
}

/// A choice of a question, and whether it is correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationChoice,
        description = "A choice of a question, and whether it is correct."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Choice {
    /// Its key, unique in its question: lowercase letters, digits, `-` and
    /// `_`, starting with a letter or a digit.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub key: String,
    /// What it says.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub text: String,
    /// Whether choosing it is right. False when left out.
    #[serde(default)]
    pub correct: bool,
}

impl Choice {
    /// The choice `key`, saying `text`, `correct` or not.
    pub fn new(key: impl Into<String>, text: impl Into<String>, correct: bool) -> Self {
        Self {
            key: key.into(),
            text: text.into(),
            correct,
        }
    }
}
