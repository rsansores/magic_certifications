<script setup lang="ts">
// One quiz as its learner takes it: the honor code, accepted before each
// attempt, and the attempts left; the questions drawn, one choice or
// several each; the result, which marks each question right or wrong and
// never shows the correct choices. `attempt` is the attempt the application
// read — the open one to continue, or a submitted one — which it gives again
// once `start` or `submit` is answered. With `save`, each choice is saved as
// it is made; a submission waits for the save under way, saying it is
// submitting, and no longer than two seconds. Says `resume` with the attempt left open, for the application
// to read it.
import type { Answer, Attempt, AttemptId, QuizProgress } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { ref } from 'vue'
import { useQuizAttempt } from './useQuizAttempt.js'

const props = defineProps<{
  quiz: QuizProgress
  attempt?: Attempt | null
  start: () => Promise<unknown>
  save?: (attempt: Attempt, answers: Answer[]) => Promise<unknown>
  submit: (attempt: Attempt, answers: Answer[]) => Promise<unknown>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ resume: [attempt: AttemptId] }>()
defineSlots<{
  honorCode?: () => unknown
  result?: (props: { attempt: Attempt }) => unknown
}>()

const quizAttempt = useQuizAttempt(
  () => props.quiz,
  () => props.attempt,
  {
    start: () => props.start(),
    save: (attempt, answers) => props.save?.(attempt, answers) ?? Promise.resolve(),
    submit: (attempt, answers) => props.submit(attempt, answers),
    locale: () => props.locale,
    messages: () => props.messages,
  },
)
const {
  accepted,
  attempt: shown,
  attemptsLeft,
  phase,
  canStart,
  canSubmit,
  busy,
  dirty,
  refusal,
  failed,
  unanswered,
  t,
  showScore,
} = quizAttempt

/** Chooses, and saves what is chosen when the application saves: again while a choice was made during a save. */
let saved: Promise<void> = Promise.resolve()
function onChoose(question: string, choice: string) {
  quizAttempt.choose(question, choice)
  if (!props.save) return
  saved = saved.then(async () => {
    while (dirty.value && (await quizAttempt.save())) {
      // What was chosen meanwhile is saved next.
    }
  })
}
/** How long, in milliseconds, a submission waits for the save under way: it carries the answers itself, so a save that does not answer does not hold it. */
const SAVE_WAIT = 2000
/** Whether a submission is waiting for the save under way, or is under way itself. */
const submitting = ref(false)
/** Submits once the save under way has answered, so that none lands on an attempt already submitted — or after `SAVE_WAIT`, whatever became of it. */
async function onSubmit() {
  if (submitting.value || !canSubmit.value) return
  submitting.value = true
  let waited: ReturnType<typeof setTimeout> | undefined
  try {
    await Promise.race([saved, new Promise((resolve) => (waited = setTimeout(resolve, SAVE_WAIT)))])
    await quizAttempt.submit()
  } finally {
    clearTimeout(waited)
    submitting.value = false
  }
}
</script>

<template>
  <section class="mc-quiz" :data-phase="phase" :data-busy="busy || submitting || undefined">
    <h2 class="mc-quiz-title">{{ quiz.title }}</h2>
    <p class="mc-attempts-left" :data-left="attemptsLeft">
      {{ t('quiz.attempts_left', { n: attemptsLeft }) }}
    </p>

    <form v-if="phase === 'honor_code'" class="mc-honor-code" @submit.prevent="quizAttempt.start()">
      <blockquote class="mc-honor-code-text">
        <slot name="honorCode">{{ t('quiz.honor_code') }}</slot>
      </blockquote>
      <label class="mc-accept" :data-accepted="accepted || undefined">
        <input v-model="accepted" type="checkbox" />
        {{ t('quiz.accept') }}
      </label>
      <button type="submit" class="mc-start" :disabled="!canStart">
        {{ busy ? t('quiz.starting') : t('quiz.start') }}
      </button>
    </form>

    <div v-else-if="phase === 'resumable'" class="mc-resume">
      <button type="button" class="mc-start" :disabled="busy" @click="emit('resume', quiz.open!)">
        {{ t('quiz.resume') }}
      </button>
    </div>

    <p v-else-if="phase === 'spent'" class="mc-spent">{{ t('quiz.spent') }}</p>

    <form
      v-else-if="shown"
      class="mc-attempt"
      :data-attempt="shown.number"
      :data-dirty="dirty || undefined"
      @submit.prevent="onSubmit()"
    >
      <fieldset
        v-for="(question, i) in shown.questions"
        :key="question.key"
        class="mc-question"
        :data-multiple="question.multiple || undefined"
        :data-right="
          quizAttempt.mark(question.key) ? String(quizAttempt.mark(question.key)!.right) : undefined
        "
        :disabled="phase === 'result' || !canSubmit || submitting"
      >
        <legend class="mc-question-text">
          <span class="mc-question-number">{{
            t('quiz.question', { n: i + 1, total: shown.questions.length })
          }}</span>
          {{ question.text }}
        </legend>
        <p class="mc-question-hint">{{ question.multiple ? t('quiz.multiple') : t('quiz.single') }}</p>
        <label
          v-for="choice in question.choices"
          :key="choice.key"
          class="mc-choice"
          :data-chosen="quizAttempt.chosen(question.key, choice.key) || undefined"
        >
          <input
            :type="question.multiple ? 'checkbox' : 'radio'"
            :name="`${shown.id}-${question.key}`"
            :value="choice.key"
            :checked="quizAttempt.chosen(question.key, choice.key)"
            @change="onChoose(question.key, choice.key)"
          />
          {{ choice.text }}
        </label>
        <p v-if="quizAttempt.mark(question.key)" class="mc-mark">
          {{ quizAttempt.mark(question.key)!.right ? t('quiz.right') : t('quiz.wrong') }}
        </p>
      </fieldset>

      <template v-if="phase === 'answering'">
        <p v-if="unanswered > 0" class="mc-unanswered" :data-unanswered="unanswered">
          {{ t('quiz.unanswered', { n: unanswered }) }}
        </p>
        <button type="submit" class="mc-submit" :disabled="!canSubmit || submitting">
          {{ busy || submitting ? t('quiz.submitting') : t('quiz.submit') }}
        </button>
      </template>
      <div v-else-if="shown.outcome" class="mc-result">
        <slot name="result" :attempt="shown">
          <p class="mc-score">
            {{
              t('quiz.score', {
                correct: shown.outcome.score.correct,
                asked: shown.outcome.score.asked,
                percent: showScore(shown.outcome.score),
              })
            }}
          </p>
        </slot>
        <button v-if="attemptsLeft > 0" type="button" class="mc-again" @click="quizAttempt.again()">
          {{ t('quiz.again') }}
        </button>
      </div>
    </form>

    <p v-if="refusal" class="mc-refusal" role="alert" :data-part="refusal.part" :data-code="refusal.code">
      {{ t(`invalid.${refusal.code}`) }}
    </p>
    <p v-else-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
  </section>
</template>
