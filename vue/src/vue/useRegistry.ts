// The public registry: the certificates whose holders agreed, searched by
// name or number and paged; and a number verified, read as a person types
// it, so a mistyped one is told apart from one never issued.

import { computed, onScopeDispose, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Listed, Verification } from '../core/contract/types.js'
import { parseNumber } from '../core/certificate.js'
import type { Refusal } from '../core/check.js'
import { refusalOf } from '../core/refusal.js'
import { pagesOf, PAGE_SIZE, searchOf, searchRefusal, type Search } from '../core/registry.js'
import { useSpeech, type Speech } from './i18n.js'

/** What a number verified answered. */
export type VerifyState = 'idle' | 'not_a_number' | 'checking' | 'found' | 'not_issued' | 'failed'

export interface RegistryOptions extends Speech {
  /** A page of the registry: the application's handler over the crate's `registry::listed`. */
  search: (search: Search) => Promise<Listed>
  /** What a number is: the application's handler over the crate's `registry::verify`, null when none was issued. */
  verify: (number: string) => Promise<Verification | null>
  /** How many a page lists; 20 when none. */
  size?: MaybeRefOrGetter<number | undefined>
  /** How long, in milliseconds, the search waits for the typing to stop before asking; 300 when none. */
  delay?: MaybeRefOrGetter<number | undefined>
}

export function useRegistry(options: RegistryOptions) {
  const said = useSpeech(options)
  const query = ref('')
  const page = ref(1)
  const listed = ref<Listed | null>(null)
  const loading = ref(false)
  const failed = ref(false)
  /** Why the crate refuses the search typed: checked before it is sent, or what the application answered. */
  const refusal = ref<Refusal | null>(null)
  const size = computed(() => toValue(options.size) ?? PAGE_SIZE)
  /** The text searched for, once the typing stopped. */
  const text = ref('')
  let asked = 0

  /** Reads the page asked for; an older answer is dropped. */
  async function load(): Promise<void> {
    const ask = ++asked
    failed.value = false
    refusal.value = searchRefusal(text.value)
    if (refusal.value) {
      listed.value = null
      loading.value = false
      return
    }
    loading.value = true
    try {
      const answer = await options.search(searchOf(text.value, page.value, size.value))
      if (ask === asked) listed.value = answer
    } catch (error) {
      if (ask !== asked) return
      refusal.value = refusalOf(error)
      failed.value = refusal.value == null
      if (refusal.value) listed.value = null
    } finally {
      if (ask === asked) loading.value = false
    }
  }

  let typing: ReturnType<typeof setTimeout> | undefined
  onScopeDispose(() => clearTimeout(typing))
  watch(query, (typed) => {
    clearTimeout(typing)
    typing = setTimeout(() => (text.value = typed.trim()), toValue(options.delay) ?? 300)
  })
  // A new search starts on its first page.
  watch(text, () => {
    if (page.value === 1) void load()
    else page.value = 1
  })
  watch([page, size], () => void load(), { immediate: true })

  const listings = computed(() => listed.value?.listings ?? [])
  const total = computed(() => listed.value?.total ?? 0)
  const pages = computed(() => pagesOf(total.value, size.value))
  const go = (to: number) => {
    page.value = Math.min(pages.value, Math.max(1, Math.floor(to)))
  }
  const next = () => go(page.value + 1)
  const previous = () => go(page.value - 1)

  const typed = ref('')
  const verification = ref<Verification | null>(null)
  const verifyState = ref<VerifyState>('idle')
  /** The number typed, as the crate writes it; null while it is none. */
  const number = computed(() => parseNumber(typed.value))
  let verifying = 0
  // Synchronous: a number typed and verified in one tick is verified.
  watch(
    typed,
    () => {
      verifying++
      verification.value = null
      verifyState.value = 'idle'
    },
    { flush: 'sync' },
  )

  /** Verifies the number typed: not a number when its check fails, without asking the application. */
  async function verify(): Promise<void> {
    const ask = ++verifying
    verification.value = null
    if (!number.value) {
      verifyState.value = 'not_a_number'
      return
    }
    verifyState.value = 'checking'
    try {
      const answer = await options.verify(number.value)
      if (ask !== verifying) return
      verification.value = answer
      verifyState.value = answer ? 'found' : 'not_issued'
    } catch {
      if (ask === verifying) verifyState.value = 'failed'
    }
  }

  return {
    query,
    page,
    pages,
    listings,
    total,
    loading,
    failed,
    refusal,
    go,
    next,
    previous,
    load,
    typed,
    number,
    verification,
    verifyState,
    verify,
    ...said,
  }
}

export type Registry = ReturnType<typeof useRegistry>
