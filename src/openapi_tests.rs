//! The schemas held to what an API's contract owes a stranger — every type
//! and property described, every text, number and list bounded, no
//! free-form object in what is sent, every `oneOf` discriminated — to the
//! crate's own bounds, and to what the crate reads: what it reads
//! validates, and what it refuses does not.

use crate::check::tests::content;
use crate::limits::*;
use crate::*;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use time::macros::datetime;
use utoipa::openapi::{RefOr, Schema};
use utoipa::ToSchema;

fn add<T: ToSchema>(schemas: &mut Vec<(String, RefOr<Schema>)>) {
    schemas.push((T::name().into_owned(), T::schema()));
    T::schemas(schemas);
}

/// Every schema of the crate, by name, and the names of those an editor
/// sends.
fn document() -> (Map<String, Value>, BTreeSet<String>) {
    let mut schemas = Vec::new();
    add::<Content>(&mut schemas);
    add::<Answer>(&mut schemas);
    add::<Feature>(&mut schemas);
    let sent = schemas.iter().map(|(name, _)| name.clone()).collect();
    add::<Course>(&mut schemas);
    add::<Version>(&mut schemas);
    add::<VersionSummary>(&mut schemas);
    add::<Address>(&mut schemas);
    add::<Invalid>(&mut schemas);
    add::<Enrollment>(&mut schemas);
    add::<Progress>(&mut schemas);
    add::<Attempt>(&mut schemas);
    add::<Coursework>(&mut schemas);
    add::<Certificate>(&mut schemas);
    add::<Listed>(&mut schemas);
    add::<Verification>(&mut schemas);
    add::<LessonFeatures>(&mut schemas);
    add::<LinkedFeature>(&mut schemas);
    add::<CertificatePage>(&mut schemas);
    add::<Search>(&mut schemas);
    add::<Grade>(&mut schemas);
    add::<grading::QuizStanding>(&mut schemas);
    add::<VersionLessons>(&mut schemas);
    add::<Coverage>(&mut schemas);
    let all = schemas
        .into_iter()
        .map(|(name, schema)| (name, serde_json::to_value(schema).unwrap()))
        .collect();
    (all, sent)
}

/// The JSON types `schema` says.
fn types(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// The schema a `$ref` names, and its name.
fn resolve<'a>(schemas: &'a Map<String, Value>, reference: &'a str) -> (&'a str, &'a Value) {
    let name = reference
        .strip_prefix("#/components/schemas/")
        .unwrap_or_else(|| panic!("{reference} is no schema of the document"));
    let schema = schemas
        .get(name)
        .unwrap_or_else(|| panic!("{name} is not in the document"));
    (name, schema)
}

/// The description of `schema`: its own, or, for a reference that may be
/// null, the one beside the reference, where the document says it.
fn described(schema: &Value) -> Option<&str> {
    schema["description"].as_str().or_else(|| {
        let alternatives = schema["oneOf"].as_array()?;
        match alternatives.as_slice() {
            [null, reference] if types(null) == ["null"] && reference["$ref"].is_string() => {
                reference["description"].as_str()
            }
            _ => None,
        }
    })
}

/// What is wrong with a description, for a reader of the document.
fn unfit(text: &str) -> Option<&'static str> {
    if text.trim().is_empty() {
        Some("is empty")
    } else if text.contains("::") || text.contains("](") {
        Some("names the code")
    } else if ["serde", "utoipa", "rustdoc", "crate"]
        .iter()
        .any(|w| text.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w))
    {
        Some("names the implementation")
    } else {
        None
    }
}

/// Everything `schema`, at `at`, owes a caller: described, its texts and
/// lists bounded, its integers from a least, every `oneOf` discriminated;
/// and, sent, no object open to properties it does not declare.
fn breaches(
    schemas: &Map<String, Value>,
    at: &str,
    schema: &Value,
    sent: bool,
    out: &mut Vec<String>,
) {
    if let Some(reference) = schema["$ref"].as_str() {
        resolve(schemas, reference);
        return;
    }
    if let Some(problem) = described(schema).map_or(Some("has none"), unfit) {
        out.push(format!("{at}: its description {problem}"));
    }
    if let Some(alternatives) = schema["oneOf"].as_array() {
        let nullable = alternatives.len() == 2
            && types(&alternatives[0]) == ["null"]
            && alternatives[1]["$ref"].is_string();
        if !nullable {
            discriminated(schemas, at, schema, alternatives, out);
        }
        return;
    }
    if let Some(properties) = schema["properties"].as_object() {
        for (name, property) in properties {
            let here = format!("{at}.{name}");
            if described(property).is_none() {
                out.push(format!("{here}: not described where it is used"));
            }
            breaches(schemas, &here, property, sent, out);
        }
    }
    if let Some(items) = schema.get("items") {
        if !items["$ref"].is_string() {
            breaches(schemas, &format!("{at}[]"), items, sent, out);
        }
    }
    let ty = types(schema);
    let has = |key: &str| schema.get(key).is_some();
    if ty.contains(&"string") && !(has("format") || has("enum") || has("maxLength")) {
        out.push(format!("{at}: a text with no maxLength"));
    }
    if ty.contains(&"integer") && schema["format"] != "int64" && !has("minimum") {
        out.push(format!("{at}: an integer with no minimum"));
    }
    if ty.contains(&"array") && !has("maxItems") {
        out.push(format!("{at}: a list with no maxItems"));
    }
    if sent
        && ty.contains(&"object")
        && !(has("properties") && schema["additionalProperties"] == json!(false))
    {
        out.push(format!("{at}: a free-form object"));
    }
}

/// Whether a union's alternatives are each a named schema, its tag's value
/// mapped to it, and that schema says that value of its tag and no other.
fn discriminated(
    schemas: &Map<String, Value>,
    at: &str,
    schema: &Value,
    alternatives: &[Value],
    out: &mut Vec<String>,
) {
    let tag = schema["discriminator"]["propertyName"].as_str();
    let mapping = schema["discriminator"]["mapping"].as_object();
    let (Some(tag), Some(mapping)) = (tag, mapping) else {
        return out.push(format!("{at}: a union with no discriminator"));
    };
    let refs: BTreeSet<&str> = alternatives
        .iter()
        .filter_map(|a| a["$ref"].as_str())
        .collect();
    let mapped: BTreeSet<&str> = mapping.values().filter_map(Value::as_str).collect();
    if refs.len() != alternatives.len() || refs != mapped {
        out.push(format!("{at}: its mapping is not its alternatives"));
    }
    for (value, reference) in mapping {
        let (name, alternative) = resolve(schemas, reference.as_str().unwrap_or_default());
        let required = alternative["required"]
            .as_array()
            .is_some_and(|r| r.contains(&json!(tag)));
        if alternative["properties"][tag]["enum"] != json!([value]) || !required {
            out.push(format!("{at}: {name} does not say `{tag}: {value}`"));
        }
    }
}

#[test]
fn every_schema_owes_a_stranger_its_contract() {
    let (schemas, sent) = document();
    assert_eq!(
        schemas.keys().collect::<Vec<_>>(),
        [
            "CertificationAnswer",
            "CertificationAskedChoice",
            "CertificationAskedQuestion",
            "CertificationAttempt",
            "CertificationAttemptId",
            "CertificationCertificate",
            "CertificationCertificateId",
            "CertificationCertificateNumber",
            "CertificationCertificatePage",
            "CertificationChoice",
            "CertificationChoiceKey",
            "CertificationContent",
            "CertificationCourse",
            "CertificationCourseId",
            "CertificationCoursework",
            "CertificationCoverage",
            "CertificationCovered",
            "CertificationEnrollment",
            "CertificationEnrollmentId",
            "CertificationFeature",
            "CertificationFeatureKey",
            "CertificationGrade",
            "CertificationInvalid",
            "CertificationInvalidCode",
            "CertificationItem",
            "CertificationLessonFeatures",
            "CertificationLessonItem",
            "CertificationLessonKey",
            "CertificationLessonStep",
            "CertificationLink",
            "CertificationLinkedFeature",
            "CertificationListed",
            "CertificationListing",
            "CertificationMarked",
            "CertificationOutcome",
            "CertificationProgress",
            "CertificationQuestion",
            "CertificationQuizItem",
            "CertificationQuizProgress",
            "CertificationQuizStanding",
            "CertificationQuizStep",
            "CertificationScore",
            "CertificationSearch",
            "CertificationSectionItem",
            "CertificationSectionStep",
            "CertificationSettings",
            "CertificationSituation",
            "CertificationStale",
            "CertificationStatus",
            "CertificationStep",
            "CertificationValidity",
            "CertificationVerification",
            "CertificationVersion",
            "CertificationVersionLessons",
            "CertificationVersionSummary",
            "CertificationVideoAddress",
        ]
    );
    let mut out = Vec::new();
    for (name, schema) in &schemas {
        breaches(&schemas, name, schema, sent.contains(name), &mut out);
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
    for name in [
        "CertificationContent",
        "CertificationSettings",
        "CertificationItem",
        "CertificationLessonItem",
        "CertificationQuizItem",
        "CertificationSectionItem",
        "CertificationQuestion",
        "CertificationChoice",
        "CertificationAnswer",
        "CertificationChoiceKey",
        "CertificationFeature",
    ] {
        assert!(sent.contains(name), "{name} is not among what is sent");
    }
}

/// Every bound of every property of the document, as `schema.property`,
/// the keyword and its value.
fn bounds(schemas: &Map<String, Value>) -> BTreeMap<(String, String), u64> {
    let mut found = BTreeMap::new();
    for (name, schema) in schemas {
        for (property, said) in schema["properties"].as_object().into_iter().flatten() {
            for (keyword, value) in said.as_object().into_iter().flatten() {
                if keyword.starts_with("min") || keyword.starts_with("max") {
                    let value = value
                        .as_u64()
                        .unwrap_or_else(|| panic!("{name}.{property}.{keyword}: {value}"));
                    found.insert((format!("{name}.{property}"), keyword.clone()), value);
                }
            }
        }
    }
    found
}

#[test]
fn the_schemas_bound_what_the_crate_bounds() {
    let (schemas, _) = document();
    let n = |n: usize| u64::try_from(n).unwrap();
    let text = |at: &'static str, least: u64, most: usize| {
        let mut said = vec![(at, "maxLength", n(most))];
        if least > 0 {
            said.push((at, "minLength", least));
        }
        said
    };
    let range = |at: &'static str, most: u64| [(at, "minimum", 1), (at, "maximum", most)];
    let key = |at| text(at, 1, LONGEST_KEY);
    let title = |at| text(at, 1, LONGEST_TITLE);
    let mut cases: Vec<(&str, &str, u64)> = Vec::new();
    cases.extend(title("CertificationContent.title"));
    cases.extend(text("CertificationContent.summary", 0, LONGEST_TEXT));
    cases.push(("CertificationContent.syllabus", "maxItems", n(MOST_ITEMS)));
    cases.extend(range("CertificationSettings.passing_grade", 100));
    cases.extend(range(
        "CertificationSettings.attempts",
        MOST_ATTEMPTS.into(),
    ));
    cases.extend(range(
        "CertificationSettings.valid_for_months",
        MOST_VALID_MONTHS.into(),
    ));
    cases.extend(key("CertificationLessonItem.key"));
    cases.extend(title("CertificationLessonItem.title"));
    cases.extend(text("CertificationLessonItem.description", 0, LONGEST_TEXT));
    cases.extend(text("CertificationLessonItem.video", 0, LONGEST_VIDEO));
    cases.push(("CertificationLessonItem.duration", "minimum", 0));
    cases.push((
        "CertificationLessonItem.duration",
        "maximum",
        LONGEST_DURATION.into(),
    ));
    cases.extend(key("CertificationSectionItem.key"));
    cases.extend(title("CertificationSectionItem.title"));
    cases.extend(key("CertificationQuizItem.key"));
    cases.extend(title("CertificationQuizItem.title"));
    cases.extend(text("CertificationQuizItem.description", 0, LONGEST_TEXT));
    cases.extend(range("CertificationQuizItem.draws", n(MOST_QUESTIONS)));
    cases.push((
        "CertificationQuizItem.questions",
        "maxItems",
        n(MOST_QUESTIONS),
    ));
    cases.extend(key("CertificationQuestion.key"));
    cases.extend(text("CertificationQuestion.text", 1, LONGEST_TEXT));
    cases.push((
        "CertificationQuestion.choices",
        "minItems",
        n(FEWEST_CHOICES),
    ));
    cases.push(("CertificationQuestion.choices", "maxItems", n(MOST_CHOICES)));
    cases.extend(key("CertificationChoice.key"));
    cases.extend(title("CertificationChoice.text"));
    cases.extend(text("CertificationCourse.title", 0, LONGEST_TITLE));
    cases.push(("CertificationCourse.published", "minimum", 1));
    cases.push(("CertificationCourse.draft", "minimum", 1));
    cases.push(("CertificationVersion.number", "minimum", 1));
    cases.push(("CertificationVersion.revision", "minimum", 1));
    cases.push(("CertificationVersionSummary.number", "minimum", 1));
    cases.extend(text("CertificationVersionSummary.title", 0, LONGEST_TITLE));
    cases.extend(text("CertificationVideoAddress.url", 0, LONGEST_ADDRESS));
    cases.extend(text("CertificationInvalid.part", 0, 255));
    cases.extend(text("CertificationInvalid.reason", 0, 1_024));
    let counted = |at: &'static str, most: u64| [(at, "minimum", 0), (at, "maximum", most)];
    let grade = |at| counted(at, 100);
    let attempts = |at| counted(at, MOST_ATTEMPTS.into());
    cases.extend(key("CertificationAnswer.question"));
    cases.push(("CertificationAnswer.choices", "maxItems", n(MOST_CHOICES)));
    cases.extend(text("CertificationEnrollment.learner", 1, LONGEST_LEARNER));
    cases.push(("CertificationEnrollment.version", "minimum", 1));
    cases.extend(grade("CertificationEnrollment.grade"));
    cases.extend(grade("CertificationProgress.grade"));
    cases.push(("CertificationProgress.quizzes", "maxItems", n(MOST_ITEMS)));
    cases.push(("CertificationProgress.seen", "maxItems", n(MOST_ITEMS)));
    for at in ["CertificationProgress.done", "CertificationProgress.steps"] {
        cases.push((at, "minimum", 0));
        cases.push((at, "maximum", n(MOST_ITEMS)));
    }
    cases.push(("CertificationAttempt.saved", "maxItems", n(MOST_QUESTIONS)));
    cases.push(("CertificationQuizStanding.attempts_left", "minimum", 0));
    cases.push((
        "CertificationQuizStanding.attempts_left",
        "maximum",
        MOST_ATTEMPTS.into(),
    ));
    cases.extend(key("CertificationQuizProgress.quiz"));
    cases.extend(title("CertificationQuizProgress.title"));
    cases.extend(attempts("CertificationQuizProgress.attempts"));
    cases.extend(attempts("CertificationQuizProgress.attempts_left"));
    cases.extend(title("CertificationCoursework.title"));
    cases.extend(text("CertificationCoursework.summary", 0, LONGEST_TEXT));
    cases.push((
        "CertificationCoursework.syllabus",
        "maxItems",
        n(MOST_ITEMS),
    ));
    cases.push(("CertificationCoursework.version", "minimum", 1));
    cases.extend(key("CertificationLessonStep.key"));
    cases.extend(title("CertificationLessonStep.title"));
    cases.extend(text("CertificationLessonStep.description", 0, LONGEST_TEXT));
    cases.extend(text("CertificationLessonStep.video", 0, LONGEST_VIDEO));
    cases.extend(counted(
        "CertificationLessonStep.duration",
        LONGEST_DURATION.into(),
    ));
    cases.extend(key("CertificationSectionStep.key"));
    cases.extend(title("CertificationSectionStep.title"));
    cases.extend(key("CertificationQuizStep.key"));
    cases.extend(title("CertificationQuizStep.title"));
    cases.extend(text("CertificationQuizStep.description", 0, LONGEST_TEXT));
    cases.extend(range("CertificationQuizStep.draws", n(MOST_QUESTIONS)));
    cases.extend(counted("CertificationScore.correct", n(MOST_QUESTIONS)));
    cases.extend(counted("CertificationScore.asked", n(MOST_QUESTIONS)));
    cases.extend(key("CertificationAttempt.quiz"));
    cases.push(("CertificationAttempt.version", "minimum", 1));
    cases.extend(range("CertificationAttempt.number", MOST_ATTEMPTS.into()));
    cases.push(("CertificationAttempt.questions", "minItems", 1));
    cases.push((
        "CertificationAttempt.questions",
        "maxItems",
        n(MOST_QUESTIONS),
    ));
    cases.extend(key("CertificationAskedQuestion.key"));
    cases.extend(text("CertificationAskedQuestion.text", 1, LONGEST_TEXT));
    cases.push((
        "CertificationAskedQuestion.choices",
        "minItems",
        n(FEWEST_CHOICES),
    ));
    cases.push((
        "CertificationAskedQuestion.choices",
        "maxItems",
        n(MOST_CHOICES),
    ));
    cases.extend(key("CertificationAskedChoice.key"));
    cases.extend(title("CertificationAskedChoice.text"));
    cases.push(("CertificationOutcome.answers", "minItems", 1));
    cases.push((
        "CertificationOutcome.answers",
        "maxItems",
        n(MOST_QUESTIONS),
    ));
    cases.extend(key("CertificationMarked.question"));
    cases.push(("CertificationMarked.choices", "maxItems", n(MOST_CHOICES)));
    cases.extend(text("CertificationCertificate.learner", 1, LONGEST_LEARNER));
    cases.extend(text("CertificationCertificate.holder", 1, LONGEST_HOLDER));
    cases.push(("CertificationCertificate.version", "minimum", 1));
    cases.extend(title("CertificationCertificate.title"));
    cases.extend(grade("CertificationCertificate.grade"));
    cases.extend(text(
        "CertificationCertificate.revocation",
        1,
        LONGEST_REASON,
    ));
    cases.extend(text("CertificationListing.holder", 1, LONGEST_HOLDER));
    cases.extend(title("CertificationListing.title"));
    cases.push((
        "CertificationListed.listings",
        "maxItems",
        MOST_LISTED.into(),
    ));
    cases.push(("CertificationListed.total", "minimum", 0));
    cases.push((
        "CertificationCertificatePage.certificates",
        "maxItems",
        MOST_LISTED.into(),
    ));
    cases.push(("CertificationCertificatePage.total", "minimum", 0));
    cases.extend(text("CertificationSearch.text", 0, LONGEST_SEARCH));
    cases.push(("CertificationSearch.offset", "minimum", 0));
    cases.extend(range("CertificationSearch.limit", MOST_LISTED.into()));
    cases.extend(title("CertificationVerification.title"));
    cases.extend(text("CertificationVerification.holder", 1, LONGEST_HOLDER));
    let feature = |at| text(at, 1, LONGEST_FEATURE);
    let fingerprint = |at| text(at, 1, LONGEST_FINGERPRINT);
    cases.extend(feature("CertificationFeature.key"));
    cases.extend(title("CertificationFeature.title"));
    cases.extend(fingerprint("CertificationFeature.fingerprint"));
    cases.extend(feature("CertificationLink.feature"));
    cases.extend(fingerprint("CertificationLink.fingerprint"));
    cases.extend(text("CertificationLink.title", 0, LONGEST_TITLE));
    cases.extend(text(
        "CertificationLinkedFeature.feature",
        1,
        LONGEST_FEATURE,
    ));
    cases.extend(text("CertificationLinkedFeature.title", 0, LONGEST_TITLE));
    cases.extend(key("CertificationLessonFeatures.lesson"));
    cases.extend(title("CertificationLessonFeatures.title"));
    cases.push((
        "CertificationLessonFeatures.features",
        "maxItems",
        n(MOST_FEATURES),
    ));
    cases.push(("CertificationVersionLessons.number", "minimum", 1));
    cases.push((
        "CertificationVersionLessons.lessons",
        "maxItems",
        n(MOST_ITEMS),
    ));
    cases.extend(feature("CertificationCovered.key"));
    cases.extend(title("CertificationCovered.title"));
    cases.push(("CertificationCovered.lessons", "minItems", 1));
    cases.push(("CertificationCovered.lessons", "maxItems", n(MOST_ITEMS)));
    cases.extend(key("CertificationStale.lesson"));
    cases.extend(title("CertificationStale.title"));
    cases.push(("CertificationStale.changed", "maxItems", n(MOST_FEATURES)));
    cases.push(("CertificationStale.gone", "maxItems", n(MOST_FEATURES)));
    cases.push((
        "CertificationCoverage.covered",
        "maxItems",
        n(MOST_FEATURES),
    ));
    cases.push((
        "CertificationCoverage.uncovered",
        "maxItems",
        n(MOST_FEATURES),
    ));
    cases.extend(grade("CertificationCoverage.share"));
    cases.push(("CertificationCoverage.stale", "maxItems", n(MOST_ITEMS)));
    let expected: BTreeMap<(String, String), u64> = cases
        .into_iter()
        .map(|(at, keyword, value)| ((at.to_owned(), keyword.to_owned()), value))
        .collect();
    // Every bound the document says is here, and is the crate's.
    assert_eq!(bounds(&schemas), expected);
}

#[test]
fn the_codes_are_every_code() {
    let listed = &document().0["CertificationInvalidCode"]["enum"];
    let codes: Vec<_> = InvalidCode::ALL
        .iter()
        .map(|c| serde_json::to_value(c).unwrap())
        .collect();
    assert_eq!(listed, &Value::Array(codes));
}

/// What is wrong with `value` as `schema` says, each at its path; and every
/// property of a named schema `value` has, in `seen`.
struct Validator<'a> {
    schemas: &'a Map<String, Value>,
    seen: BTreeSet<(String, String)>,
}

impl Validator<'_> {
    fn errors(&mut self, name: &str, value: &Value) -> Vec<String> {
        let mut out = Vec::new();
        let schema = self.schemas[name].clone();
        self.check(name, &schema, value, "", &mut out);
        out
    }

    fn check(
        &mut self,
        within: &str,
        schema: &Value,
        value: &Value,
        at: &str,
        out: &mut Vec<String>,
    ) {
        if let Some(reference) = schema["$ref"].as_str() {
            let (name, target) = resolve(self.schemas, reference);
            let target = target.clone();
            return self.check(name, &target, value, at, out);
        }
        if let Some(alternatives) = schema["oneOf"].as_array() {
            if let Some(tag) = schema["discriminator"]["propertyName"].as_str() {
                let chosen = value[tag]
                    .as_str()
                    .and_then(|v| schema["discriminator"]["mapping"][v].as_str());
                match chosen {
                    Some(reference) => {
                        let target = json!({ "$ref": reference });
                        self.check(within, &target, value, at, out);
                    }
                    None => out.push(format!("{at}: no alternative is tagged so")),
                }
            } else if !alternatives.iter().any(|a| {
                let mut none = Vec::new();
                self.check(within, a, value, at, &mut none);
                none.is_empty()
            }) {
                out.push(format!("{at}: none of the alternatives"));
            }
            return;
        }
        let ty = types(schema);
        let is = match value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        };
        if !ty.is_empty() && !ty.contains(&is) && !(is == "integer" && ty.contains(&"number")) {
            return out.push(format!("{at}: a {is}, not a {ty:?}"));
        }
        if let Some(values) = schema["enum"].as_array() {
            if !values.contains(value) {
                out.push(format!("{at}: {value} is none of {values:?}"));
            }
        }
        let number = |key: &str| schema[key].as_u64();
        match value {
            Value::String(text) => {
                let length = text.chars().count() as u64;
                if number("maxLength").is_some_and(|m| length > m)
                    || number("minLength").is_some_and(|m| length < m)
                {
                    out.push(format!("{at}: a text of {length} characters"));
                }
                if let Some(pattern) = schema["pattern"].as_str() {
                    if !Regex::new(pattern).unwrap().is_match(text) {
                        out.push(format!("{at}: `{text}` is not of the form {pattern}"));
                    }
                }
            }
            Value::Number(n) => {
                let n = n.as_f64().unwrap();
                if schema["minimum"].as_f64().is_some_and(|m| n < m)
                    || schema["maximum"].as_f64().is_some_and(|m| n > m)
                {
                    out.push(format!("{at}: {n} is out of range"));
                }
            }
            Value::Array(items) => {
                let length = items.len() as u64;
                if number("maxItems").is_some_and(|m| length > m)
                    || number("minItems").is_some_and(|m| length < m)
                {
                    out.push(format!("{at}: a list of {length}"));
                }
                if let Some(of) = schema.get("items") {
                    for (i, item) in items.iter().enumerate() {
                        self.check(within, of, item, &format!("{at}[{i}]"), out);
                    }
                }
            }
            Value::Object(map) => {
                for required in schema["required"].as_array().into_iter().flatten() {
                    if !map.contains_key(required.as_str().unwrap()) {
                        out.push(format!("{at}: lacks {required}"));
                    }
                }
                for (key, item) in map {
                    let here = format!("{at}.{key}");
                    match (
                        schema["properties"].get(key),
                        &schema["additionalProperties"],
                    ) {
                        (Some(property), _) => {
                            self.seen.insert((within.to_owned(), key.clone()));
                            self.check(within, property, item, &here, out);
                        }
                        (None, Value::Bool(false)) => out.push(format!("{here}: no such property")),
                        (None, _) => {}
                    }
                }
            }
            _ => {}
        }
    }
}

/// A version with every part a version has, and the least one: a title.
fn what_an_editor_sends() -> Vec<Value> {
    let every_part = content()
        .summary("What everyone who uses the app knows.")
        .settings(Settings::default().passing_grade(90).attempts(2))
        .item(Item::Quiz(
            Quiz::new("advanced", "Beyond the basics", 1)
                .description("For those who use the app every day.")
                .question(
                    Question::new(
                        "both",
                        "Which are true?",
                        [
                            Choice::new("a", "The first", true),
                            Choice::new("b", "The second", true),
                        ],
                    )
                    .multiple(),
                ),
        ));
    vec![
        serde_json::to_value(every_part).unwrap(),
        json!({"title": "Short"}),
        json!({"title": "Short", "settings": {}, "syllabus": [
            {"kind": "section", "key": "s", "title": "S"},
            {"kind": "lesson", "key": "a", "title": "A", "video": "a.mp4", "duration": 90},
            {"kind": "quiz", "key": "b", "title": "B", "draws": 1, "questions": [
                {"key": "q", "text": "Q?", "choices": [
                    {"key": "y", "text": "Yes", "correct": true}, {"key": "n", "text": "No"}
                ]}
            ]}
        ]}),
    ]
}

#[test]
fn what_the_crate_reads_is_what_the_schemas_say() {
    let (schemas, sent) = document();
    let mut validator = Validator {
        schemas: &schemas,
        seen: BTreeSet::new(),
    };
    for sent in what_an_editor_sends() {
        let read: Content = serde_json::from_value(sent.clone()).unwrap();
        assert_eq!(read.check(), Ok(()), "{sent}");
        assert_eq!(
            validator.errors("CertificationContent", &sent),
            Vec::<String>::new(),
            "{sent}"
        );
    }
    for sent in [
        json!({"question": "q1", "choices": ["yes"]}),
        json!({"question": "q2", "choices": []}),
    ] {
        let read: Answer = serde_json::from_value(sent.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), sent);
        assert_eq!(
            validator.errors("CertificationAnswer", &sent),
            Vec::<String>::new(),
            "{sent}"
        );
    }
    let feature =
        json!({"key": "orders/create.feature", "title": "Create an order", "fingerprint": "c41a"});
    let read: Feature = serde_json::from_value(feature.clone()).unwrap();
    assert_eq!(read.check("feature"), Ok(()));
    assert_eq!(serde_json::to_value(&read).unwrap(), feature);
    assert_eq!(
        validator.errors("CertificationFeature", &feature),
        Vec::<String>::new()
    );
    // Every property a schema sent declares is one the crate read.
    for name in &sent {
        for property in schemas[name]["properties"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|p| p.0)
        {
            assert!(
                validator.seen.contains(&(name.clone(), property.clone())),
                "{name}.{property} is in nothing the crate read"
            );
        }
    }
}

#[test]
fn what_the_crate_refuses_to_read_the_schemas_refuse() {
    let (schemas, _) = document();
    let mut validator = Validator {
        schemas: &schemas,
        seen: BTreeSet::new(),
    };
    let every_part = what_an_editor_sends().remove(0);
    let mut refused = Vec::new();
    // A field no type has, at each type an editor sends.
    for path in [
        "",
        "/settings",
        "/syllabus/0",
        "/syllabus/1",
        "/syllabus/1/questions/0",
        "/syllabus/1/questions/0/choices/0",
    ] {
        let mut sent = every_part.clone();
        sent.pointer_mut(path).unwrap()["misspelt"] = json!(true);
        refused.push(sent);
    }
    // A kind no step has, and a step with none.
    let mut sent = every_part.clone();
    sent["syllabus"][0]["kind"] = json!("video");
    refused.push(sent);
    let mut sent = every_part.clone();
    sent["syllabus"][0].as_object_mut().unwrap().remove("kind");
    refused.push(sent);
    for sent in refused {
        assert!(
            serde_json::from_value::<Content>(sent.clone()).is_err(),
            "{sent}"
        );
        assert_ne!(
            validator.errors("CertificationContent", &sent),
            Vec::<String>::new(),
            "{sent}"
        );
    }
    // An answer with a field it does not have, or with none of its choices.
    for sent in [
        json!({"question": "q1", "choices": ["yes"], "misspelt": true}),
        json!({"question": "q1"}),
        json!({"question": "q1", "choices": "yes"}),
    ] {
        assert!(
            serde_json::from_value::<Answer>(sent.clone()).is_err(),
            "{sent}"
        );
        assert_ne!(
            validator.errors("CertificationAnswer", &sent),
            Vec::<String>::new(),
            "{sent}"
        );
    }
    // A feature with a field it does not have, or with no fingerprint.
    for sent in [
        json!({"key": "a", "title": "A", "fingerprint": "1", "misspelt": true}),
        json!({"key": "a", "title": "A"}),
    ] {
        assert!(
            serde_json::from_value::<Feature>(sent.clone()).is_err(),
            "{sent}"
        );
        assert_ne!(
            validator.errors("CertificationFeature", &sent),
            Vec::<String>::new(),
            "{sent}"
        );
    }
}

#[test]
fn a_key_s_pattern_takes_what_the_crate_takes() {
    let (schemas, _) = document();
    let pattern = Regex::new(
        schemas["CertificationLessonItem"]["properties"]["key"]["pattern"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    for (name, property) in [
        ("CertificationQuizItem", "key"),
        ("CertificationQuestion", "key"),
        ("CertificationChoice", "key"),
        ("CertificationLessonFeatures", "lesson"),
        ("CertificationStale", "lesson"),
    ] {
        assert_eq!(
            schemas[name]["properties"][property]["pattern"].as_str(),
            Some(pattern.as_str())
        );
    }
    for key in [
        "a", "0", "a-b_c", "9z", "welcome", "A", "-a", "_a", "a b", "á", "a.b", "aB",
    ] {
        let lesson = Lesson::new(key, "Welcome", "videos/welcome.mp4");
        let taken = Content::new("Course")
            .item(Item::Lesson(lesson))
            .check()
            .is_ok();
        assert_eq!(pattern.is_match(key), taken, "{key}");
    }
}

#[test]
fn what_the_crate_answers_is_what_the_schemas_say() {
    let (schemas, _) = document();
    let mut validator = Validator {
        schemas: &schemas,
        seen: BTreeSet::new(),
    };
    let at = datetime!(2026-12-01 09:00 UTC);
    let version = Version {
        course: CourseId(1),
        number: 1,
        created_at: at,
        published_at: Some(at),
        revision: 1,
        content: content(),
    };
    let course = Course {
        id: CourseId(1),
        title: "Using the app".into(),
        published: Some(1),
        draft: None,
        created_at: at,
    };
    let summary = VersionSummary {
        number: 1,
        title: "Using the app".into(),
        created_at: at,
        published_at: None,
    };
    let answered = [
        (
            "CertificationCoursework",
            serde_json::to_value(Coursework::from(&version)).unwrap(),
        ),
        (
            "CertificationVersion",
            serde_json::to_value(version).unwrap(),
        ),
        ("CertificationCourse", serde_json::to_value(course).unwrap()),
        (
            "CertificationVersionSummary",
            serde_json::to_value(summary).unwrap(),
        ),
        (
            "CertificationVideoAddress",
            serde_json::to_value(Address::new("https://cdn.example.com/a.mp4", at)).unwrap(),
        ),
        (
            "CertificationInvalid",
            serde_json::to_value(Invalid::published()).unwrap(),
        ),
    ];
    let (progress, attempts) = crate::contract_tests::learning();
    let mut answered = answered.to_vec();
    answered.push((
        "CertificationProgress",
        serde_json::to_value(&progress).unwrap(),
    ));
    answered.push((
        "CertificationEnrollment",
        serde_json::to_value(&progress.enrollment).unwrap(),
    ));
    for attempt in attempts {
        answered.push((
            "CertificationAttempt",
            serde_json::to_value(attempt).unwrap(),
        ));
    }
    let (certificate, listed, verifications) = crate::contract_tests::certificates();
    let mut revoked = certificate.clone();
    revoked.revoked_at = Some(at);
    revoked.revocation = Some("Issued by mistake".into());
    for certificate in [certificate, revoked] {
        answered.push((
            "CertificationCertificate",
            serde_json::to_value(certificate).unwrap(),
        ));
    }
    answered.push(("CertificationListed", serde_json::to_value(listed).unwrap()));
    for verification in verifications {
        answered.push((
            "CertificationVerification",
            serde_json::to_value(verification).unwrap(),
        ));
    }
    let (_, lessons, coverage) = crate::contract_tests::coverage();
    // The second version with the lessons, the first with none.
    let versions = [
        VersionLessons {
            number: 2,
            lessons: lessons.clone(),
        },
        VersionLessons {
            number: 1,
            lessons: vec![],
        },
    ];
    for version in versions {
        answered.push((
            "CertificationVersionLessons",
            serde_json::to_value(version).unwrap(),
        ));
    }
    for lesson in lessons {
        answered.push((
            "CertificationLessonFeatures",
            serde_json::to_value(lesson).unwrap(),
        ));
    }
    answered.push((
        "CertificationCoverage",
        serde_json::to_value(&coverage).unwrap(),
    ));
    let mut empty = coverage;
    empty.share = None;
    answered.push((
        "CertificationCoverage",
        serde_json::to_value(empty).unwrap(),
    ));
    for (name, json) in answered {
        assert_eq!(
            validator.errors(name, &json),
            Vec::<String>::new(),
            "{json}"
        );
    }
}
