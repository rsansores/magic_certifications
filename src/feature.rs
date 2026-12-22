//! The features of an application its lessons cover: what the application
//! lists of itself, what a lesson keeps of each it covers, and how much of
//! the list a version's videos cover — worked out with no database.

use crate::check::{text, under, Invalid, InvalidCode};
use crate::limits::{LONGEST_FEATURE, LONGEST_FINGERPRINT, LONGEST_TITLE, MOST_FEATURES};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// A feature of the application, as the application lists it: a key that
/// names it for good, a title, and a fingerprint that changes whenever
/// what the feature does changes. What a feature is, the crate does not
/// know: a file of the application's specification, a screen, a page of
/// its manual.
///
/// ```
/// use magic_certifications::Feature;
///
/// let feature = Feature::new("orders/create", "Create an order", "3f2a91");
/// assert_eq!(feature.check("features[0]"), Ok(()));
/// assert!(Feature::new("orders/create", "Create an order", " ").check("features[0]").is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationFeature,
        description = "A feature of the application, as the application lists it: a key that names it for good, a title, and a fingerprint that changes whenever what the feature does changes."
    )
)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Feature {
    /// Its key, unique in the application's list, which never changes.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 1_024))]
    pub key: String,
    /// Its title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// What it does, as a fingerprint: another whenever that changes.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub fingerprint: String,
}

impl Feature {
    /// The feature `key`, titled `title`, whose fingerprint is
    /// `fingerprint`.
    pub fn new(
        key: impl Into<String>,
        title: impl Into<String>,
        fingerprint: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            fingerprint: fingerprint.into(),
        }
    }

    /// Whether it can be read, as the part `at`: its key, title and
    /// fingerprint not blank, within their bounds, with no U+0000.
    ///
    /// # Errors
    ///
    /// The first of its parts that cannot, at `{at}.key`, `{at}.title` or
    /// `{at}.fingerprint` — `key`, `title` or `fingerprint` when `at` is
    /// empty — and why.
    pub fn check(&self, at: &str) -> Result<(), Invalid> {
        text(&under(at, "key"), &self.key, LONGEST_FEATURE, true)?;
        text(&under(at, "title"), &self.title, LONGEST_TITLE, true)?;
        text(
            &under(at, "fingerprint"),
            &self.fingerprint,
            LONGEST_FINGERPRINT,
            true,
        )
    }
}

/// Whether `features`, at `at`, can be read: [`MOST_FEATURES`] at most,
/// each [checked](Feature::check), no key twice.
pub(crate) fn check_list(at: &str, features: &[Feature]) -> Result<(), Invalid> {
    if features.len() > MOST_FEATURES {
        return Err(Invalid::new(
            at,
            InvalidCode::TooMany,
            format!(
                "holds {}, and holds {MOST_FEATURES} at most",
                features.len()
            ),
        ));
    }
    let mut keys = HashSet::new();
    for (i, feature) in features.iter().enumerate() {
        let at = format!("{at}[{i}]");
        feature.check(&at)?;
        if !keys.insert(feature.key.as_str()) {
            return Err(Invalid::new(
                format!("{at}.key"),
                InvalidCode::DuplicateKey,
                "is another feature's of the list",
            ));
        }
    }
    Ok(())
}

/// The schemas of a lesson's key and a feature's, in a list: a text
/// bounded, and of the form of a key for a lesson's, which a list of
/// strings cannot say.
#[cfg(feature = "utoipa")]
pub(crate) mod keys {
    use crate::limits::{LONGEST_FEATURE, LONGEST_KEY};
    use std::borrow::Cow;
    use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
    use utoipa::openapi::RefOr;
    use utoipa::{PartialSchema, ToSchema};

    pub(crate) struct LessonKey;

    impl PartialSchema for LessonKey {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(Type::String)
                .description(Some("The key of a lesson of a syllabus."))
                .min_length(Some(1))
                .max_length(Some(LONGEST_KEY))
                .pattern(Some("^[a-z0-9][a-z0-9_-]*$"))
                .into()
        }
    }

    impl ToSchema for LessonKey {
        fn name() -> Cow<'static, str> {
            "CertificationLessonKey".into()
        }
    }

    pub(super) struct FeatureKey;

    impl PartialSchema for FeatureKey {
        fn schema() -> RefOr<Schema> {
            ObjectBuilder::new()
                .schema_type(Type::String)
                .description(Some(
                    "The key of a feature of the application, as it lists it.",
                ))
                .min_length(Some(1))
                .max_length(Some(LONGEST_FEATURE))
                .into()
        }
    }

    impl ToSchema for FeatureKey {
        fn name() -> Cow<'static, str> {
            "CertificationFeatureKey".into()
        }
    }
}

/// A feature a lesson covers, with its fingerprint as it was when the
/// lesson was linked to it, or when its video was last confirmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationLink,
        description = "A feature a lesson covers: its key, and its fingerprint and its title as they were when the lesson was linked to it or its video was last confirmed."
    )
)]
#[non_exhaustive]
pub struct Link {
    /// The feature's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 1_024))]
    pub feature: String,
    /// Its fingerprint, as it was when the lesson was linked to it or its
    /// video was last confirmed.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub fingerprint: String,
    /// Its title, as it was then: what it is still called once the
    /// application no longer lists it. Empty for a link made before titles
    /// were kept, until the lesson is linked or confirmed again.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    pub title: String,
}

/// Whether a feature a lesson covers is still what its video shows, by
/// the application's list of now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationSituation,
        description = "Whether a feature a lesson covers is still what its video shows: unchanged (the application lists it with the fingerprint the lesson keeps), changed (it lists it with another) or gone (it no longer lists it)."
    )
)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Situation {
    /// The application lists it with the fingerprint the lesson keeps.
    Unchanged,
    /// The application lists it with another fingerprint: what it does
    /// changed since the lesson was linked to it or its video confirmed.
    Changed,
    /// The application no longer lists it.
    Gone,
}

/// A feature a lesson covers, as it is now: its title, and whether it is
/// still what the lesson's video shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationLinkedFeature,
        description = "A feature a lesson covers, as it is now: its key, its title, and whether it is unchanged, changed or gone from the application's list."
    )
)]
#[non_exhaustive]
pub struct LinkedFeature {
    /// The feature's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 1_024))]
    pub feature: String,
    /// Its title: as the application lists it now, or, once it no longer
    /// does, as the link kept it — empty when the link kept none.
    #[cfg_attr(feature = "utoipa", schema(max_length = 255))]
    pub title: String,
    /// Whether it is still what the lesson's video shows.
    pub situation: Situation,
}

/// A lesson of a version, and the features it covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationLessonFeatures,
        description = "A lesson of a version and the features of the application it covers, ordered by key, each with its fingerprint as it was when the lesson was linked to it or its video was last confirmed."
    )
)]
#[non_exhaustive]
pub struct LessonFeatures {
    /// The lesson's key.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub lesson: String,
    /// The lesson's title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The features it covers, ordered by key.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10_000))]
    pub features: Vec<Link>,
}

impl LessonFeatures {
    /// Each feature the lesson covers as it is by `features`, the
    /// application's list of now, in the lesson's order: unchanged ones
    /// too, which [`Coverage::stale`] leaves out, and one that left the
    /// list under the title its link kept. A key the list holds twice is
    /// read as it is first.
    ///
    /// ```
    /// use magic_certifications::{Feature, LessonFeatures, Situation};
    ///
    /// # fn read(lesson: LessonFeatures) {
    /// let now = [Feature::new("orders/create", "Create an order", "c41a")];
    /// for linked in lesson.situations(&now) {
    ///     if linked.situation != Situation::Unchanged {
    ///         println!("{} may no longer be what the video shows", linked.title);
    ///     }
    /// }
    /// # }
    /// ```
    #[must_use]
    pub fn situations(&self, features: &[Feature]) -> Vec<LinkedFeature> {
        let mut listed: HashMap<&str, &Feature> = HashMap::new();
        for feature in features {
            listed.entry(&feature.key).or_insert(feature);
        }
        self.features
            .iter()
            .map(|link| {
                let (title, situation) = match listed.get(link.feature.as_str()) {
                    None => (&link.title, Situation::Gone),
                    Some(now) if now.fingerprint == link.fingerprint => {
                        (&now.title, Situation::Unchanged)
                    }
                    Some(now) => (&now.title, Situation::Changed),
                };
                LinkedFeature {
                    feature: link.feature.clone(),
                    title: title.clone(),
                    situation,
                }
            })
            .collect()
    }
}

/// A version of a course and its lessons, each with the features it covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationVersionLessons,
        description = "A version of a course by its number, and its lessons in the order of its syllabus, each with the features of the application it covers."
    )
)]
#[non_exhaustive]
pub struct VersionLessons {
    /// The version's number.
    #[cfg_attr(feature = "utoipa", schema(minimum = 1))]
    pub number: i32,
    /// Its lessons, in the order of its syllabus.
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub lessons: Vec<LessonFeatures>,
}

/// A feature of the application's list that a lesson covers, at least.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCovered,
        description = "A feature of the application that at least one lesson of the version covers, and the lessons that do, in the order of the syllabus."
    )
)]
#[non_exhaustive]
pub struct Covered {
    /// The feature's key.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 1_024))]
    pub key: String,
    /// The feature's title, as the application lists it.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The keys of the lessons that cover it, in the order of the
    /// syllabus.
    #[cfg_attr(
        feature = "utoipa",
        schema(value_type = Vec<keys::LessonKey>, min_items = 1, max_items = 200)
    )]
    pub lessons: Vec<String>,
}

/// A lesson whose video may no longer show what the application does: a
/// feature it covers changed since, or left the application's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationStale,
        description = "A lesson whose video may no longer show what the application does: features it covers that changed since it was linked to them or confirmed, and features that left the application's list."
    )
)]
#[non_exhaustive]
pub struct Stale {
    /// The lesson's key.
    #[cfg_attr(
        feature = "utoipa",
        schema(min_length = 1, max_length = 64, pattern = "^[a-z0-9][a-z0-9_-]*$")
    )]
    pub lesson: String,
    /// The lesson's title.
    #[cfg_attr(feature = "utoipa", schema(min_length = 1, max_length = 255))]
    pub title: String,
    /// The features it covers whose fingerprint changed, as the
    /// application lists them now, in the order of the lesson's.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10_000))]
    pub changed: Vec<Feature>,
    /// The keys of the features it covers that the application no longer
    /// lists, in the order of the lesson's.
    #[cfg_attr(
        feature = "utoipa",
        schema(value_type = Vec<keys::FeatureKey>, max_items = 10_000)
    )]
    pub gone: Vec<String>,
}

/// How much of the application's features a version's videos cover, and
/// which of its lessons are stale.
///
/// ```
/// use magic_certifications::{Coverage, Feature, LessonFeatures};
///
/// let features = [
///     Feature::new("orders/create", "Create an order", "a1"),
///     Feature::new("orders/cancel", "Cancel an order", "b1"),
/// ];
/// let coverage = Coverage::of(&[], &features);
/// assert_eq!((coverage.covered.len(), coverage.uncovered.len()), (0, 2));
/// assert_eq!(coverage.share, Some(0.0));
/// assert_eq!(Coverage::of(&[], &[]).share, None);
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(
    feature = "utoipa",
    derive(utoipa::ToSchema),
    schema(
        as = CertificationCoverage,
        description = "How much of the application's features a version's videos cover: the features at least one lesson covers, those none does, the share covered, and the lessons whose video may no longer show what the application does."
    )
)]
#[non_exhaustive]
pub struct Coverage {
    /// The features of the application's list that a lesson covers, in the
    /// list's order.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10_000))]
    pub covered: Vec<Covered>,
    /// The features of the application's list that no lesson covers, in
    /// the list's order.
    #[cfg_attr(feature = "utoipa", schema(max_items = 10_000))]
    pub uncovered: Vec<Feature>,
    /// The features covered over the features listed, from 0 to 100 with
    /// one decimal, halves away from zero; none when the list has none.
    #[cfg_attr(test, ts(type = "number | null"))]
    #[cfg_attr(feature = "utoipa", schema(minimum = 0, maximum = 100))]
    pub share: Option<f64>,
    /// The lessons whose video may no longer show what the application
    /// does, in the order of the syllabus.
    #[cfg_attr(feature = "utoipa", schema(max_items = 200))]
    pub stale: Vec<Stale>,
}

impl Coverage {
    /// The coverage of `features`, the application's list, by `lessons`,
    /// those of a version in the order of its syllabus. A feature counts as
    /// covered when a lesson covers it, stale or not; a key the list holds
    /// twice counts once, as it is first.
    #[must_use]
    pub fn of(lessons: &[LessonFeatures], features: &[Feature]) -> Self {
        let mut listed: HashMap<&str, &Feature> = HashMap::new();
        let mut list = Vec::new();
        for feature in features {
            if !listed.contains_key(feature.key.as_str()) {
                listed.insert(&feature.key, feature);
                list.push(feature);
            }
        }
        let mut covering: HashMap<&str, Vec<String>> = HashMap::new();
        let mut stale = Vec::new();
        for lesson in lessons {
            let (mut changed, mut gone) = (Vec::new(), Vec::new());
            for link in &lesson.features {
                match listed.get(link.feature.as_str()) {
                    None => gone.push(link.feature.clone()),
                    Some(feature) => {
                        let covers = covering.entry(&feature.key).or_default();
                        if covers.last() != Some(&lesson.lesson) {
                            covers.push(lesson.lesson.clone());
                        }
                        if feature.fingerprint != link.fingerprint {
                            changed.push((*feature).clone());
                        }
                    }
                }
            }
            if !changed.is_empty() || !gone.is_empty() {
                stale.push(Stale {
                    lesson: lesson.lesson.clone(),
                    title: lesson.title.clone(),
                    changed,
                    gone,
                });
            }
        }
        let (mut covered, mut uncovered) = (Vec::new(), Vec::new());
        for feature in &list {
            match covering.remove(feature.key.as_str()) {
                Some(lessons) => covered.push(Covered {
                    key: feature.key.clone(),
                    title: feature.title.clone(),
                    lessons,
                }),
                None => uncovered.push((*feature).clone()),
            }
        }
        let share = share(covered.len(), list.len());
        Self {
            covered,
            uncovered,
            share,
            stale,
        }
    }
}

/// `covered` over `listed`, from 0 to 100 with one decimal, halves away
/// from zero; none when `listed` is 0.
fn share(covered: usize, listed: usize) -> Option<f64> {
    if listed == 0 {
        return None;
    }
    let exact = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let percent = 1000.0 * exact(covered) / exact(listed);
    Some(percent.round() / 10.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(feature: &str, fingerprint: &str) -> Link {
        Link {
            feature: feature.into(),
            fingerprint: fingerprint.into(),
            title: format!("{feature}, as linked"),
        }
    }

    fn lesson(key: &str, links: &[(&str, &str)]) -> LessonFeatures {
        LessonFeatures {
            lesson: key.into(),
            title: key.to_uppercase(),
            features: links.iter().map(|(f, p)| link(f, p)).collect(),
        }
    }

    fn features() -> Vec<Feature> {
        vec![
            Feature::new("a", "A", "a1"),
            Feature::new("b", "B", "b1"),
            Feature::new("c", "C", "c1"),
        ]
    }

    #[test]
    fn a_feature_is_covered_by_the_lessons_that_link_it() {
        let lessons = [
            lesson("intro", &[("a", "a1")]),
            lesson("orders", &[("a", "a1"), ("c", "c1")]),
        ];
        let coverage = Coverage::of(&lessons, &features());
        assert_eq!(
            coverage.covered,
            [
                Covered {
                    key: "a".into(),
                    title: "A".into(),
                    lessons: vec!["intro".into(), "orders".into()],
                },
                Covered {
                    key: "c".into(),
                    title: "C".into(),
                    lessons: vec!["orders".into()],
                },
            ]
        );
        assert_eq!(coverage.uncovered, [Feature::new("b", "B", "b1")]);
        assert_eq!(coverage.share, Some(66.7));
        assert!(coverage.stale.is_empty());
    }

    #[test]
    fn the_share_is_none_of_an_empty_list_and_zero_of_none_covered() {
        let lessons = [lesson("intro", &[("a", "a1")])];
        let empty = Coverage::of(&lessons, &[]);
        assert_eq!(empty.share, None);
        assert!(empty.covered.is_empty() && empty.uncovered.is_empty());
        assert_eq!(Coverage::of(&[], &features()).share, Some(0.0));
        let all = [lesson("all", &[("a", "a1"), ("b", "b1"), ("c", "c1")])];
        assert_eq!(Coverage::of(&all, &features()).share, Some(100.0));
    }

    #[test]
    fn the_share_has_one_decimal_halves_away_from_zero() {
        assert_eq!(share(1, 3), Some(33.3));
        assert_eq!(share(2, 3), Some(66.7));
        // 1 of 8 is 12.5 exactly; 1 of 16, 6.25, shown as 6.3.
        assert_eq!(share(1, 8), Some(12.5));
        assert_eq!(share(1, 16), Some(6.3));
        assert_eq!(share(1999, 2000), Some(100.0));
        assert_eq!(share(0, 1), Some(0.0));
    }

    #[test]
    fn a_lesson_is_stale_when_a_feature_it_covers_changed_or_left() {
        let lessons = [
            lesson("fresh", &[("a", "a1")]),
            lesson("changed", &[("a", "a1"), ("b", "b0")]),
            lesson("gone", &[("c", "c1"), ("d", "d1")]),
        ];
        let coverage = Coverage::of(&lessons, &features());
        assert_eq!(
            coverage.stale,
            [
                Stale {
                    lesson: "changed".into(),
                    title: "CHANGED".into(),
                    changed: vec![Feature::new("b", "B", "b1")],
                    gone: vec![],
                },
                Stale {
                    lesson: "gone".into(),
                    title: "GONE".into(),
                    changed: vec![],
                    gone: vec!["d".into()],
                },
            ]
        );
        // A changed feature is still covered; one that left counts nowhere.
        assert_eq!(coverage.covered.len(), 3);
        assert_eq!(coverage.share, Some(100.0));
    }

    #[test]
    fn a_lesson_confirmed_at_the_new_fingerprint_is_no_longer_stale() {
        let stale = [lesson("orders", &[("b", "b0")])];
        assert_eq!(Coverage::of(&stale, &features()).stale.len(), 1);
        let confirmed = [lesson("orders", &[("b", "b1")])];
        assert!(Coverage::of(&confirmed, &features()).stale.is_empty());
    }

    #[test]
    fn a_key_listed_twice_counts_once_as_it_is_first() {
        let mut list = features();
        list.push(Feature::new("a", "Again", "a2"));
        let coverage = Coverage::of(&[lesson("intro", &[("a", "a1")])], &list);
        assert_eq!(coverage.covered[0].title, "A");
        assert!(coverage.stale.is_empty());
        assert_eq!(coverage.share, Some(33.3));
    }

    #[test]
    fn a_list_is_checked_feature_by_feature() {
        assert_eq!(check_list("features", &features()), Ok(()));
        let mut twice = features();
        twice.push(Feature::new("b", "B again", "b2"));
        let refused = check_list("features", &twice).unwrap_err();
        assert_eq!(
            (refused.part(), refused.code()),
            ("features[3].key", InvalidCode::DuplicateKey)
        );
        let cases = [
            (
                Feature::new("", "A", "a1"),
                "features[0].key",
                InvalidCode::Empty,
            ),
            (
                Feature::new("k".repeat(LONGEST_FEATURE + 1), "A", "a1"),
                "features[0].key",
                InvalidCode::TooLong,
            ),
            (
                Feature::new("a", " ", "a1"),
                "features[0].title",
                InvalidCode::Empty,
            ),
            (
                Feature::new("a", "t".repeat(LONGEST_TITLE + 1), "a1"),
                "features[0].title",
                InvalidCode::TooLong,
            ),
            (
                Feature::new("a", "A", "f".repeat(LONGEST_FINGERPRINT + 1)),
                "features[0].fingerprint",
                InvalidCode::TooLong,
            ),
            (
                Feature::new("a", "A", "a\0"),
                "features[0].fingerprint",
                InvalidCode::Character,
            ),
        ];
        for (feature, part, code) in cases {
            let refused = check_list("features", &[feature]).unwrap_err();
            assert_eq!((refused.part(), refused.code()), (part, code));
        }
        let at_the_bounds = Feature::new(
            "k".repeat(LONGEST_FEATURE),
            "t".repeat(LONGEST_TITLE),
            "f".repeat(LONGEST_FINGERPRINT),
        );
        assert_eq!(check_list("features", &[at_the_bounds]), Ok(()));
        let many: Vec<_> = (0..=MOST_FEATURES)
            .map(|i| Feature::new(i.to_string(), "T", "f"))
            .collect();
        let refused = check_list("features", &many).unwrap_err();
        assert_eq!(
            (refused.part(), refused.code()),
            ("features", InvalidCode::TooMany)
        );
        assert_eq!(check_list("features", &many[1..]), Ok(()));
    }
}
