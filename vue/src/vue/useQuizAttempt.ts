// One quiz, as its learner takes it: the honor code, accepted before every
// attempt; the questions the attempt drew, answered; the result, which says
// which were right and never which choices are; and the attempts left.
// An attempt left open stays open, with the same questions, and is
// continued without the honor code again: it was accepted as it started.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Answer, AttemptId, Attempt, QuizProgress } from '../core/contract/types.js'
import { blankAnswers, choose as chooseIn, isChosen, markOf, unansweredOf } from '../core/attempt.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

/** Where an attempt stands, as the learner sees it. */
export type AttemptPhase = 'honor_code' | 'resumable' | 'answering' | 'result' | 'spent'

export interface QuizAttemptOptions extends Speech {
  /** Starts an attempt, the honor code accepted: the application's handler over the crate's `enrollments::start`. */
  start: () => Promise<Attempt>
  /** Reads the attempt left open: the application's handler over the crate's `enrollments::attempt`. */
  resume: (id: AttemptId) => Promise<Attempt>
  /** Submits the attempt with its answers: the application's handler over the crate's `enrollments::submit`, answering the attempt submitted. */
  submit: (attempt: Attempt, answers: Answer[]) => Promise<Attempt>
}

export function useQuizAttempt(quiz: MaybeRefOrGetter<QuizProgress>, options: QuizAttemptOptions) {
  const said = useSpeech(options)
  const { busy, refusal, failed, run } = useWork()
  /** Whether the learner accepted the honor code for the next attempt. */
  const accepted = ref(false)
  const attempt = ref<Attempt | null>(null)
  const answers = ref<Answer[]>([])
  /** The last attempt submitted here, until the application's progress counts it. */
  const submitted = ref<Attempt | null>(null)

  // Another quiz is another attempt.
  watch(
    () => toValue(quiz).quiz,
    () => {
      attempt.value = null
      answers.value = []
      submitted.value = null
      accepted.value = false
      refusal.value = null
    },
  )

  /** The attempts that may still be submitted: the quiz's, less the one submitted here until the application reads it again. */
  const uncounted = computed(() => {
    const last = submitted.value
    return last != null && toValue(quiz).attempts < last.number ? last : null
  })
  const attemptsLeft = computed(() => Math.max(0, toValue(quiz).attempts_left - (uncounted.value ? 1 : 0)))

  const phase = computed<AttemptPhase>(() => {
    if (attempt.value) return attempt.value.outcome ? 'result' : 'answering'
    const open = toValue(quiz).open
    if (open != null && open !== uncounted.value?.id) return 'resumable'
    return attemptsLeft.value > 0 ? 'honor_code' : 'spent'
  })

  /** Whether `start` would start one: the honor code accepted, an attempt left, nothing running. */
  const canStart = computed(() => phase.value === 'honor_code' && accepted.value && !busy.value)

  function seat(started: Attempt | undefined): void {
    if (!started) return
    attempt.value = started
    answers.value = blankAnswers(started)
  }

  /** Starts an attempt — refused, without asking the application, until the honor code is accepted. */
  async function start(): Promise<void> {
    if (phase.value !== 'honor_code') return
    if (!accepted.value) {
      refusal.value = { part: 'honor_code', code: 'honor_code', reason: 'is not accepted' }
      return
    }
    seat(await run(options.start))
  }

  /** Continues the attempt left open. */
  async function resume(): Promise<void> {
    const open = toValue(quiz).open
    if (phase.value !== 'resumable' || open == null) return
    seat(await run(() => options.resume(open)))
  }

  /** Chooses `choice` for `question`: the only one of a single-choice question, toggled on a multiple-choice one. */
  function choose(question: string, choice: string): void {
    const asked = attempt.value?.questions.find((q) => q.key === question)
    if (phase.value !== 'answering' || !asked) return
    answers.value = chooseIn(answers.value, asked, choice)
  }

  const chosen = (question: string, choice: string) => isChosen(answers.value, question, choice)
  /** The questions left without a choice, which count as wrong. */
  const unanswered = computed(() => (attempt.value ? unansweredOf(attempt.value, answers.value) : 0))

  /** Submits the attempt; its result is the attempt the application answers. */
  async function submit(): Promise<Attempt | undefined> {
    const current = attempt.value
    if (phase.value !== 'answering' || !current) return undefined
    const sent = answers.value.filter((a) => a.choices.length > 0)
    const answered = await run(() => options.submit(current, sent))
    if (answered) {
      attempt.value = answered
      submitted.value = answered
    }
    return answered
  }

  /** Leaves a result for the honor code of the next attempt, which is accepted again. */
  function again(): void {
    if (phase.value !== 'result' || attemptsLeft.value === 0) return
    attempt.value = null
    answers.value = []
    accepted.value = false
  }

  const mark = (question: string) => (attempt.value ? markOf(attempt.value, question) : null)

  return {
    accepted,
    attempt,
    answers,
    attemptsLeft,
    phase,
    canStart,
    busy,
    refusal,
    failed,
    unanswered,
    start,
    resume,
    choose,
    chosen,
    submit,
    again,
    mark,
    ...said,
  }
}

export type QuizAttempt = ReturnType<typeof useQuizAttempt>
