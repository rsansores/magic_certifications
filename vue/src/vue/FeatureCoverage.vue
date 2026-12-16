<script setup lang="ts">
// How much of the application's features a version's videos cover: the
// share, the lessons whose video may be out of date and their
// confirmation, the features covered with the lessons that cover them, and
// those none covers. The `feature` slot is the application's — a link to
// where the feature is described.
import type { Coverage, Feature } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { useCoverage } from './useCoverage.js'

const props = defineProps<{
  coverage: Coverage | null | undefined
  confirm?: (lesson: string) => Promise<Coverage>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ confirmed: [coverage: Coverage] }>()
defineSlots<{ feature?: (props: { feature: Pick<Feature, 'key' | 'title'> }) => unknown }>()

const state = useCoverage(() => props.coverage, {
  confirm: async (lesson) => {
    if (!props.confirm) throw new Error('confirm is no longer given')
    const answered = await props.confirm(lesson)
    emit('confirmed', answered)
    return answered
  },
  canConfirm: () => props.confirm != null,
  locale: () => props.locale,
  messages: () => props.messages,
})
const {
  coverage: shown,
  covered,
  uncovered,
  stale,
  share,
  listed,
  confirming,
  canConfirm,
  busy,
  refusal,
  failed,
  t,
} = state
</script>

<template>
  <section v-if="shown" class="mc-coverage" :data-stale="stale.length > 0 || undefined">
    <p v-if="share == null" class="mc-coverage-share" data-empty>{{ t('coverage.none_listed') }}</p>
    <p v-else class="mc-coverage-share" :data-complete="uncovered.length === 0 || undefined">
      {{ t('coverage.share', { percent: state.showShare(share), covered: covered.length, listed }) }}
    </p>

    <section v-if="stale.length > 0" class="mc-coverage-stale">
      <h3 class="mc-coverage-heading">{{ t('coverage.stale', { n: stale.length }) }}</h3>
      <ul class="mc-coverage-list">
        <li
          v-for="lesson in stale"
          :key="lesson.lesson"
          class="mc-stale-lesson"
          :data-lesson="lesson.lesson"
          :data-confirming="confirming === lesson.lesson || undefined"
        >
          <span class="mc-stale-title">{{ lesson.title }}</span>
          <p v-if="lesson.changed.length > 0" class="mc-stale-changed">
            {{ t('coverage.changed', { n: lesson.changed.length }) }}
            <span v-for="feature in lesson.changed" :key="feature.key" class="mc-stale-feature">
              <slot name="feature" :feature="feature">
                <span class="mc-feature-title">{{ feature.title }}</span>
              </slot>
            </span>
          </p>
          <p v-if="lesson.gone.length > 0" class="mc-stale-gone">
            {{ t('coverage.gone', { n: lesson.gone.length }) }}
            <span v-for="key in lesson.gone" :key="key" class="mc-feature-key">{{ key }}</span>
          </p>
          <button
            v-if="canConfirm"
            type="button"
            class="mc-confirm"
            :disabled="busy"
            @click="state.confirm(lesson.lesson)"
          >
            {{ confirming === lesson.lesson ? t('coverage.confirming') : t('coverage.confirm') }}
          </button>
        </li>
      </ul>
    </section>

    <section v-if="uncovered.length > 0" class="mc-coverage-uncovered">
      <h3 class="mc-coverage-heading">{{ t('coverage.uncovered', { n: uncovered.length }) }}</h3>
      <ul class="mc-coverage-list">
        <li v-for="feature in uncovered" :key="feature.key" class="mc-feature" data-covered="false">
          <slot name="feature" :feature="feature">
            <span class="mc-feature-title">{{ feature.title }}</span>
          </slot>
        </li>
      </ul>
    </section>

    <section v-if="covered.length > 0" class="mc-coverage-covered">
      <h3 class="mc-coverage-heading">{{ t('coverage.covered', { n: covered.length }) }}</h3>
      <ul class="mc-coverage-list">
        <li v-for="feature in covered" :key="feature.key" class="mc-feature" data-covered="true">
          <slot name="feature" :feature="feature">
            <span class="mc-feature-title">{{ feature.title }}</span>
          </slot>
          <span class="mc-feature-lessons">
            {{ t('coverage.lessons', { n: feature.lessons.length }) }}
            <span v-for="lesson in feature.lessons" :key="lesson" class="mc-lesson-key">{{ lesson }}</span>
          </span>
        </li>
      </ul>
    </section>

    <p v-if="refusal" class="mc-refusal" role="alert" :data-part="refusal.part" :data-code="refusal.code">
      {{ t(`invalid.${refusal.code}`) }}
    </p>
    <p v-else-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
  </section>
</template>
