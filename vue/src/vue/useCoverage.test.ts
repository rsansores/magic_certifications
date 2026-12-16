import { effectScope, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import coverage from '../core/contract/fixtures/coverage.js'
import type { Coverage } from '../core/contract/types.js'
import { useCoverage } from './useCoverage.js'

const confirmed: Coverage = { ...coverage, stale: [] }

function coverageOf(confirm?: (lesson: string) => Promise<Coverage>) {
  return effectScope().run(() => useCoverage(coverage, { confirm }))!
}

describe('useCoverage', () => {
  it('reads the covered, the uncovered, the share and the stale', () => {
    const state = coverageOf()
    expect(state.covered.value.map((c) => c.key)).toEqual(['orders/create.feature', 'orders/cancel.feature'])
    expect(state.uncovered.value.map((f) => f.key)).toEqual(['billing/invoice.feature'])
    expect(state.listed.value).toBe(3)
    expect(state.share.value).toBe(66.7)
    expect(state.showShare(66.7)).toBe('66.7')
    expect(state.staleOf('orders')).toEqual({
      lesson: 'orders',
      title: 'Orders',
      changed: [{ key: 'orders/cancel.feature', title: 'Cancel an order', fingerprint: '9b07' }],
      gone: ['orders/edit.feature'],
    })
    expect(state.staleOf('recap')).toBeUndefined()
    expect(state.canConfirm.value).toBe(false)
  })

  it('has no share when the application lists no features', () => {
    const state = effectScope().run(() =>
      useCoverage({ covered: [], uncovered: [], share: null, stale: [] }),
    )!
    expect(state.share.value).toBeNull()
    expect(state.listed.value).toBe(0)
  })

  it('confirms a stale lesson and shows the coverage answered', async () => {
    const asked: string[] = []
    const state = coverageOf(async (lesson) => {
      asked.push(lesson)
      expect(state.confirming.value).toBe(lesson)
      return confirmed
    })
    expect(state.canConfirm.value).toBe(true)
    await state.confirm('orders')
    expect(asked).toEqual(['orders'])
    expect(state.confirming.value).toBeNull()
    expect(state.stale.value).toEqual([])
    // A lesson that is not stale is not confirmed.
    await state.confirm('recap')
    expect(asked).toEqual(['orders'])
  })

  it('follows whether a lesson can be confirmed, and confirms none while it cannot', async () => {
    const may = ref(false)
    const asked: string[] = []
    const state = effectScope().run(() =>
      useCoverage(coverage, {
        confirm: async (lesson) => {
          asked.push(lesson)
          return confirmed
        },
        canConfirm: may,
      }),
    )!
    expect(state.canConfirm.value).toBe(false)
    await state.confirm('orders')
    expect(asked).toEqual([])
    may.value = true
    expect(state.canConfirm.value).toBe(true)
    await state.confirm('orders')
    expect(asked).toEqual(['orders'])
  })

  it('keeps the coverage and shows the refusal when the application refuses', async () => {
    const state = coverageOf(() =>
      Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
    )
    await state.confirm('orders')
    expect(state.refusal.value?.code).toBe('published')
    expect(state.failed.value).toBe(false)
    expect(state.stale.value).toHaveLength(1)
    expect(state.confirming.value).toBeNull()
  })

  it('says it failed when the application fails', async () => {
    const state = coverageOf(() => Promise.reject(new Error('offline')))
    await state.confirm('orders')
    expect(state.refusal.value).toBeNull()
    expect(state.failed.value).toBe(true)
  })
})
