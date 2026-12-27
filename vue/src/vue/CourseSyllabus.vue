<script setup lang="ts">
// The syllabus of a course as its learner takes it: each section's
// heading; each lesson, to watch, with whether it was seen and how long its
// video lasts; and each quiz with its best, the attempts left and whether
// one can be started or continued; which of them are done (`data-done`);
// where the learner stands as a whole, and how far along. `progress` is
// left out while it is not read, and null for a learner with no
// enrollment, who has not started.
// Picking a lesson says `watch`, a quiz `take`.
import type { Coursework, Lesson, Progress, QuizOutline } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { useSyllabus, type SyllabusRow } from './useSyllabus.js'

const props = defineProps<{
  coursework: Coursework | null | undefined
  progress?: Progress | null
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ watch: [lesson: Lesson]; take: [quiz: QuizOutline] }>()
defineSlots<{
  header?: (props: { coursework: Coursework }) => unknown
  section?: (props: { row: SyllabusRow & { kind: 'section' } }) => unknown
  lesson?: (props: { row: SyllabusRow & { kind: 'lesson' }; watch: () => void }) => unknown
  quiz?: (props: { row: SyllabusRow & { kind: 'quiz' }; take: () => void }) => unknown
  empty?: () => unknown
}>()

const { rows, status, enrolled, done, steps, percent, t, showScore } = useSyllabus(
  () => props.coursework,
  () => props.progress,
  { locale: () => props.locale, messages: () => props.messages },
)
</script>

<template>
  <section
    class="mc-syllabus"
    :data-status="status ?? undefined"
    :data-enrolled="enrolled == null ? undefined : String(enrolled)"
  >
    <header v-if="coursework" class="mc-syllabus-header">
      <slot name="header" :coursework="coursework">
        <h2>{{ coursework.title }}</h2>
        <p v-if="coursework.summary">{{ coursework.summary }}</p>
        <p v-if="status" class="mc-status" :data-status="status">{{ t(`status.${status}`) }}</p>
        <p v-else-if="enrolled === false" class="mc-status" data-status="not_started">
          {{ t('status.not_started') }}
        </p>
        <p v-if="enrolled != null" class="mc-progress" :data-percent="percent">
          {{ t('syllabus.progress', { done, steps }) }}
        </p>
      </slot>
    </header>
    <ol v-if="rows.length > 0" class="mc-steps">
      <li
        v-for="row in rows"
        :key="row.key"
        class="mc-step"
        :data-kind="row.kind"
        :data-seen="(row.kind === 'lesson' && row.seen) || undefined"
        :data-done="(row.kind !== 'section' && row.done) || undefined"
      >
        <template v-if="row.kind === 'section'">
          <slot name="section" :row="row">
            <h3 class="mc-section-title">{{ row.section.title }}</h3>
          </slot>
        </template>
        <template v-else-if="row.kind === 'lesson'">
          <slot name="lesson" :row="row" :watch="() => emit('watch', row.lesson)">
            <span class="mc-step-kind">{{ t('syllabus.lesson') }}</span>
            <strong class="mc-step-title">{{ row.lesson.title }}</strong>
            <span v-if="row.minutes != null" class="mc-minutes">{{
              t('syllabus.minutes', { n: row.minutes })
            }}</span>
            <span v-if="row.seen" class="mc-seen">{{ t('syllabus.seen') }}</span>
            <p v-if="row.lesson.description" class="mc-step-description">{{ row.lesson.description }}</p>
            <button type="button" class="mc-watch" @click="emit('watch', row.lesson)">
              {{ t('syllabus.watch') }}
            </button>
          </slot>
        </template>
        <template v-else>
          <slot name="quiz" :row="row" :take="() => emit('take', row.quiz)">
            <span class="mc-step-kind">{{ t('syllabus.quiz') }}</span>
            <strong class="mc-step-title">{{ row.quiz.title }}</strong>
            <p v-if="row.quiz.description" class="mc-step-description">{{ row.quiz.description }}</p>
            <span class="mc-draws">{{ t('syllabus.draws', { n: row.quiz.draws }) }}</span>
            <span class="mc-quiz-state" :data-state="row.state">
              {{
                row.progress?.best
                  ? t('syllabus.best', { percent: showScore(row.progress.best) })
                  : t('syllabus.not_taken')
              }}
            </span>
            <span v-if="row.attemptsLeft != null" class="mc-attempts-left" :data-left="row.attemptsLeft">
              {{
                row.attemptsLeft > 0
                  ? t('syllabus.attempts_left', { n: row.attemptsLeft })
                  : t('syllabus.spent')
              }}
            </span>
            <button
              v-if="row.canStart || row.canResume"
              type="button"
              class="mc-take"
              :data-resume="row.canResume || undefined"
              @click="emit('take', row.quiz)"
            >
              {{ row.canResume ? t('syllabus.resume') : t('syllabus.take') }}
            </button>
          </slot>
        </template>
      </li>
    </ol>
    <p v-else class="mc-empty">
      <slot name="empty">{{ t('syllabus.empty') }}</slot>
    </p>
  </section>
</template>
