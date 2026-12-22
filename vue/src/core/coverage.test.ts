import { describe, expect, it } from 'vitest'
import coverage from './contract/fixtures/coverage.js'
import features from './contract/fixtures/features.js'
import lessons from './contract/fixtures/lessons.js'
import linked from './contract/fixtures/linked.js'
import { coverageOf, linkedOf } from './coverage.js'

describe('coverageOf', () => {
  it('covers, leaves out and finds stale as the crate does', () => {
    expect(coverageOf(lessons, features)).toEqual(coverage)
  })

  it('has no share of an empty list, and 0 of a list none covers', () => {
    expect(coverageOf(lessons, []).share).toBeNull()
    expect(coverageOf([], features).share).toBe(0)
  })

  it('counts a key listed twice once, as it is first', () => {
    const again = [...features, { ...features[0]!, title: 'Again', fingerprint: 'other' }]
    expect(coverageOf(lessons, again)).toEqual(coverage)
  })

  it('rounds the share to one decimal, halves up', () => {
    const list = Array.from({ length: 16 }, (_, i) => ({ key: `f${i}`, title: `F${i}`, fingerprint: 'x' }))
    const one = [{ lesson: 'a', title: 'A', features: [{ feature: 'f0', fingerprint: 'x', title: 'F0' }] }]
    expect(coverageOf(one, list).share).toBe(6.3)
    expect(coverageOf(one, list.slice(0, 3)).share).toBe(33.3)
  })
})

describe('linkedOf', () => {
  const orders = lessons[1]!

  it('says of each feature a lesson covers whether it is unchanged, changed or gone, as the crate does', () => {
    expect(linkedOf(orders, features)).toEqual(linked)
    expect(linkedOf(lessons[0]!, features)).toEqual([])
  })

  it('calls a feature gone by the title its link kept, empty when it kept none', () => {
    expect(linkedOf(lessons[2]!, [])).toEqual([
      { feature: 'orders/create.feature', title: '', situation: 'gone' },
    ])
    expect(linkedOf(orders, []).map((l) => [l.title, l.situation])).toEqual([
      ['Cancel an order', 'gone'],
      ['Create an order', 'gone'],
      ['Edit an order', 'gone'],
    ])
  })

  it('reads a key listed twice as it is first', () => {
    const again = [...features, { ...features[0]!, title: 'Again', fingerprint: 'other' }]
    expect(linkedOf(orders, again)).toEqual(linked)
  })
})
