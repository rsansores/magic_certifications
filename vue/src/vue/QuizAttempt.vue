<script setup lang="ts">
// One quiz as its learner takes it: the honor code, accepted before each
// attempt, and the attempts left; the questions drawn, one choice or
// several each; the result, which marks each question right or wrong and
// never shows the correct choices. Says `submitted` with the attempt the
// application answered.
import type { Answer, Attempt, AttemptId, QuizProgress } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { useQuizAttempt } from './useQuizAttempt.js'

const props = defineProps<{
  quiz: QuizProgress
  start: () => Promise<Attempt>
  resume: (id: AttemptId) => Promise<Attempt>
  submit: (attempt: Attempt, answers: Answer[]) => Promise<Attempt>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ submitted: [attempt: Attempt] }>()
defineSlots<{
  honorCode?: () => unknown
  result?: (props: { attempt: Attempt }) => unknown
}>()

const quizAttempt = useQuizAttempt(() => props.quiz, {
  start: () => props.start(),
  resume: (id) => props.resume(id),
  submit: (attempt, answers) => props.submit(attempt, answers),
  locale: () => props.locale,
  messages: () => props.messages,
})
const { accepted, attempt, attemptsLeft, phase, canStart, busy, refusal, failed, unanswered, t, showScore } =
  quizAttempt

async function onSubmit() {
  const submitted = await quizAttempt.submit()
  if (submitted) emit('submitted', submitted)
}
</script>

<template>
  <section class="mc-quiz" :data-phase="phase" :data-busy="busy || undefined">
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
      <button type="button" class="mc-start" :disabled="busy" @click="quizAttempt.resume()">
        {{ t('quiz.resume') }}
      </button>
    </div>

    <p v-else-if="phase === 'spent'" class="mc-spent">{{ t('quiz.spent') }}</p>

    <form v-else-if="attempt" class="mc-attempt" :data-attempt="attempt.number" @submit.prevent="onSubmit">
      <fieldset
        v-for="(question, i) in attempt.questions"
        :key="question.key"
        class="mc-question"
        :data-multiple="question.multiple || undefined"
        :data-right="
          quizAttempt.mark(question.key) ? String(quizAttempt.mark(question.key)!.right) : undefined
        "
        :disabled="phase === 'result' || busy"
      >
        <legend class="mc-question-text">
          <span class="mc-question-number">{{
            t('quiz.question', { n: i + 1, total: attempt.questions.length })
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
            :name="`${attempt.id}-${question.key}`"
            :value="choice.key"
            :checked="quizAttempt.chosen(question.key, choice.key)"
            @change="quizAttempt.choose(question.key, choice.key)"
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
        <button type="submit" class="mc-submit" :disabled="busy">
          {{ busy ? t('quiz.submitting') : t('quiz.submit') }}
        </button>
      </template>
      <div v-else-if="attempt.outcome" class="mc-result">
        <slot name="result" :attempt="attempt">
          <p class="mc-score">
            {{
              t('quiz.score', {
                correct: attempt.outcome.score.correct,
                asked: attempt.outcome.score.asked,
                percent: showScore(attempt.outcome.score),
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
