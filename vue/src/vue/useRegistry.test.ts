import { effectScope, nextTick } from 'vue'
import { describe, expect, it } from 'vitest'
import listed from '../core/contract/fixtures/listed.js'
import verifications from '../core/contract/fixtures/verifications.js'
import type { Listed, Verification } from '../core/contract/types.js'
import type { Search } from '../core/registry.js'
import { useRegistry } from './useRegistry.js'

const settle = async () => {
  await nextTick()
  await Promise.resolve()
  await Promise.resolve()
}

function registryOf(verified: Verification | null = verifications[0] as Verification) {
  const searches: Search[] = []
  const numbers: string[] = []
  const registry = effectScope().run(() =>
    useRegistry({
      search: async (search) => {
        searches.push(search)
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

describe('useRegistry', () => {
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
    none.registry.typed.value = '7KQ-2M9-XA0'
    await none.registry.verify()
    expect(none.registry.verifyState.value).toBe('not_issued')
  })
})
