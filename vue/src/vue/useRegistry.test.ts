import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it, vi } from 'vitest'
import listed from '../core/contract/fixtures/listed.js'
import verifications from '../core/contract/fixtures/verifications.js'
import type { Listed, Verification } from '../core/contract/types.js'
import type { Search } from '../core/registry.js'
import { useRegistry, useRegistrySearch } from './useRegistry.js'

const settle = async () => {
  await nextTick()
  await new Promise((resolve) => setTimeout(resolve, 0))
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
}

function registryOf(
  verified: Verification | null = verifications[0] as Verification,
  more: { size?: number; delay?: number } = {},
) {
  const searches: Search[] = []
  const numbers: string[] = []
  const registry = effectScope().run(() =>
    useRegistrySearch({
      delay: 0,
      ...more,
      search: async (search) => {
        searches.push(search)
        if (search.text === 'refused') throw { part: 'search', code: 'character', reason: 'holds U+0000' }
        return listed as Listed
      },
      verify: async (number) => {
        numbers.push(number)
        return verified
      },
    }),
  )!
  return { registry, searches, numbers }
}

describe('useRegistrySearch', () => {
  it('lists the first page, and pages through what it found', async () => {
    const { registry, searches } = registryOf()
    await settle()
    expect(searches).toEqual([{ text: '', offset: 0, limit: 20 }])
    expect(registry.total.value).toBe(21)
    expect(registry.pages.value).toBe(2)
    expect(registry.listings.value[0]?.holder).toBe('Ana Pérez')
    registry.next()
    await settle()
    registry.next()
    await settle()
    expect(searches.at(-1)).toEqual({ text: '', offset: 20, limit: 20 })
    expect(registry.page.value).toBe(2)
  })

  it('searches from the first page', async () => {
    const { registry, searches } = registryOf()
    await settle()
    registry.go(2)
    await settle()
    registry.query.value = 'ana'
    await settle()
    expect(searches.at(-1)).toEqual({ text: 'ana', offset: 0, limit: 20 })
    expect(registry.page.value).toBe(1)
  })

  it('verifies a number as it was typed, and tells a mistyped one from one never issued', async () => {
    const { registry, numbers } = registryOf()
    registry.typed.value = '7kq 2m9 xao'
    await registry.verify()
    expect(numbers).toEqual(['7KQ-2M9-XA0'])
    expect(registry.verifyState.value).toBe('found')
    expect(registry.verification.value?.holder).toBe('Ana Pérez')

    registry.typed.value = '7KQ-2M9-XA5'
    await nextTick()
    expect(registry.verification.value).toBeNull()
    await registry.verify()
    expect(numbers).toHaveLength(1)
    expect(registry.verifyState.value).toBe('not_a_number')

    const none = registryOf(null)
    expect(none.registry.verifyState.value).toBe('idle')
    none.registry.typed.value = '7KQ-2M9-XA0'
    expect(none.registry.number.value).toBe('7KQ-2M9-XA0')
    expect(none.registry.verifyState.value).toBe('idle')
    await none.registry.verify()
    expect(none.registry.verifyState.value).toBe('not_issued')
  })

  it('says a number is being checked until the application answers, and that it failed when it does', async () => {
    let answer!: (reason: Error) => void
    const registry = effectScope().run(() =>
      useRegistrySearch({
        search: async () => listed as Listed,
        verify: () => new Promise((_, reject) => (answer = reject)),
      }),
    )!
    registry.typed.value = '7KQ-2M9-XA0'
    const verifying = registry.verify()
    expect(registry.verifyState.value).toBe('checking')
    answer(new Error('down'))
    await verifying
    expect(registry.verifyState.value).toBe('failed')
    registry.typed.value = ''
    expect(registry.verifyState.value).toBe('idle')
    await registry.verify()
    expect(registry.verifyState.value).toBe('not_a_number')
  })

  it('counts the pages it can ask for, above the most a page lists', async () => {
    const { registry, searches } = registryOf(null, { size: 5 })
    await settle()
    expect(registry.pages.value).toBe(5)
    const big = registryOf(null, { size: 500 })
    await settle()
    expect(big.searches[0]?.limit).toBe(100)
    expect(big.registry.pages.value).toBe(1)
    expect(searches[0]?.limit).toBe(5)
  })

  it('refuses a search the crate would refuse without asking, and words the one the application refused', async () => {
    const { registry, searches } = registryOf()
    await settle()
    registry.query.value = 'a'.repeat(256)
    await settle()
    expect(registry.refusal.value).toEqual({ part: 'search', code: 'too_long' })
    expect(searches).toHaveLength(1)
    registry.query.value = 'refused'
    await settle()
    expect(registry.refusal.value?.code).toBe('character')
    expect(registry.failed.value).toBe(false)
    expect(registry.listings.value).toEqual([])
    expect(registry.total.value).toBe(0)
  })

  it('asks once the typing stopped, not on every key nor a trailing space', async () => {
    vi.useFakeTimers()
    try {
      const { registry, searches } = registryOf(null, { delay: 300 })
      await nextTick()
      for (const typed of ['a', 'an', 'ana', 'ana ']) {
        registry.query.value = typed
        await vi.advanceTimersByTimeAsync(100)
      }
      await vi.advanceTimersByTimeAsync(300)
      expect(searches.map((s) => s.text)).toEqual(['', 'ana'])
    } finally {
      vi.useRealTimers()
    }
  })
})

describe('useRegistry', () => {
  const found = verifications[0] as Verification

  it('reads the page it is given, and asks nothing', () => {
    const page = ref(2)
    const text = ref(' ana ')
    const given = ref<Listed | undefined>(undefined)
    const registry = effectScope().run(() => useRegistry({ text, page, size: 10, listed: given }))!
    expect(registry.search.value).toEqual({ text: 'ana', offset: 10, limit: 10 })
    expect([registry.listings.value, registry.total.value, registry.pages.value]).toEqual([[], 0, 1])
    given.value = listed as Listed
    expect(registry.total.value).toBe(21)
    expect(registry.pages.value).toBe(3)
    expect(registry.listings.value[0]?.holder).toBe('Ana Pérez')
    page.value = 1
    text.value = ''
    expect(registry.search.value).toEqual({ text: '', offset: 0, limit: 10 })
  })

  it('searches for everything, on the first page of twenty, when it is given nothing', () => {
    const registry = effectScope().run(() => useRegistry())!
    expect(registry.search.value).toEqual({ text: '', offset: 0, limit: 20 })
    expect(registry.refusal.value).toBeNull()
    expect(registry.verifyState.value).toBe('idle')
    expect(registry.number.value).toBeNull()
  })

  it('says a search the crate would refuse, and gives none to ask for', () => {
    const text = ref('a'.repeat(256))
    const registry = effectScope().run(() => useRegistry({ text }))!
    expect(registry.refusal.value).toEqual({ part: 'search', code: 'too_long' })
    expect(registry.search.value).toBeNull()
    text.value = 'a'.repeat(255)
    expect(registry.refusal.value).toBeNull()
    expect(registry.search.value?.text).toHaveLength(255)
  })

  it('reads the number typed, and where its verification stands, from what it is given', () => {
    const typed = ref<string | null>(null)
    const verification = ref<Verification | null | undefined>(undefined)
    const registry = effectScope().run(() => useRegistry({ typed, verification }))!
    expect([registry.number.value, registry.verifyState.value]).toEqual([null, 'idle'])
    typed.value = '7kq 2m9 xa5'
    expect([registry.number.value, registry.verifyState.value]).toEqual([null, 'not_a_number'])
    typed.value = '7kq 2m9 xao'
    expect([registry.number.value, registry.verifyState.value]).toEqual(['7KQ-2M9-XA0', 'checking'])
    verification.value = null
    expect(registry.verifyState.value).toBe('not_issued')
    verification.value = found
    expect(registry.verifyState.value).toBe('found')
    expect(registry.verification.value?.holder).toBe('Ana Pérez')
  })

  it('takes no verification of another number for the one typed', () => {
    const registry = effectScope().run(() => useRegistry({ typed: '000-000-000', verification: found }))!
    expect(registry.number.value).toBe('000-000-000')
    expect(registry.verification.value).toBeNull()
    expect(registry.verifyState.value).toBe('checking')
  })
})
