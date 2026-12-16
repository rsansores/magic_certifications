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
const started: Attempt = { ...open, id: 1, number: 1 } as Attempt

function quizOf(progress: QuizProgress, host: { submitted?: Answer[][]; starts?: number } = {}) {
  const quiz = ref(progress)
  const scope = effectScope()
  const state = scope.run(() =>
    useQuizAttempt(quiz, {
      start: async () => {
        host.starts = (host.starts ?? 0) + 1
        return { ...structuredClone(started), number: quiz.value.attempts + 1 }
      },
      resume: async (id) => ({ ...(structuredClone(open) as Attempt), id }),
      submit: async (sent, answers) => {
        ;(host.submitted ??= []).push(answers)
        return { ...(attempt as Attempt), id: sent.id, number: sent.number }
      },
    }),
  )!
  return { quiz, state, host, scope }
}

describe('useQuizAttempt', () => {
  it('does not start an attempt before the honor code is accepted, and says so', async () => {
    const { state, host } = quizOf(fresh)
    expect(state.phase.value).toBe('honor_code')
    expect(state.attemptsLeft.value).toBe(3)
    expect(state.canStart.value).toBe(false)
    await state.start()
    expect(host.starts).toBeUndefined()
    expect(state.refusal.value).toMatchObject({ part: 'honor_code', code: 'honor_code' })
    expect(state.phase.value).toBe('honor_code')

    state.accepted.value = true
    expect(state.canStart.value).toBe(true)
    await state.start()
    expect(host.starts).toBe(1)
    expect(state.refusal.value).toBeNull()
    expect(state.phase.value).toBe('answering')
    expect(state.unanswered.value).toBe(2)
  })

  it('submits the choices chosen, then shows the result and one attempt fewer', async () => {
    const { state, host } = quizOf(fresh)
    state.accepted.value = true
    await state.start()
    state.choose('q2', 'yes')
    state.choose('q2', 'no')
    expect(state.chosen('q2', 'no')).toBe(true)
    expect(state.unanswered.value).toBe(1)
    const result = await state.submit()
    expect(host.submitted).toEqual([[{ question: 'q2', choices: ['no'] }]])
    expect(result?.outcome?.score).toEqual({ correct: 1, asked: 2 })
    expect(state.phase.value).toBe('result')
    expect(state.mark('q1')?.right).toBe(false)
    expect(state.attemptsLeft.value).toBe(2)
    state.choose('q2', 'yes')
    expect(state.chosen('q2', 'yes')).toBe(false)
  })

  it('asks for the honor code again before the next attempt, and keeps the count until the application reads it', async () => {
    const { quiz, state } = quizOf(fresh)
    state.accepted.value = true
    await state.start()
    await state.submit()
    state.again()
    expect(state.phase.value).toBe('honor_code')
    expect(state.accepted.value).toBe(false)
    // Not read again yet: one fewer than the application said.
    expect(state.attemptsLeft.value).toBe(2)
    // Read again once it counted: the application's count.
    quiz.value = { ...fresh, attempts: 1, attempts_left: 2, best: { correct: 1, asked: 2 } }
    expect(state.attemptsLeft.value).toBe(2)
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

  it('continues an attempt left open, with the same questions, without the honor code again', async () => {
    const { state, host } = quizOf({ ...fresh, attempts: 1, attempts_left: 2, open: 2 })
    expect(state.phase.value).toBe('resumable')
    await state.resume()
    expect(host.starts).toBeUndefined()
    expect(state.attempt.value?.id).toBe(2)
    expect(state.attempt.value?.questions.map((q) => q.key)).toEqual(['q2', 'q3'])
    expect(state.phase.value).toBe('answering')
  })

  it('says why the application refused, or that it failed', async () => {
    const quiz = ref(fresh)
    let answer: unknown = { part: 'quiz', code: 'attempts_spent', reason: 'no attempt is left' }
    const scope = effectScope()
    const state = scope.run(() =>
      useQuizAttempt(quiz, {
        start: () => Promise.reject(answer),
        resume: () => Promise.reject(answer),
        submit: () => Promise.reject(answer),
      }),
    )!
    state.accepted.value = true
    await state.start()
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
