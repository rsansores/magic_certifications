// A lesson's video: the address the application's storage gives for it
// (`address`, the crate's `Address`), asked again when it expired — a
// player that fails on an address past its moment reloads once, and fails
// on the next error unless the video played in between. The address shown
// stays while another is asked for, so a player is not taken down between
// two lessons, or while an expired address is renewed.

import { computed, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Address, Lesson } from '../core/contract/types.js'
import { parseMoment } from '../core/course.js'
import { useSpeech, type Speech } from './i18n.js'

export type PlayerState = 'idle' | 'loading' | 'ready' | 'failed'

export interface PlayerOptions extends Speech {
  /** The address to play the video of the lesson `key` at: the application's handler over the crate's `address`. */
  address: (key: string) => Promise<Address>
  /** The moment now, in milliseconds; the clock when none. */
  now?: () => number
}

export function usePlayer(
  lesson: MaybeRefOrGetter<string | Lesson | null | undefined>,
  options: PlayerOptions,
) {
  const said = useSpeech(options)
  /** The address played, and the lesson it is of. */
  const held = ref<{ key: string; address: Address } | null>(null)
  const state = ref<PlayerState>('idle')
  /** Whether another address is being asked for while one is still shown. */
  const refreshing = ref(false)
  const now = options.now ?? Date.now
  let asked = 0
  /** Whether the lesson's expired address was asked again since it last played. */
  let retried = false

  /** The key of the lesson given: itself, or the lesson's. */
  const key = computed(() => {
    const given = toValue(lesson)
    return (typeof given === 'string' ? given : given?.key) || null
  })

  /** Asks the application for the lesson's address; an older answer is dropped, and the address shown stays until this one is answered. */
  async function ask(): Promise<void> {
    const current = key.value
    const mine = ++asked
    if (current == null) {
      held.value = null
      refreshing.value = false
      state.value = 'idle'
      return
    }
    refreshing.value = held.value != null
    state.value = held.value ? 'ready' : 'loading'
    try {
      const address = await options.address(current)
      if (mine !== asked) return
      held.value = { key: current, address }
      state.value = 'ready'
    } catch {
      if (mine !== asked) return
      // The address shown is another lesson's, or one that expired: not this lesson's.
      held.value = null
      state.value = 'failed'
    }
    refreshing.value = false
  }

  /** Whether the address is past its moment. */
  const expired = () => {
    const until = parseMoment(held.value?.address.expires_at)
    return until != null && until <= now()
  }

  /** What a player says when the video cannot be read: reloads an expired address once, fails otherwise. Nothing while another address is on its way. */
  function onError(): Promise<void> {
    if (refreshing.value) return Promise.resolve()
    if (state.value === 'ready' && expired() && !retried) {
      retried = true
      return ask()
    }
    held.value = null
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

  watch(key, () => void load(), { immediate: true })

  /** The address to play; the one shown before while `refreshing`, none once asking failed. */
  const src = computed(() => held.value?.address.url ?? null)
  const address = computed(() => held.value?.address ?? null)
  /** The key of the lesson `src` is of: the one shown before, while the address of the lesson given is on its way. */
  const playing = computed(() => held.value?.key ?? null)
  return { state, src, address, playing, refreshing, load, onError, onPlayable, ...said }
}

export type Player = ReturnType<typeof usePlayer>
