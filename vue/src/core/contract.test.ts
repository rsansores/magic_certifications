import { describe, expect, it } from 'vitest'
import address from './contract/fixtures/address.js'
import certificate from './contract/fixtures/certificate.js'
import { expiries, numbers, validities } from './contract/fixtures/certificates.js'
import listed from './contract/fixtures/listed.js'
import page from './contract/fixtures/page.js'
import verifications from './contract/fixtures/verifications.js'
import answers from './contract/fixtures/answers.js'
import attempt from './contract/fixtures/attempt.js'
import claimed from './contract/fixtures/claimed.js'
import grades from './contract/fixtures/grades.js'
import open from './contract/fixtures/open.js'
import progress from './contract/fixtures/progress.js'
import courses from './contract/fixtures/courses.js'
import coursework from './contract/fixtures/coursework.js'
import draft from './contract/fixtures/draft.js'
import invalid from './contract/fixtures/invalid.js'
import verdicts from './contract/fixtures/verdicts.js'
import version from './contract/fixtures/version.js'
import versions from './contract/fixtures/versions.js'
import { INVALID_CODES } from './contract/codes.js'
import { expiryOf, parseNumber, validityOf } from './certificate.js'
import { checkContent, checkPublishable, publishFaults } from './check.js'
import { isPublished, lessonsOf, newContent, parseMoment, quizzesOf } from './course.js'
import {
  bestOf,
  canStart,
  finalGrade,
  percent,
  reachableGrade,
  reaches,
  shownGrade,
  statusOf,
} from './grade.js'

// The fixtures are checked field for field against the generated types by
// the type-check (`satisfies`); here, what a type cannot say.

const MOMENT = /_at$/

function moments(value: unknown, key = ''): [string, unknown][] {
  if (Array.isArray(value)) return value.flatMap((v) => moments(v, key))
  if (value && typeof value === 'object') return Object.entries(value).flatMap(([k, v]) => moments(v, k))
  return MOMENT.test(key) && value != null ? [[key, value]] : []
}

describe('what the crate serializes', () => {
  it('writes every moment as RFC 3339, which the package reads', () => {
    const all = [address, attempt, claimed, courses, coursework, draft, open, progress, version, versions]
    expect(moments(all).length).toBeGreaterThan(8)
    for (const [key, value] of moments(all))
      expect([key, parseMoment(String(value))]).not.toEqual([key, null])
  })

  it('keeps the order of a syllabus, lessons and quizzes told apart by kind', () => {
    expect(version.content.syllabus.map((i) => [i.kind, i.key])).toEqual([
      ['lesson', 'welcome'],
      ['quiz', 'basics'],
    ])
    expect(lessonsOf(draft.content).map((l) => l.video)).toEqual(['videos/welcome.mp4'])
    expect(quizzesOf(draft.content).map((q) => q.key)).toEqual(['basics', 'advanced'])
  })

  it('numbers each writing of a version', () => {
    expect([draft.revision, version.revision].every((n) => Number.isInteger(n) && n >= 1)).toBe(true)
  })

  it('says which versions are published', () => {
    expect(isPublished(version)).toBe(true)
    expect(isPublished(draft)).toBe(false)
    expect(versions.map((v) => [v.number, v.published_at != null])).toEqual([
      [2, false],
      [1, true],
    ])
  })

  it('names the part and the code of a refusal', () => {
    expect([invalid.part, invalid.code]).toEqual(['title', 'empty'])
    expect(INVALID_CODES).toContain(invalid.code)
  })
})

describe('a version checked', () => {
  it('refuses what the crate refuses, at the same part, with the same code', () => {
    expect(verdicts.length).toBeGreaterThan(30)
    for (const verdict of verdicts) {
      expect([verdict.case, checkContent(verdict.content)]).toEqual([verdict.case, verdict.saved])
      expect([verdict.case, checkPublishable(verdict.content)]).toEqual([verdict.case, verdict.published])
    }
  })

  it('says every reason a version cannot be published, in the crate’s order', () => {
    for (const verdict of verdicts)
      expect([verdict.case, publishFaults(verdict.content)]).toEqual([verdict.case, verdict.faults])
    expect(verdicts.some((verdict) => verdict.faults.length > 1)).toBe(true)
    // What cannot be saved is read no further: that refusal, alone.
    for (const verdict of verdicts.filter((v) => v.saved))
      expect([verdict.case, verdict.faults]).toEqual([verdict.case, [verdict.saved]])
  })

  it('takes a new version as a draft, and does not publish it', () => {
    const content = newContent('Using the app')
    expect(content.settings).toEqual({ passing_grade: 80, attempts: 3, valid_for_months: 36 })
    expect(checkContent(content)).toBeNull()
    expect(checkPublishable(content)).toEqual({ part: 'syllabus', code: 'no_quiz' })
    expect(publishFaults(content)).toEqual([{ part: 'syllabus', code: 'no_quiz' }])
  })

  it('refuses a setting that is not a whole number', () => {
    const content = newContent('A')
    content.settings.attempts = 2.5
    expect(checkContent(content)).toEqual({ part: 'settings.attempts', code: 'out_of_range' })
  })

  it('counts a blank title by what Unicode calls a space, as the crate does', () => {
    expect(checkContent(newContent(' \n'))).toEqual({ part: 'title', code: 'empty' })
    // A byte order mark is no space to Unicode, though JavaScript trims it.
    expect(checkContent(newContent('﻿'))).toBeNull()
  })
})

describe('a moment', () => {
  it('reads as RFC 3339', () => {
    expect(parseMoment('2026-12-01T09:00:00Z')).toBe(Date.UTC(2026, 11, 1, 9))
    expect(parseMoment('2026-12-01T09:00:00.5+01:00')).toBe(Date.UTC(2026, 11, 1, 8, 0, 0, 500))
    for (const no of ['', '2026-12-01', 'yesterday', null, undefined]) expect(parseMoment(no)).toBeNull()
  })
})

describe('a learner', () => {
  it('is shown which questions were wrong, never a correct choice', () => {
    for (const shown of [attempt, open, progress, claimed]) {
      expect(JSON.stringify(shown)).not.toContain('"correct":true')
    }
    expect(JSON.stringify(coursework)).not.toContain('"correct"')
    expect(coursework.syllabus.map((s) => [s.kind, s.key])).toEqual([
      ['lesson', 'welcome'],
      ['quiz', 'basics'],
    ])
    for (const question of attempt.questions)
      for (const choice of question.choices) expect(Object.keys(choice)).toEqual(['key', 'text'])
    expect(attempt.outcome?.answers.map((m) => [m.question, m.right])).toEqual([
      ['q3', true],
      ['q1', false],
    ])
    expect(open.outcome).toBeNull()
    expect(answers.map((a) => a.question)).toEqual(['q2', 'q3'])
  })

  it('continues an open attempt from the answers saved on it, which a submitted one no longer has', () => {
    expect(open.saved).toEqual([{ question: 'q2', choices: ['yes'] }])
    expect(attempt.saved).toEqual([])
  })

  it('reads how far along an enrollment is, in steps', () => {
    expect([progress.done, progress.steps]).toEqual([2, 2])
    expect(progress.steps).toBe(coursework.syllabus.length)
  })

  it('reads where an enrollment stands', () => {
    expect([progress.status, progress.grade, progress.enrollment.grade]).toEqual(['in_progress', 50, null])
    expect([claimed.status, claimed.grade, claimed.enrollment.grade]).toEqual(['claimed', 83.3, 83.3])
    const quiz = progress.quizzes[0]!
    expect([quiz.attempts, quiz.attempts_left, quiz.open]).toEqual([1, 2, open.id])
    expect(canStart(quiz, progress.status)).toBe(false)
    expect(canStart({ ...quiz, open: null }, progress.status)).toBe(true)
    expect(canStart({ ...quiz, open: null, attempts_left: 0 }, progress.status)).toBe(false)
    expect(canStart({ ...quiz, open: null }, 'failed')).toBe(false)
    expect(canStart({ ...quiz, open: null }, 'claimed')).toBe(false)
  })
})

describe('the grade', () => {
  it('is worked out as the crate works it out, at every boundary', () => {
    expect(grades.length).toBeGreaterThan(10)
    for (const g of grades) {
      const bests = g.quizzes.map((q) => q.best)
      expect([g.case, shownGrade(finalGrade(bests))]).toEqual([g.case, g.grade])
      expect([g.case, shownGrade(reachableGrade(g.quizzes))]).toEqual([g.case, g.reachable])
      expect([g.case, statusOf(g.quizzes, g.passing, g.claimed)]).toEqual([g.case, g.status])
    }
  })

  it('is the best attempt of a quiz', () => {
    expect(bestOf([])).toBeNull()
    expect(
      bestOf([
        { correct: 1, asked: 4 },
        { correct: 3, asked: 4 },
        { correct: 3, asked: 4 },
      ]),
    ).toEqual({
      correct: 3,
      asked: 4,
    })
    expect(percent({ correct: 0, asked: 0 })).toBe(0)
  })

  it('is compared unrounded and shown with one decimal', () => {
    expect([shownGrade(79.96), reaches(79.96, 80)]).toEqual([80, false])
    expect(reaches(80, 80)).toBe(true)
  })
})

describe('a certificate', () => {
  it('reads a number as the crate reads it, as a person types it', () => {
    for (const [typed, number] of numbers) expect(parseNumber(typed), typed).toBe(number)
    expect(parseNumber(certificate.number)).toBe(certificate.number)
  })

  it('is valid to its last day, expired from the next, and revoked whatever the day', () => {
    for (const { today, expires_on, revoked, validity } of validities) {
      expect(
        validityOf({ expires_on, revoked_at: revoked ? '2027-01-01T00:00:00Z' : null }, today),
        today,
      ).toBe(validity)
    }
    expect(validityOf(certificate, certificate.issued_on)).toBe('valid')
  })

  it('expires on the day the crate says', () => {
    for (const [issuedOn, months, expiresOn] of expiries) expect(expiryOf(issuedOn, months)).toBe(expiresOn)
  })

  it('is paged for the application’s staff whole, with how many there are in all', () => {
    expect(page.certificates).toEqual([certificate])
    expect(page.total).toBeGreaterThan(page.certificates.length)
  })

  it('is listed and verified without its grade', () => {
    expect(listed.listings[0]).not.toHaveProperty('grade')
    for (const verification of verifications) expect(verification).not.toHaveProperty('grade')
    expect(verifications.map((v) => [v.validity, v.holder])).toEqual([
      ['valid', certificate.holder],
      ['valid', null],
      ['expired', certificate.holder],
      ['revoked', null],
    ])
  })
})
