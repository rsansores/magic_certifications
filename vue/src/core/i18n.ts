// The package's own words, in English, and how one is said: every message
// is a whole sentence, a whole phrase or a whole label, and a count picks
// its form by the locale's plural rules. They name no product and no
// industry: an application says its own things, in its own language,
// through `messages`, key by key.

import type { InvalidCode } from './contract/types.js'

/** A message that depends on a count `n`: one form per plural category the
 * locale uses (`Intl.PluralRules`), `other` always. */
export type Plural = { [K in Intl.LDMLPluralRule]?: string } & { other: string }
export type Message = string | Plural
export type MessageTable = Record<string, Message>
/** An application's words, by locale (`en`, `es`, `es-MX`…), each a table
 * of the keys it rewords. */
export type Messages = Partial<Record<string, MessageTable>>
/** A message by key: `params.n` picks a plural's form, and `{name}` is
 * replaced by `params.name`, a number written the locale's way. */
export type Translate = (key: string, params?: Record<string, string | number>) => string

const plural = (one: string, other: string): Plural => ({ one, other })

const invalid: Record<InvalidCode, string> = {
  empty: 'This cannot be empty.',
  too_long: 'This is too long.',
  character: 'This holds a character that is not allowed.',
  too_many: 'There are too many.',
  too_few: 'There are too few.',
  out_of_range: 'This is out of range.',
  key: 'A key is lowercase letters, digits, “-” and “_”, starting with a letter or a digit.',
  duplicate_key: 'Another one has this key.',
  no_correct_choice: 'No choice is marked correct.',
  single_choice: 'Only one choice can be correct unless several answers may be right.',
  draws: 'An attempt asks at least one question, and a course is published with no more than the quiz holds.',
  no_quiz: 'A course is published with at least one quiz.',
  no_video: 'A course is published once every lesson has its video.',
  published: 'This version is published: it never changes.',
  draft_open: 'A draft of this course is already open.',
  not_published: 'This course has no published version yet.',
  honor_code: 'Accept the honor code to start.',
  attempts_spent: 'No attempts are left.',
  attempt_open: 'An attempt of this quiz is already open.',
  submitted: 'This attempt was already submitted.',
  claimed: 'The certificate was already claimed.',
  failed: 'The grade that certifies can no longer be reached.',
  below_passing: 'The final grade does not certify yet.',
  not_asked: 'This attempt did not ask this question.',
  no_choice: 'This question has no such choice.',
  number: 'This is not a certificate number.',
  revoked: 'This certificate was revoked.',
  stale: 'This draft was saved since it was read. Read it again.',
}

/** The package's words, in English. */
export const MESSAGES_EN: MessageTable = {
  // Anything that went wrong that is not a refusal.
  'error.failed': 'It could not be done. Try again.',
  ...Object.fromEntries(Object.entries(invalid).map(([code, text]) => [`invalid.${code}`, text])),

  // The syllabus and a learner's progress.
  'syllabus.lesson': 'Lesson',
  'syllabus.quiz': 'Quiz',
  'syllabus.section': 'Section',
  'syllabus.minutes': '{n} min',
  'syllabus.seen': 'Seen',
  'syllabus.watch': 'Watch',
  'syllabus.take': 'Take the quiz',
  'syllabus.resume': 'Continue the quiz',
  'syllabus.draws': plural('{n} question per attempt', '{n} questions per attempt'),
  'syllabus.best': 'Best: {percent}',
  'syllabus.not_taken': 'Not taken yet',
  'syllabus.attempts_left': plural('{n} attempt left', '{n} attempts left'),
  'syllabus.spent': 'No attempts left',
  'syllabus.empty': 'This course has nothing to take yet.',
  'syllabus.progress': '{done} of {steps} done',

  // Where an enrollment stands.
  'status.not_started': 'Not started',
  'status.in_progress': 'In progress',
  'status.claimable': 'Certified: claim the certificate',
  'status.claimed': 'Certificate claimed',
  'status.failed': 'Not certified',

  // The video player.
  'player.loading': 'Loading the video…',
  'player.failed': 'The video could not be loaded.',
  'player.retry': 'Try again',

  // A quiz attempt.
  'quiz.honor_code':
    'I will answer this quiz on my own, without anyone’s help, and every answer I submit is mine.',
  'quiz.accept': 'I accept the honor code',
  'quiz.start': 'Start the attempt',
  'quiz.resume': 'Continue the attempt',
  'quiz.starting': 'Starting…',
  'quiz.attempts_left': plural('{n} attempt left', '{n} attempts left'),
  'quiz.spent': 'No attempts are left on this quiz.',
  'quiz.question': 'Question {n} of {total}',
  'quiz.single': 'Choose one answer.',
  'quiz.multiple': 'Choose every answer that is right.',
  'quiz.unanswered': plural(
    '{n} question is unanswered: it counts as wrong.',
    '{n} questions are unanswered: they count as wrong.',
  ),
  'quiz.submit': 'Submit',
  'quiz.submitting': 'Submitting…',
  'quiz.score': '{correct} of {asked} right: {percent}',
  'quiz.right': 'Right',
  'quiz.wrong': 'Wrong',
  'quiz.again': 'Try again',

  // The grade and the claim.
  'grade.final': 'Final grade',
  'grade.passing': '{passing} certifies',
  'grade.failed':
    'The grade that certifies can no longer be reached. The lessons stay open; taking the course again needs a new enrollment.',
  'claim.holder': 'Your name, as the certificate prints it',
  'claim.submit': 'Claim the certificate',
  'claim.claiming': 'Claiming…',

  // A certificate.
  'certificate.number': 'Certificate number',
  'certificate.holder': 'Holder',
  'certificate.course': 'Course',
  'certificate.issued_on': 'Issued on',
  'certificate.expires_on': 'Valid until',
  'certificate.listed': 'I agree to be published in the public registry',
  'certificate.revocation': 'Revoked: {reason}',
  'validity.valid': 'Valid',
  'validity.expired': 'Expired',
  'validity.revoked': 'Revoked',

  // The public registry.
  'registry.search': 'Search by name or number',
  'registry.total': plural('{n} certificate', '{n} certificates'),
  'registry.none': 'No certificate matches.',
  'registry.previous': 'Previous',
  'registry.next': 'Next',
  'registry.page': 'Page {page} of {pages}',
  'registry.verify': 'Certificate number',
  'registry.verify.submit': 'Verify',
  'registry.not_a_number': 'This is not a certificate number: check what was typed.',
  'registry.not_issued': 'No certificate has this number.',
  'registry.unlisted': 'Its holder chose not to be listed.',

  // The course editor.
  'editor.versions': 'Versions',
  'editor.version': 'Version {n}',
  'editor.draft': 'Draft',
  'editor.published': 'Published',
  'editor.read_only': 'This version is published: it never changes.',
  'editor.title': 'Title',
  'editor.summary': 'Summary',
  'editor.passing_grade': 'Grade that certifies',
  'editor.attempts': 'Attempts per quiz',
  'editor.valid_for_months': 'Months a certificate is valid',
  'editor.syllabus': 'Syllabus',
  'editor.add_lesson': 'Add a lesson',
  'editor.add_quiz': 'Add a quiz',
  'editor.add_section': 'Add a section',
  'editor.duration': 'Seconds the video lasts',
  'editor.key': 'Key',
  'editor.description': 'Description',
  'editor.video': 'Video',
  'editor.draws': 'Questions per attempt',
  'editor.questions': 'Questions',
  'editor.add_question': 'Add a question',
  'editor.question': 'Question',
  'editor.multiple': 'Several answers may be right',
  'editor.choices': 'Choices',
  'editor.add_choice': 'Add a choice',
  'editor.choice': 'Choice',
  'editor.choice_n': 'Choice {n}',
  'editor.correct': 'Correct',
  'editor.remove': 'Remove',
  'editor.up': 'Move up',
  'editor.down': 'Move down',
  'editor.publish': 'Publish',
  'editor.publishing': 'Publishing…',

  // How much of the application's features the videos cover.
  'coverage.share': '{percent}% of the features covered ({covered} of {listed})',
  'coverage.none_listed': 'The application lists no features to cover.',
  'coverage.stale': plural('{n} video may be out of date', '{n} videos may be out of date'),
  'coverage.changed': plural('A feature it shows changed:', 'Features it shows changed:'),
  'coverage.gone': plural('A feature it shows no longer exists:', 'Features it shows no longer exist:'),
  'coverage.confirm': 'The video is still right',
  'coverage.confirming': 'Confirming…',
  'coverage.uncovered': plural('{n} feature no video covers', '{n} features no video covers'),
  'coverage.covered': plural('{n} feature covered', '{n} features covered'),
  'coverage.lessons': plural('in {n} lesson', 'in {n} lessons'),
}

/** `locale` as BCP 47 writes it, `en` when it is none or not one. */
export function normalizeLocale(locale: string | undefined): string {
  if (!locale) return 'en'
  try {
    return Intl.getCanonicalLocales(locale.replace('_', '-'))[0] ?? 'en'
  } catch {
    return 'en'
  }
}

/** The tables a key is looked up in, first to last: the locale's, its
 * language's, English's, then the package's. */
function tablesOf(locale: string, messages: Messages | undefined): MessageTable[] {
  const language = locale.split('-')[0] ?? locale
  return [messages?.[locale], messages?.[language], messages?.en, MESSAGES_EN].filter(
    (t): t is MessageTable => t != null,
  )
}

/** How messages are said in `locale`, `messages` rewording the package's. */
export function translator(locale: string, messages?: Messages): Translate {
  const tables = tablesOf(locale, messages)
  const rules = new Intl.PluralRules(locale)
  const numbers = new Intl.NumberFormat(locale)
  return (key, params = {}) => {
    const message = tables.map((t) => t[key]).find((m) => m != null)
    if (message == null) return key
    const n = params.n
    const text =
      typeof message === 'string'
        ? message
        : (message[typeof n === 'number' ? rules.select(n) : 'other'] ?? message.other)
    return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
      const value = params[name]
      if (value == null) return whole
      return typeof value === 'number' ? numbers.format(value) : value
    })
  }
}

/** A grade as it is shown in `locale`: one decimal, `83.3`. */
export function formatGrade(grade: number, locale: string): string {
  return new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(
    Math.round(grade * 10) / 10,
  )
}

/** A day the crate writes (`YYYY-MM-DD`) as `locale` writes a date; as written when it is not one. */
export function formatDay(day: string, locale: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(day)
  if (!match) return day
  const at = Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]))
  return new Intl.DateTimeFormat(locale, { dateStyle: 'long', timeZone: 'UTC' }).format(at)
}
