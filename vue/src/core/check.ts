// What a version is checked against before it is written, as the crate
// checks it (`Content::check` and `Content::publish_faults`): the same
// bounds, in the same order, refused at the same part with the same code —
// so that an editor says what the server would refuse before it is sent.

import type { Content, InvalidCode, Question, Quiz } from './contract/types.js'
import {
  FEWEST_CHOICES,
  LONGEST_DURATION,
  LONGEST_KEY,
  LONGEST_TEXT,
  LONGEST_TITLE,
  LONGEST_VIDEO,
  MOST_ATTEMPTS,
  MOST_CHOICES,
  MOST_ITEMS,
  MOST_QUESTIONS,
  MOST_VALID_MONTHS,
} from './contract/limits.js'

/** Why a part of a version cannot be written: its path and the code. */
export interface Refusal {
  part: string
  code: InvalidCode
}

class Refused extends Error {
  constructor(readonly refusal: Refusal) {
    super(`${refusal.part}: ${refusal.code}`)
  }
}

function refuse(part: string, code: InvalidCode): never {
  throw new Refused({ part, code })
}

/** Characters as the crate counts them: Unicode scalar values. */
function length(text: string): number {
  return [...text].length
}

const BLANK = /^\p{White_Space}*$/u
const KEY = /^[a-z0-9][a-z0-9_-]*$/

/**
 * Why the crate's `check::text` refuses `value` at `part`: blank when
 * `required`, longer than `longest` characters, or holding U+0000; null when
 * it does not.
 */
export function textRefusal(part: string, value: string, longest: number, required: boolean): Refusal | null {
  if (required && BLANK.test(value)) return { part, code: 'empty' }
  if (length(value) > longest) return { part, code: 'too_long' }
  if (value.includes('\0')) return { part, code: 'character' }
  return null
}

function text(at: string, value: string, longest: number, required: boolean): void {
  const refusal = textRefusal(at, value, longest, required)
  if (refusal) throw new Refused(refusal)
}

function range(at: string, value: number, least: number, most: number): void {
  if (!Number.isInteger(value) || value < least || value > most) refuse(at, 'out_of_range')
}

function most(at: string, size: number, most: number): void {
  if (size > most) refuse(at, 'too_many')
}

function key(at: string, value: string, keys: Set<string>): void {
  const part = `${at}.key`
  if (value === '') refuse(part, 'empty')
  if (length(value) > LONGEST_KEY) refuse(part, 'too_long')
  if (!KEY.test(value)) refuse(part, 'key')
  if (keys.has(value)) refuse(part, 'duplicate_key')
  keys.add(value)
}

function question(at: string, q: Question, keys: Set<string>): void {
  key(at, q.key, keys)
  text(`${at}.text`, q.text, LONGEST_TEXT, true)
  const choices = `${at}.choices`
  most(choices, q.choices.length, MOST_CHOICES)
  if (q.choices.length < FEWEST_CHOICES) refuse(choices, 'too_few')
  const choiceKeys = new Set<string>()
  q.choices.forEach((choice, k) => {
    key(`${choices}[${k}]`, choice.key, choiceKeys)
    text(`${choices}[${k}].text`, choice.text, LONGEST_TITLE, true)
  })
  const correct = q.choices.filter((c) => c.correct).length
  if (correct === 0) refuse(choices, 'no_correct_choice')
  if (correct > 1 && !q.multiple) refuse(choices, 'single_choice')
}

function quiz(at: string, q: Quiz): void {
  text(`${at}.description`, q.description, LONGEST_TEXT, false)
  const questions = `${at}.questions`
  most(questions, q.questions.length, MOST_QUESTIONS)
  if (!Number.isInteger(q.draws) || q.draws < 1) refuse(`${at}.draws`, 'draws')
  if (q.draws > MOST_QUESTIONS) refuse(`${at}.draws`, 'out_of_range')
  const keys = new Set<string>()
  q.questions.forEach((each, j) => question(`${questions}[${j}]`, each, keys))
}

function checkAll(content: Content): void {
  text('title', content.title, LONGEST_TITLE, true)
  text('summary', content.summary, LONGEST_TEXT, false)
  range('settings.passing_grade', content.settings.passing_grade, 1, 100)
  range('settings.attempts', content.settings.attempts, 1, MOST_ATTEMPTS)
  range('settings.valid_for_months', content.settings.valid_for_months, 1, MOST_VALID_MONTHS)
  most('syllabus', content.syllabus.length, MOST_ITEMS)
  const keys = new Set<string>()
  content.syllabus.forEach((item, i) => {
    const at = `syllabus[${i}]`
    key(at, item.key, keys)
    text(`${at}.title`, item.title, LONGEST_TITLE, true)
    if (item.kind === 'lesson') {
      text(`${at}.description`, item.description, LONGEST_TEXT, false)
      text(`${at}.video`, item.video, LONGEST_VIDEO, false)
      range(`${at}.duration`, item.duration, 0, LONGEST_DURATION)
    } else if (item.kind === 'quiz') quiz(at, item)
  })
}

function first(check: () => void): Refusal | null {
  try {
    check()
    return null
  } catch (e) {
    if (e instanceof Refused) return e.refusal
    throw e
  }
}

/**
 * The first part of `content` that cannot be written as a version, a draft
 * or not, and why; null when it can be.
 */
export function checkContent(content: Content): Refusal | null {
  return first(() => checkAll(content))
}

/**
 * Every reason `content` cannot be published, as the crate's
 * `Content::publish_faults`: what `checkContent` refuses, alone — a content
 * that cannot be saved is read no further; otherwise a syllabus with no
 * quiz, then, in the order of the syllabus, each lesson with no video and
 * each quiz drawing more questions than its pool holds. None when it can be.
 */
export function publishFaults(content: Content): Refusal[] {
  const refused = checkContent(content)
  if (refused) return [refused]
  const faults: Refusal[] = []
  if (!content.syllabus.some((item) => item.kind === 'quiz'))
    faults.push({ part: 'syllabus', code: 'no_quiz' })
  content.syllabus.forEach((item, i) => {
    if (item.kind === 'lesson' && BLANK.test(item.video))
      faults.push({ part: `syllabus[${i}].video`, code: 'no_video' })
    if (item.kind === 'quiz' && item.draws > item.questions.length)
      faults.push({ part: `syllabus[${i}].draws`, code: 'draws' })
  })
  return faults
}

/** The first of `publishFaults(content)`: why `content` cannot be published; null when it can be. */
export function checkPublishable(content: Content): Refusal | null {
  return publishFaults(content)[0] ?? null
}
