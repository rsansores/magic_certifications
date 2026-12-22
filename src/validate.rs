//! With the `validator` feature: [`validator::Validate`] for what an
//! application's HTTP API is sent of the crate's, so that its extractor
//! refuses it before a handler runs — as the crate would, since each
//! validates by the check the crate itself makes before it writes.
//!
//! A refusal is one error — the first, as the crate's checks answer the
//! first — with the refusal's code
//! ([`InvalidCode::as_str`](crate::InvalidCode::as_str)) as its code, its
//! reason as its message, and its part — `title`, `syllabus[1].draws`,
//! `questions[0].choices[1].text` — as its parameter `part`. `validator`
//! names a field by a `&'static str`, so the error is filed under the
//! field of the value the part starts with (`title`, `syllabus`,
//! `questions`), and the whole path is the parameter.

use crate::check::{key, Invalid, InvalidCode};
use crate::limits::MOST_CHOICES;
use crate::{Answer, Content, Feature, Item, Lesson, Question, Quiz, Search, Section};
use std::collections::HashSet;
use validator::{Validate, ValidationError, ValidationErrors};

/// The crate's refusal as the one error of its part.
fn refusal(checked: Result<(), Invalid>) -> Result<(), ValidationErrors> {
    let Err(invalid) = checked else {
        return Ok(());
    };
    let mut error = ValidationError::new(invalid.code().as_str())
        .with_message(invalid.reason().to_owned().into());
    error.add_param("part".into(), &invalid.part());
    let mut errors = ValidationErrors::new();
    errors.add(field(invalid.part()), error);
    Err(errors)
}

/// The fields a part of what is validated here starts with.
const FIELDS: [&str; 16] = [
    "choices",
    "description",
    "draws",
    "duration",
    "fingerprint",
    "key",
    "limit",
    "multiple",
    "question",
    "questions",
    "settings",
    "summary",
    "syllabus",
    "text",
    "title",
    "video",
];

/// The field of the value validated that `part` starts with.
fn field(part: &str) -> &'static str {
    let name = part.split(['.', '[']).next().unwrap_or_default();
    FIELDS
        .iter()
        .find(|field| **field == name)
        .copied()
        .unwrap_or("part")
}

/// Validates as [`Content::check`] checks it.
impl Validate for Content {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Item::check`] checks it.
impl Validate for Item {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Lesson::check`] checks it.
impl Validate for Lesson {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Quiz::check`] checks it.
impl Validate for Quiz {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Section::check`] checks it.
impl Validate for Section {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Question::check`] checks it.
impl Validate for Question {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates as [`Feature::check`] checks it, read alone.
impl Validate for Feature {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check(""))
    }
}

/// Validates as [`Search::check`] checks it.
impl Validate for Search {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(self.check())
    }
}

/// Validates what can be said of an answer before its attempt is read: its
/// question and its choices are keys, and it chooses no more than a
/// question offers. Whether the attempt asked the question, and the
/// question offers the choices, is [`Attempt::check`](crate::Attempt::check)'s
/// to say.
impl Validate for Answer {
    fn validate(&self) -> Result<(), ValidationErrors> {
        refusal(shape(self))
    }
}

fn shape(answer: &Answer) -> Result<(), Invalid> {
    // `key` refuses at `<part>.key`; an answer's keys are the parts themselves.
    let at = |part: &str, refused: Invalid| Invalid::new(part, refused.code(), refused.reason());
    key("", &answer.question, &mut HashSet::new()).map_err(|e| at("question", e))?;
    if answer.choices.len() > MOST_CHOICES {
        return Err(Invalid::new(
            "choices",
            InvalidCode::TooMany,
            format!(
                "holds {}, and holds {MOST_CHOICES} at most",
                answer.choices.len()
            ),
        ));
    }
    for (k, choice) in answer.choices.iter().enumerate() {
        key("", &choice.0, &mut HashSet::new()).map_err(|e| at(&format!("choices[{k}]"), e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::tests::{content, question};

    /// The field, the part and the code of the one error.
    fn refused(value: &impl Validate) -> (String, String, String) {
        let errors = value.validate().unwrap_err();
        let fields = errors.field_errors();
        assert_eq!(fields.len(), 1);
        let (field, errors) = fields.iter().next().unwrap();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].message.as_ref().is_some_and(|m| !m.is_empty()));
        (
            field.to_string(),
            errors[0].params["part"].as_str().unwrap().to_owned(),
            errors[0].code.to_string(),
        )
    }

    fn at(field: &str, part: &str, code: &str) -> (String, String, String) {
        (field.into(), part.into(), code.into())
    }

    #[test]
    fn what_the_crate_refuses_is_the_one_error_of_its_part() {
        let mut draft = content();
        assert!(draft.validate().is_ok());
        draft.title = " ".into();
        assert_eq!(refused(&draft), at("title", "title", "empty"));
        let mut draft = content();
        draft.syllabus[0] = Item::Lesson(Lesson::new("welcome", "", ""));
        assert_eq!(
            refused(&draft),
            at("syllabus", "syllabus[0].title", "empty")
        );
        draft = content();
        draft.settings.attempts = 0;
        assert_eq!(
            refused(&draft),
            at("settings", "settings.attempts", "out_of_range")
        );

        let mut lesson = Lesson::new("welcome", "Welcome", "");
        assert!(lesson.validate().is_ok());
        lesson.duration = crate::limits::LONGEST_DURATION + 1;
        assert_eq!(refused(&lesson), at("duration", "duration", "out_of_range"));
        assert_eq!(
            refused(&Item::Lesson(Lesson::new("Welcome", "Welcome", ""))),
            at("key", "key", "key")
        );

        let mut quiz = Quiz::new("basics", "The basics", 1).question(question("q1"));
        assert!(quiz.validate().is_ok());
        quiz.questions[0].choices[0].text = String::new();
        assert_eq!(
            refused(&quiz),
            at("questions", "questions[0].choices[0].text", "empty")
        );
        assert_eq!(
            refused(&quiz.questions[0]),
            at("choices", "choices[0].text", "empty")
        );

        assert_eq!(
            refused(&Section::new("start", "")),
            at("title", "title", "empty")
        );
        assert_eq!(
            refused(&Feature::new("orders/create", "Create an order", "")),
            at("fingerprint", "fingerprint", "empty")
        );
        assert_eq!(
            refused(&Search::new("").page(0, 0)),
            at("limit", "limit", "out_of_range")
        );
    }

    #[test]
    fn an_answer_is_keys_and_no_more_choices_than_a_question_offers() {
        assert!(Answer::new("q1", ["yes"]).validate().is_ok());
        assert!(Answer::new("q1", []).validate().is_ok());
        assert_eq!(
            refused(&Answer::new("Q 1", ["yes"])),
            at("question", "question", "key")
        );
        assert_eq!(
            refused(&Answer::new("q1", ["yes", ""])),
            at("choices", "choices[1]", "empty")
        );
        let many: Vec<String> = (0..=MOST_CHOICES).map(|i| format!("c{i}")).collect();
        assert_eq!(
            refused(&Answer::new("q1", many.iter().map(String::as_str))),
            at("choices", "choices", "too_many")
        );
    }

    /// Every refusal the crate's own cases make — a version's, at each of
    /// its bounds, and each of its parts checked alone — and one of each
    /// other value validated here: none is filed under the fallback.
    #[test]
    fn every_part_a_check_names_starts_with_a_field_known_here() {
        use crate::limits::{LONGEST_FEATURE, LONGEST_FINGERPRINT, LONGEST_SEARCH, MOST_LISTED};
        use crate::{Feature, Search};

        assert!(FIELDS.is_sorted());
        let mut refusals: Vec<Invalid> = Vec::new();
        for (_, content) in crate::contract_tests::verdict_cases() {
            refusals.extend(content.check().err());
            refusals.extend(content.publish_faults());
            for item in &content.syllabus {
                refusals.extend(item.check().err());
                match item {
                    Item::Lesson(lesson) => refusals.extend(lesson.check().err()),
                    Item::Section(section) => refusals.extend(section.check().err()),
                    Item::Quiz(quiz) => {
                        refusals.extend(quiz.check().err());
                        refusals.extend(quiz.questions.iter().filter_map(|q| q.check().err()));
                    }
                }
            }
        }
        let long = "x".repeat(LONGEST_FEATURE.max(LONGEST_FINGERPRINT).max(LONGEST_SEARCH) + 1);
        refusals.extend(
            [
                Feature::new("", "Orders", "c41a"),
                Feature::new(long.as_str(), "Orders", "c41a"),
                Feature::new("orders", " ", "c41a"),
                Feature::new("orders", "Orders", ""),
                Feature::new("orders", "Orders", long.as_str()),
            ]
            .iter()
            .map(|feature| feature.check("").unwrap_err()),
        );
        refusals.extend(
            [
                Search::new(long.as_str()),
                Search::new("a\0b"),
                Search::new("").page(0, 0),
                Search::new("").page(0, MOST_LISTED + 1),
            ]
            .iter()
            .map(|search| search.check().unwrap_err()),
        );
        let many: Vec<String> = (0..=MOST_CHOICES).map(|i| format!("c{i}")).collect();
        refusals.extend(
            [
                Answer::new("Q 1", ["yes"]),
                Answer::new("q1", ["yes", ""]),
                Answer::new("q1", many.iter().map(String::as_str)),
            ]
            .iter()
            .map(|answer| shape(answer).unwrap_err()),
        );
        assert!(refusals.len() > 60, "{}", refusals.len());
        for refusal in &refusals {
            assert_ne!(field(refusal.part()), "part", "{}", refusal.part());
        }
        assert_eq!(field("elsewhere[0]"), "part");
    }
}
