// A course's versions and syllabus, read as the crate writes them.

import type { Content, Item, Lesson, Quiz, Version } from './contract/types.js'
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

/** A moment the crate writes (RFC 3339), in milliseconds; null for none. */
export function parseMoment(text: string | null | undefined): number | null {
  if (!text || !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/.test(text)) return null
  const at = Date.parse(text)
  return Number.isNaN(at) ? null : at
}
