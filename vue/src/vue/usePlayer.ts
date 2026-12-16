// A lesson's video: the address the application's storage gives for it
// (`address`, the crate's `Address`), asked again when it expired — a
// player that fails on an address past its moment reloads once, and fails
// on the next error unless the video played in between.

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
  /** Whether the lesson's expired address was asked again since it last played. */
  let retried = false

  /** Asks the application for the lesson's address; an older answer is dropped. */
  async function ask(): Promise<void> {
    const current = toValue(lesson)
    const mine = ++asked
    address.value = null
    if (!current) {
      state.value = 'idle'
      return
    }
    state.value = 'loading'
    try {
      const answer = await options.address(current)
      if (mine !== asked) return
      address.value = answer
      state.value = 'ready'
    } catch {
      if (mine === asked) state.value = 'failed'
    }
  }

  /** Whether the address is past its moment. */
  const expired = () => {
    const until = parseMoment(address.value?.expires_at)
    return until != null && until <= now()
  }

  /** What a player says when the video cannot be read: reloads an expired address once, fails otherwise. */
  function onError(): Promise<void> {
    if (state.value === 'ready' && expired() && !retried) {
      retried = true
      return ask()
    }
    state.value = 'failed'
    return Promise.resolve()
  }

  /** What a player says once the video can be read: an address that expires later is asked again once more. */
  function onPlayable(): void {
    retried = false
  }

  /** Asks for the lesson's address afresh, as a person retrying does: an expired one is asked again once more. */
  function load(): Promise<void> {
    retried = false
    return ask()
  }

  watch(
    () => toValue(lesson)?.key,
    () => void load(),
    { immediate: true },
  )

  const src = computed(() => (state.value === 'ready' ? (address.value?.url ?? null) : null))
  return { state, src, address, load, onError, onPlayable, ...said }
}

export type Player = ReturnType<typeof usePlayer>
