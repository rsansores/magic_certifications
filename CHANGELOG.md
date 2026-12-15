# Changelog

## 0.1.0 — 2026-12-15

The first release: a course, version by version.

- **`Content`**: what a version teaches — its `title`, `summary`, **`Settings`** (`passing_grade`, 80 by default; `attempts`, 3; `valid_for_months`, 36; each set by a method of the same name) and `syllabus`, an ordered list of **`Item`**s: a **`Lesson`** (`key`, `title`, `description`, `video`) or a **`Quiz`** (`key`, `title`, `description`, `draws`, and its pool of **`Question`**s — single or multiple choice — each with its **`Choice`**s and which are correct). In JSON, an item is told apart by `kind`, and a field none of these types has is refused. Each is `#[non_exhaustive]`, built by its constructor and methods.
- **`Content::check`** and **`Content::check_publishable`**: every text, number and list bounded (`limits`), every key well formed and unique in its list, every question with a correct choice (one, unless it is multiple choice), every quiz drawing from 1 to its whole pool; and, to publish, at least one quiz. A refusal is an **`Invalid`**: its part, an **`InvalidCode`** and the reason.
- **`courses`**: `create`, `courses`, `course`, `versions`, `version`, `newest_published`, `open_draft`, `save` and `publish`, over a connection or the application's transaction. A version is a draft until it is published and never changes after; the database refuses it too, an update, a delete or a truncate (SQLSTATE `MCP01`, read as `InvalidCode::Published`). One draft at a time.
- **`schema`**: the tables, in the schema `magic_certifications`, every table and column commented; `install`, `migration(n)` for an application's own migrations, and `verify`.
- **`Videos`**: the application's storage, which gives a player an **`Address`** to read a lesson's video at, for a while; `address(videos, version, lesson)`, which refuses an address longer than `limits::LONGEST_ADDRESS`.
- With `utoipa`: the schemas of each type, named `Certification…`, described and bounded; what an editor sends closed to fields it does not declare, and a step of a syllabus a `oneOf` discriminated by `kind`.
- **`magic_certifications_vue`** 0.1.0, `magic_certifications_vue/core`: the types, generated from the crate's; the bounds, `DEFAULT_SETTINGS` and `INVALID_CODES`; `checkContent` and `checkPublishable`, which refuse what the crate refuses, at the same part with the same code; `newContent`, `isPublished`, `lessonsOf`, `quizzesOf`, `parseMoment`.
