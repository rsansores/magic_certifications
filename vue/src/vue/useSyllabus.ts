// The syllabus of a course as its learner takes it (`Coursework`), each
// step beside where the learner stands on it (`Progress`): the lessons,
// which stay open whatever happens, and each quiz with its best, its
// attempts left and whether one can be started or continued; and the
// grade as a whole.

import { computed, toValue, type MaybeRefOrGetter } from 'vue'
import type {
  Coursework,
  Lesson,
  Progress,
  QuizOutline,
  QuizProgress,
  Status,
} from '../core/contract/types.js'
import { canStart } from '../core/grade.js'
import { useSpeech, type Speech } from './i18n.js'

/** Where a learner stands on a quiz. */
export type QuizState = 'not_taken' | 'open' | 'taken' | 'spent'

export type SyllabusRow =
  | { kind: 'lesson'; key: string; lesson: Lesson }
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
    return (toValue(coursework)?.syllabus ?? []).map((step): SyllabusRow => {
      if (step.kind === 'lesson') return { kind: 'lesson', key: step.key, lesson: step }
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
  /** The final grade, unrounded as the crate gives it; none before the progress is read. */
  const grade = computed(() => toValue(progress)?.grade ?? null)
  /** The grade that certifies. */
  const passing = computed(() => toValue(coursework)?.settings.passing_grade ?? null)
  return { rows, status, grade, passing, ...said }
}

export type Syllabus = ReturnType<typeof useSyllabus>
