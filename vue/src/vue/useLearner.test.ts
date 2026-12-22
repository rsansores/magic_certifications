import { effectScope, nextTick, ref } from 'vue'
import { describe, expect, it } from 'vitest'
import address from '../core/contract/fixtures/address.js'
import certificate from '../core/contract/fixtures/certificate.js'
import claimed from '../core/contract/fixtures/claimed.js'
import coursework from '../core/contract/fixtures/coursework.js'
import progress from '../core/contract/fixtures/progress.js'
import type { Address, Certificate, Coursework, Lesson, Progress } from '../core/contract/types.js'
import { useCertificate } from './useCertificate.js'
import { useGrade } from './useGrade.js'
import { usePlayer } from './usePlayer.js'
import { useSyllabus } from './useSyllabus.js'

const run = <T>(make: () => T): T => effectScope().run(make)!

describe('useSyllabus', () => {
  it('puts each quiz beside where the learner stands on it', () => {
    const state = run(() => useSyllabus(coursework as Coursework, progress as Progress))
    expect(state.rows.value.map((r) => r.kind)).toEqual(['lesson', 'quiz'])
    const quiz = state.rows.value[1]!
    if (quiz.kind !== 'quiz') throw new Error('a quiz')
    expect(quiz.state).toBe('open')
    expect(quiz.canStart).toBe(false)
    expect(quiz.canResume).toBe(true)
    expect(state.status.value).toBe('in_progress')
    expect(state.passing.value).toBe(80)
    expect(state.showScore(quiz.progress!.best!)).toBe('50.0')
  })

  it('offers no attempt once claimed, and nothing before the progress is read', () => {
    const done = run(() => useSyllabus(coursework as Coursework, claimed as Progress))
    const quiz = done.rows.value[1]!
    expect(quiz.kind === 'quiz' && [quiz.state, quiz.canStart, quiz.canResume]).toEqual([
      'taken',
      false,
      false,
    ])
    const unread = run(() => useSyllabus(coursework as Coursework, null))
    const outline = unread.rows.value[1]!
    expect(outline.kind === 'quiz' && [outline.state, outline.canStart, outline.progress]).toEqual([
      'not_taken',
      false,
      null,
    ])
    expect(unread.grade.value).toBeNull()
  })

  it('offers a quiz spent nothing more', () => {
    const spent: Progress = {
      ...(progress as Progress),
      quizzes: [{ ...progress.quizzes[0]!, attempts: 3, attempts_left: 0, open: null }],
    }
    const quiz = run(() => useSyllabus(coursework as Coursework, spent)).rows.value[1]!
    expect(quiz.kind === 'quiz' && [quiz.state, quiz.canStart]).toEqual(['spent', false])
  })
})

describe('a syllabus in sections', () => {
  const sectioned: Coursework = {
    ...(coursework as Coursework),
    syllabus: [
      { kind: 'lesson', key: 'hello', title: 'Hello', description: '', video: 'v', duration: 20 },
      { kind: 'section', key: 'start', title: 'Getting started' },
      ...(coursework as Coursework).syllabus,
      { kind: 'section', key: 'further', title: 'Going further' },
      { kind: 'lesson', key: 'reports', title: 'Reports', description: '', video: 'v', duration: 372 },
    ],
  }

  it('heads each part with its section, the steps before the first under none', () => {
    const state = run(() => useSyllabus(sectioned, progress as Progress))
    expect(state.rows.value.map((r) => r.kind)).toEqual([
      'lesson',
      'section',
      'lesson',
      'quiz',
      'section',
      'lesson',
    ])
    expect(state.groups.value.map((g) => [g.section?.title ?? null, g.steps.map((s) => s.key)])).toEqual([
      [null, ['hello']],
      ['Getting started', ['welcome', 'basics']],
      ['Going further', ['reports']],
    ])
    const plain = run(() => useSyllabus(coursework as Coursework, progress as Progress))
    expect(plain.groups.value.map((g) => [g.section, g.steps.length])).toEqual([[null, 2]])
    expect(run(() => useSyllabus(null, null)).groups.value).toEqual([])
  })

  it('says which lessons were seen and how long each lasts, in whole minutes', () => {
    const state = run(() => useSyllabus(sectioned, progress as Progress))
    const lessons = state.rows.value.flatMap((r) => (r.kind === 'lesson' ? [[r.key, r.seen, r.minutes]] : []))
    expect(lessons).toEqual([
      ['hello', false, 1],
      ['welcome', true, null],
      ['reports', false, 6],
    ])
    const unread = run(() => useSyllabus(sectioned, null))
    expect(unread.rows.value.some((r) => r.kind === 'lesson' && r.seen)).toBe(false)
  })

  it('goes on at the first lesson not seen, or the quiz with an attempt to take', () => {
    const at = (given: Progress | null) => run(() => useSyllabus(sectioned, given)).next.value?.key ?? null
    expect(at(progress as Progress)).toBe('hello')
    expect(at({ ...(progress as Progress), seen: ['hello', 'welcome'] })).toBe('basics')
    expect(at({ ...(claimed as Progress), seen: ['hello', 'welcome'] })).toBe('reports')
    expect(at({ ...(claimed as Progress), seen: ['hello', 'welcome', 'reports'] })).toBeNull()
    expect(at(null)).toBeNull()
  })
})

describe('usePlayer', () => {
  const lesson = coursework.syllabus[0] as Lesson

  it('plays at the address the application gives, and asks again once it expired', async () => {
    const asked: string[] = []
    let now = Date.parse('2026-12-01T09:00:00Z')
    const player = run(() =>
      usePlayer(lesson, {
        address: async (l) => {
          asked.push(l.key)
          return address as Address
        },
        now: () => now,
      }),
    )
    expect(player.state.value).toBe('loading')
    await nextTick()
    await Promise.resolve()
    expect(player.state.value).toBe('ready')
    expect(player.src.value).toBe(address.url)
    now = Date.parse('2026-12-01T09:20:00Z')
    await player.onError()
    expect(asked).toEqual(['welcome', 'welcome'])
    expect(player.state.value).toBe('ready')
    player.onPlayable()
    await player.onError()
    expect(asked).toEqual(['welcome', 'welcome', 'welcome'])
    expect(player.state.value).toBe('ready')
  })

  it('asks an expired address again once, not on every error, while the video never plays', async () => {
    const asked: string[] = []
    const player = run(() =>
      usePlayer(lesson, {
        address: async (l) => {
          asked.push(l.key)
          return address as Address
        },
        now: () => Date.parse('2027-01-01T00:00:00Z'),
      }),
    )
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('ready')
    await player.onError()
    expect(player.state.value).toBe('failed')
    expect(asked).toHaveLength(3)
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('ready')
  })

  it('fails on an address still valid, and on an application that fails', async () => {
    const player = run(() =>
      usePlayer(lesson, {
        address: async () => address as Address,
        now: () => Date.parse('2026-12-01T09:00:00Z'),
      }),
    )
    await player.load()
    await player.onError()
    expect(player.state.value).toBe('failed')
    expect(player.src.value).toBeNull()
    const broken = run(() => usePlayer(lesson, { address: () => Promise.reject(new Error('down')) }))
    await broken.load()
    expect(broken.state.value).toBe('failed')
  })

  it('drops an address answered for a lesson no longer shown', async () => {
    const shown = ref<Lesson | null>(lesson)
    let answer!: (a: Address) => void
    const player = run(() =>
      usePlayer(shown, { address: () => new Promise((resolve) => (answer = resolve)) }),
    )
    shown.value = null
    await nextTick()
    answer(address as Address)
    await Promise.resolve()
    expect(player.state.value).toBe('idle')
    expect(player.src.value).toBeNull()
  })
})

describe('useGrade', () => {
  const claimable: Progress = { ...(progress as Progress), grade: 83.3, status: 'claimable' }

  it('claims the certificate in the name confirmed, trimmed, and freezes the grade', async () => {
    const names: string[] = []
    const grade = run(() =>
      useGrade(claimable, {
        holder: 'Ana',
        claim: async (holder) => {
          names.push(holder)
          return certificate as Certificate
        },
      }),
    )
    expect(grade.canClaim.value).toBe(true)
    expect(grade.showGrade(grade.grade.value!)).toBe('83.3')
    grade.holder.value = '  Ana Pérez '
    const claimed = await grade.claim()
    expect(names).toEqual(['Ana Pérez'])
    expect(claimed?.number).toBe('7KQ-2M9-XA0')
    expect(grade.status.value).toBe('claimed')
    expect(grade.grade.value).toBe(83.3)
  })

  it('refuses a name the certificate cannot print, without asking the application', async () => {
    let asked = 0
    const grade = run(() =>
      useGrade(claimable, {
        claim: async () => {
          asked++
          return certificate as Certificate
        },
      }),
    )
    expect(grade.holderInvalid.value?.code).toBe('empty')
    expect(grade.canClaim.value).toBe(false)
    await grade.claim()
    grade.holder.value = 'x'.repeat(256)
    expect(grade.holderInvalid.value?.code).toBe('too_long')
    await grade.claim()
    expect(asked).toBe(0)
    expect(grade.refusal.value).toMatchObject({ part: 'holder', code: 'too_long' })
  })

  it('claims nothing that does not certify', async () => {
    let asked = 0
    const failed = run(() =>
      useGrade(
        { ...(progress as Progress), status: 'failed' },
        {
          holder: 'Ana',
          passing: 90,
          claim: async () => {
            asked++
            return certificate as Certificate
          },
        },
      ),
    )
    await failed.claim()
    expect(asked).toBe(0)
    expect(failed.passing.value).toBe(90)
    expect(failed.canClaim.value).toBe(false)
  })
})

describe('useCertificate', () => {
  it('reads its validity on the day, and lists it or takes it off through the application', async () => {
    const asked: boolean[] = []
    const state = run(() =>
      useCertificate(certificate as Certificate, {
        today: '2029-12-05',
        list: async (c, listed) => {
          asked.push(listed)
          return { ...c, listed_at: listed ? '2026-12-06T00:00:00Z' : null }
        },
      }),
    )
    expect(state.validity.value).toBe('valid')
    expect(state.listed.value).toBe(true)
    await state.setListed(true)
    expect(asked).toEqual([])
    await state.setListed(false)
    expect(asked).toEqual([false])
    expect(state.listed.value).toBe(false)
    const later = run(() => useCertificate(certificate as Certificate, { today: '2029-12-06' }))
    expect(later.validity.value).toBe('expired')
    expect(later.canList.value).toBe(false)
  })

  it('never lists a revoked certificate', async () => {
    let asked = 0
    const revoked = {
      ...(certificate as Certificate),
      revoked_at: '2027-01-01T00:00:00Z',
      revocation: 'Copied',
    }
    const state = run(() =>
      useCertificate(revoked, {
        today: '2027-01-02',
        list: async (c) => {
          asked++
          return c
        },
      }),
    )
    expect(state.validity.value).toBe('revoked')
    expect(state.canList.value).toBe(false)
    await state.setListed(false)
    expect(asked).toBe(0)
  })
})
