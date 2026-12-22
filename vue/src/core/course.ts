// A course's versions and syllabus, read as the crate writes them.

import type { Choice, Content, Item, Lesson, Question, Quiz, Section, Version } from './contract/types.js'
import { DEFAULT_SETTINGS } from './contract/limits.js'

/** What a new version holds: its title, the default settings, no syllabus. */
export function newContent(title: string): Content {
  return { title, summary: '', settings: { ...DEFAULT_SETTINGS }, syllabus: [] }
}

/** Whether a version is published, and so never changes. */
export function isPublished(version: Version): boolean {
  return version.published_at != null
}

/** The lessons of a syllabus, in order. */
export function lessonsOf(content: Content): Lesson[] {
  return content.syllabus.flatMap((item: Item) => (item.kind === 'lesson' ? [item] : []))
}

/** The quizzes of a syllabus, in order. */
export function quizzesOf(content: Content): Quiz[] {
  return content.syllabus.flatMap((item: Item) => (item.kind === 'quiz' ? [item] : []))
}

/** The sections of a syllabus, in order. */
export function sectionsOf(content: Content): Section[] {
  return content.syllabus.flatMap((item: Item) => (item.kind === 'section' ? [item] : []))
}

/**
 * The whole minutes a video of `seconds` lasts, as a syllabus shows them: at
 * least one for any video timed, none (null) for one whose duration is not
 * said.
 */
export function minutesOf(seconds: number): number | null {
  return seconds > 0 ? Math.max(1, Math.round(seconds / 60)) : null
}

/** A moment the crate writes (RFC 3339), in milliseconds; null for none. */
export function parseMoment(text: string | null | undefined): number | null {
  if (!text || !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/.test(text)) return null
  const at = Date.parse(text)
  return Number.isNaN(at) ? null : at
}

/** The first of `prefix-1`, `prefix-2`… that none of `taken` has: a key the crate takes. */
export function freshKey(prefix: string, taken: readonly { key: string }[]): string {
  const keys = new Set(taken.map((t) => t.key))
  let n = 1
  while (keys.has(`${prefix}-${n}`)) n++
  return `${prefix}-${n}`
}

/** A choice to add to `question`: its key fresh, its text to write, not correct. */
export function newChoice(question: Question): Choice {
  return { key: freshKey('choice', question.choices), text: '', correct: false }
}

/** A question to add to `quiz`: single choice, with two choices to write, the first correct. */
export function newQuestion(quiz: Quiz): Question {
  return {
    key: freshKey('question', quiz.questions),
    text: '',
    multiple: false,
    choices: [
      { key: 'choice-1', text: '', correct: true },
      { key: 'choice-2', text: '', correct: false },
    ],
  }
}

/** A lesson to add to `content`: its key fresh, its title and video to write, its duration not said. */
export function newLesson(content: Content): Item {
  return {
    kind: 'lesson',
    key: freshKey('lesson', content.syllabus),
    title: '',
    description: '',
    video: '',
    duration: 0,
  }
}

/** A section to add to `content`: its key fresh, its title to write. */
export function newSection(content: Content): Item {
  return { kind: 'section', key: freshKey('section', content.syllabus), title: '' }
}

/** A quiz to add to `content`: its key fresh, one question to write, which each attempt asks. */
export function newQuiz(content: Content): Item {
  const quiz: Quiz = {
    key: freshKey('quiz', content.syllabus),
    title: '',
    description: '',
    draws: 1,
    questions: [],
  }
  quiz.questions.push(newQuestion(quiz))
  return { kind: 'quiz', ...quiz }
}
