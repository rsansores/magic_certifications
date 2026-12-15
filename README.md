# magic_certifications

[![crates.io](https://img.shields.io/crates/v/magic_certifications.svg)](https://crates.io/crates/magic_certifications)
[![docs.rs](https://docs.rs/magic_certifications/badge.svg)](https://docs.rs/magic_certifications)
[![npm](https://img.shields.io/npm/v/magic_certifications_vue.svg)](https://www.npmjs.com/package/magic_certifications_vue)

Certification courses for the people who use your app: a syllabus of video
lessons and quizzes, published version by version — kept in your own
PostgreSQL database, served from your own handlers, and read by a Vue
package without a look of its own
([`magic_certifications_vue`](vue/README.md)).

This first release is the course itself. Enrollment, attempts and the
grade, the certificate and its public registry, the Vue package's
composables and views, and the coverage of an application's features by
its lessons come in the releases after it ([CHANGELOG](CHANGELOG.md)).

## A course, version by version

A course is taught by its versions. A version holds a title, a summary, the
settings it is graded by, and a syllabus: lessons — each a video — and
quizzes — each a pool of questions, of which every attempt draws some at
random — in the order they are taken.

A version is a **draft** until it is **published**, and once it is, it never
changes: not by the crate, and not by anything else that writes to the
database, which refuses it too. A person who starts a course keeps the
version they started, whatever is published after it. The next version is
opened as a draft copied from the newest published, one draft at a time.

```rust
use magic_certifications::{Choice, Content, InvalidCode, Item, Lesson, Question, Quiz, Settings};

let content = Content::new("Using the app")
    .summary("What everyone who uses the app knows.")
    .settings(Settings { passing_grade: 80, attempts: 3, valid_for_months: 36 })
    .item(Item::Lesson(Lesson::new("welcome", "Welcome", "videos/welcome.mp4")))
    .item(Item::Quiz(
        Quiz::new("basics", "The basics", 1).question(Question::new(
            "keeps",
            "What does the app keep?",
            [Choice::new("records", "Your records", true), Choice::new("nothing", "Nothing", false)],
        )),
    ));
assert_eq!(content.check_publishable(), Ok(()));

// What cannot be written says where, and why, as a code.
let mut no_correct = content.clone();
if let Item::Quiz(quiz) = &mut no_correct.syllabus[1] {
    quiz.questions[0].choices[0].correct = false;
}
let refused = no_correct.check().unwrap_err();
assert_eq!(refused.part(), "syllabus[1].questions[0].choices");
assert_eq!(refused.code(), InvalidCode::NoCorrectChoice);
```

Every text, number and list is bounded ([`limits`](src/limits.rs)), every
key is lowercase letters, digits, `-` and `_` and unique in its list, every
question has a correct choice — one, unless it is multiple choice
(`Question::multiple`), answered right only by exactly its correct ones — and a quiz draws from 1 to as many questions
as its pool holds. A refusal is `{"part", "code", "reason"}`: a front end
shows its own words for the code beside the part. A version is published
only with at least one quiz.

The settings — the grade that certifies (80), the attempts a quiz allows
(3, the best counts), and the months a certificate is valid (36) — are the
version's, so that a version keeps the rules it was taken under.

## Your database, your handlers

The crate is a library: it serves nothing, and holds no pool of its own.
Its tables are in the schema `magic_certifications` of your database:

```rust,no_run
use magic_certifications::{courses, schema, Content};

# async fn run(pool: sqlx::PgPool) -> Result<(), magic_certifications::Error> {
// Or, from your own migrations, `schema::migration(n)` for each step.
schema::install(&pool).await?;

// Every function takes a connection — or your transaction, so that your
// own rows (who did it, when) are written beside the crate's, or not at all.
let mut tx = pool.begin().await?;
let draft = courses::create(&mut tx, &Content::new("Using the app")).await?;
// … the editor saves the draft as often as it likes …
let saved = courses::save(&mut tx, draft.course, draft.number, &Content::new("Using the app, 2027")).await?;
tx.commit().await?;

let mut conn = pool.acquire().await?;
let course = courses::course(&mut conn, saved.course).await?;
assert_eq!(course.draft, Some(1));
# Ok(())
# }
```

| A handler of yours                | calls                       | and answers                          |
| --------------------------------- | --------------------------- | ------------------------------------ |
| list the courses                  | `courses::courses`          | `Course[]`                           |
| create a course                   | `courses::create`           | `Version` (its draft, 1)             |
| read a course, its versions, one  | `courses::course`, `courses::versions`, `courses::version` | `Course`, `VersionSummary[]`, `Version` |
| save the draft                    | `courses::save`             | `Version`, or `Invalid` (422)        |
| publish the draft                 | `courses::publish`          | `Version`, or `Invalid` (409 / 422)  |
| open the next draft               | `courses::open_draft`       | `Version`, or `Invalid` (409)        |
| what a person starts now          | `courses::newest_published` | `Version`, or none                   |
| play a lesson                     | `address`                   | `Address`                            |

Who may do which is yours to decide, before you call.

With the `utoipa` feature, every type a handler takes and answers is a
`utoipa::ToSchema` named `Certification…`, described for a stranger, and
bounded as the crate checks it.

## Videos

A lesson's video is kept by your storage, and the crate keeps only the name
your storage gave it. A player gets an address to read it at, for a while,
from your storage:

```rust
use magic_certifications::{Address, Videos};
use time::{Duration, OffsetDateTime};

struct Bucket;

#[async_trait::async_trait]
impl Videos for Bucket {
    async fn address(&self, video: &str) -> Result<Address, Box<dyn std::error::Error + Send + Sync>> {
        // A signed address of your object storage, short-lived.
        let expires_at = OffsetDateTime::now_utc() + Duration::minutes(15);
        Ok(Address::new(format!("https://cdn.example.com/{video}?signature=…"), expires_at))
    }
}
```

`magic_certifications::address(&Bucket, &version, "welcome")` answers the
address of the video of the lesson `welcome`.

## Requirements

PostgreSQL 14 or later; Rust 1.88 or later. The crate names no industry and
no infrastructure: a course, a learner and a video are whatever your
application says they are.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Contributions are welcome: see [CONTRIBUTING](CONTRIBUTING.md).
