// The application's server, played in the browser: what an application's
// handlers would answer by calling the crate, kept in memory. It grades as
// the crate does, with the package's own core.
import type {
  Address,
  Answer,
  Attempt,
  Certificate,
  Coursework,
  CourseDetails,
  Coverage,
  Edit,
  Feature,
  Listed,
  Progress,
  QuizProgress,
  Search,
  LessonFeatures,
  Verification,
  Version,
  VersionSummary,
} from '../src/index.js'
import {
  applyEdit,
  bestOf,
  checkContent,
  courseworkOf,
  coverageOf,
  drawQuestions,
  editRefusal,
  expiryOf,
  finalGrade,
  gradeAnswers,
  parseNumber,
  lessonsOf,
  publishFaults,
  quizzesOf,
  statusOf,
  validityOf,
} from '../src/index.js'
import { content } from './course.js'

const now = () => new Date().toISOString()
export const today = () => new Date().toISOString().slice(0, 10)
const pause = () => new Promise((resolve) => setTimeout(resolve, 250))

const versions: Version[] = [
  {
    course: 1,
    number: 1,
    created_at: '2026-12-01T09:00:00Z',
    published_at: '2026-12-02T10:30:00Z',
    revision: 1,
    content,
  },
  {
    course: 1,
    number: 2,
    created_at: '2026-12-10T16:00:00Z',
    published_at: null,
    revision: 1,
    content: structuredClone({ ...content, title: 'Using Notes, revised' }),
  },
]
const published = versions[0]!
const attempts: Attempt[] = []
let claimed: Certificate | null = null
const listed: Certificate[] = [
  ['Ana Pérez', '2026-03-04'],
  ['Bruno Díaz', '2025-11-20'],
  ['Chloé Martin', '2026-07-15'],
  ['Dmitri Ivanov', '2026-01-09'],
].map(([holder, issued], i) => ({
  id: 100 + i,
  number: drawNumber(),
  enrollment: 100 + i,
  learner: `learner-${i}`,
  holder: holder!,
  course: 1,
  version: 1,
  title: content.title,
  grade: 90,
  issued_on: issued!,
  expires_on: expiryOf(issued!, 36),
  listed_at: `${issued}T12:00:00Z`,
  revoked_at: null,
  revocation: null,
}))

/** A number the crate would issue: eight drawn characters, and the one that checks them. */
function drawNumber(): string {
  const alphabet = '0123456789ABCDEFGHJKMNPQRSTVWXYZ'
  const drawn = Array.from({ length: 8 }, () => alphabet[Math.floor(Math.random() * 32)]).join('')
  for (const check of alphabet) {
    const number = parseNumber(drawn + check)
    if (number) return number
  }
  throw new Error('no check character')
}

const refused = (part: string, code: string, reason: string) => ({ part, code, reason })

// The learner's side.
export const coursework = (): Coursework => courseworkOf(published)

export function progress(): Progress {
  const settings = published.content.settings
  const quizzes: QuizProgress[] = quizzesOf(published.content).map((quiz) => {
    const own = attempts.filter((a) => a.quiz === quiz.key)
    const submitted = own.filter((a) => a.outcome)
    return {
      quiz: quiz.key,
      title: quiz.title,
      attempts: submitted.length,
      attempts_left: settings.attempts - submitted.length,
      best: bestOf(submitted.map((a) => a.outcome!.score)),
      open: own.find((a) => !a.outcome)?.id ?? null,
    }
  })
  const grade = claimed?.grade ?? finalGrade(quizzes.map((q) => q.best))
  const lessons = lessonsOf(published.content).map((lesson) => lesson.key)
  return {
    enrollment: {
      id: 1,
      course: 1,
      version: 1,
      learner: 'you',
      enrolled_at: '2026-12-03T08:00:00Z',
      claimed_at: claimed ? now() : null,
      grade: claimed?.grade ?? null,
    },
    quizzes,
    seen: lessons.filter((key) => seen.has(key)),
    done: lessons.filter((key) => seen.has(key)).length + quizzes.filter((q) => q.attempts > 0).length,
    steps: lessons.length + quizzes.length,
    grade,
    status: statusOf(quizzes, settings.passing_grade, claimed != null),
  }
}

/** The lessons the learner opened: what the crate's `enrollments::see` keeps. */
const seen = new Set<string>()

/** Says the learner has seen `lesson`, as a handler over `enrollments::see` would. */
export function see(lesson: string): void {
  seen.add(lesson)
}

/** The address of a lesson's video, of any version: the editor's preview plays the draft's. */
export async function address(key: string): Promise<Address> {
  await pause()
  const lesson = versions.flatMap((v) => lessonsOf(v.content)).find((l) => l.key === key)
  if (!lesson?.video) throw new Error(`no video for ${key}`)
  return { url: lesson.video, expires_at: new Date(Date.now() + 15 * 60_000).toISOString() }
}

/** A number below `bound`, as the crate's `Random` gives one. */
export const random = (bound: number) => Math.floor(Math.random() * bound)

export async function start(quiz: string): Promise<Attempt> {
  await pause()
  const pool = quizzesOf(published.content).find((q) => q.key === quiz)!
  const attempt: Attempt = {
    id: attempts.length + 1,
    enrollment: 1,
    quiz,
    version: 1,
    number: attempts.filter((a) => a.quiz === quiz).length + 1,
    honor_code_accepted_at: now(),
    started_at: now(),
    submitted_at: null,
    questions: drawQuestions(pool, random),
    saved: [],
    outcome: null,
  }
  attempts.push(attempt)
  return structuredClone(attempt)
}

export function attempt(id: number): Attempt {
  return structuredClone(attempts.find((a) => a.id === id)!)
}

/** Keeps what was chosen so far on an open attempt, as a handler over `enrollments::save` would. */
export async function saveAnswers(sent: Attempt, answers: Answer[]): Promise<Attempt> {
  await pause()
  const attempt = attempts.find((a) => a.id === sent.id)!
  if (attempt.outcome) throw refused('attempt', 'submitted', 'was submitted')
  attempt.saved = structuredClone(answers)
  return structuredClone(attempt)
}

export async function submit(sent: Attempt, answers: Answer[]): Promise<Attempt> {
  await pause()
  const attempt = attempts.find((a) => a.id === sent.id)!
  const pool = quizzesOf(published.content).find((q) => q.key === attempt.quiz)!
  // Throws the crate's refusal for an answer that is none of the attempt's.
  attempt.outcome = gradeAnswers(
    pool,
    attempt.questions.map((q) => q.key),
    answers,
  )
  attempt.submitted_at = now()
  attempt.saved = []
  return structuredClone(attempt)
}

export async function claim(holder: string): Promise<Certificate> {
  await pause()
  const state = progress()
  if (state.status !== 'claimable') throw refused('enrollment', 'below_passing', 'does not certify')
  const issued = today()
  claimed = {
    id: 1,
    number: drawNumber(),
    enrollment: 1,
    learner: 'you',
    holder,
    course: 1,
    version: 1,
    title: published.content.title,
    grade: Math.round(state.grade * 10) / 10,
    issued_on: issued,
    expires_on: expiryOf(issued, published.content.settings.valid_for_months),
    listed_at: null,
    revoked_at: null,
    revocation: null,
  }
  return structuredClone(claimed)
}

export async function list(certificate: Certificate, agree: boolean): Promise<Certificate> {
  await pause()
  const changed = { ...certificate, listed_at: agree ? (certificate.listed_at ?? now()) : null }
  if (claimed?.id === certificate.id) claimed = changed
  return structuredClone(changed)
}

// The public registry.
const fold = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

function everyListed(): Certificate[] {
  return [...listed, ...(claimed ? [claimed] : [])].filter(
    (c) => c.listed_at && validityOf(c, today()) === 'valid',
  )
}

export async function search({ text, offset, limit }: Search): Promise<Listed> {
  await pause()
  const number = parseNumber(text)
  const found = everyListed()
    .filter((c) => (number ? c.number === number : fold(c.holder).includes(fold(text))))
    .sort((a, b) => a.holder.localeCompare(b.holder))
  return {
    listings: found.slice(offset, offset + limit).map(({ number, holder, title, issued_on, expires_on }) => ({
      number,
      holder,
      title,
      issued_on,
      expires_on,
    })),
    total: found.length,
  }
}

export async function verify(number: string): Promise<Verification | null> {
  await pause()
  const found = [...listed, ...(claimed ? [claimed] : [])].find((c) => c.number === number)
  if (!found) return null
  const validity = validityOf(found, today())
  return {
    number,
    validity,
    title: found.title,
    issued_on: found.issued_on,
    expires_on: found.expires_on,
    holder: found.listed_at && validity !== 'revoked' ? found.holder : null,
  }
}

// The editor's side.
export function summaries(): VersionSummary[] {
  return [...versions].reverse().map(({ number, content, created_at, published_at }) => ({
    number,
    title: content.title,
    created_at,
    published_at,
  }))
}

export const versionOf = (number: number): Version =>
  structuredClone(versions.find((v) => v.number === number)!)

/** The draft, when it is still as it was read: as `courses::edit` refuses a stale revision. */
function draftAt(revision: number): Version {
  const draft = versions.find((v) => v.published_at == null)
  if (!draft) throw refused('version', 'published', 'is published')
  if (draft.revision !== revision) throw refused('revision', 'stale', 'was saved since it was read')
  return draft
}

/** Makes one edit on the draft, as a handler over `courses::edit` would. */
export async function edit(change: Edit, revision: number): Promise<Version> {
  await pause()
  const draft = draftAt(revision)
  const next = applyEdit(draft.content, change)
  if (!next) {
    const invalid = editRefusal(draft.content, change)
    throw invalid ? refused(invalid.part, invalid.code, 'is refused') : new Error('nothing of that key')
  }
  draft.content = next
  draft.revision++
  return structuredClone(draft)
}

export async function details(change: CourseDetails, revision: number): Promise<Version> {
  await pause()
  const draft = draftAt(revision)
  const next = { ...draft.content, ...structuredClone(change) }
  const invalid = checkContent(next)
  if (invalid) throw refused(invalid.part, invalid.code, 'is refused')
  draft.content = next
  draft.revision++
  return structuredClone(draft)
}

export async function publish(revision: number): Promise<Version> {
  await pause()
  const draft = draftAt(revision)
  const invalid = publishFaults(draft.content)[0]
  if (invalid) throw refused(invalid.part, invalid.code, 'is refused')
  draft.published_at = now()
  return structuredClone(draft)
}

// The coverage's side: Notes lists its features, each with a fingerprint
// that changes whenever the feature does, and the lessons of the published
// version cover some of them. Since they were linked, sharing changed and
// tags were folded into writing.
const features: Feature[] = [
  { key: 'notes/write.feature', title: 'Write a note', fingerprint: 'w2' },
  { key: 'notes/search.feature', title: 'Find a note', fingerprint: 's1' },
  { key: 'notes/share.feature', title: 'Share a note', fingerprint: 'h2' },
  { key: 'notes/export.feature', title: 'Export a note', fingerprint: 'e1' },
]
const lessons: LessonFeatures[] = [
  {
    lesson: 'writing',
    title: 'Writing a note',
    features: [
      { feature: 'notes/tags.feature', fingerprint: 't1', title: 'Tag a note' },
      { feature: 'notes/write.feature', fingerprint: 'w2', title: 'Write a note' },
    ],
  },
  {
    lesson: 'sharing',
    title: 'Sharing a note',
    features: [{ feature: 'notes/share.feature', fingerprint: 'h1', title: 'Share a note' }],
  },
]

export const coverage = (): Coverage => coverageOf(lessons, features)

export async function confirm(key: string): Promise<Coverage> {
  await pause()
  const lesson = lessons.find((l) => l.lesson === key)!
  const listed = new Map(features.map((f) => [f.key, f]))
  lesson.features = lesson.features.flatMap((l) => {
    const feature = listed.get(l.feature)
    return feature ? [{ feature: feature.key, fingerprint: feature.fingerprint, title: feature.title }] : []
  })
  return coverage()
}
