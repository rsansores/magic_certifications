# magic_certifications_vue

Certification courses for the people who use your app, in Vue 3: what
[magic_certifications](https://github.com/rsansores/magic_certifications)
serializes, typed, and checked as the crate checks it — without a look of
its own, so your app draws it with its design system.

**▶ [Demo](https://rsansores.github.io/magic_certifications/)** — a course's
version as the crate serializes it, read by the core, running entirely in
your browser.

```sh
pnpm add magic_certifications_vue
```

It is ESM only. Its version is the crate's: a
release of one is a release of both, and the package reads what that
version of the crate serializes.

## `magic_certifications_vue/core`

The core: no component and no framework.

- **The types** of what the crate serializes — `Course`, `Version`,
  `VersionSummary`, `Content`, `Settings`, `Item` (a `Lesson` or a `Quiz`,
  told apart by `kind`), `Question`, `Choice`, `Address`, `Invalid` and
  `InvalidCode`; and of a learner's: `Coursework` (a `Step` is a `Lesson`
  or a `QuizOutline`), `Enrollment`, `Progress`, `QuizProgress`,
  `QuizStanding`, `Status`, `Score`, `Attempt`, `AskedQuestion`,
  `AskedChoice`, `Answer`, `Outcome` and `Marked`; and of a certificate's:
  `Certificate`, `CertificateNumber`, `Validity`, and the public registry's
  `Listing`, `Listed` and `Verification` — generated from the crate's own,
  so that a change on one side shows on the other.
- **The bounds** the crate checks a version against (`LONGEST_TITLE`,
  `MOST_QUESTIONS`, …), its `DEFAULT_SETTINGS`, and `INVALID_CODES`, every
  code a refusal has.
- **`checkContent(content)`** and **`checkPublishable(content)`**: the first
  part of a version the crate would refuse to save, or to publish, and its
  code — `{ part: 'syllabus[1].draws', code: 'draws' }` — or `null`. An
  editor says it before anything is sent.
- **The grade**, worked out as the crate works it out: `finalGrade(bests)`,
  the plain average of the quizzes' best, a quiz never taken counting as 0;
  `reachableGrade(quizzes)`, `statusOf(quizzes, passing, claimed)`,
  `reaches(grade, passing)` — unrounded — and `shownGrade(grade)`, with one
  decimal: 79.96 is shown as 80.0, and does not reach 80. `percent(score)`,
  `bestOf(scores)`, and `canStart(quiz, status)`.
- **The certificate**, read as the crate reads it: `parseNumber(text)`, the
  number a person typed — in any case, spaces and dashes anywhere, `I` and
  `L` as `1`, `O` as `0` — as `7KQ-2M9-XA0`, or `null` when its check fails;
  `validityOf(certificate, today)`, `valid` to its last day, `expired` from
  the next, `revoked` whatever the day; and `expiryOf(issuedOn, months)`.
  Days are `YYYY-MM-DD`.
- `newContent(title)`, `isPublished(version)`, `lessonsOf(content)`,
  `quizzesOf(content)` and `parseMoment(text)`.

```ts
import { checkContent, newContent } from 'magic_certifications_vue/core'

const draft = newContent('Using the app')
checkContent({ ...draft, title: ' ' }) // { part: 'title', code: 'empty' }
```

The package knows no URL: your server calls the crate from its own
handlers, behind its own authorization, and answers with what the crate
serializes.

## License

Licensed under either of [Apache License, Version 2.0](https://github.com/rsansores/magic_certifications/blob/main/LICENSE-APACHE) or
[MIT license](https://github.com/rsansores/magic_certifications/blob/main/LICENSE-MIT) at your option.
