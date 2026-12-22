// One quiz, as its learner takes it: the honor code, accepted before every
// attempt; the questions the attempt drew, answered; the result, which says
// which were right and never which choices are; and the attempts left.
//
// It is given what the application read — where the learner stands on the
// quiz, and the attempt it shows: the open one to continue, or a submitted
// one — and the functions that write: `start`, `save` and `submit`, each
// calling the application, which reads again what it gave. It holds only
// what is not the server's: whether the honor code was accepted, the
// answers chosen so far, and the last refusal.

import { computed, ref, shallowRef, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Answer, Attempt, Invalid, QuizProgress } from '../core/contract/types.js'
import { choose as chooseIn, isChosen, markOf, savedAnswers, unansweredOf } from '../core/attempt.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

/** Where an attempt stands, as the learner sees it. */
export type AttemptPhase = 'honor_code' | 'resumable' | 'answering' | 'result' | 'spent'

export interface QuizAttemptOptions extends Speech {
  /** Starts an attempt, the honor code accepted: the application's handler over the crate's `enrollments::start`. The attempt started is then the one given. */
  start: () => Promise<unknown>
  /** Saves the answers chosen so far on the open attempt: the application's handler over the crate's `enrollments::save`. Without it, `save` does nothing. */
  save?: (attempt: Attempt, answers: Answer[]) => Promise<unknown>
  /** Submits the attempt with its answers: the application's handler over the crate's `enrollments::submit`. The attempt submitted is then the one given. */
  submit: (attempt: Attempt, answers: Answer[]) => Promise<unknown>
}

/** The answers that say something, as they are sent: those with a choice. */
const chosenOf = (answers: readonly Answer[]) => answers.filter((a) => a.choices.length > 0)

export function useQuizAttempt(
  quiz: MaybeRefOrGetter<QuizProgress>,
  attempt: MaybeRefOrGetter<Attempt | null | undefined>,
  options: QuizAttemptOptions,
) {
  const said = useSpeech(options)
  const { busy, refusal: answered, failed: workFailed, run } = useWork()
  const saver = useWork()
  /** Whether the learner accepted the honor code for the next attempt. */
  const accepted = ref(false)
  /** What the learner chose so far on the attempt given: plain values, replaced whole at each choice, and handed as they are to `save` and `submit`. */
  const answers = shallowRef<Answer[]>([])
  /** The answers as they were last read or saved, to tell whether any is not saved yet. */
  const kept = ref('[]')
  /** The submitted attempt whose result the learner left for the next. */
  const left = ref<number | null>(null)
  /** The honor code not accepted, said without asking the application. */
  const unaccepted = ref<Invalid | null>(null)

  /** The attempt given, when it is one of this quiz. */
  const given = computed(() => {
    const read = toValue(attempt)
    return read && read.quiz === toValue(quiz).quiz ? read : null
  })
  /** The attempt shown: the one given, unless it is the result the learner left. */
  const shown = computed(() => {
    const read = given.value
    return read && !(read.outcome && read.id === left.value) ? read : null
  })

  // Another quiz is another attempt.
  watch(
    () => toValue(quiz).quiz,
    () => {
      accepted.value = false
      left.value = null
      unaccepted.value = null
      answered.value = null
      saver.refusal.value = null
    },
  )

  // Another attempt is answered from what was saved on it. The same one
  // read again keeps what the learner chose since: a save of theirs, or
  // one made elsewhere, never takes a choice back.
  watch(
    () => (given.value ? `${given.value.id}:${given.value.outcome ? 'submitted' : 'open'}` : null),
    () => {
      answers.value = given.value ? savedAnswers(given.value) : []
      kept.value = JSON.stringify(chosenOf(answers.value))
      accepted.value = false
    },
    { immediate: true },
  )

  /** A submitted attempt given that the quiz's count does not hold yet: the application read the attempt, and not the progress again. */
  const uncounted = computed(() => {
    const last = given.value
    return last?.outcome && toValue(quiz).attempts < last.number ? last : null
  })
  /** The attempts that may still be submitted: the quiz's, less the one submitted that it does not count yet. */
  const attemptsLeft = computed(() => Math.max(0, toValue(quiz).attempts_left - (uncounted.value ? 1 : 0)))

  const phase = computed<AttemptPhase>(() => {
    if (shown.value) return shown.value.outcome ? 'result' : 'answering'
    const open = toValue(quiz).open
    if (open != null && open !== uncounted.value?.id) return 'resumable'
    return attemptsLeft.value > 0 ? 'honor_code' : 'spent'
  })

  /** Whether `start` would start one: the honor code accepted, an attempt left, nothing running. */
  const canStart = computed(() => phase.value === 'honor_code' && accepted.value && !busy.value)

  /** Starts an attempt — refused, without asking the application, until the honor code is accepted. Whether the application started one. */
  async function start(): Promise<boolean> {
    if (phase.value !== 'honor_code') return false
    if (!accepted.value) {
      answered.value = null
      unaccepted.value = { part: 'honor_code', code: 'honor_code', reason: 'is not accepted' }
      return false
    }
    unaccepted.value = null
    return (await run(async () => (await options.start(), true))) ?? false
  }

  /** Chooses `choice` for `question`: the only one of a single-choice question, toggled on a multiple-choice one. */
  function choose(question: string, choice: string): void {
    const asked = shown.value?.questions.find((q) => q.key === question)
    if (phase.value !== 'answering' || !asked) return
    answers.value = chooseIn(answers.value, asked, choice)
  }

  const chosen = (question: string, choice: string) => isChosen(answers.value, question, choice)
  /** The questions left without a choice, which count as wrong. */
  const unanswered = computed(() =>
    shown.value && !shown.value.outcome ? unansweredOf(shown.value, answers.value) : 0,
  )
  /** Whether the learner chose something that `save` has not sent yet. */
  const dirty = computed(
    () => phase.value === 'answering' && JSON.stringify(chosenOf(answers.value)) !== kept.value,
  )

  /**
   * Saves what was chosen so far on the open attempt, for the learner to
   * continue it where it was left: an application calls it when a choice
   * changes, when the page is left, or every so often while `dirty`.
   * Whether the application saved it; a save already running is not asked
   * again.
   */
  async function save(): Promise<boolean> {
    const current = shown.value
    const call = options.save
    if (phase.value !== 'answering' || !current || !call) return false
    const sent = chosenOf(answers.value)
    const saved = await saver.run(async () => (await call(current, sent), true))
    if (saved && shown.value?.id === current.id) kept.value = JSON.stringify(sent)
    return saved ?? false
  }

  /** Submits the attempt with the answers chosen. Whether the application submitted it. */
  async function submit(): Promise<boolean> {
    const current = shown.value
    if (phase.value !== 'answering' || !current) return false
    const sent = chosenOf(answers.value)
    return (await run(async () => (await options.submit(current, sent), true))) ?? false
  }

  /** Leaves a result for the honor code of the next attempt, which is accepted again. */
  function again(): void {
    if (phase.value !== 'result' || attemptsLeft.value === 0 || !shown.value) return
    left.value = shown.value.id
    accepted.value = false
  }

  const mark = (question: string) => (shown.value ? markOf(shown.value, question) : null)
  /** What the application refused last — a start, a submission, or a save — or the honor code not accepted. */
  const refusal = computed<Invalid | null>(() => unaccepted.value ?? answered.value ?? saver.refusal.value)
  const failed = computed(() => workFailed.value || saver.failed.value)

  return {
    accepted,
    attempt: shown,
    answers,
    attemptsLeft,
    phase,
    canStart,
    busy,
    saving: saver.busy,
    dirty,
    refusal,
    failed,
    unanswered,
    start,
    choose,
    chosen,
    save,
    submit,
    again,
    mark,
    ...said,
  }
}

export type QuizAttempt = ReturnType<typeof useQuizAttempt>
