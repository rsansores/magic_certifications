<script setup lang="ts">
// The final grade and where the enrollment stands: once it certifies, the
// name the certificate prints, confirmed or corrected, and the claim;
// failed, what is left. Says `claimed` with the certificate issued.
import type { Certificate, Progress } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import FieldRefusal from './FieldRefusal.vue'
import { useGradeClaim } from './useGrade.js'

const props = defineProps<{
  progress: Progress | null | undefined
  passing?: number
  holder?: string
  claim: (holder: string) => Promise<Certificate>
  locale?: string
  messages?: Messages
}>()
const emit = defineEmits<{ claimed: [certificate: Certificate] }>()
defineSlots<{
  claimed?: (props: { certificate: Certificate | null }) => unknown
  failed?: () => unknown
}>()

const state = useGradeClaim(() => props.progress, {
  passing: () => props.passing,
  holder: () => props.holder,
  claim: (holder) => props.claim(holder),
  locale: () => props.locale,
  messages: () => props.messages,
})
const {
  status,
  grade,
  passing: passingGrade,
  holder: name,
  holderInvalid,
  canClaim,
  certificate,
  busy,
  refusal,
  failed,
  t,
  showGrade,
} = state

async function onClaim() {
  const claimed = await state.claim()
  if (claimed) emit('claimed', claimed)
}
</script>

<template>
  <section class="mc-grade" :data-status="status ?? undefined">
    <p class="mc-grade-value">
      <span class="mc-grade-label">{{ t('grade.final') }}</span>
      <strong>{{ grade == null ? '—' : showGrade(grade) }}</strong>
      <span class="mc-passing">{{ t('grade.passing', { passing: passingGrade }) }}</span>
    </p>
    <p v-if="status" class="mc-status" :data-status="status">{{ t(`status.${status}`) }}</p>

    <form v-if="status === 'claimable'" class="mc-claim" @submit.prevent="onClaim">
      <label class="mc-holder" :data-invalid="holderInvalid?.code">
        {{ t('claim.holder') }}
        <input v-model="name" autocomplete="name" :aria-invalid="holderInvalid != null" />
      </label>
      <FieldRefusal :refusal="holderInvalid" :t="t" />
      <button type="submit" class="mc-claim-submit" :disabled="!canClaim">
        {{ busy ? t('claim.claiming') : t('claim.submit') }}
      </button>
    </form>
    <div v-else-if="status === 'claimed'" class="mc-claimed">
      <slot name="claimed" :certificate="certificate" />
    </div>
    <p v-else-if="status === 'failed'" class="mc-failed">
      <slot name="failed">{{ t('grade.failed') }}</slot>
    </p>

    <p v-if="refusal" class="mc-refusal" role="alert" :data-part="refusal.part" :data-code="refusal.code">
      {{ t(`invalid.${refusal.code}`) }}
    </p>
    <p v-else-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
  </section>
</template>
