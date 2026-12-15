import { describe, expect, it } from 'vitest'
import address from './contract/fixtures/address.js'
import courses from './contract/fixtures/courses.js'
import draft from './contract/fixtures/draft.js'
import invalid from './contract/fixtures/invalid.js'
import verdicts from './contract/fixtures/verdicts.js'
import version from './contract/fixtures/version.js'
import versions from './contract/fixtures/versions.js'
import { INVALID_CODES } from './contract/codes.js'
import { checkContent, checkPublishable } from './check.js'
import { isPublished, lessonsOf, newContent, parseMoment, quizzesOf } from './course.js'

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
    const all = [address, courses, draft, version, versions]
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

  it('takes a new version as a draft, and does not publish it', () => {
    const content = newContent('Using the app')
    expect(content.settings).toEqual({ passing_grade: 80, attempts: 3, valid_for_months: 36 })
    expect(checkContent(content)).toBeNull()
    expect(checkPublishable(content)).toEqual({ part: 'syllabus', code: 'no_quiz' })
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
