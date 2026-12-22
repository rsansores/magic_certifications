import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import draft from '../core/contract/fixtures/draft.js'
import verdicts from '../core/contract/fixtures/verdicts.js'
import version from '../core/contract/fixtures/version.js'
import type { Content, Version } from '../core/contract/types.js'
import { useCourseEditor } from './useCourseEditor.js'

function editorOf(given: Version, answers: { save?: (c: Content) => Promise<Version> } = {}) {
  const sent = { saved: [] as Content[], published: [] as Version[] }
  const current = ref(structuredClone(given))
  const scope = effectScope()
  const editor = scope.run(() =>
    useCourseEditor(current, {
      save:
        answers.save ??
        (async (content) => {
          sent.saved.push(content)
          return { ...current.value, content }
        }),
      publish: async (v) => {
        sent.published.push(v)
        return { ...v, published_at: '2026-12-11T09:00:00Z' }
      },
    }),
  )!
  return { editor, sent, current, scope }
}

describe('useCourseEditor', () => {
  it('refuses to save and to publish what the crate refuses, with its codes, without sending it', async () => {
    expect(verdicts.length).toBeGreaterThan(30)
    for (const verdict of verdicts) {
      const { editor, sent } = editorOf({ ...(draft as Version), content: verdict.content as Content })
      expect([verdict.case, editor.refusal.value]).toEqual([verdict.case, verdict.saved])
      expect([verdict.case, editor.publishRefusal.value]).toEqual([verdict.case, verdict.published])
      editor.draft.summary += ' '
      await editor.publish()
      if (verdict.published) {
        expect([verdict.case, sent.published]).toEqual([verdict.case, []])
        expect(editor.canPublish.value).toBe(false)
      } else expect([verdict.case, sent.published.length]).toEqual([verdict.case, 1])
      if (verdict.saved) expect([verdict.case, sent.saved]).toEqual([verdict.case, []])
    }
  })

  it('says a refusal beside its part and the parts holding it', () => {
    const { editor } = editorOf(draft as Version)
    const quiz = editor.draft.syllabus[2]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    quiz.draws = 0
    expect(editor.refusalAt('syllabus[2].draws')).toEqual({ part: 'syllabus[2].draws', code: 'draws' })
    expect(editor.refusalAt('syllabus[2]')?.code).toBe('draws')
    expect(editor.refusalOn('syllabus[2]')).toBeNull()
    expect(editor.refusalAt('syllabus[1]')).toBeNull()
  })

  it('says what publishing would refuse beside the lesson or the quiz at fault', () => {
    const { editor } = editorOf(draft as Version)
    const lesson = editor.draft.syllabus[1]!
    if (lesson.kind !== 'lesson') throw new Error('a lesson')
    lesson.video = ''
    expect(editor.refusal.value).toBeNull()
    expect(editor.refusalAt('syllabus[1].video')).toEqual({ part: 'syllabus[1].video', code: 'no_video' })
    expect(editor.refusalAt('syllabus[1]')?.code).toBe('no_video')
    expect(editor.refusalOn('syllabus[1]')).toBeNull()
    lesson.video = 'v'
    const quiz = editor.draft.syllabus[2]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    quiz.draws = quiz.questions.length + 1
    expect(editor.refusal.value).toBeNull()
    expect(editor.refusalAt('syllabus[2].draws')).toEqual({ part: 'syllabus[2].draws', code: 'draws' })
    expect(editor.refusalAt('syllabus[1]')).toBeNull()
  })

  it('edits a draft’s syllabus, its quizzes’ pools and their choices', () => {
    const { editor } = editorOf(draft as Version)
    const before = editor.draft.syllabus.length
    editor.addSection()
    expect(editor.draft.syllabus[before]).toEqual({ kind: 'section', key: 'section-1', title: '' })
    editor.removeItem(before)
    editor.addLesson()
    editor.addQuiz()
    expect(editor.draft.syllabus.map((i) => i.kind).slice(before)).toEqual(['lesson', 'quiz'])
    editor.moveItem(before + 1, -1)
    expect(editor.draft.syllabus[before]!.kind).toBe('quiz')
    editor.removeItem(before + 1)
    editor.addQuestion(before)
    editor.addChoice(before, 1)
    const quiz = editor.draft.syllabus[before]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    expect(quiz.questions.map((q) => q.choices.length)).toEqual([2, 3])
    editor.setCorrect(before, 1, 2, true)
    expect(quiz.questions[1]!.choices.map((c) => c.correct)).toEqual([false, false, true])
    editor.setMultiple(before, 1, true)
    editor.setCorrect(before, 1, 0, true)
    expect(quiz.questions[1]!.choices.map((c) => c.correct)).toEqual([true, false, true])
    editor.setMultiple(before, 1, false)
    expect(quiz.questions[1]!.choices.map((c) => c.correct)).toEqual([true, false, false])
    editor.removeChoice(before, 1, 2)
    editor.moveQuestion(before, 1, -1)
    editor.removeQuestion(before, 1)
    expect(quiz.questions).toHaveLength(1)
    expect(editor.dirty.value).toBe(true)
  })

  it('saves the draft, and publishes it saved first when it changed', async () => {
    const { editor, sent } = editorOf(draft as Version)
    expect(editor.canSave.value).toBe(false)
    editor.draft.title = 'Using the app, again'
    expect(editor.canSave.value).toBe(true)
    const published = await editor.publish()
    expect(sent.saved.map((c) => c.title)).toEqual(['Using the app, again'])
    expect(sent.published.map((v) => v.content.title)).toEqual(['Using the app, again'])
    expect(published?.published_at).not.toBeNull()
    expect(editor.readOnly.value).toBe(true)
    expect(editor.dirty.value).toBe(false)
  })

  it('keeps a published version as it is', async () => {
    const { editor, sent } = editorOf(version as Version)
    expect(editor.readOnly.value).toBe(true)
    editor.addLesson()
    editor.removeItem(0)
    expect(editor.draft.syllabus).toHaveLength(version.content.syllabus.length)
    await editor.save()
    await editor.publish()
    expect(sent).toEqual({ saved: [], published: [] })
  })

  it('shows what the application refused beside its part, and edits a version handed afresh', async () => {
    const { editor, current } = editorOf(draft as Version, {
      save: () => Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
    })
    editor.draft.title = 'Another'
    await editor.save()
    expect(editor.serverRefusal.value?.code).toBe('published')
    expect(editor.refusalAt('version')?.code).toBe('published')
    current.value = structuredClone(version as Version)
    await nextTick()
    expect(editor.serverRefusal.value).toBeNull()
    expect(editor.readOnly.value).toBe(true)
    expect(editor.draft.title).toBe(version.content.title)
  })

  it('words a refusal at a part it has no field for, until the draft changes', async () => {
    const { editor } = editorOf(draft as Version, {
      save: () => Promise.reject({ part: 'syllabus[0].title', code: 'too_long', reason: 'is too long' }),
    })
    editor.draft.title = 'Another'
    await editor.save()
    expect(editor.refusalAt('syllabus[0].title')?.code).toBe('too_long')
    expect(editor.strayRefusal.value).toBeNull()
    editor.draft.syllabus[0]!.title = 'Shorter'
    await nextTick()
    expect(editor.serverRefusal.value).toBeNull()
    const stray = editorOf(draft as Version, {
      save: () => Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
    }).editor
    stray.draft.title = 'Another'
    await stray.save()
    expect(stray.strayRefusal.value?.part).toBe('version')
  })

  it('keeps every row’s identity across a save', async () => {
    const { editor } = editorOf(draft as Version)
    const ids = () =>
      editor.draft.syllabus.flatMap((item) => [
        editor.idOf(item),
        ...(item.kind === 'quiz'
          ? item.questions.flatMap((q) => [editor.idOf(q), ...q.choices.map((c) => editor.idOf(c))])
          : []),
      ])
    const before = ids()
    expect(before.length).toBeGreaterThan(editor.draft.syllabus.length)
    editor.draft.title = 'Another'
    expect(await editor.save()).toBeDefined()
    expect(ids()).toEqual(before)
  })

  it('keeps a row’s identity as it moves', () => {
    const { editor } = editorOf(draft as Version)
    const ids = () => editor.draft.syllabus.map((item) => editor.idOf(item))
    const [first, second, ...rest] = ids()
    editor.moveItem(0, 1)
    expect(ids()).toEqual([second, first, ...rest])
    editor.removeItem(0)
    expect(ids()).toEqual([first, ...rest])
  })
})
