import { describe, expect, it } from 'vitest'
import coverage from './contract/fixtures/coverage.js'
import features from './contract/fixtures/features.js'
import lessons from './contract/fixtures/lessons.js'
import { coverageOf } from './coverage.js'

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
    const one = [{ lesson: 'a', title: 'A', features: [{ feature: 'f0', fingerprint: 'x' }] }]
    expect(coverageOf(one, list).share).toBe(6.3)
    expect(coverageOf(one, list.slice(0, 3)).share).toBe(33.3)
  })
})
