<script setup lang="ts">
// A course's version as its editor writes it: its title, summary and
// settings; its syllabus of sections, lessons and quizzes, in order; each quiz's
// pool of questions and each question's choices, and which are correct.
// Each refusal shows beside its part before anything is sent; a published
// version is read only. Says `saved` and `published` with the version the
// application answered, and `open` with a version picked in `versions`.
import type { Content, Version, VersionSummary } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { LONGEST_DURATION, MOST_QUESTIONS } from '../core/contract/limits.js'
import FieldRefusal from './FieldRefusal.vue'
import { useCourseEditor } from './useCourseEditor.js'

const props = defineProps<{
  version: Version
  versions?: VersionSummary[]
  save: (content: Content) => Promise<Version>
  publish: (version: Version) => Promise<Version>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{
  saved: [version: Version]
  published: [version: Version]
  open: [number: number]
}>()
defineSlots<{
  video?: (props: {
    index: number
    video: string
    set: (video: string) => void
    disabled: boolean
  }) => unknown
}>()

const editor = useCourseEditor(() => props.version, {
  save: (content) => props.save(content),
  publish: (version) => props.publish(version),
  locale: () => props.locale,
  messages: () => props.messages,
})
const {
  version: shown,
  draft,
  readOnly,
  dirty,
  refusal,
  publishRefusal,
  canSave,
  canPublish,
  busy,
  failed,
  strayRefusal,
  refusalAt,
  refusalOn,
  idOf,
  t,
} = editor

async function onSave() {
  const saved = await editor.save()
  if (saved) emit('saved', saved)
}
async function onPublish() {
  const published = await editor.publish()
  if (published) emit('published', published)
}
const setVideo = (i: number, video: string) => {
  const item = draft.syllabus[i]
  if (item?.kind === 'lesson' && !readOnly.value) item.video = video
}
</script>

<template>
  <section class="mc-editor" :data-read-only="readOnly || undefined" :data-dirty="dirty || undefined">
    <nav v-if="versions && versions.length > 0" class="mc-versions" :aria-label="t('editor.versions')">
      <ol>
        <li
          v-for="v in versions"
          :key="v.number"
          :data-current="v.number === shown.number || undefined"
          :data-state="v.published_at ? 'published' : 'draft'"
        >
          <button type="button" @click="emit('open', v.number)">
            {{ t('editor.version', { n: v.number }) }} ·
            {{ v.published_at ? t('editor.published') : t('editor.draft') }}
          </button>
        </li>
      </ol>
    </nav>
    <p v-if="readOnly" class="mc-read-only">{{ t('editor.read_only') }}</p>

    <form class="mc-editor-form" @submit.prevent="onSave">
      <fieldset class="mc-content" :disabled="readOnly || busy">
        <label class="mc-field" :data-invalid="refusalAt('title')?.code">
          {{ t('editor.title') }}
          <input v-model="draft.title" />
        </label>
        <FieldRefusal :refusal="refusalAt('title')" :t="t" />
        <label class="mc-field" :data-invalid="refusalAt('summary')?.code">
          {{ t('editor.summary') }}
          <textarea v-model="draft.summary" />
        </label>
        <FieldRefusal :refusal="refusalAt('summary')" :t="t" />
        <label class="mc-field" :data-invalid="refusalAt('settings.passing_grade')?.code">
          {{ t('editor.passing_grade') }}
          <input v-model.number="draft.settings.passing_grade" type="number" min="1" max="100" />
        </label>
        <FieldRefusal :refusal="refusalAt('settings.passing_grade')" :t="t" />
        <label class="mc-field" :data-invalid="refusalAt('settings.attempts')?.code">
          {{ t('editor.attempts') }}
          <input v-model.number="draft.settings.attempts" type="number" min="1" />
        </label>
        <FieldRefusal :refusal="refusalAt('settings.attempts')" :t="t" />
        <label class="mc-field" :data-invalid="refusalAt('settings.valid_for_months')?.code">
          {{ t('editor.valid_for_months') }}
          <input v-model.number="draft.settings.valid_for_months" type="number" min="1" />
        </label>
        <FieldRefusal :refusal="refusalAt('settings.valid_for_months')" :t="t" />
      </fieldset>

      <fieldset class="mc-syllabus-editor" :disabled="readOnly || busy">
        <legend>{{ t('editor.syllabus') }}</legend>
        <ol class="mc-items">
          <li
            v-for="(item, i) in draft.syllabus"
            :key="idOf(item)"
            class="mc-item"
            :data-kind="item.kind"
            :data-invalid="refusalAt(`syllabus[${i}]`)?.code"
          >
            <span class="mc-step-kind">{{ t(`syllabus.${item.kind}`) }}</span>
            <label class="mc-field">
              {{ t('editor.key') }}
              <input v-model="item.key" />
            </label>
            <FieldRefusal :refusal="refusalAt(`syllabus[${i}].key`)" :t="t" />
            <label class="mc-field">
              {{ t('editor.title') }}
              <input v-model="item.title" />
            </label>
            <FieldRefusal :refusal="refusalAt(`syllabus[${i}].title`)" :t="t" />
            <template v-if="item.kind !== 'section'">
              <label class="mc-field">
                {{ t('editor.description') }}
                <textarea v-model="item.description" />
              </label>
              <FieldRefusal :refusal="refusalAt(`syllabus[${i}].description`)" :t="t" />
            </template>

            <template v-if="item.kind === 'lesson'">
              <slot
                name="video"
                :index="i"
                :video="item.video"
                :set="(video: string) => setVideo(i, video)"
                :disabled="readOnly || busy"
              >
                <label class="mc-field">
                  {{ t('editor.video') }}
                  <input v-model="item.video" />
                </label>
              </slot>
              <FieldRefusal :refusal="refusalAt(`syllabus[${i}].video`)" :t="t" />
              <label class="mc-field">
                {{ t('editor.duration') }}
                <input v-model.number="item.duration" type="number" min="0" :max="LONGEST_DURATION" />
              </label>
              <FieldRefusal :refusal="refusalAt(`syllabus[${i}].duration`)" :t="t" />
            </template>
            <template v-else-if="item.kind === 'quiz'">
              <label class="mc-field">
                {{ t('editor.draws') }}
                <input v-model.number="item.draws" type="number" min="1" :max="MOST_QUESTIONS" />
              </label>
              <FieldRefusal :refusal="refusalAt(`syllabus[${i}].draws`)" :t="t" />
              <FieldRefusal :refusal="refusalOn(`syllabus[${i}].questions`)" :t="t" />
              <ol class="mc-questions" :aria-label="t('editor.questions')">
                <li v-for="(question, j) in item.questions" :key="idOf(question)" class="mc-question-editor">
                  <label class="mc-field">
                    {{ t('editor.key') }}
                    <input v-model="question.key" />
                  </label>
                  <FieldRefusal :refusal="refusalAt(`syllabus[${i}].questions[${j}].key`)" :t="t" />
                  <label class="mc-field">
                    {{ t('editor.question') }}
                    <textarea v-model="question.text" />
                  </label>
                  <FieldRefusal :refusal="refusalAt(`syllabus[${i}].questions[${j}].text`)" :t="t" />
                  <label class="mc-multiple">
                    <input
                      type="checkbox"
                      :checked="question.multiple"
                      @change="editor.setMultiple(i, j, ($event.target as HTMLInputElement).checked)"
                    />
                    {{ t('editor.multiple') }}
                  </label>
                  <ul class="mc-choices" :aria-label="t('editor.choices')">
                    <li
                      v-for="(choice, k) in question.choices"
                      :key="idOf(choice)"
                      class="mc-choice-editor"
                      :data-correct="choice.correct || undefined"
                    >
                      <label class="mc-field">
                        {{ t('editor.key') }}
                        <input v-model="choice.key" />
                      </label>
                      <label class="mc-field">
                        {{ t('editor.choice') }}
                        <input v-model="choice.text" />
                      </label>
                      <label class="mc-correct">
                        <input
                          type="checkbox"
                          :checked="choice.correct"
                          @change="editor.setCorrect(i, j, k, ($event.target as HTMLInputElement).checked)"
                        />
                        {{ t('editor.correct') }}
                      </label>
                      <button type="button" class="mc-remove" @click="editor.removeChoice(i, j, k)">
                        {{ t('editor.remove') }}
                      </button>
                      <FieldRefusal
                        :refusal="refusalAt(`syllabus[${i}].questions[${j}].choices[${k}]`)"
                        :t="t"
                      />
                    </li>
                  </ul>
                  <FieldRefusal :refusal="refusalOn(`syllabus[${i}].questions[${j}].choices`)" :t="t" />
                  <button type="button" class="mc-add" @click="editor.addChoice(i, j)">
                    {{ t('editor.add_choice') }}
                  </button>
                  <button type="button" class="mc-move" @click="editor.moveQuestion(i, j, -1)">
                    {{ t('editor.up') }}
                  </button>
                  <button type="button" class="mc-move" @click="editor.moveQuestion(i, j, 1)">
                    {{ t('editor.down') }}
                  </button>
                  <button type="button" class="mc-remove" @click="editor.removeQuestion(i, j)">
                    {{ t('editor.remove') }}
                  </button>
                </li>
              </ol>
              <button type="button" class="mc-add" @click="editor.addQuestion(i)">
                {{ t('editor.add_question') }}
              </button>
            </template>

            <button type="button" class="mc-move" @click="editor.moveItem(i, -1)">
              {{ t('editor.up') }}
            </button>
            <button type="button" class="mc-move" @click="editor.moveItem(i, 1)">
              {{ t('editor.down') }}
            </button>
            <button type="button" class="mc-remove" @click="editor.removeItem(i)">
              {{ t('editor.remove') }}
            </button>
          </li>
        </ol>
        <FieldRefusal :refusal="refusalOn('syllabus')" :t="t" />
        <button type="button" class="mc-add" @click="editor.addLesson()">{{ t('editor.add_lesson') }}</button>
        <button type="button" class="mc-add" @click="editor.addQuiz()">{{ t('editor.add_quiz') }}</button>
        <button type="button" class="mc-add" @click="editor.addSection()">
          {{ t('editor.add_section') }}
        </button>
      </fieldset>

      <div v-if="!readOnly" class="mc-editor-actions">
        <button type="submit" class="mc-save" :disabled="!canSave">
          {{ busy ? t('editor.saving') : t('editor.save') }}
        </button>
        <button type="button" class="mc-publish" :disabled="!canPublish" @click="onPublish">
          {{ busy ? t('editor.publishing') : t('editor.publish') }}
        </button>
        <FieldRefusal v-if="!refusal" :refusal="publishRefusal" :t="t" />
        <FieldRefusal :refusal="strayRefusal" :t="t" />
        <p v-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
      </div>
    </form>
  </section>
</template>
