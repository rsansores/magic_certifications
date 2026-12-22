# magic_certifications_vue

Certification courses for the people who use your app, in Vue 3: what
[magic_certifications](https://github.com/rsansores/magic_certifications)
serializes, typed, and checked as the crate checks it — without a look of
its own, so your app draws it with its design system.

**▶ [Demo](https://rsansores.github.io/magic_certifications/)** — every
view over an invented course: a learner takes it and claims the
certificate, anyone reads the public registry, an editor writes the next
version and sees how much of the app its videos cover, with an application
played entirely in your browser.

```sh
pnpm add magic_certifications_vue
```

It is ESM only. Its version is the crate's: a
release of one is a release of both, and the package reads what that
version of the crate serializes.

## The screens

Every screen is a composable your components call, and a view over it you
may use as it is:

| View                  | Composable                                        | What it gives                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| --------------------- | ------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CourseSyllabus`      | `useSyllabus(coursework, progress)`               | `rows`, each section's heading, each lesson (`seen`, and the `minutes` its video lasts) and each quiz beside where the learner stands on it (`state`: `not_taken`, `open`, `taken`, `spent`; `canStart`, `canResume`); `groups`, the same steps under their section; `next`, where the learner goes on (none before the progress is read); `status`, `grade`, `passing`                                                                                               |
| `LessonPlayer`        | `usePlayer(lesson, { address })`                  | `src`, the address `address(lesson)` gave; `state` (`idle`, `loading`, `ready`, `failed`); `onError`, which asks again, once, for an address that expired; `onPlayable`, said once the video plays; `load`                                                                                                                                                                                                                                                            |
| `QuizAttempt`         | `useQuizAttempt(quiz, { start, resume, submit })` | `phase` (`honor_code`, `resumable`, `answering`, `result`, `spent`); `accepted`, without which `start` asks nothing and says `honor_code`; `attempt`, `choose`, `chosen`, `unanswered`, `submit`, `mark`; `attemptsLeft`; `again`, the honor code again for the next                                                                                                                                                                                                  |
| `GradeClaim`          | `useGrade(progress, { passing, holder, claim })`  | `grade`, `status`, `passing`; `holder`, the name the certificate prints, checked as the crate checks it (`holderInvalid`); `canClaim`, `claim`, `certificate`                                                                                                                                                                                                                                                                                                         |
| `CertificateCard`     | `useCertificate(certificate, { today, list })`    | `validity` on the day; `listed`, `canList` — never a revoked one — and `setListed`                                                                                                                                                                                                                                                                                                                                                                                    |
| `CertificateRegistry` | `useRegistry({ search, verify, size, delay })`    | `query`, asked once the typing stops (`delay`, 300 ms); `refusal`, a search the crate refuses, without asking; `page`, `pages`, `listings`, `total`, `go`, `next`, `previous`; `typed`, the `number` it reads as, `verify`, `verification` and `verifyState` (`not_a_number` without asking, `found`, `not_issued`)                                                                                                                                                   |
| `CourseEditor`        | `useCourseEditor(version, { save, publish })`     | `draft`, edited in place; `refusal` and `publishRefusal`, what the crate would refuse, before anything is sent, and `refusalAt(part)`; `strayRefusal`, the application's refusal at a part with no field (the version, the course); `idOf(row)`, a row's key as it moves; `addLesson`, `addQuiz`, `addQuestion`, `addChoice`, `move…`, `remove…`, `setCorrect`, `setMultiple`; `save`, `publish`; `readOnly` once published                                           |
| `FeatureCoverage`     | `useCoverage(coverage, { confirm, canConfirm })`  | `covered`, each feature with the lessons that cover it; `uncovered`; `share`, and `listed`, how many features the application lists — `share` is `null` when it lists none; `stale`, each lesson whose video may be out of date with the features that `changed` and those `gone`, and `staleOf(lesson)`; `confirm(lesson)`, `confirming`, `canConfirm` (whether `confirm` is given and, read each time, the `canConfirm` given), the coverage answered shown at once |

They know no address. Each function you hand one — `address`, `start`,
`submit`, `claim`, `list`, `search`, `verify`, `save`, `publish`, `confirm` — calls your
own handler, which calls the crate behind your authorization and answers
what it serializes. A refusal of the crate's (`{ part, code, reason }`)
thrown or rejected by one is shown beside its part (`refusal`); anything
else is `failed`.

```ts
import { useQuizAttempt } from 'magic_certifications_vue'

const quiz = useQuizAttempt(() => props.quiz, {
  start: () => api.startAttempt(props.quiz.quiz),
  resume: (id) => api.attempt(id),
  submit: (attempt, answers) => api.submitAttempt(attempt.id, answers),
})
// quiz.phase.value === 'honor_code' until quiz.accepted.value is true and quiz.start() is called.
```

A lesson is seen once your application says so: the package calls no
server, so your player's handler calls the crate's `enrollments::see` when
the learner opens the lesson (or ends its video — yours to decide) and reads
the progress again; `seen` and `next` follow it.

### Your own look

The views carry no style. Each draws semantic markup with `mc-*` classes,
and says every state as a `data-*` attribute — `data-phase`, `data-status`,
`data-state`, `data-validity`, `data-right`, `data-chosen`,
`data-invalid`… — for a stylesheet to read; a refusal is
`<p class="mc-refusal" data-part="…" data-code="…">`. A slot draws what is
yours: the honor code's words (`honorCode`), a player (`player`), a
certificate's actions (`actions`, its document's download), a video's upload
in the editor (`video`), a step of the syllabus (`section`, `lesson`, `quiz`), a
feature of the coverage (`feature`, a link to where it is described). A design
system that wants its own components calls the composables instead.

### Words

Every string a view shows is a message, in English by default
(`MESSAGES_EN`). Hand `messages` — by locale, `{ es: { 'quiz.submit':
'Enviar' } }` — to any view or composable to reword any of them, a count's
by its plural forms; `locale` pins one, and otherwise vue-i18n's, when the
application has it, is followed. A refusal's words are `invalid.<code>`.

## `magic_certifications_vue/core`

Everything above but the composables and the views, also from the root:
no component and no framework.

- **The types** of what the crate serializes — `Course`, `Version`,
  `VersionSummary`, `Content`, `Settings`, `Item` (a `Lesson` or a `Quiz`,
  told apart by `kind`), `Question`, `Choice`, `Address`, `Invalid` and
  `InvalidCode`; and of a learner's: `Coursework` (a `Step` is a `Lesson`
  or a `QuizOutline`), `Enrollment`, `Progress`, `QuizProgress`,
  `QuizStanding`, `Status`, `Score`, `Attempt`, `AskedQuestion`,
  `AskedChoice`, `Answer`, `Outcome` and `Marked`; and of a certificate's:
  `Certificate`, `CertificateNumber`, `Validity`, and the public registry's
  `Listing`, `Listed` and `Verification`; and of the coverage's: `Feature`,
  `Link`, `LessonFeatures`, `VersionLessons`, `Coverage`, `Covered` and `Stale` — generated from the crate's own,
  so that a change on one side shows on the other.
- **The bounds** the crate checks a version and a feature against
  (`LONGEST_TITLE`, `MOST_QUESTIONS`, `LONGEST_FEATURE`, …), its `DEFAULT_SETTINGS`, and `INVALID_CODES`, every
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
- **The coverage**, worked out as the crate works it out:
  `coverageOf(lessons, features)`, the features covered and not, the share
  with one decimal — `null` of a list with none — and the stale lessons.
- **What the views work from**: `refusalOf(error)`, the crate's refusal in
  what a function threw, or `null`, and `isAt(refused, part)`; an attempt's
  answers (`blankAnswers`, `choose`, `isChosen`, `unansweredOf`, `markOf`);
  the registry's `Search` (`searchOf(text, page, size)`, `pagesOf`,
  `PAGE_SIZE`); the words (`MESSAGES_EN`, `translator(locale, messages)`,
  `formatGrade`, `formatDay`, `normalizeLocale`).
- `newContent(title)`, `newLesson(content)`, `newQuiz(content)`,
  `newQuestion(quiz)`, `newChoice(question)` and `freshKey`;
  `isPublished(version)`, `lessonsOf(content)`, `quizzesOf(content)` and
  `parseMoment(text)`.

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
