import { effectScope, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import coverage from '../core/contract/fixtures/coverage.js'
import features from '../core/contract/fixtures/features.js'
import lessons from '../core/contract/fixtures/lessons.js'
import linked from '../core/contract/fixtures/linked.js'
import type { Coverage } from '../core/contract/types.js'
import { useCoverage } from './useCoverage.js'

const confirmed: Coverage = { ...coverage, stale: [] }

function coverageOf(confirm?: (lesson: string) => Promise<unknown>) {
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

  it('confirms a stale lesson through the application, and shows the coverage it is given again', async () => {
    const asked: string[] = []
    const given = ref<Coverage>(coverage)
    const state = effectScope().run(() =>
      useCoverage(given, {
        confirm: async (lesson) => {
          asked.push(lesson)
          expect(state.confirming.value).toBe(lesson)
          given.value = confirmed
        },
      }),
    )!
    expect(state.canConfirm.value).toBe(true)
    expect(await state.confirm('orders')).toBe(true)
    expect(asked).toEqual(['orders'])
    expect(state.confirming.value).toBeNull()
    expect(state.stale.value).toEqual([])
    // A lesson that is not stale is not confirmed.
    expect(await state.confirm('recap')).toBe(false)
    expect(asked).toEqual(['orders'])
  })

  it('keeps nothing of what the application answers: the coverage is the one given', async () => {
    const state = coverageOf(async () => confirmed)
    expect(await state.confirm('orders')).toBe(true)
    expect(state.coverage.value).toBe(coverage)
    expect(state.stale.value).toHaveLength(1)
  })

  it('follows whether a lesson can be confirmed, and confirms none while it cannot', async () => {
    const may = ref(false)
    const asked: string[] = []
    const state = effectScope().run(() =>
      useCoverage(coverage, {
        confirm: async (lesson) => {
          asked.push(lesson)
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

  it('says of each feature a lesson covers how it is now, given the lessons and the features', () => {
    const state = effectScope().run(() => useCoverage(coverage, { lessons, features }))!
    expect(state.linked('orders')).toEqual(linked)
    expect(state.linked('welcome')).toEqual([])
    expect(state.linked('gone')).toEqual([])
    expect(coverageOf().linked('orders')).toEqual([])
  })

  it('works the coverage out from the lessons and the features when none is given', () => {
    const listed = ref(features)
    const state = effectScope().run(() => useCoverage(undefined, { lessons, features: listed }))!
    expect(state.coverage.value).toEqual(coverage)
    listed.value = []
    expect(state.share.value).toBeNull()
    expect(effectScope().run(() => useCoverage(null))!.coverage.value).toBeNull()
  })

  it('confirms, links and unlinks one feature of a lesson through the application, when it gives how', async () => {
    const asked: string[][] = []
    const state = effectScope().run(() =>
      useCoverage(coverage, {
        confirmFeature: async (lesson, feature) => void asked.push(['confirm', lesson, feature]),
        link: async (lesson, feature) => void asked.push(['link', lesson, feature]),
        unlink: () => Promise.reject({ part: 'version', code: 'published', reason: 'is published' }),
      }),
    )!
    expect(await state.confirmFeature('orders', 'orders/cancel.feature')).toBe(true)
    expect(await state.link('welcome', 'billing/invoice.feature')).toBe(true)
    expect(asked).toEqual([
      ['confirm', 'orders', 'orders/cancel.feature'],
      ['link', 'welcome', 'billing/invoice.feature'],
    ])
    expect(await state.unlink('orders', 'orders/edit.feature')).toBe(false)
    expect(state.refusal.value?.code).toBe('published')
    expect(state.confirming.value).toBeNull()
    // With none given, nothing is asked.
    expect(await coverageOf().link('welcome', 'billing/invoice.feature')).toBe(false)
  })
})
