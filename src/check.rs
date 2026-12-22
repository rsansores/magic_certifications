//! What a version is checked against before it is written, and why one is
//! refused.

use crate::limits::{
    FEWEST_CHOICES, LONGEST_DURATION, LONGEST_KEY, LONGEST_TEXT, LONGEST_TITLE, LONGEST_VIDEO,
    MOST_ATTEMPTS, MOST_CHOICES, MOST_ITEMS, MOST_QUESTIONS, MOST_VALID_MONTHS,
};
use crate::model::{Content, Item, Lesson, Question, Quiz, Section};
use serde::Serialize;
use std::collections::HashSet;

/// Why a write is refused: the part of what was sent it is about, a code
/// that stays the same whatever the reason says, and the reason, in
/// English. Serialized as `{"part": …, "code": …, "reason": …}`; a front
/// end shows its own words for the code beside the part.
///
/// A part is a path into a version's [`Content`] — `title`,
/// `settings.attempts`, `syllabus[2].questions[0].choices[1].text` — or
/// `version` or `course` when what is refused is the write itself. What a
/// learner does is refused at `learner`, `honor_code`, `quiz`, `attempt`,
/// `enrollment`, or an answer: `answers[1].choices`.
///
/// ```
/// use magic_certifications::{Content, InvalidCode};
///
/// let refused = Content::new(" ").check().unwrap_err();
/// assert_eq!((refused.part(), refused.code()), ("title", InvalidCode::Empty));
/// assert_eq!(
///     serde_json::to_value(&refused).unwrap(),
///     serde_json::json!({"part": "title", "code": "empty", "reason": "is empty"}),
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationInvalid,
        description = "Why a write of a course, or of what a learner does in one, is refused: the part of what was sent it is about, a code that stays the same whatever the reason says, and the reason in English."
    )
)]
#[error("{part}: {reason}")]
pub struct Invalid {
    /// The part of what was sent: a path into a version's content, such as
    /// `syllabus[2].questions[0].text`, or `version` or `course` when what
    /// is refused is the write itself; for what a learner does, `learner`,
    /// `honor_code`, `quiz`, `attempt`, `enrollment` or an answer, such as
    /// `answers[1].choices`.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    part: String,
    /// What is wrong there, as a code.
    code: InvalidCode,
    /// What is wrong there, in English.
    #[cfg_attr(feature = "utoipa", schema(max_length = 1024))]
    reason: String,
}

impl Invalid {
    pub(crate) fn new(
        part: impl Into<String>,
        code: InvalidCode,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            part: part.into(),
            code,
            reason: reason.into(),
        }
    }

    /// The refusal of a change of a published version, by the crate or by
    /// the database.
    pub(crate) fn published() -> Self {
        Self::new(
            "version",
            InvalidCode::Published,
            "is published, and a published version never changes",
        )
    }

    /// The part of what was sent.
    #[must_use]
    pub fn part(&self) -> &str {
        &self.part
    }

    /// What is wrong there, as a code.
    #[must_use]
    pub fn code(&self) -> InvalidCode {
        self.code
    }

    /// What is wrong there, in English.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }

    /// The part as the part `prefix` names it: `title` for a refusal at
    /// `syllabus[3].title` within `syllabus[3]`, and empty for one at
    /// `syllabus[3]` itself; none when the refusal is not within `prefix`.
    /// What a form of one lesson, one quiz or one question shows a refusal
    /// of the whole content beside ([`Content::part_of`],
    /// [`Content::question_part`]).
    ///
    /// ```
    /// use magic_certifications::{Content, Item, Lesson};
    ///
    /// let mut content = Content::new("Using the app");
    /// let refused = content.add(Item::Lesson(Lesson::new("welcome", " ", ""))).unwrap_err();
    /// let magic_certifications::Error::Refused(refused) = refused else { unreachable!() };
    /// assert_eq!(refused.part(), "syllabus[0].title");
    /// assert_eq!(refused.within("syllabus[0]"), Some("title"));
    /// assert_eq!(refused.within("syllabus[1]"), None);
    /// ```
    #[must_use]
    pub fn within(&self, prefix: &str) -> Option<&str> {
        let rest = self.part.strip_prefix(prefix)?;
        if rest.is_empty() {
            return Some(rest);
        }
        // `syllabus[1]` is not within `syllabus[10]`, nor `title` within `titles`.
        rest.strip_prefix('.')
            .or_else(|| rest.starts_with('[').then_some(rest))
    }
}

/// What is wrong with a part of a write, as a code a front end words in
/// its language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationInvalidCode,
        description = "What is wrong with a part of a write of a course, of what a learner does in one or of a certificate: empty, too_long, character (holds the character U+0000), too_many (a list holds more than the most, or an attempt's answers more than it asked), too_few, out_of_range, key (not lowercase letters, digits, - and _), duplicate_key, no_correct_choice, single_choice (a single-choice question with more than one correct choice, or an answer choosing more than one of its choices), draws (no question drawn, or, publishing, more than the pool holds), no_quiz (a version published with no quiz), no_video (a version published with a lesson that has no video), published (the version is published, and never changes), draft_open (the course has a draft already, which is edited or published first), not_published (the course has no version published), honor_code (the honor code was not accepted), attempts_spent (the quiz has no attempt left), attempt_open (the quiz has an attempt open, submitted first), submitted (the attempt was submitted already), claimed (the certificate was claimed, and the grade no longer moves), failed (the grade can no longer certify), below_passing (the grade does not certify), not_asked (an answer to a question the attempt did not ask, or a second answer to one), no_choice (an answer choosing what its question does not offer, or one choice twice), number (not a certificate's number: nine of 0-9 and A-Z but I, L, O and U, the last checking the others), revoked (the certificate was revoked, and never changes again) or stale (the draft was saved since it was read)."
    )
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum InvalidCode {
    /// A text is empty, or only spaces.
    Empty,
    /// A text is longer than the longest.
    TooLong,
    /// A text holds the character U+0000, which PostgreSQL keeps in no
    /// text.
    Character,
    /// A list holds more than the most, or an attempt's answers more
    /// than it asked.
    TooMany,
    /// A list holds fewer than the fewest.
    TooFew,
    /// A number is outside its range.
    OutOfRange,
    /// A key is not lowercase letters, digits, `-` and `_`, starting with
    /// a letter or a digit.
    Key,
    /// A key is another's of the same list.
    DuplicateKey,
    /// A question has no correct choice.
    NoCorrectChoice,
    /// A single-choice question has more than one correct choice, or an
    /// answer to one chooses more than one of its choices.
    SingleChoice,
    /// A quiz draws no question, or — when its version is published —
    /// more than its pool holds.
    Draws,
    /// A version is published with no quiz: it could grade no one.
    NoQuiz,
    /// A version is published with a lesson that has no video yet.
    NoVideo,
    /// The version is published, and a published version never changes.
    Published,
    /// The course has a draft already: it is edited, or published, first.
    DraftOpen,
    /// The course has no version published, so no one can start it.
    NotPublished,
    /// The honor code was not accepted, and an attempt is started only once
    /// it is.
    HonorCode,
    /// The quiz has no attempt left.
    AttemptsSpent,
    /// The quiz has an attempt open: it is submitted first.
    AttemptOpen,
    /// The attempt was submitted, and is never answered again.
    Submitted,
    /// The certificate was claimed: the grade no longer moves.
    Claimed,
    /// The enrollment failed: its grade can no longer certify, and it takes
    /// no more attempts.
    Failed,
    /// The grade does not certify, so there is no certificate to claim.
    BelowPassing,
    /// An answer is to a question the attempt did not ask, or a second to
    /// one it did.
    NotAsked,
    /// An answer chooses what its question does not offer, or the same
    /// choice twice.
    NoChoice,
    /// A text is not a certificate's number: nine of `0`–`9` and `A`–`Z` but
    /// `I`, `L`, `O` and `U`, the last checking the others.
    Number,
    /// The certificate was revoked, and never changes again.
    Revoked,
    /// The draft was saved since it was read: the revision sent back is no
    /// longer its revision.
    Stale,
}

impl InvalidCode {
    /// Every code.
    #[cfg(test)]
    pub(crate) const ALL: [InvalidCode; 28] = [
        InvalidCode::Empty,
        InvalidCode::TooLong,
        InvalidCode::Character,
        InvalidCode::TooMany,
        InvalidCode::TooFew,
        InvalidCode::OutOfRange,
        InvalidCode::Key,
        InvalidCode::DuplicateKey,
        InvalidCode::NoCorrectChoice,
        InvalidCode::SingleChoice,
        InvalidCode::Draws,
        InvalidCode::NoQuiz,
        InvalidCode::NoVideo,
        InvalidCode::Published,
        InvalidCode::DraftOpen,
        InvalidCode::NotPublished,
        InvalidCode::HonorCode,
        InvalidCode::AttemptsSpent,
        InvalidCode::AttemptOpen,
        InvalidCode::Submitted,
        InvalidCode::Claimed,
        InvalidCode::Failed,
        InvalidCode::BelowPassing,
        InvalidCode::NotAsked,
        InvalidCode::NoChoice,
        InvalidCode::Number,
        InvalidCode::Revoked,
        InvalidCode::Stale,
    ];

    /// The code as it is serialized: `too_long`, `no_correct_choice`. What
    /// an application names it by where a `&'static str` is asked for.
    ///
    /// ```
    /// use magic_certifications::InvalidCode;
    ///
    /// assert_eq!(InvalidCode::DuplicateKey.as_str(), "duplicate_key");
    /// ```
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            InvalidCode::Empty => "empty",
            InvalidCode::TooLong => "too_long",
            InvalidCode::Character => "character",
            InvalidCode::TooMany => "too_many",
            InvalidCode::TooFew => "too_few",
            InvalidCode::OutOfRange => "out_of_range",
            InvalidCode::Key => "key",
            InvalidCode::DuplicateKey => "duplicate_key",
            InvalidCode::NoCorrectChoice => "no_correct_choice",
            InvalidCode::SingleChoice => "single_choice",
            InvalidCode::Draws => "draws",
            InvalidCode::NoQuiz => "no_quiz",
            InvalidCode::NoVideo => "no_video",
            InvalidCode::Published => "published",
            InvalidCode::DraftOpen => "draft_open",
            InvalidCode::NotPublished => "not_published",
            InvalidCode::HonorCode => "honor_code",
            InvalidCode::AttemptsSpent => "attempts_spent",
            InvalidCode::AttemptOpen => "attempt_open",
            InvalidCode::Submitted => "submitted",
            InvalidCode::Claimed => "claimed",
            InvalidCode::Failed => "failed",
            InvalidCode::BelowPassing => "below_passing",
            InvalidCode::NotAsked => "not_asked",
            InvalidCode::NoChoice => "no_choice",
            InvalidCode::Number => "number",
            InvalidCode::Revoked => "revoked",
            InvalidCode::Stale => "stale",
        }
    }
}

impl std::fmt::Display for InvalidCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Content {
    /// Whether this can be written as a version, a draft or not: every text
    /// within its bounds, every key well formed and unique in its list,
    /// every question with a correct choice — one, unless it is multiple
    /// choice — every quiz drawing at least one question, and no lesson
    /// lasting more than [`LONGEST_DURATION`] seconds. A lesson
    /// without a video yet, and a quiz drawing more questions than its pool
    /// holds yet, are a draft's: [`Content::check_publishable`] refuses
    /// them. The first refusal, in the order of the content.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        text("title", &self.title, LONGEST_TITLE, true)?;
        text("summary", &self.summary, LONGEST_TEXT, false)?;
        range(
            "settings.passing_grade",
            self.settings.passing_grade.into(),
            1,
            100,
        )?;
        range(
            "settings.attempts",
            self.settings.attempts.into(),
            1,
            MOST_ATTEMPTS.into(),
        )?;
        range(
            "settings.valid_for_months",
            self.settings.valid_for_months.into(),
            1,
            MOST_VALID_MONTHS.into(),
        )?;
        most("syllabus", self.syllabus.len(), MOST_ITEMS)?;
        let mut keys = HashSet::new();
        for (i, item) in self.syllabus.iter().enumerate() {
            let at = format!("syllabus[{i}]");
            key(&at, item.key(), &mut keys)?;
            check_item(&at, item)?;
        }
        Ok(())
    }

    /// Every reason this cannot be published, in the order of the content,
    /// for an editor that lists them all; none when it can. What
    /// [`Content::check`] refuses is one fault, and the only one: a content
    /// that cannot be saved is read no further. Otherwise: a syllabus with
    /// no quiz, at `syllabus`; then each lesson without its video, at
    /// `syllabus[i].video`, and each quiz drawing more questions than its
    /// pool holds, at `syllabus[i].draws`.
    ///
    /// ```
    /// use magic_certifications::{Content, InvalidCode, Item, Lesson};
    ///
    /// let draft = Content::new("Using the app").item(Item::Lesson(Lesson::new("welcome", "Welcome", "")));
    /// let faults: Vec<_> = draft.publish_faults().iter().map(|f| (f.part().to_owned(), f.code())).collect();
    /// assert_eq!(
    ///     faults,
    ///     [("syllabus".to_owned(), InvalidCode::NoQuiz), ("syllabus[0].video".to_owned(), InvalidCode::NoVideo)],
    /// );
    /// ```
    #[must_use]
    pub fn publish_faults(&self) -> Vec<Invalid> {
        if let Err(invalid) = self.check() {
            return vec![invalid];
        }
        let mut faults = Vec::new();
        if !self.syllabus.iter().any(|i| matches!(i, Item::Quiz(_))) {
            faults.push(Invalid::new(
                "syllabus",
                InvalidCode::NoQuiz,
                "has no quiz, and a version with none grades no one",
            ));
        }
        for (i, item) in self.syllabus.iter().enumerate() {
            match item {
                Item::Lesson(lesson) if lesson.video.trim().is_empty() => {
                    faults.push(Invalid::new(
                        format!("syllabus[{i}].video"),
                        InvalidCode::NoVideo,
                        "is missing, and a lesson is published with its video",
                    ));
                }
                Item::Quiz(quiz) if usize::from(quiz.draws) > quiz.questions.len() => {
                    faults.push(Invalid::new(
                        format!("syllabus[{i}].draws"),
                        InvalidCode::Draws,
                        format!(
                            "draws {} of a pool of {}: a quiz is published with at least as many questions as it draws",
                            quiz.draws,
                            quiz.questions.len()
                        ),
                    ));
                }
                _ => {}
            }
        }
        faults
    }

    /// Whether this can be published: [`Content::check`]; at least one
    /// quiz, since a version with none could grade no one; then, in the
    /// order of the syllabus, every lesson with its video and every quiz
    /// with at least as many questions as it draws.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be published, and why.
    pub fn check_publishable(&self) -> Result<(), Invalid> {
        self.publish_faults().into_iter().next().map_or(Ok(()), Err)
    }
}

impl Lesson {
    /// Whether this lesson can be written, as [`Content::check`] checks it
    /// in a syllabus, read alone: a refusal is at `title`, `video`, `key`.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        key("", &self.key, &mut HashSet::new())?;
        check_lesson("", self)
    }
}

impl Section {
    /// Whether this section can be written, as [`Content::check`] checks
    /// it in a syllabus, read alone: a refusal is at `title` or `key`.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        key("", &self.key, &mut HashSet::new())?;
        text("title", &self.title, LONGEST_TITLE, true)
    }
}

impl Quiz {
    /// Whether this quiz can be written, as [`Content::check`] checks it in
    /// a syllabus, read alone: a refusal is at `title`, `draws`,
    /// `questions[0].choices[1].text`.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        key("", &self.key, &mut HashSet::new())?;
        check_quiz("", self)
    }
}

impl Question {
    /// Whether this question can be written, as [`Content::check`] checks
    /// it in a quiz, read alone: a refusal is at `text`, `choices`,
    /// `choices[1].text`.
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        check_question("", self, &mut HashSet::new())
    }
}

impl Item {
    /// Whether this step can be written, as [`Content::check`] checks it
    /// in a syllabus, read alone ([`Lesson::check`], [`Quiz::check`],
    /// [`Section::check`]).
    ///
    /// # Errors
    ///
    /// The first part of it that cannot be written, and why.
    pub fn check(&self) -> Result<(), Invalid> {
        key("", self.key(), &mut HashSet::new())?;
        check_item("", self)
    }
}

/// `field` of the part at `at`; `field` itself of a part checked alone.
pub(crate) fn under(at: &str, field: &str) -> String {
    if at.is_empty() {
        field.to_owned()
    } else {
        format!("{at}.{field}")
    }
}

fn check_item(at: &str, item: &Item) -> Result<(), Invalid> {
    match item {
        Item::Lesson(lesson) => check_lesson(at, lesson),
        Item::Quiz(quiz) => check_quiz(at, quiz),
        Item::Section(section) => text(&under(at, "title"), &section.title, LONGEST_TITLE, true),
    }
}

fn check_lesson(at: &str, lesson: &Lesson) -> Result<(), Invalid> {
    text(&under(at, "title"), &lesson.title, LONGEST_TITLE, true)?;
    text(
        &under(at, "description"),
        &lesson.description,
        LONGEST_TEXT,
        false,
    )?;
    text(&under(at, "video"), &lesson.video, LONGEST_VIDEO, false)?;
    range(&under(at, "duration"), lesson.duration, 0, LONGEST_DURATION)
}

fn check_quiz(at: &str, quiz: &Quiz) -> Result<(), Invalid> {
    text(&under(at, "title"), &quiz.title, LONGEST_TITLE, true)?;
    text(
        &under(at, "description"),
        &quiz.description,
        LONGEST_TEXT,
        false,
    )?;
    let questions = under(at, "questions");
    most(&questions, quiz.questions.len(), MOST_QUESTIONS)?;
    if quiz.draws == 0 {
        return Err(Invalid::new(
            under(at, "draws"),
            InvalidCode::Draws,
            "draws no question, and an attempt asks at least one",
        ));
    }
    if usize::from(quiz.draws) > MOST_QUESTIONS {
        return Err(Invalid::new(
            under(at, "draws"),
            InvalidCode::OutOfRange,
            format!(
                "is {}, and a quiz draws {MOST_QUESTIONS} at most",
                quiz.draws
            ),
        ));
    }
    let mut keys = HashSet::new();
    for (j, question) in quiz.questions.iter().enumerate() {
        check_question(&format!("{questions}[{j}]"), question, &mut keys)?;
    }
    Ok(())
}

fn check_question<'a>(
    at: &str,
    question: &'a Question,
    keys: &mut HashSet<&'a str>,
) -> Result<(), Invalid> {
    key(at, &question.key, keys)?;
    text(&under(at, "text"), &question.text, LONGEST_TEXT, true)?;
    let choices = under(at, "choices");
    most(&choices, question.choices.len(), MOST_CHOICES)?;
    if question.choices.len() < FEWEST_CHOICES {
        return Err(Invalid::new(
            choices,
            InvalidCode::TooFew,
            format!("has fewer than {FEWEST_CHOICES}"),
        ));
    }
    let mut choice_keys = HashSet::new();
    for (k, choice) in question.choices.iter().enumerate() {
        let at = format!("{choices}[{k}]");
        key(&at, &choice.key, &mut choice_keys)?;
        text(&format!("{at}.text"), &choice.text, LONGEST_TITLE, true)?;
    }
    let correct = question.choices.iter().filter(|c| c.correct).count();
    if correct == 0 {
        return Err(Invalid::new(
            choices,
            InvalidCode::NoCorrectChoice,
            "has no correct choice",
        ));
    }
    if correct > 1 && !question.multiple {
        return Err(Invalid::new(
            choices,
            InvalidCode::SingleChoice,
            format!("has {correct} correct choices, and a single-choice question has one"),
        ));
    }
    Ok(())
}

/// `value`, at `at`: no U+0000, `longest` characters at most, and, when
/// `required`, not blank.
pub(crate) fn text(at: &str, value: &str, longest: usize, required: bool) -> Result<(), Invalid> {
    if required && value.trim().is_empty() {
        return Err(Invalid::new(at, InvalidCode::Empty, "is empty"));
    }
    if value.chars().count() > longest {
        return Err(Invalid::new(
            at,
            InvalidCode::TooLong,
            format!("is longer than {longest} characters"),
        ));
    }
    if value.contains('\0') {
        return Err(Invalid::new(
            at,
            InvalidCode::Character,
            "holds the character U+0000",
        ));
    }
    Ok(())
}

fn range(at: &str, value: u32, least: u32, most: u32) -> Result<(), Invalid> {
    if (least..=most).contains(&value) {
        Ok(())
    } else {
        Err(Invalid::new(
            at,
            InvalidCode::OutOfRange,
            format!("is {value}, and is from {least} to {most}"),
        ))
    }
}

fn most(at: &str, len: usize, most: usize) -> Result<(), Invalid> {
    if len > most {
        return Err(Invalid::new(
            at,
            InvalidCode::TooMany,
            format!("holds {len}, and holds {most} at most"),
        ));
    }
    Ok(())
}

/// The key of the part at `at`, well formed and not among `keys`, which it
/// joins: refused at `{at}.key`.
pub(crate) fn key<'a>(
    at: &str,
    value: &'a str,
    keys: &mut HashSet<&'a str>,
) -> Result<(), Invalid> {
    let at = under(at, "key");
    if value.is_empty() {
        return Err(Invalid::new(at, InvalidCode::Empty, "is empty"));
    }
    if value.chars().count() > LONGEST_KEY {
        return Err(Invalid::new(
            at,
            InvalidCode::TooLong,
            format!("is longer than {LONGEST_KEY} characters"),
        ));
    }
    let mut chars = value.chars();
    let well_formed = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if !well_formed {
        return Err(Invalid::new(
            at,
            InvalidCode::Key,
            "is not lowercase letters, digits, - and _, starting with a letter or a digit",
        ));
    }
    if !keys.insert(value) {
        return Err(Invalid::new(
            at,
            InvalidCode::DuplicateKey,
            format!("`{value}` is another's of the same list"),
        ));
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::{Choice, Lesson, Settings};

    /// A question `key` of two choices, the first correct.
    pub(crate) fn question(key: &str) -> Question {
        Question::new(
            key,
            format!("Question {key}?"),
            [
                Choice::new("yes", "Yes", true),
                Choice::new("no", "No", false),
            ],
        )
    }

    /// A version of a lesson and a quiz drawing 2 of 3 questions.
    pub(crate) fn content() -> Content {
        Content::new("Using the app")
            .summary("What everyone who uses the app knows.")
            .item(Item::Lesson(
                Lesson::new("welcome", "Welcome", "videos/welcome.mp4")
                    .description("The app, at a glance."),
            ))
            .item(Item::Quiz(
                Quiz::new("basics", "The basics", 2)
                    .question(question("q1"))
                    .question(question("q2"))
                    .question(question("q3")),
            ))
    }

    fn refused(content: &Content) -> (String, InvalidCode) {
        let invalid = content.check().unwrap_err();
        (invalid.part().to_owned(), invalid.code())
    }

    fn quiz(content: &mut Content) -> &mut Quiz {
        match &mut content.syllabus[1] {
            Item::Quiz(quiz) => quiz,
            Item::Lesson(_) | Item::Section(_) => unreachable!(),
        }
    }

    #[test]
    fn a_whole_version_checks_and_publishes() {
        assert_eq!(content().check(), Ok(()));
        assert_eq!(content().check_publishable(), Ok(()));
    }

    #[test]
    fn a_draft_may_be_empty_and_is_not_publishable() {
        let draft = Content::new("Soon");
        assert_eq!(draft.check(), Ok(()));
        let refused = draft.check_publishable().unwrap_err();
        assert_eq!(
            (refused.part(), refused.code()),
            ("syllabus", InvalidCode::NoQuiz)
        );
        let lessons_only = Content::new("Soon").item(Item::Lesson(Lesson::new("a", "A", "v")));
        assert_eq!(
            lessons_only.check_publishable().unwrap_err().code(),
            InvalidCode::NoQuiz
        );
    }

    #[test]
    fn a_text_is_bounded_at_its_longest() {
        let mut c = content();
        c.title = "t".repeat(LONGEST_TITLE);
        assert_eq!(c.check(), Ok(()));
        c.title.push('t');
        assert_eq!(refused(&c), ("title".into(), InvalidCode::TooLong));

        // Characters, not bytes.
        let mut c = content();
        c.title = "é".repeat(LONGEST_TITLE);
        assert_eq!(c.check(), Ok(()));

        let mut c = content();
        c.summary = "s".repeat(LONGEST_TEXT + 1);
        assert_eq!(refused(&c), ("summary".into(), InvalidCode::TooLong));

        let mut c = content();
        quiz(&mut c).questions[2].choices[1].text = "c".repeat(LONGEST_TITLE + 1);
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[2].choices[1].text".into(),
                InvalidCode::TooLong
            )
        );

        let mut c = content();
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.video = "v".repeat(LONGEST_VIDEO + 1);
        assert_eq!(
            refused(&c),
            ("syllabus[0].video".into(), InvalidCode::TooLong)
        );
    }

    #[test]
    fn a_required_text_is_not_blank_and_none_holds_a_nul() {
        let mut c = content();
        c.title = " \t".into();
        assert_eq!(refused(&c), ("title".into(), InvalidCode::Empty));

        let mut c = content();
        c.summary = String::new();
        assert_eq!(c.check(), Ok(()), "a summary may be empty");

        let mut c = content();
        c.summary = "a\0b".into();
        assert_eq!(refused(&c), ("summary".into(), InvalidCode::Character));

        let mut c = content();
        quiz(&mut c).questions[0].text = String::new();
        assert_eq!(
            refused(&c),
            ("syllabus[1].questions[0].text".into(), InvalidCode::Empty)
        );

        let mut c = content();
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.video = "a\0b".into();
        assert_eq!(
            refused(&c),
            ("syllabus[0].video".into(), InvalidCode::Character)
        );
    }

    #[test]
    fn a_draft_saves_a_lesson_without_its_video_and_publishes_none() {
        let mut c = content();
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.video = String::new();
        assert_eq!(c.check(), Ok(()));
        let refused = c.check_publishable().unwrap_err();
        assert_eq!(
            (refused.part(), refused.code()),
            ("syllabus[0].video", InvalidCode::NoVideo)
        );

        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.video = " ".into();
        assert_eq!(
            c.check_publishable().unwrap_err().code(),
            InvalidCode::NoVideo,
            "a blank video is none"
        );
    }

    #[test]
    fn publishing_refuses_the_first_part_in_the_order_of_the_syllabus() {
        let mut c = content();
        quiz(&mut c).draws = 4;
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.video = String::new();
        assert_eq!(
            c.check_publishable().unwrap_err().part(),
            "syllabus[0].video"
        );
        c.syllabus.swap(0, 1);
        assert_eq!(
            c.check_publishable().unwrap_err().part(),
            "syllabus[0].draws"
        );
    }

    #[test]
    fn the_settings_are_bounded_at_both_ends() {
        type Set = fn(&mut Settings, u16);
        let cases: [(Set, &str, u16, u16); 3] = [
            (
                |s, v| s.passing_grade = u8::try_from(v).unwrap(),
                "settings.passing_grade",
                1,
                100,
            ),
            (
                |s, v| s.attempts = u8::try_from(v).unwrap(),
                "settings.attempts",
                1,
                MOST_ATTEMPTS.into(),
            ),
            (
                |s, v| s.valid_for_months = v,
                "settings.valid_for_months",
                1,
                MOST_VALID_MONTHS,
            ),
        ];
        for (set, part, least, most) in cases {
            for (value, ok) in [
                (least - 1, false),
                (least, true),
                (most, true),
                (most + 1, false),
            ] {
                let mut c = content();
                set(&mut c.settings, value);
                if ok {
                    assert_eq!(c.check(), Ok(()), "{part} = {value}");
                } else {
                    assert_eq!(refused(&c), (part.into(), InvalidCode::OutOfRange));
                }
            }
        }
    }

    #[test]
    fn a_list_is_bounded_at_its_most() {
        let lesson = |i: usize| Item::Lesson(Lesson::new(format!("l{i}"), "L", "v"));
        let mut c = Content::new("Long");
        c.syllabus = (0..MOST_ITEMS).map(lesson).collect();
        assert_eq!(c.check(), Ok(()));
        c.syllabus.push(lesson(MOST_ITEMS));
        assert_eq!(refused(&c), ("syllabus".into(), InvalidCode::TooMany));

        let mut c = content();
        quiz(&mut c).questions = (0..=MOST_QUESTIONS)
            .map(|j| question(&format!("q{j}")))
            .collect();
        assert_eq!(
            refused(&c),
            ("syllabus[1].questions".into(), InvalidCode::TooMany)
        );
        quiz(&mut c).questions.pop();
        assert_eq!(c.check(), Ok(()));
    }

    #[test]
    fn a_question_has_two_to_ten_choices() {
        let mut c = content();
        let choices = &mut quiz(&mut c).questions[0].choices;
        choices.truncate(1);
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[0].choices".into(),
                InvalidCode::TooFew
            )
        );

        let mut c = content();
        quiz(&mut c).questions[0].choices = (0..MOST_CHOICES)
            .map(|k| Choice::new(format!("c{k}"), "C", k == 0))
            .collect();
        assert_eq!(c.check(), Ok(()));
        quiz(&mut c).questions[0]
            .choices
            .push(Choice::new("more", "More", false));
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[0].choices".into(),
                InvalidCode::TooMany
            )
        );
    }

    #[test]
    fn a_question_with_no_correct_choice_is_refused() {
        let mut c = content();
        quiz(&mut c).questions[1].choices[0].correct = false;
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[1].choices".into(),
                InvalidCode::NoCorrectChoice
            )
        );
        // A single-choice question has one correct choice; a multiple-choice
        // one, any number, answered by all of them.
        let mut c = content();
        quiz(&mut c).questions[1].choices[1].correct = true;
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[1].choices".into(),
                InvalidCode::SingleChoice
            )
        );
        quiz(&mut c).questions[1].multiple = true;
        assert_eq!(c.check(), Ok(()));
        quiz(&mut c).questions[1].choices[1].correct = false;
        assert_eq!(c.check(), Ok(()), "a multiple-choice question with one");
    }

    #[test]
    fn a_quiz_draws_one_at_least_and_publishes_drawing_its_whole_pool_at_most() {
        let mut c = content();
        quiz(&mut c).draws = 0;
        assert_eq!(
            refused(&c),
            ("syllabus[1].draws".into(), InvalidCode::Draws)
        );
        for (draws, publishable) in [(1, true), (3, true), (4, false)] {
            let mut c = content();
            quiz(&mut c).draws = draws;
            assert_eq!(c.check(), Ok(()), "a draft draws {draws}");
            if publishable {
                assert_eq!(c.check_publishable(), Ok(()), "draws {draws}");
            } else {
                let refused = c.check_publishable().unwrap_err();
                assert_eq!(
                    (refused.part(), refused.code()),
                    ("syllabus[1].draws", InvalidCode::Draws)
                );
            }
        }
        let mut c = content();
        quiz(&mut c).questions.clear();
        assert_eq!(c.check(), Ok(()), "a draft's quiz has no question yet");
        assert_eq!(
            c.check_publishable().unwrap_err().code(),
            InvalidCode::Draws
        );
    }

    #[test]
    fn keys_are_well_formed_and_unique_in_their_list() {
        for (k, code) in [
            ("", Some(InvalidCode::Empty)),
            ("Welcome", Some(InvalidCode::Key)),
            ("-a", Some(InvalidCode::Key)),
            ("a b", Some(InvalidCode::Key)),
            ("ñ", Some(InvalidCode::Key)),
            ("0-a_b", None),
        ] {
            let mut c = content();
            let Item::Lesson(lesson) = &mut c.syllabus[0] else {
                unreachable!()
            };
            lesson.key = k.into();
            match code {
                Some(code) => assert_eq!(refused(&c), ("syllabus[0].key".into(), code), "{k:?}"),
                None => assert_eq!(c.check(), Ok(()), "{k:?}"),
            }
        }
        let mut c = content();
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.key = "k".repeat(LONGEST_KEY);
        assert_eq!(c.check(), Ok(()));
        let Item::Lesson(lesson) = &mut c.syllabus[0] else {
            unreachable!()
        };
        lesson.key.push('k');
        assert_eq!(
            refused(&c),
            ("syllabus[0].key".into(), InvalidCode::TooLong)
        );

        // A lesson and a quiz share one list.
        let mut c = content();
        quiz(&mut c).key = "welcome".into();
        assert_eq!(
            refused(&c),
            ("syllabus[1].key".into(), InvalidCode::DuplicateKey)
        );

        let mut c = content();
        quiz(&mut c).questions[2].key = "q1".into();
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[2].key".into(),
                InvalidCode::DuplicateKey
            )
        );

        let mut c = content();
        quiz(&mut c).questions[0].choices[1].key = "yes".into();
        assert_eq!(
            refused(&c),
            (
                "syllabus[1].questions[0].choices[1].key".into(),
                InvalidCode::DuplicateKey
            )
        );

        // The same key in two lists is two keys.
        let mut c = content();
        quiz(&mut c).questions[0].key = "basics".into();
        assert_eq!(c.check(), Ok(()));
    }

    #[test]
    fn the_syllabus_keeps_its_order() {
        let c = content();
        let json = serde_json::to_string(&c).unwrap();
        let read: Content = serde_json::from_str(&json).unwrap();
        assert_eq!(read, c);
        let keys: Vec<_> = read.syllabus.iter().map(Item::key).collect();
        assert_eq!(keys, ["welcome", "basics"]);
    }

    #[test]
    fn a_field_no_type_has_is_refused() {
        let refused = serde_json::from_value::<Question>(serde_json::json!({
            "key": "q",
            "text": "Which?",
            "multiple_choice": true,
            "choices": [{"key": "a", "text": "A", "correct": true}, {"key": "b", "text": "B"}],
        }))
        .unwrap_err();
        assert!(
            refused
                .to_string()
                .contains("unknown field `multiple_choice`"),
            "{refused}"
        );
    }

    #[test]
    fn what_is_left_out_takes_its_default() {
        let read: Content = serde_json::from_value(serde_json::json!({
            "title": "Short",
            "settings": {"attempts": 2},
        }))
        .unwrap();
        assert_eq!(read.summary, "");
        assert!(read.syllabus.is_empty());
        assert_eq!(read.settings, Settings::default().attempts(2));
    }
}
