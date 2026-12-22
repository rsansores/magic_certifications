//! Certification courses for the people who use your application, kept in
//! its own PostgreSQL database and served from its own handlers: a
//! syllabus of video lessons and quizzes, published version by version. The
//! views for Vue 3 are
//! [`magic_certifications_vue`](https://www.npmjs.com/package/magic_certifications_vue),
//! which has no look of its own.
//!
//! A [`Course`] is taught by its [`Version`]s. A version's [`Content`] is
//! its title, its [`Settings`] — the grade that certifies, the attempts a
//! quiz allows, how long a certificate is valid — and its syllabus, an
//! ordered list of [`Item`]s: [`Lesson`]s, each a video, and [`Quiz`]zes,
//! each a pool of [`Question`]s of which an attempt draws some. A version
//! is a draft until it is published, and never changes once it is, so
//! that whoever started it keeps exactly what they started; the next is
//! opened as a draft copied from it, and is published or discarded.
//!
//! What is written is checked first ([`Content::check`]), and a refusal
//! names the part of what was sent, a stable code and the reason
//! ([`Invalid`]), for a front end to show beside the part in its own
//! words. A draft is edited whole ([`courses::save`]) or part by part
//! ([`courses::edit`], with [`Content::add`], [`Content::set`],
//! [`Content::move_item`] and the like), and every reason it cannot be
//! published yet is listed ([`Content::publish_faults`]).
//!
//! The crate is a library: it serves nothing. Its tables are in the schema
//! `magic_certifications` of the application's database, installed by
//! [`schema::install`] or by the application's own migrations
//! ([`schema::migration`]); [`courses`] reads and writes them through a
//! connection the application hands it, inside its own transaction when it
//! wants to. A video is kept by the application's storage, which gives a
//! player an address to read it at ([`Videos`]).
//!
//! A lesson names the features of the application its video shows
//! ([`coverage`]): the application lists them ([`Feature`]), and the crate
//! answers how much of the list a version's videos cover and which videos
//! a change of the application left out of date ([`Coverage`]).
//!
//! ```no_run
//! use magic_certifications::{courses, schema, Choice, Content, Item, Lesson, Question, Quiz};
//!
//! # async fn run(pool: sqlx::PgPool) -> Result<(), magic_certifications::Error> {
//! schema::install(&pool).await?;
//! let mut conn = pool.acquire().await?;
//!
//! let content = Content::new("Using the app")
//!     .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")))
//!     .item(Item::Quiz(Quiz::new("basics", "The basics", 1).question(Question::new(
//!         "keeps",
//!         "What does the app keep?",
//!         [Choice::new("records", "Your records", true), Choice::new("nothing", "Nothing", false)],
//!     ))));
//! let draft = courses::create(&mut conn, &content).await?;
//! let published = courses::publish(&mut conn, draft.course, draft.number, None).await?;
//! assert!(published.is_published());
//! # Ok(())
//! # }
//! ```
//!
//! # Features
//!
//! - `utoipa`: `utoipa::ToSchema` for what an application's HTTP API takes
//!   and answers of the crate — [`Content`], [`Version`], [`Course`],
//!   [`VersionSummary`], [`Address`], [`Invalid`], a learner's
//!   [`Enrollment`], [`Progress`], [`Attempt`] and [`Coursework`], a
//!   [`Certificate`] and the registry's [`Listed`] and [`Verification`],
//!   a [`Feature`], a lesson's [`LessonFeatures`], a version's
//!   [`VersionLessons`] and its [`Coverage`], a [`CertificatePage`], a
//!   [`Search`] (also `utoipa::IntoParams`, for a query), and every type
//!   they hold — each schema named `Certification…`, every text, number and
//!   list bounded as the crate checks it ([`limits`]).
//! - `validator`: `validator::Validate` for what an application's HTTP API
//!   is sent of the crate's — a [`Content`], an [`Item`], a [`Lesson`], a
//!   [`Quiz`], a [`Section`], a [`Question`], an [`Answer`], a [`Feature`],
//!   a [`Search`] — each validated by the check the crate itself makes, so
//!   that an extractor refuses what the crate would: one error, whose code
//!   is the refusal's ([`InvalidCode::as_str`]) and whose parameter `part`
//!   is its part.
//! - `testkit`: fixtures for an application's own tests — a course
//!   published, a learner enrolled, a quiz taken, a certificate claimed —
//!   made through the crate's functions, so that no test writes to the
//!   crate's tables. For dev-dependencies only.
//!
//! # Days and moments
//!
//! The crate takes and answers [`time`]'s: a day is a [`time::Date`], in
//! JSON `2026-12-15`, and a moment a [`time::OffsetDateTime`], in JSON
//! RFC 3339 — what `chrono` and `jiff` read and write too, so an
//! application that keeps its own in another crate serves the crate's
//! types as they are. Where it calls the crate with a day of its own, it
//! converts by the calendar, which every such crate gives:
//! `time::Date::from_ordinal_date(day.year(), day.ordinal())`, and
//! `time::OffsetDateTime::from_unix_timestamp_nanos` for a moment. The
//! crate has no feature for it: it would hold nothing but those two lines.
//!
//! # Public dependencies
//!
//! - [`sqlx`] 0.8: the connection courses are read and written through, the
//!   pool the schema is installed through, and the database error
//!   ([`Error::Database`]).
//! - [`time`] 0.3: every moment, an `OffsetDateTime`, in JSON as RFC 3339;
//!   every day, a `Date`, in JSON as `2026-12-15`.
//! - [`async_trait`] 0.1: [`Videos`] is `#[async_trait]`, so that it is held
//!   as `dyn`; an application implements it with it too.
//! - [`utoipa`](https://docs.rs/utoipa) 5, with `utoipa`: the schemas.
//! - [`validator`](https://docs.rs/validator) 0.20, with `validator`: the
//!   trait an application's extractor validates by.

#![deny(missing_docs)]

mod certificate;
pub mod certificates;
mod check;
pub mod courses;
pub mod coverage;
mod edit;
pub mod enrollments;
mod error;
mod feature;
pub mod grading;
mod learning;
pub mod limits;
mod model;
pub mod registry;
pub mod schema;
#[cfg(feature = "testkit")]
pub mod testkit;
#[cfg(feature = "validator")]
mod validate;
mod videos;

#[cfg(test)]
mod contract_tests;
#[cfg(all(test, feature = "utoipa"))]
mod openapi_tests;

pub use certificate::{
    expiry, Certificate, CertificateId, CertificateNumber, CertificatePage, Listed, Listing,
    Search, Validity, Verification,
};
pub use check::{Invalid, InvalidCode};
pub use error::Error;
pub use feature::{
    Coverage, Covered, Feature, LessonFeatures, Link, LinkedFeature, Situation, Stale,
    VersionLessons,
};
pub use grading::{Grade, Score, Status};
pub use learning::{
    Answer, AskedChoice, AskedQuestion, Attempt, AttemptId, ChoiceKey, Coursework, Enrollment,
    EnrollmentId, Marked, Outcome, Progress, QuizOutline, QuizProgress, Random, Step,
};
pub use model::{
    Choice, Content, Course, CourseId, Item, Lesson, Question, Quiz, Section, Settings, Version,
    VersionSummary,
};
pub use videos::{address, Address, Lessons, Videos};

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
