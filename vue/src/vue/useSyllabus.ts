// The syllabus of a course as its learner takes it (`Coursework`), each
// step beside where the learner stands on it (`Progress`): the lessons,
// which stay open whatever happens, each with whether it was seen and how
// long its video lasts; each quiz with its best, its attempts left and
// whether one can be started or continued; the sections that head them,
// and the same steps grouped by section; which steps are done, where the
// learner goes on, and how far along the course is; and the grade as a
// whole.
//
// The progress is given as the application read it: `undefined` while it is
// not read yet, when nothing can be started; `null` when the learner has no
// enrollment, when the course is not started and every quiz can be; and the
// enrollment's `Progress` once there is one.

import { computed, toValue, type MaybeRefOrGetter } from 'vue'
import type {
  Coursework,
  Lesson,
  Progress,
  QuizOutline,
  QuizProgress,
  Section,
  Status,
} from '../core/contract/types.js'
import { minutesOf } from '../core/course.js'
import { canStart } from '../core/grade.js'
import { useSpeech, type Speech } from './i18n.js'

/** Where a learner stands on a quiz. */
export type QuizState = 'not_taken' | 'open' | 'taken' | 'spent'

export type SyllabusRow =
  | {
      kind: 'lesson'
      key: string
      lesson: Lesson
      /** Whether the learner has seen it; false before the progress is read. */
      seen: boolean
      /** Whether the step is done, as the crate counts it: a lesson is once seen. */
      done: boolean
      /** The whole minutes its video lasts; none when its duration is not said. */
      minutes: number | null
    }
  | { kind: 'section'; key: string; section: Section }
  | {
      kind: 'quiz'
      key: string
      quiz: QuizOutline
      /** Where the learner stands on it; none before the progress is read, and with no enrollment. */
      progress: QuizProgress | null
      state: QuizState
      /** Whether the step is done, as the crate counts it: an attempt submitted, whatever its grade; false before the progress is read. */
      done: boolean
      /** The attempts that may still be submitted: the version's with no enrollment; none before the progress is read. */
      attemptsLeft: number | null
      /** Whether an attempt can be started: one left, none open, the course neither claimed nor failed. With no enrollment, whether the version allows one. */
      canStart: boolean
      /** Whether an attempt is open and can be continued. */
      canResume: boolean
    }

/** A step to take: a lesson or a quiz, not the section that heads it. */
export type SyllabusStep = Exclude<SyllabusRow, { kind: 'section' }>

/** A section of the syllabus and its steps; `section` is none for the steps before the first. */
export interface SyllabusGroup {
  section: Section | null
  steps: SyllabusStep[]
}

function stateOf(progress: QuizProgress | null): QuizState {
  if (progress?.open != null) return 'open'
  if (progress && progress.attempts_left === 0) return 'spent'
  return progress?.best ? 'taken' : 'not_taken'
}

export function useSyllabus(
  coursework: MaybeRefOrGetter<Coursework | null | undefined>,
  progress: MaybeRefOrGetter<Progress | null | undefined>,
  options: Speech = {},
) {
  const said = useSpeech(options)
  /** Whether the learner has an enrollment: none (null) before the progress is read. */
  const enrolled = computed<boolean | null>(() => {
    const given = toValue(progress)
    return given === undefined ? null : given != null
  })
  /** Where the enrollment stands; none before the progress is read, and with no enrollment, which `enrolled` tells apart. */
  const status = computed<Status | null>(() => toValue(progress)?.status ?? null)
  const rows = computed<SyllabusRow[]>(() => {
    const quizzes = new Map((toValue(progress)?.quizzes ?? []).map((q) => [q.quiz, q]))
    const seen = new Set(toValue(progress)?.seen ?? [])
    const allowed = enrolled.value === false ? (toValue(coursework)?.settings.attempts ?? 0) : null
    return (toValue(coursework)?.syllabus ?? []).map((step): SyllabusRow => {
      if (step.kind === 'section')
        return { kind: 'section', key: step.key, section: { key: step.key, title: step.title } }
      if (step.kind === 'lesson')
        return {
          kind: 'lesson',
          key: step.key,
          lesson: step,
          seen: seen.has(step.key),
          done: seen.has(step.key),
          minutes: minutesOf(step.duration),
        }
      const quiz: QuizOutline = {
        key: step.key,
        title: step.title,
        description: step.description,
        draws: step.draws,
      }
      const standing = quizzes.get(step.key) ?? null
      const open = status.value === 'in_progress' || status.value === 'claimable'
      return {
        kind: 'quiz',
        key: step.key,
        quiz,
        progress: standing,
        state: stateOf(standing),
        done: (standing?.attempts ?? 0) > 0,
        attemptsLeft: standing?.attempts_left ?? allowed,
        canStart:
          allowed != null
            ? allowed > 0
            : standing != null && status.value != null && canStart(standing, status.value),
        canResume: standing?.open != null && open,
      }
    })
  })
  /** The steps under each section, in order; one group with no section when the syllabus has none. */
  const groups = computed<SyllabusGroup[]>(() => {
    const out: SyllabusGroup[] = []
    for (const row of rows.value) {
      if (row.kind === 'section') out.push({ section: row.section, steps: [] })
      else {
        if (out.length === 0) out.push({ section: null, steps: [] })
        out[out.length - 1]!.steps.push(row)
      }
    }
    return out
  })
  /** Where the learner goes on: the first lesson not seen, quiz never submitted that can be started, or quiz with an attempt to continue. A quiz submitted is not gone back to for the attempts it has left: taking it again is the learner's to choose. None before the progress is read, and once nothing is left. */
  const next = computed<SyllabusStep | null>(() =>
    enrolled.value == null
      ? null
      : (rows.value.find(
          (row): row is SyllabusStep =>
            (row.kind === 'lesson' && !row.done) ||
            (row.kind === 'quiz' && (row.canResume || (row.canStart && !row.done))),
        ) ?? null),
  )
  /** The final grade, with one decimal as the crate gives it: 0 with no enrollment; none before the progress is read. */
  const grade = computed(() => (enrolled.value === false ? 0 : (toValue(progress)?.grade ?? null)))
  /** The grade that certifies. */
  const passing = computed(() => toValue(coursework)?.settings.passing_grade ?? null)
  /** How many steps are done: the lessons seen and the quizzes with an attempt submitted, as the crate counts them; 0 without a progress. */
  const done = computed(() => toValue(progress)?.done ?? 0)
  /** How many steps the version has, its lessons and its quizzes: the progress's, or counted from the coursework without one. */
  const steps = computed(
    () => toValue(progress)?.steps ?? rows.value.filter((row) => row.kind !== 'section').length,
  )
  /** The steps done over the steps there are, from 0 to 100, a whole number rounded down; 0 of a version with no step. */
  const percent = computed(() => (steps.value === 0 ? 0 : Math.floor((100 * done.value) / steps.value)))
  return { rows, groups, next, enrolled, status, grade, passing, done, steps, percent, ...said }
}

export type Syllabus = ReturnType<typeof useSyllabus>
