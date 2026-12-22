import { describe, expect, it } from 'vitest'
import edits from './contract/fixtures/edits.js'
import { checkContent } from './check.js'
import type { Content, Item } from './contract/types.js'
import { applyEdit, editRefusal, partOf, placedEdit, questionPart, within, type Edit } from './edit.js'

const content: Content = edits.content
const lesson = (key: string, title = 'Lesson'): Item => ({
  kind: 'lesson',
  key,
  title,
  description: '',
  video: '',
  duration: 0,
})
const keys = (edited: Content | null) => edited?.syllabus.map((item) => item.key) ?? null

describe('applyEdit', () => {
  it('leaves a draft as the crate leaves it, edit by edit, and refuses what the crate refuses', () => {
    expect(edits.edits.length).toBeGreaterThan(25)
    for (const each of edits.edits)
      expect([each.case, applyEdit(content, each.edit)]).toEqual([each.case, each.after])
    const ops = new Set(edits.edits.map((each) => each.edit.op))
    expect(ops.size).toBe(9)
  })

  it('never changes the content it is given', () => {
    const before = JSON.stringify(content)
    for (const each of edits.edits) applyEdit(content, each.edit)
    expect(JSON.stringify(content)).toBe(before)
    const added = applyEdit(content, { op: 'add', item: lesson('next') })!
    expect(added).not.toBe(content)
    expect(added.syllabus).not.toBe(content.syllabus)
  })

  it('leaves a content that checks, or none', () => {
    for (const each of edits.edits) {
      const after = applyEdit(content, each.edit)
      if (after) expect([each.case, checkContent(after)]).toEqual([each.case, null])
    }
  })

  it('counts a position without the item moved, and no further than the end', () => {
    const move = (key: string, position: number, section: string | null = null): Edit => ({
      op: 'move_item',
      key,
      position,
      section,
    })
    expect(keys(content)).toEqual(['welcome', 'start', 'orders', 'basics', 'further', 'recap'])
    expect(keys(applyEdit(content, move('welcome', 1)))).toEqual([
      'start',
      'welcome',
      'orders',
      'basics',
      'further',
      'recap',
    ])
    expect(keys(applyEdit(content, move('orders', 99, 'start')))).toEqual([
      'welcome',
      'start',
      'basics',
      'orders',
      'further',
      'recap',
    ])
    expect(keys(applyEdit(content, move('recap', 0, 'start')))).toEqual([
      'welcome',
      'start',
      'recap',
      'orders',
      'basics',
      'further',
    ])
  })
})

describe('editRefusal', () => {
  it('says where the crate would refuse an edit, in the content as edited', () => {
    expect(editRefusal(content, { op: 'add', item: lesson('welcome') })).toEqual({
      part: 'syllabus[6].key',
      code: 'duplicate_key',
    })
    expect(editRefusal(content, { op: 'set', item: lesson('orders', ' ') })).toEqual({
      part: 'syllabus[2].title',
      code: 'empty',
    })
    expect(editRefusal(content, { op: 'add', item: lesson('next') })).toBeNull()
  })

  it('says nothing of an edit that names what the content has not, which is not made either', () => {
    const gone: Edit = { op: 'remove', key: 'gone' }
    expect(applyEdit(content, gone)).toBeNull()
    expect(editRefusal(content, gone)).toBeNull()
  })

  it('agrees with applyEdit on every edit the crate judged', () => {
    for (const each of edits.edits)
      if (each.after) expect([each.case, editRefusal(content, each.edit)]).toEqual([each.case, null])
  })
})

describe('a part of a content', () => {
  it('is named by the key of its lesson, quiz or section', () => {
    expect(partOf(content, 'welcome')).toBe('syllabus[0]')
    expect(partOf(content, 'basics')).toBe('syllabus[3]')
    expect(partOf(content, 'further')).toBe('syllabus[4]')
    expect(partOf(content, 'gone')).toBeNull()
  })

  it('is named by the keys of a quiz and its question', () => {
    expect(questionPart(content, 'basics', 'q1')).toBe('syllabus[3].questions[0]')
    expect(questionPart(content, 'basics', 'q3')).toBe('syllabus[3].questions[2]')
    expect(questionPart(content, 'basics', 'gone')).toBeNull()
    expect(questionPart(content, 'welcome', 'q1')).toBeNull()
    expect(questionPart(content, 'gone', 'q1')).toBeNull()
  })
})

describe('within', () => {
  const at = (part: string) => ({ part })

  it('names a refusal’s part as a form of the part holding it names its fields', () => {
    expect(within(at('syllabus[3].title'), 'syllabus[3]')).toBe('title')
    expect(within(at('syllabus[3].questions[0].text'), 'syllabus[3].questions')).toBe('[0].text')
    expect(within(at('syllabus[3]'), 'syllabus[3]')).toBe('')
    expect(within(at('settings.attempts'), 'settings')).toBe('attempts')
  })

  it('is none of a refusal about another part', () => {
    expect(within(at('syllabus[10].title'), 'syllabus[1]')).toBeNull()
    expect(within(at('titles'), 'title')).toBeNull()
    expect(within(at('syllabus[1].title'), 'syllabus[3]')).toBeNull()
    expect(within(at('title'), 'syllabus')).toBeNull()
  })
})

describe('placedEdit', () => {
  const quiz = content.syllabus.find((item) => item.kind === 'quiz' && item.key === 'basics')
  if (quiz?.kind !== 'quiz') throw new Error('a quiz')
  const first = quiz.questions[0]!.key
  const moves: [Edit, number][] = [
    [{ op: 'move_item', key: 'welcome', position: -1, section: null }, 0],
    [{ op: 'move_item', key: 'orders', position: -5, section: 'further' }, 0],
    [{ op: 'move_item', key: 'orders', position: 99, section: 'start' }, 1],
    [{ op: 'move_item', key: 'recap', position: 2.7, section: null }, 2],
    [{ op: 'move_item', key: 'welcome', position: Number.NaN, section: null }, 5],
    [{ op: 'move_item', key: 'welcome', position: Number.POSITIVE_INFINITY, section: null }, 5],
    [{ op: 'move_section', key: 'further', position: -1 }, 0],
    [{ op: 'move_section', key: 'start', position: 99 }, 1],
    [{ op: 'move_question', quiz: 'basics', question: first, position: -1 }, 0],
    [{ op: 'move_question', quiz: 'basics', question: first, position: 99 }, quiz.questions.length - 1],
  ]

  it('gives a move the place the crate would put it at: a whole number from 0', () => {
    for (const [edit, position] of moves) expect(placedEdit(content, edit)).toEqual({ ...edit, position })
  })

  it('leaves the content as the edit asked for it', () => {
    for (const [edit] of moves)
      expect(applyEdit(content, placedEdit(content, edit))).toEqual(applyEdit(content, edit))
  })

  it('leaves the draft as the crate left it, for every move the crate judged', () => {
    let judged = 0
    for (const { edit, after } of edits.edits) {
      if (!after || !('position' in edit)) continue
      const placed = placedEdit(content, edit)
      if (!('position' in placed)) throw new Error('a move')
      expect(applyEdit(content, placed)).toEqual(after)
      expect(placed.position).toBeLessThanOrEqual((edit as { position: number }).position)
      judged++
    }
    expect(judged).toBeGreaterThan(5)
  })

  it('answers any other edit, and one naming what the content has not, as it is', () => {
    const remove: Edit = { op: 'remove', key: 'orders' }
    expect(placedEdit(content, remove)).toBe(remove)
    const unknown: Edit = { op: 'move_item', key: 'nowhere', position: -1, section: null }
    expect(placedEdit(content, unknown)).toBe(unknown)
  })
})
