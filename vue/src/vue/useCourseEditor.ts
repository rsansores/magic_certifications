// A course's draft as its editor writes it, one change at a time: a lesson,
// a quiz, a section or a question added, replaced, moved or removed, each
// sent as one `Edit` with the revision the draft was read at, so that a
// draft someone else saved meanwhile is not written over. Each is worked
// out here first as the crate would make it, and one it would refuse is
// not sent: the refusal is said at its part.
//
// The draft is the one given — the application reads it, and reads it again
// after each change. Nothing of it is kept here: only whether a change is
// under way, and what the last one was refused for. A published version is
// read only: it never changes.
//
// Each function the application hands in resolves once the version given
// is the one its write left: the next change is worked out on the draft
// given then, and sent with its revision. One that resolves sooner leaves
// the editor a moment on the draft it had, and its next change is refused
// as stale by the crate.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type {
  Content,
  Invalid,
  Item,
  Lesson,
  Question,
  Quiz,
  Section,
  Settings,
  Version,
} from '../core/contract/types.js'
import { checkContent, publishFaults, type Refusal } from '../core/check.js'
import { freshKey, isPublished } from '../core/course.js'
import { applyEdit, editRefusal, placedEdit, type Edit } from '../core/edit.js'
import { isAt, refusalOf } from '../core/refusal.js'
import { useSpeech, type Speech } from './i18n.js'

/** What a version says of itself beside its syllabus: no item of it, so no `Edit` writes it. */
export interface CourseDetails {
  title: string
  summary: string
  settings: Settings
}

export interface CourseEditorOptions extends Speech {
  /**
   * Makes one edit on the draft read at `revision`: the application's
   * handler over the crate's `courses::edit`, which calls the `Content`
   * function `edit.op` names (`add`, `set`, `move_item`…) — one endpoint
   * for every edit, or one for each. It resolves once the draft was read
   * again and `version` is the one the edit left — not before: the next
   * edit is worked out on the draft given then, and sent with its
   * revision. A move's `position` is a whole number from 0, the place the
   * crate would put it at.
   */
  edit: (edit: Edit, revision: number) => Promise<unknown>
  /**
   * Writes the draft's title, summary and settings, read at `revision`:
   * the application's handler over the crate's `courses::edit`, setting
   * those of its `Content`. It resolves once the draft was read again, as
   * `edit` does. Without it, `setDetails` writes nothing.
   */
  details?: (details: CourseDetails, revision: number) => Promise<unknown>
  /**
   * Publishes the draft read at `revision`: the application's handler
   * over the crate's `courses::publish`, given that revision, which
   * refuses with `stale` a draft written since rather than publish what
   * its publisher has not read. It resolves once the version was read
   * again.
   */
  publish: (revision: number) => Promise<unknown>
}

/** What a new lesson is given: its title at least, the crate refusing one without. */
export type NewLesson = Partial<Lesson> & { title: string }
/** What a new quiz is given: its title at least. Its pool starts empty, and it draws one question. */
export type NewQuiz = Partial<Quiz> & { title: string }
/** What a new section is given: its title at least. */
export type NewSection = Partial<Section> & { title: string }
/** What a new question is given: all but its key, which is made up unless one is given. */
export type NewQuestion = Omit<Question, 'key'> & { key?: string }

export function useCourseEditor(
  version: MaybeRefOrGetter<Version | null | undefined>,
  options: CourseEditorOptions,
) {
  const said = useSpeech(options)
  const current = computed(() => toValue(version) ?? null)
  const content = computed<Content | null>(() => current.value?.content ?? null)
  /** The revision the draft given was read at, which every change sends back. */
  const revision = computed(() => current.value?.revision ?? null)
  /** Whether nothing can be changed: the version is published, or none is given. */
  const readOnly = computed(() => current.value == null || isPublished(current.value))

  /** Whether a change is under way: one at a time. */
  const busy = ref(false)
  /** Whether the change under way is the publication. */
  const publishing = ref(false)
  /** Why the last change was refused: by the crate's own check, here, before anything was sent, or by the application. */
  const refusal = ref<Refusal | Invalid | null>(null)
  /** Whether the last change failed for anything but a refusal — the application did, or it named what the draft no longer has. */
  const failed = ref(false)
  /**
   * Whether the last change was refused because the draft was saved since
   * it was read: the application reads it again, and the change is made
   * anew. It still says so once the draft is read again — that is when the
   * fields hold someone else's values, and the notice is why — until the
   * next change is made, or `dismiss` is called.
   */
  const stale = computed(() => refusal.value?.code === 'stale')

  /** Forgets what the last change was refused for, and that it failed: a notice read, and closed. */
  function dismiss(): void {
    refusal.value = null
    failed.value = false
  }

  // Another version is another draft: what the last change was refused for is not about it.
  watch(() => `${current.value?.course}/${current.value?.number}`, dismiss)
  // The same draft read again is another state of it: a refusal at one of
  // its parts is no longer about it. That it was stale is: the reading is
  // what follows it, whichever of the refusal and the reading comes first.
  watch(
    () => current.value?.revision,
    () => {
      if (!stale.value) dismiss()
    },
  )

  /** Every reason the draft cannot be published, as the crate's `Content::publish_faults`: none when it can be. */
  const faults = computed<Refusal[]>(() => (content.value ? publishFaults(content.value) : []))
  /** The first reason the draft cannot be published about `part` or a part inside it. */
  const faultAt = (part: string): Refusal | null => faults.value.find((f) => isAt(f.part, part)) ?? null
  /** The last refusal, when it is about `part` or a part inside it. */
  const refusalAt = (part: string): Refusal | null =>
    refusal.value && isAt(refusal.value.part, part) ? refusal.value : null
  const canPublish = computed(() => !readOnly.value && faults.value.length === 0 && !busy.value)

  /** Why the crate would refuse `edit` on the draft as it is; null when it would not. A form asks before it sends. */
  const check = (edit: Edit): Refusal | null => (content.value ? editRefusal(content.value, edit) : null)

  /** Calls the application with the revision read, one call at a time. Whether it did what was asked. */
  async function send(call: (revision: number) => Promise<unknown>): Promise<boolean> {
    const read = revision.value
    if (read == null) return false
    busy.value = true
    try {
      await call(read)
      return true
    } catch (error) {
      refusal.value = refusalOf(error)
      failed.value = refusal.value == null
      return false
    } finally {
      busy.value = false
    }
  }

  /** Whether a change may be made now; the last refusal is forgotten when it may. */
  function ready(): boolean {
    if (readOnly.value || busy.value) return false
    refusal.value = null
    failed.value = false
    return true
  }

  /**
   * Makes `edit`: worked out on the draft as the crate would first, and
   * sent only when the crate would make it — refused here otherwise, the
   * application not asked. A move is sent to the place the crate would put
   * it at (`placedEdit`), and an edit that leaves the draft as it is — the
   * first moved up, a field set to what it holds — is not sent: there is
   * nothing to write. Whether the draft is as the edit leaves it.
   */
  async function apply(edit: Edit): Promise<boolean> {
    const draft = content.value
    if (!draft || !ready()) return false
    const next = applyEdit(draft, edit)
    if (!next) {
      refusal.value = editRefusal(draft, edit)
      failed.value = refusal.value == null
      return false
    }
    if (JSON.stringify(next) === JSON.stringify(draft)) return true
    // Handed plain, whatever it was built from: an application sends it, or clones it, as it is.
    const plain = JSON.parse(JSON.stringify(placedEdit(draft, edit))) as Edit
    return send((read) => options.edit(plain, read))
  }

  /** Adds `item` last, under a key made up from `prefix` unless it has one. The key, or null when it was not added. */
  async function add(item: Item, prefix: string): Promise<string | null> {
    const key = item.key || freshKey(prefix, content.value?.syllabus ?? [])
    return (await apply({ op: 'add', item: { ...item, key } })) ? key : null
  }

  /** Adds a lesson last: its key made up unless one is given, no video and no duration unless given. Its key, or null when it was not added. */
  const addLesson = ({ key = '', title, description = '', video = '', duration = 0 }: NewLesson) =>
    add({ kind: 'lesson', key, title, description, video, duration }, 'lesson')
  /** Adds a quiz last: its pool empty and one question drawn unless given. Its key, or null when it was not added. */
  const addQuiz = ({ key = '', title, description = '', draws = 1, questions = [] }: NewQuiz) =>
    add({ kind: 'quiz', key, title, description, draws, questions }, 'quiz')
  /** Adds a section last. Its key, or null when it was not added. */
  const addSection = ({ key = '', title }: NewSection) => add({ kind: 'section', key, title }, 'section')
  /** Replaces the lesson, quiz or section of `item`'s key and kind, where it is. */
  const setItem = (item: Item) => apply({ op: 'set', item })
  /** Removes the lesson, quiz or section `key`: a section alone, what it headed staying. */
  const remove = (key: string) => apply({ op: 'remove', key })
  /** Moves the lesson or quiz `key` to `position`, from 0, among those of `section`, or in the whole syllabus when none. */
  const moveItem = (key: string, position: number, section: string | null = null) =>
    apply({ op: 'move_item', key, position, section })
  /** Moves the section `key`, with what it heads, to `position`, from 0, among the sections. */
  const moveSection = (key: string, position: number) => apply({ op: 'move_section', key, position })

  /** Adds a question last to the pool of the quiz `quiz`, under a key made up unless one is given. Its key, or null when it was not added. */
  async function addQuestion(quiz: string, question: NewQuestion): Promise<string | null> {
    const pool = content.value?.syllabus.find((item) => item.kind === 'quiz' && item.key === quiz)
    const key = question.key || freshKey('question', pool?.kind === 'quiz' ? pool.questions : [])
    return (await apply({ op: 'add_question', quiz, question: { ...question, key } })) ? key : null
  }
  /** Replaces the question of `question`'s key in the pool of the quiz `quiz`, where it is. */
  const setQuestion = (quiz: string, question: Question) => apply({ op: 'set_question', quiz, question })
  /** Moves the question `question` of the quiz `quiz` to `position`, from 0, in its pool. */
  const moveQuestion = (quiz: string, question: string, position: number) =>
    apply({ op: 'move_question', quiz, question, position })
  /** Removes the question `question` from the pool of the quiz `quiz`. */
  const removeQuestion = (quiz: string, question: string) => apply({ op: 'remove_question', quiz, question })

  /** Whether `setDetails` writes: the draft can be changed, and `details` is given. */
  const canSetDetails = computed(() => !readOnly.value && options.details != null)

  /**
   * Writes the title, the summary or the settings — those given, the rest
   * as the draft has them — through `details`; refused here, the
   * application not asked, at what the crate would refuse, and not sent
   * when they are what the draft holds: there is nothing to write. Whether
   * the draft holds them.
   */
  async function setDetails(change: Partial<CourseDetails>): Promise<boolean> {
    const draft = content.value
    const call = options.details
    if (!draft || !call || !ready()) return false
    const { title, summary, settings } = { ...draft, ...change }
    const details: CourseDetails = { title, summary, settings: { ...settings } }
    refusal.value = checkContent({ ...draft, ...details })
    if (refusal.value) return false
    const same = (Object.keys(draft.settings) as (keyof Settings)[]).every(
      (name) => details.settings[name] === draft.settings[name],
    )
    if (same && details.title === draft.title && details.summary === draft.summary) return true
    return send((read) => call(details, read))
  }

  /** Publishes the draft; refused here, the application not asked, at the first reason it cannot be. Whether the application published it. */
  async function publish(): Promise<boolean> {
    if (!ready()) return false
    refusal.value = faults.value[0] ?? null
    if (refusal.value) return false
    publishing.value = true
    try {
      return await send((read) => options.publish(read))
    } finally {
      publishing.value = false
    }
  }

  return {
    version: current,
    content,
    revision,
    readOnly,
    faults,
    faultAt,
    refusal,
    refusalAt,
    stale,
    busy,
    publishing,
    failed,
    canPublish,
    canSetDetails,
    check,
    apply,
    addLesson,
    addQuiz,
    addSection,
    setItem,
    remove,
    moveItem,
    moveSection,
    addQuestion,
    setQuestion,
    moveQuestion,
    removeQuestion,
    setDetails,
    publish,
    dismiss,
    ...said,
  }
}

export type CourseEditor = ReturnType<typeof useCourseEditor>
