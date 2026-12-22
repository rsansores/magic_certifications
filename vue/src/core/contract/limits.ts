// Generated from magic_certifications by its test `the_package_knows_the_crates_bounds`: UPDATE_CONTRACT=1 rewrites it.

/** The longest title of a version, a lesson, a quiz or a section, and the longest text of a choice, in characters. */
export const LONGEST_TITLE = 255
/** The longest summary, description or question, in characters. */
export const LONGEST_TEXT = 10000
/** The longest key of a lesson, a quiz, a section, a question or a choice. */
export const LONGEST_KEY = 64
/** The longest name of a video, in characters. */
export const LONGEST_VIDEO = 1024
/** The most seconds a lesson says its video lasts. */
export const LONGEST_DURATION = 86400
/** The longest address a player reads a video at, in characters. */
export const LONGEST_ADDRESS = 4096
/** The most lessons, quizzes and sections a syllabus holds. */
export const MOST_ITEMS = 200
/** The most questions a quiz's pool holds. */
export const MOST_QUESTIONS = 500
/** The fewest choices a question has. */
export const FEWEST_CHOICES = 2
/** The most choices a question has. */
export const MOST_CHOICES = 10
/** The most attempts a quiz allows. */
export const MOST_ATTEMPTS = 10
/** The most months a certificate is valid. */
export const MOST_VALID_MONTHS = 120
/** The longest identifier of a learner, in characters. */
export const LONGEST_LEARNER = 255
/** The longest name of a certificate's holder, in characters. */
export const LONGEST_HOLDER = 255
/** The longest reason a certificate is revoked for, in characters. */
export const LONGEST_REASON = 1000
/** The longest text the public registry is searched for, in characters. */
export const LONGEST_SEARCH = 255
/** The most certificates a page of the public registry lists. */
export const MOST_LISTED = 100
/** How many certificates a page of the public registry lists unless the application asks for another number. */
export const DEFAULT_LISTED = 20
/** The longest key of a feature of the application, in characters. */
export const LONGEST_FEATURE = 1024
/** The longest fingerprint of a feature of the application, in characters. */
export const LONGEST_FINGERPRINT = 255
/** The most features the application lists, and a lesson covers. */
export const MOST_FEATURES = 10000
/** The settings of a version that sets none. */
export const DEFAULT_SETTINGS = { passing_grade: 80, attempts: 3, valid_for_months: 36 } as const
