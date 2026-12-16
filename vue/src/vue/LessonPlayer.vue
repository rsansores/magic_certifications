<script setup lang="ts">
// A lesson's video, played at the address the application's storage gives
// for it, asked again once when it expired. The `player` slot draws a
// player of the application's own over the same address.
import type { Address, Lesson } from '../core/contract/types.js'
import type { Messages } from '../core/i18n.js'
import { usePlayer } from './usePlayer.js'

const props = defineProps<{
  lesson: Lesson | null | undefined
  address: (lesson: Lesson) => Promise<Address>
  locale?: string
  messages?: Messages
}>()
defineSlots<{
  player?: (props: { src: string; onError: () => void; onPlayable: () => void }) => unknown
  failed?: (props: { retry: () => void }) => unknown
}>()

const { state, src, load, onError, onPlayable, t } = usePlayer(() => props.lesson, {
  address: (lesson) => props.address(lesson),
  locale: () => props.locale,
  messages: () => props.messages,
})
</script>

<template>
  <figure class="mc-player" :data-state="state">
    <figcaption v-if="lesson" class="mc-player-title">{{ lesson.title }}</figcaption>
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
    <p v-if="lesson?.description" class="mc-player-description">{{ lesson.description }}</p>
  </figure>
</template>
