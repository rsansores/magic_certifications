import { describe, expect, it } from 'vitest'
import attempt from './contract/fixtures/attempt.js'
import open from './contract/fixtures/open.js'
import invalid from './contract/fixtures/invalid.js'
import draft from './contract/fixtures/draft.js'
import type { Attempt, AskedQuestion, Content } from './contract/types.js'
import { blankAnswers, choose, isChosen, markOf, savedAnswers, unansweredOf } from './attempt.js'
import { holderRefusal } from './certificate.js'
import { checkContent, checkPublishable } from './check.js'
import {
  freshKey,
  minutesOf,
  newChoice,
  newLesson,
  newQuestion,
  newQuiz,
  newSection,
  sectionsOf,
} from './course.js'
import { formatDay, formatGrade, MESSAGES_EN, normalizeLocale, translator } from './i18n.js'
import { INVALID_CODES } from './contract/codes.js'
import { isAt, refusalOf } from './refusal.js'
import { pagesOf, searchOf, searchRefusal } from './registry.js'

const multiple: AskedQuestion = {
  key: 'colours',
  text: 'Which are colours?',
  multiple: true,
  choices: [
    { key: 'red', text: 'Red' },
    { key: 'blue', text: 'Blue' },
    { key: 'dog', text: 'Dog' },
  ],
}

describe('an attempt answered', () => {
  it('starts with every question unanswered', () => {
    const answers = blankAnswers(open as Attempt)
    expect(answers).toEqual([
      { question: 'q2', choices: [] },
      { question: 'q3', choices: [] },
    ])
    expect(unansweredOf(open as Attempt, answers)).toBe(2)
  })

  it('is continued from the answers saved on it, and read from its outcome once submitted', () => {
    expect(savedAnswers(open as Attempt)).toEqual([
      { question: 'q2', choices: ['yes'] },
      { question: 'q3', choices: [] },
    ])
    expect(savedAnswers({ ...(open as Attempt), saved: [] })).toEqual(blankAnswers(open as Attempt))
    expect(savedAnswers(attempt as Attempt)).toEqual(
      attempt.outcome!.answers.map(({ question, choices }) => ({ question, choices })),
    )
    // What the attempt does not ask or offer is left out.
    const stray = [
      { question: 'q2', choices: ['maybe', 'no'] },
      { question: 'q9', choices: ['yes'] },
    ]
    expect(savedAnswers({ ...(open as Attempt), saved: stray })[0]).toEqual({
      question: 'q2',
      choices: ['no'],
    })
  })

  it('takes one choice of a single-choice question, the last chosen', () => {
    const q = open.questions[0]!
    let answers = choose(blankAnswers(open as Attempt), q, 'yes')
    answers = choose(answers, q, 'no')
    expect(answers[0]).toEqual({ question: 'q2', choices: ['no'] })
    expect(isChosen(answers, 'q2', 'no')).toBe(true)
    expect(isChosen(answers, 'q2', 'yes')).toBe(false)
    expect(unansweredOf(open as Attempt, answers)).toBe(1)
  })

  it('toggles the choices of a multiple-choice question, in the order they are shown', () => {
    let answers = choose([], multiple, 'blue')
    answers = choose(answers, multiple, 'red')
    expect(answers).toEqual([{ question: 'colours', choices: ['red', 'blue'] }])
    answers = choose(answers, multiple, 'blue')
    expect(answers).toEqual([{ question: 'colours', choices: ['red'] }])
  })

  it('ignores a choice the question does not have', () => {
    expect(choose([], multiple, 'cat')).toEqual([])
  })

  it('reads how a submitted attempt marked each question, and nothing of an open one', () => {
    expect(markOf(attempt as Attempt, 'q1')).toEqual({ question: 'q1', choices: ['no'], right: false })
    expect(markOf(attempt as Attempt, 'q3')?.right).toBe(true)
    expect(markOf(open as Attempt, 'q2')).toBeNull()
  })
})

describe('a new part of a version', () => {
  it('takes a key none of its siblings has', () => {
    expect(freshKey('lesson', [{ key: 'lesson-1' }, { key: 'lesson-3' }])).toBe('lesson-2')
  })

  it('is refused only for what its editor has to write', () => {
    const content: Content = structuredClone(draft.content)
    const n = content.syllabus.length
    content.syllabus.push(newLesson(content))
    expect(checkContent(content)).toEqual({ part: `syllabus[${n}].title`, code: 'empty' })
    const lesson = content.syllabus[n]!
    lesson.title = 'Reports'
    expect(checkContent(content)).toBeNull()
    expect(checkPublishable(content)).toEqual({ part: `syllabus[${n}].video`, code: 'no_video' })
    if (lesson.kind === 'lesson') lesson.video = 'videos/reports.mp4'
    expect(checkPublishable(content)).toBeNull()

    content.syllabus.push(newQuiz(content))
    const quiz = content.syllabus[n + 1]!
    expect(quiz.key).toBe('quiz-1')
    quiz.title = 'Reports'
    expect(checkContent(content)).toEqual({ part: `syllabus[${n + 1}].questions[0].text`, code: 'empty' })
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    const question = quiz.questions[0]!
    question.text = 'Where are reports?'
    question.choices.forEach((c, i) => (c.text = `Choice ${i}`))
    expect(checkContent(content)).toBeNull()
    quiz.questions.push(newQuestion(quiz))
    expect(quiz.questions[1]!.key).toBe('question-2')
    expect(newChoice(question)).toEqual({ key: 'choice-3', text: '', correct: false })
  })
})

describe('a section of a syllabus', () => {
  it('is added with a key of its own and a title to write, and asks nothing else', () => {
    const content: Content = structuredClone(draft.content)
    const n = content.syllabus.length
    const before = sectionsOf(content).map((s) => s.key)
    const section = newSection(content)
    expect(section).toEqual({ kind: 'section', key: 'section-1', title: '' })
    content.syllabus.push(section)
    expect(checkContent(content)).toEqual({ part: `syllabus[${n}].title`, code: 'empty' })
    section.title = 'Closing'
    expect(checkContent(content)).toBeNull()
    expect(checkPublishable(content)).toBeNull()
    expect(sectionsOf(content).map((s) => s.key)).toEqual([...before, 'section-1'])
  })

  it('shows a video in whole minutes, one at least, none when its duration is not said', () => {
    expect([0, 1, 29, 89, 90, 372, 86_400].map(minutesOf)).toEqual([null, 1, 1, 1, 2, 6, 1440])
  })
})

describe('a refusal the application hands back', () => {
  it('is read when it is the crate’s', () => {
    expect(refusalOf(invalid)).toEqual(invalid)
    expect(refusalOf({ part: 'title', code: 'empty' })).toEqual({ part: 'title', code: 'empty', reason: '' })
  })

  it('is none when it is anything else', () => {
    for (const error of [
      new Error('down'),
      null,
      'empty',
      { part: 'title', code: 'nonsense' },
      { code: 'empty' },
    ])
      expect(refusalOf(error)).toBeNull()
  })

  it('is about a part and the parts inside it', () => {
    expect(isAt('syllabus[1].draws', 'syllabus[1]')).toBe(true)
    expect(isAt('syllabus[1]', 'syllabus')).toBe(true)
    expect(isAt('settings.attempts', 'settings')).toBe(true)
    expect(isAt('syllabus[10].key', 'syllabus[1]')).toBe(false)
    expect(isAt('titles', 'title')).toBe(false)
  })
})

describe('the public registry’s pages', () => {
  it('asks for a page as the crate’s Search reads it, bounded', () => {
    expect(searchOf(' ana ', 1)).toEqual({ text: 'ana', offset: 0, limit: 20 })
    expect(searchOf('', 3, 10)).toEqual({ text: '', offset: 20, limit: 10 })
    expect(searchOf('', 0, 500)).toEqual({ text: '', offset: 0, limit: 100 })
  })

  it('refuses a search, and a holder’s name, as the crate checks them', () => {
    expect(searchRefusal(' ana ')).toBeNull()
    expect(searchRefusal('')).toBeNull()
    expect(searchRefusal('a'.repeat(256))).toEqual({ part: 'search', code: 'too_long' })
    expect(searchRefusal('a\0')).toEqual({ part: 'search', code: 'character' })
    expect(holderRefusal('Ana Pérez')).toBeNull()
    expect(holderRefusal(' ')).toEqual({ part: 'holder', code: 'empty' })
    expect(holderRefusal('x'.repeat(256))).toEqual({ part: 'holder', code: 'too_long' })
  })

  it('counts at least one page', () => {
    expect(pagesOf(0)).toBe(1)
    expect(pagesOf(21)).toBe(2)
    expect(pagesOf(40, 20)).toBe(2)
  })
})

describe('the words', () => {
  const en = translator('en')

  it('words every code a refusal has', () => {
    for (const code of INVALID_CODES) expect(MESSAGES_EN[`invalid.${code}`], code).toBeTypeOf('string')
  })

  it('picks a plural’s form by the count, and writes numbers the locale’s way', () => {
    expect(en('quiz.attempts_left', { n: 1 })).toBe('1 attempt left')
    expect(en('quiz.attempts_left', { n: 2 })).toBe('2 attempts left')
    expect(translator('en')('registry.total', { n: 1200 })).toBe('1,200 certificates')
  })

  it('takes an application’s words over its own, by locale, then language, then English', () => {
    const t = translator('es-MX', {
      es: {
        'quiz.submit': 'Enviar',
        'quiz.attempts_left': { one: 'Te queda {n} intento', other: 'Te quedan {n} intentos' },
      },
      'es-MX': { 'quiz.start': 'Comenzar' },
      en: { 'quiz.again': 'Once more' },
    })
    expect(t('quiz.start')).toBe('Comenzar')
    expect(t('quiz.submit')).toBe('Enviar')
    expect(t('quiz.attempts_left', { n: 1 })).toBe('Te queda 1 intento')
    expect(t('quiz.again')).toBe('Once more')
    expect(t('quiz.right')).toBe('Right')
    expect(t('no.such.key')).toBe('no.such.key')
  })

  it('reads a locale as BCP 47 writes it', () => {
    expect(normalizeLocale('es_MX')).toBe('es-MX')
    expect(normalizeLocale(undefined)).toBe('en')
    expect(normalizeLocale('not a locale!')).toBe('en')
  })

  it('shows a grade with one decimal, and a day as the locale writes a date', () => {
    expect(formatGrade(83.33, 'en')).toBe('83.3')
    expect(formatGrade(79.96, 'en')).toBe('80.0')
    expect(formatGrade(80, 'es')).toBe('80,0')
    expect(formatDay('2029-12-05', 'en')).toBe('December 5, 2029')
    expect(formatDay('soon', 'en')).toBe('soon')
  })
})
