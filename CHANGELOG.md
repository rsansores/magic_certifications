# Changelog

## 0.5.4 — unreleased

The registry is searched by words.

- **`registry::listed`** finds a holder whose name holds every word of the search, in any order, ignoring case and accents: «ruiz pérez» finds «Pérez Ruiz». Each word is a `LIKE` of its own, so a trigram index on `search` (see `registry::listed`) can serve the search. A number is matched exactly, as before. No change to the API, no schema step.
- **`magic_certifications_vue`** 0.5.4: nothing changes but the version, which is the crate's.

## 0.5.3 — 2026-12-17

Every version's lessons, read at once.

- **`coverage::lessons_of_course`** (new): the lessons of every version of a course, a **`VersionLessons`** (new, with its `utoipa` schema `CertificationVersionLessons`) per version — its number and its lessons — the newest version first as `courses::versions` lists them, each lesson in the order of its version's syllabus with the features it covers: what `coverage::lessons` answers of each version, in one statement whatever the number of versions, so every version is read as of the same moment. No versions for a course whose only draft was discarded, and `Error::NoCourse` for no such course. No schema step.
- **`magic_certifications_vue`** 0.5.3: the `VersionLessons` type, generated from the crate's.

## 0.5.2 — 2026-12-16

A course's only draft is discarded too.

- **`courses::discard`** deletes a course's only draft, never published, as it deletes any other: the course is left with no version, and `not_published` is no longer one of its refusals. `courses::versions` lists none for it, and `courses::course` gives it an empty title and neither a published version nor a draft.
- **`courses::open_first`** (new) opens version 1 of a course with no version again, with its content, checked as `courses::create` checks it; at `course` when the course has a version, `draft_open` when it has a draft and `published` when it has none. `courses::open_draft` has nothing to copy on such a course and refuses it, `not_published` at `course`. No schema step.
- **`magic_certifications_vue`** 0.5.2: nothing changes but the version, which is the crate's, and the doc comment of `Course.title`.

## 0.5.1 — 2026-12-16

A draft is discarded.

- **`courses::discard`** deletes a course's draft and the features its lessons were linked to, as if it had never been opened, and answers it as it was: the next draft opened is the same number again, copied from the newest published. A published version is refused with `published`, as every write of one is, and a course's only version with `not_published` at `course`: it is the one its title and syllabus are edited in until it is first published. No schema step: a draft was always deleted by the database, which refuses only a published version.
- **`magic_certifications_vue`** 0.5.1: nothing changes but the version, which is the crate's.

## 0.5.0 — 2026-12-16

A draft is written as it is built; a published version's lessons are linked like a draft's.

- **`Content::check`** no longer refuses a lesson without its video, nor a quiz whose pool holds fewer questions than it draws, or none: a draft is saved while it is built. A quiz drawing no question is still refused (`draws`), and one drawing more than any pool may hold (`MOST_QUESTIONS`) with `out_of_range`, as its schema's `maximum` says.
- **`Content::check_publishable`**, and so `courses::publish`, refuse them instead, after a syllabus with no quiz and in the order of the syllabus: a lesson without its video at `syllabus[i].video`, with the new code **`InvalidCode::NoVideo`** (`no_video`), and a quiz drawing more than its pool holds at `syllabus[i].draws`, with `draws`.
- `Lesson::video` is empty while a draft's lesson has none yet, and may be left out of its JSON; `address` refuses such a lesson with `no_video` at `lesson` rather than asking the storage for a video named nothing.
- **`coverage::link`** links a lesson of a published version as it does a draft's: what a lesson covers is a fact about its video, not a part of the version, which still never changes. It no longer refuses with `published`. Each version keeps its own links: a draft already opened from the version keeps those it copied.
- **Schema version 5** (`sql/postgres/5.sql`): drops the triggers that refused a published version's links being added, moved or truncated, and says so in the table's comment. An application whose own migrations install the schema runs `schema::migration(5)` in a new one, before this build starts: `schema::verify` refuses a database without it.
- In Vue, `useCourseEditor`'s `refusalAt` also answers what publishing would refuse at a part, so `CourseEditor` says it beside the lesson's video or the quiz's draws; the draws input is bounded at `MOST_QUESTIONS`.
- With `utoipa`: `CertificationLessonItem.video` and `CertificationLessonStep.video` have no `minLength`, and `CertificationQuizItem.questions` no `minItems`.
- **`magic_certifications_vue`** 0.5.0: `checkContent` and `checkPublishable` refuse as the crate does now, held to it by the crate's fixtures; the code `no_video` and its message; the course editor no longer caps the questions drawn at the pool's size.

## 0.4.0 — 2026-12-16

What the videos cover of an application's features.

- **`Feature`**: a feature of the application, as it lists it — a key that names it for good (at most `limits::LONGEST_FEATURE` characters), a title, and a fingerprint that changes whenever what the feature does changes (at most `limits::LONGEST_FINGERPRINT`); `Feature::check`. The crate knows nothing else of it, and keeps nothing of the application's list but what a lesson covers: the application hands the list of now on each call, at most `limits::MOST_FEATURES`, no key twice.
- **`coverage`**: `link` a lesson of a draft to the features its video shows, each kept with its fingerprint (a **`Link`**), refused on a published version; `lessons`, a version's lessons in the order of its syllabus with the features each covers (**`LessonFeatures`**); `coverage`, a version's **`Coverage`** of the list — the features **`Covered`**, by which lessons, those no lesson covers, the share with one decimal (none of a list with none), and the **`Stale`** lessons, with the features that changed fingerprint, as the list holds them now, and the keys of those that left it; and `confirm`, a lesson's video watched again and still right, on a published version too: each feature keeps its fingerprint of now, and one the list no longer holds is let go. `Coverage::of` answers the same with no database.
- `courses::open_draft` copies the links of the version it copies; `courses::save` unlinks a lesson the draft no longer has.
- **Schema version 4** (`sql/postgres/4.sql`): the table `lesson_features`, every column commented; no link is ever added to a published version nor moved, whoever writes, and the table is never truncated while it holds one of its links (SQLSTATE `MCP01`); a confirmation changes a link's fingerprint, and lets go of one whose feature the application no longer lists. An application whose own migrations install the schema runs `schema::migration(4)` in a new one, before this build starts: `schema::verify` refuses a database without it — the reason this release is a minor one.
- With `utoipa`: the schemas of each new type, named `Certification…`, described and bounded.
- **`magic_certifications_vue`** 0.4.0: `useCoverage` and the unstyled `FeatureCoverage` — the share, the stale lessons and their confirmation, the features covered with their lessons and those not, a `feature` slot for the application's link; in `/core`, the new types and bounds, generated from the crate's, and `coverageOf`, which works the coverage out as the crate does, held to it by the crate's fixtures. The demo has the coverage of its invented app.

## 0.3.1 — 2026-12-16

The screens, without a look of their own.

- **`magic_certifications_vue`**, its root: a composable for every screen, which an application calls in its own components and draws with its design system — `useSyllabus` (the syllabus beside a learner's `Progress`: each quiz's best, attempts left, and whether one can be started or continued), `usePlayer` (a lesson's video at the address the application's storage gives, asked again once it expired), `useQuizAttempt` (the honor code, refused before it is accepted; the questions drawn, one choice or several; the result, never the correct choices; the attempts left; an attempt left open continued), `useGrade` (the final grade and the claim, the holder's name checked as the crate checks it), `useCertificate` (validity on the day, and the holder's consent to the registry, never for a revoked one), `useRegistry` (the registry searched and paged, and a number verified as it was typed, a mistyped one told apart from one never issued) and `useCourseEditor` (a version's draft, refused to save or to publish at the part and with the code the crate would, before it is sent; its lessons, quizzes, questions and choices added, moved and removed; a published version read only). Each takes the application's functions, not an address: the package calls no server.
- Unstyled views over them — `CourseSyllabus`, `LessonPlayer`, `QuizAttempt`, `GradeClaim`, `CertificateCard`, `CertificateRegistry` and `CourseEditor`: semantic markup, `mc-*` classes, a `data-*` attribute wherever a state shows, a slot wherever an application draws its own (the honor code's words, a player, a certificate's actions, a video's upload…).
- Every word a message an application rewords, by locale, in English by default (`MESSAGES_EN`, `translator`, `useSpeech`), following vue-i18n's locale when there is one; grades with one decimal and days written the locale's way.
- `/core`: `refusalOf` reads the crate's `Invalid` from what the application's function threw; `isAt`; the answers of an attempt (`blankAnswers`, `choose`, `isChosen`, `unansweredOf`, `markOf`); a new lesson, quiz, question or choice with a fresh key (`newLesson`, `newQuiz`, `newQuestion`, `newChoice`, `freshKey`); the registry's `Search`, `searchOf`, `pagesOf` and `PAGE_SIZE`; `DEFAULT_LISTED` among the bounds.
- The demo, on [GitHub Pages](https://rsansores.github.io/magic_certifications/): every view over an invented course, with an application played in the browser.
- The crate only adds `limits::DEFAULT_LISTED`, the size of a page `Search::new` asks for, which the package reads as `PAGE_SIZE`: this release is the Vue package's, and both keep one version.

## 0.3.0 — 2026-12-16

The certificate and its public registry.

- **`certificates`**: `claim` an enrollment's certificate, which freezes the grade as `enrollments::claim` does and issues a **`Certificate`** — a **`CertificateNumber`** never issued before, drawn by the application's **`Random`**, the holder's name as they confirm it (at most `limits::LONGEST_HOLDER` characters), the course's title, the grade, and the day issued, which the application gives, and the last day valid, the version's `valid_for_months` later (**`expiry`**). Claimed again, it answers the same certificate; an enrollment claimed with `enrollments::claim` is issued its certificate here. `issued`, `certificate`, `numbered` and `of_learner` read them; `list` puts it in the public registry once its holder agrees, or takes it off; `rename` corrects the name; `revoke` revokes it for a reason (at most `limits::LONGEST_REASON` characters), after which it never changes again. `Certificate::validity(today)` is a **`Validity`**: `valid` to its last day, `expired` from the next, `revoked` whatever the day.
- **`CertificateNumber`**: nine of `0`–`9` and `A`–`Z` but `I`, `L`, `O` and `U`, written `7KQ-2M9-XA0`, the last checking the eight drawn (Luhn mod 32); `parse` reads one as a person types it — any case, spaces and dashes anywhere, `I` and `L` as `1`, `O` as `0`. In JSON a string, refused when it is not one.
- **`registry`**, two reads that take no identity and never show a grade: `listed`, a page (**`Search`**, at most `limits::MOST_LISTED`) of the certificates valid on the day whose holder agreed, searched by name ignoring case and accents (at most `limits::LONGEST_SEARCH` characters) or by number, ordered by name, as **`Listed`** — its **`Listing`**s and how many in all; and `verify`, what a number is, as a **`Verification`**: its validity, the course, its days, and the holder's name only when they agreed and it is not revoked.
- **`InvalidCode`**: `number` and `revoked`. **`Error`**: `NoCertificate`, `NoNumber` and `NumbersSpent` (every number drawn was issued already: the application's random numbers repeat themselves).
- **Schema version 3** (`sql/postgres/3.sql`): the table `certificates`, every column commented, its number unique; a certificate is never deleted nor truncated, and a revoked one never updated, whoever writes (SQLSTATE `MCP02`). An application whose own migrations install the schema runs `schema::migration(3)` in a new one.
- With `utoipa`: the schemas of each new type, named `Certification…`, described and bounded; a day is a string of format `date`.
- **`magic_certifications_vue`** 0.3.0, `/core`: the new types, the new bounds and codes, generated from the crate's; `parseNumber`, `validityOf` and `expiryOf`, which read a number, a validity and an expiry as the crate does, held to it by the crate's fixtures.
- New dependency: `unicode-normalization` 0.1, already in the tree through `sqlx`.

## 0.2.0 — 2026-12-16

Learners: an enrollment, attempts and the grade.

- **`enrollments`**: `enroll` a learner — an identifier of the application's, at most `limits::LONGEST_LEARNER` characters — in a course's newest version published, which the **`Enrollment`** keeps whatever is published later; `enrollment`, `of_learner`, and `version`, the version it takes as its learner reads it — a **`Coursework`**, whose syllabus of **`Step`**s holds its lessons, which stay open whatever happens, and each quiz as a **`QuizOutline`**, with none of its questions (an editor reads the whole version with `courses::version`). `start` an **`Attempt`** of a quiz once the honor code is accepted (the moment kept): the quiz's number of questions drawn at random from its pool, in random order, by a **`Random`** the application gives (any `FnMut(usize) -> usize`), kept with the attempt, which stays open with the same questions until it is submitted, one open per quiz. `submit` it with its **`Answer`**s: a question is right when exactly its correct choices were chosen, one left unanswered is wrong, and its **`Outcome`** — its **`Score`** and, per question, the **`ChoiceKey`**s chosen and whether that was right (**`Marked`**) — never says which choices are correct; an attempt shows its questions as **`AskedQuestion`**s and **`AskedChoice`**s, without them either. `attempt` and `attempts` read them back, exactly as drawn. `progress` says where an enrollment stands (**`Progress`**, a **`QuizProgress`** per quiz); `claim` claims the certificate at the grade that certifies and freezes the grade.
- **`grading`**, with no database: a quiz's grade is the best of its attempts (`best`); the final grade (`final_grade`, a **`Grade`**) is the plain average of the version's quizzes, a quiz never taken counting as 0, compared with the grade that certifies unrounded (`Grade::reaches`) and shown with one decimal (`Grade::shown`, `Display`, and its JSON) — 79.96 is shown as 80.0 and does not certify at 80; `reachable` and `status` (a **`Status`**: `in_progress`, `claimable`, `claimed` or `failed`, failed exactly when the grade that certifies can no longer be reached).
- **`address`** takes anything with lessons, a **`Lessons`** — a `Version` or a learner's `Coursework` — so a learner plays a lesson without the question bank being read.
- **`InvalidCode`**: `not_published`, `honor_code`, `attempts_spent`, `attempt_open`, `submitted`, `claimed`, `failed`, `below_passing`, `not_asked` and `no_choice`; an answer of more than one choice to a single-choice question is `single_choice`, more answers than questions `too_many`. **`Error`**: `NoQuiz`, `NoEnrollment` and `NoAttempt`.
- **Schema version 2** (`sql/postgres/2.sql`): the tables `enrollments` and `attempts`, every column commented. An application whose own migrations install the schema runs `schema::migration(2)` in a new one. A version with enrollments is no longer truncated alone: their foreign key refuses it.
- With `utoipa`: the schemas of each new type, named `Certification…`, described and bounded; what a learner sends, an `Answer`, closed to fields it does not declare.
- **`magic_certifications_vue`** 0.2.0, `/core`: the new types, `LONGEST_LEARNER` and the new codes, generated from the crate's; `percent`, `bestOf`, `finalGrade`, `reachableGrade`, `shownGrade`, `reaches` and `statusOf`, which grade as the crate does, held to it by the crate's fixtures at every boundary, over a **`QuizStanding`** generated from `grading::QuizStanding`; `canStart`.

## 0.1.0 — 2026-12-15

The first release: a course, version by version.

- **`Content`**: what a version teaches — its `title`, `summary`, **`Settings`** (`passing_grade`, 80 by default; `attempts`, 3; `valid_for_months`, 36; each set by a method of the same name) and `syllabus`, an ordered list of **`Item`**s: a **`Lesson`** (`key`, `title`, `description`, `video`) or a **`Quiz`** (`key`, `title`, `description`, `draws`, and its pool of **`Question`**s — single or multiple choice — each with its **`Choice`**s and which are correct). In JSON, an item is told apart by `kind`, and a field none of these types has is refused. Each is `#[non_exhaustive]`, built by its constructor and methods.
- **`Content::check`** and **`Content::check_publishable`**: every text, number and list bounded (`limits`), every key well formed and unique in its list, every question with a correct choice (one, unless it is multiple choice), every quiz drawing from 1 to its whole pool; and, to publish, at least one quiz. A refusal is an **`Invalid`**: its part, an **`InvalidCode`** and the reason.
- **`courses`**: `create`, `courses`, `course`, `versions`, `version`, `newest_published`, `open_draft`, `save` and `publish`, over a connection or the application's transaction. A version is a draft until it is published and never changes after; the database refuses it too, an update, a delete or a truncate (SQLSTATE `MCP01`, read as `InvalidCode::Published`). One draft at a time.
- **`schema`**: the tables, in the schema `magic_certifications`, every table and column commented; `install`, `migration(n)` for an application's own migrations, and `verify`.
- **`Videos`**: the application's storage, which gives a player an **`Address`** to read a lesson's video at, for a while; `address(videos, version, lesson)`, which refuses an address longer than `limits::LONGEST_ADDRESS`.
- With `utoipa`: the schemas of each type, named `Certification…`, described and bounded; what an editor sends closed to fields it does not declare, and a step of a syllabus a `oneOf` discriminated by `kind`.
- **`magic_certifications_vue`** 0.1.0, `magic_certifications_vue/core`: the types, generated from the crate's; the bounds, `DEFAULT_SETTINGS` and `INVALID_CODES`; `checkContent` and `checkPublishable`, which refuse what the crate refuses, at the same part with the same code; `newContent`, `isPublished`, `lessonsOf`, `quizzesOf`, `parseMoment`.
