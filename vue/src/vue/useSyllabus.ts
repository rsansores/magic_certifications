// The syllabus of a course as its learner takes it (`Coursework`), each
// step beside where the learner stands on it (`Progress`): the lessons,
// which stay open whatever happens, each with whether it was seen and how
// long its video lasts; each quiz with its best, its attempts left and
// whether one can be started or continued; the sections that head them,
// and the same steps grouped by section; and the grade as a whole.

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
      /** The whole minutes its video lasts; none when its duration is not said. */
      minutes: number | null
    }
  | { kind: 'section'; key: string; section: Section }
  | {
      kind: 'quiz'
      key: string
      quiz: QuizOutline
      /** Where the learner stands on it; none before the progress is read. */
      progress: QuizProgress | null
      state: QuizState
      /** Whether an attempt can be started: one left, none open, the course neither claimed nor failed. */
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
  const status = computed<Status | null>(() => toValue(progress)?.status ?? null)
  const rows = computed<SyllabusRow[]>(() => {
    const quizzes = new Map((toValue(progress)?.quizzes ?? []).map((q) => [q.quiz, q]))
    const seen = new Set(toValue(progress)?.seen ?? [])
    return (toValue(coursework)?.syllabus ?? []).map((step): SyllabusRow => {
      if (step.kind === 'section')
        return { kind: 'section', key: step.key, section: { key: step.key, title: step.title } }
      if (step.kind === 'lesson')
        return {
          kind: 'lesson',
          key: step.key,
          lesson: step,
          seen: seen.has(step.key),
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
        canStart: standing != null && status.value != null && canStart(standing, status.value),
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
  /** The first lesson not seen, or quiz with an attempt to start or continue: where the learner goes on; none before the progress is read. */
  const next = computed<SyllabusStep | null>(() =>
    toValue(progress) == null
      ? null
      : (rows.value.find(
          (row): row is SyllabusStep =>
            (row.kind === 'lesson' && !row.seen) || (row.kind === 'quiz' && (row.canStart || row.canResume)),
        ) ?? null),
  )
  /** The final grade, unrounded as the crate gives it; none before the progress is read. */
  const grade = computed(() => toValue(progress)?.grade ?? null)
  /** The grade that certifies. */
  const passing = computed(() => toValue(coursework)?.settings.passing_grade ?? null)
  return { rows, groups, next, status, grade, passing, ...said }
}

export type Syllabus = ReturnType<typeof useSyllabus>
