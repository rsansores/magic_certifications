<script setup lang="ts">
// A certificate as its holder sees it: its number, name, course and days,
// whether it is valid, and the holder's consent to the public registry,
// which they turn on and off: `list` asks the application, which gives the
// certificate again as it answered it. The `actions` slot is the application's —
// the download of its document, a link to its verification.
import type { Certificate } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { useCertificate } from './useCertificate.js'

const props = defineProps<{
  certificate: Certificate | null | undefined
  today: string
  list?: (certificate: Certificate, listed: boolean) => Promise<unknown>
  locale?: string
  messages?: Messages
}>()
defineSlots<{ actions?: (props: { certificate: Certificate }) => unknown }>()

const state = useCertificate(() => props.certificate, {
  today: () => props.today,
  list: props.list ? (certificate, listed) => props.list!(certificate, listed) : undefined,
  locale: () => props.locale,
  messages: () => props.messages,
})
const { certificate: shown, validity, listed, canList, busy, refusal, failed, t, showDay } = state
</script>

<template>
  <article v-if="shown" class="mc-certificate" :data-validity="validity ?? undefined">
    <h2 class="mc-certificate-title">{{ shown.title }}</h2>
    <dl class="mc-certificate-facts">
      <dt>{{ t('certificate.holder') }}</dt>
      <dd class="mc-holder">{{ shown.holder }}</dd>
      <dt>{{ t('certificate.number') }}</dt>
      <dd class="mc-number">{{ shown.number }}</dd>
      <dt>{{ t('certificate.issued_on') }}</dt>
      <dd>
        <time :datetime="shown.issued_on">{{ showDay(shown.issued_on) }}</time>
      </dd>
      <dt>{{ t('certificate.expires_on') }}</dt>
      <dd>
        <time :datetime="shown.expires_on">{{ showDay(shown.expires_on) }}</time>
      </dd>
    </dl>
    <p v-if="validity" class="mc-validity" :data-validity="validity">{{ t(`validity.${validity}`) }}</p>
    <p v-if="shown.revocation" class="mc-revocation">
      {{ t('certificate.revocation', { reason: shown.revocation }) }}
    </p>
    <label v-if="canList" class="mc-listed" :data-listed="listed || undefined">
      <input
        type="checkbox"
        :checked="listed"
        :disabled="busy"
        @change="state.setListed(($event.target as HTMLInputElement).checked)"
      />
      {{ t('certificate.listed') }}
    </label>
    <div class="mc-certificate-actions"><slot name="actions" :certificate="shown" /></div>
    <p v-if="refusal" class="mc-refusal" role="alert" :data-part="refusal.part" :data-code="refusal.code">
      {{ t(`invalid.${refusal.code}`) }}
    </p>
    <p v-else-if="failed" class="mc-error" role="alert">{{ t('error.failed') }}</p>
  </article>
</template>
