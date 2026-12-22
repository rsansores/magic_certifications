<script setup lang="ts">
// A course's version as its editor writes it: its title, summary and
// settings; its syllabus of sections, lessons and quizzes, in order; each
// quiz's pool of questions and each question's choices, and which are
// correct. `version` is the draft the application read: each field changed
// is sent as one edit (`edit`), the title, summary and settings through
// `details`, and the application gives the version again as it is then. An
// edit the crate would refuse is not sent, and says why beside its part;
// what keeps the draft from being published shows beside its part too. A
// published version is read only. Says `open` with a version picked in
// `versions`.
import { reactive, ref } from 'vue'
import type { Choice, Item, Question, Quiz, Version, VersionSummary } from '../core/contract/types.js'
import type { Refusal } from '../core/check.js'
import { freshKey } from '../core/course.js'
import type { Edit } from '../core/edit.js'
import type { Messages } from '../core/i18n.js'
import { isAt } from '../core/refusal.js'
import { LONGEST_DURATION, MOST_QUESTIONS } from '../core/contract/limits.js'
import FieldRefusal from './FieldRefusal.vue'
import { useCourseEditor, type CourseDetails } from './useCourseEditor.js'

const props = defineProps<{
  version: Version | null | undefined
  versions?: VersionSummary[]
  edit: (edit: Edit, revision: number) => Promise<unknown>
  details?: (details: CourseDetails, revision: number) => Promise<unknown>
  publish: (revision: number) => Promise<unknown>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ open: [number: number] }>()
defineSlots<{
  video?: (props: {
    index: number
    lesson: string
    video: string
    set: (video: string) => void
    disabled: boolean
  }) => unknown
}>()

const editor = useCourseEditor(() => props.version, {
  edit: (edit, revision) => props.edit(edit, revision),
  // Read each time: the application may give it once mounted.
  details: (details, revision) => props.details?.(details, revision) ?? Promise.resolve(),
  publish: (revision) => props.publish(revision),
  locale: () => props.locale,
  messages: () => props.messages,
})
const {
  version: shown,
  content,
  readOnly,
  faults,
  refusal,
  stale,
  busy,
  publishing,
  failed,
  canPublish,
  t,
} = editor

/** The parts of a version the editor has a field for. */
const DRAWN = ['title', 'summary', 'settings', 'syllabus']
/** The last refusal at a part with no field — the version, its revision, the course. */
const stray = (): Refusal | null => {
  const refused = refusal.value
  return refused && !DRAWN.some((part) => isAt(refused.part, part)) ? refused : null
}
/** What is refused about `part` or a part inside it: the last change, or what keeps the draft from being published. */
const at = (part: string): Refusal | null => editor.refusalAt(part) ?? editor.faultAt(part)
/** What is refused about `part` itself — a list, not one of its items. */
const on = (part: string): Refusal | null => {
  const found = at(part)
  return found?.part === part ? found : null
}

const typed = (event: Event) => (event.target as HTMLInputElement).value
const ticked = (event: Event) => (event.target as HTMLInputElement).checked
const amount = (event: Event) => Number(typed(event))

const setItem = (item: Item, change: Partial<Item>) => editor.setItem({ ...item, ...change } as Item)
const setSetting = (name: keyof CourseDetails['settings'], value: number) =>
  content.value && editor.setDetails({ settings: { ...content.value.settings, [name]: value } })
const setQuestion = (quiz: Quiz, question: Question, change: Partial<Question>) =>
  editor.setQuestion(quiz.key, { ...question, ...change })
const setChoice = (quiz: Quiz, question: Question, k: number, change: Partial<Choice>) =>
  setQuestion(quiz, question, {
    choices: question.choices.map((choice, c) => (c === k ? { ...choice, ...change } : choice)),
  })
/** Marks choice `k` correct or not; on a single-choice question, the only one correct. */
const setCorrect = (quiz: Quiz, question: Question, k: number, correct: boolean) =>
  setQuestion(quiz, question, {
    choices: question.choices.map((choice, c) =>
      c === k
        ? { ...choice, correct }
        : correct && !question.multiple
          ? { ...choice, correct: false }
          : choice,
    ),
  })
/** Makes a question single or multiple choice; single, it keeps only its first correct choice. */
function setMultiple(quiz: Quiz, question: Question, multiple: boolean) {
  const first = question.choices.findIndex((choice) => choice.correct)
  return setQuestion(quiz, question, {
    multiple,
    choices: multiple
      ? question.choices
      : question.choices.map((choice, c) => (c === first ? choice : { ...choice, correct: false })),
  })
}
const removeChoice = (quiz: Quiz, question: Question, k: number) =>
  setQuestion(quiz, question, { choices: question.choices.filter((_, c) => c !== k) })

/** What is typed for what is added next, until it is: an item's title, a question, a choice. */
const adding = ref('')
const pending = reactive<Record<string, string>>({})

async function addItem(kind: Item['kind']) {
  const title = adding.value
  const add = { lesson: editor.addLesson, quiz: editor.addQuiz, section: editor.addSection }[kind]
  if (await add({ title })) adding.value = ''
}
/** Adds a question with two choices to write, the first correct. */
async function addQuestion(quiz: Quiz) {
  const text = pending[quiz.key] ?? ''
  const choices = [1, 2].map((n) => ({
    key: `choice-${n}`,
    text: t('editor.choice_n', { n }),
    correct: n === 1,
  }))
  if (await editor.addQuestion(quiz.key, { text, multiple: false, choices })) pending[quiz.key] = ''
}
async function addChoice(quiz: Quiz, question: Question) {
  const slot = `${quiz.key}/${question.key}`
  const choice = { key: freshKey('choice', question.choices), text: pending[slot] ?? '', correct: false }
  if (await setQuestion(quiz, question, { choices: [...question.choices, choice] })) pending[slot] = ''
}

/** Where a step is among those it moves among, and how many they are: a section among the sections, a lesson or a quiz in the whole syllabus. */
function placeOf(item: Item, i: number): { at: number; of: number } {
  const syllabus = content.value?.syllabus ?? []
  if (item.kind !== 'section') return { at: i, of: syllabus.length }
  const sections = syllabus.filter((each) => each.kind === 'section')
  return { at: sections.findIndex((each) => each.key === item.key), of: sections.length }
}
/** Whether a step has a place to move to, `by` one up or down: the first goes no further up, the last no further down. */
function canMove(item: Item, i: number, by: number): boolean {
  const { at, of } = placeOf(item, i)
  return at + by >= 0 && at + by < of
}
/** Moves a step one place up or down the syllabus: a section among the sections, with what it heads. */
function move(item: Item, i: number, by: number) {
  if (!canMove(item, i, by)) return
  const to = placeOf(item, i).at + by
  return item.kind === 'section' ? editor.moveSection(item.key, to) : editor.moveItem(item.key, to)
}
</script>

<template>
  <section
    class="mc-editor"
    :data-read-only="readOnly || undefined"
    :data-busy="busy || undefined"
    :data-stale="stale || undefined"
  >
    <nav v-if="versions && versions.length > 0" class="mc-versions" :aria-label="t('editor.versions')">
      <ol>
        <li
          v-for="v in versions"
          :key="v.number"
          :data-current="v.number === shown?.number || undefined"
          :data-state="v.published_at ? 'published' : 'draft'"
        >
          <button type="button" @click="emit('open', v.number)">
            {{ t('editor.version', { n: v.number }) }} ·
            {{ v.published_at ? t('editor.published') : t('editor.draft') }}
          </button>
        </li>
      </ol>
    </nav>
    <p v-if="shown && readOnly" class="mc-read-only">{{ t('editor.read_only') }}</p>

    <form v-if="content" class="mc-editor-form" @submit.prevent>
      <fieldset class="mc-content" :disabled="readOnly || busy || !details">
        <label class="mc-field" :data-invalid="at('title')?.code">
          {{ t('editor.title') }}
          <input :value="content.title" @change="editor.setDetails({ title: typed($event) })" />
        </label>
        <FieldRefusal :refusal="at('title')" :t="t" />
        <label class="mc-field" :data-invalid="at('summary')?.code">
          {{ t('editor.summary') }}
          <textarea :value="content.summary" @change="editor.setDetails({ summary: typed($event) })" />
        </label>
        <FieldRefusal :refusal="at('summary')" :t="t" />
        <label class="mc-field" :data-invalid="at('settings.passing_grade')?.code">
          {{ t('editor.passing_grade') }}
          <input
            :value="content.settings.passing_grade"
            type="number"
            min="1"
            max="100"
            @change="setSetting('passing_grade', amount($event))"
          />
        </label>
        <FieldRefusal :refusal="at('settings.passing_grade')" :t="t" />
        <label class="mc-field" :data-invalid="at('settings.attempts')?.code">
          {{ t('editor.attempts') }}
          <input
            :value="content.settings.attempts"
            type="number"
            min="1"
            @change="setSetting('attempts', amount($event))"
          />
        </label>
        <FieldRefusal :refusal="at('settings.attempts')" :t="t" />
        <label class="mc-field" :data-invalid="at('settings.valid_for_months')?.code">
          {{ t('editor.valid_for_months') }}
          <input
            :value="content.settings.valid_for_months"
            type="number"
            min="1"
            @change="setSetting('valid_for_months', amount($event))"
          />
        </label>
        <FieldRefusal :refusal="at('settings.valid_for_months')" :t="t" />
      </fieldset>

      <fieldset class="mc-syllabus-editor" :disabled="readOnly || busy">
        <legend>{{ t('editor.syllabus') }}</legend>
        <ol class="mc-items">
          <li
            v-for="(item, i) in content.syllabus"
            :key="item.key"
            class="mc-item"
            :data-kind="item.kind"
            :data-key="item.key"
            :data-invalid="at(`syllabus[${i}]`)?.code"
          >
            <span class="mc-step-kind">{{ t(`syllabus.${item.kind}`) }}</span>
            <span class="mc-key">{{ item.key }}</span>
            <label class="mc-field">
              {{ t('editor.title') }}
              <input :value="item.title" @change="setItem(item, { title: typed($event) })" />
            </label>
            <FieldRefusal :refusal="at(`syllabus[${i}].title`)" :t="t" />
            <template v-if="item.kind !== 'section'">
              <label class="mc-field">
                {{ t('editor.description') }}
                <textarea :value="item.description" @change="setItem(item, { description: typed($event) })" />
              </label>
              <FieldRefusal :refusal="at(`syllabus[${i}].description`)" :t="t" />
            </template>

            <template v-if="item.kind === 'lesson'">
              <slot
                name="video"
                :index="i"
                :lesson="item.key"
                :video="item.video"
                :set="(video: string) => void setItem(item, { video })"
                :disabled="readOnly || busy"
              >
                <label class="mc-field">
                  {{ t('editor.video') }}
                  <input :value="item.video" @change="setItem(item, { video: typed($event) })" />
                </label>
              </slot>
              <FieldRefusal :refusal="at(`syllabus[${i}].video`)" :t="t" />
              <label class="mc-field">
                {{ t('editor.duration') }}
                <input
                  :value="item.duration"
                  type="number"
                  min="0"
                  :max="LONGEST_DURATION"
                  @change="setItem(item, { duration: amount($event) })"
                />
              </label>
              <FieldRefusal :refusal="at(`syllabus[${i}].duration`)" :t="t" />
            </template>
            <template v-else-if="item.kind === 'quiz'">
              <label class="mc-field">
                {{ t('editor.draws') }}
                <input
                  :value="item.draws"
                  type="number"
                  min="1"
                  :max="MOST_QUESTIONS"
                  @change="setItem(item, { draws: amount($event) })"
                />
              </label>
              <FieldRefusal :refusal="at(`syllabus[${i}].draws`)" :t="t" />
              <FieldRefusal :refusal="on(`syllabus[${i}].questions`)" :t="t" />
              <ol class="mc-questions" :aria-label="t('editor.questions')">
                <li
                  v-for="(question, j) in item.questions"
                  :key="question.key"
                  class="mc-question-editor"
                  :data-key="question.key"
                >
                  <span class="mc-key">{{ question.key }}</span>
                  <label class="mc-field">
                    {{ t('editor.question') }}
                    <textarea
                      :value="question.text"
                      @change="setQuestion(item, question, { text: typed($event) })"
                    />
                  </label>
                  <label class="mc-multiple">
                    <input
                      type="checkbox"
                      :checked="question.multiple"
                      @change="setMultiple(item, question, ticked($event))"
                    />
                    {{ t('editor.multiple') }}
                  </label>
                  <ul class="mc-choices" :aria-label="t('editor.choices')">
                    <li
                      v-for="(choice, k) in question.choices"
                      :key="choice.key"
                      class="mc-choice-editor"
                      :data-key="choice.key"
                      :data-correct="choice.correct || undefined"
                    >
                      <label class="mc-field">
                        {{ t('editor.choice') }}
                        <input
                          :value="choice.text"
                          @change="setChoice(item, question, k, { text: typed($event) })"
                        />
                      </label>
                      <label class="mc-correct">
                        <input
                          type="checkbox"
                          :checked="choice.correct"
                          @change="setCorrect(item, question, k, ticked($event))"
                        />
                        {{ t('editor.correct') }}
                      </label>
                      <button type="button" class="mc-remove" @click="removeChoice(item, question, k)">
                        {{ t('editor.remove') }}
                      </button>
                    </li>
                  </ul>
                  <label class="mc-field mc-new">
                    {{ t('editor.choice') }}
                    <input v-model="pending[`${item.key}/${question.key}`]" />
                  </label>
                  <button type="button" class="mc-add" @click="addChoice(item, question)">
                    {{ t('editor.add_choice') }}
                  </button>
                  <FieldRefusal :refusal="at(`syllabus[${i}].questions[${j}]`)" :t="t" />
                  <button
                    type="button"
                    class="mc-move"
                    :disabled="j === 0"
                    @click="editor.moveQuestion(item.key, question.key, j - 1)"
                  >
                    {{ t('editor.up') }}
                  </button>
                  <button
                    type="button"
                    class="mc-move"
                    :disabled="j === item.questions.length - 1"
                    @click="editor.moveQuestion(item.key, question.key, j + 1)"
                  >
                    {{ t('editor.down') }}
                  </button>
                  <button
                    type="button"
                    class="mc-remove"
                    @click="editor.removeQuestion(item.key, question.key)"
                  >
                    {{ t('editor.remove') }}
                  </button>
                </li>
              </ol>
              <label class="mc-field mc-new">
                {{ t('editor.question') }}
                <textarea v-model="pending[item.key]" />
              </label>
              <button type="button" class="mc-add" @click="addQuestion(item)">
                {{ t('editor.add_question') }}
              </button>
              <FieldRefusal :refusal="at(`syllabus[${i}].questions[${item.questions.length}]`)" :t="t" />
            </template>

            <button
              type="button"
              class="mc-move"
              :disabled="!canMove(item, i, -1)"
              @click="move(item, i, -1)"
            >
              {{ t('editor.up') }}
            </button>
            <button type="button" class="mc-move" :disabled="!canMove(item, i, 1)" @click="move(item, i, 1)">
              {{ t('editor.down') }}
            </button>
            <button type="button" class="mc-remove" @click="editor.remove(item.key)">
              {{ t('editor.remove') }}
            </button>
          </li>
        </ol>
        <FieldRefusal :refusal="on('syllabus')" :t="t" />
        <label class="mc-field mc-new">
          {{ t('editor.title') }}
          <input v-model="adding" />
        </label>
        <button type="button" class="mc-add" @click="addItem('lesson')">{{ t('editor.add_lesson') }}</button>
        <button type="button" class="mc-add" @click="addItem('quiz')">{{ t('editor.add_quiz') }}</button>
        <button type="button" class="mc-add" @click="addItem('section')">
          {{ t('editor.add_section') }}
        </button>
        <FieldRefusal :refusal="editor.refusalAt(`syllabus[${content.syllabus.length}]`)" :t="t" />
      </fieldset>

      <div v-if="!readOnly" class="mc-editor-actions">
        <button type="button" class="mc-publish" :disabled="!canPublish" @click="editor.publish()">
          {{ publishing ? t('editor.publishing') : t('editor.publish') }}
        </button>
        <ul v-if="faults.length > 0" class="mc-faults" :data-faults="faults.length">
          <li v-for="fault in faults" :key="`${fault.part}:${fault.code}`">
            <FieldRefusal :refusal="fault" :t="t" />
          </li>
        </ul>
        <FieldRefusal :refusal="stray()" :t="t" />
        <p v-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
      </div>
    </form>
  </section>
</template>
