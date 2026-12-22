<script setup lang="ts">
// A course's version as its editor writes it: its title, summary and
// settings; its syllabus of sections, lessons and quizzes, in order; each
// quiz's pool of questions and each question's choices, and which are
// correct. `version` is the draft the application read: each field changed
// is sent as one edit (`edit`), the title, summary and settings through
// `details`, and the application gives the version again as it is then. An
// edit the crate would refuse is not sent, and says why beside its part;
// what keeps the draft from being published shows beside its part too.
// What was typed stays in its field while its change is under way, and when
// it is refused; the fields are not disabled meanwhile, and a change made
// then is sent after the one before it. A
// published version is read only. Says `open` with a version picked in
// `versions`.
import { reactive, ref } from 'vue'
import type { Choice, Item, Question, Version, VersionSummary } from '../core/contract/types.js'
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

// One change after the other, each worked out on the draft as it is when
// its turn comes: the fields stay enabled while a change is under way — a
// person filling them with Tab keeps their place — and a change made
// meanwhile waits for the draft the one before it left.
let queue: Promise<unknown> = Promise.resolve()
function after<T>(change: () => T | Promise<T>): Promise<T> {
  const next = queue.then(change)
  queue = next.catch(() => undefined)
  return next
}

/**
 * What was typed in a field whose change is under way, or was refused: it
 * stays in the field, the refusal beside it, rather than the draft's value
 * coming back over it. It goes once the change is made, and once the draft
 * given holds another value for the field than the one it was typed over.
 */
const held = reactive<Record<string, { typed: string; over: string | number; refusal: Refusal | null }>>({})
const kept = (field: string, value: string | number) => {
  const entry = held[field]
  return entry && entry.over === value ? entry : null
}
/** What the field `field` shows: what was typed in it, while that is not the draft's yet; the draft's `value` otherwise. */
const shownIn = (field: string, value: string | number) => kept(field, value)?.typed ?? value
/** What the change typed in `field` was refused for, while what was typed is still in it. */
const refusedIn = (field: string, value: string | number) => kept(field, value)?.refusal ?? null
/** Sends what was typed in `field`, over the draft's `value`, when its turn comes; refused, it stays in the field. */
async function write(
  field: string,
  value: string | number,
  event: Event,
  send: (typed: string) => boolean | null | undefined | Promise<boolean | null | undefined>,
) {
  const entry = { typed: typed(event), over: value, refusal: null as Refusal | null }
  held[field] = entry
  const made = await after(() => send(entry.typed))
  const now = held[field]
  // Another change of the same field was typed meanwhile: it is the one kept.
  if (!now || now.typed !== entry.typed || now.over !== entry.over) return
  if (made) delete held[field]
  else now.refusal = refusal.value
}

const itemOf = (key: string) => content.value?.syllabus.find((item) => item.key === key)
const questionOf = (quiz: string, key: string) => {
  const pool = itemOf(quiz)
  return pool?.kind === 'quiz' ? pool.questions.find((question) => question.key === key) : undefined
}
/** Changes the lesson, quiz or section `key` as the draft has it when the change is made, not as it was drawn. */
const setItem = (key: string, change: Partial<Item>) => {
  const item = itemOf(key)
  return item ? editor.setItem({ ...item, ...change } as Item) : false
}
const setSetting = (name: keyof CourseDetails['settings'], value: number) =>
  content.value ? editor.setDetails({ settings: { ...content.value.settings, [name]: value } }) : false
/** Changes the question `key` of the quiz `quiz` as the draft has it when the change is made. */
const setQuestion = (quiz: string, key: string, change: (question: Question) => Partial<Question>) => {
  const question = questionOf(quiz, key)
  return question ? editor.setQuestion(quiz, { ...question, ...change(question) }) : false
}
const setChoice = (quiz: string, question: string, key: string, change: Partial<Choice>) =>
  setQuestion(quiz, question, ({ choices }) => ({
    choices: choices.map((choice) => (choice.key === key ? { ...choice, ...change } : choice)),
  }))
/** Marks the choice `key` correct or not; on a single-choice question, the only one correct. */
const setCorrect = (quiz: string, question: string, key: string, correct: boolean) =>
  setQuestion(quiz, question, ({ choices, multiple }) => ({
    choices: choices.map((choice) =>
      choice.key === key
        ? { ...choice, correct }
        : correct && !multiple
          ? { ...choice, correct: false }
          : choice,
    ),
  }))
/** Makes a question single or multiple choice; single, it keeps only its first correct choice. */
const setMultiple = (quiz: string, question: string, multiple: boolean) =>
  setQuestion(quiz, question, ({ choices }) => {
    const first = choices.findIndex((choice) => choice.correct)
    return {
      multiple,
      choices: multiple
        ? choices
        : choices.map((choice, c) => (c === first ? choice : { ...choice, correct: false })),
    }
  })
const removeChoice = (quiz: string, question: string, key: string) =>
  setQuestion(quiz, question, ({ choices }) => ({ choices: choices.filter((choice) => choice.key !== key) }))
/** A box ticked, or not, sent when its turn comes. */
const tick = (event: Event, send: (ticked: boolean) => unknown) => {
  const value = ticked(event)
  return after(() => send(value))
}

/** What is typed for what is added next, until it is: an item's title, a question, a choice. */
const adding = ref('')
const pending = reactive<Record<string, string>>({})

async function addItem(kind: Item['kind']) {
  const title = adding.value
  const add = { lesson: editor.addLesson, quiz: editor.addQuiz, section: editor.addSection }[kind]
  if ((await after(() => add({ title }))) && adding.value === title) adding.value = ''
}
/** Adds a question with two choices to write, the first correct. */
async function addQuestion(quiz: string) {
  const text = pending[quiz] ?? ''
  const choices = [1, 2].map((n) => ({
    key: `choice-${n}`,
    text: t('editor.choice_n', { n }),
    correct: n === 1,
  }))
  const added = await after(() => editor.addQuestion(quiz, { text, multiple: false, choices }))
  if (added && pending[quiz] === text) pending[quiz] = ''
}
async function addChoice(quiz: string, question: string) {
  const slot = `${quiz}/${question}`
  const text = pending[slot] ?? ''
  const added = await after(() =>
    setQuestion(quiz, question, ({ choices }) => ({
      choices: [...choices, { key: freshKey('choice', choices), text, correct: false }],
    })),
  )
  if (added && pending[slot] === text) pending[slot] = ''
}

/** Where a step is among those it moves among, and how many they are: a section among the sections, a lesson or a quiz in the whole syllabus. */
function placeOf(key: string): { at: number; of: number; section: boolean } {
  const syllabus = content.value?.syllabus ?? []
  const section = itemOf(key)?.kind === 'section'
  const among = section ? syllabus.filter((each) => each.kind === 'section') : syllabus
  return { at: among.findIndex((each) => each.key === key), of: among.length, section }
}
/** Whether a step has a place to move to, `by` one up or down: the first goes no further up, the last no further down. */
function canMove(key: string, by: number): boolean {
  const { at, of } = placeOf(key)
  return at >= 0 && at + by >= 0 && at + by < of
}
/** Moves a step one place up or down the syllabus, from where it is when its turn comes: a section among the sections, with what it heads. */
const move = (key: string, by: number) =>
  after(() => {
    if (!canMove(key, by)) return false
    const { at, section } = placeOf(key)
    return section ? editor.moveSection(key, at + by) : editor.moveItem(key, at + by)
  })
/** Moves a question one place up or down its pool, from where it is when its turn comes. */
const moveQuestion = (quiz: string, question: string, by: number) =>
  after(() => {
    const pool = itemOf(quiz)
    const at = pool?.kind === 'quiz' ? pool.questions.findIndex((each) => each.key === question) : -1
    const to = at + by
    if (pool?.kind !== 'quiz' || at < 0 || to < 0 || to >= pool.questions.length) return false
    return editor.moveQuestion(quiz, question, to)
  })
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
      <fieldset class="mc-content" :disabled="readOnly || !details" :aria-busy="busy">
        <label class="mc-field" :data-invalid="at('title')?.code">
          {{ t('editor.title') }}
          <input
            :value="shownIn('title', content.title)"
            @change="write('title', content.title, $event, (title) => editor.setDetails({ title }))"
          />
        </label>
        <FieldRefusal :refusal="refusedIn('title', content.title) ?? at('title')" :t="t" />
        <label class="mc-field" :data-invalid="at('summary')?.code">
          {{ t('editor.summary') }}
          <textarea
            :value="shownIn('summary', content.summary)"
            @change="write('summary', content.summary, $event, (summary) => editor.setDetails({ summary }))"
          />
        </label>
        <FieldRefusal :refusal="refusedIn('summary', content.summary) ?? at('summary')" :t="t" />
        <label class="mc-field" :data-invalid="at('settings.passing_grade')?.code">
          {{ t('editor.passing_grade') }}
          <input
            :value="shownIn('settings.passing_grade', content.settings.passing_grade)"
            type="number"
            min="1"
            max="100"
            @change="
              write('settings.passing_grade', content.settings.passing_grade, $event, (n) =>
                setSetting('passing_grade', Number(n)),
              )
            "
          />
        </label>
        <FieldRefusal
          :refusal="
            refusedIn('settings.passing_grade', content.settings.passing_grade) ??
            at('settings.passing_grade')
          "
          :t="t"
        />
        <label class="mc-field" :data-invalid="at('settings.attempts')?.code">
          {{ t('editor.attempts') }}
          <input
            :value="shownIn('settings.attempts', content.settings.attempts)"
            type="number"
            min="1"
            @change="
              write('settings.attempts', content.settings.attempts, $event, (n) =>
                setSetting('attempts', Number(n)),
              )
            "
          />
        </label>
        <FieldRefusal
          :refusal="refusedIn('settings.attempts', content.settings.attempts) ?? at('settings.attempts')"
          :t="t"
        />
        <label class="mc-field" :data-invalid="at('settings.valid_for_months')?.code">
          {{ t('editor.valid_for_months') }}
          <input
            :value="shownIn('settings.valid_for_months', content.settings.valid_for_months)"
            type="number"
            min="1"
            @change="
              write('settings.valid_for_months', content.settings.valid_for_months, $event, (n) =>
                setSetting('valid_for_months', Number(n)),
              )
            "
          />
        </label>
        <FieldRefusal
          :refusal="
            refusedIn('settings.valid_for_months', content.settings.valid_for_months) ??
            at('settings.valid_for_months')
          "
          :t="t"
        />
      </fieldset>

      <fieldset class="mc-syllabus-editor" :disabled="readOnly" :aria-busy="busy">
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
              <input
                :value="shownIn(`${item.key}.title`, item.title)"
                @change="
                  write(`${item.key}.title`, item.title, $event, (title) => setItem(item.key, { title }))
                "
              />
            </label>
            <FieldRefusal
              :refusal="refusedIn(`${item.key}.title`, item.title) ?? at(`syllabus[${i}].title`)"
              :t="t"
            />
            <template v-if="item.kind !== 'section'">
              <label class="mc-field">
                {{ t('editor.description') }}
                <textarea
                  :value="shownIn(`${item.key}.description`, item.description)"
                  @change="
                    write(`${item.key}.description`, item.description, $event, (description) =>
                      setItem(item.key, { description }),
                    )
                  "
                />
              </label>
              <FieldRefusal
                :refusal="
                  refusedIn(`${item.key}.description`, item.description) ?? at(`syllabus[${i}].description`)
                "
                :t="t"
              />
            </template>

            <template v-if="item.kind === 'lesson'">
              <slot
                name="video"
                :index="i"
                :lesson="item.key"
                :video="item.video"
                :set="(video: string) => void after(() => setItem(item.key, { video }))"
                :disabled="readOnly"
              >
                <label class="mc-field">
                  {{ t('editor.video') }}
                  <input
                    :value="shownIn(`${item.key}.video`, item.video)"
                    @change="
                      write(`${item.key}.video`, item.video, $event, (video) => setItem(item.key, { video }))
                    "
                  />
                </label>
              </slot>
              <FieldRefusal
                :refusal="refusedIn(`${item.key}.video`, item.video) ?? at(`syllabus[${i}].video`)"
                :t="t"
              />
              <label class="mc-field">
                {{ t('editor.duration') }}
                <input
                  :value="shownIn(`${item.key}.duration`, item.duration)"
                  type="number"
                  min="0"
                  :max="LONGEST_DURATION"
                  @change="
                    write(`${item.key}.duration`, item.duration, $event, (n) =>
                      setItem(item.key, { duration: Number(n) }),
                    )
                  "
                />
              </label>
              <FieldRefusal
                :refusal="refusedIn(`${item.key}.duration`, item.duration) ?? at(`syllabus[${i}].duration`)"
                :t="t"
              />
            </template>
            <template v-else-if="item.kind === 'quiz'">
              <label class="mc-field">
                {{ t('editor.draws') }}
                <input
                  :value="shownIn(`${item.key}.draws`, item.draws)"
                  type="number"
                  min="1"
                  :max="MOST_QUESTIONS"
                  @change="
                    write(`${item.key}.draws`, item.draws, $event, (n) =>
                      setItem(item.key, { draws: Number(n) }),
                    )
                  "
                />
              </label>
              <FieldRefusal
                :refusal="refusedIn(`${item.key}.draws`, item.draws) ?? at(`syllabus[${i}].draws`)"
                :t="t"
              />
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
                      :value="shownIn(`${item.key}/${question.key}.text`, question.text)"
                      @change="
                        write(`${item.key}/${question.key}.text`, question.text, $event, (text) =>
                          setQuestion(item.key, question.key, () => ({ text })),
                        )
                      "
                    />
                  </label>
                  <label class="mc-multiple">
                    <input
                      type="checkbox"
                      :checked="question.multiple"
                      @change="tick($event, (multiple) => setMultiple(item.key, question.key, multiple))"
                    />
                    {{ t('editor.multiple') }}
                  </label>
                  <ul class="mc-choices" :aria-label="t('editor.choices')">
                    <li
                      v-for="choice in question.choices"
                      :key="choice.key"
                      class="mc-choice-editor"
                      :data-key="choice.key"
                      :data-correct="choice.correct || undefined"
                    >
                      <label class="mc-field">
                        {{ t('editor.choice') }}
                        <input
                          :value="shownIn(`${item.key}/${question.key}/${choice.key}.text`, choice.text)"
                          @change="
                            write(
                              `${item.key}/${question.key}/${choice.key}.text`,
                              choice.text,
                              $event,
                              (text) => setChoice(item.key, question.key, choice.key, { text }),
                            )
                          "
                        />
                      </label>
                      <label class="mc-correct">
                        <input
                          type="checkbox"
                          :checked="choice.correct"
                          @change="
                            tick($event, (correct) => setCorrect(item.key, question.key, choice.key, correct))
                          "
                        />
                        {{ t('editor.correct') }}
                      </label>
                      <button
                        type="button"
                        class="mc-remove"
                        @click="after(() => removeChoice(item.key, question.key, choice.key))"
                      >
                        {{ t('editor.remove') }}
                      </button>
                    </li>
                  </ul>
                  <label class="mc-field mc-new">
                    {{ t('editor.choice') }}
                    <input v-model="pending[`${item.key}/${question.key}`]" />
                  </label>
                  <button type="button" class="mc-add" @click="addChoice(item.key, question.key)">
                    {{ t('editor.add_choice') }}
                  </button>
                  <FieldRefusal
                    :refusal="
                      refusedIn(`${item.key}/${question.key}.text`, question.text) ??
                      question.choices
                        .map((choice) =>
                          refusedIn(`${item.key}/${question.key}/${choice.key}.text`, choice.text),
                        )
                        .find((refused) => refused != null) ??
                      at(`syllabus[${i}].questions[${j}]`)
                    "
                    :t="t"
                  />
                  <button
                    type="button"
                    class="mc-move"
                    :disabled="j === 0"
                    @click="moveQuestion(item.key, question.key, -1)"
                  >
                    {{ t('editor.up') }}
                  </button>
                  <button
                    type="button"
                    class="mc-move"
                    :disabled="j === item.questions.length - 1"
                    @click="moveQuestion(item.key, question.key, 1)"
                  >
                    {{ t('editor.down') }}
                  </button>
                  <button
                    type="button"
                    class="mc-remove"
                    @click="after(() => editor.removeQuestion(item.key, question.key))"
                  >
                    {{ t('editor.remove') }}
                  </button>
                </li>
              </ol>
              <label class="mc-field mc-new">
                {{ t('editor.question') }}
                <textarea v-model="pending[item.key]" />
              </label>
              <button type="button" class="mc-add" @click="addQuestion(item.key)">
                {{ t('editor.add_question') }}
              </button>
              <FieldRefusal :refusal="at(`syllabus[${i}].questions[${item.questions.length}]`)" :t="t" />
            </template>

            <button
              type="button"
              class="mc-move"
              :disabled="!canMove(item.key, -1)"
              @click="move(item.key, -1)"
            >
              {{ t('editor.up') }}
            </button>
            <button
              type="button"
              class="mc-move"
              :disabled="!canMove(item.key, 1)"
              @click="move(item.key, 1)"
            >
              {{ t('editor.down') }}
            </button>
            <button type="button" class="mc-remove" @click="after(() => editor.remove(item.key))">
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
        <button
          type="button"
          class="mc-publish"
          :disabled="!canPublish"
          @click="after(() => editor.publish())"
        >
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
