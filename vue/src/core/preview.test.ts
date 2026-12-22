import { describe, expect, it } from 'vitest'
import coursework from './contract/fixtures/coursework.js'
import draft from './contract/fixtures/draft.js'
import preview from './contract/fixtures/preview.js'
import version from './contract/fixtures/version.js'
import { courseworkOf, drawQuestions, gradeAnswers } from './preview.js'
import { refusalOf } from './refusal.js'

/** What `random` answers, in order: the numbers the crate was given. */
const numbered = (numbers: readonly number[]) => {
  let next = 0
  return () => numbers[next++] ?? 0
}
const drawn = preview.asked.map((question) => question.key)

describe('drawQuestions', () => {
  it('draws the questions the crate draws from the same numbers, in its order', () => {
    expect(drawQuestions(preview.quiz, numbered(preview.numbers))).toEqual(preview.asked)
  })

  it('asks for a number below how many are left to draw from, once for each drawn', () => {
    const bounds: number[] = []
    drawQuestions(preview.quiz, (bound) => {
      bounds.push(bound)
      return 0
    })
    expect(bounds).toEqual([3, 2])
  })

  it('never says which choices are correct', () => {
    const asked = drawQuestions(preview.quiz, () => 0)
    expect(asked.map((q) => q.key)).toEqual(['q1', 'q2'])
    expect(JSON.stringify(asked)).not.toContain('correct')
  })

  it('draws the whole pool, and no more, of a draft that draws more than it holds', () => {
    const asked = drawQuestions({ ...preview.quiz, draws: 9 }, () => 0)
    expect(asked.map((q) => q.key)).toEqual(['q1', 'q2', 'q3'])
    expect(drawQuestions({ ...preview.quiz, questions: [] }, () => 0)).toEqual([])
  })
})

describe('gradeAnswers', () => {
  type Case = (typeof preview.cases)[number]
  const graded = (answers: Case['answers'], keys: readonly string[] = drawn) => {
    try {
      return { outcome: gradeAnswers(preview.quiz, keys, answers), refused: null }
    } catch (error) {
      const refusal = refusalOf(error)
      if (!refusal) throw error
      return { outcome: null, refused: { code: refusal.code, part: refusal.part } }
    }
  }

  it('grades and refuses as the crate does', () => {
    expect(preview.cases.length).toBeGreaterThan(5)
    preview.cases.forEach((each, i) =>
      expect([i, graded(each.answers, each.drawn)]).toEqual([
        i,
        { outcome: each.outcome, refused: each.refused },
      ]),
    )
    // Among them, a key drawn twice, which the crate asks once.
    const twice = preview.cases.filter((each) => new Set(each.drawn).size < each.drawn.length)
    expect(twice.length).toBeGreaterThan(0)
    for (const each of twice) expect(each.outcome?.score.asked).toBeLessThan(each.drawn.length)
  })

  it('refuses more answers than questions before it reads any', () => {
    const answers = ['q3', 'q2', 'q1'].map((question) => ({ question, choices: [] }))
    expect(graded(answers).refused).toEqual({ part: 'answers', code: 'too_many' })
  })

  it('refuses a choice chosen twice', () => {
    expect(graded([{ question: 'q3', choices: ['yes', 'yes'] }]).refused).toEqual({
      part: 'answers[0].choices[1]',
      code: 'no_choice',
    })
  })

  it('asks nothing of a key the pool does not hold', () => {
    expect(gradeAnswers(preview.quiz, ['q1', 'gone'], []).score).toEqual({ correct: 0, asked: 1 })
  })
})

describe('courseworkOf', () => {
  it('reads a version as its learner reads it, as the crate does', () => {
    expect(courseworkOf(version)).toEqual(coursework)
  })

  it('shows a draft without its questions', () => {
    const shown = courseworkOf(draft)
    expect(shown.version).toBe(draft.number)
    expect(shown.syllabus.map((step) => [step.kind, step.key])).toEqual(
      draft.content.syllabus.map((item) => [item.kind, item.key]),
    )
    expect(JSON.stringify(shown)).not.toContain('questions')
  })
})
