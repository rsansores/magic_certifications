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

| View                  | Composable                                                       | What it gives                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `CourseSyllabus`      | `useSyllabus(coursework, progress)`                              | `rows`, each section's heading, each lesson (`seen`, and the `minutes` its video lasts) and each quiz beside where the learner stands on it (`state`: `not_taken`, `open`, `taken`, `spent`; `attemptsLeft`, `canStart`, `canResume`), each step with whether it is `done`; `groups`, the same steps under their section; `next`, where the learner goes on; `done`, `steps` and `percent`, how far along; `enrolled`, `status`, `grade`, `passing`                                                                                                                                                                      |
| `LessonPlayer`        | `usePlayer(lesson, { address })`                                 | `lesson` is a lesson or its key; `src`, the address `address(key)` gave, kept while another is asked for (`refreshing`) and `playing`, the lesson it is of; `state` (`idle`, `loading`, `ready`, `failed`); `onError`, which asks again, once, for an address that expired; `onPlayable`, said once the video plays; `load`                                                                                                                                                                                                                                                                                              |
| `QuizAttempt`         | `useQuizAttempt(quiz, attempt, { start, save, submit })`         | `phase` (`honor_code`, `resumable`, `answering`, `result`, `spent`), from the attempt given; `accepted`, without which `start` asks nothing and says `honor_code`; `answers`, begun from those saved on the attempt, `choose`, `chosen`, `unanswered`; `save` and `dirty`; `submit`, `canSubmit`, `mark`; `attemptsLeft`; `again`, the honor code again for the next                                                                                                                                                                                                                                                     |
| `GradeClaim`          | `useGrade(progress, { passing, holder })`                        | `grade`, `status`, `passing`; `holderInvalid`, the name given checked as the crate checks it; `canClaim`. `useGradeClaim(progress, { passing, holder, claim })` adds the `holder` it keeps, `claim` and `certificate`                                                                                                                                                                                                                                                                                                                                                                                                    |
| `CertificateCard`     | `useCertificate(certificate, { today, list })`                   | `validity` on the day; `listed`, `canList` — never a revoked one — and `setListed`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `CertificateRegistry` | `useRegistry({ text, page, size, listed, typed, verification })` | `search`, what to ask the crate for, and `refusal`, a text the crate refuses, without asking; `listings`, `total`, `pages`; the `number` `typed` reads as, `verification` and `verifyState` (`idle`, `not_a_number`, `checking`, `found`, `not_issued`). `useRegistrySearch({ search, verify, size, delay })` keeps `query`, asked once the typing stops (`delay`, 300 ms), `page`, `go`, `next`, `previous`, `typed` and `verify`                                                                                                                                                                                       |
| `CourseEditor`        | `useCourseEditor(version, { edit, details, publish })`           | `content` and `revision`, of the draft given; `addLesson`, `addQuiz`, `addSection`, `setItem`, `remove`, `moveItem`, `moveSection`, `addQuestion`, `setQuestion`, `moveQuestion`, `removeQuestion` and `apply(edit)`, each one `Edit` sent with the revision; `setDetails`, the title, summary and settings; `check(edit)`, what the crate would refuse of one; `refusal`, `refusalAt(part)` and `stale`; `faults` and `faultAt(part)`, every reason it cannot be published; `publish`, `canPublish`, `publishing`; `readOnly` once published                                                                            |
| `FeatureCoverage`     | `useCoverage(coverage, { confirm, canConfirm })`                 | `covered`, each feature with the lessons that cover it; `uncovered`; `share`, and `listed`, how many features the application lists — `share` is `null` when it lists none; `stale`, each lesson whose video may be out of date with the features that `changed` and those `gone`, and `staleOf(lesson)`; `confirm(lesson)`, `confirming`, `canConfirm` (whether `confirm` is given and, read each time, the `canConfirm` given). Given `lessons` and `features`: `linked(lesson)`, each feature it covers as it is now; given `confirmFeature`, `link`, `unlink`: one feature of a lesson confirmed, linked or unlinked |

They know no address, and keep nothing your server answered. What the
application read — the coursework, the progress, the attempt, the draft,
the coverage, a page of the registry — it hands in, as a value, a ref or a
getter, and hands in again whenever it reads it again: from a query cache,
a store, or a `ref` of its own. Each function it hands one — `address`,
`start`, `save`, `submit`, `list`, `edit`, `details`, `publish`, `confirm` —
calls its own handler, which calls the crate behind its authorization; what
that answers is the application's to keep. Each resolves once the value
handed in is the one its write left — the mutation and the read after it,
not the mutation alone: a composable works its next step out on what it is
given then. One that resolves sooner is not sent twice — an attempt is
submitted once — but an editor's next edit would leave with the revision it
had, and be refused as `stale`. A composable holds only what is
no one else's: the answers a learner chose and has not submitted, whether
the honor code was accepted, whether a call is under way (`busy`), and what
the last one was refused for. A refusal of the crate's
(`{ part, code, reason }`) thrown or rejected by a handler is shown beside
its part (`refusal`); anything else is `failed`.

```ts
import { useQuizAttempt } from 'magic_certifications_vue'

// `standing` and `attempt` are what the application read, however it reads.
const quiz = useQuizAttempt(standing, attempt, {
  start: () => api.startAttempt(props.quiz).then(readAgain),
  save: (attempt, answers) => api.saveAnswers(attempt.id, answers),
  submit: (attempt, answers) => api.submitAttempt(attempt.id, answers).then(readAgain),
})
// quiz.phase.value === 'honor_code' until quiz.accepted.value is true and quiz.start() is called;
// 'answering' once `attempt` is the open one, 'result' once it is submitted.
```

The progress tells three things apart: `undefined`, not read yet, when
nothing can be started and `next` is none; `null`, a learner with no
enrollment, who has not started — every quiz can be, with the attempts the
version allows, `next` is the first step, `done` is 0 and `enrolled` is
false; and a `Progress`, an enrollment's. `status` is the crate's, of an
enrollment: none in the two first.

An attempt left open is the application's to read: `phase` is `resumable`
while the progress says one is open and none is given. Its answers begin
from those saved on it (`Attempt.saved`); the same attempt read again never
takes back what the learner chose since. `save()` sends them through
`save` — on a change, when the page is left, every so often while `dirty` —
and the `QuizAttempt` view does on each choice when it is given `save`.

An editor sends one edit at a time. Each helper builds an `Edit` — the
crate's `Content::add`, `set`, `move_item`… by name — works out the draft
as the crate would leave it, and calls `edit(edit, revision)` only when the
crate would make it: refused here, the application is not asked, and
`refusal` says where. A lesson, a quiz, a section or a question is added
with what the crate needs of it — its title, a question's text and choices
— under a key made up unless one is given, which the helper answers. The
title, summary and settings are no item of the syllabus: `setDetails`
sends them through `details`. A draft saved by someone else since it was
read is refused with `stale` at `revision`: the application reads it again,
and `stale` still says so then — the fields hold someone else's values, and
it is why — until the next change is made, or `dismiss()` is called. Any
other refusal goes with the draft it was about. `publish(revision)` is
held to the same: its handler gives the revision to the crate's
`courses::publish`, which publishes the draft only as it was read.

A move leaves with the place the crate would put it at — a whole number
from 0, whatever was asked (`placedEdit`, in `/core`) — and an edit that
leaves the draft as it is, the first moved up or a field set to what it
holds — the title, the summary and the settings too — is not sent. The `CourseEditor` view disables Up on the first and
Down on the last. What is typed in one of its fields stays there while its
change is under way and when it is refused, the refusal beside it; the
fields are not disabled meanwhile (`aria-busy` says a change is under way),
and a change made then is sent after the one before it, worked out on the
draft that one left. `QuizAttempt` says it is submitting while a submission
waits for the save under way, and waits two seconds at most: a submission
carries the answers itself.

`LessonPlayer` never draws a lesson's title over another lesson's video:
`usePlayer` keeps the address it has (`src`) and says whose it is
(`playing`), and the view plays it only while that is the lesson given — an
expired address being renewed — and says it is loading between two
lessons. A player of your own that carries on between lessons reads
`playing`.

`useRegistry` and `useGrade` only work out: an application that keeps the
text searched for and the page in its address, and a name in its own form,
hands them in and makes its own calls. `useRegistrySearch` and
`useGradeClaim` keep them, and make the calls they are handed: they are
what the `CertificateRegistry` and `GradeClaim` views draw.

No composable words a date or a number for you: each gives the value, and
`useSpeech` — which the views use, and every composable also answers
(`t`, `showGrade`, `showScore`, `showDay`) — is there for an application
with no words of its own.

A lesson is seen once your application says so: the package calls no
server, so your player's handler calls the crate's `enrollments::see` when
the learner opens the lesson (or ends its video — yours to decide) and reads
the progress again; `seen`, `done` and `next` follow it.

A step is `done` as the crate counts it: a lesson once seen, a quiz once an
attempt of it is submitted, whatever its grade. `next` is the first step the
learner has left: a lesson not seen, a quiz never submitted that can be
started, or one with an attempt that can be continued (`canResume`). It
never goes back to a quiz already submitted because it has attempts left;
offer another with the quiz's own `canStart`.

`next` is none once nothing is left, which does not say the course is
passed: `status` does. While it is `in_progress` with no `next`, the quizzes
to take again are those with `canStart`.

### Your own look

The views carry no style. Each draws semantic markup with `mc-*` classes,
and says every state as a `data-*` attribute — `data-phase`, `data-status`,
`data-state`, `data-validity`, `data-right`, `data-chosen`,
`data-invalid`, `data-enrolled`, `data-percent`, `data-refreshing`,
`data-dirty`, `data-stale`… — for a stylesheet to read; a refusal is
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
  `Certificate`, `CertificateNumber`, `CertificatePage`, `Validity`, and the
  public registry's `Listing`, `Listed` and `Verification`; and of the
  coverage's: `Feature`, `Link`, `LessonFeatures`, `LinkedFeature`,
  `Situation`, `VersionLessons`, `Coverage`, `Covered` and `Stale` — generated from the crate's own,
  so that a change on one side shows on the other.
- **The bounds** the crate checks a version and a feature against
  (`LONGEST_TITLE`, `MOST_QUESTIONS`, `LONGEST_ADDRESS`, `LONGEST_FEATURE`, …), its `DEFAULT_SETTINGS`, and `INVALID_CODES`, every
  code a refusal has.
- **`checkContent(content)`** and **`checkPublishable(content)`**: the first
  part of a version the crate would refuse to save, or to publish, and its
  code — `{ part: 'syllabus[1].draws', code: 'draws' }` — or `null`. An
  editor says it before anything is sent. **`publishFaults(content)`** is
  every reason it cannot be published, in the crate's order: what
  `checkContent` refuses, alone; otherwise no quiz, each lesson with no
  video and each quiz drawing more than its pool holds.
- **A draft edited part by part**, as the crate edits it: `Edit`, one change
  — `add`, `set`, `remove`, `move_item`, `move_section`, `add_question`,
  `set_question`, `move_question`, `remove_question` — and
  `applyEdit(content, edit)`, the content it leaves, a new one, or `null`
  when the crate would not make it; `editRefusal(content, edit)`, why it
  would refuse it; `placedEdit(content, edit)`, a move with its `position`
  as the crate takes one, a whole number from 0; `partOf(content, key)` and `questionPart(content, quiz,
question)`, the part a key names (`syllabus[3]`,
  `syllabus[3].questions[0]`); and `within(refusal, prefix)`, a refusal's
  part as a form of that part names its fields (`title`), or `null`.
- **A draft taken with nothing recorded**, as the crate previews it:
  `courseworkOf(version)`, a version as its learner reads it;
  `drawQuestions(quiz, random)`, the questions an attempt would ask, drawn
  as the crate draws them from the same numbers; and `gradeAnswers(quiz,
drawn, answers)`, how they go — it throws the crate's refusal for an
  answer that is none of those questions'.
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
  the next, `revoked` whatever the day; `expiryOf(issuedOn, months)`; and
  `holderRefusal(name)`, why a name cannot be printed. Days are `YYYY-MM-DD`.
- **The coverage**, worked out as the crate works it out:
  `coverageOf(lessons, features)`, the features covered and not, the share
  with one decimal — `null` of a list with none — and the stale lessons;
  `linkedOf(lesson, features)`, each feature a lesson covers as it is now:
  `unchanged`, `changed`, or `gone`, under the title its link kept.
- **What the views work from**: `refusalOf(error)`, the crate's refusal in
  what a function threw, or `null`, and `isAt(refused, part)`; an attempt's
  answers (`blankAnswers`, `savedAnswers`, `choose`, `isChosen`,
  `unansweredOf`, `markOf`); the registry's `Search` (`searchOf(text, page,
size)`, `searchRefusal(text)`, `pagesOf`, `PAGE_SIZE`); the words (`MESSAGES_EN`, `translator(locale, messages)`,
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
