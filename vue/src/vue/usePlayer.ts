// A lesson's video: the address the application's storage gives for it
// (`address`, the crate's `Address`), asked again when it expired — a
// player that fails on an address past its moment reloads once.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Address, Lesson } from '../core/contract/types.js'
import { parseMoment } from '../core/course.js'
import { useSpeech, type Speech } from './i18n.js'

export type PlayerState = 'idle' | 'loading' | 'ready' | 'failed'

export interface PlayerOptions extends Speech {
  /** The address to play `lesson`'s video at: the application's handler over the crate's `address`. */
  address: (lesson: Lesson) => Promise<Address>
  /** The moment now, in milliseconds; the clock when none. */
  now?: () => number
}

export function usePlayer(lesson: MaybeRefOrGetter<Lesson | null | undefined>, options: PlayerOptions) {
  const said = useSpeech(options)
  const address = ref<Address | null>(null)
  const state = ref<PlayerState>('idle')
  const now = options.now ?? Date.now
  let asked = 0

  /** Asks the application for the lesson's address; an older answer is dropped. */
  async function load(): Promise<void> {
    const current = toValue(lesson)
    const ask = ++asked
    address.value = null
    if (!current) {
      state.value = 'idle'
      return
    }
    state.value = 'loading'
    try {
      const answer = await options.address(current)
      if (ask !== asked) return
      address.value = answer
      state.value = 'ready'
    } catch {
      if (ask === asked) state.value = 'failed'
    }
  }

  /** Whether the address is past its moment. */
  const expired = () => {
    const until = parseMoment(address.value?.expires_at)
    return until != null && until <= now()
  }

  /** What a player says when the video cannot be read: reloads an expired address, fails otherwise. */
  function onError(): Promise<void> {
    if (state.value === 'ready' && expired()) return load()
    state.value = 'failed'
    return Promise.resolve()
  }

  watch(
    () => toValue(lesson)?.key,
    () => void load(),
    { immediate: true },
  )

  const src = computed(() => (state.value === 'ready' ? (address.value?.url ?? null) : null))
  return { state, src, address, load, onError, ...said }
}

export type Player = ReturnType<typeof usePlayer>
