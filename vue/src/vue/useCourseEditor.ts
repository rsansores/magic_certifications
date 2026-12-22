// A course's version as its editor writes it: the draft, checked as the
// crate checks it before anything is sent — what it would refuse to save,
// and what it would refuse to publish, at the same part with the same
// code — its syllabus of lessons and quizzes under their sections, each
// quiz's pool and each question's choices; saved and published through the application. A
// published version is read only: it never changes.

import { computed, reactive, ref, toRaw, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Content, Invalid, Item, Question, Quiz, Version } from '../core/contract/types.js'
import { checkContent, checkPublishable, type Refusal } from '../core/check.js'
import { isPublished, newChoice, newLesson, newQuestion, newQuiz, newSection } from '../core/course.js'
import { isAt } from '../core/refusal.js'
import { useSpeech, type Speech } from './i18n.js'
import { useWork } from './work.js'

export interface CourseEditorOptions extends Speech {
  /** Saves the draft's content: the application's handler over the crate's `courses::save`, answering the version saved. */
  save: (content: Content) => Promise<Version>
  /** Publishes the draft saved: the application's handler over the crate's `courses::publish`, answering the version published. */
  publish: (version: Version) => Promise<Version>
}

const copy = (content: Content): Content => structuredClone(toRaw(content))
/** The parts of a version the editor has a field for. */
const DRAWN = ['title', 'summary', 'settings', 'syllabus']

export function useCourseEditor(version: MaybeRefOrGetter<Version>, options: CourseEditorOptions) {
  const said = useSpeech(options)
  const { busy, refusal: answered, failed, run } = useWork()
  /** The version as the application last answered it. */
  const saved = ref<Version>(toValue(version))
  const draft = reactive<Content>(copy(saved.value.content))
  let seeded = JSON.stringify(saved.value.content)
  /** What the application was last sent, while its refusal stands. */
  let sent: string | null = null

  /** A row's identity while it is edited, whatever its key or place: items, questions and choices move. */
  const ids = new WeakMap<object, number>()
  let lastId = 0
  const idOf = (row: object): number => {
    const raw = toRaw(row)
    let id = ids.get(raw)
    if (id == null) ids.set(raw, (id = ++lastId))
    return id
  }

  /** Gives each row of `fresh` the identity of the row of `old` with its key, so a save remounts no row. */
  function carry<T extends { key: string }>(
    old: readonly T[],
    fresh: readonly T[],
    within?: (was: T, now: T) => void,
  ): void {
    const byKey = new Map(old.map((row) => [row.key, toRaw(row)]))
    for (const row of fresh) {
      const was = byKey.get(row.key)
      const id = was && ids.get(was)
      if (!was || id == null) continue
      byKey.delete(row.key)
      ids.set(toRaw(row), id)
      within?.(was, row)
    }
  }

  function seed(from: Version): void {
    saved.value = from
    seeded = JSON.stringify(from.content)
    const fresh = copy(from.content)
    carry(toRaw(draft).syllabus, fresh.syllabus, (was, now) => {
      if (was.kind === 'quiz' && now.kind === 'quiz')
        carry(was.questions, now.questions, (question, same) => carry(question.choices, same.choices))
    })
    Object.assign(draft, fresh)
    answered.value = null
    sent = null
  }
  // Another version, or the same one changed by someone else, is edited afresh.
  watch(
    () => toValue(version),
    (given) => seed(given),
  )

  // The application's refusal is about what it was sent: a change to the draft answers it.
  watch(
    () => JSON.stringify(draft),
    (now) => {
      if (sent != null && now !== sent) answered.value = null
    },
  )

  const readOnly = computed(() => isPublished(saved.value))
  const dirty = computed(() => JSON.stringify(draft) !== seeded)
  /** What the crate would refuse to save, before it is sent. */
  const refusal = computed<Refusal | null>(() => checkContent(draft))
  /** What the crate would refuse to publish, before it is sent. */
  const publishRefusal = computed<Refusal | null>(() => checkPublishable(draft))
  /** What the application answered the last save or publish was refused for, until the draft changes. */
  const serverRefusal = computed<Invalid | null>(() => answered.value)
  /** The application's refusal at a part the draft has no field for — the version, the course. */
  const strayRefusal = computed<Invalid | null>(() => {
    const refused = serverRefusal.value
    return refused && !DRAWN.some((part) => isAt(refused.part, part)) ? refused : null
  })
  /** The refusal about `part` or a part inside it — the check's, the application's answer, or what publishing would refuse there. */
  const refusalAt = (part: string): Refusal | null =>
    [refusal.value, serverRefusal.value, publishRefusal.value].find((r) => r != null && isAt(r.part, part)) ??
    null

  /** The refusal about `part` itself — a list, not one of its items. */
  const refusalOn = (part: string): Refusal | null =>
    [refusal.value, serverRefusal.value].find((r) => r != null && r.part === part) ?? null

  const canSave = computed(() => !readOnly.value && dirty.value && refusal.value == null && !busy.value)
  const canPublish = computed(() => !readOnly.value && publishRefusal.value == null && !busy.value)

  const quizAt = (i: number): Quiz | null => {
    const item = draft.syllabus[i]
    return item?.kind === 'quiz' ? item : null
  }
  const questionAt = (i: number, j: number): Question | null => quizAt(i)?.questions[j] ?? null
  const editing = (change: () => void) => {
    if (!readOnly.value) change()
  }
  function moveIn<T>(list: T[], from: number, by: number): void {
    const to = from + by
    if (from < 0 || from >= list.length || to < 0 || to >= list.length) return
    const [moved] = list.splice(from, 1)
    list.splice(to, 0, moved as T)
  }

  const addLesson = () => editing(() => draft.syllabus.push(newLesson(draft)))
  const addQuiz = () => editing(() => draft.syllabus.push(newQuiz(draft)))
  const addSection = () => editing(() => draft.syllabus.push(newSection(draft)))
  const removeItem = (i: number) => editing(() => draft.syllabus.splice(i, 1))
  const moveItem = (i: number, by: number) => editing(() => moveIn<Item>(draft.syllabus, i, by))
  const addQuestion = (i: number) =>
    editing(() => {
      const quiz = quizAt(i)
      quiz?.questions.push(newQuestion(quiz))
    })
  const removeQuestion = (i: number, j: number) => editing(() => quizAt(i)?.questions.splice(j, 1))
  const moveQuestion = (i: number, j: number, by: number) =>
    editing(() => {
      const quiz = quizAt(i)
      if (quiz) moveIn(quiz.questions, j, by)
    })
  const addChoice = (i: number, j: number) =>
    editing(() => {
      const question = questionAt(i, j)
      question?.choices.push(newChoice(question))
    })
  const removeChoice = (i: number, j: number, k: number) =>
    editing(() => questionAt(i, j)?.choices.splice(k, 1))
  /** Marks choice `k` correct or not; on a single-choice question, the only one correct. */
  const setCorrect = (i: number, j: number, k: number, correct: boolean) =>
    editing(() => {
      const question = questionAt(i, j)
      if (!question?.choices[k]) return
      question.choices.forEach((choice, c) => {
        if (c === k) choice.correct = correct
        else if (correct && !question.multiple) choice.correct = false
      })
    })
  /** Makes a question single or multiple choice; single, it keeps only its first correct choice. */
  const setMultiple = (i: number, j: number, multiple: boolean) =>
    editing(() => {
      const question = questionAt(i, j)
      if (!question) return
      question.multiple = multiple
      if (multiple) return
      let kept = false
      question.choices.forEach((choice) => {
        if (choice.correct && kept) choice.correct = false
        kept ||= choice.correct
      })
    })

  /** Saves the draft; refused, without asking the application, at what the crate would refuse. */
  async function save(): Promise<Version | undefined> {
    if (readOnly.value || busy.value) return undefined
    if (refusal.value) return undefined
    const content = copy(draft)
    sent = JSON.stringify(content)
    const version = await run(() => options.save(content))
    if (version) seed(version)
    return version
  }

  /** Publishes the draft, saving it first when it changed; refused, without asking the application, at what the crate would refuse to publish. */
  async function publish(): Promise<Version | undefined> {
    if (readOnly.value || busy.value || publishRefusal.value) return undefined
    if (dirty.value && !(await save())) return undefined
    sent = JSON.stringify(draft)
    const published = await run(() => options.publish(saved.value))
    if (published) seed(published)
    return published
  }

  return {
    version: saved,
    draft,
    readOnly,
    dirty,
    refusal,
    publishRefusal,
    serverRefusal,
    strayRefusal,
    refusalAt,
    idOf,
    refusalOn,
    canSave,
    canPublish,
    busy,
    failed,
    addLesson,
    addQuiz,
    addSection,
    removeItem,
    moveItem,
    addQuestion,
    removeQuestion,
    moveQuestion,
    addChoice,
    removeChoice,
    setCorrect,
    setMultiple,
    save,
    publish,
    ...said,
  }
}

export type CourseEditor = ReturnType<typeof useCourseEditor>
