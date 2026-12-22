// The public registry: the certificates whose holders agreed, searched by
// name or number and paged; and a number verified, read as a person types
// it, so a mistyped one is told apart from one never issued.
//
// `useRegistry` works it out from what it is given, and holds nothing: the
// application keeps the text searched for and the page where it keeps them
// — its address, its own state — and reads the registry with its own calls.
// `useRegistrySearch` is the same with all of it kept here, for an
// application with neither — what the `CertificateRegistry` view draws.

import { computed, onScopeDispose, ref, toValue, watch, type MaybeRefOrGetter } from 'vue'
import type { Listed, Verification } from '../core/contract/types.js'
import { parseNumber } from '../core/certificate.js'
import type { Refusal } from '../core/check.js'
import { refusalOf } from '../core/refusal.js'
import { pagesOf, PAGE_SIZE, searchOf, searchRefusal, type Search } from '../core/registry.js'
import { useSpeech, type Speech } from './i18n.js'

/** What a number verified answered. `failed` is only said by `useRegistrySearch`, which asks. */
export type VerifyState = 'idle' | 'not_a_number' | 'checking' | 'found' | 'not_issued' | 'failed'

export interface RegistryOptions extends Speech {
  /** The text searched for: a name or a number, empty for every certificate listed. */
  text?: MaybeRefOrGetter<string | null | undefined>
  /** The page shown, from 1. */
  page?: MaybeRefOrGetter<number | null | undefined>
  /** How many a page lists; 20 when none. */
  size?: MaybeRefOrGetter<number | null | undefined>
  /** The page the application read: what the crate's `registry::listed` answered for `search`; none while it is not read. */
  listed?: MaybeRefOrGetter<Listed | null | undefined>
  /** The number to verify, as a person typed it; empty or none while there is none. */
  typed?: MaybeRefOrGetter<string | null | undefined>
  /** What the crate's `registry::verify` answered for `number`: null when none was issued, and `undefined` while it is not read. */
  verification?: MaybeRefOrGetter<Verification | null | undefined>
}

export function useRegistry(options: RegistryOptions = {}) {
  const said = useSpeech(options)
  const size = computed(() => toValue(options.size) ?? PAGE_SIZE)
  /** Why the crate refuses the text searched for, without asking; null when it does not. */
  const refusal = computed<Refusal | null>(() => searchRefusal(toValue(options.text) ?? ''))
  /** What the application asks the crate's `registry::listed` for: the text trimmed, the page as an offset and a limit; none while the text is refused. */
  const search = computed<Search | null>(() =>
    refusal.value ? null : searchOf(toValue(options.text) ?? '', toValue(options.page) ?? 1, size.value),
  )
  const listings = computed(() => toValue(options.listed)?.listings ?? [])
  const total = computed(() => toValue(options.listed)?.total ?? 0)
  /** How many pages list them all: at least 1. */
  const pages = computed(() => pagesOf(total.value, size.value))
  /** The number typed, as the crate writes it; null while it is none. */
  const number = computed(() => parseNumber(toValue(options.typed) ?? ''))
  /** The verification given, when it is of the number typed. */
  const verification = computed(() => {
    const given = toValue(options.verification)
    return given && given.number === number.value ? given : null
  })
  /**
   * Where the verification stands: `idle` with nothing typed, `not_a_number`
   * when its check fails — no need to ask — `checking` while the number has
   * no answer, `found`, and `not_issued` when the answer is none.
   */
  const verifyState = computed<VerifyState>(() => {
    if ((toValue(options.typed) ?? '').trim() === '') return 'idle'
    if (!number.value) return 'not_a_number'
    if (verification.value) return 'found'
    return toValue(options.verification) === null ? 'not_issued' : 'checking'
  })
  return { search, refusal, listings, total, pages, number, verification, verifyState, ...said }
}

export type Registry = ReturnType<typeof useRegistry>

export interface RegistrySearchOptions extends Speech {
  /** A page of the registry: the application's handler over the crate's `registry::listed`. */
  search: (search: Search) => Promise<Listed>
  /** What a number is: the application's handler over the crate's `registry::verify`, null when none was issued. */
  verify: (number: string) => Promise<Verification | null>
  /** How many a page lists; 20 when none. */
  size?: MaybeRefOrGetter<number | undefined>
  /** How long, in milliseconds, the search waits for the typing to stop before asking; 300 when none. */
  delay?: MaybeRefOrGetter<number | undefined>
}

/** `useRegistry`, with the text, the page and what the application answered kept here. */
export function useRegistrySearch(options: RegistrySearchOptions) {
  const query = ref('')
  const page = ref(1)
  const listed = ref<Listed | null>(null)
  const loading = ref(false)
  const failed = ref(false)
  /** What the application answered the search was refused for. */
  const answered = ref<Refusal | null>(null)
  /** The text searched for, once the typing stopped. */
  const text = ref('')
  const typed = ref('')
  /** The text a verification was asked for, and what the application answered. */
  const verified = ref<{ typed: string; answer?: Verification | null; failed?: boolean } | null>(null)
  const derived = useRegistry({
    locale: options.locale,
    messages: options.messages,
    size: options.size,
    text,
    page,
    listed,
    typed: () => verified.value?.typed,
    verification: () => verified.value?.answer,
  })
  let asked = 0

  /** Reads the page asked for; an older answer is dropped. */
  async function load(): Promise<void> {
    const ask = ++asked
    const search = derived.search.value
    failed.value = false
    answered.value = null
    if (!search) {
      listed.value = null
      loading.value = false
      return
    }
    loading.value = true
    try {
      const answer = await options.search(search)
      if (ask === asked) listed.value = answer
    } catch (error) {
      if (ask !== asked) return
      answered.value = refusalOf(error)
      failed.value = answered.value == null
      if (answered.value) listed.value = null
    } finally {
      if (ask === asked) loading.value = false
    }
  }

  let typing: ReturnType<typeof setTimeout> | undefined
  onScopeDispose(() => clearTimeout(typing))
  watch(query, (now) => {
    clearTimeout(typing)
    typing = setTimeout(() => (text.value = now.trim()), toValue(options.delay) ?? 300)
  })
  // A new search starts on its first page.
  watch(text, () => {
    if (page.value === 1) void load()
    else page.value = 1
  })
  watch([page, () => toValue(options.size)], () => void load(), { immediate: true })

  const go = (to: number) => {
    page.value = Math.min(derived.pages.value, Math.max(1, Math.floor(to)))
  }
  const next = () => go(page.value + 1)
  const previous = () => go(page.value - 1)

  let verifying = 0
  // Synchronous: a number typed and verified in one tick is verified.
  watch(
    typed,
    () => {
      verifying++
      verified.value = null
    },
    { flush: 'sync' },
  )

  /** Verifies the number typed: not a number when its check fails, without asking the application. */
  async function verify(): Promise<void> {
    const ask = ++verifying
    verified.value = { typed: typed.value }
    const number = derived.number.value
    if (!number) return
    try {
      const answer = await options.verify(number)
      if (ask === verifying) verified.value = { typed: typed.value, answer }
    } catch {
      if (ask === verifying) verified.value = { typed: typed.value, failed: true }
    }
  }

  /** Why the crate refuses the search typed: checked before it is sent, or what the application answered. */
  const refusal = computed<Refusal | null>(() => derived.refusal.value ?? answered.value)
  const verifyState = computed<VerifyState>(() => {
    if (verified.value?.failed) return 'failed'
    // Nothing typed, and verified all the same, is no number either.
    return verified.value && !derived.number.value ? 'not_a_number' : derived.verifyState.value
  })
  /** The number typed, as the crate writes it, whether or not it was verified; null while it is none. */
  const number = computed(() => parseNumber(typed.value))

  return {
    ...derived,
    query,
    page,
    loading,
    failed,
    refusal,
    go,
    next,
    previous,
    load,
    typed,
    number,
    verifyState,
    verify,
  }
}

export type RegistrySearch = ReturnType<typeof useRegistrySearch>
