import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import attempt from '../core/contract/fixtures/attempt.js'
import open from '../core/contract/fixtures/open.js'
import type { Answer, Attempt, QuizProgress } from '../core/contract/types.js'
import { useQuizAttempt } from './useQuizAttempt.js'

const fresh: QuizProgress = {
  quiz: 'basics',
  title: 'The basics',
  attempts: 0,
  attempts_left: 3,
  best: null,
  open: null,
}
const started: Attempt = { ...(open as Attempt), id: 1, number: 1, saved: [] }
const submitted = (sent: Attempt): Attempt => ({ ...(attempt as Attempt), id: sent.id, number: sent.number })

// An application as it wires the composable: it holds what it read, and
// each write reads it again.
function quizOf(progress: QuizProgress, given: Attempt | null = null) {
  const quiz = ref(progress)
  const shown = ref<Attempt | null | undefined>(given)
  const host = { starts: 0, saved: [] as Answer[][], submitted: [] as Answer[][] }
  const scope = effectScope()
  const state = scope.run(() =>
    useQuizAttempt(quiz, shown, {
      start: async () => {
        host.starts++
        const number = quiz.value.attempts + 1
        shown.value = { ...structuredClone(started), id: number, number }
      },
      save: async (_, answers) => {
        host.saved.push(answers)
      },
      submit: async (sent, answers) => {
        host.submitted.push(answers)
        shown.value = submitted(sent)
      },
    }),
  )!
  return { quiz, shown, state, host, scope }
}

describe('useQuizAttempt', () => {
  it('does not start an attempt before the honor code is accepted, and says so', async () => {
    const { state, host } = quizOf(fresh)
    expect(state.phase.value).toBe('honor_code')
    expect(state.attemptsLeft.value).toBe(3)
    expect(state.canStart.value).toBe(false)
    expect(await state.start()).toBe(false)
    expect(host.starts).toBe(0)
    expect(state.refusal.value).toMatchObject({ part: 'honor_code', code: 'honor_code' })
    expect(state.phase.value).toBe('honor_code')

    state.accepted.value = true
    expect(state.canStart.value).toBe(true)
    expect(await state.start()).toBe(true)
    expect(host.starts).toBe(1)
    expect(state.refusal.value).toBeNull()
    expect(state.phase.value).toBe('answering')
    expect(state.unanswered.value).toBe(2)
  })

  it('shows nothing of an attempt the application has not given', async () => {
    const quiz = ref(fresh)
    const state = effectScope().run(() =>
      useQuizAttempt(quiz, undefined, { start: async () => started, submit: async () => attempt }),
    )!
    state.accepted.value = true
    expect(await state.start()).toBe(true)
    // What `start` answered is the application's to give: nothing is kept of it here.
    expect(state.attempt.value).toBeNull()
    expect(state.phase.value).toBe('honor_code')
  })

  it('submits the choices chosen, then shows the result and one attempt fewer', async () => {
    const { state, host } = quizOf(fresh)
    state.accepted.value = true
    await state.start()
    state.choose('q2', 'yes')
    state.choose('q2', 'no')
    expect(state.chosen('q2', 'no')).toBe(true)
    expect(state.unanswered.value).toBe(1)
    expect(await state.submit()).toBe(true)
    await nextTick()
    expect(host.submitted).toEqual([[{ question: 'q2', choices: ['no'] }]])
    expect(state.attempt.value?.outcome?.score).toEqual({ correct: 1, asked: 2 })
    expect(state.phase.value).toBe('result')
    expect(state.mark('q1')?.right).toBe(false)
    expect(state.attemptsLeft.value).toBe(2)
    expect(state.unanswered.value).toBe(0)
    // A result shows what was chosen, and takes no other choice.
    expect(state.chosen('q1', 'no')).toBe(true)
    state.choose('q1', 'yes')
    expect(state.chosen('q1', 'yes')).toBe(false)
  })

  it('asks for the honor code again before the next attempt, and keeps the count until the application reads it', async () => {
    const { quiz, state } = quizOf(fresh)
    state.accepted.value = true
    await state.start()
    await state.submit()
    state.again()
    expect(state.phase.value).toBe('honor_code')
    expect(state.accepted.value).toBe(false)
    expect(state.attempt.value).toBeNull()
    // Not read again yet: one fewer than the application said.
    expect(state.attemptsLeft.value).toBe(2)
    // Read again once it counted: the application's count.
    quiz.value = { ...fresh, attempts: 1, attempts_left: 2, best: { correct: 1, asked: 2 } }
    expect(state.attemptsLeft.value).toBe(2)
    // The next attempt is the one shown, though the one left is given no more.
    state.accepted.value = true
    await state.start()
    expect(state.phase.value).toBe('answering')
    expect(state.attempt.value?.number).toBe(2)
  })

  it('offers no other attempt after the last', async () => {
    const { state } = quizOf({ ...fresh, attempts: 2, attempts_left: 1 })
    state.accepted.value = true
    await state.start()
    await state.submit()
    expect(state.attemptsLeft.value).toBe(0)
    state.again()
    expect(state.phase.value).toBe('result')
  })

  it('has nothing to start once the attempts are spent', () => {
    const { state } = quizOf({ ...fresh, attempts: 3, attempts_left: 0, best: { correct: 1, asked: 2 } })
    expect(state.phase.value).toBe('spent')
    expect(state.attemptsLeft.value).toBe(0)
  })

  it('says an attempt is left open until the application gives it, then continues it without the honor code', async () => {
    const { state, shown, host } = quizOf({ ...fresh, attempts: 1, attempts_left: 2, open: 2 }, null)
    expect(state.phase.value).toBe('resumable')
    shown.value = structuredClone(open) as Attempt
    await nextTick()
    expect(host.starts).toBe(0)
    expect(state.attempt.value?.id).toBe(2)
    expect(state.attempt.value?.questions.map((q) => q.key)).toEqual(['q2', 'q3'])
    expect(state.phase.value).toBe('answering')
  })

  it('shows a submitted attempt the application gives, as its result', () => {
    const { state } = quizOf(
      { ...fresh, attempts: 1, attempts_left: 2, best: { correct: 1, asked: 2 } },
      attempt as Attempt,
    )
    expect(state.phase.value).toBe('result')
    expect(state.attemptsLeft.value).toBe(2)
    expect(state.mark('q3')?.right).toBe(true)
  })

  it('takes no attempt of another quiz for this one’s', () => {
    const { state } = quizOf(fresh, { ...(open as Attempt), quiz: 'advanced' })
    expect(state.attempt.value).toBeNull()
    expect(state.phase.value).toBe('honor_code')
  })

  it('says why the application refused, or that it failed', async () => {
    let answer: unknown = { part: 'quiz', code: 'attempts_spent', reason: 'no attempt is left' }
    const state = effectScope().run(() =>
      useQuizAttempt(fresh, null, {
        start: () => Promise.reject(answer),
        submit: () => Promise.reject(answer),
      }),
    )!
    state.accepted.value = true
    expect(await state.start()).toBe(false)
    expect(state.refusal.value?.code).toBe('attempts_spent')
    expect(state.failed.value).toBe(false)
    answer = new Error('down')
    await state.start()
    expect(state.refusal.value).toBeNull()
    expect(state.failed.value).toBe(true)
  })

  it('starts afresh on another quiz', async () => {
    const { quiz, state } = quizOf(fresh)
    state.accepted.value = true
    await state.start()
    quiz.value = { ...fresh, quiz: 'advanced', title: 'Advanced' }
    await nextTick()
    expect(state.attempt.value).toBeNull()
    expect(state.accepted.value).toBe(false)
    expect(state.phase.value).toBe('honor_code')
  })
})

describe('the answers of an open attempt', () => {
  const standing: QuizProgress = { ...fresh, attempts: 1, attempts_left: 2, open: 2 }

  it('start from those saved on it', () => {
    const { state } = quizOf(standing, open as Attempt)
    expect(state.phase.value).toBe('answering')
    expect(state.answers.value).toEqual([
      { question: 'q2', choices: ['yes'] },
      { question: 'q3', choices: [] },
    ])
    expect(state.chosen('q2', 'yes')).toBe(true)
    expect(state.unanswered.value).toBe(1)
    expect(state.dirty.value).toBe(false)
  })

  it('keep what the learner chose since, when the same attempt is read again', async () => {
    const { state, shown } = quizOf(standing, open as Attempt)
    state.choose('q2', 'no')
    state.choose('q3', 'yes')
    // Read again, as saved elsewhere meanwhile, or as it was.
    shown.value = { ...(open as Attempt), saved: [{ question: 'q3', choices: ['no'] }] }
    await nextTick()
    shown.value = structuredClone(open) as Attempt
    await nextTick()
    expect(state.chosen('q2', 'no')).toBe(true)
    expect(state.chosen('q3', 'yes')).toBe(true)
    expect(state.dirty.value).toBe(true)
  })

  it('are those of another attempt once another is given', async () => {
    const { state, shown } = quizOf(standing, open as Attempt)
    state.choose('q3', 'yes')
    shown.value = { ...(open as Attempt), id: 3, saved: [{ question: 'q3', choices: ['no'] }] }
    await nextTick()
    expect(state.answers.value).toEqual([
      { question: 'q2', choices: [] },
      { question: 'q3', choices: ['no'] },
    ])
    expect(state.dirty.value).toBe(false)
  })

  it('are saved through the application, as they are then, and are not dirty once they are', async () => {
    const { state, host } = quizOf(standing, open as Attempt)
    expect(await state.save()).toBe(true)
    state.choose('q3', 'no')
    expect(state.dirty.value).toBe(true)
    expect(await state.save()).toBe(true)
    expect(host.saved.at(-1)).toEqual([
      { question: 'q2', choices: ['yes'] },
      { question: 'q3', choices: ['no'] },
    ])
    expect(state.dirty.value).toBe(false)
    expect(host.submitted).toEqual([])
    expect(state.phase.value).toBe('answering')
    // What the application is handed is plain: it can be cloned, or sent, as it is.
    expect(structuredClone(host.saved.at(-1))).toEqual(host.saved.at(-1))
  })

  it('stay dirty when the application refuses to save them, and when one was chosen while it saved', async () => {
    let answer!: () => void
    const refused = { part: 'attempt', code: 'submitted', reason: 'was submitted' }
    const calls: Array<'held' | 'refused'> = ['held', 'refused']
    const state = effectScope().run(() =>
      useQuizAttempt(standing, open as Attempt, {
        start: async () => undefined,
        submit: async () => undefined,
        save: () =>
          calls.shift() === 'held'
            ? new Promise<void>((resolve) => (answer = resolve))
            : Promise.reject(refused),
      }),
    )!
    state.choose('q3', 'yes')
    const saving = state.save()
    expect(state.saving.value).toBe(true)
    // A save under way is not asked again.
    expect(await state.save()).toBe(false)
    state.choose('q3', 'no')
    answer()
    expect(await saving).toBe(true)
    expect(state.dirty.value).toBe(true)
    expect(await state.save()).toBe(false)
    expect(state.refusal.value?.code).toBe('submitted')
    expect(state.dirty.value).toBe(true)
  })

  it('are refused of the attempt they were saved on, and of no other: not of its result, nor of the next', async () => {
    const refused = { part: 'attempt', code: 'submitted', reason: 'was submitted' }
    const shown = ref<Attempt | null>(open as Attempt)
    const state = effectScope().run(() =>
      useQuizAttempt(standing, shown, {
        start: async () => undefined,
        submit: async () => undefined,
        save: () => Promise.reject(refused),
      }),
    )!
    state.choose('q3', 'yes')
    expect(await state.save()).toBe(false)
    expect(state.refusal.value?.code).toBe('submitted')
    // The attempt is given submitted: what its save was refused for is not about its result.
    shown.value = submitted(open as Attempt)
    await nextTick()
    expect(state.phase.value).toBe('result')
    expect(state.refusal.value).toBeNull()
    expect(state.failed.value).toBe(false)

    // A save that fails for anything else, then another attempt: nothing failed about it.
    const other = ref<Attempt | null>(open as Attempt)
    const failing = effectScope().run(() =>
      useQuizAttempt(standing, other, {
        start: async () => undefined,
        submit: async () => undefined,
        save: () => Promise.reject(new Error('offline')),
      }),
    )!
    failing.choose('q3', 'yes')
    await failing.save()
    expect(failing.failed.value).toBe(true)
    other.value = { ...(open as Attempt), id: (open as Attempt).id + 1 }
    await nextTick()
    expect(failing.failed.value).toBe(false)
  })

  it('are not refused by a save that lands once the attempt was submitted', async () => {
    let land!: (refusal: unknown) => void
    const refused = { part: 'attempt', code: 'submitted', reason: 'was submitted' }
    const shown = ref<Attempt | null>(open as Attempt)
    const state = effectScope().run(() =>
      useQuizAttempt(standing, shown, {
        start: async () => undefined,
        submit: async (sent) => {
          shown.value = submitted(sent)
        },
        save: () => new Promise<void>((_, reject) => (land = reject)),
      }),
    )!
    state.choose('q3', 'yes')
    const saving = state.save()
    expect(await state.submit()).toBe(true)
    await nextTick()
    expect(state.phase.value).toBe('result')
    land(refused)
    expect(await saving).toBe(false)
    expect(state.refusal.value).toBeNull()
    expect(state.failed.value).toBe(false)
  })

  it('are submitted once, and saved no more, when the application answers before it gives the attempt again', async () => {
    const shown = ref<Attempt | null>(open as Attempt)
    const host = { saved: 0, submitted: 0 }
    const state = effectScope().run(() =>
      useQuizAttempt(standing, shown, {
        start: async () => undefined,
        // It answers, and has not read the attempt again yet.
        submit: async () => void host.submitted++,
        save: async () => void host.saved++,
      }),
    )!
    state.choose('q3', 'yes')
    expect(state.canSubmit.value).toBe(true)
    expect(await state.submit()).toBe(true)
    expect(state.phase.value).toBe('answering')
    expect(state.canSubmit.value).toBe(false)
    expect(await state.submit()).toBe(false)
    expect(await state.save()).toBe(false)
    expect(host).toEqual({ saved: 0, submitted: 1 })
    // Given again as submitted, it is the result.
    shown.value = submitted(open as Attempt)
    await nextTick()
    expect(state.phase.value).toBe('result')
  })

  it('are not saved without a save of the application’s, nor once submitted', async () => {
    const bare = effectScope().run(() =>
      useQuizAttempt(standing, open as Attempt, {
        start: async () => undefined,
        submit: async () => undefined,
      }),
    )!
    bare.choose('q3', 'yes')
    expect(await bare.save()).toBe(false)
    const { state, host } = quizOf({ ...fresh, attempts: 1, attempts_left: 2 }, attempt as Attempt)
    expect(state.dirty.value).toBe(false)
    expect(await state.save()).toBe(false)
    expect(host.saved).toEqual([])
  })
})
