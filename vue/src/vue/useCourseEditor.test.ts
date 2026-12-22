import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import draft from '../core/contract/fixtures/draft.js'
import edits from '../core/contract/fixtures/edits.js'
import verdicts from '../core/contract/fixtures/verdicts.js'
import version from '../core/contract/fixtures/version.js'
import type { Content, Version } from '../core/contract/types.js'
import { applyEdit, type Edit } from '../core/edit.js'
import { useCourseEditor, type CourseDetails } from './useCourseEditor.js'

const drafted = (content: Content, revision = 3): Version => ({ ...(draft as Version), revision, content })

// An application as it wires the editor: it holds the draft it read, makes
// each edit on its side, and reads the draft again.
function editorOf(given: Version | null | undefined, answer?: () => Promise<unknown>) {
  const sent = {
    edits: [] as [Edit, number][],
    details: [] as [CourseDetails, number][],
    published: [] as number[],
  }
  const current = ref(given == null ? given : structuredClone(given))
  const scope = effectScope()
  const editor = scope.run(() =>
    useCourseEditor(current, {
      edit: async (edit, revision) => {
        sent.edits.push([edit, revision])
        await answer?.()
        const read = current.value!
        current.value = { ...read, revision: read.revision + 1, content: applyEdit(read.content, edit)! }
      },
      details: async (details, revision) => {
        sent.details.push([details, revision])
        await answer?.()
        const read = current.value!
        current.value = { ...read, revision: read.revision + 1, content: { ...read.content, ...details } }
      },
      publish: async (revision) => {
        sent.published.push(revision)
        await answer?.()
        current.value = { ...current.value!, published_at: '2026-12-11T09:00:00Z' }
      },
    }),
  )!
  return { editor, sent, current, scope }
}
const keys = (content: Content | null) => content?.syllabus.map((item) => item.key)

describe('useCourseEditor', () => {
  it('sends each change as one edit, with the revision the draft was read at', async () => {
    const { editor, sent, current } = editorOf(drafted(edits.content))
    expect(editor.revision.value).toBe(3)
    expect(await editor.remove('orders')).toBe(true)
    expect(sent.edits).toEqual([[{ op: 'remove', key: 'orders' }, 3]])
    // The draft is the application's: read again, it is the one edited next.
    expect(editor.revision.value).toBe(4)
    expect(keys(editor.content.value)).toEqual(['welcome', 'start', 'basics', 'further', 'recap'])
    expect(await editor.moveItem('recap', 0)).toBe(true)
    expect(sent.edits[1]).toEqual([{ op: 'move_item', key: 'recap', position: 0, section: null }, 4])
    expect(keys(current.value!.content)).toEqual(['recap', 'welcome', 'start', 'basics', 'further'])
  })

  it('builds every edit the crate makes', async () => {
    const { editor, sent } = editorOf(drafted(edits.content))
    const lesson = edits.content.syllabus[2]!
    const quiz = edits.content.syllabus[3]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    const question = quiz.questions[0]!
    await editor.setItem({ ...lesson, title: 'Orders, again' })
    await editor.moveItem('orders', 0, 'further')
    await editor.moveSection('further', 0)
    await editor.setQuestion('basics', { ...question, text: 'Again?' })
    await editor.moveQuestion('basics', 'q3', 0)
    await editor.removeQuestion('basics', 'q2')
    await editor.remove('start')
    expect(sent.edits.map(([edit]) => edit)).toEqual([
      { op: 'set', item: { ...lesson, title: 'Orders, again' } },
      { op: 'move_item', key: 'orders', position: 0, section: 'further' },
      { op: 'move_section', key: 'further', position: 0 },
      { op: 'set_question', quiz: 'basics', question: { ...question, text: 'Again?' } },
      { op: 'move_question', quiz: 'basics', question: 'q3', position: 0 },
      { op: 'remove_question', quiz: 'basics', question: 'q2' },
      { op: 'remove', key: 'start' },
    ])
    expect(sent.edits.map(([, revision]) => revision)).toEqual([3, 4, 5, 6, 7, 8, 9])
    expect(keys(editor.content.value)).toEqual(['welcome', 'further', 'orders', 'recap', 'basics'])
  })

  it('adds a lesson, a quiz, a section and a question under keys none has, and says the key', async () => {
    const { editor, sent } = editorOf(drafted(edits.content))
    expect(await editor.addLesson({ title: 'Reports' })).toBe('lesson-1')
    expect(await editor.addLesson({ title: 'Exports', video: 'videos/exports.mp4', duration: 90 })).toBe(
      'lesson-2',
    )
    expect(await editor.addQuiz({ title: 'Reports' })).toBe('quiz-1')
    expect(await editor.addSection({ title: 'Closing', key: 'closing' })).toBe('closing')
    const asked = {
      text: 'Where are reports?',
      multiple: false,
      choices: [
        { key: 'menu', text: 'In the menu', correct: true },
        { key: 'nowhere', text: 'Nowhere', correct: false },
      ],
    }
    expect(await editor.addQuestion('quiz-1', asked)).toBe('question-1')
    expect(await editor.addQuestion('quiz-1', asked)).toBe('question-2')
    expect(sent.edits.map(([edit]) => edit.op)).toEqual([
      'add',
      'add',
      'add',
      'add',
      'add_question',
      'add_question',
    ])
    expect(sent.edits[0]![0]).toEqual({
      op: 'add',
      item: { kind: 'lesson', key: 'lesson-1', title: 'Reports', description: '', video: '', duration: 0 },
    })
    expect(sent.edits[2]![0]).toEqual({
      op: 'add',
      item: { kind: 'quiz', key: 'quiz-1', title: 'Reports', description: '', draws: 1, questions: [] },
    })
    expect(keys(editor.content.value)?.slice(-4)).toEqual(['lesson-1', 'lesson-2', 'quiz-1', 'closing'])
  })

  it('refuses what the crate would refuse without asking the application, at its part', async () => {
    const { editor, sent } = editorOf(drafted(edits.content))
    expect(await editor.addLesson({ title: ' ' })).toBeNull()
    expect(editor.refusal.value).toEqual({ part: 'syllabus[6].title', code: 'empty' })
    expect(editor.refusalAt('syllabus[6]')?.code).toBe('empty')
    expect(editor.refusalAt('syllabus[5]')).toBeNull()
    expect(editor.failed.value).toBe(false)
    expect(await editor.addSection({ title: 'Again', key: 'welcome' })).toBeNull()
    expect(editor.refusal.value).toEqual({ part: 'syllabus[6].key', code: 'duplicate_key' })
    expect(sent.edits).toEqual([])
    // The next change forgets the last refusal.
    expect(await editor.remove('recap')).toBe(true)
    expect(editor.refusal.value).toBeNull()
  })

  it('makes, or refuses, every edit as the crate does', async () => {
    for (const each of edits.edits) {
      const { editor, sent } = editorOf(drafted(edits.content))
      const checked = editor.check(each.edit)
      expect([each.case, await editor.apply(each.edit)]).toEqual([each.case, each.after != null])
      expect([each.case, sent.edits.length]).toEqual([each.case, each.after ? 1 : 0])
      expect([each.case, editor.content.value]).toEqual([each.case, each.after ?? edits.content])
      // Refused, it says why, or that it names what the draft has not.
      expect([each.case, editor.refusal.value != null || editor.failed.value]).toEqual([
        each.case,
        !each.after,
      ])
      expect([each.case, checked]).toEqual([each.case, editor.refusal.value])
    }
  })

  it('says it failed, and sends nothing, for an edit that names what the draft has not', async () => {
    const { editor, sent } = editorOf(drafted(edits.content))
    expect(await editor.remove('gone')).toBe(false)
    expect(editor.refusal.value).toBeNull()
    expect(editor.failed.value).toBe(true)
    expect(sent.edits).toEqual([])
  })

  it('says a draft saved since it was read is stale, and edits it as it is read again', async () => {
    const stale = { part: 'revision', code: 'stale', reason: 'was saved since it was read' }
    const { editor, current, sent } = editorOf(drafted(edits.content), () => Promise.reject(stale))
    expect(await editor.remove('orders')).toBe(false)
    expect(editor.refusal.value).toEqual(stale)
    expect(editor.stale.value).toBe(true)
    expect(editor.refusalAt('revision')?.code).toBe('stale')
    expect(editor.busy.value).toBe(false)
    current.value = drafted(edits.content, 7)
    await nextTick()
    // Read again, it still says why the change is gone, until the next change is made.
    expect(editor.stale.value).toBe(true)
    await editor.remove('orders')
    expect(sent.edits.map(([, revision]) => revision)).toEqual([3, 7])
  })

  it('says what the application refused, or that it failed', async () => {
    let answer: unknown = { part: 'version', code: 'published', reason: 'is published' }
    const { editor } = editorOf(drafted(edits.content), () => Promise.reject(answer))
    expect(await editor.remove('orders')).toBe(false)
    expect(editor.refusal.value).toEqual(answer)
    expect(editor.stale.value).toBe(false)
    answer = new Error('down')
    expect(await editor.remove('orders')).toBe(false)
    expect(editor.refusal.value).toBeNull()
    expect(editor.failed.value).toBe(true)
  })

  it('sends no position the crate cannot take: a whole number from 0, where the crate would put it', async () => {
    const { editor, sent, current } = editorOf(drafted(edits.content))
    const quiz = edits.content.syllabus[3]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    const last = quiz.questions.length - 1
    // Before the first is the first; past the last, the last; a fraction, the place it falls in.
    expect(await editor.moveItem('orders', -3)).toBe(true)
    expect(await editor.moveItem('orders', 99, 'start')).toBe(true)
    expect(await editor.moveItem('welcome', 2.7)).toBe(true)
    expect(await editor.moveSection('further', -1)).toBe(true)
    expect(await editor.moveQuestion('basics', quiz.questions[0]!.key, Number.NaN)).toBe(true)
    expect(await editor.moveQuestion('basics', quiz.questions[0]!.key, -1)).toBe(true)
    expect(sent.edits.map(([edit]) => edit)).toEqual([
      { op: 'move_item', key: 'orders', position: 0, section: null },
      { op: 'move_item', key: 'orders', position: 1, section: 'start' },
      { op: 'move_item', key: 'welcome', position: 2, section: null },
      { op: 'move_section', key: 'further', position: 0 },
      { op: 'move_question', quiz: 'basics', question: quiz.questions[0]!.key, position: last },
      { op: 'move_question', quiz: 'basics', question: quiz.questions[0]!.key, position: 0 },
    ])
    for (const [edit] of sent.edits) {
      if (!('position' in edit)) throw new Error('a move')
      expect(Number.isInteger(edit.position) && edit.position >= 0).toBe(true)
    }
    expect(current.value!.revision).toBe(3 + sent.edits.length)
  })

  it('sends nothing for an edit that leaves the draft as it is: the first moved up, the last down, a field set to what it holds', async () => {
    const { editor, sent, current } = editorOf(drafted(edits.content))
    const quiz = edits.content.syllabus[3]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    expect(await editor.moveItem('welcome', -1)).toBe(true)
    expect(await editor.moveItem('welcome', 0)).toBe(true)
    expect(await editor.moveItem('recap', 99)).toBe(true)
    expect(await editor.moveSection('start', -1)).toBe(true)
    expect(await editor.moveSection('further', 99)).toBe(true)
    expect(await editor.moveQuestion('basics', quiz.questions[0]!.key, -1)).toBe(true)
    expect(await editor.moveQuestion('basics', quiz.questions.at(-1)!.key, 99)).toBe(true)
    expect(await editor.setItem(structuredClone(edits.content.syllabus[2]!))).toBe(true)
    expect(sent.edits).toEqual([])
    expect(current.value!.revision).toBe(3)
    expect(editor.refusal.value).toBeNull()
    expect(editor.failed.value).toBe(false)
  })

  it('publishes the draft at the revision it was read at, and says it is publishing only then', async () => {
    let answer!: () => void
    const { editor, sent } = editorOf(
      drafted(verdicts[0]!.content, 9),
      () => new Promise<void>((r) => (answer = r)),
    )
    const publishing = editor.publish()
    expect(editor.publishing.value).toBe(true)
    answer()
    expect(await publishing).toBe(true)
    expect(sent.published).toEqual([9])
    expect(editor.publishing.value).toBe(false)
    const editing = editorOf(drafted(edits.content), () => new Promise<void>(() => {}))
    void editing.editor.remove('orders')
    expect(editing.editor.busy.value).toBe(true)
    expect(editing.editor.publishing.value).toBe(false)
  })

  it('says a draft written since it was read was not published, as the crate refuses it', async () => {
    const stale = { part: 'revision', code: 'stale', reason: 'was saved since it was read' }
    const { editor, sent, current } = editorOf(drafted(verdicts[0]!.content, 9), () => Promise.reject(stale))
    expect(await editor.publish()).toBe(false)
    expect(sent.published).toEqual([9])
    expect(editor.stale.value).toBe(true)
    expect(editor.readOnly.value).toBe(false)
    // Read again, it is the draft someone else left, and the notice says so until it is dismissed.
    current.value = drafted(verdicts[0]!.content, 10)
    await nextTick()
    expect(editor.stale.value).toBe(true)
    editor.dismiss()
    expect(editor.stale.value).toBe(false)
    expect(editor.refusal.value).toBeNull()
  })

  it('keeps the stale notice whichever comes first, the refusal or the reading, and forgets any other refusal once read again', async () => {
    const stale = { part: 'revision', code: 'stale', reason: 'was saved since it was read' }
    const other = { part: 'syllabus[2].title', code: 'too_long', reason: 'is too long' }
    for (const [refusal, kept] of [
      [stale, true],
      [other, false],
    ] as const) {
      // The application reads again first, then rejects.
      const scope = effectScope()
      const current = ref(drafted(edits.content))
      const editor = scope.run(() =>
        useCourseEditor(current, {
          edit: async () => {
            current.value = drafted(edits.content, 8)
            await nextTick()
            throw refusal
          },
          publish: async () => undefined,
        }),
      )!
      expect(await editor.remove('orders')).toBe(false)
      expect(editor.refusal.value != null).toBe(true)
      // And reads again after it rejected.
      current.value = drafted(edits.content, 9)
      await nextTick()
      expect(editor.stale.value).toBe(kept)
      expect(editor.refusal.value != null).toBe(kept)
      scope.stop()
    }
  })

  it('sends no title, summary nor settings that are what the draft holds', async () => {
    const { editor, sent, current } = editorOf(drafted(edits.content))
    const { title, summary, settings } = edits.content
    expect(await editor.setDetails({ title })).toBe(true)
    expect(await editor.setDetails({ summary, settings: { ...settings } })).toBe(true)
    expect(await editor.setDetails({})).toBe(true)
    expect(sent.details).toEqual([])
    expect(current.value!.revision).toBe(3)
    expect(await editor.setDetails({ settings: { ...settings, attempts: settings.attempts + 1 } })).toBe(true)
    expect(sent.details.length).toBe(1)
  })

  it('makes one change at a time', async () => {
    let answer!: () => void
    const { editor, sent } = editorOf(drafted(edits.content), () => new Promise<void>((r) => (answer = r)))
    const first = editor.remove('orders')
    expect(editor.busy.value).toBe(true)
    expect(await editor.remove('recap')).toBe(false)
    expect(await editor.publish()).toBe(false)
    answer()
    expect(await first).toBe(true)
    expect(editor.busy.value).toBe(false)
    expect(sent.edits).toHaveLength(1)
  })

  it('writes the title, the summary and the settings through their own function, checked first', async () => {
    const { editor, sent } = editorOf(drafted(edits.content))
    expect(editor.canSetDetails.value).toBe(true)
    expect(await editor.setDetails({ title: 'Using the app, revised' })).toBe(true)
    expect(sent.details).toEqual([
      [{ title: 'Using the app, revised', summary: '', settings: edits.content.settings }, 3],
    ])
    expect(editor.content.value?.title).toBe('Using the app, revised')
    expect(await editor.setDetails({ settings: { ...edits.content.settings, attempts: 0 } })).toBe(false)
    expect(editor.refusal.value).toEqual({ part: 'settings.attempts', code: 'out_of_range' })
    expect(await editor.setDetails({ title: ' ' })).toBe(false)
    expect(editor.refusalAt('title')?.code).toBe('empty')
    expect(sent.details).toHaveLength(1)
    expect(sent.edits).toEqual([])
  })

  it('writes no title without a function of the application’s for it', async () => {
    const editor = effectScope().run(() =>
      useCourseEditor(drafted(edits.content), {
        edit: async () => undefined,
        publish: async () => undefined,
      }),
    )!
    expect(editor.canSetDetails.value).toBe(false)
    expect(await editor.setDetails({ title: 'Another' })).toBe(false)
    expect(editor.refusal.value).toBeNull()
  })

  it('says every reason the draft cannot be published, as the crate does, and publishes none of them', async () => {
    expect(verdicts.length).toBeGreaterThan(30)
    for (const verdict of verdicts) {
      const { editor, sent } = editorOf(drafted(verdict.content as Content))
      expect([verdict.case, editor.faults.value]).toEqual([verdict.case, verdict.faults])
      expect([verdict.case, editor.canPublish.value]).toEqual([verdict.case, verdict.published == null])
      expect([verdict.case, await editor.publish()]).toEqual([verdict.case, verdict.published == null])
      expect([verdict.case, sent.published]).toEqual([verdict.case, verdict.published ? [] : [3]])
      expect([verdict.case, editor.refusal.value]).toEqual([verdict.case, verdict.published])
    }
  })

  it('says what keeps the draft from being published beside the lesson or the quiz at fault', () => {
    const { editor } = editorOf(drafted(edits.content))
    expect(editor.faults.value.map((f) => [f.part, f.code])).toEqual([
      ['syllabus[0].video', 'no_video'],
      ['syllabus[2].video', 'no_video'],
      ['syllabus[5].video', 'no_video'],
    ])
    expect(editor.faultAt('syllabus[2]')).toEqual({ part: 'syllabus[2].video', code: 'no_video' })
    expect(editor.faultAt('syllabus[2].video')?.code).toBe('no_video')
    expect(editor.faultAt('syllabus[3]')).toBeNull()
    expect(editor.faultAt('syllabus')?.part).toBe('syllabus[0].video')
    // Not a refusal of a change: nothing was asked.
    expect(editor.refusal.value).toBeNull()
  })

  it('keeps a published version as it is', async () => {
    const { editor, sent } = editorOf(version as Version)
    expect(editor.readOnly.value).toBe(true)
    expect(editor.canPublish.value).toBe(false)
    expect(editor.canSetDetails.value).toBe(false)
    expect(await editor.addLesson({ title: 'Reports' })).toBeNull()
    expect(await editor.remove('welcome')).toBe(false)
    expect(await editor.setDetails({ title: 'Another' })).toBe(false)
    expect(await editor.publish()).toBe(false)
    expect(sent).toEqual({ edits: [], details: [], published: [] })
    expect(editor.faults.value).toEqual([])
  })

  it('has nothing to edit before the draft is read, and edits it once it is', async () => {
    const { editor, current, sent } = editorOf(undefined)
    expect([editor.content.value, editor.revision.value, editor.readOnly.value]).toEqual([null, null, true])
    expect(editor.faults.value).toEqual([])
    expect(await editor.remove('orders')).toBe(false)
    current.value = drafted(edits.content)
    await nextTick()
    expect(editor.readOnly.value).toBe(false)
    expect(await editor.remove('orders')).toBe(true)
    expect(sent.edits).toHaveLength(1)
  })

  it('forgets what another version was refused for', async () => {
    const { editor, current } = editorOf(drafted(edits.content))
    await editor.addLesson({ title: ' ' })
    expect(editor.refusal.value).not.toBeNull()
    current.value = { ...drafted(edits.content), number: 9 }
    await nextTick()
    expect(editor.refusal.value).toBeNull()
  })

  it('hands the application an edit it can send or clone as it is, whatever it was built from', async () => {
    const given = ref(drafted(edits.content))
    let sent: Edit | undefined
    const editor = effectScope().run(() =>
      useCourseEditor(given, { edit: async (edit) => void (sent = edit), publish: async () => undefined }),
    )!
    // A quiz read through a ref is reactive, and so are its questions.
    const quiz = given.value.content.syllabus[3]!
    expect(await editor.setItem({ ...quiz, title: 'Basics' })).toBe(true)
    expect(structuredClone(sent)).toEqual({
      op: 'set',
      item: { ...edits.content.syllabus[3], title: 'Basics' },
    })
  })

  it('keeps no copy of the draft: what it shows is what it is given', () => {
    const { editor, current } = editorOf(drafted(edits.content))
    expect(editor.content.value).toBe(current.value!.content)
    expect(editor.version.value).toBe(current.value)
  })
})
