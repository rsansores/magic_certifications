# magic_certifications

[![crates.io](https://img.shields.io/crates/v/magic_certifications.svg)](https://crates.io/crates/magic_certifications)
[![docs.rs](https://docs.rs/magic_certifications/badge.svg)](https://docs.rs/magic_certifications)
[![npm](https://img.shields.io/npm/v/magic_certifications_vue.svg)](https://www.npmjs.com/package/magic_certifications_vue)

Certification courses for the people who use your app: a syllabus of video
lessons and quizzes, published version by version — kept in your own
PostgreSQL database, served from your own handlers, and read by a Vue
package without a look of its own
([`magic_certifications_vue`](vue/README.md)).

It holds the course itself, the learners who take it — their enrollment,
their attempts and their grade — the certificate they claim, with its
public registry, how much of your application's features the videos cover,
and the Vue package's composables and views for each screen
([CHANGELOG](CHANGELOG.md)).

**▶ [Demo](https://rsansores.github.io/magic_certifications/)** — every
view of the Vue package, over an invented course: a learner takes it and
claims the certificate, anyone reads the public registry, an editor writes
the next version and sees how much of the app its videos cover, all running
in your browser.

## A course, version by version

A course is taught by its versions. A version holds a title, a summary, the
settings it is graded by, and a syllabus: lessons — each a video, with
the seconds it lasts when you say them — and quizzes — each a pool of
questions, of which every attempt draws some at random — in the order they
are taken, under the headings of its sections (`Item::Section`) when it has
any.

A version is a **draft** until it is **published**, and once it is, it never
changes: not by the crate, and not by anything else that writes to the
database, which refuses it too. Publishing moves no one: a person who
started a course keeps the version they started until your application
moves those still in progress to the newest
([`enrollments::advance`](#learners-an-enrollment-attempts-and-the-grade)). The next version is
opened as a draft copied from the newest published, one draft at a time,
and a draft may be discarded instead: the next one opened takes its number
again, and a course whose only draft was discarded opens version 1 again,
with its content.

```rust
use magic_certifications::{Choice, Content, InvalidCode, Item, Lesson, Question, Quiz, Settings};

let content = Content::new("Using the app")
    .summary("What everyone who uses the app knows.")
    .settings(Settings::default().passing_grade(90).attempts(2))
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
(`Question::multiple`), answered right only by exactly its correct ones — and a quiz draws at least one question.
A refusal is `{"part", "code", "reason"}`: a front end
shows its own words for the code beside the part. A draft is written as it
is built — a lesson without its video yet, a quiz with fewer questions than
it draws — and a version is published only with at least one quiz, every
lesson with its video and every quiz with at least as many questions as it
draws (`Content::check_publishable`). `Content::publish_faults` lists every
one of those at once, each at its part, for an editor that shows what is
left before the draft can be published; `Invalid::within` reads a part
under a prefix (`syllabus[2].title` under `syllabus[2]` is `title`), and
`InvalidCode::as_str` is the code as its JSON spells it.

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

A draft is saved whole (`courses::save`), or **part by part**
(`courses::edit`): a lesson added, a quiz's settings changed, a question
moved, each named by its key, which never changes, and applied to the
draft as it is stored, so that two edits of different parts never
overwrite each other and none depends on a position that moved meanwhile.
`Content` makes each change — `add`, `set`, `remove`, `move_item`,
`move_section`, `add_question`, `set_question`, `move_question`,
`remove_question` — and keeps it only if the whole still checks: an
application gives each the handler it likes, and decides before it who may
make it.

Every write of a draft gives it the next **revision**
(`Version::revision`): a number that only grows, counted by the course, so
that a draft discarded and opened again under its number never takes one
it had. An editor that sends the revision it read is refused with `stale`
at `revision` when the draft was written since, rather than writing over
what it has not seen; one that sends none writes over it, as
`courses::save` does. `courses::publish` takes the revision too: a version
never changes once published, so what is published is the draft its
publisher read, or nothing. Counting a write updates the course's row, so
every write of a draft does: an application that runs these calls under
repeatable read or serializable sees a serialization failure, to retry,
where two writers of a course used to wait for each other; the crate's
functions are written for read committed.

```rust,no_run
use magic_certifications::{courses, CourseId, Error, Item, Lesson};

# async fn run(pool: sqlx::PgPool, course: CourseId, revision: i32) -> Result<(), Error> {
let mut conn = pool.acquire().await?;
let (draft, ()) = courses::edit(&mut conn, course, 1, Some(revision), |content| {
    content.add(Item::Lesson(Lesson::new("orders", "Orders", "")))?;
    content.move_item("orders", 0, None)
})
.await?;
assert_eq!(draft.revision, revision + 1);
# Ok(())
# }
```

The revision is the draft's, not a part's: an edit decided on an older
reading is refused whatever part was written since. An application that
would rather let two people work on different parts at once sends no
revision to the crate, and compares the part itself in the closure, which
runs on the draft as it is stored, under its lock — the editor sends the
part as it read it beside the part as it wants it:

```rust,no_run
use magic_certifications::{courses, CourseId, Error, Item};

/// Your handler's own error: the crate's, or the part changed since.
enum Refused {
    Crate(Error),
    Changed,
}
impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        Self::Crate(error)
    }
}

# async fn run(pool: sqlx::PgPool, course: CourseId, read: Item, wanted: Item) -> Result<(), Refused> {
let mut conn = pool.acquire().await.map_err(Error::from)?;
courses::edit(&mut conn, course, 1, None, |content| {
    // Someone changed this lesson since: theirs is kept. Another part
    // changed meanwhile is no reason to refuse.
    if content.syllabus.iter().find(|item| item.key() == read.key()) != Some(&read) {
        return Err(Refused::Changed);
    }
    Ok(content.set(wanted)?)
})
.await?;
# Ok(())
# }
```

| A handler of yours                | calls                       | and answers                          |
| --------------------------------- | --------------------------- | ------------------------------------ |
| list the courses                  | `courses::courses`          | `Course[]`                           |
| create a course                   | `courses::create`           | `Version` (its draft, 1)             |
| read a course, its versions, one  | `courses::course`, `courses::versions`, `courses::version` | `Course`, `VersionSummary[]`, `Version` |
| save the draft                    | `courses::save`             | `Version`, or `Invalid` (422)        |
| change a part of the draft        | `courses::edit`, with `Content::add`, `set`, `move_item`… | `Version`, or `Invalid` (409 `stale` / 422) |
| publish the draft                 | `courses::publish`          | `Version`, or `Invalid` (409, `stale` too / 422) |
| open the next draft               | `courses::open_draft`       | `Version`, or `Invalid` (409)        |
| discard the draft                 | `courses::discard`          | `Version` (as it was), or `Invalid` (409) |
| open version 1 again              | `courses::open_first`       | `Version`, or `Invalid` (409 / 422)  |
| what a person starts now          | `courses::newest_published` | `Version`, or none                   |
| play a lesson                     | `address`                   | `Address`, or `Invalid` (422)        |

Who may do which is yours to decide, before you call.

With the `utoipa` feature, every type a handler takes and answers is a
`utoipa::ToSchema` named `Certification…`, described for a stranger, and
bounded as the crate checks it. With the `validator` feature, what a
handler is sent — a `Content`, an `Item`, a `Lesson`, a `Quiz`, a
`Section`, a `Question`, an `Answer`, a `Feature`, a `Search` — is a
`validator::Validate`, validated by the very check the crate makes: an
extractor that validates refuses what the crate would, with the refusal's
code and, as the parameter `part`, its part.

A course editor **previews** its draft as a learner would take it, and
nothing is recorded: `Coursework::from(&version)` is what a learner reads
of it, `Quiz::draw` draws an attempt's questions from your source of
random numbers and `Quiz::grade` grades the answers to them, as
`enrollments::start` and `enrollments::submit` do, with no enrollment and
no database. The Vue package does the same from the draft it holds.

The crate takes and answers the days and moments of `time`. Their JSON —
`2026-12-15`, and RFC 3339 — is what `chrono` writes and reads too, so an
application on another crate serves these types as they are, and converts
a day of its own by the calendar where it calls:
`time::Date::from_ordinal_date(day.year(), day.ordinal())`.

## Learners: an enrollment, attempts and the grade

A learner — whoever your application says, by an identifier the crate does
not read — is **enrolled** in a course, in its newest version published.
They start an
**attempt** of a quiz once they accept the honor code: it draws the quiz's
number of questions from its pool at random, in random order — from a
source of random numbers you give it, so that a test fixes it — and stays
open, with the same questions, until it is submitted. A question is right
when exactly its correct choices were chosen; what the learner is shown
says which were wrong, never which choices are correct.

A quiz's grade is the best of its attempts; the **final grade** is the plain
average of the version's quizzes, a quiz never taken counting as 0. At the
grade that certifies the learner **claims** the certificate, and the grade
no longer moves. When that grade can no longer be reached — every quiz
with an attempt left counted at 100 — the enrollment has **failed**: its
lessons stay open, and it takes no more attempts. The grade is compared
unrounded and shown with one decimal: 79.96 is shown as 80.0, and does not
certify at 80.

```rust,no_run
use magic_certifications::{enrollments, Answer, CourseId, Status};

# async fn run(pool: sqlx::PgPool, course: CourseId) -> Result<(), magic_certifications::Error> {
let mut conn = pool.acquire().await?;
let enrolled = enrollments::enroll(&mut conn, course, "ana@example.com").await?;

// Your own source of random numbers: any `FnMut(usize) -> usize`.
let mut random = |bound: usize| bound / 2;
let attempt = enrollments::start(&mut conn, enrolled.id, "basics", true, &mut random).await?;
let answers: Vec<Answer> =
    attempt.questions.iter().map(|q| Answer::new(q.key.clone(), [q.choices[0].key.as_str()])).collect();
let graded = enrollments::submit(&mut conn, attempt.id, &answers).await?;
println!("{} of {}", graded.outcome.unwrap().score.correct, attempt.questions.len());

let progress = enrollments::progress(&mut conn, enrolled.id).await?;
if progress.status == Status::Claimable {
    let today = time::OffsetDateTime::now_utc().date();
    let certificate =
        magic_certifications::certificates::claim(&mut conn, enrolled.id, "Ana Pérez", today, &mut random).await?;
    println!("certificate {}", certificate.number);
}
# Ok(())
# }
```

| A handler of yours                | calls                           | and answers                         |
| --------------------------------- | ------------------------------- | ----------------------------------- |
| enroll a learner                  | `enrollments::enroll`           | `Enrollment`, or `Invalid` (409 / 422) |
| a learner's enrollments           | `enrollments::of_learner`       | `Enrollment[]`                      |
| where an enrollment stands        | `enrollments::progress`         | `Progress`                          |
| a lesson was opened               | `enrollments::see`              | nothing, or `Error::NoLesson`       |
| move those in progress to the newest version | `enrollments::advance` | `Enrollment[]`, those moved         |
| whom publishing a version would move | `enrollments::would_advance` | `Enrollment[]`, none moved         |
| the version it takes, its lessons | `enrollments::version`          | `Coursework`: no question, no answer |
| play one of its lessons          | `address`, given the `Coursework` | `Address`                          |
| start an attempt                  | `enrollments::start`            | `Attempt`, or `Invalid` (409 / 422) |
| read an attempt, or all of them   | `enrollments::attempt`, `enrollments::attempts` | `Attempt`, `Attempt[]` |
| keep the answers chosen so far    | `enrollments::save`             | `Attempt`, or `Invalid` (409 / 422) |
| submit an attempt                 | `enrollments::submit`           | `Attempt`, or `Invalid` (409 / 422) |
| claim the certificate             | `certificates::claim` ([below](#the-certificate-and-its-public-registry)) | `Certificate`, or `Invalid` (409 / 422) |

The grade is worked out with no database too, in
[`grading`](src/grading.rs), and by the Vue package alike.

An open attempt keeps the answers chosen so far when you save them
(`enrollments::save`): `Attempt::saved`, for a learner who closes the page
and comes back to the choices they had made. They are checked as a
submission's are, but need not answer every question; nothing is graded
until the attempt is submitted, which may send other answers.
`Attempt::check` is that check with no database, for an application that
checks before it writes.

A lesson a learner opened is **seen** (`enrollments::see`), once and for
good: `Progress::seen` lists them in the order of the syllabus, for a
syllabus that ticks them and offers the next. It is no part of the grade,
and no lesson has to be seen before a quiz is taken.

How far along a learner is — `Progress::done` of `Progress::steps`, and
`Progress::percent`, rounded down — counts the lessons seen and the quizzes
with an attempt submitted, over the lessons and quizzes of the version:
what a list of courses shows beside each. It is not the grade, and grades
nothing: every step done does not certify, and a learner certifies without
having seen a lesson.

An enrollment keeps the version it was enrolled in until you move it. When
you publish a version and want those still taking the course to take it,
call `enrollments::advance` — in the transaction that published, if they
are to change together; whoever enrolls meanwhile waits for it, and starts
in the newest:

```rust,no_run
use magic_certifications::{courses, enrollments, CourseId};

# async fn run(pool: sqlx::PgPool, course: CourseId, draft: i32) -> Result<(), magic_certifications::Error> {
let mut tx = pool.begin().await?;
courses::publish(&mut tx, course, draft, None).await?;
let moved = enrollments::advance(&mut tx, course).await?;
tx.commit().await?;
println!("{} enrollments now take the newest version", moved.len());
# Ok(())
# }
```

Before publishing, `enrollments::would_advance(conn, course, draft)` reads
who that would be — the enrollments in progress on a version older than
the one named — and moves no one, for a confirmation that says how many
learners a publication reaches.

Every enrollment that has not claimed its certificate nor failed moves to
the newest published version. What it did comes along, by key: the best of
a quiz the new version still has, under the same key, is still its best —
graded as the version the attempt was started in graded it, since those
were the questions asked — and its attempts still count against the new
version's allowance; a quiz the new version adds is not taken yet, and one
it drops no longer counts. A key names a quiz for good: bring a key back
and its quiz is back with the attempts it had, so a different quiz takes a
key of its own. An attempt left open is submitted against the
questions it drew, and counts for the same quiz. The lessons seen stay
seen where the new version keeps their keys. The final grade is the new
version's — the average of its quizzes, at its passing grade — so an
enrollment that could claim and had not may have a quiz left to take. A
claimed certificate and a failed enrollment are never moved.

## The certificate and its public registry

A learner whose final grade certifies **claims** the certificate once:
`certificates::claim` freezes the grade and issues a `Certificate` to the
name they confirm, numbered with a number never issued before, valid from
the day your application says it is for the version's months
(`valid_for_months`, 36 by default) — to the same day of the month, or that
month's last when it is shorter. It is valid on that last day, and expired
from the next. Claimed again, it answers the same certificate. It belongs
to its holder: nothing of the crate takes it away but a revocation.

A **number** is nine of `0`–`9` and `A`–`Z` but `I`, `L`, `O` and `U`, in
three groups of three: `7KQ-2M9-XA0`. The eight first are drawn at random —
from your source of random numbers, as an attempt's questions are — and the
last checks them (Luhn mod 32), so that a character typed wrong, or two next
to each other swapped, is told apart from a number never issued.
`CertificateNumber::parse` reads one as a person types it: in any case,
with spaces and dashes anywhere, `I` and `L` as `1` and `O` as `0`. Write it
after a prefix of your own if you like (`ACME-7KQ-2M9-XA0`); take the prefix
off before you parse it.

The holder is **listed** in the public registry only once they agree, and
leaves it when they withdraw (`certificates::list`). Your staff correct the
name (`certificates::rename`) and **revoke** a certificate with a reason
(`certificates::revoke`): revoked, it never changes again, is never listed,
and its number is never issued again. Who may do which is your
application's to say.

Your staff find a certificate among all of them (`certificates::search`):
a page of every certificate issued — listed or not, valid, expired or
revoked — whose holder's name holds the words of a `Search`, or whose
number it is, ordered by name, with how many there are in all. A page is
read in the order of an index, without sorting every certificate; counting
them, and a search by name, scan the certificates once, which a trigram
index on `search` spares where there are many (see `registry::listed`). It
shows what the registry never does, so who may call it is yours to say.

The **registry** is two reads that take no identity, for a page anyone
opens, and neither shows a grade:

- `registry::listed` — the certificates valid on the day, whose holder
  agreed, ordered by name: a page of at most `limits::MOST_LISTED`, searched
  by words the holder's name holds, in any order, ignoring case and
  accents, or by a number; and how many there are in all. An expired
  certificate leaves it from the day after it expires.
- `registry::verify` — what a number is: `valid`, `expired` or `revoked`,
  the course and the days it is valid between, and the holder's name only
  when they agreed and it is not revoked.

```rust,no_run
use magic_certifications::{certificates, registry, Search, Validity};
use time::macros::date;

# async fn run(pool: sqlx::PgPool, certificate: magic_certifications::CertificateId) -> Result<(), magic_certifications::Error> {
let mut conn = pool.acquire().await?;
let today = date!(2026-12-15);
certificates::list(&mut conn, certificate, true).await?;

let page = registry::listed(&mut conn, &Search::new("perez").page(0, 20), today).await?;
for listing in &page.listings {
    println!("{} {}", listing.number, listing.holder);
}
let verified = registry::verify(&mut conn, "7kq 2m9 xa0", today).await?;
assert_eq!(verified.validity, Validity::Valid);
# Ok(())
# }
```

| A handler of yours                | calls                           | and answers                         |
| --------------------------------- | ------------------------------- | ----------------------------------- |
| claim the certificate             | `certificates::claim`           | `Certificate`, or `Invalid` (409 / 422) |
| a learner's certificates          | `certificates::of_learner`      | `Certificate[]`                     |
| an enrollment's certificate       | `certificates::issued`          | `Certificate`, or none              |
| one certificate                   | `certificates::certificate`, `certificates::numbered` | `Certificate`  |
| agree to be listed, or withdraw   | `certificates::list`            | `Certificate`, or `Invalid` (409)   |
| correct the holder's name         | `certificates::rename`          | `Certificate`, or `Invalid` (409 / 422) |
| revoke it                         | `certificates::revoke`          | `Certificate`, or `Invalid` (409 / 422) |
| find one among all, for staff     | `certificates::search`          | `CertificatePage`, or `Invalid` (422) |
| the public registry's page        | `registry::listed`              | `Listed`, or `Invalid` (422)        |
| verify a number, publicly         | `registry::verify`              | `Verification`, `Invalid` (422), or none (404) |

The document a holder downloads is yours to draw, from the `Certificate`.

## What the videos cover

Your application lists its **features** — a `Feature` is a key that names
one for good, a title, and a fingerprint that changes whenever what the
feature does changes: a file of your specification and its hash, a screen
and its version, a page of your manual. The crate keeps nothing of the list
but what a lesson covers; you hand it the list of now on each call, holding
only the features a course is meant to teach, so that one you leave out
leaves the share and the features not covered.

A lesson of any version, a draft or a published one, is **linked** to the
features its video shows (`coverage::link`), each kept with its fingerprint
of that moment; the next draft opened copies the links, and a lesson the draft no longer has is
unlinked when it is saved. Each version keeps its own links: linking a
published version's lesson once a draft is open leaves the draft's as they
are, so link the draft's lesson too when it should cover the same.
`coverage::link` replaces what a lesson covers; `coverage::link_feature`
and `coverage::unlink_feature` add and take away one feature, so that two
people linking the same lesson do not undo each other. `coverage::coverage` answers, for a version and
your list:

- the features **covered** — by at least one lesson, whose keys it names in
  the order of the syllabus — and those **not covered**;
- the **share**, the features covered over those listed, from 0 to 100 with
  one decimal, and none, not 0, when your list has none;
- the **stale** lessons: those covering a feature whose fingerprint changed
  since, or that your list no longer holds. A feature that changed is still
  covered; one that left counts nowhere.

What a lesson covers is a fact about its video, not a part of the course:
a published version never changes, and its links do. So does the
**confirmation** (`coverage::confirm`): someone watched the
video again and it still shows what the application does, so each
feature the lesson covers keeps its fingerprint of now, one your list no
longer holds is let go, and the lesson is no longer stale.
`coverage::confirm_feature` confirms one feature of a lesson and leaves the
others as they are. Who may link and confirm is your application's to say.

A link keeps the feature's title of the moment too, so that a feature your
list no longer holds can still be named: `LessonFeatures::situations`
answers each feature a lesson covers with its title and its `Situation`
against your list — `unchanged`, `changed` or `gone`.

```rust,no_run
use magic_certifications::{coverage, CourseId, Feature};

# async fn run(pool: sqlx::PgPool, course: CourseId) -> Result<(), magic_certifications::Error> {
let mut conn = pool.acquire().await?;
let features = [
    Feature::new("orders/create.feature", "Create an order", "c41a"),
    Feature::new("orders/cancel.feature", "Cancel an order", "9b07"),
];
coverage::link(&mut conn, course, 1, "welcome", &features[..1]).await?;

let answer = coverage::coverage(&mut conn, course, 1, &features).await?;
assert_eq!(answer.share, Some(50.0));
for stale in &answer.stale {
    // Watch it again; once it is still right:
    coverage::confirm(&mut conn, course, 1, &stale.lesson, &features).await?;
}
# Ok(())
# }
```

| A handler of yours                       | calls                         | and answers                          |
| ---------------------------------------- | ----------------------------- | ------------------------------------ |
| the features of a version's lessons      | `coverage::lessons`           | `LessonFeatures[]`                   |
| the lessons of every version of a course | `coverage::lessons_of_course` | `VersionLessons[]`                   |
| link a lesson                            | `coverage::link`              | `LessonFeatures`, or `Invalid` (422) |
| link, or unlink, one feature             | `coverage::link_feature`, `coverage::unlink_feature` | `LessonFeatures`, or `Invalid` (422) |
| a version's coverage                     | `coverage::coverage`          | `Coverage`                           |
| confirm a lesson's video                 | `coverage::confirm`           | `LessonFeatures`                     |
| confirm one feature of a lesson          | `coverage::confirm_feature`   | `LessonFeatures`, or `Invalid` (422) |

`Coverage::of(lessons, features)` is the same answer with no database.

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
address of the video of the lesson `welcome`; a learner's `Coursework`
serves as well as the `Version`, so playing a lesson never reads the
questions. A draft's lesson without its video yet has none: `Invalid` with
`no_video`.

## In your tests

With the `testkit` feature, as a dev-dependency, the crate makes what your
tests start from — a course published (`testkit::published`), a learner
enrolled (`enrolled`), a quiz taken (`attempted`, `passed`), a certificate
claimed (`certified`) — through its own functions, so that no test of yours
writes to its tables, and none breaks when a schema step changes them.

```toml
[dev-dependencies]
magic_certifications = { version = "0.7", features = ["testkit"] }
```

## In Vue

[`magic_certifications_vue`](vue/README.md) draws every screen without a
look of its own: the syllabus and a learner's progress, the video player, a
quiz attempt — the honor code, the questions, the result, the attempts
left — the grade and the claim, the certificate and its consent to the
registry, the registry itself, the course editor, and what the videos
cover. Each is a composable
your components call, and a view over it — `mc-*` classes, a `data-*`
attribute wherever a state shows, a slot wherever you draw your own — that
your design system styles. It knows no address: you hand it what your
handlers answer, or the functions that call them: it keeps none of their
answers, so the cache of your application — whatever it is — stays the
only copy.

## Requirements

PostgreSQL 14 or later; Rust 1.88 or later. The crate names no industry and
no infrastructure: a course, a learner and a video are whatever your
application says they are.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

Contributions are welcome: see [CONTRIBUTING](CONTRIBUTING.md).
