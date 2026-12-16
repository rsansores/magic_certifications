// magic_certifications_vue/core: what the crate serializes, typed, and what
// an editor and a learner work out from it — no framework.

export * from './contract/types.js'
export {
  LONGEST_TITLE,
  LONGEST_TEXT,
  LONGEST_KEY,
  LONGEST_VIDEO,
  MOST_ITEMS,
  MOST_QUESTIONS,
  FEWEST_CHOICES,
  MOST_CHOICES,
  MOST_ATTEMPTS,
  MOST_VALID_MONTHS,
  LONGEST_LEARNER,
  DEFAULT_SETTINGS,
} from './contract/limits.js'
export { INVALID_CODES } from './contract/codes.js'
export { checkContent, checkPublishable } from './check.js'
export type { Refusal } from './check.js'
export { newContent, isPublished, lessonsOf, quizzesOf, parseMoment } from './course.js'
export {
  percent,
  bestOf,
  finalGrade,
  reachableGrade,
  shownGrade,
  reaches,
  statusOf,
  canStart,
} from './grade.js'
export type { QuizStanding } from './grade.js'
