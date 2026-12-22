// magic_certifications_vue/core: what the crate serializes, typed, and what
// an editor and a learner work out from it — no framework.

export * from './contract/types.js'
export {
  LONGEST_TITLE,
  LONGEST_TEXT,
  LONGEST_KEY,
  LONGEST_VIDEO,
  LONGEST_DURATION,
  LONGEST_ADDRESS,
  MOST_ITEMS,
  MOST_QUESTIONS,
  FEWEST_CHOICES,
  MOST_CHOICES,
  MOST_ATTEMPTS,
  MOST_VALID_MONTHS,
  LONGEST_LEARNER,
  LONGEST_HOLDER,
  LONGEST_REASON,
  LONGEST_SEARCH,
  MOST_LISTED,
  DEFAULT_LISTED,
  LONGEST_FEATURE,
  LONGEST_FINGERPRINT,
  MOST_FEATURES,
  DEFAULT_SETTINGS,
} from './contract/limits.js'
export { INVALID_CODES } from './contract/codes.js'
export { checkContent, checkPublishable, publishFaults } from './check.js'
export type { Refusal } from './check.js'
export { applyEdit, placedEdit, editRefusal, partOf, questionPart, within } from './edit.js'
export type { Edit } from './edit.js'
export { drawQuestions, gradeAnswers, courseworkOf } from './preview.js'
export {
  newContent,
  isPublished,
  lessonsOf,
  quizzesOf,
  sectionsOf,
  minutesOf,
  parseMoment,
  freshKey,
  newLesson,
  newQuiz,
  newSection,
  newQuestion,
  newChoice,
} from './course.js'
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
export { parseNumber, validityOf, expiryOf, holderRefusal } from './certificate.js'
export { blankAnswers, savedAnswers, choose, isChosen, unansweredOf, markOf } from './attempt.js'
export { refusalOf, isAt } from './refusal.js'
export { coverageOf, linkedOf } from './coverage.js'
export { searchOf, pagesOf, searchRefusal, PAGE_SIZE } from './registry.js'
export type { Search } from './registry.js'
export { MESSAGES_EN, translator, normalizeLocale, formatGrade, formatDay } from './i18n.js'
export type { Message, MessageTable, Messages, Plural, Translate } from './i18n.js'
