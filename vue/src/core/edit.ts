// A draft edited part by part, as the crate edits it (`Content::add`, `set`,
// `remove`, `move_item`, `move_section`, `add_question`, `set_question`,
// `move_question`, `remove_question`): a lesson, a quiz, a section or a
// question added, replaced, moved or removed, each by its key, and what is
// left checked as the whole content is. An editor sends one edit, not the
// draft: what it would be is worked out here before anything is sent.

import { checkContent, type Refusal } from './check.js'
import type { Content, Item, Question, Quiz } from './contract/types.js'

/** One change to a draft's syllabus, named as the crate's function that makes it. */
export type Edit =
  | { op: 'add'; item: Item }
  | { op: 'set'; item: Item }
  | { op: 'remove'; key: string }
  | { op: 'move_item'; key: string; position: number; section: string | null }
  | { op: 'move_section'; key: string; position: number }
  | { op: 'add_question'; quiz: string; question: Question }
  | { op: 'set_question'; quiz: string; question: Question }
  | { op: 'move_question'; quiz: string; question: string; position: number }
  | { op: 'remove_question'; quiz: string; question: string }

/** A position as the crate takes one: a whole number from 0, no further than `most`. */
function placeOf(position: number, most: number): number {
  return Number.isFinite(position) ? Math.min(Math.max(0, Math.floor(position)), most) : most
}

/** `syllabus` with the questions of the quiz `key` as `change` leaves them; null when there is no such quiz, or `change` answers none. */
function inQuiz(
  syllabus: readonly Item[],
  key: string,
  change: (questions: Question[]) => Question[] | null,
): Item[] | null {
  const at = syllabus.findIndex((item) => item.kind === 'quiz' && item.key === key)
  const quiz = syllabus[at] as ({ kind: 'quiz' } & Quiz) | undefined
  const questions = quiz && change([...quiz.questions])
  return quiz && questions ? syllabus.map((item, i) => (i === at ? { ...quiz, questions } : item)) : null
}

/** The syllabus `edit` leaves, unchecked; null when it names what the syllabus has not. */
function editedSyllabus(syllabus: readonly Item[], edit: Edit): Item[] | null {
  const isSection = (item: Item) => item.kind === 'section'
  switch (edit.op) {
    case 'add':
      return [...syllabus, edit.item]
    case 'set': {
      const at = syllabus.findIndex((item) => item.key === edit.item.key)
      if (syllabus[at]?.kind !== edit.item.kind) return null
      return syllabus.map((item, i) => (i === at ? edit.item : item))
    }
    case 'remove': {
      const at = syllabus.findIndex((item) => item.key === edit.key)
      return at < 0 ? null : syllabus.filter((_, i) => i !== at)
    }
    case 'move_item': {
      const at = syllabus.findIndex((item) => item.key === edit.key)
      const moved = syllabus[at]
      if (!moved || isSection(moved)) return null
      const rest = syllabus.filter((_, i) => i !== at)
      let to = placeOf(edit.position, rest.length)
      if (edit.section != null) {
        const heading = rest.findIndex((item) => isSection(item) && item.key === edit.section)
        if (heading < 0) return null
        const next = rest.findIndex((item, i) => i > heading && isSection(item))
        const holds = (next < 0 ? rest.length : next) - heading - 1
        to = heading + 1 + placeOf(edit.position, holds)
      }
      return [...rest.slice(0, to), moved, ...rest.slice(to)]
    }
    case 'move_section': {
      const start = syllabus.findIndex((item) => isSection(item) && item.key === edit.key)
      if (start < 0) return null
      const next = syllabus.findIndex((item, i) => i > start && isSection(item))
      const end = next < 0 ? syllabus.length : next
      const rest = [...syllabus.slice(0, start), ...syllabus.slice(end)]
      // Where the section now at `position` starts, or the end.
      const sections = rest.flatMap((item, i) => (isSection(item) ? [i] : []))
      const to = sections[placeOf(edit.position, sections.length)] ?? rest.length
      return [...rest.slice(0, to), ...syllabus.slice(start, end), ...rest.slice(to)]
    }
    case 'add_question':
      return inQuiz(syllabus, edit.quiz, (questions) => [...questions, edit.question])
    case 'set_question':
      return inQuiz(syllabus, edit.quiz, (questions) => {
        const at = questions.findIndex((q) => q.key === edit.question.key)
        return at < 0 ? null : questions.map((q, i) => (i === at ? edit.question : q))
      })
    case 'move_question':
      return inQuiz(syllabus, edit.quiz, (questions) => {
        const at = questions.findIndex((q) => q.key === edit.question)
        if (at < 0) return null
        const [moved] = questions.splice(at, 1)
        questions.splice(placeOf(edit.position, questions.length), 0, moved as Question)
        return questions
      })
    case 'remove_question':
      return inQuiz(syllabus, edit.quiz, (questions) => {
        const at = questions.findIndex((q) => q.key === edit.question)
        return at < 0 ? null : questions.filter((_, i) => i !== at)
      })
    default:
      return null
  }
}

function edited(content: Content, edit: Edit): Content | null {
  const syllabus = editedSyllabus(content.syllabus, edit)
  return syllabus && { ...content, syllabus }
}

/**
 * `content` as `edit` leaves it — a new content, `content` untouched — or
 * null when the crate would not make the edit: it names a lesson, a quiz, a
 * section or a question the content has not, or what it leaves does not
 * check (`editRefusal` says where).
 *
 * `add` puts the item last. `set` replaces the item of the same key and
 * kind where it is, `set_question` the question of the same key. `remove`
 * takes one item off: a section alone, its lessons and quizzes staying
 * where they are. `move_item` moves a lesson or a quiz to `position`, from
 * 0, among the lessons and quizzes of `section`, or in the whole syllabus
 * when `section` is null — counted without the item, and no further than
 * the end. `move_section` moves a section with the lessons and quizzes it
 * heads before the section now at `position` among the others, or last.
 */
export function applyEdit(content: Content, edit: Edit): Content | null {
  const next = edited(content, edit)
  return next && checkContent(next) == null ? next : null
}

/**
 * `edit` as the crate takes it: a move's `position` the place its lesson,
 * quiz, section or question takes on `content` — a whole number from 0, as
 * the crate's functions count one, whatever was asked: before the first is
 * the first, past the last is the last, and a fraction is the place it
 * falls in. Any other edit, and one that names what the content has not, is
 * answered as it is. What an editor sends is this, so that no position
 * leaves it that the crate's types cannot hold.
 */
export function placedEdit(content: Content, edit: Edit): Edit {
  if (edit.op !== 'move_item' && edit.op !== 'move_section' && edit.op !== 'move_question') return edit
  const syllabus = editedSyllabus(content.syllabus, edit)
  if (!syllabus) return edit
  if (edit.op === 'move_item') {
    const at = syllabus.findIndex((item) => item.key === edit.key)
    const heading = edit.section == null ? -1 : syllabus.findIndex((item) => item.key === edit.section)
    return { ...edit, position: at - heading - 1 }
  }
  if (edit.op === 'move_section') {
    const sections = syllabus.filter((item) => item.kind === 'section')
    return { ...edit, position: sections.findIndex((item) => item.key === edit.key) }
  }
  const quiz = syllabus.find((item) => item.kind === 'quiz' && item.key === edit.quiz)
  const questions = quiz?.kind === 'quiz' ? quiz.questions : []
  return { ...edit, position: questions.findIndex((q) => q.key === edit.question) }
}

/**
 * Why the crate would refuse `content` as `edit` leaves it, at the part of
 * the content edited — `syllabus[6].title` for a lesson added seventh with
 * no title; null when it would not, and when the edit names what the content
 * has not, which `applyEdit` answers null for too.
 */
export function editRefusal(content: Content, edit: Edit): Refusal | null {
  const next = edited(content, edit)
  return next && checkContent(next)
}

/** The part of `content` the lesson, quiz or section `key` is — `syllabus[3]` — or null when it has none. */
export function partOf(content: Content, key: string): string | null {
  const at = content.syllabus.findIndex((item) => item.key === key)
  return at < 0 ? null : `syllabus[${at}]`
}

/** The part of `content` the question `question` of the quiz `quiz` is — `syllabus[3].questions[0]` — or null when it has none. */
export function questionPart(content: Content, quiz: string, question: string): string | null {
  const at = content.syllabus.findIndex((item) => item.key === quiz)
  const found = content.syllabus[at]
  if (found?.kind !== 'quiz') return null
  const asked = found.questions.findIndex((q) => q.key === question)
  return asked < 0 ? null : `syllabus[${at}].questions[${asked}]`
}

/**
 * The part of `refusal` inside `prefix`, as a form of that part names its
 * fields: `title` for `syllabus[3].title` within `syllabus[3]`,
 * `[0].text` for `syllabus[3].questions[0].text` within
 * `syllabus[3].questions`, and the empty text for `prefix` itself; null
 * when it is about another part — `syllabus[10].title` is not within
 * `syllabus[1]`.
 */
export function within(refusal: { part: string }, prefix: string): string | null {
  if (!refusal.part.startsWith(prefix)) return null
  const rest = refusal.part.slice(prefix.length)
  if (rest === '') return rest
  if (rest.startsWith('.')) return rest.slice(1)
  return rest.startsWith('[') ? rest : null
}
