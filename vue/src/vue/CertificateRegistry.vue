<script setup lang="ts">
// The public registry, for anyone: a number verified — valid, expired or
// revoked, with its holder's name only when they agreed — and the
// certificates whose holders agreed, searched by name or number and paged.
// It shows no grade, because the crate gives none.
import type { Listed, Listing, Verification } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import type { Search } from '../core/registry.js'
import FieldRefusal from './FieldRefusal.vue'
import { useRegistrySearch } from './useRegistry.js'

const props = defineProps<{
  search: (search: Search) => Promise<Listed>
  verify: (number: string) => Promise<Verification | null>
  size?: number
  delay?: number
  locale?: string
  messages?: Messages
}>()
defineSlots<{
  listing?: (props: { listing: Listing }) => unknown
  verification?: (props: { verification: Verification }) => unknown
}>()

const registry = useRegistrySearch({
  search: (search) => props.search(search),
  verify: (number) => props.verify(number),
  size: () => props.size,
  delay: () => props.delay,
  locale: () => props.locale,
  messages: () => props.messages,
})
const {
  query,
  page,
  pages,
  listings,
  total,
  loading,
  failed,
  refusal,
  typed,
  verification,
  verifyState,
  t,
  showDay,
} = registry
</script>

<template>
  <section class="mc-registry" :data-loading="loading || undefined">
    <form class="mc-verify" :data-state="verifyState" @submit.prevent="registry.verify()">
      <label>
        {{ t('registry.verify') }}
        <input v-model="typed" class="mc-verify-number" autocomplete="off" spellcheck="false" />
      </label>
      <button type="submit" :disabled="verifyState === 'checking'">{{ t('registry.verify.submit') }}</button>
      <div v-if="verification" class="mc-verification" :data-validity="verification.validity">
        <slot name="verification" :verification="verification">
          <p class="mc-number">{{ verification.number }}</p>
          <p class="mc-validity" :data-validity="verification.validity">
            {{ t(`validity.${verification.validity}`) }}
          </p>
          <p class="mc-title">{{ verification.title }}</p>
          <p class="mc-holder" :data-listed="verification.holder != null">
            {{ verification.holder ?? t('registry.unlisted') }}
          </p>
          <p>
            <time :datetime="verification.issued_on">{{ showDay(verification.issued_on) }}</time> –
            <time :datetime="verification.expires_on">{{ showDay(verification.expires_on) }}</time>
          </p>
        </slot>
      </div>
      <p v-else-if="verifyState === 'not_a_number'" class="mc-refusal" role="alert">
        {{ t('registry.not_a_number') }}
      </p>
      <p v-else-if="verifyState === 'not_issued'" class="mc-not-issued" role="alert">
        {{ t('registry.not_issued') }}
      </p>
      <p v-else-if="verifyState === 'failed'" class="mc-error" role="alert">{{ t('error.failed') }}</p>
    </form>

    <label class="mc-search" :data-invalid="refusal?.code">
      {{ t('registry.search') }}
      <input v-model="query" type="search" :aria-invalid="refusal != null" />
    </label>
    <FieldRefusal :refusal="refusal" :t="t" />
    <p class="mc-total" :data-total="total">{{ t('registry.total', { n: total }) }}</p>
    <table class="mc-listings">
      <thead>
        <tr>
          <th scope="col">{{ t('certificate.holder') }}</th>
          <th scope="col">{{ t('certificate.number') }}</th>
          <th scope="col">{{ t('certificate.course') }}</th>
          <th scope="col">{{ t('certificate.issued_on') }}</th>
          <th scope="col">{{ t('certificate.expires_on') }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="listing in listings" :key="listing.number" class="mc-listing">
          <slot name="listing" :listing="listing">
            <td>{{ listing.holder }}</td>
            <td class="mc-number">{{ listing.number }}</td>
            <td>{{ listing.title }}</td>
            <td>
              <time :datetime="listing.issued_on">{{ showDay(listing.issued_on) }}</time>
            </td>
            <td>
              <time :datetime="listing.expires_on">{{ showDay(listing.expires_on) }}</time>
            </td>
          </slot>
        </tr>
        <tr v-if="listings.length === 0 && !loading && !refusal">
          <td colspan="5" class="mc-empty">{{ failed ? t('error.failed') : t('registry.none') }}</td>
        </tr>
      </tbody>
    </table>
    <nav class="mc-pages" :data-page="page" :data-pages="pages">
      <button type="button" :disabled="page <= 1" @click="registry.previous()">
        {{ t('registry.previous') }}
      </button>
      <span>{{ t('registry.page', { page, pages }) }}</span>
      <button type="button" :disabled="page >= pages" @click="registry.next()">
        {{ t('registry.next') }}
      </button>
    </nav>
  </section>
</template>
