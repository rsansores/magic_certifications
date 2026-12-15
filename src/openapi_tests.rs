//! The schemas held to what an API's contract owes a stranger — every type
//! and property described, every text, number and list bounded, every
//! alternative told apart — and to the crate's own bounds.

use crate::limits::*;
use crate::*;
use serde_json::{Map, Value};
use utoipa::openapi::{RefOr, Schema};
use utoipa::ToSchema;

fn add<T: ToSchema>(schemas: &mut Vec<(String, RefOr<Schema>)>) {
    schemas.push((T::name().into_owned(), T::schema()));
    T::schemas(schemas);
}

/// Every schema of the crate, by name.
fn document() -> Map<String, Value> {
    let mut schemas = Vec::new();
    add::<Content>(&mut schemas);
    add::<Course>(&mut schemas);
    add::<Version>(&mut schemas);
    add::<VersionSummary>(&mut schemas);
    add::<Address>(&mut schemas);
    add::<Invalid>(&mut schemas);
    schemas
        .into_iter()
        .map(|(name, schema)| (name, serde_json::to_value(schema).unwrap()))
        .collect()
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

fn types(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// Everything `schema`, at `at`, owes a caller: described, its texts and
/// lists bounded, its integers from a least.
fn breaches(at: &str, schema: &Value, described: bool, out: &mut Vec<String>) {
    if described {
        if let Some(problem) = schema["description"]
            .as_str()
            .map_or(Some("has none"), unfit)
        {
            out.push(format!("{at}: its description {problem}"));
        }
    }
    if schema["$ref"].is_string() {
        return;
    }
    let types = types(schema);
    if types.contains(&"string")
        && schema["format"].is_null()
        && schema["enum"].is_null()
        && schema["maxLength"].as_u64().is_none()
    {
        out.push(format!("{at}: a text with no maxLength"));
    }
    if types.contains(&"integer") && schema["format"] != "int64" && schema["minimum"].is_null() {
        out.push(format!("{at}: an integer with no minimum"));
    }
    if types.contains(&"array") {
        if schema["maxItems"].as_u64().is_none() {
            out.push(format!("{at}: a list with no maxItems"));
        }
        breaches(&format!("{at}[]"), &schema["items"], false, out);
    }
    if let Some(properties) = schema["properties"].as_object() {
        for (name, property) in properties {
            breaches(&format!("{at}.{name}"), property, described, out);
        }
    }
    for (i, alternative) in schema["oneOf"].as_array().into_iter().flatten().enumerate() {
        let parts = alternative["allOf"].as_array().cloned().unwrap_or_default();
        let tagged = parts.iter().any(|p| {
            p["properties"]["kind"]["enum"]
                .as_array()
                .is_some_and(|e| e.len() == 1)
        });
        if !tagged {
            out.push(format!(
                "{at}.oneOf[{i}]: an alternative not told apart by its kind"
            ));
        }
        breaches(&format!("{at}.oneOf[{i}]"), alternative, described, out);
        for (j, part) in parts.iter().enumerate() {
            breaches(&format!("{at}.oneOf[{i}].allOf[{j}]"), part, false, out);
        }
    }
}

#[test]
fn every_schema_owes_a_stranger_its_contract() {
    let document = document();
    assert_eq!(
        document.len(),
        14,
        "{:?}",
        document.keys().collect::<Vec<_>>()
    );
    let mut out = Vec::new();
    for (name, schema) in &document {
        assert!(name.starts_with("Certification"), "{name}");
        breaches(name, schema, true, &mut out);
    }
    assert!(out.is_empty(), "{}", out.join("\n"));
}

#[test]
fn the_schemas_bound_what_the_crate_bounds() {
    let document = document();
    let bound = |schema: &str, path: &str, key: &str| -> u64 {
        let mut at = &document[schema];
        for part in path.split('.') {
            at = &at["properties"][part];
        }
        at[key]
            .as_u64()
            .unwrap_or_else(|| panic!("{schema}.{path} has no {key}"))
    };
    let usize = |n: usize| u64::try_from(n).unwrap();
    let cases: [(&str, &str, &str, u64); 18] = [
        (
            "CertificationContent",
            "title",
            "maxLength",
            usize(LONGEST_TITLE),
        ),
        (
            "CertificationContent",
            "summary",
            "maxLength",
            usize(LONGEST_TEXT),
        ),
        (
            "CertificationContent",
            "syllabus",
            "maxItems",
            usize(MOST_ITEMS),
        ),
        ("CertificationSettings", "passing_grade", "maximum", 100),
        (
            "CertificationSettings",
            "attempts",
            "maximum",
            MOST_ATTEMPTS.into(),
        ),
        (
            "CertificationSettings",
            "valid_for_months",
            "maximum",
            MOST_VALID_MONTHS.into(),
        ),
        (
            "CertificationLesson",
            "key",
            "maxLength",
            usize(LONGEST_KEY),
        ),
        (
            "CertificationLesson",
            "title",
            "maxLength",
            usize(LONGEST_TITLE),
        ),
        (
            "CertificationLesson",
            "description",
            "maxLength",
            usize(LONGEST_TEXT),
        ),
        (
            "CertificationLesson",
            "video",
            "maxLength",
            usize(LONGEST_VIDEO),
        ),
        ("CertificationQuiz", "key", "maxLength", usize(LONGEST_KEY)),
        (
            "CertificationQuiz",
            "draws",
            "maximum",
            usize(MOST_QUESTIONS),
        ),
        (
            "CertificationQuiz",
            "questions",
            "maxItems",
            usize(MOST_QUESTIONS),
        ),
        (
            "CertificationQuestion",
            "text",
            "maxLength",
            usize(LONGEST_TEXT),
        ),
        (
            "CertificationQuestion",
            "choices",
            "minItems",
            usize(FEWEST_CHOICES),
        ),
        (
            "CertificationQuestion",
            "choices",
            "maxItems",
            usize(MOST_CHOICES),
        ),
        (
            "CertificationChoice",
            "key",
            "maxLength",
            usize(LONGEST_KEY),
        ),
        (
            "CertificationChoice",
            "text",
            "maxLength",
            usize(LONGEST_TITLE),
        ),
    ];
    for (schema, path, key, value) in cases {
        assert_eq!(bound(schema, path, key), value, "{schema}.{path}.{key}");
    }
}

#[test]
fn the_codes_are_every_code() {
    let listed = &document()["CertificationInvalidCode"]["enum"];
    let codes: Vec<_> = InvalidCode::ALL
        .iter()
        .map(|c| serde_json::to_value(c).unwrap())
        .collect();
    assert_eq!(listed, &Value::Array(codes));
}
