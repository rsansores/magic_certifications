<script setup lang="ts">
// A lesson's video, played at the address the application's storage gives
// for it, asked again once when it expired, and kept while its own address
// is renewed. Another lesson's video is never drawn under this lesson's
// title: while the address of the lesson given is on its way, it says so.
// `lesson` is the lesson, or its key alone. The `player` slot draws a
// player of the application's own over the same address.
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

const { state, src, playing, refreshing, load, onError, onPlayable, t } = usePlayer(() => props.lesson, {
  address: (key) => props.address(key),
  locale: () => props.locale,
  messages: () => props.messages,
})
const shown = computed(() => (typeof props.lesson === 'string' ? null : props.lesson))
const key = computed(() => (typeof props.lesson === 'string' ? props.lesson : props.lesson?.key) || null)
/** The address held, when it is the lesson given's: the one shown before is another lesson's until this one's is answered. */
const own = computed(() => (playing.value === key.value ? src.value : null))
</script>

<template>
  <figure
    class="mc-player"
    :data-state="own ? state : refreshing ? 'loading' : state"
    :data-refreshing="refreshing || undefined"
    :data-playing="own ? playing : undefined"
  >
    <figcaption v-if="shown" class="mc-player-title">{{ shown.title }}</figcaption>
    <template v-if="own">
      <slot name="player" v-bind="{ src: own, onError, onPlayable }">
        <video
          class="mc-video"
          :src="own"
          controls
          preload="metadata"
          @error="onError"
          @loadedmetadata="onPlayable"
        />
      </slot>
    </template>
    <p v-else-if="state === 'loading' || refreshing" class="mc-loading">{{ t('player.loading') }}</p>
    <div v-else-if="state === 'failed'" class="mc-failed" role="alert">
      <slot name="failed" :retry="load">
        <p>{{ t('player.failed') }}</p>
        <button type="button" class="mc-retry" @click="load">{{ t('player.retry') }}</button>
      </slot>
    </div>
    <p v-if="shown?.description" class="mc-player-description">{{ shown.description }}</p>
  </figure>
</template>
