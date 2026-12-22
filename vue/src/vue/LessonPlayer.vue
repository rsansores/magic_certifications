<script setup lang="ts">
// A lesson's video, played at the address the application's storage gives
// for it, asked again once when it expired, and kept until the next one is
// answered. `lesson` is the lesson, or its key alone. The `player` slot
// draws a player of the application's own over the same address.
import { computed } from 'vue'
import type { Address, Lesson } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { usePlayer } from './usePlayer.js'

const props = defineProps<{
  lesson: Lesson | string | null | undefined
  address: (key: string) => Promise<Address>
  locale?: string
  messages?: Messages
}>()
defineSlots<{
  player?: (props: { src: string; onError: () => void; onPlayable: () => void }) => unknown
  failed?: (props: { retry: () => void }) => unknown
}>()

const { state, src, refreshing, load, onError, onPlayable, t } = usePlayer(() => props.lesson, {
  address: (key) => props.address(key),
  locale: () => props.locale,
  messages: () => props.messages,
})
const shown = computed(() => (typeof props.lesson === 'string' ? null : props.lesson))
</script>

<template>
  <figure class="mc-player" :data-state="state" :data-refreshing="refreshing || undefined">
    <figcaption v-if="shown" class="mc-player-title">{{ shown.title }}</figcaption>
    <template v-if="src">
      <slot name="player" v-bind="{ src, onError, onPlayable }">
        <video
          class="mc-video"
          :src="src"
          controls
          preload="metadata"
          @error="onError"
          @loadedmetadata="onPlayable"
        />
      </slot>
    </template>
    <p v-else-if="state === 'loading'" class="mc-loading">{{ t('player.loading') }}</p>
    <div v-else-if="state === 'failed'" class="mc-failed" role="alert">
      <slot name="failed" :retry="load">
        <p>{{ t('player.failed') }}</p>
        <button type="button" class="mc-retry" @click="load">{{ t('player.retry') }}</button>
      </slot>
    </div>
    <p v-if="shown?.description" class="mc-player-description">{{ shown.description }}</p>
  </figure>
</template>
